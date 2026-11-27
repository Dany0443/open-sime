//! Form values for the portal's student-scoped report and calendar requests.

use std::fmt::Write;

use super::{SessionError, destination::PortalUrl};
use crate::timetable::CalendarRange;

pub enum AjaxKind {
    Report,
    Calendar(CalendarRange),
}

/// These values must all come from the same verified dashboard response.
pub struct DashboardFields<'a> {
    pub owner: &'a str,
    pub raw_id: &'a str,
    pub checksum: &'a str,
    pub salt: &'a str,
    pub protected: &'a str,
    pub flow: &'a str,
    pub step: &'a str,
}

/// Contains session material, so this type does not implement Debug.
pub struct AjaxRequest {
    endpoint: PortalUrl,
    form: Vec<(&'static str, String)>,
}

impl AjaxRequest {
    pub fn endpoint(&self) -> &PortalUrl {
        &self.endpoint
    }

    pub fn form(&self) -> &[(&'static str, String)] {
        &self.form
    }

    pub fn field(&self, name: &str) -> Option<&str> {
        self.form
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.as_str())
    }
}

impl DashboardFields<'_> {
    pub fn ajax(
        &self,
        expected_student: &str,
        session: &str,
        plugin: &str,
        kind: AjaxKind,
    ) -> Result<AjaxRequest, SessionError> {
        if self.owner.trim().is_empty() {
            return Err(SessionError::IncompleteDashboard);
        }
        if self.owner != expected_student {
            return Err(SessionError::StudentMismatch);
        }
        if [self.raw_id, self.checksum, self.salt, plugin]
            .iter()
            .any(|field| field.trim().is_empty())
            || [self.flow, self.step, session]
                .iter()
                .any(|field| field.is_empty() || !field.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(SessionError::IncompleteDashboard);
        }

        let payload = format!(
            r#"{{"salt":{},"pageItems":{{"itemsToSubmit":[{{"n":"P1_ELEVE_ID","v":{},"ck":{}}}],"protected":{},"rowVersion":"","formRegionChecksums":[]}}}}"#,
            json_string(self.salt),
            json_string(self.raw_id),
            json_string(self.checksum),
            json_string(self.protected),
        );
        let mut form = vec![
            ("p_flow_id", self.flow.to_owned()),
            ("p_flow_step_id", self.step.to_owned()),
            ("p_instance", session.to_owned()),
            ("p_request", format!("PLUGIN={plugin}")),
            ("p_json", payload),
        ];
        if let AjaxKind::Calendar(range) = kind {
            let (first, last) = range.bounds();
            form.extend([
                ("x01", "GET".to_owned()),
                ("x02", format!("{}000000", first.compact())),
                ("x03", format!("{}235959", last.compact())),
            ]);
        }
        let endpoint = PortalUrl::parse(&format!(
            "/ords/wwv_flow.ajax?p_context=main/main-page/{session}"
        ))
        .map_err(|_| SessionError::IncompleteDashboard)?;
        Ok(AjaxRequest { endpoint, form })
    }
}

// The payload has a fixed structure. Only string values come from the portal.
pub(super) fn json_string(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for character in value.chars() {
        match character {
            '"' | '\\' => {
                quoted.push('\\');
                quoted.push(character);
            }
            '\0'..='\u{001f}' => {
                write!(quoted, "\\u{:04x}", u32::from(character)).expect("writing to String");
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}
