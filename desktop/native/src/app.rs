//! UI-facing state for the native desktop session.

use std::{collections::HashMap, hash::Hash, io, sync::mpsc::TryRecvError, time::Duration};

use crate::{
    LoadError, StudentData, View,
    portal::{
        Role,
        login::{LoginError, Student},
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

pub struct App<T: AgendaTransport> {
    account: AccountState,
    cooldown: Cooldown,
    worker: Option<Worker<T>>,
    students: Vec<Student>,
    selected: Option<String>,
    data: HashMap<T::Query, StudentData<T::Data>>,
}

impl<T: AgendaTransport> Default for App<T> {
    fn default() -> Self {
        Self {
            account: AccountState::SignedOut,
            cooldown: Cooldown::default(),
            worker: None,
            students: Vec::new(),
            selected: None,
            data: HashMap::new(),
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
            transport,
            role,
            username,
            password,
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
        self.account = AccountState::SignedOut;
    }

    pub fn poll(&mut self) {
        while let Some(worker) = self.worker.as_ref() {
            match worker.try_event() {
                Ok(Event::SignedIn {
                    initial_student,
                    students,
                }) => {
                    self.account = AccountState::SignedIn;
                    self.students = students;
                    self.select_student(&initial_student);
                }
                Ok(Event::SignInFailed(error)) => {
                    self.logout();
                    self.account = AccountState::SignInFailed(error);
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
                        data.finish(request, &student, result);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.logout();
                    self.account = AccountState::SignInFailed(LoginError::Unavailable);
                }
            }
        }
    }

    pub fn retry_after(&self) -> Duration {
        self.cooldown.remaining()
    }

    pub fn account_state(&self) -> AccountState {
        self.account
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
            self.data.clear();
            self.selected = Some(student.to_owned());
        }
        true
    }

    pub fn refresh(&mut self, query: T::Query) -> bool {
        let (Some(worker), Some(student)) = (&self.worker, &self.selected) else {
            return false;
        };
        let data = self.data.entry(query.clone()).or_default();
        data.select(student);
        if matches!(data.view(), View::Loading { .. }) {
            return false;
        }
        let Some(ticket) = data.begin() else {
            return false;
        };
        if let Err((ticket, error)) = worker.load(ticket, student.clone(), query) {
            data.finish(ticket, student, Err(error));
            return false;
        }
        true
    }

    pub fn data(&self, query: &T::Query) -> View<'_, T::Data> {
        self.data.get(query).map_or(View::Idle, StudentData::view)
    }
}
