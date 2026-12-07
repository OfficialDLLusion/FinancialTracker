// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

pub mod contracts;
pub mod crypto;
pub mod dto;
pub mod export;
pub mod guard;
pub mod path_guard;
pub mod service;

#[cfg(test)]
mod audit_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod critical_tests;

pub use crypto::{DpapiKeyPort, KeySlot, VaultManifest, VaultMode};
pub use dto::{
    BackupFileInspection, BackupTargetView, BackupTriggerKind, CategoryView, CycleHeaderView,
    CycleProgressView, DashboardBootstrapPayload, DebtModuleStateView, DebtObligationView,
    DeleteLocalFilesResult, ExportResultView, GuardNoticeView, IbanValidationView, ItemKind,
    PriorCyclePreviewView, RankEntityKind, RenameEntityKind, RolloverStripView, SalaryScheduleView,
    SecurityBadgesView, SingleExpenseView, SubscriptionView, UpsertBackupTargetInput,
    UpsertCategoryInput, UpsertDebtInput, UpsertExpenseInput, UpsertSubscriptionInput,
    VaultBootstrapState, VaultSettingsView,
};
pub use export::{
    decrypt_backup_auto, decrypt_encrypted_backup, export_cycle_csv, export_encrypted_backup,
    export_quick_pin_backup, inspect_backup_file, BackupContents,
};
pub use fit_domain::entities::{BillingCadence, CalendarDate};
pub use guard::{GuardIncident, GuardLogPort};
pub use service::FiTService;

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;

    use chrono::NaiveDate;
    use fit_domain::copy::contains_forbidden_dash;
    use fit_domain::entities::{BillingCadence, CalendarDate, CategoryScope, PaymentStatus};
    use fit_domain::error::DomainError;
    use fit_domain::payday::{BillingCycle, PaydayAnchor};
    use uuid::Uuid;

    use crate::crypto::MockDpapiPort;
    use crate::guard::MemoryGuardLogPort;
    use crate::{
        decrypt_encrypted_backup, FiTService, GuardIncident, ItemKind, RankEntityKind,
        RenameEntityKind, UpsertCategoryInput, UpsertDebtInput, UpsertExpenseInput,
        UpsertSubscriptionInput,
    };

    struct TestVaultDir(PathBuf);

    impl TestVaultDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("fit_svc_{}", Uuid::new_v4().simple()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TestVaultDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn assert_payload_zero_hyphens(payload: &crate::DashboardBootstrapPayload) {
        let check = |label: &str, s: &str| {
            assert!(
                !contains_forbidden_dash(s),
                "Forbidden dash found in {label}: {s}"
            );
        };
        check("cycle_header.label", &payload.cycle_header.label);
        check("cycle_header.short_range", &payload.cycle_header.short_range);
        check("cycle_header.start_date_human", &payload.cycle_header.start_date_human);
        check("cycle_header.end_date_human", &payload.cycle_header.end_date_human);
        check(
            "rollover_strip.previous_carryover_formatted",
            &payload.rollover_strip.previous_carryover_formatted,
        );
        check(
            "rollover_strip.salary_formatted",
            &payload.rollover_strip.salary_formatted,
        );
        check(
            "rollover_strip.salary_subtitle",
            &payload.rollover_strip.salary_subtitle,
        );
        check(
            "rollover_strip.total_committed_formatted",
            &payload.rollover_strip.total_committed_formatted,
        );
        check(
            "rollover_strip.settled_summary",
            &payload.rollover_strip.settled_summary,
        );
        check(
            "rollover_strip.available_for_next_cycle_formatted",
            &payload.rollover_strip.available_for_next_cycle_formatted,
        );
        if let Some(ref prior) = payload.prior_cycle_preview {
            check("prior.label", &prior.label);
            check("prior.committed_formatted", &prior.committed_formatted);
            check("prior.carryover_out_formatted", &prior.carryover_out_formatted);
        }
        check("cycle_progress.summary_label", &payload.cycle_progress.summary_label);
        for cat in &payload.categories {
            check("category.title", &cat.title);
            check("category.subtotal_formatted", &cat.subtotal_formatted);
        }
        for sub in &payload.subscriptions {
            check("sub.title", &sub.title);
            check("sub.amount_formatted", &sub.amount_formatted);
            check("sub.cadence_label", &sub.cadence_label);
            check(
                "sub.monthly_equivalent_formatted",
                &sub.monthly_equivalent_formatted,
            );
            check("sub.billing_day_label", &sub.billing_day_label);
            check("sub.occurrence_date_human", &sub.occurrence_date_human);
            check("sub.status_label", &sub.status_label);
        }
        for exp in &payload.expenses {
            check("exp.title", &exp.title);
            check("exp.amount_formatted", &exp.amount_formatted);
            check("exp.occurred_on", &exp.occurred_on);
            check("exp.occurred_on_human", &exp.occurred_on_human);
        }
        for debt in &payload.debts {
            check("debt.creditor_name", &debt.creditor_name);
            if let Some(ref m) = debt.iban_masked {
                check("debt.iban_masked", m);
            }
            check("debt.remaining_balance_formatted", &debt.remaining_balance_formatted);
        }
        if let Some(ref g) = payload.guard_notice {
            check("guard.banner_message", &g.banner_message);
            check("guard.latest_process_name", &g.latest_process_name);
            check("guard.latest_timestamp_human", &g.latest_timestamp_human);
        }
        check("badges.offline_label", &payload.security_badges.offline_label);
        check("badges.capture_shield_label", &payload.security_badges.capture_shield_label);
        check("badges.ntfs_label", &payload.security_badges.ntfs_label);
        check("badges.sqlcipher_label", &payload.security_badges.sqlcipher_label);
        check("badges.zero_network_label", &payload.security_badges.zero_network_label);
    }

    #[test]
    fn argon2_primary_and_secondary_profile_isolation_and_manifest_symmetry() {
        let dir = TestVaultDir::new();
        let guard_port = Arc::new(MemoryGuardLogPort::with_incidents(vec![GuardIncident {
            id: "inc1".into(),
            timestamp_human: "Nov 26, 2026 14:05".into(),
            process_name: "scanner-agent.exe".into(),
            file_touched: "statement_cache.json".into(),
            dismissed: false,
        }]));
        let dpapi = Arc::new(MockDpapiPort);
        let svc = FiTService::new(dir.0.clone(), false, dpapi, guard_port);
        svc.set_today_for_test(Some(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()));

        let state_before = svc.get_vault_bootstrap_state().unwrap();
        assert!(!state_before.initialized);
        assert!(!state_before.unlocked);

        let init_payload = svc
            .initialize_primary_vault("123456", 450_000, 15, "EUR")
            .unwrap();
        assert_eq!(init_payload.salary_schedule.base_net_salary_cents, 450_000);
        // Primary mode surfaces unacknowledged guard notice with sanitized process name.
        assert!(init_payload.guard_notice.is_some());
        assert_eq!(
            init_payload
                .guard_notice
                .as_ref()
                .unwrap()
                .banner_message,
            "Local Guard Notice · External file access detected on local cache by scanner agent.exe · Session was locked automatically."
        );
        assert_payload_zero_hyphens(&init_payload);

        // Inspect manifest on disk BEFORE secondary PIN is configured: no plaintext flag, identical slot lengths.
        let manifest_raw = fs::read_to_string(dir.0.join("vault_manifest.json")).unwrap();
        assert!(!manifest_raw.contains("secondary_configured"));
        let manifest: crate::VaultManifest = serde_json::from_str(&manifest_raw).unwrap();
        assert_eq!(
            manifest.primary_slot.salt_b64.len(),
            manifest.secondary_slot.salt_b64.len()
        );
        assert_eq!(
            manifest.primary_slot.nonce_b64.len(),
            manifest.secondary_slot.nonce_b64.len()
        );
        assert_eq!(
            manifest.primary_slot.wrapped_dek_b64.len(),
            manifest.secondary_slot.wrapped_dek_b64.len()
        );

        // Wrong PIN fails cleanly.
        svc.lock_vault().unwrap();
        assert!(!svc.get_vault_bootstrap_state().unwrap().unlocked);
        assert_eq!(svc.unlock_vault("999999").unwrap_err(), DomainError::InvalidPin);

        // Unlock primary, configure secondary profile PIN, then lock.
        svc.unlock_vault("123456").unwrap();
        svc.configure_secondary_pin("123456", "654321").unwrap();
        svc.lock_vault().unwrap();

        // Unlock with Secondary PIN: sees separate workspace data, NO guard notice, empty guard log,
        // and cannot configure or remove secondary profile PIN.
        let secondary_payload = svc.unlock_vault("654321").unwrap();
        assert_eq!(secondary_payload.salary_schedule.base_net_salary_cents, 245_000);
        assert_eq!(secondary_payload.subscriptions.len(), 3);
        assert_eq!(secondary_payload.expenses.len(), 4);
        assert!(secondary_payload.guard_notice.is_none());
        assert!(svc.get_guard_log().unwrap().is_empty());
        assert_eq!(
            svc.configure_secondary_pin("123456", "111111").unwrap_err(),
            DomainError::InvalidPin
        );
        assert_eq!(
            svc.remove_secondary_pin("123456").unwrap_err(),
            DomainError::InvalidPin
        );
        assert_payload_zero_hyphens(&secondary_payload);

        // Switch back to Primary and verify Primary data + guard notice intact, and removal works.
        svc.lock_vault().unwrap();
        let primary_payload = svc.unlock_vault("123456").unwrap();
        assert_eq!(primary_payload.salary_schedule.base_net_salary_cents, 450_000);
        assert!(primary_payload.guard_notice.is_some());
        assert_eq!(svc.get_guard_log().unwrap().len(), 1);

        let after_dismiss = svc.dismiss_guard_notice(0).unwrap();
        assert!(after_dismiss.guard_notice.is_none());

        svc.remove_secondary_pin("123456").unwrap();
        svc.lock_vault().unwrap();
        assert_eq!(svc.unlock_vault("654321").unwrap_err(), DomainError::InvalidPin);
    }

    #[test]
    fn three_cycle_rollover_arithmetic_and_checkpoint_invalidation() {
        let dir = TestVaultDir::new();
        let svc = FiTService::new(
            dir.0.clone(),
            true,
            Arc::new(MockDpapiPort),
            Arc::new(MemoryGuardLogPort::default()),
        );
        // Payday day 15; today is Oct 20, 2026 -> Cycle 0 is Oct 15 to Nov 14 (NOVEMBER CYCLE).
        let oct_20 = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();
        svc.set_today_for_test(Some(oct_20));

        svc.initialize_primary_vault("24682468", 300_000, 15, "EUR")
            .unwrap();

        // Add recurring subscription (20.00 EUR) in Cycle 0.
        svc.upsert_subscription(
            UpsertSubscriptionInput {
                id: None,
                title: "Music Stream".into(),
                amount_raw: "20.00".into(),
                cadence: None,
                billing_day: 20,
                billing_month: None,
                category_id: "cat_sub_streaming".into(),
                active: true,
            },
            0,
        )
        .unwrap();

        // Add single expense (50.00 EUR) in Cycle 0.
        let c0_payload = svc
            .upsert_single_expense(
                UpsertExpenseInput {
                    id: None,
                    title: "Groceries".into(),
                    amount_raw: "50.00".into(),
                    occurred_on: Some("2026/10/22".into()),
                    occurred_date: None,
                    category_id: "cat_exp_groceries".into(),
                    payment_status: Some(PaymentStatus::Paid),
                },
                0,
            )
            .unwrap();
        // Cycle 0: 0 + 300,000 - (2,000 + 5,000) = 293,000 cents.
        assert_eq!(c0_payload.rollover_strip.previous_carryover_cents, 0);
        assert_eq!(c0_payload.rollover_strip.total_committed_cents, 7_000);
        assert_eq!(
            c0_payload.rollover_strip.available_for_next_cycle_cents,
            293_000
        );

        // Add single expense (30.00 EUR) in Cycle +1 (Nov 15 to Dec 14).
        let c1_payload = svc
            .upsert_single_expense(
                UpsertExpenseInput {
                    id: None,
                    title: "Winter Coat".into(),
                    amount_raw: "30.00".into(),
                    occurred_on: Some("2026/11/20".into()),
                    occurred_date: None,
                    category_id: "cat_exp_household".into(),
                    payment_status: Some(PaymentStatus::Open),
                },
                1,
            )
            .unwrap();
        // Cycle 1: 293,000 + 300,000 - (2,000 + 3,000) = 588,000 cents.
        assert_eq!(c1_payload.rollover_strip.previous_carryover_cents, 293_000);
        assert_eq!(c1_payload.rollover_strip.total_committed_cents, 5_000);
        assert_eq!(
            c1_payload.rollover_strip.available_for_next_cycle_cents,
            588_000
        );
        assert!(c1_payload.prior_cycle_preview.is_some());

        // Add single expense (10.00 EUR) in Cycle +2 (Dec 15 to Jan 14).
        let c2_payload = svc
            .upsert_single_expense(
                UpsertExpenseInput {
                    id: None,
                    title: "Train Ticket".into(),
                    amount_raw: "10.00".into(),
                    occurred_on: Some("2026/12/18".into()),
                    occurred_date: None,
                    category_id: "cat_exp_transport".into(),
                    payment_status: Some(PaymentStatus::Open),
                },
                2,
            )
            .unwrap();
        // Cycle 2: 588,000 + 300,000 - (2,000 + 1,000) = 885,000 cents.
        assert_eq!(c2_payload.rollover_strip.previous_carryover_cents, 588_000);
        assert_eq!(c2_payload.rollover_strip.total_committed_cents, 3_000);
        assert_eq!(
            c2_payload.rollover_strip.available_for_next_cycle_cents,
            885_000
        );

        // Historical edit in Cycle 0: add another 10.00 EUR expense in Cycle 0.
        // Must invalidate checkpoints >= Cycle 0 and recompute Cycle 2 accurately!
        svc.upsert_single_expense(
            UpsertExpenseInput {
                id: None,
                title: "Coffee Beans".into(),
                amount_raw: "10.00".into(),
                occurred_on: Some("2026/10/25".into()),
                occurred_date: None,
                category_id: "cat_exp_dining".into(),
                payment_status: Some(PaymentStatus::Paid),
            },
            0,
        )
        .unwrap();

        let anchor = PaydayAnchor::new(15).unwrap();
        let c2 = BillingCycle::cycle_at_offset(anchor, oct_20, 2);
        let c2_snap = svc.calculate_cycle_rollover(c2).unwrap();
        assert_eq!(c2_snap.previous_carryover_cents, 587_000);
        assert_eq!(c2_snap.available_for_next_cycle_cents, 884_000);

        // Salary update made while viewing Cycle 2 applies from Cycle 2 onward only:
        // Cycles 0 and 1 keep 300,000, Cycle 2 gets +10,000 -> 894,000 cents.
        let updated = svc
            .record_salary_and_payday(310_000, 15, None, 2)
            .unwrap();
        assert_eq!(
            updated.rollover_strip.available_for_next_cycle_cents,
            894_000
        );
        let c1 = BillingCycle::cycle_at_offset(anchor, oct_20, 1);
        assert_eq!(svc.calculate_cycle_rollover(c1).unwrap().salary_cents, 300_000);
        assert_eq!(
            svc.calculate_cycle_rollover(BillingCycle::cycle_at_offset(anchor, oct_20, 3))
                .unwrap()
                .salary_cents,
            310_000
        );
    }

    #[test]
    fn inline_rename_cross_category_rank_move_and_debt_iban_validation() {
        let dir = TestVaultDir::new();
        let svc = FiTService::new(
            dir.0.clone(),
            false,
            Arc::new(MockDpapiPort),
            Arc::new(MemoryGuardLogPort::default()),
        );
        svc.set_today_for_test(Some(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()));
        svc.initialize_primary_vault("11221122", 400_000, 1, "EUR")
            .unwrap();

        // Create a custom subscription category + two subscriptions and move one across categories.
        let after_cat = svc
            .upsert_category(
                UpsertCategoryInput {
                    id: None,
                    title: "Cloud Tools".into(),
                    color_token: "indigo".into(),
                    scope: CategoryScope::Subscriptions,
                },
                0,
            )
            .unwrap();
        let cloud_cat = after_cat
            .categories
            .iter()
            .find(|c| c.title == "Cloud Tools")
            .unwrap()
            .clone();

        let after_sub = svc
            .upsert_subscription(
                UpsertSubscriptionInput {
                    id: None,
                    title: "Old Video App".into(),
                    amount_raw: "14.99".into(),
                    cadence: None,
                    billing_day: 3,
                    billing_month: None,
                    category_id: "cat_sub_streaming".into(),
                    active: true,
                },
                0,
            )
            .unwrap();
        let sub_id = after_sub.subscriptions[0].id.clone();

        let renamed = svc
            .rename_entity_inline(RenameEntityKind::Subscription, &sub_id, "Vault Sync Pro", 0)
            .unwrap();
        assert_eq!(renamed.subscriptions[0].title, "Vault Sync Pro");

        let moved = svc
            .move_item_rank(
                RankEntityKind::Subscription,
                &sub_id,
                Some(cloud_cat.id.clone()),
                None,
                None,
                0,
            )
            .unwrap();
        assert_eq!(moved.subscriptions[0].category_id, cloud_cat.id);

        // IBAN live validation (valid and invalid).
        let iban_ok = svc.validate_iban_live("de89 3704 0044 0532 0130 00");
        assert!(iban_ok.valid);
        assert_eq!(iban_ok.formatted_chunks, "DE89 3704 0044 0532 0130 00");
        assert_eq!(iban_ok.masked_display, "DE89 •••• •••• 3000");

        let iban_bad = svc.validate_iban_live("DE89 3704 0044 0532 0130 01");
        assert!(!iban_bad.valid);

        // Enable debt module, upsert debt with valid IBAN, toggle paid, verify remaining balance drops.
        svc.configure_debt_module(true, true, 0).unwrap();
        let with_debt = svc
            .upsert_debt_obligation(
                UpsertDebtInput {
                    id: None,
                    creditor_name: "Nord Bank".into(),
                    iban_raw: Some("DE89370400440532013000".into()),
                    category_id: "cat_debt_bank_loan".into(),
                    total_principal_raw: "1000.00".into(),
                    monthly_installment_raw: "150.00".into(),
                    initial_paid_raw: Some("100.00".into()),
                    active: true,
                },
                0,
            )
            .unwrap();
        assert_eq!(with_debt.debts.len(), 1);
        assert_eq!(with_debt.debts[0].remaining_balance_cents, 90_000);
        let debt_id = with_debt.debts[0].id.clone();

        let cycle_index = with_debt.cycle_header.cycle_index;
        let paid_debt = svc
            .toggle_item_paid_status(ItemKind::Debt, &debt_id, cycle_index, 0)
            .unwrap();
        assert_eq!(paid_debt.debts[0].payment_status, PaymentStatus::Paid);
        assert_eq!(paid_debt.debts[0].remaining_balance_cents, 75_000);
        assert_eq!(
            svc.get_debt_iban_secret(&debt_id).unwrap().as_str(),
            "DE89370400440532013000"
        );
    }

    #[test]
    fn csv_export_zero_hyphen_and_fitbackup_roundtrip() {
        let dir = TestVaultDir::new();
        let backup_dir = TestVaultDir::new();
        let svc = FiTService::new(
            dir.0.clone(),
            false,
            Arc::new(MockDpapiPort),
            Arc::new(MemoryGuardLogPort::default()),
        );
        svc.set_today_for_test(Some(NaiveDate::from_ymd_opt(2026, 11, 14).unwrap()));
        svc.initialize_primary_vault("98769876", 350_000, 15, "EUR")
            .unwrap();

        svc.upsert_subscription(
            UpsertSubscriptionInput {
                id: None,
                title: "Music Stream - Family".into(),
                amount_raw: "19.99".into(),
                cadence: Some(BillingCadence::Monthly),
                billing_day: 5,
                billing_month: None,
                category_id: "cat_sub_streaming".into(),
                active: true,
            },
            0,
        )
        .unwrap();

        svc.upsert_single_expense(
            UpsertExpenseInput {
                id: None,
                title: "Fresh Market; Organic".into(),
                amount_raw: "42,50".into(),
                occurred_on: Some("10.11.2026".into()),
                occurred_date: None,
                category_id: "cat_exp_groceries".into(),
                payment_status: Some(PaymentStatus::Paid),
            },
            0,
        )
        .unwrap();

        let csv_path = backup_dir.0.join("november_cycle.csv");
        let csv_res = svc.export_cycle_csv(&csv_path, 0).unwrap();
        assert!(!contains_forbidden_dash(&csv_res.summary));

        let csv_content = fs::read_to_string(&csv_path).unwrap();
        assert!(
            !contains_forbidden_dash(&csv_content),
            "CSV output must contain zero hyphens: {csv_content}"
        );
        assert!(csv_content.starts_with("\u{FEFF}Record Type;Title;Category;Date;Status;Amount\r\n"));
        assert!(csv_content.contains(";19,99 €"));
        assert!(csv_content.contains(";42,50 €"));
        assert!(
            !csv_content.contains('(') && !csv_content.contains(')'),
            "CSV amounts must not use parentheses: {csv_content}"
        );
        assert!(csv_content.contains("2026/11/10"));
        assert!(csv_content.contains("\"Fresh Market; Organic\""));

        // Encrypted portable `.fitbackup` export & decryption round-trip.
        let bkp_res = svc
            .export_encrypted_backup(&backup_dir.0, "backup4321")
            .unwrap();
        assert!(!contains_forbidden_dash(&bkp_res.summary));
        let bkp_path = PathBuf::from(&bkp_res.file_path);
        assert!(bkp_path.exists());

        // Wrong backup PIN rejected.
        assert_eq!(
            decrypt_encrypted_backup(&bkp_path, "wrongpin").unwrap_err(),
            DomainError::InvalidPin
        );

        // Correct backup PIN decrypts SQLCipher bytes (which must NOT start with plaintext SQLite header).
        let contents = decrypt_encrypted_backup(&bkp_path, "backup4321").unwrap();
        assert_eq!(contents.format_version, 5);
        assert!(contents.dek.is_some());
        assert!(contents.database.len() > 4096);
        assert!(!contents.database.starts_with(b"SQLite format 3"));

        // Too short backup passwords are rejected.
        assert!(svc.export_encrypted_backup(&backup_dir.0, "short").is_err());

        // Ensure temporary `.fit_tmp_*.db` file was cleaned up.
        let leftover_temps: Vec<_> = fs::read_dir(&backup_dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".fit_tmp_"))
            .collect();
        assert!(leftover_temps.is_empty());
    }

    #[test]
    fn yearly_cadence_structured_dates_and_mark_due_subscriptions_paid() {
        let dir = TestVaultDir::new();
        let svc = FiTService::new(
            dir.0.clone(),
            false,
            Arc::new(MockDpapiPort),
            Arc::new(MemoryGuardLogPort::default()),
        );
        // Payday 15, today is Oct 25, 2026 -> Cycle 0 is Oct 15, 2026 to Nov 14, 2026.
        let oct_25 = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
        svc.set_today_for_test(Some(oct_25));
        let init = svc
            .initialize_primary_vault("13571357", 300_000, 15, "EUR")
            .unwrap();
        assert_eq!(init.cycle_header.short_range, "Oct 15, 2026 to Nov 14, 2026");
        assert_eq!(init.cycle_header.cycle_days, 31);
        assert_eq!(init.cycle_header.today_day_offset, Some(10));

        // 1. Due yearly subscription (Oct 18 <= Oct 25, 119.99 EUR/yr -> 10.00 EUR/mo = 1,000 cents).
        let after_yearly = svc
            .upsert_subscription(
                UpsertSubscriptionInput {
                    id: None,
                    title: "Annual IDE License".into(),
                    amount_raw: "119,99".into(),
                    cadence: Some(BillingCadence::Yearly),
                    billing_day: 18,
                    billing_month: None,
                    category_id: "cat_sub_software".into(),
                    active: true,
                },
                0,
            )
            .unwrap();
        let yearly_id = after_yearly.subscriptions[0].id.clone();
        assert_eq!(after_yearly.subscriptions[0].cadence, BillingCadence::Yearly);
        assert_eq!(after_yearly.subscriptions[0].monthly_equivalent_cents, 1_000);
        assert!(after_yearly.subscriptions[0].is_due);
        assert_eq!(after_yearly.subscriptions[0].occurrence_date_human, "Oct 18, 2026");

        // Updating without passing cadence preserves Yearly cadence.
        let preserved = svc
            .upsert_subscription(
                UpsertSubscriptionInput {
                    id: Some(yearly_id.clone()),
                    title: "Annual IDE Suite".into(),
                    amount_raw: "119,99".into(),
                    cadence: None,
                    billing_day: 18,
                    billing_month: None,
                    category_id: "cat_sub_software".into(),
                    active: true,
                },
                0,
            )
            .unwrap();
        assert_eq!(preserved.subscriptions[0].cadence, BillingCadence::Yearly);

        // 2. Upcoming monthly subscription (Nov 5 > Oct 25 -> NOT due yet).
        svc.upsert_subscription(
            UpsertSubscriptionInput {
                id: None,
                title: "Music Family".into(),
                amount_raw: "16,99".into(),
                cadence: Some(BillingCadence::Monthly),
                billing_day: 5,
                billing_month: None,
                category_id: "cat_sub_streaming".into(),
                active: true,
            },
            0,
        )
        .unwrap();

        // 3. Paused subscription with past occurrence date -> NOT due because paused.
        svc.upsert_subscription(
            UpsertSubscriptionInput {
                id: None,
                title: "Paused Fitness".into(),
                amount_raw: "29,99".into(),
                cadence: Some(BillingCadence::Monthly),
                billing_day: 16,
                billing_month: None,
                category_id: "cat_sub_fitness".into(),
                active: false,
            },
            0,
        )
        .unwrap();

        // 4. Structured CalendarDate single expense input.
        let before_settle = svc
            .upsert_single_expense(
                UpsertExpenseInput {
                    id: None,
                    title: "Hardware Cable".into(),
                    amount_raw: "12,50".into(),
                    occurred_on: None,
                    occurred_date: Some(CalendarDate {
                        year: 2026,
                        month: 10,
                        day: 24,
                    }),
                    category_id: "cat_exp_household".into(),
                    payment_status: Some(PaymentStatus::Open),
                },
                0,
            )
            .unwrap();
        assert_eq!(before_settle.expenses[0].occurred_on_human, "Oct 24, 2026");
        assert_eq!(
            before_settle.expenses[0].occurred_date,
            CalendarDate {
                year: 2026,
                month: 10,
                day: 24
            }
        );
        // Active subs total = 1,000 + 1,699 = 2,699 cents.
        assert_eq!(before_settle.rollover_strip.subscriptions_total_cents, 2_699);
        assert_eq!(before_settle.cycle_progress.paid_cents, 0);

        // 5. Mark due subscriptions paid: settles ONLY Annual IDE Suite (1,000 monthly eq cents).
        let after_settle = svc.mark_due_subscriptions_paid(0).unwrap();
        assert_payload_zero_hyphens(&after_settle);
        assert_eq!(after_settle.cycle_progress.paid_cents, 1_000);
        assert_eq!(after_settle.cycle_progress.settled_count, 1);

        let annual = after_settle
            .subscriptions
            .iter()
            .find(|s| s.id == yearly_id)
            .unwrap();
        assert_eq!(annual.payment_status, PaymentStatus::Paid);
        assert!(!annual.is_due);

        let upcoming = after_settle
            .subscriptions
            .iter()
            .find(|s| s.title == "Music Family")
            .unwrap();
        assert_eq!(upcoming.payment_status, PaymentStatus::Open);
        assert!(!upcoming.is_due);
    }

    #[test]
    fn predefined_currency_switching_updates_dashboard_csv_and_secondary_profile() {
        let dir = TestVaultDir::new();
        let svc = FiTService::new(
            dir.0.clone(),
            false,
            Arc::new(MockDpapiPort),
            Arc::new(MemoryGuardLogPort::default()),
        );
        svc.set_today_for_test(Some(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()));

        // Initialize Primary vault in USD ($).
        let init_usd = svc
            .initialize_primary_vault("12341234", 350_000, 15, "USD")
            .unwrap();
        assert_eq!(init_usd.salary_schedule.currency_code, "USD");
        assert_eq!(init_usd.salary_schedule.salary_formatted, "3.500,00 $");
        assert_eq!(init_usd.rollover_strip.salary_formatted, "3.500,00 $");
        assert_payload_zero_hyphens(&init_usd);

        // Configure secondary PIN while Primary is USD -> Secondary inherits USD.
        svc.configure_secondary_pin("12341234", "56785678").unwrap();
        svc.lock_vault().unwrap();
        let sec = svc.unlock_vault("56785678").unwrap();
        assert_eq!(sec.salary_schedule.currency_code, "USD");
        assert_eq!(sec.salary_schedule.salary_formatted, "2.450,00 $");
        svc.lock_vault().unwrap();

        // Unlock Primary again, add an expense, and switch currency to GBP (£) and CHF (CHF).
        svc.unlock_vault("12341234").unwrap();
        let with_exp = svc
            .upsert_single_expense(
                UpsertExpenseInput {
                    id: None,
                    title: "Coffee Beans".into(),
                    amount_raw: "18,50".into(),
                    occurred_on: Some("2026/11/20".into()),
                    occurred_date: None,
                    category_id: "cat_exp_groceries".into(),
                    payment_status: Some(PaymentStatus::Paid),
                },
                0,
            )
            .unwrap();
        assert_eq!(with_exp.expenses[0].amount_formatted, "18,50 $");

        let switched_gbp = svc
            .record_salary_and_payday(350_000, 15, Some("GBP".into()), 0)
            .unwrap();
        assert_eq!(switched_gbp.salary_schedule.currency_code, "GBP");
        assert_eq!(switched_gbp.salary_schedule.salary_formatted, "3.500,00 £");
        assert_eq!(switched_gbp.expenses[0].amount_formatted, "18,50 £");
        assert_payload_zero_hyphens(&switched_gbp);

        let csv_path = dir.0.join("cycle_gbp.csv");
        svc.export_cycle_csv(&csv_path, 0).unwrap();
        let csv_content = fs::read_to_string(&csv_path).unwrap();
        assert!(csv_content.contains("18,50 £"));

        let switched_chf = svc
            .record_salary_and_payday(350_000, 15, Some("CHF".into()), 0)
            .unwrap();
        assert_eq!(switched_chf.salary_schedule.currency_code, "CHF");
        assert_eq!(switched_chf.salary_schedule.salary_formatted, "3.500,00 CHF");
        assert_eq!(switched_chf.expenses[0].amount_formatted, "18,50 CHF");
        assert_payload_zero_hyphens(&switched_chf);
    }
}
