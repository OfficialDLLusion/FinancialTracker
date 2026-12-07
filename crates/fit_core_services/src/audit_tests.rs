// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Regression tests for the findings of the FiT 1.0 audit (crash safety, restorable backups,
//! history that is never rewritten, input limits).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDate;
use fit_domain::entities::{BillingCadence, CalendarDate, CategoryScope, PaymentStatus};
use fit_domain::error::DomainError;
use fit_domain::payday::{BillingCycle, PaydayAnchor};
use uuid::Uuid;

use crate::crypto::MockDpapiPort;
use crate::guard::MemoryGuardLogPort;
use crate::{FiTService, UpsertCategoryInput, UpsertExpenseInput, UpsertSubscriptionInput};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("fit_audit_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn new_service(dir: &TestDir, today: NaiveDate) -> FiTService {
    let svc = FiTService::new(
        dir.0.clone(),
        false,
        Arc::new(MockDpapiPort),
        Arc::new(MemoryGuardLogPort::default()),
    );
    svc.set_today_for_test(Some(today));
    svc
}

fn sub_input(id: Option<String>, amount: &str, active: bool) -> UpsertSubscriptionInput {
    UpsertSubscriptionInput {
        id,
        title: "Gym".into(),
        amount_raw: amount.into(),
        cadence: Some(BillingCadence::Monthly),
        billing_day: 20,
        billing_month: None,
        category_id: "cat_sub_fitness".into(),
        active,
    }
}

#[test]
fn manifest_save_is_atomic_mirror_recovers_and_decoy_profile_always_exists() {
    let dir = TestDir::new();
    let svc = new_service(&dir, NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());

    // Leftovers of an interrupted setup (database without manifest) must not block setup.
    fs::write(dir.0.join("vault.db"), b"stale bytes from a crashed setup").unwrap();
    svc.initialize_primary_vault("135790", 200_000, 1, "EUR").unwrap();

    // The secondary database exists although no Secondary PIN is configured.
    assert!(dir.0.join("vault_ext.db").exists());
    assert!(dir.0.join("vault_manifest.mirror.json").exists());
    let leftovers = fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(leftovers, 0);

    // Saving over an existing manifest works (no delete before rename).
    svc.change_primary_pin("135790", "246802").unwrap();
    svc.lock_vault().unwrap();
    assert_eq!(svc.unlock_vault("135790").unwrap_err(), DomainError::InvalidPin);
    svc.unlock_vault("246802").unwrap();
    svc.lock_vault().unwrap();

    // Losing the main manifest falls back to the mirror copy.
    fs::remove_file(dir.0.join("vault_manifest.json")).unwrap();
    assert!(svc.get_vault_bootstrap_state().unwrap().initialized);
    svc.unlock_vault("246802").unwrap();

    // Configuring and removing a Secondary PIN keeps a decoy file in place.
    svc.configure_secondary_pin("246802", "111222").unwrap();
    assert!(!dir.0.join("vault_ext_staging.db").exists());
    svc.lock_vault().unwrap();
    let secondary = svc.unlock_vault("111222").unwrap();
    assert_eq!(secondary.salary_schedule.base_net_salary_cents, 245_000);
    svc.lock_vault().unwrap();
    svc.unlock_vault("246802").unwrap();
    svc.remove_secondary_pin("246802").unwrap();
    assert!(dir.0.join("vault_ext.db").exists());
}

#[test]
fn backup_restores_on_a_fresh_pc_with_backup_password_and_new_pin() {
    let source = TestDir::new();
    let target = TestDir::new();
    let backups = TestDir::new();
    let today = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();

    let svc = new_service(&source, today);
    svc.initialize_primary_vault("11111111", 250_000, 1, "EUR").unwrap();
    svc.upsert_single_expense(
        UpsertExpenseInput {
            id: None,
            title: "Restored Groceries".into(),
            amount_raw: "12,34".into(),
            occurred_on: None,
            occurred_date: Some(CalendarDate {
                year: 2026,
                month: 11,
                day: 10,
            }),
            category_id: "cat_exp_groceries".into(),
            payment_status: Some(PaymentStatus::Paid),
        },
        0,
    )
    .unwrap();
    let bkp = svc
        .export_encrypted_backup(&backups.0, "long backup password")
        .unwrap();
    let bkp_path = PathBuf::from(&bkp.file_path);

    // A brand new vault folder (new PC) restores with only the backup password.
    let fresh = new_service(&target, today);
    assert!(!fresh.get_vault_bootstrap_state().unwrap().initialized);
    assert!(fresh
        .restore_encrypted_backup(&bkp_path, "wrong password!!", "22222222")
        .is_err());
    let restored = fresh
        .restore_encrypted_backup(&bkp_path, "long backup password", "22222222")
        .unwrap();
    assert_eq!(restored.expenses.len(), 1);
    assert_eq!(restored.expenses[0].title, "Restored Groceries");
    assert_eq!(restored.salary_schedule.base_net_salary_cents, 250_000);
    assert!(target.0.join("vault_ext.db").exists());

    fresh.lock_vault().unwrap();
    assert_eq!(fresh.unlock_vault("11111111").unwrap_err(), DomainError::InvalidPin);
    fresh.unlock_vault("22222222").unwrap();

    // Restoring over an existing vault keeps a copy of the previous files.
    let again = fresh
        .restore_encrypted_backup(&bkp_path, "long backup password", "33333333")
        .unwrap();
    assert_eq!(again.expenses.len(), 1);
    let kept = fs::read_dir(&target.0)
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().starts_with("previous_"));
    assert!(kept);
}

#[test]
fn subscription_price_pause_and_delete_never_rewrite_past_cycles() {
    let dir = TestDir::new();
    let oct_20 = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();
    let svc = new_service(&dir, oct_20);
    svc.initialize_primary_vault("24682468", 300_000, 15, "EUR").unwrap();

    let created = svc.upsert_subscription(sub_input(None, "20,00", true), 0).unwrap();
    let id = created.subscriptions[0].id.clone();
    let anchor = PaydayAnchor::new(15).unwrap();
    let cycle = |o: i32| BillingCycle::cycle_at_offset(anchor, oct_20, o);
    let carry_after_c1 = svc
        .calculate_cycle_rollover(cycle(1))
        .unwrap()
        .available_for_next_cycle_cents;
    assert_eq!(carry_after_c1, 2 * 300_000 - 2 * 2_000);

    // Price change while viewing cycle +2.
    let c2 = svc
        .upsert_subscription(sub_input(Some(id.clone()), "30,00", true), 2)
        .unwrap();
    assert_eq!(c2.rollover_strip.subscriptions_total_cents, 3_000);
    assert_eq!(
        svc.calculate_cycle_rollover(cycle(0)).unwrap().subscriptions_total_cents,
        2_000
    );
    assert_eq!(
        svc.calculate_cycle_rollover(cycle(1))
            .unwrap()
            .available_for_next_cycle_cents,
        carry_after_c1
    );

    // Pause from cycle +3: cycle +2 is still charged.
    let c3 = svc
        .upsert_subscription(sub_input(Some(id.clone()), "30,00", false), 3)
        .unwrap();
    assert_eq!(c3.rollover_strip.subscriptions_total_cents, 0);
    assert_eq!(
        svc.calculate_cycle_rollover(cycle(2)).unwrap().subscriptions_total_cents,
        3_000
    );

    // Delete from cycle +4: cycles up to +3 still list it.
    let c4 = svc.delete_subscription(&id, 4).unwrap();
    assert!(c4.subscriptions.is_empty());
    assert_eq!(svc.build_dashboard_bootstrap(3).unwrap().subscriptions.len(), 1);
    assert_eq!(
        svc.build_dashboard_bootstrap(0).unwrap().subscriptions[0].cycle_charge_cents,
        2_000
    );
}

#[test]
fn yearly_subscription_with_billing_month_charges_once() {
    let dir = TestDir::new();
    let svc = new_service(&dir, NaiveDate::from_ymd_opt(2026, 10, 20).unwrap());
    svc.initialize_primary_vault("24682468", 300_000, 15, "EUR").unwrap();
    let mut input = sub_input(None, "120,00", true);
    input.cadence = Some(BillingCadence::Yearly);
    input.billing_month = Some(12);
    input.billing_day = 1;
    let c0 = svc.upsert_subscription(input, 0).unwrap();
    // Cycle 0 is Oct 15 to Nov 14: not billed.
    assert!(!c0.subscriptions[0].charged_in_cycle);
    assert!(!c0.subscriptions[0].is_due);
    assert_eq!(c0.rollover_strip.subscriptions_total_cents, 0);
    // Cycle +1 is Nov 15 to Dec 14: Dec 1 is billed with the full amount.
    let c1 = svc.build_dashboard_bootstrap(1).unwrap();
    assert!(c1.subscriptions[0].charged_in_cycle);
    assert_eq!(c1.rollover_strip.subscriptions_total_cents, 12_000);
}

#[test]
fn input_limits_scope_guard_opening_balance_and_csv_injection() {
    let dir = TestDir::new();
    let out = TestDir::new();
    let svc = new_service(&dir, NaiveDate::from_ymd_opt(2026, 11, 20).unwrap());
    svc.initialize_primary_vault("43214321", 100_000, 1, "EUR").unwrap();

    assert_eq!(
        svc.build_dashboard_bootstrap(100_000).unwrap_err(),
        DomainError::CycleOutOfRange
    );
    assert_eq!(
        svc.build_dashboard_bootstrap(i32::MIN).unwrap_err(),
        DomainError::CycleOutOfRange
    );
    assert_eq!(
        svc.initialize_primary_vault("43214321", 1, 1, "EUR").unwrap_err(),
        DomainError::VaultAlreadyInitialized
    );
    assert_eq!(
        svc.record_salary_and_payday(1, 1, Some("TOO LONG CODE".into()), 0)
            .unwrap_err(),
        DomainError::InvalidCurrency
    );

    let moved = svc.upsert_category(
        UpsertCategoryInput {
            id: Some("cat_exp_groceries".into()),
            title: "Groceries".into(),
            color_token: "emerald".into(),
            scope: CategoryScope::Debts,
        },
        0,
    );
    assert!(matches!(moved, Err(DomainError::CategoryInUse(_))));

    let with_balance = svc.set_opening_balance(50_000, 0).unwrap();
    assert_eq!(with_balance.rollover_strip.previous_carryover_cents, 50_000);
    assert_eq!(with_balance.settings.opening_balance_cents, 50_000);

    svc.upsert_single_expense(
        UpsertExpenseInput {
            id: None,
            title: "=HYPERLINK(1)".into(),
            amount_raw: "1,00".into(),
            occurred_on: Some("2026/11/20".into()),
            occurred_date: None,
            category_id: "cat_exp_groceries".into(),
            payment_status: None,
        },
        0,
    )
    .unwrap();
    let csv_path = out.0.join("cycle.csv");
    svc.export_cycle_csv(&csv_path, 0).unwrap();
    let csv = fs::read_to_string(&csv_path).unwrap();
    assert!(csv.contains("'=HYPERLINK(1)"));
    assert!(!csv.contains(";=HYPERLINK"));

    // Expenses dated centuries away are rejected instead of slowing every rollover.
    let far = svc.upsert_single_expense(
        UpsertExpenseInput {
            id: None,
            title: "Typo".into(),
            amount_raw: "1,00".into(),
            occurred_on: Some("0002/01/01".into()),
            occurred_date: None,
            category_id: "cat_exp_groceries".into(),
            payment_status: None,
        },
        0,
    );
    assert_eq!(far.unwrap_err(), DomainError::CycleOutOfRange);

    // The first failed unlock attempts are never delayed.
    svc.lock_vault().unwrap();
    for _ in 0..3 {
        assert_eq!(svc.unlock_vault("00000000").unwrap_err(), DomainError::InvalidPin);
    }
    svc.unlock_vault("43214321").unwrap();
}

#[test]
fn income_counts_only_from_vault_start_month_and_allows_unknown_zero_initial_income() {
    let dir = TestDir::new();
    let dec_10 = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
    let svc = new_service(&dir, dec_10);

    // User starts app on Dec 10, 2026 (payday 1 -> December cycle) and does not know income yet (0,00).
    let init = svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    assert_eq!(init.rollover_strip.salary_cents, 0);
    assert!(!init.cycle_header.is_before_vault_start);

    // User later sets income to 2.800,00 EUR in the start cycle (offset 0).
    let updated = svc.record_salary_and_payday(280_000, 1, None, 0).unwrap();
    assert_eq!(updated.rollover_strip.salary_cents, 280_000);

    // Navigating backward before the start month (Nov 2026 = offset -1, Oct 2026 = offset -2):
    // Income MUST be 0 (never retroactive!).
    let prev_1 = svc.build_dashboard_bootstrap(-1).unwrap();
    assert!(prev_1.cycle_header.is_before_vault_start);
    assert_eq!(prev_1.rollover_strip.salary_cents, 0);
    assert_eq!(prev_1.rollover_strip.available_for_next_cycle_cents, 0);

    let prev_2 = svc.build_dashboard_bootstrap(-2).unwrap();
    assert!(prev_2.cycle_header.is_before_vault_start);
    assert_eq!(prev_2.rollover_strip.salary_cents, 0);

    // Adding an old expense in Nov 2026 must NOT trigger phantom 2.800 EUR Nov salary into Dec!
    let after_old_exp = svc
        .upsert_single_expense(
            UpsertExpenseInput {
                id: None,
                title: "Old Receipt".into(),
                amount_raw: "50,00".into(),
                occurred_on: Some("2026/11/15".into()),
                occurred_date: None,
                category_id: "cat_exp_groceries".into(),
                payment_status: Some(PaymentStatus::Paid),
            },
            0,
        )
        .unwrap();
    // Nov had 0 salary and 50 EUR expense -> carryover -5.000 cents -> Dec has 280.000 - 5.000 = 275.000 cents!
    assert_eq!(after_old_exp.rollover_strip.previous_carryover_cents, -5_000);
    assert_eq!(
        after_old_exp.rollover_strip.available_for_next_cycle_cents,
        275_000
    );
}

#[test]
fn multi_folder_backups_auto_triggers_quick_pin_restore_auto_category_delete_and_reset() {
    use crate::dto::{BackupTriggerKind, UpsertBackupTargetInput};

    let vault_dir = TestDir::new();
    let folder_onchange = TestDir::new();
    let folder_interval = TestDir::new();
    let restore_dir = TestDir::new();
    let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();

    // Put a personal non-backup file into folder_onchange to ensure reset never deletes user files.
    fs::write(folder_onchange.0.join("personal_notes.txt"), b"keep me").unwrap();

    let svc = new_service(&vault_dir, today);
    svc.initialize_primary_vault("56785678", 250_000, 1, "EUR").unwrap();

    // Screen capture preference persists on disk.
    assert!(!svc.is_screen_capture_allowed());
    svc.set_allow_screen_capture(true).unwrap();
    assert!(svc.is_screen_capture_allowed());

    // Configure Folder 1: OnChange quick backup (no extra password).
    let dash = svc
        .upsert_backup_target(
            UpsertBackupTargetInput {
                id: None,
                label: Some("Instant USB".into()),
                folder_path: folder_onchange.0.to_string_lossy().to_string(),
                trigger_kind: BackupTriggerKind::OnChange,
                interval_minutes: 5,
                enabled: true,
                backup_password: None,
                clear_password: false,
            },
            0,
        )
        .unwrap();
    assert_eq!(dash.settings.backup_targets.len(), 1);
    assert!(!dash.settings.backup_targets[0].password_protected);

    // Configure Folder 2: IntervalMinutes (every 10 min) with portable backup password.
    let dash = svc
        .upsert_backup_target(
            UpsertBackupTargetInput {
                id: None,
                label: Some("Portable Cloud".into()),
                folder_path: folder_interval.0.to_string_lossy().to_string(),
                trigger_kind: BackupTriggerKind::IntervalMinutes,
                interval_minutes: 10,
                enabled: true,
                backup_password: Some("super secret backup pw".into()),
                clear_password: false,
            },
            0,
        )
        .unwrap();
    assert_eq!(dash.settings.backup_targets.len(), 2);
    assert!(dash.settings.backup_targets[1].password_protected);

    // Run OnChange backups twice rapidly -> unlimited distinct .fitbackup snapshots created!
    assert_eq!(svc.run_onchange_backups().unwrap(), 1);
    assert_eq!(svc.run_onchange_backups().unwrap(), 1);
    let onchange_files: Vec<PathBuf> = fs::read_dir(&folder_onchange.0)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("fitbackup"))
        .collect();
    assert_eq!(onchange_files.len(), 2);

    // Inspect & restore a quick backup (FITBKP04) with the vault PIN.
    let info = svc.inspect_backup(&onchange_files[0]);
    assert!(info.valid);
    assert_eq!(info.format_version, 4);
    assert!(info.requires_password);

    let restored_svc = new_service(&restore_dir, today);
    let restored_dash = restored_svc
        .restore_encrypted_backup(&onchange_files[0], "56785678", "99999999")
        .unwrap();
    assert_eq!(restored_dash.salary_schedule.base_net_salary_cents, 250_000);

    // Interval scheduler only runs when >= 10 minutes have elapsed.
    assert_eq!(svc.run_due_interval_backups_at(1_000_000).unwrap(), 1);
    assert_eq!(svc.run_due_interval_backups_at(1_000_300).unwrap(), 0); // +5 min: not due yet
    assert_eq!(svc.run_due_interval_backups_at(1_000_600).unwrap(), 1); // +10 min: due!

    // Auto-reassign category deletion works even for Debt categories or last category in scope.
    let debt_cats: Vec<String> = restored_dash
        .categories
        .iter()
        .filter(|c| c.scope == CategoryScope::Debts)
        .map(|c| c.id.clone())
        .collect();
    assert!(!debt_cats.is_empty());
    restored_svc
        .upsert_debt_obligation(
            crate::UpsertDebtInput {
                id: None,
                creditor_name: "Test Creditor".into(),
                iban_raw: None,
                category_id: debt_cats[0].clone(),
                total_principal_raw: "500,00".into(),
                monthly_installment_raw: "50,00".into(),
                initial_paid_raw: Some("0,00".into()),
                active: true,
            },
            0,
        )
        .unwrap();
    for cid in &debt_cats {
        restored_svc
            .delete_category(cid, Some("__auto__".into()), 0)
            .unwrap();
    }
    let after_del = restored_svc.build_dashboard_bootstrap(0).unwrap();
    assert_eq!(after_del.debts.len(), 1);

    // Delete Local Files Mode 1: vault only (`delete_backups = false`) keeps .fitbackup files.
    let res_keep = restored_svc
        .delete_local_files_and_reset("99999999", false)
        .unwrap();
    assert!(res_keep.deleted_vault_entries > 0);
    assert_eq!(res_keep.deleted_backup_files, 0);
    assert!(!restored_svc.get_vault_bootstrap_state().unwrap().initialized);

    // Delete Local Files Mode 2: vault + all backups (`delete_backups = true`) deletes all .fitbackup files
    // across both configured folders while preserving `personal_notes.txt`!
    let res_all = svc.delete_local_files_and_reset("56785678", true).unwrap();
    assert!(res_all.deleted_vault_entries > 0);
    assert_eq!(res_all.deleted_backup_files, 4); // 2 in folder_onchange + 2 in folder_interval
    assert!(!svc.get_vault_bootstrap_state().unwrap().initialized);
    assert!(folder_onchange.0.join("personal_notes.txt").exists());
}
