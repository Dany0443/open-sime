//! Direct portal request sequencing over a single authenticated HTTP client.

use std::{collections::HashMap, time::Duration};

use super::{
    Dashboard, PortalTransport, Role, SessionError,
    destination::PortalUrl,
    identity::StudentIdentity,
    login::{
        DashboardRedirect, Landing, LoginError, LoginForm, LoginTransport, Student, parse_redirect,
    },
};

pub struct Response {
    pub destination: PortalUrl,
    pub body: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HttpError {
    Unavailable,
    Unexpected,
    Expired,
    RateLimited(Duration),
}

/// Implementations own the cookie jar and validate every redirect. A POST
/// with credentials may never be replayed to a different destination.
pub trait PortalHttp {
    fn get(&mut self, url: &PortalUrl) -> Result<Response, HttpError>;
    fn post_login(
        &mut self,
        url: &PortalUrl,
        referer: &PortalUrl,
        form: &LoginForm,
    ) -> Result<Response, HttpError>;
}

pub struct NavigationLink {
    pub student: Student,
    /// The checksummed link from the authenticated account's student menu.
    pub href: String,
}

pub struct ParsedDashboard {
    pub student: Student,
    pub current_navigation: Option<String>,
    pub navigation: Vec<NavigationLink>,
}

pub trait PortalDocuments {
    fn dialog_link(&self, public: &str, role: Role) -> Result<String, LoginError>;
    fn login_form(
        &self,
        dialog: &str,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<(String, LoginForm), LoginError>;
    fn redirect_field(&self, response: &str) -> Result<String, LoginError>;
    fn dashboard(&self, body: &str) -> Result<ParsedDashboard, SessionError>;
}

pub struct StudentPage {
    pub response: Response,
    pub student: String,
    pub raw_student: String,
}

pub struct PortalClient<H, D> {
    http: H,
    documents: D,
    active: Option<ActivePortal>,
}

struct ActivePortal {
    redirect: DashboardRedirect,
    identities: StudentIdentity,
    links: HashMap<String, PortalUrl>,
    current: Option<String>,
    first_page: Option<StudentPage>,
}

impl<H, D> PortalClient<H, D> {
    pub fn new(http: H, documents: D) -> Self {
        Self {
            http,
            documents,
            active: None,
        }
    }
}

impl<H: PortalHttp, D: PortalDocuments> LoginTransport for PortalClient<H, D> {
    type Dialog = PortalUrl;
    type Form = Response;
    type Redirect = DashboardRedirect;

    fn public_entry(&mut self, role: Role) -> Result<PortalUrl, LoginError> {
        let url = PortalUrl::parse("/ords/r/agenda/main/public")
            .map_err(|_| LoginError::UnexpectedResponse)?;
        let response = self.http.get(&url).map_err(login_error)?;
        let dialog = self.documents.dialog_link(&response.body, role)?;
        PortalUrl::parse(&dialog).map_err(|_| LoginError::UnexpectedResponse)
    }

    fn login_form(&mut self, dialog: PortalUrl) -> Result<Response, LoginError> {
        self.http.get(&dialog).map_err(login_error)
    }

    fn submit(
        &mut self,
        dialog: Response,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<DashboardRedirect, LoginError> {
        let (action, form) = self
            .documents
            .login_form(&dialog.body, role, username, password)?;
        let action = PortalUrl::form_action(&action).map_err(|_| LoginError::UnexpectedResponse)?;
        let response = self
            .http
            .post_login(&action, &dialog.destination, &form)
            .map_err(login_error)?;
        parse_redirect(&self.documents.redirect_field(&response.body)?)
    }

    fn landing(&mut self, redirect: DashboardRedirect) -> Result<Landing, LoginError> {
        let response = self.http.get(redirect.endpoint()).map_err(login_error)?;
        let parsed = self
            .documents
            .dashboard(&response.body)
            .map_err(|error| match error {
                SessionError::RateLimited { retry_after } => {
                    LoginError::RateLimited { retry_after }
                }
                _ => LoginError::UnverifiedDashboard,
            })?;
        let identities = StudentIdentity::from_landing(
            &parsed.student.id,
            parsed.current_navigation.as_deref(),
            parsed
                .navigation
                .iter()
                .map(|link| link.student.id.as_str()),
        )
        .map_err(|_| LoginError::UnverifiedDashboard)?;
        let current = identities
            .canonical(&parsed.student.id)
            .ok_or(LoginError::UnverifiedDashboard)?
            .to_owned();
        let mut links = HashMap::new();
        let mut parent_links = Vec::new();
        for link in parsed.navigation {
            let Some(id) = identities.canonical(&link.student.id) else {
                continue;
            };
            let Ok(url) = PortalUrl::parse(&link.href) else {
                continue;
            };
            // The document adapter extracts only checksummed student links.
            if let std::collections::hash_map::Entry::Vacant(slot) = links.entry(id.to_owned()) {
                slot.insert(url);
                if id != current {
                    parent_links.push(Student {
                        id: id.to_owned(),
                        name: link.student.name,
                    });
                }
            }
        }
        let raw_student = parsed.student.id;
        let first_page = StudentPage {
            response,
            student: current.clone(),
            raw_student,
        };
        let student = Student {
            id: current.clone(),
            name: parsed.student.name,
        };
        self.active = Some(ActivePortal {
            redirect,
            identities,
            links,
            current: Some(current),
            first_page: Some(first_page),
        });
        Ok(Landing {
            student: Some(student),
            parent_links,
        })
    }
}

impl<H: PortalHttp, D: PortalDocuments> PortalTransport for PortalClient<H, D> {
    type Page = StudentPage;

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<StudentPage>, SessionError> {
        let active = self.active.as_mut().ok_or(SessionError::Expired)?;
        let Some(requested) = active.identities.canonical(student).map(str::to_owned) else {
            return Err(SessionError::UnauthorizedStudent);
        };
        if let Some(page) = active.first_page.take()
            && page.student == requested
        {
            return Ok(Dashboard {
                student: Some(requested),
                page,
            });
        }
        let is_current = active.current.as_deref() == Some(&requested);
        let url = if is_current {
            active.redirect.endpoint()
        } else {
            active
                .links
                .get(&requested)
                .ok_or(SessionError::UnauthorizedStudent)?
        };
        active.current = None;
        let response = self.http.get(url).map_err(session_error)?;
        let parsed = self.documents.dashboard(&response.body)?;
        let owner = active.identities.verify(
            &requested,
            &parsed.student.id,
            parsed.current_navigation.as_deref(),
        )?;
        active.current = Some(owner.clone());
        let page = StudentPage {
            response,
            student: owner.clone(),
            raw_student: parsed.student.id,
        };
        Ok(Dashboard {
            student: Some(owner),
            page,
        })
    }
}

fn login_error(error: HttpError) -> LoginError {
    match error {
        HttpError::Unavailable => LoginError::Unavailable,
        HttpError::Expired | HttpError::Unexpected => LoginError::UnexpectedResponse,
        HttpError::RateLimited(retry_after) => LoginError::RateLimited { retry_after },
    }
}

fn session_error(error: HttpError) -> SessionError {
    match error {
        HttpError::Unavailable => SessionError::Unavailable,
        HttpError::Expired => SessionError::Expired,
        HttpError::Unexpected => SessionError::IncompleteDashboard,
        HttpError::RateLimited(retry_after) => SessionError::RateLimited { retry_after },
    }
}
