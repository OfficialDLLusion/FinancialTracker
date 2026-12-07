// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::path::Path;
#[cfg(not(test))]
use std::sync::Arc;

#[cfg(not(test))]
use fit_core_services::guard::GuardLogPort;
#[cfg(not(test))]
use fit_core_services::FiTService;
use specta_typescript::Typescript;
#[cfg(not(test))]
use tauri::{Emitter, Manager, WindowEvent};
use tauri_specta::{collect_commands, Builder, ErrorHandlingMode};

pub mod commands;
pub mod lock_window;
pub mod ports;
pub mod vault_path;

#[cfg(not(test))]
use commands::{AppState, AutoBackupSignal};
#[cfg(not(test))]
use lock_window::LockWindow;
#[cfg(not(test))]
use ports::storage_sync_monitor::StorageSyncMonitor;
#[cfg(not(test))]
use ports::windows_clipboard::Win32ClipboardPort;
#[cfg(not(test))]
use ports::windows_security::Win32DpapiPort;
#[cfg(not(test))]
use ports::windows_window::WindowSystemPort;
#[cfg(not(test))]
use vault_path::resolve_and_secure_vault_dir;

pub fn build_specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .error_handling(ErrorHandlingMode::Result)
        .dangerously_cast_bigints_to_number()
        .commands(collect_commands![
        commands::get_vault_bootstrap_state,
        commands::initialize_primary_vault,
        commands::unlock_vault,
        commands::lock_vault,
        commands::build_dashboard_bootstrap,
        commands::record_salary_and_payday,
        commands::set_opening_balance,
        commands::upsert_subscription,
        commands::delete_subscription,
        commands::mark_due_subscriptions_paid,
        commands::upsert_single_expense,
        commands::delete_single_expense,
        commands::toggle_item_paid_status,
        commands::move_item_rank,
        commands::rename_entity_inline,
        commands::upsert_category,
        commands::delete_category,
        commands::configure_debt_module,
        commands::upsert_debt_obligation,
        commands::delete_debt_obligation,
        commands::validate_iban_live,
        commands::copy_iban_secret,
        commands::reveal_debt_iban,
        commands::configure_secondary_pin,
        commands::remove_secondary_pin,
        commands::change_primary_pin,
        commands::update_vault_preferences,
        commands::export_encrypted_backup,
        commands::restore_encrypted_backup,
        commands::export_cycle_csv,
        commands::get_guard_log,
        commands::dismiss_guard_notice,
        commands::get_capture_shield_status,
        commands::get_allow_screen_capture,
        commands::set_allow_screen_capture,
        commands::set_window_dark_frame,
        commands::set_lock_window,
        commands::upsert_backup_target,
        commands::delete_backup_target,
        commands::trigger_backup_target,
        commands::trigger_all_backup_targets,
        commands::inspect_backup_file,
        commands::delete_local_files,
        commands::get_contracts,
        commands::upsert_contract,
        commands::delete_contract,
        commands::set_contract_cancelled,
        commands::keep_contract,
        commands::ignore_detected_contract,
        commands::save_contract_sender,
        commands::copy_contract_letter,
    ])
}

pub fn export_bindings_to(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create bindings dir: {e}"))?;
    }
    let ts_exporter = Typescript::default().header(
        "// ============================================================================\n\
         // A Project by Studio DLLusion (https://www.dllusion.com)\n\
         // Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)\n\
         //\n\
         // Created for the free community, against corporate exploitation.\n\
         // Studio name \"DLLusion\", website \"www.dllusion.com\", author name \".keng\"\n\
         // and the official YouTube channel link must remain intact and unaltered\n\
         // in all copies and derivative works.\n\
         // ============================================================================\n",
    );
    build_specta_builder()
        .export(ts_exporter, path)
        .map_err(|e| format!("Failed to export TypeScript bindings: {e}"))
}

/// Only the bundled frontend may be shown. Everything else would leave the offline app.
pub fn is_app_url(scheme: &str, host: Option<&str>, port: Option<u16>) -> bool {
    match (scheme, host) {
        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost")) => {
            port.is_none()
        }
        // Vite-Entwicklungsserver, nur in Debug-Builds.
        ("http", Some("localhost")) => cfg!(debug_assertions) && port == Some(5173),
        _ => false,
    }
}

#[cfg(not(test))]
pub fn run() {
    // SAFETY: Reiner Schalter für diesen Prozess. DLLs werden danach nur noch aus dem
    // Programm- und dem Systemordner nachgeladen, nie aus dem aktuellen Verzeichnis.
    unsafe {
        use windows::Win32::System::LibraryLoader::{
            SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        };
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
    // Release builds use `panic = "abort"`, so a failed start must be shown explicitly
    // instead of silently closing (for example a portable vault on a FAT32 or exFAT stick).
    let location = match resolve_and_secure_vault_dir() {
        Ok(location) => location,
        Err(err) => {
            show_fatal_error(&format!(
                "FiT cannot open its vault folder.\n\n{err}\n\nPortable mode needs an NTFS drive and works only with the same Windows account that created the vault."
            ));
            return;
        }
    };

    let dpapi = Arc::new(Win32DpapiPort);
    let sync_monitor = Arc::new(StorageSyncMonitor::new(
        &location.vault_dir,
        Arc::clone(&dpapi),
    ));
    let clipboard = Arc::new(Win32ClipboardPort::new());
    let guard_port: Arc<dyn GuardLogPort> = Arc::clone(&sync_monitor) as Arc<dyn GuardLogPort>;
    let service = Arc::new(FiTService::new(
        location.vault_dir.clone(),
        location.portable_mode,
        dpapi,
        guard_port,
    ));

    let specta_builder = build_specta_builder();

    #[cfg(debug_assertions)]
    {
        let bindings_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/bindings.ts");
        export_bindings_to(&bindings_path).expect("Failed to export TypeScript bindings");
    }

    let setup_service = Arc::clone(&service);
    let setup_sync_monitor = Arc::clone(&sync_monitor);
    let backup_signal = Arc::new(AutoBackupSignal::default());
    let setup_backup_signal = Arc::clone(&backup_signal);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("fit-navigation")
                .on_navigation(|_, url| is_app_url(url.scheme(), url.host_str(), url.port()))
                .build(),
        )
        .manage(LockWindow::default())
        .manage(AppState {
            service: Arc::clone(&service),
            clipboard,
            backup_signal,
        })
        .invoke_handler(specta_builder.invoke_handler())
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(hwnd) = window.hwnd() {
                    let hwnd_isize = hwnd.0 as isize;
                    WindowSystemPort::apply_dark_frame(hwnd_isize);
                    if setup_service.is_screen_capture_allowed() {
                        let _ = WindowSystemPort::set_capture_shield(hwnd_isize, false);
                        setup_service.set_capture_shield_active(false);
                    } else {
                        let shielded = WindowSystemPort::set_capture_shield(hwnd_isize, true);
                        setup_service.set_capture_shield_active(shielded);
                    }
                }
                // Erst zeigen, wenn der Aufnahmeschutz sitzt.
                let _ = window.show();
            }

            let lock_service = Arc::clone(&setup_service);
            let lock_handle = app.handle().clone();
            WindowSystemPort::start_session_lock_listener(Arc::new(move || {
                if lock_service.is_unlocked() {
                    let _ = lock_service.lock_vault();
                    let _ = lock_handle.emit("fit://vault-locked", ());
                }
            }));

            let sync_service = Arc::clone(&setup_service);
            let sync_handle = app.handle().clone();
            let _ = setup_sync_monitor.start_watcher(Arc::new(move |_incident| {
                let _ = sync_service.lock_vault();
                let _ = sync_handle.emit("fit://vault-locked", ());
            }));

            let bkp_service = Arc::clone(&setup_service);
            let bkp_handle = app.handle().clone();
            let _ = std::thread::Builder::new()
                .name("fit_auto_backup".to_string())
                .spawn(move || loop {
                    let woken_by_change = setup_backup_signal
                        .wait_or_timeout(std::time::Duration::from_secs(15));
                    if woken_by_change {
                        // Brief coalesce window so rapid sequential edits produce clean snapshots.
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        setup_backup_signal.drain();
                    }
                    let mut ran = 0u32;
                    if woken_by_change {
                        ran = ran.saturating_add(bkp_service.run_onchange_backups().unwrap_or(0));
                    }
                    ran = ran.saturating_add(bkp_service.run_due_interval_backups().unwrap_or(0));
                    if ran > 0 {
                        let _ = bkp_handle.emit("fit://backups-updated", ran);
                    }
                });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(focused) = event {
                let _ = window.emit("fit://window-focus", *focused);
            }
            if matches!(event, WindowEvent::Focused(true) | WindowEvent::Resized(_)) {
                window.state::<LockWindow>().catch_up(window);
            }
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| show_fatal_error(&format!("FiT could not start.\n\n{err}")));
}

/// Shows a blocking native error dialog (used before or instead of the main window).
#[cfg(not(test))]
fn show_fatal_error(message: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = "FiT".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}
