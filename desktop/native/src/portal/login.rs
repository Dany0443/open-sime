//! Login sequence shared by the native app and its test transport.

use std::time::Duration;

use super::{PortalSession, PortalTransport, Role};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginError {
    InvalidCredentials,
    Rejected,
    UnexpectedResponse,
    UnverifiedDashboard,
    RateLimited { retry_after: Duration },
    Unavailable,
}

/// Ownership evidence parsed from the authenticated landing dashboard.
pub struct Landing {
    pub student: Option<String>,
    pub parent_links: Vec<String>,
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

pub struct SignedIn<T> {
    pub initial_student: String,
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
    let username = username.trim();
    if username.is_empty()
        || password.is_empty()
        || username.encode_utf16().take(129).count() > 128
        || password.encode_utf16().take(257).count() > 256
    {
        return Err(LoginError::InvalidCredentials);
    }

    let dialog = transport.public_entry(role)?;
    let form = transport.login_form(dialog)?;
    let redirect = transport.submit(form, role, username, password)?;
    let landing = transport.landing(redirect)?;
    let initial_student = landing
        .student
        .filter(|student| !student.trim().is_empty())
        .ok_or(LoginError::UnverifiedDashboard)?;
    let session = PortalSession::new(
        transport,
        role,
        &initial_student,
        landing.parent_links.iter().map(String::as_str),
    );
    Ok(SignedIn {
        initial_student,
        session,
    })
}
