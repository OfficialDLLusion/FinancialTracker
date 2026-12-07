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
use std::path::Path;

use fit_core_services::crypto::DpapiKeyPort;
use fit_domain::copy::sanitize_ui_copy;
use fit_domain::error::DomainError;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W, NO_MULTIPLE_TRUSTEE,
    SET_ACCESS, SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_USER, TRUSTEE_W,
};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, SUB_CONTAINERS_AND_OBJECTS_INHERIT, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::FILE_ALL_ACCESS;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use zeroize::{Zeroize, Zeroizing};

const DPAPI_APP_ENTROPY: &[u8] = b"FiT_Local_Vault_DPAPI_v1";

#[derive(Debug, Default, Clone, Copy)]
pub struct Win32DpapiPort;

impl Win32DpapiPort {
    pub fn protect_bytes(&self, data: &[u8]) -> Result<Vec<u8>, DomainError> {
        let mut input_copy = Zeroizing::new(data.to_vec());
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: input_copy.len() as u32,
            pbData: input_copy.as_mut_ptr(),
        };
        let mut entropy_copy = DPAPI_APP_ENTROPY.to_vec();
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: entropy_copy.len() as u32,
            pbData: entropy_copy.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        // SAFETY: Alle Blobs zeigen auf lokale Puffer, die den Aufruf überleben. Den Ausgabepuffer
        // legt Windows an, er wird nach dem Kopieren genau einmal mit LocalFree freigegeben.
        unsafe {
            CryptProtectData(
                &in_blob,
                PCWSTR::null(),
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .map_err(|e| {
                DomainError::CryptoFailure(sanitize_ui_copy(&format!(
                    "Windows DPAPI encryption failed: {e}"
                )))
            })?;

            if out_blob.pbData.is_null() {
                return Err(DomainError::CryptoFailure(
                    "Windows DPAPI returned no data.".to_string(),
                ));
            }
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let result = slice.to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut c_void));
            Ok(result)
        }
    }

    pub fn unprotect_bytes(&self, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, DomainError> {
        let mut input_copy = data.to_vec();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: input_copy.len() as u32,
            pbData: input_copy.as_mut_ptr(),
        };
        let mut entropy_copy = DPAPI_APP_ENTROPY.to_vec();
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: entropy_copy.len() as u32,
            pbData: entropy_copy.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        // SAFETY: wie in protect_bytes. Der Klartextpuffer wird vor der Freigabe überschrieben.
        unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .map_err(|e| {
                DomainError::CryptoFailure(sanitize_ui_copy(&format!(
                    "Windows DPAPI decryption failed: {e}"
                )))
            })?;

            if out_blob.pbData.is_null() {
                return Err(DomainError::CryptoFailure(
                    "Windows DPAPI returned no data.".to_string(),
                ));
            }
            let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
            let result = Zeroizing::new(slice.to_vec());
            // zeroize statt write_bytes: der Compiler darf das Löschen nicht wegoptimieren.
            slice.zeroize();
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut c_void));
            Ok(result)
        }
    }
}

impl DpapiKeyPort for Win32DpapiPort {
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>, DomainError> {
        self.protect_bytes(data)
    }

    fn unprotect(&self, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, DomainError> {
        self.unprotect_bytes(data)
    }
}

pub struct Win32NtfsSecurityPort;

impl Win32NtfsSecurityPort {
    /// Creates `dir` if missing, strips inherited NTFS DACL entries, and grants `FILE_ALL_ACCESS`
    /// exclusively to the current Windows user SID.
    pub fn restrict_directory_to_current_user(dir: &Path) -> Result<(), DomainError> {
        std::fs::create_dir_all(dir).map_err(|e| {
            DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                "Unable to create vault directory: {e}"
            )))
        })?;

        // SAFETY: Handle, SID-Puffer und ACL werden unten je genau einmal freigegeben und nur
        // benutzt, solange sie gültig sind.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(|e| {
                DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                    "Unable to query process security token: {e}"
                )))
            })?;

            let result = (|| -> Result<(), DomainError> {
                let mut needed = 0u32;
                let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
                if needed == 0 {
                    return Err(DomainError::OsSecurityFailure(
                        "Unable to determine current user SID size".to_string(),
                    ));
                }

                // u64 statt u8: TOKEN_USER enthält Zeiger und braucht deren Ausrichtung.
                let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
                GetTokenInformation(
                    token,
                    TokenUser,
                    Some(buffer.as_mut_ptr() as *mut c_void),
                    needed,
                    &mut needed,
                )
                .map_err(|e| {
                    DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "Unable to read current user SID: {e}"
                    )))
                })?;

                let token_user = &*(buffer.as_ptr() as *const TOKEN_USER);
                let user_sid = token_user.User.Sid;

                let ea = EXPLICIT_ACCESS_W {
                    grfAccessPermissions: FILE_ALL_ACCESS.0,
                    grfAccessMode: SET_ACCESS,
                    grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
                    Trustee: TRUSTEE_W {
                        pMultipleTrustee: std::ptr::null_mut(),
                        MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                        TrusteeForm: TRUSTEE_IS_SID,
                        TrusteeType: TRUSTEE_IS_USER,
                        ptstrName: PWSTR(user_sid.0 as *mut u16),
                    },
                };

                let mut new_dacl: *mut ACL = std::ptr::null_mut();
                let acl_err = SetEntriesInAclW(Some(&[ea]), None, &mut new_dacl);
                if acl_err != ERROR_SUCCESS {
                    return Err(DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "SetEntriesInAclW failed with code {}",
                        acl_err.0
                    ))));
                }

                let mut wide_path: Vec<u16> = dir.as_os_str().encode_wide().collect();
                wide_path.push(0);

                let sec_err = SetNamedSecurityInfoW(
                    PCWSTR(wide_path.as_ptr()),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(new_dacl),
                    None,
                );

                if !new_dacl.is_null() {
                    let _ = LocalFree(HLOCAL(new_dacl as *mut c_void));
                }

                if sec_err != ERROR_SUCCESS {
                    return Err(DomainError::OsSecurityFailure(sanitize_ui_copy(&format!(
                        "SetNamedSecurityInfoW failed with code {}",
                        sec_err.0
                    ))));
                }

                Ok(())
            })();

            let _ = CloseHandle(token);
            result
        }
    }
}
