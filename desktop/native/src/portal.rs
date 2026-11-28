//! Student selection within one authenticated portal session.

use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

const DASHBOARD_TTL: Duration = Duration::from_secs(60);

pub mod apex;
pub mod client;
pub mod destination;
pub mod documents;
pub mod http;
pub mod identity;
pub mod login;
pub mod remember;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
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

pub(crate) struct DashboardBatch {
    pub(crate) identity: Arc<()>,
    pub(crate) has_more: bool,
}

struct BatchDashboard<P> {
    identity: Arc<()>,
    checked_at: Instant,
    dashboard: Dashboard<P>,
}

/// Owns the transport for one account. All student switches and dependent
/// requests share one mutable borrow, so they cannot overlap on the APEX session.
pub struct PortalSession<T: PortalTransport> {
    transport: T,
    authorized: HashSet<String>,
    expired: bool,
    batch_dashboard: Option<BatchDashboard<T::Page>>,
}

impl<T: PortalTransport> PortalSession<T> {
    pub(super) fn transport(&self) -> &T {
        &self.transport
    }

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
            batch_dashboard: None,
        }
    }

    /// Verifies the dashboard before any dependent read. Related report and
    /// calendar reads can use the same page within one transaction.
    pub fn read<R>(
        &mut self,
        student: &str,
        read: impl FnOnce(&mut T, &T::Page) -> Result<R, SessionError>,
    ) -> Result<R, SessionError> {
        self.read_for_batch(student, None, read)
    }

    /// Reuse the verified dashboard only within its ordered refresh batch.
    pub(crate) fn read_for_batch<R>(
        &mut self,
        student: &str,
        batch: Option<DashboardBatch>,
        read: impl FnOnce(&mut T, &T::Page) -> Result<R, SessionError>,
    ) -> Result<R, SessionError> {
        let previous = self.batch_dashboard.take();
        if self.expired {
            return Err(SessionError::Expired);
        }
        if !self.authorized.contains(student) {
            return Err(SessionError::UnauthorizedStudent);
        }

        let cached = previous.filter(|previous| {
            previous.dashboard.student.as_deref() == Some(student)
                && previous.checked_at.elapsed() < DASHBOARD_TTL
                && batch
                    .as_ref()
                    .is_some_and(|batch| Arc::ptr_eq(&previous.identity, &batch.identity))
        });
        let dashboard = match cached {
            Some(cached) => Ok((cached.dashboard, cached.checked_at)),
            None => self
                .transport
                .dashboard(student)
                .map(|page| (page, Instant::now())),
        };
        let result = dashboard.and_then(|(dashboard, checked_at)| {
            let result = match dashboard.student.as_deref() {
                Some(owner) if owner == student => read(&mut self.transport, &dashboard.page),
                Some(owner) if !owner.trim().is_empty() => Err(SessionError::StudentMismatch),
                _ => Err(SessionError::IncompleteDashboard),
            };
            if result.is_ok()
                && let Some(batch) = batch.filter(|batch| batch.has_more)
            {
                self.batch_dashboard = Some(BatchDashboard {
                    identity: batch.identity,
                    checked_at,
                    dashboard,
                });
            }
            result
        });
        if matches!(&result, Err(SessionError::Expired)) {
            self.expired = true;
            self.authorized.clear();
        }
        result
    }

    pub fn into_transport(self) -> T {
        self.transport
    }
}
