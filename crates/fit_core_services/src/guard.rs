// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use fit_domain::copy::sanitize_ui_copy;
use fit_domain::error::DomainError;
use serde::{Deserialize, Serialize};

/// Single local cache access or integrity guard incident surfaced only in Primary mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct GuardIncident {
    pub id: String,
    pub timestamp_human: String,
    pub process_name: String,
    pub file_touched: String,
    pub dismissed: bool,
}

impl GuardIncident {
    /// Returns a copy with all display strings sanitized against forbidden dashes.
    pub fn sanitized(mut self) -> Self {
        self.timestamp_human = sanitize_ui_copy(&self.timestamp_human);
        self.process_name = sanitize_ui_copy(&self.process_name);
        self.file_touched = sanitize_ui_copy(&self.file_touched);
        self
    }
}

/// Port implemented by `fit_shell` for reading and acknowledging local cache access guard events.
pub trait GuardLogPort: Send + Sync {
    fn list_incidents(&self) -> Result<Vec<GuardIncident>, DomainError>;
    fn dismiss_unacknowledged(&self) -> Result<(), DomainError>;
    fn clear_all(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

/// No op guard log implementation useful in unit tests or environments without OS file monitors.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryGuardLogPort {
    incidents: std::sync::Mutex<Vec<GuardIncident>>,
}

#[cfg(test)]
impl MemoryGuardLogPort {
    pub fn with_incidents(incidents: Vec<GuardIncident>) -> Self {
        Self {
            incidents: std::sync::Mutex::new(incidents),
        }
    }
}

#[cfg(test)]
impl GuardLogPort for MemoryGuardLogPort {
    fn list_incidents(&self) -> Result<Vec<GuardIncident>, DomainError> {
        let guard = self
            .incidents
            .lock()
            .map_err(|_| DomainError::OsSecurityFailure("Guard log lock poisoned.".into()))?;
        Ok(guard.clone())
    }

    fn dismiss_unacknowledged(&self) -> Result<(), DomainError> {
        let mut guard = self
            .incidents
            .lock()
            .map_err(|_| DomainError::OsSecurityFailure("Guard log lock poisoned.".into()))?;
        for item in guard.iter_mut() {
            item.dismissed = true;
        }
        Ok(())
    }

    fn clear_all(&self) -> Result<(), DomainError> {
        let mut guard = self
            .incidents
            .lock()
            .map_err(|_| DomainError::OsSecurityFailure("Guard log lock poisoned.".into()))?;
        guard.clear();
        Ok(())
    }
}
