//! Reconciles the portal's separate dashboard and navigation student IDs.

use std::collections::HashMap;

use super::SessionError;

/// Belongs to a single authenticated account. A failed switch cannot modify
/// the table, and display names never participate in ownership checks.
pub struct StudentIdentity {
    aliases: HashMap<String, String>,
    verified_raw: HashMap<String, String>,
}

impl StudentIdentity {
    /// The caller extracts the dashboard ID and the uniquely marked current
    /// navigation link from the authenticated landing response.
    pub fn from_landing<'a>(
        raw_page_id: &str,
        current_nav_id: Option<&str>,
        nav_ids: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, SessionError> {
        let page_id = key(raw_page_id).ok_or(SessionError::IncompleteDashboard)?;
        let mut aliases: HashMap<_, _> = nav_ids
            .into_iter()
            .filter_map(key)
            .map(|id| (id.clone(), id))
            .collect();
        if let Some(current) = current_nav_id {
            let current = key(current).ok_or(SessionError::IncompleteDashboard)?;
            if !aliases.contains_key(&current) {
                return Err(SessionError::IncompleteDashboard);
            }
            aliases.insert(current, page_id.clone());
        }
        aliases.insert(page_id.clone(), page_id.clone());
        Ok(Self {
            aliases,
            verified_raw: HashMap::from([(page_id.clone(), page_id)]),
        })
    }

    pub fn canonical(&self, id: &str) -> Option<&str> {
        self.aliases.get(&key(id)?).map(String::as_str)
    }

    /// Checks the returned dashboard before accepting any report data. A new
    /// raw page ID may be learned only from a matching active navigation link.
    pub fn verify(
        &mut self,
        requested: &str,
        raw_page_id: &str,
        current_nav_id: Option<&str>,
    ) -> Result<String, SessionError> {
        let requested = self
            .canonical(requested)
            .ok_or(SessionError::UnauthorizedStudent)?
            .to_owned();
        let page_key = key(raw_page_id).ok_or(SessionError::IncompleteDashboard)?;
        if let Some(nav) = current_nav_id
            && self.canonical(nav) != Some(requested.as_str())
        {
            return Err(SessionError::StudentMismatch);
        }

        if self
            .verified_raw
            .get(&requested)
            .is_some_and(|previous| previous != &page_key)
        {
            return Err(SessionError::StudentMismatch);
        }
        match self.aliases.get(&page_key) {
            Some(owner) if owner != &requested => return Err(SessionError::StudentMismatch),
            None if current_nav_id.is_none() => return Err(SessionError::StudentMismatch),
            None => {
                self.aliases.insert(page_key.clone(), requested.clone());
            }
            Some(_) => {}
        }
        self.verified_raw
            .entry(requested.clone())
            .or_insert(page_key);
        Ok(requested)
    }
}

fn key(id: &str) -> Option<String> {
    let id = id.trim();
    (!id.is_empty()).then(|| id.to_lowercase())
}
