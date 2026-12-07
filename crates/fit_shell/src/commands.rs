// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use fit_core_services::contracts::{ContractsOverview, UpsertContractInput};
use fit_core_services::dto::{
    BackupFileInspection, DashboardBootstrapPayload, DeleteLocalFilesResult, ExportResultView,
    IbanValidationView, ItemKind, RankEntityKind, RenameEntityKind, UpsertBackupTargetInput,
    UpsertCategoryInput, UpsertDebtInput, UpsertExpenseInput, UpsertSubscriptionInput,
    VaultBootstrapState,
};
use fit_core_services::guard::GuardIncident;
use fit_core_services::FiTService;
use fit_domain::error::DomainError;
use tauri::State;
use zeroize::Zeroizing;

use crate::lock_window::LockWindow;
use crate::ports::windows_clipboard::Win32ClipboardPort;
use crate::ports::windows_window::WindowSystemPort;

#[derive(Default)]
pub struct AutoBackupSignal {
    dirty: Mutex<bool>,
    cvar: Condvar,
}

impl AutoBackupSignal {
    pub fn notify_data_changed(&self) {
        if let Ok(mut guard) = self.dirty.lock() {
            *guard = true;
            self.cvar.notify_one();
        }
    }

    pub fn wait_or_timeout(&self, timeout: std::time::Duration) -> bool {
        let Ok(guard) = self.dirty.lock() else {
            return false;
        };
        if *guard {
            let mut g = guard;
            *g = false;
            return true;
        }
        let Ok((mut g, _)) = self.cvar.wait_timeout(guard, timeout) else {
            return false;
        };
        let was_dirty = *g;
        *g = false;
        was_dirty
    }

    pub fn drain(&self) {
        if let Ok(mut guard) = self.dirty.lock() {
            *guard = false;
        }
    }
}

pub struct AppState {
    pub service: Arc<FiTService>,
    pub clipboard: Arc<Win32ClipboardPort>,
    pub backup_signal: Arc<AutoBackupSignal>,
}

/// Runs `f` on Tauri's blocking thread pool so Argon2id key derivation, SQLCipher work and
/// backups never freeze the window (commands used to run on the main thread).
async fn run_blocking<T, F>(state: &State<'_, AppState>, f: F) -> Result<T, DomainError>
where
    T: Send + 'static,
    F: FnOnce(&FiTService) -> Result<T, DomainError> + Send + 'static,
{
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || f(&service))
        .await
        .map_err(|_| DomainError::StorageFailure("Background task stopped unexpectedly.".into()))?
}

async fn run_mutating_blocking<T, F>(state: &State<'_, AppState>, f: F) -> Result<T, DomainError>
where
    T: Send + 'static,
    F: FnOnce(&FiTService) -> Result<T, DomainError> + Send + 'static,
{
    let out = run_blocking(state, f).await?;
    state.backup_signal.notify_data_changed();
    Ok(out)
}

#[tauri::command]
#[specta::specta]
pub async fn get_vault_bootstrap_state(
    state: State<'_, AppState>,
) -> Result<VaultBootstrapState, DomainError> {
    run_blocking(&state, |s| s.get_vault_bootstrap_state()).await
}

#[tauri::command]
#[specta::specta]
pub async fn initialize_primary_vault(
    state: State<'_, AppState>,
    pin: String,
    salary_cents: i64,
    payday_day: u8,
    currency_code: String,
) -> Result<DashboardBootstrapPayload, DomainError> {
    let pin = Zeroizing::new(pin);
    run_blocking(&state, move |s| {
        s.initialize_primary_vault(&pin, salary_cents, payday_day, &currency_code)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn unlock_vault(
    state: State<'_, AppState>,
    pin: String,
) -> Result<DashboardBootstrapPayload, DomainError> {
    let pin = Zeroizing::new(pin);
    run_blocking(&state, move |s| s.unlock_vault(&pin)).await
}

#[tauri::command]
#[specta::specta]
pub async fn lock_vault(state: State<'_, AppState>) -> Result<(), DomainError> {
    run_blocking(&state, |s| s.lock_vault()).await
}

#[tauri::command]
#[specta::specta]
pub async fn build_dashboard_bootstrap(
    state: State<'_, AppState>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| s.build_dashboard_bootstrap(cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn record_salary_and_payday(
    state: State<'_, AppState>,
    amount_cents: i64,
    payday_day: u8,
    currency_code: Option<String>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| {
        s.record_salary_and_payday(amount_cents, payday_day, currency_code, cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn set_opening_balance(
    state: State<'_, AppState>,
    amount_cents: i64,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.set_opening_balance(amount_cents, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn upsert_subscription(
    state: State<'_, AppState>,
    input: UpsertSubscriptionInput,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.upsert_subscription(input, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_subscription(
    state: State<'_, AppState>,
    id: String,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.delete_subscription(&id, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn mark_due_subscriptions_paid(
    state: State<'_, AppState>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.mark_due_subscriptions_paid(cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn upsert_single_expense(
    state: State<'_, AppState>,
    input: UpsertExpenseInput,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.upsert_single_expense(input, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_single_expense(
    state: State<'_, AppState>,
    id: String,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.delete_single_expense(&id, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn toggle_item_paid_status(
    state: State<'_, AppState>,
    item_kind: ItemKind,
    id: String,
    cycle_index: i32,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| {
        s.toggle_item_paid_status(item_kind, &id, cycle_index, cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn move_item_rank(
    state: State<'_, AppState>,
    entity_kind: RankEntityKind,
    id: String,
    target_category_id: Option<String>,
    prev_rank: Option<String>,
    next_rank: Option<String>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| {
        s.move_item_rank(
            entity_kind,
            &id,
            target_category_id,
            prev_rank,
            next_rank,
            cycle_offset,
        )
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn rename_entity_inline(
    state: State<'_, AppState>,
    entity_kind: RenameEntityKind,
    id: String,
    new_title: String,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| {
        s.rename_entity_inline(entity_kind, &id, &new_title, cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn upsert_category(
    state: State<'_, AppState>,
    input: UpsertCategoryInput,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.upsert_category(input, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_category(
    state: State<'_, AppState>,
    id: String,
    reassign_to_category_id: Option<String>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| {
        s.delete_category(&id, reassign_to_category_id, cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn configure_debt_module(
    state: State<'_, AppState>,
    enabled: bool,
    dismissed_prompt: bool,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| {
        s.configure_debt_module(enabled, dismissed_prompt, cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn upsert_debt_obligation(
    state: State<'_, AppState>,
    input: UpsertDebtInput,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.upsert_debt_obligation(input, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_debt_obligation(
    state: State<'_, AppState>,
    id: String,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_mutating_blocking(&state, move |s| s.delete_debt_obligation(&id, cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub fn validate_iban_live(state: State<'_, AppState>, raw: String) -> IbanValidationView {
    state.service.validate_iban_live(&raw)
}

#[tauri::command]
#[specta::specta]
pub async fn copy_iban_secret(
    state: State<'_, AppState>,
    debt_id: String,
) -> Result<(), DomainError> {
    let secret = run_blocking(&state, move |s| s.get_debt_iban_secret(&debt_id)).await?;
    state.clipboard.copy_secret_auto_clear(secret, 20)
}

/// Returns the full formatted IBAN only when the user explicitly reveals or edits it.
#[tauri::command]
#[specta::specta]
pub async fn reveal_debt_iban(
    state: State<'_, AppState>,
    debt_id: String,
) -> Result<String, DomainError> {
    run_blocking(&state, move |s| s.reveal_debt_iban(&debt_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn configure_secondary_pin(
    state: State<'_, AppState>,
    primary_pin: String,
    secondary_pin: String,
) -> Result<(), DomainError> {
    let primary_pin = Zeroizing::new(primary_pin);
    let secondary_pin = Zeroizing::new(secondary_pin);
    run_blocking(&state, move |s| {
        s.configure_secondary_pin(&primary_pin, &secondary_pin)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn remove_secondary_pin(
    state: State<'_, AppState>,
    primary_pin: String,
) -> Result<(), DomainError> {
    let primary_pin = Zeroizing::new(primary_pin);
    run_blocking(&state, move |s| s.remove_secondary_pin(&primary_pin)).await
}

#[tauri::command]
#[specta::specta]
pub async fn change_primary_pin(
    state: State<'_, AppState>,
    old_pin: String,
    new_pin: String,
) -> Result<(), DomainError> {
    let old_pin = Zeroizing::new(old_pin);
    let new_pin = Zeroizing::new(new_pin);
    run_blocking(&state, move |s| s.change_primary_pin(&old_pin, &new_pin)).await
}

#[tauri::command]
#[specta::specta]
pub async fn update_vault_preferences(
    state: State<'_, AppState>,
    backup_folder: Option<String>,
    privacy_blur_on_unfocus: bool,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| {
        s.update_vault_preferences(backup_folder, privacy_blur_on_unfocus, cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn export_encrypted_backup(
    state: State<'_, AppState>,
    destination_folder: String,
    backup_pin: String,
) -> Result<ExportResultView, DomainError> {
    let backup_pin = Zeroizing::new(backup_pin);
    run_blocking(&state, move |s| {
        s.export_encrypted_backup(&PathBuf::from(destination_folder), &backup_pin)
    })
    .await
}

/// Restores a `.fitbackup` file into the vault folder and unlocks it with `new_pin`.
#[tauri::command]
#[specta::specta]
pub async fn restore_encrypted_backup(
    state: State<'_, AppState>,
    backup_path: String,
    backup_password: String,
    new_pin: String,
) -> Result<DashboardBootstrapPayload, DomainError> {
    let backup_password = Zeroizing::new(backup_password);
    let new_pin = Zeroizing::new(new_pin);
    run_blocking(&state, move |s| {
        s.restore_encrypted_backup(&PathBuf::from(backup_path), &backup_password, &new_pin)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn export_cycle_csv(
    state: State<'_, AppState>,
    destination_path: String,
    cycle_offset: i32,
) -> Result<ExportResultView, DomainError> {
    run_blocking(&state, move |s| {
        s.export_cycle_csv(&PathBuf::from(destination_path), cycle_offset)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn get_guard_log(state: State<'_, AppState>) -> Result<Vec<GuardIncident>, DomainError> {
    run_blocking(&state, |s| s.get_guard_log()).await
}

#[tauri::command]
#[specta::specta]
pub async fn dismiss_guard_notice(
    state: State<'_, AppState>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| s.dismiss_guard_notice(cycle_offset)).await
}

#[tauri::command]
#[specta::specta]
pub fn get_capture_shield_status(state: State<'_, AppState>) -> bool {
    state.service.is_capture_shield_active()
}

/// Returns whether screenshots and screen recordings are currently allowed.
#[tauri::command]
#[specta::specta]
pub fn get_allow_screen_capture(state: State<'_, AppState>) -> bool {
    state.service.is_screen_capture_allowed()
}

/// Toggles Win32 screen capture protection live on the main window and persists the choice.
#[tauri::command]
#[specta::specta]
pub async fn set_allow_screen_capture(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    allow: bool,
    cycle_offset: i32,
) -> Result<Option<DashboardBootstrapPayload>, DomainError> {
    if allow {
        // Erst prüft das Backend den Sperrstatus, dann fällt der Schutz am Fenster.
        run_blocking(&state, |s| s.set_allow_screen_capture(true)).await?;
    }
    if let Ok(hwnd) = window.hwnd() {
        let hwnd_isize = hwnd.0 as isize;
        if allow {
            let _ = WindowSystemPort::set_capture_shield(hwnd_isize, false);
            state.service.set_capture_shield_active(false);
        } else {
            let shielded = WindowSystemPort::set_capture_shield(hwnd_isize, true);
            state.service.set_capture_shield_active(shielded);
        }
    }
    run_blocking(&state, move |s| {
        if !allow {
            s.set_allow_screen_capture(false)?;
        }
        if s.is_unlocked() {
            s.build_dashboard_bootstrap(cycle_offset).map(Some)
        } else {
            Ok(None)
        }
    })
    .await
}

/// Updates the native Windows immersive dark or light window frame to match the active theme.
#[tauri::command]
#[specta::specta]
pub fn set_window_dark_frame(window: tauri::WebviewWindow, dark: bool) {
    if let Ok(hwnd) = window.hwnd() {
        WindowSystemPort::set_dark_frame(hwnd.0 as isize, dark);
    }
}

/// Switches the main window between the small lock window and the full app window.
#[tauri::command]
#[specta::specta]
pub fn set_lock_window(
    window: tauri::WebviewWindow,
    lock_window: State<'_, LockWindow>,
    locked: bool,
) {
    lock_window.set_locked(&window.as_ref().window(), locked);
}

/// Creates or updates a multi folder backup target rule.
#[tauri::command]
#[specta::specta]
pub async fn upsert_backup_target(
    state: State<'_, AppState>,
    input: UpsertBackupTargetInput,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| s.upsert_backup_target(input, cycle_offset)).await
}

/// Removes a multi folder backup target rule.
#[tauri::command]
#[specta::specta]
pub async fn delete_backup_target(
    state: State<'_, AppState>,
    id: String,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| s.delete_backup_target(&id, cycle_offset)).await
}

/// Immediately executes one configured backup target folder.
#[tauri::command]
#[specta::specta]
pub async fn trigger_backup_target(
    state: State<'_, AppState>,
    id: String,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| s.trigger_backup_target(&id, cycle_offset)).await
}

/// Immediately executes all enabled backup target folders.
#[tauri::command]
#[specta::specta]
pub async fn trigger_all_backup_targets(
    state: State<'_, AppState>,
    cycle_offset: i32,
) -> Result<DashboardBootstrapPayload, DomainError> {
    run_blocking(&state, move |s| s.trigger_all_backup_targets(cycle_offset)).await
}

/// Returns contracts, detected contracts and the letter sender.
#[tauri::command]
#[specta::specta]
pub async fn get_contracts(state: State<'_, AppState>) -> Result<ContractsOverview, DomainError> {
    run_blocking(&state, |s| s.get_contracts()).await
}

/// Creates or updates a contract.
#[tauri::command]
#[specta::specta]
pub async fn upsert_contract(
    state: State<'_, AppState>,
    input: UpsertContractInput,
) -> Result<ContractsOverview, DomainError> {
    run_mutating_blocking(&state, move |s| s.upsert_contract(input)).await
}

/// Deletes a contract without touching its subscription or expenses.
#[tauri::command]
#[specta::specta]
pub async fn delete_contract(
    state: State<'_, AppState>,
    id: String,
) -> Result<ContractsOverview, DomainError> {
    run_mutating_blocking(&state, move |s| s.delete_contract(&id)).await
}

/// Marks a contract as cancelled, or takes that back.
#[tauri::command]
#[specta::specta]
pub async fn set_contract_cancelled(
    state: State<'_, AppState>,
    id: String,
    cancelled: bool,
) -> Result<ContractsOverview, DomainError> {
    run_mutating_blocking(&state, move |s| s.set_contract_cancelled(&id, cancelled)).await
}

/// Keeps a contract on purpose and silences its current deadline.
#[tauri::command]
#[specta::specta]
pub async fn keep_contract(
    state: State<'_, AppState>,
    id: String,
) -> Result<ContractsOverview, DomainError> {
    run_mutating_blocking(&state, move |s| s.keep_contract(&id)).await
}

/// Hides a detected contract for good.
#[tauri::command]
#[specta::specta]
pub async fn ignore_detected_contract(
    state: State<'_, AppState>,
    source_key: String,
) -> Result<ContractsOverview, DomainError> {
    run_mutating_blocking(&state, move |s| s.ignore_detected_contract(&source_key)).await
}

/// Stores the sender of cancellation letters inside the vault.
#[tauri::command]
#[specta::specta]
pub async fn save_contract_sender(
    state: State<'_, AppState>,
    sender: String,
) -> Result<(), DomainError> {
    run_mutating_blocking(&state, move |s| s.save_contract_sender(&sender)).await
}

/// Copies a cancellation letter. The clipboard is cleared again after two minutes.
#[tauri::command]
#[specta::specta]
pub fn copy_contract_letter(state: State<'_, AppState>, text: String) -> Result<(), DomainError> {
    let text = Zeroizing::new(text);
    if !state.service.is_unlocked() {
        return Err(DomainError::VaultLocked);
    }
    if text.len() > 20_000 {
        return Err(DomainError::InvalidTitle);
    }
    state.clipboard.copy_secret_auto_clear(text, 120)
}

/// Inspects a `.fitbackup` file header to detect whether a backup password is needed.
#[tauri::command]
#[specta::specta]
pub fn inspect_backup_file(
    state: State<'_, AppState>,
    backup_path: String,
) -> BackupFileInspection {
    state.service.inspect_backup(&PathBuf::from(backup_path))
}

/// Deletes local vault files (and optionally all `.fitbackup` files) and resets the app.
#[tauri::command]
#[specta::specta]
pub async fn delete_local_files(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    pin: String,
    delete_backups: bool,
) -> Result<DeleteLocalFilesResult, DomainError> {
    let pin = Zeroizing::new(pin);
    let result = run_blocking(&state, move |s| {
        s.delete_local_files_and_reset(&pin, delete_backups)
    })
    .await?;
    if let Ok(hwnd) = window.hwnd() {
        let shielded = WindowSystemPort::set_capture_shield(hwnd.0 as isize, true);
        state.service.set_capture_shield_active(shielded);
    }
    Ok(result)
}
