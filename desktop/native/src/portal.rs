//! Student selection within one authenticated portal session.

use std::collections::HashSet;

pub mod apex;
pub mod login;

#[derive(Clone, Copy)]
pub enum Role {
    Student,
    Parent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionError {
    UnauthorizedStudent,
    StudentMismatch,
    IncompleteDashboard,
    Expired,
    Unavailable,
    RateLimited { retry_after: std::time::Duration },
}

pub struct Dashboard<P> {
    /// Canonical student ID read from the response, independent of the request.
    pub student: Option<String>,
    pub page: P,
}

pub trait PortalTransport {
    type Page;

    /// Select the requested student if needed and read the active dashboard.
    /// The returned page carries the checksums for subsequent calls.
    fn dashboard(&mut self, student: &str) -> Result<Dashboard<Self::Page>, SessionError>;
}

/// Owns the transport for one account. All student switches and dependent
/// requests share one mutable borrow, so they cannot overlap on the APEX session.
pub struct PortalSession<T> {
    transport: T,
    authorized: HashSet<String>,
    expired: bool,
}

impl<T: PortalTransport> PortalSession<T> {
    /// The landing student must come from the verified login dashboard. Parent
    /// links must come from that account's portal navigation.
    pub fn new<'a>(
        transport: T,
        role: Role,
        landing_student: &str,
        parent_links: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut authorized = HashSet::new();
        if !landing_student.trim().is_empty() {
            authorized.insert(landing_student.to_owned());
            if matches!(role, Role::Parent) {
                authorized.extend(
                    parent_links
                        .into_iter()
                        .filter(|student| !student.trim().is_empty())
                        .map(str::to_owned),
                );
            }
        }
        Self {
            transport,
            authorized,
            expired: false,
        }
    }

    /// Verifies the dashboard before any dependent read. Related report and
    /// calendar reads can use the same page within one transaction.
    pub fn read<R>(
        &mut self,
        student: &str,
        read: impl FnOnce(&mut T, &T::Page) -> Result<R, SessionError>,
    ) -> Result<R, SessionError> {
        if self.expired {
            return Err(SessionError::Expired);
        }
        if !self.authorized.contains(student) {
            return Err(SessionError::UnauthorizedStudent);
        }

        let result = self.transport.dashboard(student).and_then(|dashboard| {
            match dashboard.student.as_deref() {
                Some(owner) if owner == student => read(&mut self.transport, &dashboard.page),
                Some(owner) if !owner.trim().is_empty() => Err(SessionError::StudentMismatch),
                _ => Err(SessionError::IncompleteDashboard),
            }
        });
        if matches!(&result, Err(SessionError::Expired)) {
            self.expired = true;
            self.authorized.clear();
        }
        result
    }

    pub fn students(&self) -> impl Iterator<Item = &str> {
        self.authorized.iter().map(String::as_str)
    }

    pub fn into_transport(self) -> T {
        self.transport
    }
}
