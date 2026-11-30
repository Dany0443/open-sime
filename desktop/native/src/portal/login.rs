//! Login sequence shared by the native app and its test transport.

use std::{collections::HashSet, time::Duration};

use super::{
    PortalSession, PortalTransport, Role,
    apex::json_string,
    client::{PortalClient, PortalDocuments, PortalHttp},
};

pub(super) mod redirect;
pub use redirect::{DashboardRedirect, parse_redirect};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginError {
    InvalidCredentials,
    Rejected,
    UnexpectedResponse,
    UnverifiedDashboard,
    SavedSessionExpired,
    SavedSessionUnreachable,
    RateLimited { retry_after: Duration },
    Unavailable,
}

/// Required hidden fields parsed from the portal login dialog. The transport
/// resolves and validates the dialog's form action separately.
pub struct LoginFields<'a> {
    pub flow: &'a str,
    pub step: &'a str,
    pub instance: &'a str,
    pub submission: &'a str,
    pub salt: &'a str,
    pub protected: &'a str,
    pub reload: Option<&'a str>,
    pub role_checksum: Option<&'a str>,
    pub role_name_checksum: Option<&'a str>,
}

/// Contains a password and session fields. Do not log or persist it.
pub struct LoginForm([(&'static str, String); 7]);

impl LoginForm {
    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.0
    }
}

impl LoginFields<'_> {
    pub fn form(
        &self,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<LoginForm, LoginError> {
        let username = checked_username(username, password)?;
        if [self.flow, self.step, self.instance, self.submission]
            .iter()
            .any(|field| field.is_empty() || !field.bytes().all(|byte| byte.is_ascii_digit()))
            || self.salt.trim().is_empty()
        {
            return Err(LoginError::UnexpectedResponse);
        }
        let (role_value, role_name) = match role {
            Role::Parent => ("1", "Autentificare părinte"),
            Role::Student => ("2", "Autentificare elev"),
        };
        let checksum = |value: Option<&str>| value.map_or_else(|| "null".to_owned(), json_string);
        let body = format!(
            concat!(
                r#"{{"salt":{},"pageItems":{{"itemsToSubmit":["#,
                r#"{{"n":"P101_USER_TYPE","v":{},"ck":{}}},"#,
                r#"{{"n":"P101_USER_TYPE_NAME","v":{},"ck":{}}},"#,
                r#"{{"n":"P101_USERNAME","v":{}}},{{"n":"P101_PASSWORD","v":{}}}],"#,
                r#""protected":{},"rowVersion":"","formRegionChecksums":[]}}}}"#,
            ),
            json_string(self.salt),
            json_string(role_value),
            checksum(self.role_checksum),
            json_string(role_name),
            checksum(self.role_name_checksum),
            json_string(username),
            json_string(password),
            json_string(self.protected),
        );
        let reload = self.reload.filter(|value| !value.is_empty()).unwrap_or("S");
        Ok(LoginForm([
            ("p_flow_id", self.flow.to_owned()),
            ("p_flow_step_id", self.step.to_owned()),
            ("p_instance", self.instance.to_owned()),
            ("p_page_submission_id", self.submission.to_owned()),
            ("p_request", "LOGIN".to_owned()),
            ("p_reload_on_submit", reload.to_owned()),
            ("p_json", body),
        ]))
    }
}

pub struct Student {
    pub id: String,
    pub name: Option<String>,
}

/// Ownership evidence parsed from the authenticated landing dashboard.
pub struct Landing {
    pub student: Option<Student>,
    pub parent_links: Vec<Student>,
}

/// One transport instance owns the temporary cookie jar for the entire attempt.
/// The implementation must validate every destination and redirect before sending
/// a request, including the form action before forwarding credentials.
pub trait LoginTransport: PortalTransport {
    type Dialog;
    type Form;
    type Redirect;

    fn public_entry(&mut self, role: Role) -> Result<Self::Dialog, LoginError>;
    fn login_form(&mut self, dialog: Self::Dialog) -> Result<Self::Form, LoginError>;
    fn submit(
        &mut self,
        form: Self::Form,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<Self::Redirect, LoginError>;
    fn landing(&mut self, redirect: Self::Redirect) -> Result<Landing, LoginError>;
}

pub struct SignedIn<T: PortalTransport> {
    pub(crate) role: Role,
    pub initial_student: String,
    pub students: Vec<Student>,
    pub session: PortalSession<T>,
}

/// Use a new transport per attempt. Failure drops it along with any cookies.
/// Credentials are borrowed for the submission and never stored in the session.
pub fn sign_in<T: LoginTransport>(
    mut transport: T,
    role: Role,
    username: &str,
    password: &str,
) -> Result<SignedIn<T>, LoginError> {
    let username = checked_username(username, password)?;

    let dialog = transport.public_entry(role)?;
    let form = transport.login_form(dialog)?;
    let redirect = transport.submit(form, role, username, password)?;
    let landing = transport.landing(redirect)?;
    finish_sign_in(transport, role, landing)
}

pub(super) fn restore<H: PortalHttp, D: PortalDocuments>(
    mut transport: PortalClient<H, D>,
    role: Role,
    redirect: DashboardRedirect,
    previous_students: &[String],
) -> Result<SignedIn<PortalClient<H, D>>, LoginError> {
    let landing = transport
        .load_landing(redirect, true)
        .map_err(|error| match error {
            LoginError::Unavailable => LoginError::SavedSessionUnreachable,
            error => error,
        })?;
    let student = landing
        .student
        .as_ref()
        .ok_or(LoginError::UnverifiedDashboard)?;
    // The saved roster starts with the original dashboard ID. Other entries
    // come from the authenticated parent chooser and may use navigation IDs.
    let saved_child_matches = matches!(role, Role::Parent)
        && previous_students
            .iter()
            .skip(1)
            .any(|saved| transport.matches_landing_student(saved));
    if !previous_students.contains(&student.id) && !saved_child_matches {
        return Err(LoginError::UnverifiedDashboard);
    }
    finish_sign_in(transport, role, landing)
}

fn finish_sign_in<T: LoginTransport>(
    transport: T,
    role: Role,
    landing: Landing,
) -> Result<SignedIn<T>, LoginError> {
    let initial = landing
        .student
        .filter(|student| !student.id.trim().is_empty())
        .ok_or(LoginError::UnverifiedDashboard)?;
    let initial_student = initial.id.clone();
    let mut students = vec![initial];
    if matches!(role, Role::Parent) {
        let mut seen = HashSet::from([initial_student.clone()]);
        students.extend(landing.parent_links.into_iter().filter_map(|student| {
            // The authenticated landing entry wins over navigation aliases.
            (!student.id.trim().is_empty() && seen.insert(student.id.clone())).then_some(student)
        }));
    }
    let session = PortalSession::new(
        transport,
        role,
        &initial_student,
        students.iter().skip(1).map(|student| student.id.as_str()),
    );
    Ok(SignedIn {
        role,
        initial_student,
        students,
        session,
    })
}

fn checked_username<'a>(username: &'a str, password: &str) -> Result<&'a str, LoginError> {
    let username = username.trim();
    if username.is_empty()
        || password.is_empty()
        || username.encode_utf16().take(129).count() > 128
        || password.encode_utf16().take(257).count() > 256
    {
        return Err(LoginError::InvalidCredentials);
    }

    Ok(username)
}
