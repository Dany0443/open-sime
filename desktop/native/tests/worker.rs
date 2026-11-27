use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use open_sime_native::{
    StudentData, View,
    portal::{
        Dashboard, PortalTransport, Role, SessionError,
        login::{Landing, LoginError, LoginTransport},
    },
    worker::{AgendaTransport, Event, Worker},
};

struct Fake {
    entered: mpsc::Sender<String>,
    release: mpsc::Receiver<()>,
}

impl PortalTransport for Fake {
    type Page = String;

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<String>, SessionError> {
        Ok(Dashboard {
            student: Some(student.into()),
            page: student.into(),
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
            student: Some("a".into()),
            parent_links: vec!["b".into()],
        })
    }
}

impl AgendaTransport for Fake {
    type Query = ();
    type Data = String;

    fn load(&mut self, page: &String, _: ()) -> Result<String, SessionError> {
        self.entered.send(page.clone()).unwrap();
        self.release.recv().unwrap();
        Ok(page.clone())
    }
}

fn setup() -> (Worker<Fake>, mpsc::Receiver<String>, mpsc::Sender<()>) {
    let (entered, entered_rx) = mpsc::channel();
    let (release_tx, release) = mpsc::channel();
    let worker = Worker::start(
        move || Ok(Fake { entered, release }),
        Role::Parent,
        "synthetic-user".into(),
        "synthetic-password".into(),
        || {},
    )
    .unwrap();
    (worker, entered_rx, release_tx)
}

fn next_event(worker: &Worker<Fake>) -> Event<String> {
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
        initial_student,
        students,
    } = next_event(&worker)
    else {
        panic!("expected sign-in");
    };
    assert_eq!(initial_student, "a");
    assert_eq!(students, ["a", "b"]);

    let mut data = StudentData::default();
    data.select("a");
    assert!(worker.load(data.begin().unwrap(), "a".into(), ()).is_ok());
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    data.select("b");
    assert!(worker.load(data.begin().unwrap(), "b".into(), ()).is_ok());
    assert!(matches!(entered.try_recv(), Err(mpsc::TryRecvError::Empty)));

    release.send(()).unwrap();
    let Event::Loaded {
        request,
        student,
        result,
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
    assert!(worker.load(data.begin().unwrap(), "a".into(), ()).is_ok());
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    data.select("b");
    assert!(worker.load(data.begin().unwrap(), "b".into(), ()).is_ok());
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
    use open_sime_native::LoadError;

    let (worker, entered, release) = setup();
    assert!(matches!(next_event(&worker), Event::SignedIn { .. }));
    let mut first = StudentData::<String>::default();
    first.select("a");
    assert!(worker.load(first.begin().unwrap(), "a".into(), ()).is_ok());
    assert_eq!(entered.recv_timeout(Duration::from_secs(2)).unwrap(), "a");
    assert!(worker.load(first.begin().unwrap(), "a".into(), ()).is_ok());

    let mut current = StudentData::<String>::default();
    current.select("b");
    let Err((ticket, error)) = worker.load(current.begin().unwrap(), "b".into(), ()) else {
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
