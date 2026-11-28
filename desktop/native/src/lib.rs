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
    assert!(!data.finish_with(
        delayed,
        "synthetic-a",
        Ok(5),
        |_, _| panic!("the old ticket must be rejected before merging"),
        |_| true,
    ));
    assert!(matches!(data.view(), View::Ready(&10)));
}

#[cfg(test)]
#[test]
fn partial_updates_do_not_advance_the_last_complete_refresh() {
    let mut data = StudentData::default();
    data.select("synthetic");
    let partial = data.begin().unwrap();
    assert!(data.finish_with(partial, "synthetic", Ok(1), |fresh, _| fresh, |_| false));
    assert_eq!(data.verified_at(), None);
    assert!(matches!(data.view(), View::Ready(&1)));

    let full = data.begin().unwrap();
    assert!(data.finish(full, "synthetic", Ok(2)));
    let verified_at = data.verified_at().unwrap();
    let partial = data.begin().unwrap();
    assert!(data.finish_with(partial, "synthetic", Ok(3), |fresh, _| fresh, |_| false));
    assert!(matches!(data.view(), View::Ready(&3)));
    assert_eq!(data.verified_at(), Some(verified_at));
}

#[cfg(test)]
#[test]
fn dashboard_previews_cannot_replace_verified_values_or_cross_students() {
    let mut data = StudentData::default();
    data.select("synthetic-a");
    let loaded = data.begin().unwrap();
    data.finish(loaded, "synthetic-a", Ok(1));
    let refresh = data.begin().unwrap();
    data.show_preview(refresh.clone(), "synthetic-a", 2);
    assert!(matches!(
        data.view(),
        View::Loading {
            previous: Some(&1),
            preview: None
        }
    ));

    data.select("synthetic-b");
    let current = data.begin().unwrap();
    data.show_preview(refresh, "synthetic-a", 2);
    data.show_preview(current.clone(), "synthetic-b", 3);
    assert!(matches!(
        data.view(),
        View::Loading {
            previous: None,
            preview: Some(&3)
        }
    ));
    data.finish(current, "synthetic-b", Err(LoadError::StudentMismatch));
    assert!(matches!(
        data.view(),
        View::Unavailable { previous: None, .. }
    ));
}

pub enum View<'a, T> {
    Idle,
    Loading {
        previous: Option<&'a T>,
        preview: Option<&'a T>,
    },
    Ready(&'a T),
    Unavailable {
        error: LoadError,
        previous: Option<&'a T>,
    },
}

/// Opaque ticket for one load, including its preview when available.
#[derive(Clone)]
pub struct Request(Arc<()>);

/// Holds only the selected student's verified data. The portal transport must
/// verify the owner and completeness before returning a successful payload.
pub struct StudentData<T> {
    student: Option<String>,
    verified: Option<(T, Option<Instant>)>,
    preview: Option<T>,
    error: Option<LoadError>,
    pending: Option<Arc<()>>,
    needs_refresh: bool,
}

impl<T> Default for StudentData<T> {
    fn default() -> Self {
        Self {
            student: None,
            verified: None,
            preview: None,
            error: None,
            pending: None,
            needs_refresh: false,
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
        self.preview = None;
        self.error = None;
        self.pending = None;
        self.needs_refresh = false;
    }

    pub fn begin(&mut self) -> Option<Request> {
        self.student.as_ref()?;
        let ticket = Arc::new(());
        self.pending = Some(Arc::clone(&ticket));
        self.preview = None;
        self.error = None;
        self.needs_refresh = false;
        Some(Request(ticket))
    }

    /// Keep only verified data when leaving the student. In-flight replies
    /// from before the switch may never update a restored snapshot.
    pub(crate) fn park_verified(&mut self) -> bool {
        self.pending = None;
        self.preview = None;
        self.error = None;
        self.needs_refresh = self.verified.is_some();
        self.needs_refresh
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn needs_load(&self) -> bool {
        self.needs_refresh || matches!(self.view(), View::Idle)
    }

    /// Returns whether the request was current and its outcome was applied.
    pub fn finish(
        &mut self,
        request: Request,
        response_student: &str,
        result: Result<T, LoadError>,
    ) -> bool {
        self.finish_with(
            request,
            response_student,
            result,
            |fresh, _| fresh,
            |_| true,
        )
    }

    pub(crate) fn finish_with(
        &mut self,
        request: Request,
        response_student: &str,
        result: Result<T, LoadError>,
        merge_verified: impl FnOnce(T, Option<T>) -> T,
        fully_refreshed: impl FnOnce(&T) -> bool,
    ) -> bool {
        if !self.is_pending(&request) {
            return false;
        }
        self.pending = None;
        let preview = self.preview.take();
        if self.student.as_deref() != Some(response_student) {
            self.error = Some(LoadError::StudentMismatch);
        } else {
            match result {
                Ok(data) => {
                    let (previous, last_complete) = self
                        .verified
                        .take()
                        .map_or((None, None), |(data, at)| (Some(data), at));
                    let data = merge_verified(data, previous);
                    let timestamp = if fully_refreshed(&data) {
                        Some(Instant::now())
                    } else {
                        last_complete
                    };
                    self.verified = Some((data, timestamp));
                }
                Err(error) => {
                    // Rate limiting stops further reads, but a preview already
                    // verified for this request is still useful. It never
                    // advances the last complete refresh.
                    if matches!(error, LoadError::RateLimited { .. })
                        && self.verified.is_none()
                        && let Some(data) = preview
                    {
                        self.verified = Some((data, None));
                    }
                    self.error = Some(error);
                }
            }
        }
        true
    }

    fn is_pending(&self, request: &Request) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|pending| Arc::ptr_eq(pending, &request.0))
    }

    pub(crate) fn show_preview(&mut self, request: Request, student: &str, data: T) {
        if self.verified.is_none()
            && self.student.as_deref() == Some(student)
            && self.is_pending(&request)
        {
            self.preview = Some(data);
        }
    }

    pub fn view(&self) -> View<'_, T> {
        let previous = self.verified.as_ref().map(|(data, _)| data);
        if self.is_loading() || self.needs_refresh {
            View::Loading {
                previous,
                preview: self.preview.as_ref(),
            }
        } else if let Some(error) = self.error {
            View::Unavailable { error, previous }
        } else {
            previous.map_or(View::Idle, View::Ready)
        }
    }

    /// Time of the most recent complete refresh for this student and resource.
    pub fn verified_at(&self) -> Option<Instant> {
        self.verified.as_ref().and_then(|(_, timestamp)| *timestamp)
    }
}
