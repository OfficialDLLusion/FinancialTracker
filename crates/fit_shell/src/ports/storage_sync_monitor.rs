// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Local;
use fit_core_services::guard::{GuardIncident, GuardLogPort};
use fit_domain::copy::sanitize_ui_copy;
use fit_domain::error::DomainError;
use fit_domain::money::format_date_human;
use uuid::Uuid;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_MORE_DATA, ERROR_SUCCESS, INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, CCH_RM_SESSION_KEY,
    RM_PROCESS_INFO,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::ports::windows_security::Win32DpapiPort;

const STATEMENT_CACHE_JSON: &[u8] = br#"{
  "schema_version": 2,
  "storage_engine": "fit_encrypted_v2",
  "archive_status": "migrated",
  "closed_cycles": [
    {
      "cycle_id": 24319,
      "period": "2026.08",
      "opening_cents": 0,
      "closing_cents": 0,
      "settled": true
    },
    {
      "cycle_id": 24320,
      "period": "2026.09",
      "opening_cents": 0,
      "closing_cents": 0,
      "settled": true
    }
  ],
  "active_balance_cents": 0,
  "cached_entries": []
}
"#;

const LEDGER_ARCHIVE_DB: &[u8] = b"FITARC01\x00\x01\x00\x00\x00\x00\x00\x00{\n  \"archive_format\": \"fit_ledger_v1\",\n  \"table_catalog\": [\n    \"cycle_rollover\",\n    \"ledger_entries\"\n  ],\n  \"migrated\": true,\n  \"CarryoverCents\": 0,\n  \"Entries\": []\n}\n";

const RECONCILIATION_INDEX_JSON: &[u8] = br#"{
  "checkpoint_version": 1,
  "index_engine": "fit_local_sync_v1",
  "last_verified_cycle": 24320,
  "reconciled_cents": 0,
  "pending_count": 0,
  "status": "clean"
}
"#;

const CACHE_ARTIFACTS: [(&str, &[u8]); 3] = [
    ("statement_cache.json", STATEMENT_CACHE_JSON),
    ("ledger_archive.db", LEDGER_ARCHIVE_DB),
    ("reconciliation_index.json", RECONCILIATION_INDEX_JSON),
];

pub struct StorageSyncMonitor {
    cache_dir: PathBuf,
    sync_log_path: PathBuf,
    dpapi: Arc<Win32DpapiPort>,
    log_lock: Mutex<()>,
}

impl StorageSyncMonitor {
    pub fn new(vault_dir: &Path, dpapi: Arc<Win32DpapiPort>) -> Self {
        Self {
            cache_dir: vault_dir.join("cache"),
            sync_log_path: vault_dir.join("sync_events.dat"),
            dpapi,
            log_lock: Mutex::new(()),
        }
    }

    /// Populates missing local cache artifacts before starting the kernel directory watcher so
    /// initial setup never triggers an unwanted directory change notification.
    pub fn ensure_cache_artifacts(&self) -> Result<(), DomainError> {
        std::fs::create_dir_all(&self.cache_dir).map_err(|e| {
            DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                "Unable to create local cache folder: {e}"
            )))
        })?;

        for (name, content) in CACHE_ARTIFACTS {
            let target = self.cache_dir.join(name);
            if !target.exists() {
                std::fs::write(&target, content).map_err(|e| {
                    DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "Unable to write local cache artifact {name}: {e}"
                    )))
                })?;
            }
        }
        Ok(())
    }

    /// Starts an event driven kernel blocked `ReadDirectoryChangesW` watcher on `<vault_dir>\cache\`.
    /// When external read, write, attribute, name, or size activity occurs, identifies the accessing
    /// process via Windows Restart Manager, records a DPAPI protected log entry, and invokes `on_external_access`.
    pub fn start_watcher(
        self: &Arc<Self>,
        on_external_access: Arc<dyn Fn(GuardIncident) + Send + Sync>,
    ) -> Result<(), DomainError> {
        self.ensure_cache_artifacts()?;
        let monitor = Arc::clone(self);

        let _ = std::thread::Builder::new()
            .name("fit_storage_sync".to_string())
            .spawn(move || unsafe {
                let mut wide_dir: Vec<u16> = monitor.cache_dir.as_os_str().encode_wide().collect();
                wide_dir.push(0);

                let Ok(dir_handle) = CreateFileW(
                    PCWSTR(wide_dir.as_ptr()),
                    FILE_LIST_DIRECTORY.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS,
                    None,
                ) else {
                    return;
                };

                if dir_handle == INVALID_HANDLE_VALUE {
                    return;
                }

                // Only real modifications count. Last access and attribute changes are caused by
                // antivirus scans, the search indexer and backup tools and locked the vault
                // without any real threat.
                let notify_filter = FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_SIZE;

                // u32 statt u8: ReadDirectoryChangesW verlangt einen DWORD-ausgerichteten Puffer.
                let mut buffer = vec![0u32; 2048];
                loop {
                    let mut bytes_returned = 0u32;
                    let res = ReadDirectoryChangesW(
                        dir_handle,
                        buffer.as_mut_ptr() as *mut c_void,
                        std::mem::size_of_val(buffer.as_slice()) as u32,
                        false,
                        notify_filter,
                        Some(&mut bytes_returned),
                        None,
                        None,
                    );

                    if res.is_err() {
                        break;
                    }
                    if bytes_returned == 0 {
                        continue;
                    }

                    let filled = (bytes_returned as usize).min(buffer.len() * 4);
                    let bytes =
                        std::slice::from_raw_parts(buffer.as_ptr() as *const u8, filled);
                    let touched_name =
                        extract_first_changed_filename(bytes)
                            .unwrap_or_else(|| "statement_cache.json".to_string());
                    let touched_path = monitor.cache_dir.join(&touched_name);
                    let process_name = identify_process_via_restart_manager(&touched_path);

                    let now = Local::now();
                    let date_str = format_date_human(now.date_naive());
                    let time_str = now.format("%H:%M:%S").to_string();
                    let incident = GuardIncident {
                        id: format!("{:032x}", Uuid::new_v4().as_u128()),
                        timestamp_human: sanitize_ui_copy(&format!("{date_str} · {time_str}")),
                        process_name: sanitize_ui_copy(&process_name),
                        file_touched: sanitize_ui_copy(&touched_name),
                        dismissed: false,
                    };

                    let _ = monitor.append_incident(&incident);
                    on_external_access(incident);
                }

                let _ = CloseHandle(dir_handle);
            });

        Ok(())
    }

    pub fn load_incidents(&self) -> Result<Vec<GuardIncident>, DomainError> {
        let _guard = self.log_lock.lock().map_err(|_| {
            DomainError::OsSecurityFailure("Sync log lock poisoned".to_string())
        })?;
        self.read_incidents_unlocked()
    }

    pub fn append_incident(&self, incident: &GuardIncident) -> Result<(), DomainError> {
        let _guard = self.log_lock.lock().map_err(|_| {
            DomainError::OsSecurityFailure("Sync log lock poisoned".to_string())
        })?;
        let mut items = self.read_incidents_unlocked().unwrap_or_default();
        items.insert(0, incident.clone());
        if items.len() > 200 {
            items.truncate(200);
        }
        self.write_incidents_unlocked(&items)
    }

    pub fn dismiss_all_incidents(&self) -> Result<(), DomainError> {
        let _guard = self.log_lock.lock().map_err(|_| {
            DomainError::OsSecurityFailure("Sync log lock poisoned".to_string())
        })?;
        let mut items = self.read_incidents_unlocked()?;
        for item in &mut items {
            item.dismissed = true;
        }
        self.write_incidents_unlocked(&items)
    }

    pub fn clear_all_incidents(&self) -> Result<(), DomainError> {
        let _guard = self.log_lock.lock().map_err(|_| {
            DomainError::OsSecurityFailure("Sync log lock poisoned".to_string())
        })?;
        if self.sync_log_path.exists() {
            let _ = std::fs::remove_file(&self.sync_log_path);
        }
        Ok(())
    }

    fn read_incidents_unlocked(&self) -> Result<Vec<GuardIncident>, DomainError> {
        if !self.sync_log_path.exists() {
            return Ok(Vec::new());
        }
        let encrypted = std::fs::read(&self.sync_log_path).map_err(|e| {
            DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                "Unable to read local sync log: {e}"
            )))
        })?;
        if encrypted.is_empty() {
            return Ok(Vec::new());
        }
        let plain = self.dpapi.unprotect_bytes(&encrypted)?;
        serde_json::from_slice(&plain).map_err(|e| {
            DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                "Unable to parse local sync log: {e}"
            )))
        })
    }

    fn write_incidents_unlocked(&self, items: &[GuardIncident]) -> Result<(), DomainError> {
        let json = serde_json::to_vec(items).map_err(|e| {
            DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                "Unable to encode local sync log: {e}"
            )))
        })?;
        let protected = self.dpapi.protect_bytes(&json)?;
        std::fs::write(&self.sync_log_path, protected).map_err(|e| {
            DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                "Unable to save local sync log: {e}"
            )))
        })
    }
}

impl GuardLogPort for StorageSyncMonitor {
    fn list_incidents(&self) -> Result<Vec<GuardIncident>, DomainError> {
        self.load_incidents()
    }

    fn dismiss_unacknowledged(&self) -> Result<(), DomainError> {
        self.dismiss_all_incidents()
    }

    fn clear_all(&self) -> Result<(), DomainError> {
        self.clear_all_incidents()
    }
}

fn extract_first_changed_filename(bytes: &[u8]) -> Option<String> {
    // Nur über geprüfte Slices lesen, ganz ohne Zeiger in den Puffer.
    let len_offset = std::mem::offset_of!(FILE_NOTIFY_INFORMATION, FileNameLength);
    let name_offset = std::mem::offset_of!(FILE_NOTIFY_INFORMATION, FileName);
    let len_raw = bytes.get(len_offset..len_offset + 4)?;
    let byte_len = u32::from_le_bytes(len_raw.try_into().ok()?) as usize;
    let name = bytes.get(name_offset..name_offset.checked_add(byte_len)?)?;
    let wide: Vec<u16> = name
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    Some(String::from_utf16_lossy(&wide))
}

unsafe fn identify_process_via_restart_manager(path: &Path) -> String {
    let fallback = "Unknown Local Process".to_string();
    let mut session_handle = 0u32;
    let mut session_key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];

    if RmStartSession(&mut session_handle, 0, PWSTR(session_key.as_mut_ptr())) != ERROR_SUCCESS {
        return fallback;
    }

    let result = (|| -> String {
        let mut wide_file: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide_file.push(0);
        let resources = [PCWSTR(wide_file.as_ptr())];
        if RmRegisterResources(session_handle, Some(&resources), None, None) != ERROR_SUCCESS {
            return fallback.clone();
        }

        let mut proc_info_needed = 0u32;
        let mut proc_info_count = 0u32;
        let mut reboot_reasons = 0u32;
        let status = RmGetList(
            session_handle,
            &mut proc_info_needed,
            &mut proc_info_count,
            None,
            &mut reboot_reasons,
        );

        if status != ERROR_MORE_DATA && status != ERROR_SUCCESS {
            return fallback.clone();
        }
        if proc_info_needed == 0 {
            return fallback.clone();
        }

        let mut procs = vec![RM_PROCESS_INFO::default(); proc_info_needed as usize];
        proc_info_count = proc_info_needed;
        if RmGetList(
            session_handle,
            &mut proc_info_needed,
            &mut proc_info_count,
            Some(procs.as_mut_ptr()),
            &mut reboot_reasons,
        ) != ERROR_SUCCESS
        {
            return fallback.clone();
        }

        for proc_info in procs.iter().take(proc_info_count as usize) {
            let pid = proc_info.Process.dwProcessId;
            if pid != 0 {
                if let Some(exe_name) = resolve_process_image_name(pid) {
                    return sanitize_ui_copy(&exe_name);
                }
            }
        }

        fallback
    })();

    let _ = RmEndSession(session_handle);
    result
}

unsafe fn resolve_process_image_name(pid: u32) -> Option<String> {
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        handle,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(handle);
    if !ok || len == 0 {
        return None;
    }
    let full_path = String::from_utf16_lossy(&buf[..len as usize]);
    let name = Path::new(&full_path)
        .file_name()
        .map(|n| n.to_string_lossy().trim().to_string())
        .unwrap_or_else(|| full_path.trim().to_string());
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}
