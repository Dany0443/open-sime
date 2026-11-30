use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use open_sime_desktop::{
    StudentData, View,
    portal::{
        Dashboard, PortalTransport, Role, SessionError,
        login::{Landing, LoginError, LoginTransport, Student},
    },
    worker::{AgendaTransport, Event, Worker},
};

struct Fake {
    entered: mpsc::Sender<String>,
    release: mpsc::Receiver<()>,
    dashboard_reads: usize,
    unavailable_dashboard_read: Option<usize>,
}

impl Fake {
    fn new(entered: mpsc::Sender<String>, release: mpsc::Receiver<()>) -> Self {
        Self {
            entered,
            release,
            dashboard_reads: 0,
            unavailable_dashboard_read: None,
        }
    }
}

impl PortalTransport for Fake {
    type Page = (String, usize);

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<Self::Page>, SessionError> {
        self.dashboard_reads += 1;
        if self.unavailable_dashboard_read == Some(self.dashboard_reads) {
            self.entered
                .send(format!("{student}:dashboard timeout"))
                .unwrap();
            self.release.recv().unwrap();
            return Err(SessionError::Unavailable);
        }
        Ok(Dashboard {
            student: Some(student.into()),
            page: (student.into(), self.dashboard_reads),
        })
    }
}

impl LoginTransport for Fake {
    type Dialog = ();
    type Form = ();
    type Redirect = ();

    fn public_entry(&mut self, _: Role) -> Result<(), LoginError> {
        Ok(())
    }
    fn login_form(&mut self, _: ()) -> Result<(), LoginError> {
        Ok(())
    }
    fn submit(&mut self, _: (), _: Role, _: &str, _: &str) -> Result<(), LoginError> {
        Ok(())
    }
    fn landing(&mut self, _: ()) -> Result<Landing, LoginError> {
        Ok(Landing {
            student: Some(Student {
                id: "a".into(),
                name: Some("Synthetic A".into()),
            }),
            parent_links: vec![
                Student {
                    id: "b".into(),
                    name: Some("Synthetic B".into()),
                },
                Student {
                    id: "a".into(),
                    name: Some("Navigation alias".into()),
                },
            ],
        })
    }
}

impl AgendaTransport for Fake {
    type Query = u8;
    type Data = String;

    fn load_with_preview(
        &mut self,
        page: &Self::Page,
        query: u8,
        preview: impl FnOnce(String),
    ) -> Result<String, SessionError> {
        if query == 8 {
            preview(format!("{} dashboard", page.0));
        } else if query == 10 {
            preview(format!("{} semester one", page.0));
        }
        self.load(page, query)
    }

    fn load(&mut self, page: &Self::Page, query: u8) -> Result<String, SessionError> {
        let value = if query >= 20 {
            format!("{}:{}", page.0, page.1)
        } else {
            page.0.clone()
        };
        self.entered.send(value.clone()).unwrap();
        self.release.recv().unwrap();
        if matches!(query, 3 | 10) {
            return Err(SessionError::RateLimited {
                retry_after: Duration::from_secs(30),
            });
        }
        if query == 2 {
            return Err(SessionError::Expired);
        }
        if matches!(query, 4 | 24) || (query == 25 && page.1 == 2) {
            return Err(SessionError::Unavailable);
        }
        Ok(value)
    }
}

#[test]
fn rate_limited_sync_keeps_the_verified_partial_report_for_its_student() {
    use open_sime_desktop::{LoadError, app::SyncState};
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.sync([10, 1]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(
        app.data(&10),
        View::Loading { preview: Some(partial), .. } if partial == "a semester one"
    ));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(
        app.data(&10),
        View::Unavailable { error: LoadError::RateLimited { .. }, previous: Some(partial) }
            if partial == "a semester one"
    ));
    assert_eq!(app.verified_at(&10), None);
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert!(!app.retry_after().is_zero());
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert!(app.select_student("b"));
    assert!(matches!(app.data(&10), View::Idle));
}

#[test]
fn dashboard_is_visible_while_attendance_loads_and_stays_student_scoped() {
    use open_sime_desktop::app::SyncState;
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.sync([8, 1]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(
        matches!(app.data(&8), View::Loading { previous: None, preview: Some(data) } if data == "a dashboard")
    );
    assert_eq!(app.verified_at(&8), None);
    assert_eq!(app.sync_state(), SyncState::Running);
    assert!(app.select_student("b"));
    assert!(matches!(app.data(&8), View::Idle));
    assert!(app.load_if_idle(8));
    release.send(()).unwrap();
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "b");
    notify.recv_timeout(timeout).unwrap(); // Final reply for a.
    notify.recv_timeout(timeout).unwrap(); // Preview for b.
    app.poll();
    assert!(
        matches!(app.data(&8), View::Loading { previous: None, preview: Some(data) } if data == "b dashboard")
    );
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&8), View::Ready(data) if data == "b"));
    assert!(app.verified_at(&8).is_some());
}

fn setup() -> (Worker<Fake>, mpsc::Receiver<String>, mpsc::Sender<()>) {
    let (entered, entered_rx) = mpsc::channel();
    let (release_tx, release) = mpsc::channel();
    let worker = Worker::start(
        move || Ok(Fake::new(entered, release)),
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        || {},
    )
    .unwrap();
    (worker, entered_rx, release_tx)
}

fn sync_app() -> (
    open_sime_desktop::app::App<Fake>,
    mpsc::Receiver<String>,
    mpsc::Sender<()>,
    mpsc::Receiver<()>,
) {
    sync_app_with_dashboard_timeout(None)
}

fn sync_app_with_dashboard_timeout(
    unavailable_dashboard_read: Option<usize>,
) -> (
    open_sime_desktop::app::App<Fake>,
    mpsc::Receiver<String>,
    mpsc::Sender<()>,
    mpsc::Receiver<()>,
) {
    let (entered_tx, entered) = mpsc::channel();
    let (release_tx, release) = mpsc::channel();
    let (notify_tx, notify) = mpsc::channel();
    let mut app = open_sime_desktop::app::App::<Fake>::default();
    app.sign_in(
        move || {
            let mut transport = Fake::new(entered_tx, release);
            transport.unavailable_dashboard_read = unavailable_dashboard_read;
            Ok(transport)
        },
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        move || {
            let _ = notify_tx.send(());
        },
    )
    .unwrap();
    notify.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    (app, entered, release_tx, notify)
}

#[test]
fn sync_reuses_only_its_own_dashboard_across_delayed_student_switches() {
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);

    assert!(app.sync([20, 21, 22, 23]));
    for query in [20, 21, 22, 23] {
        let page = entered.recv_timeout(timeout).unwrap();
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
        assert_eq!(page, "a:1");
        assert!(matches!(app.data(&query), View::Ready(value) if value == "a:1"));
    }

    assert!(app.sync([20, 21]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a:2");
    assert!(app.select_student("b"));
    assert!(app.sync([20, 21]));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(
        app.data(&20),
        View::Loading { previous: None, .. }
    ));
    for query in [20, 21] {
        let page = entered.recv_timeout(timeout).unwrap();
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
        assert_eq!(page, "b:3");
        assert!(matches!(app.data(&query), View::Ready(value) if value == "b:3"));
    }
    assert!(app.select_student("a"));
    assert!(!app.load_if_idle(20));
    assert!(app.refresh(20));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a:4");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&20), View::Ready(value) if value == "a:4"));
}

#[test]
fn a_dashboard_timeout_is_shared_by_the_batch_and_the_next_batch_recovers() {
    use open_sime_desktop::{LoadError, app::SyncState};
    let (mut app, entered, release, notify) = sync_app_with_dashboard_timeout(Some(2));
    let finish_read = |app: &mut open_sime_desktop::app::App<Fake>, expected| {
        assert_eq!(
            entered.recv_timeout(Duration::from_secs(2)).unwrap(),
            expected
        );
        release.send(()).unwrap();
        notify.recv_timeout(Duration::from_secs(2)).unwrap();
        app.poll();
    };
    assert!(app.sync([20, 21]));
    finish_read(&mut app, "a:1");
    finish_read(&mut app, "a:1");
    let complete = app.last_complete_sync();
    let cached_at = app.verified_at(&21);
    assert!(complete.is_some() && cached_at.is_some());

    let now = Instant::now();
    assert!(app.sync([20, 21, 22]));
    finish_read(&mut app, "a:dashboard timeout");
    for _ in 0..2 {
        notify.recv_timeout(Duration::from_secs(2)).expect(
            "dependent resources must get the shared failure without another portal request",
        );
        app.poll();
    }
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert_eq!(app.last_complete_sync(), complete);
    assert_eq!(app.verified_at(&21), cached_at);
    for query in [20, 21] {
        assert!(matches!(
            app.data(&query),
            View::Unavailable { error: LoadError::Network, previous: Some(data) } if data == "a:1"
        ));
    }
    assert!(matches!(
        app.data(&22),
        View::Unavailable {
            error: LoadError::Network,
            previous: None
        }
    ));

    let next_sync = now + Duration::from_secs(301);
    assert_eq!(app.sync_automatically(next_sync, true, [20, 21, 22]), None);
    for query in [20, 21, 22] {
        finish_read(&mut app, "a:3");
        assert!(matches!(app.data(&query), View::Ready(data) if data == "a:3"));
    }
    assert_eq!(app.sync_state(), SyncState::Complete);
}

#[test]
fn a_delayed_dashboard_timeout_cannot_fail_the_next_childs_batch() {
    let (mut app, entered, release, notify) = sync_app_with_dashboard_timeout(Some(1));
    let timeout = Duration::from_secs(2);
    assert!(app.sync([20, 21]));
    assert_eq!(
        entered.recv_timeout(timeout).unwrap(),
        "a:dashboard timeout"
    );
    assert!(app.select_student("b"));
    assert!(app.sync([20, 21]));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    for query in [20, 21] {
        assert_eq!(entered.recv_timeout(timeout).unwrap(), "b:2");
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
        assert!(matches!(app.data(&query), View::Ready(data) if data == "b:2"));
    }
}

#[test]
fn a_failed_read_discards_its_batch_dashboard_without_retrying_the_resource() {
    use open_sime_desktop::{LoadError, app::SyncState};
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.sync([20, 24, 21]));
    for expected in ["a:1", "a:1", "a:2"] {
        assert_eq!(entered.recv_timeout(timeout).unwrap(), expected);
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
    }
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert!(matches!(app.data(&20), View::Ready(value) if value == "a:1"));
    assert!(matches!(
        app.data(&24),
        View::Unavailable {
            error: LoadError::Network,
            previous: None
        }
    ));
    assert!(matches!(app.data(&21), View::Ready(value) if value == "a:2"));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn switching_back_reuses_only_verified_data_and_rejects_the_old_ticket() {
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.refresh(0));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    let verified = app.verified_at(&0).unwrap();

    assert!(app.refresh(0));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    assert!(app.select_student("b"));
    assert!(matches!(app.data(&0), View::Idle));
    assert!(app.select_student("a"));
    assert!(matches!(app.data(&0), View::Ready(value) if value == "a"));
    assert!(!app.load_if_idle(0));
    assert!(app.refresh(0));
    release.send(()).unwrap();
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert_eq!(app.verified_at(&0), Some(verified));
    assert!(matches!(app.data(&0), View::Loading { previous: Some(value), .. } if value == "a"));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&0), View::Ready(value) if value == "a"));

    assert!(app.select_student("b"));
    assert!(app.load_if_idle(0));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "b");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&0), View::Ready(value) if value == "b"));
    assert!(app.select_student("a"));
    assert!(matches!(app.data(&0), View::Ready(value) if value == "a"));
    assert!(app.select_student("b"));
    assert!(matches!(app.data(&0), View::Ready(value) if value == "b"));

    app.logout();
    assert!(matches!(app.data(&0), View::Idle));
    assert!(!app.select_student("a"));
    assert!(!app.select_student("b"));

    let (entered, _) = mpsc::channel();
    let (_, release) = mpsc::channel();
    let (notified, notify) = mpsc::channel();
    app.sign_in(
        move || Ok(Fake::new(entered, release)),
        Role::Parent,
        "another-synthetic-user".into(),
        "synthetic-password".into(),
        move || {
            let _ = notified.send(());
        },
    )
    .unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert_eq!(app.selected_student(), Some("a"));
    assert!(matches!(app.data(&0), View::Idle));
    assert!(app.select_student("b"));
    assert!(matches!(app.data(&0), View::Idle));
}

#[test]
fn a_newly_visible_resource_moves_ahead_of_queued_background_reads() {
    use open_sime_desktop::app::SyncState;
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.sync([0, 1, 5]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    app.prioritize_sync(&5);
    app.prioritize_sync(&5);
    app.prioritize_sync(&7);
    assert!(matches!(app.data(&0), View::Loading { .. }));
    assert!(matches!(app.data(&5), View::Idle));

    for query in [5, 1] {
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
        assert!(matches!(app.data(&query), View::Loading { .. }));
        assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    }
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert_eq!(app.sync_state(), SyncState::Complete);
    assert!(matches!(app.data(&7), View::Idle));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn sync_waits_for_startup_and_refreshes_every_resource_once() {
    use open_sime_desktop::app::SyncState;
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.refresh(9));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    assert!(app.sync([0, 1, 4, 1, 5]));
    assert_eq!(app.sync_state(), SyncState::Running);
    assert!(!app.sync([0, 1]));
    assert!(!app.refresh(7));
    assert!(matches!(app.data(&0), View::Idle));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();

    for query in [0, 1, 4, 5] {
        assert!(matches!(app.data(&query), View::Loading { .. }));
        assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
    }
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert!(matches!(app.data(&4), View::Unavailable { .. }));
    assert!(app.verified_at(&0).is_some());
    assert_eq!(app.last_complete_sync(), None);
    for query in [0, 1, 5, 9] {
        assert!(matches!(app.data(&query), View::Ready(value) if value == "a"));
    }
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert!(app.sync([0]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert_eq!(app.sync_state(), SyncState::Complete);
    let completed = app.last_complete_sync().unwrap();

    assert!(app.sync([0, 4]));
    for query in [0, 4] {
        assert!(matches!(app.data(&query), View::Loading { .. }));
        assert_eq!(app.last_complete_sync(), Some(completed));
        assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
    }
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert_eq!(app.last_complete_sync(), Some(completed));
    assert!(app.select_student("b"));
    assert_eq!(app.last_complete_sync(), None);
}

#[test]
fn automatic_sync_recovers_on_the_next_foreground_interval_without_input() {
    use open_sime_desktop::{LoadError, app::SyncState};

    let (mut app, entered, release, notify) = sync_app();
    let now = Instant::now();
    let interval = Duration::from_secs(300);
    let timeout = Duration::from_secs(2);
    let finish = |app: &mut open_sime_desktop::app::App<Fake>, expected| {
        assert_eq!(entered.recv_timeout(timeout).unwrap(), expected);
        release.send(()).unwrap();
        notify.recv_timeout(timeout).unwrap();
        app.poll();
    };

    let queries = [20, 25, 21];
    assert_eq!(app.sync_automatically(now, false, queries), None);
    assert_eq!(app.sync_state(), SyncState::Running);
    assert_eq!(app.sync_automatically(now, true, queries), None);
    for _ in queries {
        finish(&mut app, "a:1");
    }
    let completed = app.last_complete_sync().unwrap();
    assert_eq!(
        app.sync_automatically(now + Duration::from_secs(60), true, queries),
        Some(Duration::from_secs(240))
    );

    let due = now + interval;
    assert_eq!(app.sync_automatically(due, false, queries), None);
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert_eq!(app.sync_automatically(due, true, queries), None);
    finish(&mut app, "a:2");
    assert!(matches!(app.data(&25), View::Loading { previous: Some(v), .. } if v == "a:1"));
    finish(&mut app, "a:2");
    finish(&mut app, "a:3");
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert_eq!(app.last_complete_sync(), Some(completed));
    assert!(matches!(
        app.data(&25),
        View::Unavailable { error: LoadError::Network, previous: Some(v) } if v == "a:1"
    ));
    assert_eq!(app.sync_automatically(due, true, queries), Some(interval));

    assert_eq!(app.sync_automatically(due + interval, true, queries), None);
    for _ in queries {
        finish(&mut app, "a:4");
    }
    assert_eq!(app.sync_state(), SyncState::Complete);
    assert!(app.last_complete_sync().unwrap() > completed);
    assert!(matches!(app.data(&25), View::Ready(v) if v == "a:4"));
}

#[test]
fn automatic_sync_keeps_separate_schedules_for_students() {
    let (mut app, entered, release, notify) = sync_app();
    let now = Instant::now();
    let timeout = Duration::from_secs(2);
    assert_eq!(app.sync_automatically(now, true, [20, 21]), None);
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a:1");

    assert!(app.select_student("b"));
    assert_eq!(app.sync_automatically(now, true, [20]), None);
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "b:2");
    app.poll();
    assert!(matches!(
        app.data(&20),
        View::Loading { previous: None, .. }
    ));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&20), View::Ready(v) if v == "b:2"));

    assert!(app.select_student("a"));
    assert_eq!(
        app.sync_automatically(now, true, [20, 21]),
        Some(Duration::from_secs(300))
    );
    assert!(matches!(app.data(&20), View::Idle));
    assert!(app.load_if_idle(20));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a:3");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&20), View::Ready(v) if v == "a:3"));
    assert!(app.select_student("b"));
    assert!(matches!(app.data(&20), View::Ready(v) if v == "b:2"));
    assert!(!app.load_if_idle(20));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn tab_changes_wait_for_the_active_load_and_only_fetch_the_visible_tab() {
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.load_if_idle(0));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");

    // Browse two other tabs while the first read is still blocked. Neither
    // should create work or store a synthetic queue-full failure.
    for query in [1, 5] {
        assert!(!app.load_if_idle(query));
        assert!(matches!(app.data(&query), View::Idle));
    }
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();

    // A worker reply triggers another frame for the currently visible tab.
    assert!(app.load_if_idle(5));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&5), View::Ready(value) if value == "a"));
    assert!(!app.load_if_idle(5));
    assert!(matches!(app.data(&1), View::Idle));

    assert!(app.load_if_idle(4));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&4), View::Unavailable { .. }));
    assert!(!app.load_if_idle(4), "a portal failure must not auto-retry");
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

#[test]
fn sync_drops_remaining_requests_on_student_switch_or_rate_limit() {
    use open_sime_desktop::app::SyncState;
    let (mut app, entered, release, notify) = sync_app();
    let timeout = Duration::from_secs(2);
    assert!(app.sync([0, 1]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "a");
    assert!(app.select_student("b"));
    assert_eq!(app.sync_state(), SyncState::Idle);
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert!(matches!(app.data(&0), View::Idle));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));

    assert!(app.sync([3, 1]));
    assert_eq!(entered.recv_timeout(timeout).unwrap(), "b");
    release.send(()).unwrap();
    notify.recv_timeout(timeout).unwrap();
    app.poll();
    assert_eq!(app.sync_state(), SyncState::Incomplete);
    assert!(matches!(app.data(&1), View::Idle));
    assert!(!app.retry_after().is_zero());
    assert!(matches!(
        app.sync_automatically(Instant::now() + Duration::from_secs(600), true, [1]),
        Some(wait) if wait > Duration::ZERO && wait <= Duration::from_secs(30)
    ));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

fn next_event(worker: &Worker<Fake>) -> Event<u8, String> {
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        if let Ok(event) = worker.try_event() {
            return event;
        }
        assert!(Instant::now() < end, "expected worker event");
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn delayed_reads_serialize_and_apply_only_to_the_current_selection() {
    let (worker, entered, release) = setup();
    let Event::SignedIn {
        role,
        initial_student,
        students,
    } = next_event(&worker)
    else {
        panic!("expected sign-in");
    };
    assert!(matches!(role, Role::Parent));
    assert_eq!(initial_student, "a");
    assert_eq!(
        students.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(students[0].name.as_deref(), Some("Synthetic A"));

    let mut data = StudentData::default();
    data.select("a");
    assert!(worker.load(data.begin().unwrap(), "a".into(), 0).is_ok());
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    data.select("b");
    assert!(worker.load(data.begin().unwrap(), "b".into(), 0).is_ok());
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));

    release.send(()).unwrap();
    let Event::Loaded {
        request,
        student,
        result,
        ..
    } = next_event(&worker)
    else {
        panic!("expected load result");
    };
    assert!(!data.finish(request, &student, result));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "b");
    release.send(()).unwrap();
    let Event::Loaded {
        request,
        student,
        result,
        ..
    } = next_event(&worker)
    else {
        panic!("expected load result");
    };
    assert!(data.finish(request, &student, result));
    assert!(matches!(data.view(), View::Ready(value) if value == "b"));
}

#[test]
fn dropping_worker_on_logout_cancels_queued_reads() {
    let (worker, entered, release) = setup();
    assert!(matches!(next_event(&worker), Event::SignedIn { .. }));
    let mut data = StudentData::<String>::default();
    data.select("a");
    assert!(worker.load(data.begin().unwrap(), "a".into(), 0).is_ok());
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    data.select("b");
    assert!(worker.load(data.begin().unwrap(), "b".into(), 0).is_ok());
    drop(worker);
    data.clear_account();
    release.send(()).unwrap();
    assert_eq!(
        entered.recv_timeout(Duration::from_secs(2)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
    assert!(matches!(data.view(), View::Idle));
}

#[test]
fn full_queue_returns_the_ticket_without_blocking_the_ui() {
    use open_sime_desktop::LoadError;

    let (worker, entered, release) = setup();
    assert!(matches!(next_event(&worker), Event::SignedIn { .. }));
    let mut first = StudentData::<String>::default();
    first.select("a");
    assert!(worker.load(first.begin().unwrap(), "a".into(), 0).is_ok());
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    assert!(worker.load(first.begin().unwrap(), "a".into(), 0).is_ok());

    let mut current = StudentData::<String>::default();
    current.select("b");
    let Err((ticket, error)) = worker.load(current.begin().unwrap(), "b".into(), 0) else {
        panic!("expected a full queue");
    };
    assert_eq!(error, LoadError::Busy);
    assert!(current.finish(ticket, "b", Err(error)));
    assert!(matches!(
        current.view(),
        View::Unavailable {
            error: LoadError::Busy,
            previous: None
        }
    ));

    drop(worker);
    release.send(()).unwrap();
}

#[test]
fn application_drives_sign_in_refresh_and_logout() {
    use open_sime_desktop::app::{AccountState, App};

    let (entered_tx, entered) = mpsc::channel();
    let (release_tx, release) = mpsc::channel();
    let (notified_tx, notified) = mpsc::channel();
    let mut app = App::<Fake>::default();
    app.sign_in(
        move || Ok(Fake::new(entered_tx, release)),
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        move || {
            let _ = notified_tx.send(());
        },
    )
    .unwrap();
    assert_eq!(app.account_state(), AccountState::SigningIn);
    assert!(app.account_role().is_none());
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(matches!(app.account_role(), Some(Role::Parent)));
    assert_eq!(app.selected_student(), Some("a"));
    assert_eq!(
        app.students()
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(app.students()[1].name.as_deref(), Some("Synthetic B"));
    assert!(!app.select_student("unknown"));
    assert!(app.refresh(0));
    assert!(matches!(
        app.data(&0),
        View::Loading {
            previous: None,
            preview: None
        }
    ));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    assert!(app.select_student("b"));
    assert!(app.refresh(0));
    release_tx.send(()).unwrap();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(matches!(
        app.data(&0),
        View::Loading {
            previous: None,
            preview: None
        }
    ));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "b");
    release_tx.send(()).unwrap();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(matches!(app.data(&0), View::Ready(value) if value == "b"));
    assert!(app.refresh(1));
    assert!(matches!(app.data(&0), View::Ready(value) if value == "b"));
    assert!(matches!(
        app.data(&1),
        View::Loading {
            previous: None,
            preview: None
        }
    ));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "b");
    release_tx.send(()).unwrap();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(matches!(app.data(&1), View::Ready(value) if value == "b"));

    assert!(app.refresh(2));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "b");
    release_tx.send(()).unwrap();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert_eq!(app.account_state(), AccountState::SessionExpired);
    assert!(app.account_role().is_none());
    assert!(matches!(app.data(&0), View::Idle));

    app.logout();
    assert_eq!(app.account_state(), AccountState::SignedOut);
    assert!(matches!(app.data(&0), View::Idle));
    assert!(app.students().is_empty());
}

#[test]
fn portal_cooldown_blocks_queued_reads_and_survives_logout() {
    use open_sime_desktop::{LoadError, app::App};
    let (entered_tx, entered) = mpsc::channel();
    let (release_tx, release) = mpsc::channel();
    let (notified_tx, notified) = mpsc::channel();
    let mut app = App::<Fake>::default();
    app.sign_in(
        move || Ok(Fake::new(entered_tx, release)),
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        move || {
            let _ = notified_tx.send(());
        },
    )
    .unwrap();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(app.refresh(3));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    assert!(app.refresh(0));
    release_tx.send(()).unwrap();
    for _ in 0..2 {
        notified.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    app.poll();
    assert!(matches!(
        app.data(&0),
        View::Unavailable {
            error: LoadError::RateLimited { .. },
            ..
        }
    ));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert!(app.retry_after() > Duration::ZERO);
    assert!(matches!(app.data(&9), View::Idle));
    assert!(matches!(
        app.visible_data(&9),
        View::Unavailable {
            error: LoadError::RateLimited { retry_after },
            previous: None,
        } if !retry_after.is_zero()
    ));
    assert!(!app.load_if_idle(9));
    assert!(matches!(app.data(&9), View::Idle));

    app.logout();
    assert!(app.retry_after() > Duration::ZERO);
    assert_eq!(
        app.sign_in(
            || panic!("cooldown must prevent connection"),
            Role::Parent,
            "synthetic-user".into(),
            "synthetic-password".into(),
            || {}
        )
        .unwrap_err()
        .kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn a_rate_limited_login_leaves_the_app_signed_out_and_sets_cooldown() {
    use open_sime_desktop::app::{AccountState, App};
    let (notified_tx, notified) = mpsc::channel();
    let mut app = App::<Fake>::default();
    let retry_after = Duration::from_secs(42);
    app.sign_in(
        move || Err(LoginError::RateLimited { retry_after }),
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        move || {
            let _ = notified_tx.send(());
        },
    )
    .unwrap();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert_eq!(
        app.account_state(),
        AccountState::SignInFailed(LoginError::RateLimited { retry_after })
    );
    assert!(app.students().is_empty());
    assert!(app.retry_after() > Duration::ZERO);
    assert!(!app.refresh(0));
}

#[test]
fn student_switch_replaces_a_queued_request_without_blocking() {
    use open_sime_desktop::app::App;

    let (entered_tx, entered) = mpsc::channel();
    let (release_tx, release) = mpsc::channel();
    let (notify_tx, notify) = mpsc::channel();
    let mut app = App::<Fake>::default();
    app.sign_in(
        || Ok(Fake::new(entered_tx, release)),
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        move || {
            let _ = notify_tx.send(());
        },
    )
    .unwrap();
    notify.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();

    assert!(app.refresh(0));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    assert!(app.refresh(1)); // Queued behind the running request.
    assert!(app.select_student("b"));
    assert!(app.refresh(1)); // Reuses the vacated slot without waiting on A.
    assert!(matches!(app.data(&0), View::Idle));
    assert!(matches!(
        app.data(&1),
        View::Loading {
            previous: None,
            preview: None
        }
    ));

    release_tx.send(()).unwrap();
    notify.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(matches!(
        app.data(&1),
        View::Loading {
            previous: None,
            preview: None
        }
    ));
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "b");

    release_tx.send(()).unwrap();
    notify.recv_timeout(Duration::from_secs(2)).unwrap();
    app.poll();
    assert!(matches!(app.data(&1), View::Ready(value) if value == "b"));
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));
}
