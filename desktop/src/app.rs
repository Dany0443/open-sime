//! UI-facing state for the native desktop session.

use std::{
    collections::{HashMap, VecDeque},
    hash::Hash,
    io,
    sync::{Arc, mpsc::TryRecvError},
    time::{Duration, Instant},
};

use crate::{
    LoadError, StudentData, View,
    portal::{
        DashboardBatch, Role,
        login::{LoginError, SignedIn, Student, sign_in},
    },
    worker::{AgendaTransport, Cooldown, Event, Worker},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountState {
    SignedOut,
    SigningIn,
    SignedIn,
    SignInFailed(LoginError),
    SessionExpired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncState {
    Idle,
    Running,
    Complete,
    Incomplete,
}

const AUTO_SYNC_INTERVAL: Duration = Duration::from_secs(300);

struct Sync<Q> {
    identity: Arc<()>,
    pending: VecDeque<Q>,
    active: Option<Q>,
    failed: bool,
}

struct StudentCache<T: AgendaTransport> {
    data: HashMap<T::Query, StudentData<T::Data>>,
    last_sync_started: Option<Instant>,
    last_complete_sync: Option<Instant>,
}

pub struct App<T: AgendaTransport> {
    account: AccountState,
    account_role: Option<Role>,
    cooldown: Cooldown,
    worker: Option<Worker<T>>,
    students: Vec<Student>,
    selected: Option<String>,
    data: HashMap<T::Query, StudentData<T::Data>>,
    parked: HashMap<String, StudentCache<T>>,
    sync: Option<Sync<T::Query>>,
    sync_state: SyncState,
    last_sync_started: Option<Instant>,
    last_complete_sync: Option<Instant>,
}

impl<T: AgendaTransport> Default for App<T> {
    fn default() -> Self {
        Self {
            account: AccountState::SignedOut,
            account_role: None,
            cooldown: Cooldown::default(),
            worker: None,
            students: Vec::new(),
            selected: None,
            data: HashMap::new(),
            parked: HashMap::new(),
            sync: None,
            sync_state: SyncState::Idle,
            last_sync_started: None,
            last_complete_sync: None,
        }
    }
}

impl<T: AgendaTransport + 'static> App<T>
where
    T::Query: Eq + Hash,
{
    pub fn sign_in(
        &mut self,
        transport: impl FnOnce() -> Result<T, LoginError> + Send + 'static,
        role: Role,
        username: String,
        password: String,
        notify: impl Fn() + Send + 'static,
    ) -> io::Result<()> {
        self.start_session(
            move || sign_in(transport()?, role, &username, &password),
            notify,
        )
    }

    /// Runs either a manual sign-in or restoration on the same account worker.
    pub fn start_session(
        &mut self,
        initialize: impl FnOnce() -> Result<SignedIn<T>, LoginError> + Send + 'static,
        notify: impl Fn() + Send + 'static,
    ) -> io::Result<()> {
        if matches!(
            self.account,
            AccountState::SigningIn | AccountState::SignedIn
        ) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "one worker per account",
            ));
        }
        if !self.retry_after().is_zero() {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "portal cooldown"));
        }
        self.worker = Some(Worker::start_with_cooldown(
            initialize,
            notify,
            self.cooldown.clone(),
        )?);
        self.account = AccountState::SigningIn;
        Ok(())
    }

    pub fn logout(&mut self) {
        self.worker = None;
        self.students.clear();
        self.selected = None;
        self.data.clear();
        self.parked.clear();
        self.clear_sync();
        self.account = AccountState::SignedOut;
        self.account_role = None;
    }

    pub fn poll(&mut self) {
        while let Some(worker) = self.worker.as_ref() {
            match worker.try_event() {
                Ok(Event::SignedIn {
                    role,
                    initial_student,
                    students,
                }) => {
                    self.account = AccountState::SignedIn;
                    self.account_role = Some(role);
                    self.students = students;
                    self.select_student(&initial_student);
                }
                Ok(Event::SignInFailed(error)) => {
                    self.logout();
                    self.account = AccountState::SignInFailed(error);
                }
                Ok(Event::Preview {
                    request,
                    student,
                    query,
                    data,
                }) => {
                    if let Some(state) = self.data.get_mut(&query) {
                        state.show_preview(request, &student, data);
                    }
                }
                Ok(Event::Loaded {
                    request,
                    student,
                    query,
                    result,
                }) => {
                    if matches!(result, Err(LoadError::SessionExpired)) {
                        self.logout();
                        self.account = AccountState::SessionExpired;
                    } else if let Some(data) = self.data.get_mut(&query) {
                        data.finish_with(
                            request,
                            &student,
                            result,
                            T::merge_verified,
                            T::fully_refreshed,
                        );
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.logout();
                    self.account = AccountState::SignInFailed(LoginError::Unavailable);
                }
            }
        }
        self.advance_sync();
    }

    pub fn retry_after(&self) -> Duration {
        self.cooldown.remaining()
    }

    pub fn account_state(&self) -> AccountState {
        self.account
    }

    pub fn account_role(&self) -> Option<Role> {
        self.account_role
    }

    pub fn students(&self) -> &[Student] {
        &self.students
    }

    pub fn selected_student(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn select_student(&mut self, student: &str) -> bool {
        if !self.students.iter().any(|item| item.id == student) {
            return false;
        }
        if self.selected_student() != Some(student) {
            if let Some(worker) = &self.worker {
                worker.discard_pending();
            }
            let mut data = std::mem::take(&mut self.data);
            data.retain(|_, resource| resource.park_verified());
            if let Some(previous) = self.selected.replace(student.to_owned())
                && (!data.is_empty() || self.last_sync_started.is_some())
            {
                self.parked.insert(
                    previous,
                    StudentCache {
                        data,
                        last_sync_started: self.last_sync_started,
                        last_complete_sync: self.last_complete_sync,
                    },
                );
            }
            self.clear_sync();
            if let Some(cache) = self.parked.remove(student) {
                self.data = cache.data;
                self.last_sync_started = cache.last_sync_started;
                self.last_complete_sync = cache.last_complete_sync;
            }
        }
        true
    }

    pub fn refresh(&mut self, query: T::Query) -> bool {
        self.sync.is_none() && self.refresh_one(query, None)
    }

    /// Load the visible resource once the preceding read has settled.
    /// Worker replies wake the UI, which can then recheck the current tab.
    pub fn load_if_idle(&mut self, query: T::Query) -> bool {
        self.data.get(&query).is_none_or(StudentData::needs_load)
            && self.retry_after().is_zero()
            && !self.has_pending_load()
            && self.refresh(query)
    }

    fn has_pending_load(&self) -> bool {
        self.data.values().any(StudentData::is_loading)
    }

    /// Refresh the selected student's resources in order, with at most one
    /// load in flight.
    pub fn sync(&mut self, queries: impl IntoIterator<Item = T::Query>) -> bool {
        self.start_sync(Instant::now(), queries)
    }

    /// Start the first sync, then run at most one batch per interval while
    /// focused. Return the delay until the window needs to check again.
    /// In-flight reads wake the window when they finish.
    pub fn sync_automatically(
        &mut self,
        now: Instant,
        focused: bool,
        queries: impl IntoIterator<Item = T::Query>,
    ) -> Option<Duration> {
        if self.account != AccountState::SignedIn
            || self.sync.is_some()
            || self.has_pending_load()
            || (!focused && self.last_sync_started.is_some())
        {
            return None;
        }
        let interval_left = self.last_sync_started.map_or(Duration::ZERO, |started| {
            AUTO_SYNC_INTERVAL.saturating_sub(now.saturating_duration_since(started))
        });
        let wait = interval_left.max(self.retry_after());
        if wait.is_zero() {
            self.start_sync(now, queries);
            None
        } else {
            Some(wait)
        }
    }

    fn start_sync(&mut self, now: Instant, queries: impl IntoIterator<Item = T::Query>) -> bool {
        if self.account != AccountState::SignedIn
            || self.sync.is_some()
            || !self.retry_after().is_zero()
        {
            return false;
        }
        let mut pending = VecDeque::new();
        for query in queries {
            if !pending.contains(&query) {
                pending.push_back(query);
            }
        }
        if pending.is_empty() {
            return false;
        }
        self.sync = Some(Sync {
            identity: Arc::new(()),
            pending,
            active: None,
            failed: false,
        });
        self.sync_state = SyncState::Running;
        self.last_sync_started = Some(now);
        self.advance_sync();
        true
    }

    pub fn sync_state(&self) -> SyncState {
        self.sync_state
    }

    pub fn last_complete_sync(&self) -> Option<Instant> {
        self.last_complete_sync
    }

    /// Move a visible resource already in this batch ahead of background reads.
    pub fn prioritize_sync(&mut self, query: &T::Query) {
        if let Some(sync) = &mut self.sync
            && let Some(index) = sync.pending.iter().position(|pending| pending == query)
            && index > 0
            && let Some(query) = sync.pending.remove(index)
        {
            sync.pending.push_front(query);
        }
    }

    fn clear_sync(&mut self) {
        self.sync = None;
        self.sync_state = SyncState::Idle;
        self.last_sync_started = None;
        self.last_complete_sync = None;
    }

    fn advance_sync(&mut self) {
        if self.sync.is_none() || self.has_pending_load() {
            return;
        }
        let mut sync = self.sync.take().expect("running sync");
        if let Some(query) = sync.active.take() {
            sync.failed |=
                !matches!(self.data(&query), View::Ready(data) if T::fully_refreshed(data));
        }
        if !self.retry_after().is_zero() {
            sync.failed |= !sync.pending.is_empty();
        } else {
            while let Some(query) = sync.pending.pop_front() {
                let batch = DashboardBatch {
                    identity: Arc::clone(&sync.identity),
                    has_more: !sync.pending.is_empty(),
                };
                if self.refresh_one(query.clone(), Some(batch)) {
                    sync.active = Some(query);
                    self.sync = Some(sync);
                    return;
                }
                sync.failed = true;
            }
        }
        self.sync_state = if sync.failed {
            SyncState::Incomplete
        } else {
            self.last_complete_sync = Some(Instant::now());
            SyncState::Complete
        };
    }

    fn refresh_one(&mut self, query: T::Query, batch: Option<DashboardBatch>) -> bool {
        let (Some(worker), Some(student)) = (&self.worker, &self.selected) else {
            return false;
        };
        let data = self.data.entry(query.clone()).or_default();
        data.select(student);
        if data.is_loading() {
            return false;
        }
        let Some(ticket) = data.begin() else {
            return false;
        };
        if let Err((ticket, error)) = worker.queue_load(ticket, student.clone(), query, batch) {
            data.finish(ticket, student, Err(error));
            return false;
        }
        true
    }

    pub fn data(&self, query: &T::Query) -> View<'_, T::Data> {
        self.data.get(query).map_or(View::Idle, StudentData::view)
    }

    /// Asks for no data and leaves an unstarted load eligible once the
    /// portal allows requests again.
    pub fn visible_data(&self, query: &T::Query) -> View<'_, T::Data> {
        let view = self.data(query);
        if self.data.get(query).is_none_or(StudentData::needs_load) {
            let retry_after = self.retry_after();
            if !retry_after.is_zero() {
                return View::Unavailable {
                    error: LoadError::RateLimited { retry_after },
                    previous: match view {
                        View::Loading { previous, .. } => previous,
                        _ => None,
                    },
                };
            }
        }
        view
    }

    pub fn verified_at(&self, query: &T::Query) -> Option<Instant> {
        self.data.get(query).and_then(StudentData::verified_at)
    }
}
