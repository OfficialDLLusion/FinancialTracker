// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use fit_domain::copy::sanitize_ui_copy;
use fit_domain::error::DomainError;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use zeroize::Zeroizing;

pub struct Win32ClipboardPort {
    generation: Arc<AtomicU64>,
}

impl Default for Win32ClipboardPort {
    fn default() -> Self {
        Self::new()
    }
}

impl Win32ClipboardPort {
    pub fn new() -> Self {
        Self {
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Places a secret UTF-16 string onto the Windows clipboard and spawns a single one-shot
    /// timer thread that clears it after `clear_after_secs` only if the clipboard still holds
    /// the exact same secret and no newer copy occurred.
    pub fn copy_secret_auto_clear(
        &self,
        secret: Zeroizing<String>,
        clear_after_secs: u64,
    ) -> Result<(), DomainError> {
        let mut utf16: Zeroizing<Vec<u16>> = Zeroizing::new(secret.encode_utf16().collect());
        utf16.push(0);
        let byte_len = utf16.len() * std::mem::size_of::<u16>();

        unsafe {
            OpenClipboard(None).map_err(|e| {
                DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                    "Unable to open Windows clipboard: {e}"
                )))
            })?;

            let write_result = (|| -> Result<(), DomainError> {
                EmptyClipboard().map_err(|e| {
                    DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "Unable to clear previous clipboard contents: {e}"
                    )))
                })?;

                let hmem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, byte_len).map_err(|e| {
                    DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "Unable to allocate clipboard memory: {e}"
                    )))
                })?;

                let locked = GlobalLock(hmem) as *mut u16;
                if locked.is_null() {
                    let _ = GlobalFree(hmem);
                    return Err(DomainError::OsSecurityFailure(
                        "Unable to lock clipboard memory buffer".to_string(),
                    ));
                }
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), locked, utf16.len());
                let _ = GlobalUnlock(hmem);

                SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0)).map_err(|e| {
                    // Bei einem Fehler gehört der Speicher noch uns, samt Geheimnis darin.
                    wipe_and_free(hmem, byte_len);
                    DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "Unable to write clipboard secret: {e}"
                    )))
                })?;

                // Keep the secret out of Win+V clipboard history, Cloud Clipboard sync and
                // clipboard monitoring tools. Best effort: the copy itself already succeeded.
                set_dword_format(w!("ExcludeClipboardContentFromMonitorProcessing"), 1);
                set_dword_format(w!("CanIncludeInClipboardHistory"), 0);
                set_dword_format(w!("CanUploadToCloudClipboard"), 0);
                Ok(())
            })();

            let _ = CloseClipboard();
            write_result?;
        }

        let current_gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_ref = Arc::clone(&self.generation);

        let _ = std::thread::Builder::new()
            .name("fit_clipboard_clear".to_string())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(clear_after_secs));
                if gen_ref.load(Ordering::SeqCst) != current_gen {
                    return;
                }
                unsafe {
                    // Ein anderes Programm kann die Zwischenablage kurz belegen, also mehrfach
                    // versuchen. Sonst bliebe das Geheimnis dauerhaft liegen.
                    let mut opened = false;
                    for _ in 0..20 {
                        if OpenClipboard(None).is_ok() {
                            opened = true;
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    if !opened {
                        return;
                    }
                    let should_clear = read_unicode_clipboard_matches(&secret);
                    if should_clear && gen_ref.load(Ordering::SeqCst) == current_gen {
                        let _ = EmptyClipboard();
                    }
                    let _ = CloseClipboard();
                }
                drop(secret);
            });

        Ok(())
    }
}

/// Überschreibt und gibt einen nicht an Windows übergebenen Zwischenablage-Block frei.
///
/// SAFETY: `hmem` muss ein gültiger, entsperrter Block von mindestens `byte_len` Bytes sein.
unsafe fn wipe_and_free(hmem: HGLOBAL, byte_len: usize) {
    let ptr = GlobalLock(hmem) as *mut u8;
    if !ptr.is_null() {
        zeroize::Zeroize::zeroize(std::slice::from_raw_parts_mut(ptr, byte_len));
        let _ = GlobalUnlock(hmem);
    }
    let _ = GlobalFree(hmem);
}

/// Places a registered clipboard format holding a single `DWORD` (clipboard must be open).
unsafe fn set_dword_format(name: PCWSTR, value: u32) {
    let format = RegisterClipboardFormatW(name);
    if format == 0 {
        return;
    }
    let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of::<u32>()) else {
        return;
    };
    let locked = GlobalLock(hmem) as *mut u32;
    if locked.is_null() {
        let _ = GlobalFree(hmem);
        return;
    }
    locked.write_unaligned(value);
    let _ = GlobalUnlock(hmem);
    if SetClipboardData(format, HANDLE(hmem.0)).is_err() {
        let _ = GlobalFree(hmem);
    }
}

unsafe fn read_unicode_clipboard_matches(expected: &str) -> bool {
    let Ok(handle) = GetClipboardData(CF_UNICODETEXT.0 as u32) else {
        return false;
    };
    if handle.0.is_null() {
        return false;
    }
    let hglobal = HGLOBAL(handle.0);
    let ptr = GlobalLock(hglobal) as *const u16;
    if ptr.is_null() {
        return false;
    }

    // Nie über den Block hinaus lesen: fremde Programme müssen nicht nullterminieren.
    let capacity = (GlobalSize(hglobal) / std::mem::size_of::<u16>()).min(4096);
    let block = std::slice::from_raw_parts(ptr, capacity);
    let len = block.iter().position(|c| *c == 0).unwrap_or(capacity);
    let slice = &block[..len];
    let decoded = Zeroizing::new(String::from_utf16_lossy(slice));
    let matches = decoded.as_str() == expected;
    let _ = GlobalUnlock(hglobal);
    matches
}
