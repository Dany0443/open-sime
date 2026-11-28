//! Optional portal session persistence. Only the platform store holds the key.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use cookie_store::{Cookie, CookieStore};
use reqwest::Url;
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{
    Role,
    client::PortalClient,
    documents::Documents,
    http::Https,
    login::{self, DashboardRedirect, LoginError, SignedIn, redirect::dashboard_redirect},
};

const SNAPSHOT_CONTEXT: &[u8] = b"md.sime.opensime.native/portal-session/v1";
const MAX_SNAPSHOT: usize = 64 * 1024;
const MAX_AGE: u64 = 7 * 24 * 60 * 60;
const KEY_LEN: usize = 32;

type Portal = PortalClient<Https, Documents>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotError {
    Invalid,
    Unavailable,
}

#[derive(Serialize)]
struct SnapshotRef<'a> {
    created: u64,
    role: Role,
    endpoint: &'a str,
    students: &'a [&'a str],
    cookies: Vec<&'a Cookie<'static>>,
}

#[derive(Deserialize)]
struct Snapshot {
    created: u64,
    role: Role,
    endpoint: String,
    students: Vec<String>,
    cookies: CookieStore,
}

struct Restored {
    role: Role,
    redirect: DashboardRedirect,
    students: Vec<String>,
    cookies: CookieStore,
}

/// Saves only verified session material after an explicit opt-in.
pub fn save(path: &Path, signed: &SignedIn<Portal>) -> Result<(), SnapshotError> {
    let created = now()?;
    let (http, redirect) = signed
        .session
        .transport()
        .session_material()
        .ok_or(SnapshotError::Invalid)?;
    let students = signed
        .students
        .iter()
        .map(|student| student.id.as_str())
        .collect::<Vec<_>>();
    let key = os_key(true)?;
    let bytes = http
        .with_cookie_store(|store| {
            seal(
                &key,
                created,
                signed.role,
                redirect.endpoint().as_str(),
                &students,
                store,
            )
        })
        .ok_or(SnapshotError::Unavailable)??;
    write_snapshot(path, &bytes).map_err(|_| SnapshotError::Unavailable)
}

/// Rechecks the portal before exposing any account or student state.
pub fn resume(path: &Path) -> Result<SignedIn<Portal>, LoginError> {
    let source = File::open(path).map_err(|_| LoginError::Unavailable)?;
    let mut bytes = Vec::new();
    source
        .take((MAX_SNAPSHOT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| LoginError::Unavailable)?;
    let restored = now()
        .and_then(|now| os_key(false).and_then(|key| open(&key, now, bytes)))
        .map_err(|error| match error {
            SnapshotError::Invalid => LoginError::UnverifiedDashboard,
            SnapshotError::Unavailable => LoginError::Unavailable,
        });
    restored.and_then(|restored| {
        let portal = PortalClient::new(Https::with_cookies(restored.cookies)?, Documents);
        login::restore(portal, restored.role, restored.redirect, &restored.students)
    })
}

pub fn forget(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn now() -> Result<u64, SnapshotError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|_| SnapshotError::Unavailable)
}

fn os_key(create: bool) -> Result<Zeroizing<[u8; KEY_LEN]>, SnapshotError> {
    let entry = keyring::Entry::new("md.sime.opensime.native", "portal-session-key-v1")
        .map_err(|_| SnapshotError::Unavailable)?;
    match entry.get_secret() {
        Ok(bytes) => {
            let bytes = Zeroizing::new(bytes);
            let key = bytes
                .as_slice()
                .try_into()
                .map_err(|_| SnapshotError::Invalid)?;
            Ok(Zeroizing::new(key))
        }
        Err(keyring::Error::NoEntry) if create => {
            let mut key = Zeroizing::new([0; KEY_LEN]);
            SystemRandom::new()
                .fill(key.as_mut())
                .map_err(|_| SnapshotError::Unavailable)?;
            entry
                .set_secret(key.as_ref())
                .map_err(|_| SnapshotError::Unavailable)?;
            Ok(key)
        }
        Err(keyring::Error::NoEntry) => Err(SnapshotError::Invalid),
        Err(_) => Err(SnapshotError::Unavailable),
    }
}

fn resume_target(endpoint: &str) -> Result<(DashboardRedirect, Url), SnapshotError> {
    let redirect = dashboard_redirect(endpoint).map_err(|_| SnapshotError::Invalid)?;
    let url = Url::parse(redirect.endpoint().as_str()).map_err(|_| SnapshotError::Invalid)?;
    // The verified pretty-URL landing route is the only persisted target.
    if url.path() != "/ords/r/agenda/main/main-page" {
        return Err(SnapshotError::Invalid);
    }
    Ok((redirect, url))
}

fn aead_key(bytes: &[u8; KEY_LEN]) -> Result<LessSafeKey, SnapshotError> {
    UnboundKey::new(&AES_256_GCM, bytes)
        .map(LessSafeKey::new)
        .map_err(|_| SnapshotError::Invalid)
}

fn seal(
    key: &[u8; KEY_LEN],
    created: u64,
    role: Role,
    endpoint: &str,
    students: &[&str],
    store: &CookieStore,
) -> Result<Vec<u8>, SnapshotError> {
    let (_, url) = resume_target(endpoint)?;
    if students.is_empty() || store.get_request_values(&url).next().is_none() {
        return Err(SnapshotError::Invalid);
    }
    let snapshot = SnapshotRef {
        created,
        role,
        endpoint,
        students,
        cookies: store.iter_unexpired().collect(),
    };
    let mut payload =
        Zeroizing::new(serde_json::to_vec(&snapshot).map_err(|_| SnapshotError::Invalid)?);
    if payload.len() + NONCE_LEN + AES_256_GCM.tag_len() > MAX_SNAPSHOT {
        return Err(SnapshotError::Invalid);
    }
    let mut nonce = [0; NONCE_LEN];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| SnapshotError::Unavailable)?;
    aead_key(key)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(SNAPSHOT_CONTEXT),
            &mut *payload,
        )
        .map_err(|_| SnapshotError::Invalid)?;
    let mut result = Vec::with_capacity(NONCE_LEN + payload.len());
    result.extend(nonce);
    result.extend(payload.iter());
    Ok(result)
}

fn open(key: &[u8; KEY_LEN], now: u64, sealed: Vec<u8>) -> Result<Restored, SnapshotError> {
    if sealed.len() > MAX_SNAPSHOT {
        return Err(SnapshotError::Invalid);
    }
    let mut sealed = Zeroizing::new(sealed);
    let Some((nonce, ciphertext)) = sealed.split_at_mut_checked(NONCE_LEN) else {
        return Err(SnapshotError::Invalid);
    };
    let plaintext = aead_key(key)?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| SnapshotError::Invalid)?,
            Aad::from(SNAPSHOT_CONTEXT),
            ciphertext,
        )
        .map_err(|_| SnapshotError::Invalid)?;
    let snapshot =
        serde_json::from_slice::<Snapshot>(plaintext).map_err(|_| SnapshotError::Invalid)?;
    if now
        .checked_sub(snapshot.created)
        .is_none_or(|age| age >= MAX_AGE)
        || snapshot.students.is_empty()
    {
        return Err(SnapshotError::Invalid);
    }
    let (redirect, url) = resume_target(&snapshot.endpoint)?;
    if snapshot.cookies.get_request_values(&url).next().is_none() {
        return Err(SnapshotError::Invalid);
    }
    Ok(Restored {
        role: snapshot.role,
        redirect,
        students: snapshot.students,
        cookies: snapshot.cookies,
    })
}

fn write_snapshot(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portal::{
        apex::AjaxRequest,
        client::{HttpError, PortalHttp, Response},
        destination::PortalUrl,
        login::LoginForm,
    };

    const HOME: &str = "https://agenda.sime.md/ords/r/agenda/main/main-page?session=12345";

    #[test]
    fn snapshot_preserves_cookie_scope_and_rejects_tampering() {
        let url = HOME.parse().unwrap();
        let mut cookies = CookieStore::default();
        cookies
            .parse("test=synthetic; Path=/ords; Secure; HttpOnly", &url)
            .unwrap();
        cookies
            .parse("elsewhere=synthetic; Path=/other; Secure", &url)
            .unwrap();
        let key = [12; 32];
        let mut sealed = seal(&key, 1000, Role::Parent, HOME, &["synthetic-id"], &cookies).unwrap();
        assert!(
            !sealed
                .windows(b"synthetic".len())
                .any(|window| window == b"synthetic")
        );
        let restored = open(&key, 1001, sealed.clone()).unwrap();
        assert!(matches!(restored.role, Role::Parent));
        assert_eq!(restored.redirect.endpoint().as_str(), HOME);
        assert_eq!(
            restored
                .cookies
                .get_request_values(&url)
                .collect::<Vec<_>>(),
            [("test", "synthetic")]
        );
        sealed[20] ^= 1;
        assert!(matches!(
            open(&key, 1001, sealed),
            Err(SnapshotError::Invalid)
        ));
    }

    struct LandingOnly(Option<&'static str>);

    impl PortalHttp for LandingOnly {
        fn get(&mut self, url: &PortalUrl) -> Result<Response, HttpError> {
            assert!(url.as_str() == HOME);
            Ok(Response {
                destination: PortalUrl::parse(HOME).unwrap(),
                body: self.0.ok_or(HttpError::Unavailable)?.to_owned(),
            })
        }

        fn post_login(
            &mut self,
            _: &PortalUrl,
            _: &PortalUrl,
            _: &LoginForm,
        ) -> Result<Response, HttpError> {
            panic!("restoration must never submit a login form")
        }

        fn post_ajax(&mut self, _: &AjaxRequest, _: &PortalUrl) -> Result<Response, HttpError> {
            panic!("restoration must not request grades or schedules before verification")
        }
    }

    #[test]
    fn restore_rechecks_the_current_child_with_the_portal_before_signing_in() {
        let first = include_str!(
            "../../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
        );
        let second = include_str!(
            "../../../../android/app/src/test/resources/fixtures/portal/dashboard_student_b_sanitized.html"
        );
        let restore = |html, previous: &[&str]| {
            login::restore(
                PortalClient::new(LandingOnly(Some(html)), Documents),
                Role::Parent,
                dashboard_redirect(HOME).unwrap(),
                &previous.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
            )
        };
        let a = restore(first, &["id_101", "id_201"]).unwrap();
        let b = restore(second, &["id_101", "id_201"]).unwrap();
        assert!(matches!(a.role, Role::Parent));
        assert!(matches!(b.role, Role::Parent));
        assert_eq!(a.initial_student, "id_101");
        assert_eq!(b.initial_student, "id_201");
        assert_eq!(b.students.len(), 2);
        assert!(matches!(
            restore(second, &["id_101"]),
            Err(LoginError::UnverifiedDashboard)
        ));
        let login_page = include_str!(
            "../../../../android/app/src/test/resources/fixtures/portal/login_dialog_valid.html"
        );
        assert!(matches!(
            restore(login_page, &["id_101", "id_201"]),
            Err(LoginError::SavedSessionExpired)
        ));
    }

    #[test]
    fn restoration_distinguishes_an_unreachable_portal() {
        assert!(matches!(
            login::restore(
                PortalClient::new(LandingOnly(None), Documents),
                Role::Student,
                dashboard_redirect(HOME).unwrap(),
                &["synthetic-id".to_owned()],
            ),
            Err(LoginError::SavedSessionUnreachable)
        ));
    }

    #[test]
    fn invalid_persistence_never_produces_a_resumable_session() {
        let mut cookies = CookieStore::default();
        let url = HOME.parse().unwrap();
        let key = [12; 32];
        let students = ["synthetic-id"];
        assert!(seal(&key, 1000, Role::Student, HOME, &students, &cookies).is_err());
        cookies
            .parse("test=synthetic; Path=/ords; Secure", &url)
            .unwrap();
        let sealed = seal(&key, 1000, Role::Student, HOME, &students, &cookies).unwrap();
        assert!(matches!(
            open(&key, 999, sealed.clone()),
            Err(SnapshotError::Invalid)
        ));
        assert!(matches!(
            open(&key, 1000 + MAX_AGE, sealed),
            Err(SnapshotError::Invalid)
        ));
        assert!(
            seal(
                &key,
                1000,
                Role::Student,
                "https://other.invalid/ords/main-page?session=12345",
                &students,
                &cookies
            )
            .is_err()
        );
    }
}
