//! HTTPS transport for an individual portal session.

use std::{
    io::Read,
    sync::{Arc, Mutex},
    time::Duration,
};

use cookie_store::CookieStore;
use reqwest::{
    Method, StatusCode, Url,
    blocking::{Client, RequestBuilder},
    header::{ACCEPT, HeaderValue, LOCATION, ORIGIN, REFERER, RETRY_AFTER},
    redirect::Policy,
};

use super::{
    apex::AjaxRequest,
    client::{HttpError, PortalHttp, Response},
    destination::{ORIGIN as PORTAL_ORIGIN, PortalUrl},
    login::{LoginError, LoginForm},
    remember::{SavedSession, SnapshotError},
};

const MAX_BODY: u64 = 8 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

pub struct Https {
    client: Client,
    cookies: Arc<SessionCookies>,
    saved_session: Mutex<Option<SavedSession>>,
}

struct SessionCookies(Mutex<CookieStore>);

impl reqwest::cookie::CookieStore for SessionCookies {
    fn set_cookies(&self, headers: &mut dyn Iterator<Item = &HeaderValue>, url: &Url) {
        let Ok(mut cookies) = self.0.lock() else {
            return;
        };
        for value in headers.filter_map(|header| header.to_str().ok()) {
            let _ = cookies.parse(value, url);
        }
    }

    fn cookies(&self, url: &Url) -> Option<HeaderValue> {
        let cookies = self.0.lock().ok()?;
        let mut header = HeaderValue::from_str(
            &cookies
                .get_request_values(url)
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join("; "),
        )
        .ok()?;
        if header.is_empty() {
            return None;
        }
        header.set_sensitive(true);
        Some(header)
    }
}

impl Https {
    pub fn new() -> Result<Self, LoginError> {
        Self::with_cookies(CookieStore::default())
    }

    pub(super) fn with_cookies(cookies: CookieStore) -> Result<Self, LoginError> {
        let cookies = Arc::new(SessionCookies(Mutex::new(cookies)));
        Client::builder()
            .https_only(true)
            .cookie_provider(Arc::clone(&cookies))
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .user_agent("Open SIME Desktop")
            .build()
            .map(|client| Self {
                client,
                cookies,
                saved_session: Mutex::new(None),
            })
            .map_err(|_| LoginError::Unavailable)
    }

    pub(super) fn remember(&self, mut saved: SavedSession) -> Result<(), SnapshotError> {
        let mut slot = self
            .saved_session
            .lock()
            .map_err(|_| SnapshotError::Unavailable)?;
        let cookies = self
            .cookies
            .0
            .lock()
            .map_err(|_| SnapshotError::Unavailable)?;
        saved.write(&cookies)?;
        *slot = Some(saved);
        Ok(())
    }

    fn refresh_saved_cookies(&self) {
        if let Ok(mut slot) = self.saved_session.lock()
            && let Some(saved) = slot.as_mut()
            && let Ok(cookies) = self.cookies.0.lock()
        {
            // A local write failure must not turn a successful portal read into a retry.
            let _ = saved.write(&cookies);
        }
    }

    fn xhr(&self, url: &PortalUrl, referer: &PortalUrl, accept: &str) -> RequestBuilder {
        self.client
            .post(url.as_str())
            .header(ORIGIN, PORTAL_ORIGIN)
            .header(REFERER, referer.as_str())
            .header("X-Requested-With", "XMLHttpRequest")
            .header(ACCEPT, accept)
    }

    fn send(&self, request: RequestBuilder) -> Result<Response, HttpError> {
        let mut request = request.build().map_err(|_| HttpError::Unexpected)?;
        let mut received_cookies = false;
        for hop in 0..=MAX_REDIRECTS {
            let is_get = request.method() == Method::GET;
            let response = self
                .client
                .execute(request)
                .map_err(|_| HttpError::Unavailable)?;
            received_cookies |= response.headers().contains_key(reqwest::header::SET_COOKIE);
            let status = response.status();
            if status.is_redirection() {
                if !is_get || hop == MAX_REDIRECTS {
                    return Err(HttpError::Unexpected);
                }
                let location = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or(HttpError::Unexpected)?;
                let target = response
                    .url()
                    .join(location)
                    .map_err(|_| HttpError::Unexpected)?;
                let target =
                    PortalUrl::parse(target.as_str()).map_err(|_| HttpError::Unexpected)?;
                request = self
                    .client
                    .get(target.as_str())
                    .build()
                    .map_err(|_| HttpError::Unexpected)?;
                continue;
            }
            if status == StatusCode::TOO_MANY_REQUESTS || status == StatusCode::SERVICE_UNAVAILABLE
            {
                let seconds = response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(60);
                return Err(HttpError::RateLimited(Duration::from_secs(seconds.max(1))));
            }
            if status == StatusCode::UNAUTHORIZED {
                return Err(HttpError::Expired);
            }
            if !status.is_success() {
                return Err(if status.is_server_error() {
                    HttpError::Unavailable
                } else {
                    HttpError::Unexpected
                });
            }
            let destination =
                PortalUrl::parse(response.url().as_str()).map_err(|_| HttpError::Unexpected)?;
            let mut bytes = Vec::new();
            response
                .take(MAX_BODY + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| HttpError::Unavailable)?;
            if bytes.len() as u64 > MAX_BODY {
                return Err(HttpError::Unexpected);
            }
            let body = String::from_utf8(bytes).map_err(|_| HttpError::Unexpected)?;
            if received_cookies {
                self.refresh_saved_cookies();
            }
            return Ok(Response { destination, body });
        }
        Err(HttpError::Unexpected)
    }
}

impl PortalHttp for Https {
    fn get(&mut self, url: &PortalUrl) -> Result<Response, HttpError> {
        self.send(self.client.get(url.as_str()))
    }

    fn post_login(
        &mut self,
        url: &PortalUrl,
        referer: &PortalUrl,
        form: &LoginForm,
    ) -> Result<Response, HttpError> {
        self.send(
            self.xhr(
                url,
                referer,
                "application/json, text/javascript, */*; q=0.01",
            )
            .form(form.fields()),
        )
    }

    fn post_ajax(
        &mut self,
        request: &AjaxRequest,
        referer: &PortalUrl,
    ) -> Result<Response, HttpError> {
        self.send(
            self.xhr(request.endpoint(), referer, "text/html, */*; q=0.01")
                .form(request.form()),
        )
    }
}
