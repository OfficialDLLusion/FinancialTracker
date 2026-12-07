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
use std::path::PathBuf;
use std::sync::Arc;

use fit_shell::ports::storage_sync_monitor::StorageSyncMonitor;
use fit_shell::ports::windows_security::{Win32DpapiPort, Win32NtfsSecurityPort};
use fit_shell::ports::windows_window::WindowSystemPort;
use fit_shell::vault_path::resolve_from_exe_dir;
use tempfile::tempdir;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
use windows::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
use windows::Win32::Security::{
    AclSizeInformation, GetAclInformation, GetSecurityDescriptorControl, ACL,
    ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    SECURITY_DESCRIPTOR_CONTROL, SE_DACL_PROTECTED,
};

#[test]
fn fit006_only_bundled_pages_are_navigable() {
    use fit_shell::is_app_url;
    assert!(is_app_url("http", Some("tauri.localhost"), None));
    assert!(is_app_url("tauri", Some("localhost"), None));
    for (scheme, host, port) in [
        ("https", Some("example.com"), None),
        ("http", Some("tauri.localhost.example.com"), None),
        ("http", Some("tauri.localhost"), Some(8080)),
        ("file", None, None),
        ("data", None, None),
        ("ms-settings", None, None),
    ] {
        assert!(!is_app_url(scheme, host, port), "{scheme}");
    }
}

#[test]
fn win32_dpapi_roundtrip() {
    let port = Win32DpapiPort;
    let secret = b"FiT_Local_Master_Key_Material_32Bytes!";
    let protected = port.protect_bytes(secret).expect("DPAPI protect succeeds");
    assert_ne!(protected.as_slice(), secret);

    let unprotected = port
        .unprotect_bytes(&protected)
        .expect("DPAPI unprotect succeeds");
    assert_eq!(unprotected.as_slice(), secret);

    let temp = tempdir().expect("create temp dir for sync monitor");
    let monitor = StorageSyncMonitor::new(temp.path(), Arc::new(Win32DpapiPort));
    monitor
        .ensure_cache_artifacts()
        .expect("populate local cache artifacts");
    assert!(temp.path().join("cache").join("statement_cache.json").exists());
    assert!(temp.path().join("cache").join("ledger_archive.db").exists());
    assert!(temp.path().join("cache").join("reconciliation_index.json").exists());
}

#[test]
fn win32_ntfs_user_sid_dacl() {
    let temp = tempdir().expect("create temp dir");
    let target = temp.path().join("secure_vault");

    Win32NtfsSecurityPort::restrict_directory_to_current_user(&target)
        .expect("restrict directory DACL to current user");
    assert!(target.exists());

    let mut wide_path: Vec<u16> = target.as_os_str().encode_wide().collect();
    wide_path.push(0);

    unsafe {
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let err = GetNamedSecurityInfoW(
            PCWSTR(wide_path.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut dacl),
            None,
            &mut sd,
        );
        assert_eq!(err, ERROR_SUCCESS);
        assert!(!dacl.is_null());

        let mut control = SECURITY_DESCRIPTOR_CONTROL::default();
        let mut revision = 0u32;
        GetSecurityDescriptorControl(sd, &mut control.0, &mut revision)
            .expect("query security descriptor control");
        assert!(
            (control.0 & SE_DACL_PROTECTED.0) != 0,
            "inherited permissions must be stripped (SE_DACL_PROTECTED)"
        );

        let mut size_info = ACL_SIZE_INFORMATION::default();
        GetAclInformation(
            dacl,
            &mut size_info as *mut ACL_SIZE_INFORMATION as *mut c_void,
            std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
        .expect("query ACL size info");
        assert_eq!(
            size_info.AceCount, 1,
            "DACL must contain exactly 1 ACE for the current user SID"
        );

        if !sd.0.is_null() {
            let _ = LocalFree(HLOCAL(sd.0));
        }
    }
}

#[test]
fn vault_directory_resolution_supports_portable_and_standard_modes() {
    let temp = tempdir().expect("create temp dir");
    let exe_dir = temp.path().join("bin");
    std::fs::create_dir_all(&exe_dir).unwrap();

    let standard = resolve_from_exe_dir(&exe_dir, Some(PathBuf::from(r"C:\Users\Test\AppData\Local")))
        .expect("standard resolution");
    assert!(!standard.portable_mode);
    assert_eq!(standard.vault_dir, PathBuf::from(r"C:\Users\Test\AppData\Local\FiT"));

    std::fs::write(exe_dir.join("fit.portable"), b"").unwrap();
    let portable = resolve_from_exe_dir(&exe_dir, Some(PathBuf::from(r"C:\Users\Test\AppData\Local")))
        .expect("portable resolution");
    assert!(portable.portable_mode);
    assert_eq!(portable.vault_dir, exe_dir.join("FiT_Vault"));
}

#[test]
fn win32_capture_shield_and_frame_toggle_live_on_top_level_window() {
    use windows::core::w;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowDisplayAffinity, CW_USEDEFAULT,
        WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };

    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("FiTCaptureShieldTest"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            320,
            240,
            None,
            None,
            hinstance,
            None,
        )
        .expect("create top level test window");

        let hwnd_isize = hwnd.0 as isize;
        assert!(WindowSystemPort::set_capture_shield(hwnd_isize, true));
        let mut affinity = 0u32;
        GetWindowDisplayAffinity(hwnd, &mut affinity).expect("query affinity shielded");
        assert_eq!(affinity, WDA_EXCLUDEFROMCAPTURE.0);

        // Allow screenshots & screen recording (WDA_NONE)
        assert!(WindowSystemPort::set_capture_shield(hwnd_isize, false));
        GetWindowDisplayAffinity(hwnd, &mut affinity).expect("query affinity allowed");
        assert_eq!(affinity, WDA_NONE.0);

        WindowSystemPort::set_dark_frame(hwnd_isize, false);
        WindowSystemPort::set_dark_frame(hwnd_isize, true);

        let _ = DestroyWindow(hwnd);
    }
}
