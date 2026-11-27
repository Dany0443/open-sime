//! Background I/O for one signed-in desktop account.

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
};

use crate::{
    LoadError, Request,
    portal::{
        Role, SessionError,
        login::{LoginError, LoginTransport, sign_in},
    },
};

pub trait AgendaTransport: LoginTransport {
    type Query: Send + Clone + 'static;
    type Data: Send + 'static;

    /// Loads from the dashboard already checked by the current session.
    fn load(&mut self, page: &Self::Page, query: Self::Query) -> Result<Self::Data, SessionError>;
}

pub enum Event<Q, T> {
    SignedIn {
        initial_student: String,
        students: Vec<String>,
    },
    SignInFailed(LoginError),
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
}

/// The UI owns one worker per account. Dropping it discards all replies and
/// skips queued requests. An in-flight HTTP call ends at its transport timeout.
pub struct Worker<T: AgendaTransport> {
    loads: SyncSender<Load<T::Query>>,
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
        let (loads, pending) = mpsc::sync_channel::<Load<T::Query>>(1);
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
                let login =
                    transport().and_then(|portal| sign_in(portal, role, &username, &password));
                drop((username, password));
                let mut login = match login {
                    Ok(login) => login,
                    Err(error) => {
                        publish(Event::SignInFailed(error));
                        return;
                    }
                };
                let mut students: Vec<_> = login.session.students().map(str::to_owned).collect();
                students.sort_unstable();
                if !publish(Event::SignedIn {
                    initial_student: login.initial_student,
                    students,
                }) {
                    return;
                }
                while let Ok(Load {
                    request,
                    student,
                    query,
                }) = pending.recv()
                {
                    if stopped.load(Ordering::Acquire) {
                        break;
                    }
                    let result = login
                        .session
                        .read(&student, |portal, page| portal.load(page, query.clone()));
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
            loads,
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
        match self.loads.try_send(Load {
            request,
            student,
            query,
        }) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(load)) => Err((load.request, LoadError::Busy)),
            Err(TrySendError::Disconnected(load)) => Err((load.request, LoadError::Network)),
        }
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
    }
}
