//! Optional portal session persistence. Only the platform store holds the key.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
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

// Only the worker for this exact encrypted snapshot may refresh it. A second
// window can sign out or replace the account while a request is in flight.
pub(super) struct SavedSession {
    path: PathBuf,
    key: Zeroizing<[u8; KEY_LEN]>,
    endpoint: String,
    role: Role,
    students: Vec<String>,
    previous: Option<[u8; NONCE_LEN]>,
}

fn snapshot_lock(path: &Path) -> io::Result<File> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

impl SavedSession {
    pub(super) fn write(&mut self, store: &CookieStore) -> Result<(), SnapshotError> {
        let students = self.students.iter().map(String::as_str).collect::<Vec<_>>();
        let bytes = seal(
            &self.key,
            now()?,
            self.role,
            &self.endpoint,
            &students,
            store,
        )?;
        let directory = self.path.parent().ok_or(SnapshotError::Invalid)?;
        fs::create_dir_all(directory).map_err(|_| SnapshotError::Unavailable)?;
        let _lock = snapshot_lock(&self.path).map_err(|_| SnapshotError::Unavailable)?;
        if let Some(expected) = self.previous {
            let mut current = [0; NONCE_LEN];
            File::open(&self.path)
                .and_then(|mut file| file.read_exact(&mut current))
                .map_err(|error| match error.kind() {
                    io::ErrorKind::NotFound | io::ErrorKind::UnexpectedEof => {
                        SnapshotError::Invalid
                    }
                    _ => SnapshotError::Unavailable,
                })?;
            if current != expected {
                return Err(SnapshotError::Invalid);
            }
        }
        write_snapshot(&self.path, &bytes).map_err(|_| SnapshotError::Unavailable)?;
        self.previous = Some(bytes[..NONCE_LEN].try_into().unwrap());
        Ok(())
    }
}

/// Saves only verified session material when session persistence is enabled.
pub fn save(path: &Path, signed: &SignedIn<Portal>) -> Result<(), SnapshotError> {
    track_session(path, signed, os_key(true)?, None)
}

fn track_session(
    path: &Path,
    signed: &SignedIn<Portal>,
    key: Zeroizing<[u8; KEY_LEN]>,
    previous: Option<[u8; NONCE_LEN]>,
) -> Result<(), SnapshotError> {
    let (http, redirect) = signed
        .session
        .transport()
        .session_material()
        .ok_or(SnapshotError::Invalid)?;
    http.remember(SavedSession {
        path: path.to_owned(),
        key,
        role: signed.role,
        endpoint: redirect.endpoint().as_str().to_owned(),
        students: signed
            .students
            .iter()
            .map(|student| student.id.clone())
            .collect(),
        previous,
    })
}

/// Rechecks the portal before exposing any account or student state.
pub fn resume(path: &Path) -> Result<SignedIn<Portal>, LoginError> {
    let source = File::open(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => LoginError::SavedSessionExpired,
        _ => LoginError::SavedSessionUnreachable,
    })?;
    let mut bytes = Vec::new();
    source
        .take((MAX_SNAPSHOT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| match error.kind() {
            io::ErrorKind::IsADirectory => LoginError::UnverifiedDashboard,
            _ => LoginError::SavedSessionUnreachable,
        })?;
    let unavailable = |error| match error {
        SnapshotError::Invalid => LoginError::UnverifiedDashboard,
        SnapshotError::Unavailable => LoginError::SavedSessionUnreachable,
    };
    let previous = bytes
        .first_chunk::<NONCE_LEN>()
        .copied()
        .ok_or(LoginError::UnverifiedDashboard)?;
    let key = os_key(false).map_err(unavailable)?;
    let restored = open(&key, now().map_err(unavailable)?, bytes).map_err(unavailable)?;
    let portal = PortalClient::new(Https::with_cookies(restored.cookies)?, Documents);
    let signed = login::restore(portal, restored.role, restored.redirect, &restored.students)?;
    // The verified landing response may have rotated the session cookie.
    // A disk failure after successful verification must not trigger another portal request.
    if let Err(SnapshotError::Invalid) = track_session(path, &signed, key, Some(previous)) {
        return Err(LoginError::UnverifiedDashboard);
    }
    Ok(signed)
}

pub fn forget(path: &Path) -> io::Result<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    let _lock = snapshot_lock(path)?;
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
    key_from_entry(&entry, create)
}

fn key_from_entry(
    entry: &keyring::Entry,
    create: bool,
) -> Result<Zeroizing<[u8; KEY_LEN]>, SnapshotError> {
    let key = match entry.get_secret() {
        Ok(bytes) => decode_os_key(Zeroizing::new(bytes)),
        Err(keyring::Error::NoEntry) => Err(SnapshotError::Invalid),
        Err(_) => Err(SnapshotError::Unavailable),
    };
    if !matches!(key, Err(SnapshotError::Invalid)) || !create {
        return key;
    }
    // Older builds can leave an empty wallet entry. Only a verified, opted-in
    // sign-in may replace an unusable key; restoration remains read-only.
    let mut key = Zeroizing::new([0; KEY_LEN]);
    SystemRandom::new()
        .fill(key.as_mut())
        .map_err(|_| SnapshotError::Unavailable)?;
    // Secret Service labels a keyring entry as text/plain. KDE rejects
    // binary data with that MIME type, so store the key as ASCII.
    let encoded = encode_os_key(&key);
    entry
        .set_secret(encoded.as_ref())
        .map_err(|_| SnapshotError::Unavailable)?;
    let stored = entry
        .get_secret()
        .map(Zeroizing::new)
        .map_err(|_| SnapshotError::Unavailable)?;
    if stored.as_slice() != encoded.as_slice() {
        return Err(SnapshotError::Unavailable);
    }
    Ok(key)
}

fn encode_os_key(key: &[u8; KEY_LEN]) -> Zeroizing<[u8; KEY_LEN * 2]> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = Zeroizing::new([0; KEY_LEN * 2]);
    for (pair, &byte) in encoded.as_chunks_mut::<2>().0.iter_mut().zip(key) {
        pair[0] = HEX[usize::from(byte >> 4)];
        pair[1] = HEX[usize::from(byte & 0x0f)];
    }
    encoded
}

fn decode_os_key(bytes: Zeroizing<Vec<u8>>) -> Result<Zeroizing<[u8; KEY_LEN]>, SnapshotError> {
    if let Ok(legacy) = bytes.as_slice().try_into() {
        return Ok(Zeroizing::new(legacy));
    }
    if bytes.len() != KEY_LEN * 2 {
        return Err(SnapshotError::Invalid);
    }
    let mut key = Zeroizing::new([0; KEY_LEN]);
    let hex = |byte: u8| {
        char::from(byte)
            .to_digit(16)
            .map(|digit| digit as u8)
            .ok_or(SnapshotError::Invalid)
    };
    for (byte, pair) in key.iter_mut().zip(bytes.as_chunks::<2>().0) {
        *byte = hex(pair[0])? << 4 | hex(pair[1])?;
    }
    Ok(key)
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
    let mut nonce = [0; 8];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| io::Error::other("could not create a temporary session name"))?;
    let temporary = path.with_extension(format!("{:016x}.tmp", u64::from_ne_bytes(nonce)));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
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
    fn saving_repairs_empty_wallet_entry_without_rotating_a_valid_key() {
        let entry =
            keyring::Entry::new_with_credential(Box::<keyring::mock::MockCredential>::default());
        entry.set_secret(b"").unwrap();
        assert!(matches!(
            key_from_entry(&entry, false),
            Err(SnapshotError::Invalid)
        ));
        assert!(entry.get_secret().unwrap().is_empty());

        let key = key_from_entry(&entry, true).unwrap();
        assert_eq!(entry.get_secret().unwrap(), encode_os_key(&key).as_slice());
        assert_eq!(*key_from_entry(&entry, false).unwrap(), *key);
        assert_eq!(*key_from_entry(&entry, true).unwrap(), *key);

        let mock = entry
            .get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap();
        mock.set_error(keyring::Error::NoStorageAccess(Box::new(io::Error::from(
            io::ErrorKind::PermissionDenied,
        ))));
        assert!(matches!(
            key_from_entry(&entry, true),
            Err(SnapshotError::Unavailable)
        ));
        assert_eq!(*key_from_entry(&entry, false).unwrap(), *key);
    }

    #[test]
    fn keyring_representation_is_ascii_and_reads_legacy_binary_keys() {
        let key = std::array::from_fn(|index| (index as u8).wrapping_mul(13));
        assert!(std::str::from_utf8(&key).is_err());
        let encoded = encode_os_key(&key);
        assert!(encoded.iter().all(u8::is_ascii_hexdigit));
        for stored in [encoded.to_vec(), key.to_vec()] {
            assert_eq!(*decode_os_key(Zeroizing::new(stored)).unwrap(), key);
        }
        assert!(decode_os_key(Zeroizing::new(vec![b'x'; KEY_LEN * 2])).is_err());
        assert!(decode_os_key(Zeroizing::new(vec![0; KEY_LEN - 1])).is_err());
    }

    #[test]
    fn rotated_cookies_survive_restart_and_stale_writers_cannot_restore_an_account() {
        let directory = std::env::temp_dir().join(format!("sime-rotation-{}", std::process::id()));
        let path = directory.join("session.enc");
        let url = HOME.parse().unwrap();
        let mut cookies = CookieStore::default();
        cookies
            .parse("test=first; Path=/ords; Secure", &url)
            .unwrap();
        let key = [12; KEY_LEN];
        let mut saved = SavedSession {
            path: path.clone(),
            key: Zeroizing::new(key),
            endpoint: HOME.into(),
            role: Role::Parent,
            students: vec!["id_101".into(), "id_601".into()],
            previous: None,
        };
        saved.write(&cookies).unwrap();
        cookies
            .parse("test=renewed; Path=/ords; Secure", &url)
            .unwrap();
        saved.write(&cookies).unwrap();
        let restored = open(&key, now().unwrap(), fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            restored.cookies.get_request_values(&url).next(),
            Some(("test", "renewed"))
        );
        assert_eq!(restored.students, ["id_101", "id_601"]);

        forget(&path).unwrap();
        assert!(saved.write(&cookies).is_err());
        assert!(!path.exists());
        let replacement = seal(
            &key,
            now().unwrap(),
            Role::Student,
            HOME,
            &["other"],
            &cookies,
        )
        .unwrap();
        write_snapshot(&path, &replacement).unwrap();
        assert!(saved.write(&cookies).is_err());
        assert_eq!(fs::read(&path).unwrap(), replacement);
        fs::remove_dir_all(directory).unwrap();
    }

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

    struct LandingOnly<'a>(Option<&'a str>);

    impl PortalHttp for LandingOnly<'_> {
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
            "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
        );
        let second = include_str!(
            "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_b_sanitized.html"
        );
        let restore = |html, previous: &[&str]| {
            login::restore(
                PortalClient::new(LandingOnly(Some(html)), Documents),
                Role::Parent,
                dashboard_redirect(HOME).unwrap(),
                &previous.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
            )
        };
        let a = restore(first, &["id_101"]).unwrap();
        let saved = a
            .students
            .iter()
            .map(|child| child.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(saved, ["id_101", "id_601"]);
        let missing_current_link = second.replace("data-current=\"true\"", "");
        assert!(matches!(
            restore(&missing_current_link, &saved),
            Err(LoginError::UnverifiedDashboard)
        ));
        let b = restore(second, &saved).unwrap();
        assert!(matches!(a.role, Role::Parent));
        assert!(matches!(b.role, Role::Parent));
        assert_eq!(a.initial_student, "id_101");
        assert_eq!(b.initial_student, "id_201");
        assert_eq!(b.students.len(), 2);
        let saved = b
            .students
            .iter()
            .map(|child| child.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(saved, ["id_201", "id_501"]);
        assert_eq!(restore(first, &saved).unwrap().initial_student, "id_101");
        assert!(matches!(
            restore(second, &["id_101"]),
            Err(LoginError::UnverifiedDashboard)
        ));
        assert!(matches!(
            restore(second, &["id_601"]),
            Err(LoginError::UnverifiedDashboard)
        ));
        let login_page = include_str!(
            "../../../android/app/src/test/resources/fixtures/portal/login_dialog_valid.html"
        );
        assert!(matches!(
            restore(login_page, &["id_101", "id_201"]),
            Err(LoginError::SavedSessionExpired)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn writing_a_snapshot_replaces_it_with_an_owner_only_file() {
        use std::os::unix::fs::PermissionsExt;

        let directory = std::env::temp_dir().join(format!(
            "sime-snapshot-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("session.enc");
        fs::write(&path, b"old ciphertext").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let stale = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&stale, b"interrupted ciphertext").unwrap();
        write_snapshot(&path, b"new ciphertext").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        let contents = fs::read(&path).unwrap();
        assert_eq!(fs::read(&stale).unwrap(), b"interrupted ciphertext");
        fs::remove_dir_all(&directory).unwrap();
        assert_eq!(contents, b"new ciphertext");
        assert_eq!(mode & 0o077, 0);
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
    fn restoration_can_retry_an_incomplete_dashboard_but_not_an_unknown_student() {
        let restore = |body, student: &str| {
            login::restore(
                PortalClient::new(LandingOnly(Some(body)), Documents),
                Role::Student,
                dashboard_redirect(HOME).unwrap(),
                &[student.to_owned()],
            )
        };
        assert!(matches!(
            restore("<html><body></body></html>", "id_101"),
            Err(LoginError::SavedSessionUnreachable)
        ));
        let dashboard = include_str!(
            "../../../android/app/src/test/resources/fixtures/portal/dashboard_student_a_sanitized.html"
        );
        assert_eq!(
            restore(dashboard, "id_101").unwrap().initial_student,
            "id_101"
        );
        assert!(matches!(
            restore(dashboard, "unrelated-id"),
            Err(LoginError::UnverifiedDashboard)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn temporarily_unreadable_session_storage_can_be_retried() {
        use std::os::unix::fs::PermissionsExt;

        let directory = std::env::temp_dir().join(format!(
            "sime-unreadable-snapshot-{}-{}",
            std::process::id(),
            now().unwrap()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("session.enc");
        fs::write(&path, b"synthetic").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        // Privileged test runners can still read mode 000. A regular desktop
        // process must retain the file and treat PermissionDenied as retryable.
        let inaccessible = matches!(File::open(&path), Err(error) if error.kind() == io::ErrorKind::PermissionDenied);
        if inaccessible {
            assert!(matches!(
                resume(&path),
                Err(LoginError::SavedSessionUnreachable)
            ));
        }
        fs::remove_dir_all(&directory).unwrap();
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
