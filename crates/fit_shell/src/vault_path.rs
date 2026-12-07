// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::path::{Path, PathBuf};

use fit_domain::copy::sanitize_ui_copy;
use fit_domain::error::DomainError;

use crate::ports::windows_security::Win32NtfsSecurityPort;

#[derive(Debug, Clone)]
pub struct ResolvedVaultLocation {
    pub vault_dir: PathBuf,
    pub portable_mode: bool,
}

/// Resolves the local vault directory (`<exe_dir>\FiT_Vault` when `fit.portable` is present,
/// otherwise `%LOCALAPPDATA%\FiT`), creates it if missing, and locks its NTFS DACL to the current user.
pub fn resolve_and_secure_vault_dir() -> Result<ResolvedVaultLocation, DomainError> {
    let exe_path = std::env::current_exe().map_err(|e| {
        DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
            "Unable to locate executable path: {e}"
        )))
    })?;
    let exe_dir = exe_path.parent().ok_or_else(|| {
        DomainError::OsSecurityFailure("Unable to determine executable directory".to_string())
    })?;

    let location = resolve_from_exe_dir(exe_dir, std::env::var_os("LOCALAPPDATA").map(PathBuf::from))?;
    Win32NtfsSecurityPort::restrict_directory_to_current_user(&location.vault_dir)?;
    Ok(location)
}

pub fn resolve_from_exe_dir(
    exe_dir: &Path,
    local_app_data: Option<PathBuf>,
) -> Result<ResolvedVaultLocation, DomainError> {
    let portable_marker = exe_dir.join("fit.portable");
    if portable_marker.exists() {
        return Ok(ResolvedVaultLocation {
            vault_dir: exe_dir.join("FiT_Vault"),
            portable_mode: true,
        });
    }

    let base = local_app_data.ok_or_else(|| {
        DomainError::OsSecurityFailure("LOCALAPPDATA environment path is unavailable".to_string())
    })?;

    Ok(ResolvedVaultLocation {
        vault_dir: base.join("FiT"),
        portable_mode: false,
    })
}
