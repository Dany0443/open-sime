//! State for verified, student-scoped data in the native desktop client.

use std::{sync::Arc, time::Instant};

pub mod app;
pub mod attendance;
pub mod grades;
pub mod overview;
pub mod portal;
pub mod subject;
pub mod timetable;
pub mod worker;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadError {
    Busy,
    RateLimited { retry_after: std::time::Duration },
    Network,
    Incomplete,
    SessionExpired,
    StudentMismatch,
}

#[cfg(test)]
#[test]
fn stale_tickets_cannot_merge_with_another_students_verified_data() {
    let mut data = StudentData::default();
    data.select("synthetic-a");
    let delayed = data.begin().unwrap();
    data.select("synthetic-b");
    let current = data.begin().unwrap();
    assert!(data.finish(current, "synthetic-b", Ok(10)));
    assert!(!data.finish_with(delayed, "synthetic-a", Ok(5), |_, _| {
        panic!("the old ticket must be rejected before merging")
    }));
    assert!(matches!(data.view(), View::Ready(&10)));
}

pub enum View<'a, T> {
    Idle,
    Loading {
        previous: Option<&'a T>,
    },
    Ready(&'a T),
    Unavailable {
        error: LoadError,
        previous: Option<&'a T>,
    },
}

/// Opaque ticket for a single response. Tickets belong to the state that issues them.
pub struct Request(Arc<()>);

/// Holds only the selected student's verified data. The portal transport must
/// verify the owner and completeness before returning a successful payload.
pub struct StudentData<T> {
    student: Option<String>,
    verified: Option<(T, Instant)>,
    error: Option<LoadError>,
    pending: Option<Arc<()>>,
}

impl<T> Default for StudentData<T> {
    fn default() -> Self {
        Self {
            student: None,
            verified: None,
            error: None,
            pending: None,
        }
    }
}

impl<T> StudentData<T> {
    pub fn select(&mut self, student: &str) {
        if self.student.as_deref() != Some(student) {
            self.clear_account();
            if !student.is_empty() {
                self.student = Some(student.to_owned());
            }
        }
    }

    pub fn clear_account(&mut self) {
        self.student = None;
        self.verified = None;
        self.error = None;
        self.pending = None;
    }

    pub fn begin(&mut self) -> Option<Request> {
        self.student.as_ref()?;
        let ticket = Arc::new(());
        self.pending = Some(Arc::clone(&ticket));
        self.error = None;
        Some(Request(ticket))
    }

    /// Returns whether the request was current and its outcome was applied.
    pub fn finish(
        &mut self,
        request: Request,
        response_student: &str,
        result: Result<T, LoadError>,
    ) -> bool {
        self.finish_with(request, response_student, result, |fresh, _| fresh)
    }

    pub(crate) fn finish_with(
        &mut self,
        request: Request,
        response_student: &str,
        result: Result<T, LoadError>,
        merge_verified: impl FnOnce(T, Option<T>) -> T,
    ) -> bool {
        if !self
            .pending
            .as_ref()
            .is_some_and(|pending| Arc::ptr_eq(pending, &request.0))
        {
            return false;
        }
        self.pending = None;
        if self.student.as_deref() != Some(response_student) {
            self.error = Some(LoadError::StudentMismatch);
        } else {
            match result {
                Ok(data) => {
                    let previous = self.verified.take().map(|(data, _)| data);
                    self.verified = Some((merge_verified(data, previous), Instant::now()));
                }
                Err(error) => self.error = Some(error),
            }
        }
        true
    }

    pub fn view(&self) -> View<'_, T> {
        let previous = self.verified.as_ref().map(|(data, _)| data);
        if self.pending.is_some() {
            View::Loading { previous }
        } else if let Some(error) = self.error {
            View::Unavailable { error, previous }
        } else {
            previous.map_or(View::Idle, View::Ready)
        }
    }

    pub fn verified_at(&self) -> Option<Instant> {
        self.verified.as_ref().map(|(_, timestamp)| *timestamp)
    }
}
