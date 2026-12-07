// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use fit_domain::copy::{sanitize_ui_copy, UiCopy};
use fit_domain::debt::{DebtObligation, IbanCode};
use fit_domain::entities::{
    validate_billing_month, validate_title, BillingCadence, CalendarDate, Category,
    CategoryScope, OneTimeExpense, PaymentStatus, SalarySchedule, Subscription,
};
use fit_domain::error::DomainError;
use fit_domain::lexorank::LexoRank;
use fit_domain::money::{
    check_minor_units, format_amount, format_date_csv, format_date_human, parse_decimal_to_cents,
    MAX_SAFE_AMOUNT_CENTS, PREDEFINED_CURRENCIES,
};
use fit_domain::payday::{BillingCycle, PaydayAnchor};
use fit_domain::rollover::{MonthlyRollover, PeriodSnapshot};
use fit_storage::{
    with_savepoint, CategoryRepository, CheckpointCache, DebtRepository, EncryptedDatabase,
    ExpenseRepository, LedgerRepository, SubscriptionRepository, SubscriptionTerms,
};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{
    build_secondary_db, dek_hex_to_bytes, dek_to_hex, random_dek_hex, validate_backup_password,
    validate_pin_format, write_file_atomically, BackupSeal, DpapiKeyPort, VaultManifest, VaultMode,
    MANIFEST_FILE_NAME, MANIFEST_MIRROR_FILE_NAME, PRIMARY_DB_FILE_NAME, SECONDARY_DB_FILE_NAME,
};

/// Largest supported distance (in cycles, about 50 years) between the viewed and the current cycle.
pub const MAX_CYCLE_OFFSET: i32 = 600;
/// Failed unlock attempts allowed before an increasing delay applies.
const FREE_UNLOCK_ATTEMPTS: u32 = 3;
/// Upper bound of the delay between failed unlock attempts.
const MAX_UNLOCK_DELAY_SECS: u64 = 30;
const SHELL_PREFS_FILE_NAME: &str = "shell_prefs.json";
/// Verschlüsselte Kopie des Tresors vor einer Schema-Migration.
const MIGRATION_BACKUP_FILE_NAME: &str = "vault.db.premigration";
/// Bei jeder Änderung der Übertragsrechnung erhöhen: alte Checkpoints werden dann verworfen.
const ROLLOVER_ENGINE_VERSION: &str = "3";

use crate::dto::{
    build_security_badges, BackupFileInspection, BackupTargetView, BackupTriggerKind, CategoryView,
    CycleHeaderView, CycleProgressView, DashboardBootstrapPayload, DebtModuleStateView,
    DebtObligationView, DeleteLocalFilesResult, ExportResultView, GuardNoticeView,
    IbanValidationView, ItemKind, PriorCyclePreviewView, RankEntityKind, RenameEntityKind,
    RolloverStripView, SalaryScheduleView, SingleExpenseView, SubscriptionView,
    UpsertBackupTargetInput, UpsertCategoryInput, UpsertDebtInput, UpsertExpenseInput,
    UpsertSubscriptionInput, VaultBootstrapState, VaultSettingsView,
};
use crate::export::{
    decrypt_backup_auto, export_cycle_csv, export_encrypted_backup, export_quick_pin_backup,
    inspect_backup_file, BackupContents,
};
use crate::guard::{GuardIncident, GuardLogPort};
use crate::path_guard::ensure_local_path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ShellPrefs {
    #[serde(default)]
    allow_screen_capture: bool,
    #[serde(default)]
    known_backup_folders: Vec<String>,
}

// Bewusst ohne Debug: das Backup-Passwort darf nie in eine Ausgabe geraten.
#[derive(Clone, Serialize, Deserialize)]
struct StoredBackupTarget {
    id: String,
    label: String,
    folder_path: String,
    trigger_kind: BackupTriggerKind,
    interval_minutes: u32,
    enabled: bool,
    #[serde(default)]
    backup_password: Option<String>,
    #[serde(default)]
    last_backup_at: Option<String>,
    #[serde(default)]
    last_backup_epoch_secs: Option<i64>,
    #[serde(default)]
    backup_count: u32,
    #[serde(default)]
    last_error: Option<String>,
}

pub(crate) struct VaultSession {
    mode: VaultMode,
    _dek_hex: Zeroizing<String>,
    pub(crate) db: EncryptedDatabase,
    cache: CheckpointCache,
    /// Versiegelt Schnellbackups PIN-gebunden, ohne die PIN im Speicher zu halten.
    backup_seal: BackupSeal,
}

/// Core application service orchestrating local cryptography, SQLCipher storage,
/// incremental cycle rollover, workspace profile isolation, and export workflows.
pub struct FiTService {
    vault_dir: PathBuf,
    portable_mode: bool,
    dpapi: Arc<dyn DpapiKeyPort>,
    guard_log: Arc<dyn GuardLogPort>,
    capture_shield_active: AtomicBool,
    allow_screen_capture: AtomicBool,
    session: Mutex<Option<VaultSession>>,
    today_override: Mutex<Option<NaiveDate>>,
    /// Consecutive failed unlock attempts and the time of the last failure.
    failed_unlocks: Mutex<(u32, Option<std::time::Instant>)>,
    /// Lässt PIN-Prüfungen nur nacheinander zu, sonst umgingen parallele Aufrufe die Wartezeit.
    pin_gate: Mutex<()>,
}

impl FiTService {
    /// Constructs a new `FiTService` bound to `vault_dir` and injected OS ports.
    pub fn new(
        vault_dir: PathBuf,
        portable_mode: bool,
        dpapi: Arc<dyn DpapiKeyPort>,
        guard_log: Arc<dyn GuardLogPort>,
    ) -> Self {
        let initial_prefs = load_shell_prefs(&vault_dir);
        Self {
            vault_dir,
            portable_mode,
            dpapi,
            guard_log,
            capture_shield_active: AtomicBool::new(false),
            allow_screen_capture: AtomicBool::new(initial_prefs.allow_screen_capture),
            session: Mutex::new(None),
            today_override: Mutex::new(None),
            failed_unlocks: Mutex::new((0, None)),
            pin_gate: Mutex::new(()),
        }
    }

    /// Resolves the cycle at `offset` relative to today, rejecting offsets beyond `MAX_CYCLE_OFFSET`.
    fn checked_cycle_at_offset(
        &self,
        anchor: PaydayAnchor,
        offset: i32,
    ) -> Result<BillingCycle, DomainError> {
        if offset.unsigned_abs() > MAX_CYCLE_OFFSET as u32 {
            return Err(DomainError::CycleOutOfRange);
        }
        Ok(BillingCycle::cycle_at_offset(anchor, self.current_date(), offset))
    }

    /// Rejects cycle indices more than `MAX_CYCLE_OFFSET` cycles away from the current cycle.
    fn check_cycle_index_in_range(
        &self,
        anchor: PaydayAnchor,
        cycle_index: i32,
    ) -> Result<(), DomainError> {
        let current = BillingCycle::cycle_for_date(anchor, self.current_date()).cycle_index;
        if (i64::from(cycle_index) - i64::from(current)).abs() > i64::from(MAX_CYCLE_OFFSET) {
            return Err(DomainError::CycleOutOfRange);
        }
        Ok(())
    }

    /// Waits out the back off delay after repeated failed unlock attempts.
    fn throttle_unlock_attempt(&self) {
        let wait = {
            let Ok(guard) = self.failed_unlocks.lock() else {
                return;
            };
            let (failures, last) = *guard;
            if failures < FREE_UNLOCK_ATTEMPTS {
                return;
            }
            let exp = (failures - FREE_UNLOCK_ATTEMPTS).min(5);
            let delay = std::time::Duration::from_secs((1u64 << exp).min(MAX_UNLOCK_DELAY_SECS));
            let elapsed = last.map(|t| t.elapsed()).unwrap_or(delay);
            delay.saturating_sub(elapsed)
        };
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }

    /// Verifies `pin` against either profile with the same back off as an unlock.
    ///
    /// Both profiles count on purpose: rejecting the Secondary PIN would reveal it as such.
    fn authorize_pin(&self, pin: &str) -> Result<(VaultMode, Zeroizing<String>), DomainError> {
        let manifest = VaultManifest::load(&self.vault_dir)?;
        self.throttled_pin_check(|| manifest.unlock(pin, &*self.dpapi))
    }

    /// Runs one PIN check at a time with the back off delay and records its outcome.
    fn throttled_pin_check<T>(
        &self,
        check: impl FnOnce() -> Result<T, DomainError>,
    ) -> Result<T, DomainError> {
        let _gate = self
            .pin_gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.throttle_unlock_attempt();
        let result = check();
        match result {
            Ok(_) => self.record_unlock_result(true),
            Err(DomainError::InvalidPin) => self.record_unlock_result(false),
            Err(_) => {}
        }
        result
    }

    fn record_unlock_result(&self, success: bool) {
        if let Ok(mut guard) = self.failed_unlocks.lock() {
            if success {
                *guard = (0, None);
            } else {
                guard.0 = guard.0.saturating_add(1);
                guard.1 = Some(std::time::Instant::now());
            }
        }
    }

    /// Makes sure `vault_ext.db` exists. Without a Secondary profile it is a decoy sealed with a
    /// random throwaway key, so the folder never reveals whether a Secondary PIN is configured.
    fn ensure_secondary_db_exists(&self) -> Result<(), DomainError> {
        let path = self.vault_dir.join(SECONDARY_DB_FILE_NAME);
        if path.exists() {
            return Ok(());
        }
        build_secondary_db(&path, &random_dek_hex(), self.current_date(), "EUR")
    }

    /// Updates whether the Win32 hardware capture shield (`WDA_EXCLUDEFROMCAPTURE`) is active.
    pub fn set_capture_shield_active(&self, active: bool) {
        self.capture_shield_active.store(active, Ordering::SeqCst);
    }

    /// Returns whether the Win32 hardware capture shield is currently active.
    pub fn is_capture_shield_active(&self) -> bool {
        self.capture_shield_active.load(Ordering::SeqCst)
    }

    /// Returns whether screenshots and screen recordings are allowed by user preference.
    pub fn is_screen_capture_allowed(&self) -> bool {
        self.allow_screen_capture.load(Ordering::SeqCst)
    }

    /// Persists whether screenshots and screen recordings are allowed on disk.
    ///
    /// Allowing them needs an unlocked vault. Turning the protection back on is always possible.
    pub fn set_allow_screen_capture(&self, allow: bool) -> Result<(), DomainError> {
        if allow && !self.is_unlocked() {
            return Err(DomainError::VaultLocked);
        }
        self.allow_screen_capture.store(allow, Ordering::SeqCst);
        let mut prefs = load_shell_prefs(&self.vault_dir);
        prefs.allow_screen_capture = allow;
        save_shell_prefs(&self.vault_dir, &prefs)
    }

    fn record_known_backup_folders(&self, folders: &[String]) {
        let mut prefs = load_shell_prefs(&self.vault_dir);
        for raw in folders {
            let trimmed = raw.trim();
            if !trimmed.is_empty()
                && !prefs
                    .known_backup_folders
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(trimmed))
            {
                prefs.known_backup_folders.push(trimmed.to_string());
            }
        }
        let _ = save_shell_prefs(&self.vault_dir, &prefs);
    }

    /// Returns `true` if a vault session is currently unlocked in memory.
    pub fn is_unlocked(&self) -> bool {
        self.session
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// Overrides the current calendar date in unit and integration tests.
    #[cfg(test)]
    pub fn set_today_for_test(&self, date: Option<NaiveDate>) {
        if let Ok(mut guard) = self.today_override.lock() {
            *guard = date;
        }
    }

    pub(crate) fn current_date(&self) -> NaiveDate {
        if let Ok(guard) = self.today_override.lock() {
            if let Some(d) = *guard {
                return d;
            }
        }
        Local::now().date_naive()
    }

    /// Returns whether the vault is initialized on disk and currently unlocked.
    pub fn get_vault_bootstrap_state(&self) -> Result<VaultBootstrapState, DomainError> {
        let initialized = VaultManifest::exists(&self.vault_dir);
        let unlocked = self.is_unlocked();
        Ok(VaultBootstrapState {
            initialized,
            unlocked,
            vault_path: self.vault_dir.to_string_lossy().to_string(),
            portable_mode: self.portable_mode,
        }
        .sanitized())
    }

    /// Initializes a brand new Primary vault, seeds default categories, and opens an unlocked session.
    pub fn initialize_primary_vault(
        &self,
        pin: &str,
        salary_cents: i64,
        payday_day: u8,
        currency_code: &str,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        if VaultManifest::exists(&self.vault_dir) {
            return Err(DomainError::VaultAlreadyInitialized);
        }
        validate_pin_format(pin)?;
        if !(0..=MAX_SAFE_AMOUNT_CENTS).contains(&salary_cents) {
            return Err(DomainError::InvalidAmount);
        }
        let anchor = PaydayAnchor::new(payday_day)?;
        let clean_currency = sanitize_currency(currency_code)?;
        ensure_known_currency(&clean_currency, None)?;
        check_minor_units(salary_cents, &clean_currency)?;

        let (manifest, dek_hex) = VaultManifest::create_primary(pin, &*self.dpapi)?;
        fs::create_dir_all(&self.vault_dir).map_err(|e| {
            DomainError::StorageFailure(sanitize_ui_copy(&format!(
                "Cannot create vault directory: {e}"
            )))
        })?;

        // Leftovers of an interrupted earlier setup (database without manifest) can never be
        // opened again because their key was never saved. Remove them so a retry succeeds.
        let db_path = self.vault_dir.join(PRIMARY_DB_FILE_NAME);
        remove_db_and_sidecars(&db_path);
        remove_db_and_sidecars(&self.vault_dir.join(SECONDARY_DB_FILE_NAME));

        let db = EncryptedDatabase::open(&db_path, &dek_hex)?;
        let today = self.current_date();
        let current_cycle = BillingCycle::cycle_for_date(anchor, today);

        // Ein Abbruch mittendrin darf keinen halb eingerichteten Tresor hinterlassen.
        with_savepoint(db.conn(), "initialize_vault", |conn| {
            let start_date_str = format_date_csv(today);
            CategoryRepository::seed_defaults_if_empty(conn)?;
            LedgerRepository::set_anchor_cycle_index(conn, current_cycle.cycle_index)?;
            LedgerRepository::set_vault_start_date(conn, &start_date_str)?;
            LedgerRepository::set_debt_module_enabled(conn, false)?;
            LedgerRepository::set_debt_prompt_dismissed(conn, false)?;
            LedgerRepository::set_privacy_blur_on_unfocus(conn, true)?;
            LedgerRepository::set_opening_balance_cents(conn, 0)?;
            LedgerRepository::upsert_salary_schedule(
                conn,
                &SalarySchedule {
                    base_net_salary_cents: salary_cents,
                    currency_code: clean_currency,
                    payday_day: anchor.day_of_month,
                    updated_at: start_date_str,
                },
            )?;
            LedgerRepository::record_salary_from_cycle_bounded(
                conn,
                current_cycle.cycle_index,
                salary_cents,
                salary_cents,
                current_cycle.cycle_index,
            )?;
            Ok(())
        })?;

        self.ensure_secondary_db_exists()?;
        manifest.save(&self.vault_dir)?;

        let cache = load_current_checkpoints(db.conn())?;
        let mut session = VaultSession {
            mode: VaultMode::Primary,
            _dek_hex: dek_hex,
            db,
            cache,
            backup_seal: BackupSeal::create(pin, &*self.dpapi)?,
        };

        let payload = self.build_dashboard_from_session(&mut session, 0)?;
        let mut guard = self
            .session
            .lock()
            .map_err(|_| DomainError::StorageFailure("Vault session lock poisoned.".into()))?;
        if let Some(old) = guard.take() {
            old.db.lock_and_wipe();
        }
        *guard = Some(session);

        Ok(payload)
    }

    /// Unlocks either the Primary or Secondary profile vault depending on the supplied PIN.
    pub fn unlock_vault(&self, pin: &str) -> Result<DashboardBootstrapPayload, DomainError> {
        let (mode, dek_hex) = self.authorize_pin(pin)?;

        let db_name = match mode {
            VaultMode::Primary => PRIMARY_DB_FILE_NAME,
            VaultMode::Secondary => SECONDARY_DB_FILE_NAME,
        };
        let db_path = self.vault_dir.join(db_name);
        if !db_path.exists() {
            return Err(DomainError::InvalidPin);
        }
        if mode == VaultMode::Primary {
            // Vaults created by FiT 1.0 have no decoy yet.
            let _ = self.ensure_secondary_db_exists();
            // Ältere Tresore haben einen erkennbaren Platzhalter im zweiten Slot.
            if let Ok(mut manifest) = VaultManifest::load(&self.vault_dir) {
                if matches!(manifest.upgrade_decoy_slot(&*self.dpapi), Ok(true)) {
                    let _ = manifest.save(&self.vault_dir);
                }
            }
        }

        // Nur das Primärprofil bekommt vor einer Migration eine Sicherheitskopie. Neben
        // vault_ext.db würde sie verraten, dass dort ein echtes Profil liegt.
        let migration_backup = match mode {
            VaultMode::Primary => Some(self.vault_dir.join(MIGRATION_BACKUP_FILE_NAME)),
            VaultMode::Secondary => None,
        };
        let db = EncryptedDatabase::open_with_migration_backup(
            &db_path,
            &dek_hex,
            migration_backup.as_deref(),
        )?;
        let cache = load_current_checkpoints(db.conn())?;
        let mut session = VaultSession {
            mode,
            _dek_hex: dek_hex,
            db,
            cache,
            backup_seal: BackupSeal::create(pin, &*self.dpapi)?,
        };

        let payload = self.build_dashboard_from_session(&mut session, 0)?;
        let mut guard = self
            .session
            .lock()
            .map_err(|_| DomainError::StorageFailure("Vault session lock poisoned.".into()))?;
        if let Some(old) = guard.take() {
            old.db.lock_and_wipe();
        }
        *guard = Some(session);

        Ok(payload)
    }

    /// Checkpoints WAL, wipes SQLite page cache, and zeroizes all active keys in RAM.
    pub fn lock_vault(&self) -> Result<(), DomainError> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| DomainError::StorageFailure("Vault session lock poisoned.".into()))?;
        if let Some(session) = guard.take() {
            let VaultSession {
                mode: _,
                _dek_hex,
                db,
                cache,
                backup_seal,
            } = session;
            drop(backup_seal);
            drop(cache);
            db.lock_and_wipe();
            drop(_dek_hex);
        }
        Ok(())
    }

    /// Rebuilds the complete dashboard payload for `cycle_offset` relative to today's cycle.
    pub fn build_dashboard_bootstrap(
        &self,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| self.build_dashboard_from_session(session, cycle_offset))
    }

    /// Updates monthly salary, payday anchor day, and optional currency code, invalidating affected checkpoints.
    pub fn record_salary_and_payday(
        &self,
        amount_cents: i64,
        payday_day: u8,
        currency_code: Option<String>,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        if !(0..=MAX_SAFE_AMOUNT_CENTS).contains(&amount_cents) {
            return Err(DomainError::InvalidAmount);
        }
        let anchor = PaydayAnchor::new(payday_day)?;
        let today = self.current_date();

        let next_currency = currency_code.map(|raw| sanitize_currency(&raw)).transpose()?;

        self.with_session(|session| {
            let conn = session.db.conn();
            let cache = &mut session.cache;
            with_savepoint(conn, "record_salary_and_payday", |conn| {
                let existing = LedgerRepository::get_salary_schedule(conn)?
                    .ok_or(DomainError::VaultNotInitialized)?;
                if let Some(next) = next_currency.as_deref() {
                    ensure_known_currency(next, Some(&existing.currency_code))?;
                }
                check_minor_units(
                    amount_cents,
                    next_currency.as_deref().unwrap_or(&existing.currency_code),
                )?;
                let old_anchor = PaydayAnchor::new(existing.payday_day)?;
                let effective_cycle = self.checked_cycle_at_offset(old_anchor, cycle_offset)?;
                let current_cycle = BillingCycle::cycle_for_date(old_anchor, today).cycle_index;
                let old_start_cycle =
                    resolve_vault_start_cycle_index(conn, old_anchor, current_cycle)?;
                let salary_effective = effective_cycle.cycle_index.max(old_start_cycle);

                // The salary applies from the viewed cycle onward (never before vault start).
                let previous_at_effective =
                    LedgerRepository::salary_for_cycle(conn, salary_effective)?
                        .unwrap_or(existing.base_net_salary_cents);
                if previous_at_effective != amount_cents {
                    LedgerRepository::record_salary_from_cycle_bounded(
                        conn,
                        salary_effective,
                        amount_cents,
                        existing.base_net_salary_cents,
                        old_start_cycle,
                    )?;
                }
                let current_salary = if current_cycle < old_start_cycle {
                    0
                } else {
                    LedgerRepository::salary_for_cycle(conn, current_cycle)?
                        .unwrap_or(amount_cents)
                };

                LedgerRepository::upsert_salary_schedule(
                    conn,
                    &SalarySchedule {
                        base_net_salary_cents: current_salary,
                        currency_code: next_currency
                            .clone()
                            .unwrap_or_else(|| existing.currency_code.clone()),
                        payday_day: anchor.day_of_month,
                        updated_at: format_date_csv(today),
                    },
                )?;

                if existing.payday_day != anchor.day_of_month {
                    // Derselbe Kalendertag kann unter dem neuen Zahltag zu einem anderen
                    // Zyklusindex gehören. Die gesamte Historie wandert deshalb gemeinsam mit,
                    // damit der aktuelle Zyklus Gehalt, Abos, Schulden und Zahlungen behält.
                    let new_current = BillingCycle::cycle_for_date(anchor, today).cycle_index;
                    let delta = new_current.saturating_sub(current_cycle);
                    LedgerRepository::shift_cycle_indices(conn, delta)?;

                    let new_start_cycle = old_start_cycle.saturating_add(delta);
                    LedgerRepository::set_anchor_cycle_index(conn, new_start_cycle)?;
                    if let Some(start_date) = LedgerRepository::get_vault_start_date(conn)?
                        .and_then(|raw| parse_user_date(&raw).ok())
                    {
                        // Das Startdatum muss im verschobenen Startzyklus liegen, sonst ginge ein
                        // Gehalt verloren oder käme ein zusätzliches hinzu.
                        let start = BillingCycle::from_index(anchor, new_start_cycle);
                        let aligned = start_date.clamp(start.start_date, start.end_date);
                        LedgerRepository::set_vault_start_date(conn, &format_date_csv(aligned))?;
                    }
                    // Einzelausgaben folgen weiterhin ihrem Kalenderdatum.
                    realign_expense_cycles(conn, anchor)?;
                    cache.clear(conn)?;
                } else {
                    cache.invalidate_from(conn, salary_effective)?;
                }
                Ok(())
            })
            .inspect_err(|_| {
                // The savepoint rolled back the persisted checkpoints; drop the in memory ones too.
                let _ = session.cache.clear(session.db.conn());
            })?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Computes or retrieves from `CheckpointCache` the `PeriodSnapshot` for `target_cycle`.
    pub fn calculate_cycle_rollover(
        &self,
        target_cycle: BillingCycle,
    ) -> Result<PeriodSnapshot, DomainError> {
        self.with_session(|session| self.calculate_cycle_rollover_inner(session, target_cycle))
    }

    /// Creates or updates a recurring subscription and invalidates downstream checkpoints.
    pub fn upsert_subscription(
        &self,
        input: UpsertSubscriptionInput,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let title = validate_title(&input.title)?;
        let amount_cents = parse_decimal_to_cents(&input.amount_raw)?;
        let billing_day = PaydayAnchor::new(input.billing_day)?.day_of_month;
        // `None` keeps the stored billing month on edits, `Some(0)` clears it (spread monthly).
        let requested_month = match input.billing_month {
            Some(0) => Some(None),
            Some(m) => Some(validate_billing_month(Some(m))?),
            None => None,
        };
        let billing_month = requested_month.flatten();

        self.with_session(|session| {
            let conn = session.db.conn();
            verify_category_scope(conn, &input.category_id, CategoryScope::Subscriptions)?;

            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            check_minor_units(amount_cents, &schedule.currency_code)?;
            let anchor = PaydayAnchor::new(schedule.payday_day)?;
            let viewed_cycle = self.checked_cycle_at_offset(anchor, cycle_offset)?;

            let invalidate_from = if let Some(existing_id) = input.id.filter(|s| !s.trim().is_empty()) {
                // Edits apply from the viewed cycle onward (never before creation), so past
                // cycles and their carryover keep the terms that were valid back then.
                let prev = SubscriptionRepository::get(conn, &existing_id, viewed_cycle.cycle_index)?
                    .ok_or_else(|| DomainError::EntityNotFound(format!("Subscription {existing_id}")))?;
                let cadence = input.cadence.unwrap_or(prev.cadence);
                let new_terms = SubscriptionTerms {
                    amount_cents,
                    cadence,
                    billing_day,
                    billing_month: if cadence == BillingCadence::Yearly {
                        requested_month.unwrap_or(prev.billing_month)
                    } else {
                        None
                    },
                    active: input.active,
                };
                let effective = viewed_cycle.cycle_index.max(prev.created_cycle_index);
                with_savepoint(conn, "update_subscription", |c| {
                    SubscriptionRepository::update_title_and_category(
                        c,
                        &prev.id,
                        &title,
                        &input.category_id,
                    )?;
                    if new_terms != SubscriptionTerms::of(&prev) {
                        if effective == prev.created_cycle_index {
                            SubscriptionRepository::upsert(
                                c,
                                &Subscription {
                                    title: title.clone(),
                                    category_id: input.category_id.clone(),
                                    amount_cents: new_terms.amount_cents,
                                    cadence: new_terms.cadence,
                                    billing_day: new_terms.billing_day,
                                    billing_month: new_terms.billing_month,
                                    active: new_terms.active,
                                    ..prev.clone()
                                },
                            )?;
                        }
                        SubscriptionRepository::upsert_revision(c, &prev.id, effective, &new_terms)?;
                    }
                    Ok(())
                })?;
                effective
            } else {
                let subs = SubscriptionRepository::list_for_cycle(conn, viewed_cycle.cycle_index)?;
                let last_rank = subs
                    .iter()
                    .filter(|s| s.category_id == input.category_id)
                    .map(|s| &s.sort_rank)
                    .max();
                let cadence = input.cadence.unwrap_or(BillingCadence::Monthly);
                let sub = Subscription {
                    id: format!("sub_{}", Uuid::new_v4().simple()),
                    title,
                    amount_cents,
                    cadence,
                    billing_day,
                    category_id: input.category_id,
                    active: input.active,
                    created_cycle_index: viewed_cycle.cycle_index,
                    sort_rank: LexoRank::between(last_rank, None),
                    payment_status: PaymentStatus::Open,
                    paid_at: None,
                    billing_month: if cadence == BillingCadence::Yearly { billing_month } else { None },
                };
                SubscriptionRepository::upsert(conn, &sub)?;
                sub.created_cycle_index
            };

            session.cache.invalidate_from(conn, invalidate_from)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Ends a recurring subscription from the viewed cycle onward. Earlier cycles keep it, so
    /// past carryovers do not change. A subscription created in or after the viewed cycle is
    /// removed entirely.
    pub fn delete_subscription(
        &self,
        id: &str,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            let anchor = PaydayAnchor::new(schedule.payday_day)?;
            let viewed_cycle = self.checked_cycle_at_offset(anchor, cycle_offset)?;
            let existing = SubscriptionRepository::get(conn, id, viewed_cycle.cycle_index)?
                .ok_or_else(|| DomainError::EntityNotFound(format!("Subscription {id}")))?;
            let from = viewed_cycle.cycle_index.max(existing.created_cycle_index);
            SubscriptionRepository::end_from_cycle(conn, id, from)?;
            session.cache.invalidate_from(conn, from)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Settles all active open subscriptions due on or before today within the viewed cycle.
    pub fn mark_due_subscriptions_paid(
        &self,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let today = self.current_date();
        self.with_session(|session| {
            let conn = session.db.conn();
            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            let anchor = PaydayAnchor::new(schedule.payday_day)?;
            let viewed_cycle = self.checked_cycle_at_offset(anchor, cycle_offset)?;

            let subs = SubscriptionRepository::list_for_cycle(conn, viewed_cycle.cycle_index)?;
            let due_ids: Vec<String> = subs
                .into_iter()
                .filter(|s| {
                    s.active
                        && s.payment_status == PaymentStatus::Open
                        && s.charge_date_in_cycle(&viewed_cycle).is_some_and(|d| d <= today)
                })
                .map(|s| s.id)
                .collect();

            if !due_ids.is_empty() {
                SubscriptionRepository::mark_many_paid(conn, &due_ids, viewed_cycle.cycle_index)?;
                session.cache.invalidate_from(conn, viewed_cycle.cycle_index)?;
            }

            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Creates or updates a single expense and invalidates checkpoints from the affected cycle forward.
    pub fn upsert_single_expense(
        &self,
        input: UpsertExpenseInput,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let title = validate_title(&input.title)?;
        let amount_cents = parse_decimal_to_cents(&input.amount_raw)?;
        let occurred_on = match input.occurred_date {
            Some(cd) => cd.to_naive()?,
            None => parse_user_date(input.occurred_on.as_deref().unwrap_or(""))?,
        };

        self.with_session(|session| {
            let conn = session.db.conn();
            verify_category_scope(conn, &input.category_id, CategoryScope::SingleExpenses)?;

            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            check_minor_units(amount_cents, &schedule.currency_code)?;
            let anchor = PaydayAnchor::new(schedule.payday_day)?;
            let target_cycle_index = BillingCycle::cycle_for_date(anchor, occurred_on).cycle_index;
            self.check_cycle_index_in_range(anchor, target_cycle_index)?;

            let (id, sort_rank, payment_status, invalidate_from_cycle) =
                if let Some(existing_id) = input.id.filter(|s| !s.trim().is_empty()) {
                    let prev = ExpenseRepository::get(conn, &existing_id)?.ok_or_else(|| {
                        DomainError::EntityNotFound(format!("Single Expense {existing_id}"))
                    })?;
                    (
                        prev.id,
                        prev.sort_rank,
                        input.payment_status.unwrap_or(prev.payment_status),
                        prev.cycle_index.min(target_cycle_index),
                    )
                } else {
                    let existing_in_cycle =
                        ExpenseRepository::list_for_cycle(conn, target_cycle_index)?;
                    let last_rank = existing_in_cycle
                        .iter()
                        .filter(|e| e.category_id == input.category_id)
                        .map(|e| &e.sort_rank)
                        .max();
                    (
                        format!("exp_{}", Uuid::new_v4().simple()),
                        LexoRank::between(last_rank, None),
                        input.payment_status.unwrap_or(PaymentStatus::Open),
                        target_cycle_index,
                    )
                };

            let expense = OneTimeExpense {
                id,
                title,
                amount_cents,
                occurred_on,
                cycle_index: target_cycle_index,
                category_id: input.category_id,
                payment_status,
                sort_rank,
            };

            ExpenseRepository::upsert(conn, &expense)?;
            session.cache.invalidate_from(conn, invalidate_from_cycle)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Deletes a single expense and invalidates checkpoints from its cycle forward.
    pub fn delete_single_expense(
        &self,
        id: &str,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let existing = ExpenseRepository::get(conn, id)?
                .ok_or_else(|| DomainError::EntityNotFound(format!("Single Expense {id}")))?;
            ExpenseRepository::delete(conn, id)?;
            session.cache.invalidate_from(conn, existing.cycle_index)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Toggles `Open <-> Paid` status for a subscription, single expense, or debt installment.
    pub fn toggle_item_paid_status(
        &self,
        item_kind: ItemKind,
        id: &str,
        cycle_index: i32,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            self.check_cycle_index_in_range(PaydayAnchor::new(schedule.payday_day)?, cycle_index)?;
            let invalidate_cycle = match item_kind {
                ItemKind::Subscription => {
                    SubscriptionRepository::toggle_paid(conn, id, cycle_index)?;
                    cycle_index
                }
                ItemKind::SingleExpense => {
                    let exp = ExpenseRepository::get(conn, id)?.ok_or_else(|| {
                        DomainError::EntityNotFound(format!("Single Expense {id}"))
                    })?;
                    ExpenseRepository::toggle_paid(conn, id)?;
                    exp.cycle_index
                }
                ItemKind::Debt => {
                    let debt = DebtRepository::get(conn, id, cycle_index)?
                        .ok_or_else(|| DomainError::EntityNotFound(format!("Debt {id}")))?;
                    let installment_due = match debt.payment_status {
                        PaymentStatus::Open => {
                            // Zahlungen aller Zyklen zählen, auch spätere. Sonst ließe sich die
                            // Schuld durch Abhaken in anderer Reihenfolge überzahlen.
                            let unpaid = debt
                                .total_principal_cents
                                .saturating_sub(debt.initial_paid_cents)
                                .saturating_sub(DebtRepository::total_paid_cents(conn, id)?)
                                .max(0);
                            debt.monthly_installment_cents.min(unpaid)
                        }
                        PaymentStatus::Paid => debt.amount_paid_this_cycle_cents,
                    };
                    DebtRepository::toggle_paid(conn, id, cycle_index, installment_due)?;
                    // Eine Zahlung verändert auch die Planraten früherer offener Zyklen.
                    debt.created_cycle_index.min(cycle_index)
                }
            };

            session.cache.invalidate_from(conn, invalidate_cycle)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Reorders a category or ledger item using `LexoRank::between` and optionally moves category.
    pub fn move_item_rank(
        &self,
        entity_kind: RankEntityKind,
        id: &str,
        target_category_id: Option<String>,
        prev_rank: Option<String>,
        next_rank: Option<String>,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let parse_rank = |raw: Option<String>| match raw {
            Some(raw) => LexoRank::parse(raw)
                .map(Some)
                .ok_or_else(|| DomainError::StorageFailure("Invalid sort position.".into())),
            None => Ok(None),
        };
        let prev = parse_rank(prev_rank)?;
        let next = parse_rank(next_rank)?;
        let new_rank = LexoRank::between(prev.as_ref(), next.as_ref());

        self.with_session(|session| {
            let conn = session.db.conn();
            match entity_kind {
                RankEntityKind::Category => {
                    CategoryRepository::update_rank(conn, id, &new_rank)?;
                }
                RankEntityKind::Subscription => {
                    let target_cat = match target_category_id {
                        Some(cat_id) => {
                            verify_category_scope(conn, &cat_id, CategoryScope::Subscriptions)?;
                            cat_id
                        }
                        None => SubscriptionRepository::get(conn, id, 0)?
                            .ok_or_else(|| {
                                DomainError::EntityNotFound(format!("Subscription {id}"))
                            })?
                            .category_id,
                    };
                    SubscriptionRepository::move_rank_and_category(
                        conn,
                        id,
                        &target_cat,
                        &new_rank,
                    )?;
                }
                RankEntityKind::SingleExpense => {
                    let target_cat = match target_category_id {
                        Some(cat_id) => {
                            verify_category_scope(conn, &cat_id, CategoryScope::SingleExpenses)?;
                            cat_id
                        }
                        None => ExpenseRepository::get(conn, id)?
                            .ok_or_else(|| {
                                DomainError::EntityNotFound(format!("Single Expense {id}"))
                            })?
                            .category_id,
                    };
                    ExpenseRepository::move_rank_and_category(conn, id, &target_cat, &new_rank)?;
                }
                RankEntityKind::Debt => {
                    let target_cat = match target_category_id {
                        Some(cat_id) => {
                            verify_category_scope(conn, &cat_id, CategoryScope::Debts)?;
                            cat_id
                        }
                        None => DebtRepository::get(conn, id, 0)?
                            .ok_or_else(|| DomainError::EntityNotFound(format!("Debt {id}")))?
                            .category_id,
                    };
                    DebtRepository::move_rank_and_category(conn, id, &target_cat, &new_rank)?;
                }
            }

            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Renames a category, subscription, single expense, or debt creditor inline.
    pub fn rename_entity_inline(
        &self,
        entity_kind: RenameEntityKind,
        id: &str,
        new_title: &str,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let clean = validate_title(new_title)?;

        self.with_session(|session| {
            let conn = session.db.conn();
            match entity_kind {
                RenameEntityKind::Category => CategoryRepository::rename(conn, id, &clean)?,
                RenameEntityKind::Subscription => SubscriptionRepository::rename(conn, id, &clean)?,
                RenameEntityKind::SingleExpense => ExpenseRepository::rename(conn, id, &clean)?,
                RenameEntityKind::Debt => DebtRepository::rename(conn, id, &clean)?,
            }
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Creates or updates a category within `input.scope`.
    pub fn upsert_category(
        &self,
        input: UpsertCategoryInput,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let title = validate_title(&input.title)?;
        let color_token = sanitize_ui_copy(input.color_token.trim());
        let final_color = if color_token.is_empty() {
            "sky".to_string()
        } else {
            color_token
        };

        self.with_session(|session| {
            let conn = session.db.conn();
            let (id, sort_rank) = if let Some(existing_id) = input.id.filter(|s| !s.trim().is_empty())
            {
                let prev = CategoryRepository::get(conn, &existing_id)?
                    .ok_or_else(|| DomainError::EntityNotFound(format!("Category {existing_id}")))?;
                if prev.scope != input.scope {
                    return Err(DomainError::CategoryInUse(
                        "A category cannot move to a different section.".to_string(),
                    ));
                }
                (prev.id, prev.sort_rank)
            } else {
                let scoped = CategoryRepository::list_by_scope(conn, input.scope)?;
                let last_rank = scoped.iter().map(|c| &c.sort_rank).max();
                (
                    format!("cat_{}", Uuid::new_v4().simple()),
                    LexoRank::between(last_rank, None),
                )
            };

            CategoryRepository::upsert(
                conn,
                &Category {
                    id,
                    title,
                    color_token: final_color,
                    scope: input.scope,
                    sort_rank,
                },
            )?;

            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Deletes a category, optionally reassigning linked items to `reassign_to_category_id` (or `"__auto__"`) first.
    pub fn delete_category(
        &self,
        id: &str,
        reassign_to_category_id: Option<String>,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            match reassign_to_category_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some("__auto__") => {
                    let source = CategoryRepository::get(conn, id)?
                        .ok_or_else(|| DomainError::EntityNotFound(format!("Category {id}")))?;
                    let linked = CategoryRepository::count_items(conn, id)?;
                    if linked == 0 {
                        CategoryRepository::delete(conn, id)?;
                    } else {
                        let scoped = CategoryRepository::list_by_scope(conn, source.scope)?;
                        let existing_other = scoped.iter().find(|c| c.id != source.id);
                        let target_id = if let Some(other) = existing_other {
                            other.id.clone()
                        } else {
                            let fallback_title =
                                if source.title.trim().eq_ignore_ascii_case("general") {
                                    "Other"
                                } else {
                                    "General"
                                };
                            let last_rank = scoped.iter().map(|c| &c.sort_rank).max();
                            let new_id = format!("cat_{}", Uuid::new_v4().simple());
                            let fallback = Category {
                                id: new_id.clone(),
                                title: fallback_title.to_string(),
                                color_token: "slate".to_string(),
                                scope: source.scope,
                                sort_rank: LexoRank::between(last_rank, None),
                            };
                            CategoryRepository::upsert(conn, &fallback)?;
                            new_id
                        };
                        CategoryRepository::reassign_and_delete(conn, id, &target_id)?;
                    }
                }
                Some(target_id) => CategoryRepository::reassign_and_delete(conn, id, target_id)?,
                None => CategoryRepository::delete(conn, id)?,
            }
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Enables or hides the optional Debt Tracking module and onboarding prompt.
    pub fn configure_debt_module(
        &self,
        enabled: bool,
        dismissed_prompt: bool,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let prev = LedgerRepository::get_debt_module_enabled(conn)?;
            LedgerRepository::set_debt_module_enabled(conn, enabled)?;
            LedgerRepository::set_debt_prompt_dismissed(conn, dismissed_prompt)?;
            if prev != enabled {
                session.cache.clear(conn)?;
            }
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Creates or updates a debt obligation with offline Mod 97 IBAN validation.
    pub fn upsert_debt_obligation(
        &self,
        input: UpsertDebtInput,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let creditor_name = validate_title(&input.creditor_name)?;
        let total_principal_cents = parse_decimal_to_cents(&input.total_principal_raw)?;
        let monthly_installment_cents = parse_decimal_to_cents(&input.monthly_installment_raw)?;
        let initial_paid_cents = match input.initial_paid_raw.as_deref() {
            Some(raw) if !raw.trim().is_empty() => parse_decimal_to_cents(raw)?,
            _ => 0,
        };
        if initial_paid_cents > total_principal_cents {
            return Err(DomainError::InvalidAmount);
        }

        let iban = match input.iban_raw.as_deref() {
            Some(raw) if !raw.trim().is_empty() => Some(IbanCode::parse(raw)?),
            _ => None,
        };

        self.with_session(|session| {
            let conn = session.db.conn();
            verify_category_scope(conn, &input.category_id, CategoryScope::Debts)?;

            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            for cents in [total_principal_cents, monthly_installment_cents, initial_paid_cents] {
                check_minor_units(cents, &schedule.currency_code)?;
            }
            let anchor = PaydayAnchor::new(schedule.payday_day)?;
            let viewed_cycle = self.checked_cycle_at_offset(anchor, cycle_offset)?;

            let (id, created_cycle_index, sort_rank, payment_status, amount_paid_this_cycle_cents, paid_at) =
                if let Some(existing_id) = input.id.filter(|s| !s.trim().is_empty()) {
                    let prev = DebtRepository::get(conn, &existing_id, viewed_cycle.cycle_index)?
                        .ok_or_else(|| DomainError::EntityNotFound(format!("Debt {existing_id}")))?;
                    (
                        prev.id,
                        prev.created_cycle_index,
                        prev.sort_rank,
                        prev.payment_status,
                        prev.amount_paid_this_cycle_cents,
                        prev.paid_at,
                    )
                } else {
                    let existing = DebtRepository::list_for_cycle(conn, viewed_cycle.cycle_index)?;
                    let last_rank = existing
                        .iter()
                        .filter(|d| d.category_id == input.category_id)
                        .map(|d| &d.sort_rank)
                        .max();
                    (
                        format!("debt_{}", Uuid::new_v4().simple()),
                        viewed_cycle.cycle_index,
                        LexoRank::between(last_rank, None),
                        PaymentStatus::Open,
                        0,
                        None,
                    )
                };

            let debt = DebtObligation {
                id,
                creditor_name,
                iban,
                category_id: input.category_id,
                total_principal_cents,
                monthly_installment_cents,
                initial_paid_cents,
                remaining_balance_cents: total_principal_cents.saturating_sub(initial_paid_cents),
                active: input.active,
                created_cycle_index,
                sort_rank,
                payment_status,
                amount_paid_this_cycle_cents,
                // Wird nicht gespeichert, das Repository berechnet den Wert beim Laden neu.
                planned_installment_cents: 0,
                paid_at,
            };

            DebtRepository::upsert(conn, &debt)?;
            if !LedgerRepository::get_debt_module_enabled(conn)? {
                LedgerRepository::set_debt_module_enabled(conn, true)?;
                LedgerRepository::set_debt_prompt_dismissed(conn, true)?;
                session.cache.clear(conn)?;
            } else {
                session.cache.invalidate_from(conn, created_cycle_index)?;
            }
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Deletes a debt obligation and invalidates downstream checkpoints.
    pub fn delete_debt_obligation(
        &self,
        id: &str,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let existing = DebtRepository::get(conn, id, 0)?
                .ok_or_else(|| DomainError::EntityNotFound(format!("Debt {id}")))?;
            DebtRepository::delete(conn, id)?;
            session
                .cache
                .invalidate_from(conn, existing.created_cycle_index)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Returns the electronic IBAN string for secure clipboard copy while unlocked.
    pub fn get_debt_iban_secret(&self, debt_id: &str) -> Result<Zeroizing<String>, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let debt = DebtRepository::get(conn, debt_id, 0)?
                .ok_or_else(|| DomainError::EntityNotFound(format!("Debt {debt_id}")))?;
            let iban = debt.iban.ok_or_else(|| {
                DomainError::EntityNotFound("No IBAN recorded for this creditor.".into())
            })?;
            Ok(Zeroizing::new(iban.electronic().to_string()))
        })
    }

    /// Validates an IBAN strictly offline using ISO 13616 Mod 97 checksum verification.
    pub fn validate_iban_live(&self, raw: &str) -> IbanValidationView {
        if raw.trim().is_empty() {
            return IbanValidationView {
                valid: false,
                formatted_chunks: String::new(),
                masked_display: String::new(),
                message: "Enter an IBAN to validate.".to_string(),
            }
            .sanitized();
        }

        match IbanCode::parse(raw) {
            Ok(code) => IbanValidationView {
                valid: true,
                formatted_chunks: code.formatted_chunks(),
                masked_display: code.masked_display(),
                message: UiCopy::IBAN_VALID_BADGE.to_string(),
            }
            .sanitized(),
            Err(DomainError::InvalidIban(reason)) => IbanValidationView {
                valid: false,
                formatted_chunks: raw.trim().to_uppercase(),
                masked_display: String::new(),
                message: reason,
            }
            .sanitized(),
            Err(other) => IbanValidationView {
                valid: false,
                formatted_chunks: String::new(),
                masked_display: String::new(),
                message: other.to_string(),
            }
            .sanitized(),
        }
    }

    /// Configures or replaces the Secondary Profile PIN and initializes its separate workspace ledger.
    ///
    /// Silently fails with `InvalidPin` if called from Secondary mode so Secondary mode
    /// never acknowledges or modifies the Primary vault.
    pub fn configure_secondary_pin(
        &self,
        primary_pin: &str,
        secondary_pin: &str,
    ) -> Result<(), DomainError> {
        let today = self.current_date();
        self.throttled_pin_check(|| self.with_session(|session| {
            if session.mode != VaultMode::Primary {
                return Err(DomainError::InvalidPin);
            }

            let mut manifest = VaultManifest::load(&self.vault_dir)?;
            let secondary_dek_hex =
                manifest.set_secondary_pin(primary_pin, secondary_pin, &*self.dpapi)?;

            let primary_currency = LedgerRepository::get_salary_schedule(session.db.conn())?
                .map(|s| s.currency_code)
                .unwrap_or_else(|| "EUR".to_string());

            // Safe order: build the new database under a temporary name, persist the manifest,
            // then swap the database into place. The old Secondary database stays usable until
            // the new manifest is on disk.
            let final_path = self.vault_dir.join(SECONDARY_DB_FILE_NAME);
            let staging_path = self.vault_dir.join("vault_ext_staging.db");
            remove_db_and_sidecars(&staging_path);
            if let Err(err) =
                build_secondary_db(&staging_path, &secondary_dek_hex, today, &primary_currency)
            {
                remove_db_and_sidecars(&staging_path);
                return Err(err);
            }

            manifest.save(&self.vault_dir)?;
            remove_db_sidecars(&final_path);
            fs::rename(&staging_path, &final_path).map_err(|e| {
                DomainError::StorageFailure(sanitize_ui_copy(&format!(
                    "Cannot activate the secondary profile: {e}"
                )))
            })?;
            Ok(())
        }))
    }

    /// Changes the PIN of the open profile. The vault key stays the same, only its sealing changes.
    ///
    /// Works in both profiles: a refusal in the Secondary profile would give it away.
    pub fn change_primary_pin(&self, old_pin: &str, new_pin: &str) -> Result<(), DomainError> {
        self.throttled_pin_check(|| self.with_session(|session| {
            let mut manifest = VaultManifest::load(&self.vault_dir)?;
            match session.mode {
                VaultMode::Primary => {
                    manifest.change_primary_pin(old_pin, new_pin, &*self.dpapi)?
                }
                VaultMode::Secondary => {
                    manifest.change_secondary_pin(old_pin, new_pin, &*self.dpapi)?
                }
            }
            let backup_seal = BackupSeal::create(new_pin, &*self.dpapi)?;
            manifest.save(&self.vault_dir)?;
            // Schnellbackups gehören ab jetzt zur neuen PIN.
            session.backup_seal = backup_seal;
            Ok(())
        }))
    }

    /// Sets the opening balance carried into the first cycle and recomputes all cycles.
    pub fn set_opening_balance(
        &self,
        cents: i64,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        if cents.unsigned_abs() > MAX_SAFE_AMOUNT_CENTS.unsigned_abs() {
            return Err(DomainError::InvalidAmount);
        }
        self.with_session(|session| {
            let conn = session.db.conn();
            LedgerRepository::set_opening_balance_cents(conn, cents)?;
            session.cache.clear(conn)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Returns the formatted full IBAN of a debt for an explicit reveal or edit in the UI.
    pub fn reveal_debt_iban(&self, debt_id: &str) -> Result<String, DomainError> {
        self.with_session(|session| {
            let debt = DebtRepository::get(session.db.conn(), debt_id, 0)?
                .ok_or_else(|| DomainError::EntityNotFound(format!("Debt {debt_id}")))?;
            debt.iban
                .map(|i| i.formatted_chunks())
                .ok_or_else(|| DomainError::EntityNotFound("No IBAN recorded for this creditor.".into()))
        })
    }

    /// Inspects a `.fitbackup` file header without unlocking the vault.
    pub fn inspect_backup(&self, backup_path: &Path) -> BackupFileInspection {
        let mut info = inspect_backup_file(backup_path);
        if info.format_version == 3 && VaultManifest::exists(&self.vault_dir) {
            // Alte Schnellbackups öffnen nur noch mit der PIN des vorhandenen Tresors.
            info.requires_password = true;
        }
        info
    }

    /// Decrypts a backup for a restore and enforces the vault PIN for legacy `FITBKP03` files.
    ///
    /// Those files carry the vault key under DPAPI alone. While a vault exists, restoring one
    /// without a PIN would open that vault, so its PIN is required. Without a vault (for example
    /// after data loss) they stay readable on the same Windows account.
    fn open_backup_for_restore(
        &self,
        backup_path: &Path,
        password: &str,
    ) -> Result<BackupContents, DomainError> {
        let is_legacy_quick = inspect_backup_file(backup_path).format_version == 3;
        if !is_legacy_quick {
            let result = {
                let _gate = self
                    .pin_gate
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                self.throttle_unlock_attempt();
                let result = decrypt_backup_auto(backup_path, password, &*self.dpapi);
                // Ein Erfolg setzt den Zähler nicht zurück: mit einer eigenen Backup-Datei
                // ließe sich sonst die Wartezeit für die Tresor-PIN aushebeln.
                if matches!(result, Err(DomainError::InvalidPin)) {
                    self.record_unlock_result(false);
                }
                result
            };
            // Wurde die Datei zwischen Prüfung und Lesen ausgetauscht, gilt sie nicht.
            return match result {
                Ok(contents) if contents.format_version == 3 => Err(DomainError::InvalidPin),
                other => other,
            };
        }
        if !VaultManifest::exists(&self.vault_dir) {
            return decrypt_backup_auto(backup_path, password, &*self.dpapi);
        }
        let (mode, vault_dek_hex) = self.authorize_pin(password)?;
        let contents = decrypt_backup_auto(backup_path, password, &*self.dpapi)?;
        if mode != VaultMode::Primary {
            // Die zweite PIN darf nur eigene Backups öffnen, nie den Haupttresor.
            let vault_dek = dek_hex_to_bytes(&vault_dek_hex)?;
            let same_key = contents.dek.as_ref().is_some_and(|dek| {
                // Vergleich ohne vorzeitigen Abbruch.
                dek.iter()
                    .zip(vault_dek.iter())
                    .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                    == 0
            });
            if !same_key {
                return Err(DomainError::InvalidPin);
            }
        }
        Ok(contents)
    }

    /// Restores a `.fitbackup` file into this vault folder and unlocks it with `new_pin`.
    ///
    /// * Format 4 quick backups need the vault PIN that was valid when they were written, on the
    ///   same Windows account.
    /// * Format 3 quick backups (legacy) need the PIN of the existing vault, if there is one.
    /// * Format 2 backups carry their database key, so they restore on any PC. The restored
    ///   vault gets a new manifest sealed with `new_pin` (any Secondary profile is reset).
    /// * Format 1 backups (FiT 1.0) carry no key. They restore only into the vault they came
    ///   from, and `new_pin` must be the current PIN of that vault.
    ///
    /// Existing vault files are copied into `previous_<timestamp>` first, so nothing is lost.
    pub fn restore_encrypted_backup(
        &self,
        backup_path: &Path,
        backup_password: &str,
        new_pin: &str,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let contents = self.open_backup_for_restore(backup_path, backup_password)?;

        let (dek_hex, mode, new_manifest) = match contents.dek {
            Some(ref dek) => {
                validate_pin_format(new_pin)?;
                let manifest = VaultManifest::create_with_dek(new_pin, dek, &*self.dpapi)?;
                (dek_to_hex(dek), VaultMode::Primary, Some(manifest))
            }
            None => {
                let manifest = VaultManifest::load(&self.vault_dir).map_err(|_| {
                    DomainError::CryptoFailure(
                        "This backup was made by FiT 1.0 and has no key. Restore it on the original PC with its vault PIN."
                            .into(),
                    )
                })?;
                let (mode, dek_hex) =
                    self.throttled_pin_check(|| manifest.unlock(new_pin, &*self.dpapi))?;
                (dek_hex, mode, None)
            }
        };

        self.lock_vault()?;
        fs::create_dir_all(&self.vault_dir).map_err(|e| {
            DomainError::StorageFailure(sanitize_ui_copy(&format!(
                "Cannot create vault directory: {e}"
            )))
        })?;

        // Verify the restored database opens with its key (this also migrates old schemas).
        let staging_path = self.vault_dir.join("vault_restore_staging.db");
        remove_db_and_sidecars(&staging_path);
        fs::write(&staging_path, contents.database.as_slice()).map_err(|e| {
            DomainError::StorageFailure(sanitize_ui_copy(&format!(
                "Cannot write restored database: {e}"
            )))
        })?;
        let verify = EncryptedDatabase::open(&staging_path, &dek_hex).and_then(|db| {
            let ok = LedgerRepository::get_salary_schedule(db.conn())?.is_some();
            db.lock_and_wipe();
            if ok {
                Ok(())
            } else {
                Err(DomainError::CryptoFailure("Backup does not contain a FiT vault.".into()))
            }
        });
        if let Err(err) = verify {
            remove_db_and_sidecars(&staging_path);
            return Err(match err {
                DomainError::InvalidPin => DomainError::CryptoFailure(
                    "The backup does not match this vault key.".into(),
                ),
                other => other,
            });
        }

        self.preserve_current_vault_files()?;

        let target_path = self.vault_dir.join(match mode {
            VaultMode::Primary => PRIMARY_DB_FILE_NAME,
            VaultMode::Secondary => SECONDARY_DB_FILE_NAME,
        });
        remove_db_sidecars(&target_path);
        fs::rename(&staging_path, &target_path).map_err(|e| {
            DomainError::StorageFailure(sanitize_ui_copy(&format!(
                "Cannot activate restored database: {e}"
            )))
        })?;

        if let Some(manifest) = new_manifest {
            manifest.save(&self.vault_dir)?;
            // The fresh manifest has no Secondary profile: replace the old one with a decoy.
            remove_db_and_sidecars(&self.vault_dir.join(SECONDARY_DB_FILE_NAME));
            self.ensure_secondary_db_exists()?;
        }

        self.unlock_vault(new_pin)
    }

    /// Copies the current manifest and databases into `previous_<timestamp>` before a restore.
    fn preserve_current_vault_files(&self) -> Result<(), DomainError> {
        let names = [
            MANIFEST_FILE_NAME,
            MANIFEST_MIRROR_FILE_NAME,
            PRIMARY_DB_FILE_NAME,
            SECONDARY_DB_FILE_NAME,
        ];
        if !names.iter().any(|n| self.vault_dir.join(n).exists()) {
            return Ok(());
        }
        let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
        let folder = self.vault_dir.join(format!("previous_{stamp}"));
        fs::create_dir_all(&folder).map_err(|e| {
            DomainError::StorageFailure(sanitize_ui_copy(&format!(
                "Cannot keep a copy of the current vault: {e}"
            )))
        })?;
        for name in names {
            for suffix in ["", "-wal", "-shm"] {
                let src = self.vault_dir.join(format!("{name}{suffix}"));
                if src.exists() {
                    fs::copy(&src, folder.join(format!("{name}{suffix}"))).map_err(|e| {
                        DomainError::StorageFailure(sanitize_ui_copy(&format!(
                            "Cannot keep a copy of the current vault: {e}"
                        )))
                    })?;
                }
            }
        }
        Ok(())
    }

    /// Removes the Secondary Profile PIN and overwrites `secondary_slot` with indistinguishable random bytes.
    ///
    /// Silently fails with `InvalidPin` if called from Secondary mode.
    pub fn remove_secondary_pin(&self, primary_pin: &str) -> Result<(), DomainError> {
        self.throttled_pin_check(|| self.with_session(|session| {
            if session.mode != VaultMode::Primary {
                return Err(DomainError::InvalidPin);
            }

            let mut manifest = VaultManifest::load(&self.vault_dir)?;
            manifest.clear_secondary_pin(primary_pin, &*self.dpapi)?;
            manifest.save(&self.vault_dir)?;
            // Replace the profile with an indistinguishable decoy instead of deleting the file.
            remove_db_and_sidecars(&self.vault_dir.join(SECONDARY_DB_FILE_NAME));
            self.ensure_secondary_db_exists()?;
            Ok(())
        }))
    }

    /// Updates local backup folder and privacy veil preferences.
    pub fn update_vault_preferences(
        &self,
        backup_folder: Option<String>,
        privacy_blur_on_unfocus: bool,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            if let Some(f) = backup_folder.as_deref().filter(|f| !f.trim().is_empty()) {
                // Ein unveränderter alter Wert soll andere Einstellungen nicht blockieren.
                if LedgerRepository::get_backup_folder(conn)?.as_deref() != Some(f.trim()) {
                    ensure_local_path(Path::new(f.trim()))?;
                }
                self.record_known_backup_folders(&[f.to_string()]);
            }
            LedgerRepository::set_backup_folder(conn, backup_folder.as_deref())?;
            LedgerRepository::set_privacy_blur_on_unfocus(conn, privacy_blur_on_unfocus)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Creates or updates a multi folder backup target rule (unlimited targets supported).
    pub fn upsert_backup_target(
        &self,
        input: UpsertBackupTargetInput,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let folder = input.folder_path.trim().to_string();
        if folder.is_empty() {
            return Err(DomainError::ExportFailure(
                "Select a valid backup folder first.".to_string(),
            ));
        }
        ensure_local_path(Path::new(&folder))?;
        let provided_pw = input
            .backup_password
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref pw) = provided_pw {
            validate_backup_password(pw)?;
        }

        let interval = input.interval_minutes.clamp(1, 10_080);
        let default_label = Path::new(&folder)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Backup Folder".to_string());
        let label = input
            .label
            .as_deref()
            .map(sanitize_ui_copy)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| sanitize_ui_copy(&default_label));

        self.record_known_backup_folders(std::slice::from_ref(&folder));

        self.with_session(|session| {
            let conn = session.db.conn();
            let mut targets = load_stored_backup_targets(conn)?;

            if let Some(existing_id) = input.id.as_deref().filter(|s| !s.trim().is_empty()) {
                let target = targets
                    .iter_mut()
                    .find(|t| t.id == existing_id)
                    .ok_or_else(|| {
                        DomainError::EntityNotFound(format!("Backup target {existing_id}"))
                    })?;
                target.label = label;
                target.folder_path = folder.clone();
                target.trigger_kind = input.trigger_kind;
                target.interval_minutes = interval;
                target.enabled = input.enabled;
                if input.clear_password {
                    target.backup_password = None;
                } else if let Some(pw) = provided_pw {
                    target.backup_password = Some(pw);
                }
            } else {
                targets.push(StoredBackupTarget {
                    id: format!("bkp_{}", Uuid::new_v4().simple()),
                    label,
                    folder_path: folder.clone(),
                    trigger_kind: input.trigger_kind,
                    interval_minutes: interval,
                    enabled: input.enabled,
                    backup_password: if input.clear_password {
                        None
                    } else {
                        provided_pw
                    },
                    last_backup_at: None,
                    last_backup_epoch_secs: None,
                    backup_count: 0,
                    last_error: None,
                });
            }

            save_stored_backup_targets(conn, &targets)?;
            if LedgerRepository::get_backup_folder(conn)?.is_none() {
                LedgerRepository::set_backup_folder(conn, Some(&folder))?;
            }
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Removes a configured backup target rule (without deleting existing backup files on disk).
    pub fn delete_backup_target(
        &self,
        id: &str,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let mut targets = load_stored_backup_targets(conn)?;
            let before = targets.len();
            targets.retain(|t| t.id != id);
            if targets.len() == before {
                return Err(DomainError::EntityNotFound(format!("Backup target {id}")));
            }
            save_stored_backup_targets(conn, &targets)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Immediately runs a single configured backup target and updates its timestamp and count.
    pub fn trigger_backup_target(
        &self,
        id: &str,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let dek = dek_hex_to_bytes(&session._dek_hex)?;
            let mut targets = load_stored_backup_targets(session.db.conn())?;
            let idx = targets
                .iter()
                .position(|t| t.id == id)
                .ok_or_else(|| DomainError::EntityNotFound(format!("Backup target {id}")))?;

            let res = execute_single_target_backup(&session.db, &dek, &session.backup_seal, &targets[idx]);
            apply_backup_outcome(&mut targets[idx], &res);
            save_stored_backup_targets(session.db.conn(), &targets)?;
            res?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Immediately runs all enabled backup target folders.
    pub fn trigger_all_backup_targets(
        &self,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            let dek = dek_hex_to_bytes(&session._dek_hex)?;
            let mut targets = load_stored_backup_targets(session.db.conn())?;
            for target in targets.iter_mut().filter(|t| t.enabled) {
                let res = execute_single_target_backup(&session.db, &dek, &session.backup_seal, target);
                apply_backup_outcome(target, &res);
            }
            save_stored_backup_targets(session.db.conn(), &targets)?;
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    /// Executes all enabled `OnChange` backup targets if the vault is currently unlocked.
    pub fn run_onchange_backups(&self) -> Result<u32, DomainError> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| DomainError::StorageFailure("Vault session lock poisoned.".into()))?;
        let Some(session) = guard.as_mut() else {
            return Ok(0);
        };
        let dek = dek_hex_to_bytes(&session._dek_hex)?;
        let mut targets = load_stored_backup_targets(session.db.conn())?;
        let mut count = 0u32;
        let mut changed = false;
        for target in targets
            .iter_mut()
            .filter(|t| t.enabled && t.trigger_kind == BackupTriggerKind::OnChange)
        {
            changed = true;
            let res = execute_single_target_backup(&session.db, &dek, &session.backup_seal, target);
            if res.is_ok() {
                count = count.saturating_add(1);
            }
            apply_backup_outcome(target, &res);
        }
        if changed {
            save_stored_backup_targets(session.db.conn(), &targets)?;
        }
        Ok(count)
    }

    /// Executes all enabled `IntervalMinutes` backup targets whose interval has elapsed.
    pub fn run_due_interval_backups(&self) -> Result<u32, DomainError> {
        let now_secs = Local::now().timestamp();
        self.run_due_interval_backups_at(now_secs)
    }

    /// Executes due `IntervalMinutes` backup targets evaluated against `now_epoch_secs`.
    pub fn run_due_interval_backups_at(&self, now_epoch_secs: i64) -> Result<u32, DomainError> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| DomainError::StorageFailure("Vault session lock poisoned.".into()))?;
        let Some(session) = guard.as_mut() else {
            return Ok(0);
        };
        let dek = dek_hex_to_bytes(&session._dek_hex)?;
        let mut targets = load_stored_backup_targets(session.db.conn())?;
        let mut count = 0u32;
        let mut changed = false;
        for target in targets
            .iter_mut()
            .filter(|t| t.enabled && t.trigger_kind == BackupTriggerKind::IntervalMinutes)
        {
            let due = match target.last_backup_epoch_secs {
                None => true,
                Some(last) => {
                    now_epoch_secs.saturating_sub(last)
                        >= i64::from(target.interval_minutes.max(1)) * 60
                }
            };
            if due {
                changed = true;
                let res = execute_single_target_backup(&session.db, &dek, &session.backup_seal, target);
                if res.is_ok() {
                    count = count.saturating_add(1);
                }
                apply_backup_outcome_with_epoch(target, &res, now_epoch_secs);
            }
        }
        if changed {
            save_stored_backup_targets(session.db.conn(), &targets)?;
        }
        Ok(count)
    }

    /// Deletes local vault data (and optionally all `.fitbackup` snapshots across configured backup folders)
    /// and resets the service to a clean uninitialized state.
    ///
    /// Needs a valid vault PIN, locked or unlocked. Backup folders come only from the stored
    /// settings, never from the caller.
    pub fn delete_local_files_and_reset(
        &self,
        pin: &str,
        delete_backups: bool,
    ) -> Result<DeleteLocalFilesResult, DomainError> {
        self.authorize_pin(pin)?;

        let mut backup_dirs: Vec<PathBuf> = Vec::new();
        let mut seen_dirs: HashSet<String> = HashSet::new();
        let mut push_dir = |raw: &str| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return;
            }
            let key = trimmed.to_lowercase();
            if seen_dirs.insert(key) {
                backup_dirs.push(PathBuf::from(trimmed));
            }
        };

        // Gather configured backup folders from active session before closing SQLite handles.
        if let Ok(guard) = self.session.lock() {
            if let Some(ref session) = *guard {
                let conn = session.db.conn();
                if let Ok(Some(folder)) = LedgerRepository::get_backup_folder(conn) {
                    push_dir(&folder);
                }
                if let Ok(targets) = load_stored_backup_targets(conn) {
                    for t in targets {
                        push_dir(&t.folder_path);
                    }
                }
            }
        }

        let shell_prefs = load_shell_prefs(&self.vault_dir);
        for f in &shell_prefs.known_backup_folders {
            push_dir(f);
        }

        // Lock vault and release all SQLite file handles before deleting files on Windows.
        self.lock_vault()?;
        if let Ok(mut guard) = self.failed_unlocks.lock() {
            *guard = (0, None);
        }
        let _ = self.guard_log.clear_all();
        self.allow_screen_capture.store(false, Ordering::SeqCst);

        let mut deleted_backup_files = 0u32;
        if delete_backups {
            for dir in backup_dirs.iter().filter(|d| ensure_local_path(d).is_ok()) {
                if let Ok(entries) = fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            let is_fit_backup = path
                                .extension()
                                .and_then(|e| e.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case("fitbackup"));
                            if is_fit_backup && fs::remove_file(&path).is_ok() {
                                deleted_backup_files = deleted_backup_files.saturating_add(1);
                            }
                        }
                    }
                }
            }
        }

        let mut deleted_vault_entries = 0u32;
        if let Ok(entries) = fs::read_dir(&self.vault_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let file_name = entry.file_name().to_string_lossy().to_string();
                // Keep `cache` folder intact because StorageSyncMonitor holds an open Win32 directory handle on it.
                // Die installierte App liegt im selben Ordner: FiT.exe und uninstall.exe bleiben,
                // sonst ließe sich FiT nach einem Reset nicht mehr deinstallieren.
                let is_program = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                if is_program || file_name.eq_ignore_ascii_case("cache") {
                    continue;
                }
                let removed = if path.is_dir() {
                    fs::remove_dir_all(&path).is_ok()
                } else {
                    fs::remove_file(&path).is_ok()
                };
                if removed {
                    deleted_vault_entries = deleted_vault_entries.saturating_add(1);
                }
            }
        }

        Ok(DeleteLocalFilesResult {
            deleted_vault_entries,
            deleted_backup_files,
        })
    }

    /// Exports a portable Argon2id + ChaCha20Poly1305 encrypted `.fitbackup` snapshot.
    pub fn export_encrypted_backup(
        &self,
        destination_folder: &Path,
        backup_pin: &str,
    ) -> Result<ExportResultView, DomainError> {
        ensure_local_path(destination_folder)?;
        let folder_str = destination_folder.to_string_lossy().to_string();
        self.record_known_backup_folders(&[folder_str]);
        self.with_session(|session| {
            let dek = dek_hex_to_bytes(&session._dek_hex)?;
            export_encrypted_backup(&session.db, &dek, destination_folder, backup_pin)
        })
    }

    /// Exports the viewed cycle's ledger into an RFC 4180 CSV with zero hyphen formatting.
    pub fn export_cycle_csv(
        &self,
        destination_path: &Path,
        cycle_offset: i32,
    ) -> Result<ExportResultView, DomainError> {
        self.with_session(|session| {
            let conn = session.db.conn();
            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            let anchor = PaydayAnchor::new(schedule.payday_day)?;
            let cycle = self.checked_cycle_at_offset(anchor, cycle_offset)?;

            let categories = CategoryRepository::list_all(conn)?;
            let subs = SubscriptionRepository::list_for_cycle(conn, cycle.cycle_index)?;
            let exps = ExpenseRepository::list_for_cycle(conn, cycle.cycle_index)?;
            let debt_enabled = LedgerRepository::get_debt_module_enabled(conn)?;
            let debts = if debt_enabled {
                DebtRepository::list_for_cycle(conn, cycle.cycle_index)?
            } else {
                Vec::new()
            };

            export_cycle_csv(
                destination_path,
                &cycle,
                &schedule.currency_code,
                &categories,
                &subs,
                &exps,
                &debts,
            )
        })
    }

    /// Returns local cache access guard incidents in Primary mode and always returns empty in Secondary mode.
    pub fn get_guard_log(&self) -> Result<Vec<GuardIncident>, DomainError> {
        self.with_session(|session| {
            if session.mode != VaultMode::Primary {
                return Ok(Vec::new());
            }
            let incidents = self.guard_log.list_incidents()?;
            Ok(incidents.into_iter().map(GuardIncident::sanitized).collect())
        })
    }

    /// Acknowledges unacknowledged guard incidents in Primary mode (no op in Secondary mode).
    pub fn dismiss_guard_notice(
        &self,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        self.with_session(|session| {
            if session.mode == VaultMode::Primary {
                self.guard_log.dismiss_unacknowledged()?;
            }
            self.build_dashboard_from_session(session, cycle_offset)
        })
    }

    pub(crate) fn with_session<F, R>(&self, f: F) -> Result<R, DomainError>
    where
        F: FnOnce(&mut VaultSession) -> Result<R, DomainError>,
    {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| DomainError::StorageFailure("Vault session lock poisoned.".into()))?;
        let session = guard.as_mut().ok_or(DomainError::VaultLocked)?;
        f(session)
    }

    fn calculate_cycle_rollover_inner(
        &self,
        session: &mut VaultSession,
        target_cycle: BillingCycle,
    ) -> Result<PeriodSnapshot, DomainError> {
        if let Some(cached) = session.cache.get(target_cycle.cycle_index) {
            return Ok(*cached);
        }

        let conn = session.db.conn();
        let schedule =
            LedgerRepository::get_salary_schedule(conn)?.ok_or(DomainError::VaultNotInitialized)?;
        let debt_enabled = LedgerRepository::get_debt_module_enabled(conn)?;
        let opening_balance = LedgerRepository::get_opening_balance_cents(conn)?;

        let anchor_cycle = LedgerRepository::get_anchor_cycle_index(conn)?
            .unwrap_or(target_cycle.cycle_index);
        let earliest_exp = ExpenseRepository::earliest_cycle_index(conn)?;
        let earliest_sub = SubscriptionRepository::earliest_cycle_index(conn)?;
        let earliest_debt = DebtRepository::earliest_cycle_index(conn)?;

        let floor_cycle = [Some(anchor_cycle), earliest_exp, earliest_sub, earliest_debt]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(target_cycle.cycle_index);

        let anchor = PaydayAnchor::new(schedule.payday_day)?;
        let start_cycle_index = resolve_vault_start_cycle_index(conn, anchor, anchor_cycle)?;
        let salary_for = |c: i32| -> Result<i64, DomainError> {
            if c < start_cycle_index {
                return Ok(0);
            }
            Ok(LedgerRepository::salary_for_cycle(conn, c)?.unwrap_or(schedule.base_net_salary_cents))
        };

        if target_cycle.cycle_index < floor_cycle {
            let subs = SubscriptionRepository::list_for_cycle(conn, target_cycle.cycle_index)?;
            let exps = ExpenseRepository::list_for_cycle(conn, target_cycle.cycle_index)?;
            let debts = if debt_enabled {
                DebtRepository::list_for_cycle(conn, target_cycle.cycle_index)?
            } else {
                Vec::new()
            };
            return Ok(MonthlyRollover::compute_snapshot_for_cycle(
                &target_cycle,
                opening_balance,
                salary_for(target_cycle.cycle_index)?,
                &subs,
                &exps,
                &debts,
            ));
        }

        let mut start_cycle = floor_cycle;
        let mut carryover = opening_balance;
        let mut probe = target_cycle.cycle_index - 1;
        while probe >= floor_cycle {
            if let Some(prev_snap) = session.cache.get(probe) {
                start_cycle = probe + 1;
                carryover = prev_snap.available_for_next_cycle_cents;
                break;
            }
            probe -= 1;
        }

        let mut target_snap = None;
        for c in start_cycle..=target_cycle.cycle_index {
            let subs = SubscriptionRepository::list_for_cycle(conn, c)?;
            let exps = ExpenseRepository::list_for_cycle(conn, c)?;
            let debts = if debt_enabled {
                DebtRepository::list_for_cycle(conn, c)?
            } else {
                Vec::new()
            };
            let snap = MonthlyRollover::compute_snapshot_for_cycle(
                &BillingCycle::from_index(anchor, c),
                carryover,
                salary_for(c)?,
                &subs,
                &exps,
                &debts,
            );
            session.cache.upsert(conn, snap)?;
            carryover = snap.available_for_next_cycle_cents;
            if c == target_cycle.cycle_index {
                target_snap = Some(snap);
            }
        }

        target_snap.ok_or_else(|| {
            DomainError::StorageFailure("Failed to compute target cycle snapshot.".into())
        })
    }

    fn build_dashboard_from_session(
        &self,
        session: &mut VaultSession,
        cycle_offset: i32,
    ) -> Result<DashboardBootstrapPayload, DomainError> {
        let today = self.current_date();

        let (schedule, debt_enabled, debt_prompt_dismissed, backup_folder, privacy_blur, anchor_cycle) = {
            let conn = session.db.conn();
            let schedule = LedgerRepository::get_salary_schedule(conn)?
                .ok_or(DomainError::VaultNotInitialized)?;
            let debt_enabled = LedgerRepository::get_debt_module_enabled(conn)?;
            let debt_prompt_dismissed = LedgerRepository::get_debt_prompt_dismissed(conn)?;
            let backup_folder = LedgerRepository::get_backup_folder(conn)?;
            let privacy_blur = LedgerRepository::get_privacy_blur_on_unfocus(conn)?;
            let anchor_cycle = LedgerRepository::get_anchor_cycle_index(conn)?;
            (
                schedule,
                debt_enabled,
                debt_prompt_dismissed,
                backup_folder,
                privacy_blur,
                anchor_cycle,
            )
        };

        let anchor = PaydayAnchor::new(schedule.payday_day)?;
        let current_cycle = BillingCycle::cycle_for_date(anchor, today);
        let viewed_cycle = self.checked_cycle_at_offset(anchor, cycle_offset)?;
        let snap = self.calculate_cycle_rollover_inner(session, viewed_cycle.clone())?;

        let conn = session.db.conn();
        let opening_balance = LedgerRepository::get_opening_balance_cents(conn)?;
        let opening_balance_formatted =
            format_amount(opening_balance, &schedule.currency_code, false);
        let currency = schedule.currency_code.clone();
        let categories = CategoryRepository::list_all(conn)?;
        let subs = SubscriptionRepository::list_for_cycle(conn, viewed_cycle.cycle_index)?;
        let exps = ExpenseRepository::list_for_cycle(conn, viewed_cycle.cycle_index)?;
        let debts = if debt_enabled {
            DebtRepository::list_for_cycle(conn, viewed_cycle.cycle_index)?
        } else {
            Vec::new()
        };

        let floor_cycle = [
            anchor_cycle,
            ExpenseRepository::earliest_cycle_index(conn)?,
            SubscriptionRepository::earliest_cycle_index(conn)?,
            DebtRepository::earliest_cycle_index(conn)?,
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(viewed_cycle.cycle_index);

        let prior_cycle_preview = if viewed_cycle.cycle_index > floor_cycle {
            session
                .cache
                .get(viewed_cycle.cycle_index - 1)
                .map(|prior_snap| {
                    let prior_cycle = BillingCycle::from_index(anchor, prior_snap.cycle_index);
                    PriorCyclePreviewView {
                        cycle_index: prior_snap.cycle_index,
                        label: prior_cycle.label,
                        short_range: prior_cycle.short_range,
                        previous_carryover_formatted: format_amount(
                            prior_snap.previous_carryover_cents,
                            &currency,
                            false,
                        ),
                        salary_formatted: format_amount(prior_snap.salary_cents, &currency, false),
                        committed_formatted: format_amount(
                            prior_snap.total_committed_cents,
                            &currency,
                            true,
                        ),
                        carryover_out_formatted: format_amount(
                            prior_snap.available_for_next_cycle_cents,
                            &currency,
                            false,
                        ),
                        settled_summary: format!(
                            "{} of {} settled",
                            prior_snap.settled_count, prior_snap.total_item_count
                        ),
                    }
                })
        } else {
            None
        };

        let cat_map: HashMap<&str, &Category> =
            categories.iter().map(|c| (c.id.as_str(), c)).collect();

        let mut cat_counts: HashMap<&str, (u32, i64)> = HashMap::new();
        for s in &subs {
            if s.active {
                if let Some(charge) = s.charge_for_cycle(&viewed_cycle) {
                    let entry = cat_counts.entry(s.category_id.as_str()).or_insert((0, 0));
                    entry.0 += 1;
                    entry.1 = entry.1.saturating_add(charge);
                }
            }
        }
        for e in &exps {
            let entry = cat_counts.entry(e.category_id.as_str()).or_insert((0, 0));
            entry.0 += 1;
            entry.1 = entry.1.saturating_add(e.amount_cents);
        }
        for d in &debts {
            if d.active {
                let due = d.cycle_charge_cents();
                let entry = cat_counts.entry(d.category_id.as_str()).or_insert((0, 0));
                entry.0 += 1;
                entry.1 = entry.1.saturating_add(due);
            }
        }

        let total_cat_counts = CategoryRepository::count_all_by_category(conn)?;
        let category_views: Vec<CategoryView> = categories
            .iter()
            .map(|c| {
                let (item_count, subtotal_cents) =
                    cat_counts.get(c.id.as_str()).copied().unwrap_or((0, 0));
                let total_item_count = total_cat_counts.get(c.id.as_str()).copied().unwrap_or(0);
                CategoryView {
                    id: c.id.clone(),
                    title: c.title.clone(),
                    color_token: c.color_token.clone(),
                    scope: c.scope,
                    sort_rank: c.sort_rank.0.clone(),
                    item_count,
                    total_item_count,
                    subtotal_cents,
                    subtotal_formatted: format_amount(subtotal_cents, &currency, false),
                }
            })
            .collect();

        let sub_views: Vec<SubscriptionView> = subs
            .iter()
            .map(|s| {
                let cat = cat_map.get(s.category_id.as_str()).copied();
                let charge_date = s.charge_date_in_cycle(&viewed_cycle);
                let charged_in_cycle = charge_date.is_some();
                let occ = charge_date
                    .unwrap_or_else(|| viewed_cycle.occurrence_date_in_cycle(s.billing_day));
                let monthly_eq = s.monthly_equivalent_cents();
                let cycle_charge = s.charge_for_cycle(&viewed_cycle).unwrap_or(0);
                SubscriptionView {
                    id: s.id.clone(),
                    title: s.title.clone(),
                    amount_cents: s.amount_cents,
                    amount_formatted: format_amount(s.amount_cents, &currency, true),
                    cadence: s.cadence,
                    cadence_label: s.cadence.label().to_string(),
                    monthly_equivalent_cents: monthly_eq,
                    monthly_equivalent_formatted: format_amount(monthly_eq, &currency, true),
                    cycle_charge_cents: cycle_charge,
                    cycle_charge_formatted: format_amount(cycle_charge, &currency, true),
                    charged_in_cycle,
                    billing_month: s.billing_month,
                    billing_day: s.billing_day,
                    billing_day_label: format!("Day {:02}", s.billing_day),
                    occurrence_date: CalendarDate::from_naive(occ),
                    occurrence_date_human: format_date_human(occ),
                    cycle_day_offset: viewed_cycle.day_offset(occ).unwrap_or(0),
                    is_due: s.active
                        && charged_in_cycle
                        && s.payment_status == PaymentStatus::Open
                        && occ <= today,
                    category_id: s.category_id.clone(),
                    category_title: cat.map(|c| c.title.clone()).unwrap_or_else(|| "Other".into()),
                    category_color: cat
                        .map(|c| c.color_token.clone())
                        .unwrap_or_else(|| "slate".into()),
                    active: s.active,
                    state_label: if s.active {
                        UiCopy::STATE_ACTIVE.to_string()
                    } else {
                        UiCopy::STATE_PAUSED.to_string()
                    },
                    created_cycle_index: s.created_cycle_index,
                    sort_rank: s.sort_rank.0.clone(),
                    payment_status: s.payment_status,
                    status_label: status_label(s.payment_status),
                    paid_at: s.paid_at.clone(),
                }
            })
            .collect();

        let exp_views: Vec<SingleExpenseView> = exps
            .iter()
            .map(|e| {
                let cat = cat_map.get(e.category_id.as_str()).copied();
                SingleExpenseView {
                    id: e.id.clone(),
                    title: e.title.clone(),
                    amount_cents: e.amount_cents,
                    amount_formatted: format_amount(e.amount_cents, &currency, true),
                    occurred_date: CalendarDate::from_naive(e.occurred_on),
                    occurred_on: format_date_csv(e.occurred_on),
                    occurred_on_human: format_date_human(e.occurred_on),
                    cycle_index: e.cycle_index,
                    category_id: e.category_id.clone(),
                    category_title: cat.map(|c| c.title.clone()).unwrap_or_else(|| "Other".into()),
                    category_color: cat
                        .map(|c| c.color_token.clone())
                        .unwrap_or_else(|| "slate".into()),
                    payment_status: e.payment_status,
                    status_label: status_label(e.payment_status),
                    sort_rank: e.sort_rank.0.clone(),
                }
            })
            .collect();

        let debt_views: Vec<DebtObligationView> = debts
            .iter()
            .map(|d| {
                let cat = cat_map.get(d.category_id.as_str()).copied();
                let payoff_percent = if d.total_principal_cents > 0 {
                    let paid = d
                        .total_principal_cents
                        .saturating_sub(d.remaining_balance_cents)
                        .max(0);
                    ((paid.saturating_mul(100)) / d.total_principal_cents).min(100) as u8
                } else {
                    100
                };
                DebtObligationView {
                    id: d.id.clone(),
                    creditor_name: d.creditor_name.clone(),
                    iban_masked: d.iban.as_ref().map(|i| i.masked_display()),
                    has_iban: d.iban.is_some(),
                    category_id: d.category_id.clone(),
                    category_title: cat.map(|c| c.title.clone()).unwrap_or_else(|| "Other".into()),
                    category_color: cat
                        .map(|c| c.color_token.clone())
                        .unwrap_or_else(|| "slate".into()),
                    total_principal_cents: d.total_principal_cents,
                    total_principal_formatted: format_amount(
                        d.total_principal_cents,
                        &currency,
                        false,
                    ),
                    monthly_installment_cents: d.monthly_installment_cents,
                    monthly_installment_formatted: format_amount(
                        d.monthly_installment_cents,
                        &currency,
                        true,
                    ),
                    initial_paid_cents: d.initial_paid_cents,
                    remaining_balance_cents: d.remaining_balance_cents,
                    remaining_balance_formatted: format_amount(
                        d.remaining_balance_cents,
                        &currency,
                        false,
                    ),
                    payoff_percent,
                    active: d.active,
                    created_cycle_index: d.created_cycle_index,
                    sort_rank: d.sort_rank.0.clone(),
                    payment_status: d.payment_status,
                    status_label: status_label(d.payment_status),
                    amount_paid_this_cycle_cents: d.amount_paid_this_cycle_cents,
                    cycle_charge_cents: d.cycle_charge_cents(),
                    paid_at: d.paid_at.clone(),
                }
            })
            .collect();

        let percent_paid = if snap.total_committed_cents > 0 {
            ((snap.total_paid_cents.saturating_mul(100)) / snap.total_committed_cents)
                .clamp(0, 100) as u8
        } else {
            0
        };

        let capture_shield = self.is_capture_shield_active();

        // CRITICAL: In VaultMode::Secondary, never surface GuardNoticeView or guard incidents.
        let guard_notice = match session.mode {
            VaultMode::Secondary => None,
            VaultMode::Primary => {
                let incidents = self.guard_log.list_incidents()?;
                let unack: Vec<GuardIncident> = incidents
                    .into_iter()
                    .filter(|inc| !inc.dismissed)
                    .map(GuardIncident::sanitized)
                    .collect();
                unack.last().map(|latest| {
                    let proc_name = sanitize_ui_copy(&latest.process_name);
                    GuardNoticeView {
                        incident_count: unack.len() as u32,
                        latest_process_name: proc_name.clone(),
                        latest_timestamp_human: latest.timestamp_human.clone(),
                        banner_message: format!(
                            "{} · External file access detected on local cache by {proc_name} · Session was locked automatically.",
                            UiCopy::LOCAL_GUARD_NOTICE
                        ),
                    }
                })
            }
        };

        let vault_start_cycle_index = resolve_vault_start_cycle_index(
            session.db.conn(),
            anchor,
            anchor_cycle.unwrap_or(current_cycle.cycle_index),
        )?;
        let is_before_vault_start = viewed_cycle.cycle_index < vault_start_cycle_index;
        let stored_targets = load_stored_backup_targets(session.db.conn())?;
        let backup_target_views: Vec<BackupTargetView> =
            stored_targets.iter().map(to_backup_target_view).collect();
        let allow_screen_capture = self.is_screen_capture_allowed();

        let backup_folder_display = backup_folder
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(sanitize_ui_copy)
            .unwrap_or_else(|| UiCopy::NO_FOLDER_SELECTED.to_string());

        let salary_subtitle = if is_before_vault_start {
            "Before vault start (no retroactive income)".to_string()
        } else {
            format!("Received (Day {})", schedule.payday_day)
        };

        let payload = DashboardBootstrapPayload {
            cycle_header: CycleHeaderView {
                cycle_index: viewed_cycle.cycle_index,
                cycle_offset,
                is_current_cycle: viewed_cycle.cycle_index == current_cycle.cycle_index,
                is_before_vault_start,
                vault_start_cycle_index,
                label: viewed_cycle.label.clone(),
                short_range: viewed_cycle.short_range.clone(),
                start_date_human: format_date_human(viewed_cycle.start_date),
                end_date_human: format_date_human(viewed_cycle.end_date),
                start_date: CalendarDate::from_naive(viewed_cycle.start_date),
                end_date: CalendarDate::from_naive(viewed_cycle.end_date),
                today_date: CalendarDate::from_naive(today),
                cycle_days: viewed_cycle.cycle_days(),
                today_day_offset: viewed_cycle.day_offset(today),
            },
            rollover_strip: RolloverStripView {
                previous_carryover_cents: snap.previous_carryover_cents,
                previous_carryover_formatted: format_amount(
                    snap.previous_carryover_cents,
                    &currency,
                    false,
                ),
                salary_cents: snap.salary_cents,
                salary_formatted: format_amount(snap.salary_cents, &currency, false),
                salary_subtitle,
                total_committed_cents: snap.total_committed_cents,
                total_committed_formatted: format_amount(
                    snap.total_committed_cents,
                    &currency,
                    true,
                ),
                settled_summary: format!(
                    "{} of {} settled",
                    snap.settled_count, snap.total_item_count
                ),
                available_for_next_cycle_cents: snap.available_for_next_cycle_cents,
                available_for_next_cycle_formatted: format_amount(
                    snap.available_for_next_cycle_cents,
                    &currency,
                    false,
                ),
                available_is_negative: snap.available_for_next_cycle_cents < 0,
                subscriptions_total_cents: snap.subscriptions_total_cents,
                subscriptions_total_formatted: format_amount(
                    snap.subscriptions_total_cents,
                    &currency,
                    true,
                ),
                single_expenses_total_cents: snap.single_expenses_total_cents,
                single_expenses_total_formatted: format_amount(
                    snap.single_expenses_total_cents,
                    &currency,
                    true,
                ),
                debt_installments_total_cents: snap.debt_installments_total_cents,
                debt_installments_total_formatted: format_amount(
                    snap.debt_installments_total_cents,
                    &currency,
                    true,
                ),
            },
            prior_cycle_preview,
            cycle_progress: CycleProgressView {
                paid_cents: snap.total_paid_cents,
                paid_formatted: format_amount(snap.total_paid_cents, &currency, false),
                scheduled_cents: snap.total_committed_cents,
                scheduled_formatted: format_amount(snap.total_committed_cents, &currency, false),
                percent_paid,
                settled_count: snap.settled_count,
                total_item_count: snap.total_item_count,
                summary_label: format!(
                    "{} of {} · {}% settled",
                    snap.settled_count, snap.total_item_count, percent_paid
                ),
            },
            categories: category_views,
            subscriptions: sub_views,
            expenses: exp_views,
            debts: debt_views,
            debt_module: DebtModuleStateView {
                enabled: debt_enabled,
                prompt_dismissed: debt_prompt_dismissed,
                show_onboarding_card: !debt_enabled && !debt_prompt_dismissed,
            },
            salary_schedule: SalaryScheduleView {
                base_net_salary_cents: schedule.base_net_salary_cents,
                salary_formatted: format_amount(schedule.base_net_salary_cents, &currency, false),
                currency_code: currency,
                payday_day: schedule.payday_day,
                updated_at: schedule.updated_at,
            },
            settings: VaultSettingsView {
                vault_path: self.vault_dir.to_string_lossy().to_string(),
                portable_mode: self.portable_mode,
                mode_label: if self.portable_mode {
                    UiCopy::PORTABLE_MODE_ACTIVE.to_string()
                } else {
                    UiCopy::STANDARD_LOCAL_MODE.to_string()
                },
                backup_folder,
                backup_folder_display,
                backup_targets: backup_target_views,
                privacy_blur_on_unfocus: privacy_blur,
                capture_shield_active: capture_shield,
                allow_screen_capture,
                opening_balance_cents: opening_balance,
                opening_balance_formatted,
            },
            guard_notice,
            security_badges: build_security_badges(capture_shield),
        };

        Ok(payload.sanitize_all())
    }
}

fn sanitize_currency(raw: &str) -> Result<String, DomainError> {
    let clean = sanitize_ui_copy(raw.trim()).to_uppercase();
    if clean.is_empty() || clean.chars().count() > 8 {
        return Err(DomainError::InvalidCurrency);
    }
    Ok(clean)
}

/// Allows the offered currencies plus the one a vault already uses.
fn ensure_known_currency(code: &str, current: Option<&str>) -> Result<(), DomainError> {
    let known = PREDEFINED_CURRENCIES.iter().any(|c| c.code == code)
        || current.is_some_and(|c| c.eq_ignore_ascii_case(code));
    if known {
        Ok(())
    } else {
        Err(DomainError::InvalidCurrency)
    }
}

fn status_label(status: PaymentStatus) -> String {
    match status {
        PaymentStatus::Open => UiCopy::STATUS_OPEN.to_string(),
        PaymentStatus::Paid => UiCopy::STATUS_PAID.to_string(),
    }
}

fn parse_user_date(raw: &str) -> Result<NaiveDate, DomainError> {
    let trimmed = raw.trim();
    for fmt in ["%Y/%m/%d", "%d.%m.%Y", "%d/%m/%Y", "%Y-%m-%d", "%Y %m %d"] {
        if let Ok(date) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Ok(date);
        }
    }
    Err(DomainError::InvalidDate)
}

fn verify_category_scope(
    conn: &rusqlite::Connection,
    category_id: &str,
    expected_scope: CategoryScope,
) -> Result<(), DomainError> {
    let cat = CategoryRepository::get(conn, category_id)?
        .ok_or_else(|| DomainError::EntityNotFound(format!("Category {category_id}")))?;
    if cat.scope != expected_scope {
        return Err(DomainError::CategoryInUse(
            "Selected category belongs to a different section.".to_string(),
        ));
    }
    Ok(())
}

/// Loads the stored checkpoints, discarding those computed by an older rollover arithmetic.
fn load_current_checkpoints(conn: &rusqlite::Connection) -> Result<CheckpointCache, DomainError> {
    let mut cache = CheckpointCache::load_from_db(conn)?;
    let stored = LedgerRepository::get_rollover_engine_version(conn)?;
    if stored.as_deref() != Some(ROLLOVER_ENGINE_VERSION) {
        cache.clear(conn)?;
        LedgerRepository::set_rollover_engine_version(conn, ROLLOVER_ENGINE_VERSION)?;
    }
    Ok(cache)
}

fn realign_expense_cycles(
    conn: &rusqlite::Connection,
    anchor: PaydayAnchor,
) -> Result<(), DomainError> {
    let mut stmt = conn
        .prepare("SELECT id, occurred_on FROM one_time_expenses;")
        .map_err(|e| DomainError::StorageFailure(sanitize_ui_copy(&e.to_string())))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| DomainError::StorageFailure(sanitize_ui_copy(&e.to_string())))?;

    let mut updates = Vec::new();
    for row in rows {
        let (id, occurred_on_raw) =
            row.map_err(|e| DomainError::StorageFailure(sanitize_ui_copy(&e.to_string())))?;
        let date = parse_user_date(&occurred_on_raw)?;
        let cycle_index = BillingCycle::cycle_for_date(anchor, date).cycle_index;
        updates.push((id, cycle_index));
    }
    drop(stmt);

    let mut upd = conn
        .prepare("UPDATE one_time_expenses SET cycle_index = ?1 WHERE id = ?2;")
        .map_err(|e| DomainError::StorageFailure(sanitize_ui_copy(&e.to_string())))?;
    for (id, cycle_index) in updates {
        upd.execute(rusqlite::params![cycle_index, id])
            .map_err(|e| DomainError::StorageFailure(sanitize_ui_copy(&e.to_string())))?;
    }
    Ok(())
}

fn remove_db_and_sidecars(db_path: &Path) {
    let _ = fs::remove_file(db_path);
    remove_db_sidecars(db_path);
}

fn remove_db_sidecars(db_path: &Path) {
    if let Some(s) = db_path.to_str() {
        let _ = fs::remove_file(format!("{s}-wal"));
        let _ = fs::remove_file(format!("{s}-shm"));
    }
}

fn load_shell_prefs(vault_dir: &Path) -> ShellPrefs {
    let path = vault_dir.join(SHELL_PREFS_FILE_NAME);
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<ShellPrefs>(&raw).ok())
        .unwrap_or_default()
}

fn save_shell_prefs(vault_dir: &Path, prefs: &ShellPrefs) -> Result<(), DomainError> {
    fs::create_dir_all(vault_dir).map_err(|e| {
        DomainError::StorageFailure(sanitize_ui_copy(&format!(
            "Cannot create vault directory: {e}"
        )))
    })?;
    let json = serde_json::to_vec_pretty(prefs).map_err(|e| {
        DomainError::StorageFailure(sanitize_ui_copy(&format!(
            "Cannot serialize shell preferences: {e}"
        )))
    })?;
    write_file_atomically(&vault_dir.join(SHELL_PREFS_FILE_NAME), &json)
}

fn resolve_vault_start_cycle_index(
    conn: &rusqlite::Connection,
    anchor: PaydayAnchor,
    fallback_cycle: i32,
) -> Result<i32, DomainError> {
    if let Some(raw) = LedgerRepository::get_vault_start_date(conn)? {
        if let Ok(date) = parse_user_date(&raw) {
            return Ok(BillingCycle::cycle_for_date(anchor, date).cycle_index);
        }
    }
    Ok(LedgerRepository::get_anchor_cycle_index(conn)?.unwrap_or(fallback_cycle))
}

fn load_stored_backup_targets(
    conn: &rusqlite::Connection,
) -> Result<Vec<StoredBackupTarget>, DomainError> {
    match LedgerRepository::get_backup_targets_json(conn)? {
        Some(raw) => serde_json::from_str::<Vec<StoredBackupTarget>>(&raw).map_err(|e| {
            DomainError::StorageFailure(sanitize_ui_copy(&format!(
                "Invalid stored backup rules: {e}"
            )))
        }),
        None => Ok(Vec::new()),
    }
}

fn save_stored_backup_targets(
    conn: &rusqlite::Connection,
    targets: &[StoredBackupTarget],
) -> Result<(), DomainError> {
    if targets.is_empty() {
        return LedgerRepository::set_backup_targets_json(conn, "");
    }
    let json = serde_json::to_string(targets).map_err(|e| {
        DomainError::StorageFailure(sanitize_ui_copy(&format!(
            "Cannot serialize backup rules: {e}"
        )))
    })?;
    LedgerRepository::set_backup_targets_json(conn, &json)
}

fn to_backup_target_view(t: &StoredBackupTarget) -> BackupTargetView {
    BackupTargetView {
        id: t.id.clone(),
        label: sanitize_ui_copy(&t.label),
        folder_path: t.folder_path.clone(),
        folder_display: sanitize_ui_copy(&t.folder_path),
        trigger_kind: t.trigger_kind,
        interval_minutes: t.interval_minutes,
        enabled: t.enabled,
        password_protected: t
            .backup_password
            .as_deref()
            .is_some_and(|p| !p.trim().is_empty()),
        last_backup_at: t.last_backup_at.as_deref().map(sanitize_ui_copy),
        backup_count: t.backup_count,
        last_error: t.last_error.as_deref().map(sanitize_ui_copy),
    }
}

fn execute_single_target_backup(
    db: &EncryptedDatabase,
    dek: &[u8; crate::crypto::DEK_LEN],
    seal: &BackupSeal,
    target: &StoredBackupTarget,
) -> Result<ExportResultView, DomainError> {
    let dest = Path::new(&target.folder_path);
    match target
        .backup_password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(pw) => export_encrypted_backup(db, dek, dest, pw),
        None => export_quick_pin_backup(db, dek, seal, dest),
    }
}

fn apply_backup_outcome(
    target: &mut StoredBackupTarget,
    res: &Result<ExportResultView, DomainError>,
) {
    apply_backup_outcome_with_epoch(target, res, Local::now().timestamp());
}

fn apply_backup_outcome_with_epoch(
    target: &mut StoredBackupTarget,
    res: &Result<ExportResultView, DomainError>,
    epoch_secs: i64,
) {
    let now = Local::now();
    let human_ts = sanitize_ui_copy(&format!(
        "{} · {}",
        format_date_human(now.date_naive()),
        now.format("%H:%M:%S")
    ));
    match res {
        Ok(_) => {
            target.last_backup_at = Some(human_ts);
            target.last_backup_epoch_secs = Some(epoch_secs);
            target.backup_count = target.backup_count.saturating_add(1);
            target.last_error = None;
        }
        Err(err) => {
            target.last_error = Some(sanitize_ui_copy(&err.to_string()));
        }
    }
}
