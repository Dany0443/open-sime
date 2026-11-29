//! Restricts portal requests to the known HTTPS origin and ORDS paths.

pub const ORIGIN: &str = "https://agenda.sime.md";
const HOST: &str = "agenda.sime.md";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidDestination;

/// May contain a portal session ID or checksum. Do not log its URL.
pub struct PortalUrl(String);

impl PortalUrl {
    /// Accepts an absolute URL on the portal's HTTPS origin or a root-relative
    /// ORDS URL. The HTTP adapter must apply this check to each redirect hop.
    pub fn parse(input: &str) -> Result<Self, InvalidDestination> {
        if input
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '#'))
        {
            return Err(InvalidDestination);
        }
        let relative = if input.starts_with('/') {
            input
        } else {
            let (scheme, rest) = input.split_once("://").ok_or(InvalidDestination)?;
            let slash = rest.find('/').ok_or(InvalidDestination)?;
            let (authority, path) = rest.split_at(slash);
            let authority = authority.strip_suffix(":443").unwrap_or(authority);
            if !scheme.eq_ignore_ascii_case("https") || !authority.eq_ignore_ascii_case(HOST) {
                return Err(InvalidDestination);
            }
            path
        };
        let path = relative.split('?').next().ok_or(InvalidDestination)?;
        if !path.starts_with("/ords/") || path.split('/').any(dot_segment) {
            return Err(InvalidDestination);
        }
        Ok(Self(format!("{ORIGIN}{relative}")))
    }

    /// Relative APEX form actions in the verified dialog are based at /ords/.
    pub fn form_action(input: &str) -> Result<Self, InvalidDestination> {
        if input.starts_with('/') || input.contains("://") {
            return Self::parse(input);
        }
        let path = input.split('?').next().ok_or(InvalidDestination)?;
        if path.is_empty() || path.contains(':') {
            return Err(InvalidDestination);
        }
        Self::parse(&format!("/ords/{input}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(super) fn student_link(input: &str) -> Result<Self, InvalidDestination> {
        if input.starts_with("f?") || input.starts_with("r/agenda/") {
            Self::form_action(input)
        } else {
            Self::parse(input)
        }
    }
}

fn dot_segment(segment: &str) -> bool {
    matches!(
        segment.to_ascii_lowercase().as_str(),
        "." | ".." | "%2e" | ".%2e" | "%2e." | "%2e%2e"
    )
}
