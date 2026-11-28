//! Background I/O for one signed-in desktop account.

use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    LoadError, Request,
    portal::{
        DashboardBatch, Role, SessionError,
        login::{LoginError, LoginTransport, Student, sign_in},
    },
};

pub trait AgendaTransport: LoginTransport {
    type Query: Send + Clone + 'static;
    type Data: Send + 'static;

    /// Resolve partial results against the last verified data for this query and student.
    fn merge_verified(fresh: Self::Data, _previous: Option<Self::Data>) -> Self::Data {
        fresh
    }

    fn fully_refreshed(_data: &Self::Data) -> bool {
        true
    }

    /// Loads from the dashboard already checked by the current session.
    fn load(&mut self, page: &Self::Page, query: Self::Query) -> Result<Self::Data, SessionError>;

    /// May publish verified partial data before a slower read completes.
    fn load_with_preview(
        &mut self,
        page: &Self::Page,
        query: Self::Query,
        _preview: impl FnOnce(Self::Data),
    ) -> Result<Self::Data, SessionError> {
        self.load(page, query)
    }
}

pub enum Event<Q, T> {
    SignedIn {
        initial_student: String,
        students: Vec<Student>,
    },
    SignInFailed(LoginError),
    Preview {
        request: Request,
        student: String,
        query: Q,
        data: T,
    },
    Loaded {
        request: Request,
        student: String,
        query: Q,
        result: Result<T, LoadError>,
    },
}

struct Load<Q> {
    request: Request,
    student: String,
    query: Q,
    batch: Option<DashboardBatch>,
}

/// Shared by the app and its current worker, independently of account state.
#[derive(Clone, Default)]
pub(crate) struct Cooldown(Arc<Mutex<Option<(Instant, Duration)>>>);

impl Cooldown {
    pub(crate) fn remaining(&self) -> Duration {
        self.0
            .lock()
            .expect("cooldown lock")
            .map_or(Duration::ZERO, |(start, wait)| {
                wait.saturating_sub(start.elapsed())
            })
    }

    fn observe(&self, retry_after: Duration) -> Duration {
        let retry_after = if retry_after.is_zero() {
            Duration::from_secs(60)
        } else {
            retry_after
        };
        let mut deadline = self.0.lock().expect("cooldown lock");
        let previous = deadline.map_or(Duration::ZERO, |(start, wait)| {
            wait.saturating_sub(start.elapsed())
        });
        let wait = previous.max(retry_after);
        *deadline = Some((Instant::now(), wait));
        wait
    }
}

/// The UI owns one worker per account. Dropping it discards all replies and
/// skips queued requests. An in-flight HTTP call ends at its transport timeout.
pub struct Worker<T: AgendaTransport> {
    wake: SyncSender<()>,
    queued: Arc<Mutex<Option<Load<T::Query>>>>,
    events: Receiver<Event<T::Query, T::Data>>,
    cancelled: Arc<AtomicBool>,
}

impl<T: AgendaTransport + 'static> Worker<T> {
    pub fn start(
        transport: impl FnOnce() -> Result<T, LoginError> + Send + 'static,
        role: Role,
        username: String,
        password: String,
        notify: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        Self::start_with_cooldown(
            transport,
            role,
            username,
            password,
            notify,
            Cooldown::default(),
        )
    }

    pub(crate) fn start_with_cooldown(
        transport: impl FnOnce() -> Result<T, LoginError> + Send + 'static,
        role: Role,
        username: String,
        password: String,
        notify: impl Fn() + Send + 'static,
        cooldown: Cooldown,
    ) -> io::Result<Self> {
        let (wake, pending) = mpsc::sync_channel::<()>(1);
        let queued = Arc::new(Mutex::new(None::<Load<T::Query>>));
        let worker_queue = Arc::clone(&queued);
        let (replies, events) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&cancelled);

        thread::Builder::new()
            .name("sime-portal".into())
            .spawn(move || {
                let publish = |event| {
                    if stopped.load(Ordering::Acquire) || replies.send(event).is_err() {
                        return false;
                    }
                    notify();
                    true
                };
                if stopped.load(Ordering::Acquire) {
                    return;
                }
                let retry_after = cooldown.remaining();
                let login = if retry_after.is_zero() {
                    transport()
                        .and_then(|portal| sign_in(portal, role, &username, &password))
                        .map_err(|error| {
                            if let LoginError::RateLimited { retry_after } = error {
                                return LoginError::RateLimited {
                                    retry_after: cooldown.observe(retry_after),
                                };
                            }
                            error
                        })
                } else {
                    Err(LoginError::RateLimited { retry_after })
                };
                drop((username, password));
                let mut login = match login {
                    Ok(login) => login,
                    Err(error) => {
                        publish(Event::SignInFailed(error));
                        return;
                    }
                };
                if !publish(Event::SignedIn {
                    initial_student: login.initial_student,
                    students: login.students,
                }) {
                    return;
                }
                while pending.recv().is_ok() {
                    if stopped.load(Ordering::Acquire) {
                        break;
                    }
                    let next = worker_queue.lock().expect("queue lock").take();
                    let Some(Load {
                        request,
                        student,
                        query,
                        batch,
                    }) = next
                    else {
                        continue;
                    };
                    let retry_after = cooldown.remaining();
                    let result = if retry_after.is_zero() {
                        login
                            .session
                            .read_for_batch(&student, batch, |portal, page| {
                                portal.load_with_preview(page, query.clone(), |data| {
                                    publish(Event::Preview {
                                        request: request.clone(),
                                        student: student.clone(),
                                        query: query.clone(),
                                        data,
                                    });
                                })
                            })
                            .map_err(|error| {
                                if let SessionError::RateLimited { retry_after } = error {
                                    return SessionError::RateLimited {
                                        retry_after: cooldown.observe(retry_after),
                                    };
                                }
                                error
                            })
                    } else {
                        Err(SessionError::RateLimited { retry_after })
                    };
                    let expired = matches!(result, Err(SessionError::Expired));
                    if !publish(Event::Loaded {
                        request,
                        student,
                        query,
                        result: result.map_err(load_error),
                    }) || expired
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            wake,
            queued,
            events,
            cancelled,
        })
    }

    /// Returns the ticket with the error if it could not be queued. The UI
    /// can complete that ticket immediately instead of staying in Loading.
    pub fn load(
        &self,
        request: Request,
        student: String,
        query: T::Query,
    ) -> Result<(), (Request, LoadError)> {
        self.queue_load(request, student, query, None)
    }

    pub(crate) fn queue_load(
        &self,
        request: Request,
        student: String,
        query: T::Query,
        batch: Option<DashboardBatch>,
    ) -> Result<(), (Request, LoadError)> {
        let mut slot = self.queued.lock().expect("queue lock");
        if slot.is_some() {
            return Err((request, LoadError::Busy));
        }
        *slot = Some(Load {
            request,
            student,
            query,
            batch,
        });
        if let Err(TrySendError::Disconnected(())) = self.wake.try_send(()) {
            let load = slot.take().expect("queued load");
            return Err((load.request, LoadError::Network));
        }
        // A full wake channel already has a signal for the worker.
        Ok(())
    }

    /// Selection changes invalidate the queued ticket. The current transport
    /// operation can complete and is still checked against the UI's ticket.
    pub(crate) fn discard_pending(&self) {
        self.queued.lock().expect("queue lock").take();
    }

    pub fn try_event(&self) -> Result<Event<T::Query, T::Data>, TryRecvError> {
        self.events.try_recv()
    }
}

impl<T: AgendaTransport> Drop for Worker<T> {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

fn load_error(error: SessionError) -> LoadError {
    match error {
        SessionError::UnauthorizedStudent | SessionError::StudentMismatch => {
            LoadError::StudentMismatch
        }
        SessionError::IncompleteDashboard => LoadError::Incomplete,
        SessionError::Expired => LoadError::SessionExpired,
        SessionError::Unavailable => LoadError::Network,
        SessionError::RateLimited { retry_after } => LoadError::RateLimited { retry_after },
    }
}
