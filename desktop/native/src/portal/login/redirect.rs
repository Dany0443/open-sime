use std::time::Duration;

use super::LoginError;

const ORIGIN: &str = "https://agenda.sime.md";

/// The destination and session are sensitive and must stay in memory.
pub struct DashboardRedirect {
    endpoint: String,
    session: String,
}

impl DashboardRedirect {
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn session(&self) -> &str {
        &self.session
    }
}

/// Takes the already-decoded JSON redirectURL field. The portal's JavaScript
/// wrapper is treated as text. Only its single encoded URL is considered.
pub fn parse_redirect(value: &str) -> Result<DashboardRedirect, LoginError> {
    if let Some((_, notification)) = value.split_once("notification_msg=") {
        return Err(notification_error(notification));
    }
    let (_, encoded) = value
        .split_once(r#"atob(""#)
        .ok_or(LoginError::UnexpectedResponse)?;
    let (target, suffix) = encoded
        .split_once(r#"")"#)
        .ok_or(LoginError::UnexpectedResponse)?;
    if suffix.contains("atob(") {
        return Err(LoginError::UnexpectedResponse);
    }
    let target = decode_base64(target, false).ok_or(LoginError::UnexpectedResponse)?;
    if target
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '#'))
    {
        return Err(LoginError::UnexpectedResponse);
    }
    // Strip only the exact trusted authority. A relative destination must
    // begin at /ords/ so it cannot supply a new scheme or network authority.
    let relative = target.strip_prefix(ORIGIN).unwrap_or(&target);
    let (path, query) = relative
        .split_once('?')
        .ok_or(LoginError::UnexpectedResponse)?;
    if !path.starts_with("/ords/") {
        return Err(LoginError::UnexpectedResponse);
    }
    let mut sessions = query
        .split(['&', ';'])
        .filter_map(|part| part.strip_prefix("session="));
    let session = sessions
        .next()
        .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or(LoginError::UnexpectedResponse)?;
    if sessions.next().is_some() {
        return Err(LoginError::UnexpectedResponse);
    }
    Ok(DashboardRedirect {
        endpoint: format!("{ORIGIN}{relative}"),
        session: session.to_owned(),
    })
}

fn notification_error(value: &str) -> LoginError {
    let encoded = value.split(['/', '&', '"']).next().unwrap_or_default();
    let Some(message) = decode_base64(encoded, true) else {
        return LoginError::Rejected;
    };
    let message = message.to_ascii_lowercase();
    if !message.contains("blocked") && !message.contains("wait") {
        return LoginError::Rejected;
    }
    let mut previous = "";
    let mut seconds = None;
    for word in message
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        if word == "seconds" {
            seconds = previous.parse::<u64>().ok();
            break;
        }
        previous = word;
    }
    LoginError::RateLimited {
        retry_after: Duration::from_secs(seconds.unwrap_or(60).clamp(1, 3600)),
    }
}

fn decode_base64(encoded: &str, url_safe: bool) -> Option<String> {
    let data = encoded.trim_end_matches('=');
    let padding = encoded.len() - data.len();
    if data.is_empty()
        || data.len() % 4 == 1
        || (padding > 0 && (padding > 2 || !encoded.len().is_multiple_of(4)))
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(data.len().saturating_mul(3) / 4);
    let mut buffer = 0u16;
    let mut bits = 0u32;
    for byte in data.bytes() {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'-' if url_safe => 62,
            b'_' if url_safe => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u16::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    if buffer != 0 {
        return None;
    }
    String::from_utf8(bytes).ok()
}
