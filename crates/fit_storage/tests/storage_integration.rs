// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::time::Instant;

use chrono::NaiveDate;
use fit_domain::{
    contains_forbidden_dash, BillingCadence, Category, CategoryScope, DebtObligation, DomainError,
    IbanCode, LexoRank, MonthlyRollover, OneTimeExpense, PaymentStatus, PeriodSnapshot,
    SalarySchedule, Subscription,
};
use fit_storage::{
    CategoryRepository, CheckpointCache, CheckpointRepository, DebtRepository, EncryptedDatabase,
    ExpenseRepository, LedgerRepository, SubscriptionRepository,
};
use tempfile::tempdir;
use zeroize::Zeroizing;

fn key_a() -> Zeroizing<String> {
    Zeroizing::new("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string())
}

fn key_b() -> Zeroizing<String> {
    Zeroizing::new("fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210".to_string())
}

#[test]
fn sqlcipher_encrypts_file_on_disk_and_rejects_wrong_key() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("vault.db");

    {
        let db = EncryptedDatabase::open(&db_path, &key_a()).unwrap();
        CategoryRepository::seed_defaults_if_empty(db.conn()).unwrap();
        LedgerRepository::upsert_salary_schedule(
            db.conn(),
            &SalarySchedule {
                base_net_salary_cents: 420_000,
                currency_code: "EUR".to_string(),
                payday_day: 15,
                updated_at: "2026/11/26 10:00:00".to_string(),
            },
        )
        .unwrap();
        db.lock_and_wipe();
    }

    let raw_bytes = std::fs::read(&db_path).unwrap();
    assert!(!raw_bytes.is_empty());
    let sqlite_magic = b"SQLite format 3";
    assert!(
        !raw_bytes
            .windows(sqlite_magic.len())
            .any(|window| window == sqlite_magic),
        "Database file on disk must not expose plaintext SQLite header"
    );

    let wrong_open = EncryptedDatabase::open(&db_path, &key_b());
    match wrong_open {
        Err(err) => {
            assert!(
                matches!(err, DomainError::InvalidPin | DomainError::StorageFailure(_)),
                "Unexpected error on wrong key: {err:?}"
            );
            assert!(!contains_forbidden_dash(&err.to_string()));
        }
        Ok(_) => panic!("Opening encrypted SQLCipher database with wrong key must fail"),
    }

    let db_reopened = EncryptedDatabase::open(&db_path, &key_a()).unwrap();
    let schedule = LedgerRepository::get_salary_schedule(db_reopened.conn())
        .unwrap()
        .expect("salary schedule must persist");
    assert_eq!(schedule.base_net_salary_cents, 420_000);
    assert_eq!(schedule.payday_day, 15);

    let snapshot_path = dir.path().join("snapshot.db");
    db_reopened.vacuum_into(&snapshot_path).unwrap();
    assert!(snapshot_path.exists());
    db_reopened.lock_and_wipe();
}

#[test]
fn checkpoint_cache_120_cycles_fast_lookup_and_selective_invalidation() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("checkpoints.db");
    let db = EncryptedDatabase::open(&db_path, &key_a()).unwrap();

    let mut cache = CheckpointCache::load_from_db(db.conn()).unwrap();
    assert!(cache.is_empty());

    let mut carryover = 0i64;
    for cycle in 0..120i32 {
        let snap = PeriodSnapshot {
            cycle_index: cycle,
            previous_carryover_cents: carryover,
            salary_cents: 300_000,
            subscriptions_total_cents: 25_000,
            single_expenses_total_cents: 50_000,
            debt_installments_total_cents: 10_000,
            total_committed_cents: 85_000,
            total_paid_cents: 85_000,
            settled_count: 5,
            total_item_count: 5,
            available_for_next_cycle_cents: carryover + 215_000,
        };
        carryover = snap.available_for_next_cycle_cents;
        cache.upsert(db.conn(), snap).unwrap();
    }
    assert_eq!(cache.len(), 120);

    // Measure active cycle lookup + O(1) incremental next-cycle snapshot computation.
    let start = Instant::now();
    let prev = cache.get(119).expect("cycle 119 cached");
    let next_snap = MonthlyRollover::compute_snapshot(
        120,
        prev.available_for_next_cycle_cents,
        300_000,
        &[],
        &[],
        &[],
    );
    let elapsed = start.elapsed();
    assert_eq!(next_snap.previous_carryover_cents, 120 * 215_000);
    assert!(
        elapsed.as_micros() < 500,
        "Active cycle lookup + compute exceeded 0.5 ms: {} us",
        elapsed.as_micros()
    );

    // Historical edit at cycle 90 invalidates 90..120 in O(log n) + 1 SQL DELETE.
    cache.invalidate_from(db.conn(), 90).unwrap();
    assert_eq!(cache.len(), 90);
    assert!(cache.get(89).is_some());
    assert!(cache.get(90).is_none());
    assert!(cache.get(119).is_none());

    let persisted = CheckpointRepository::load_all(db.conn()).unwrap();
    assert_eq!(persisted.len(), 90);
    assert_eq!(persisted.last().unwrap().cycle_index, 89);

    // Reloading cache from DB matches in memory state.
    let reloaded = CheckpointCache::load_from_db(db.conn()).unwrap();
    assert_eq!(reloaded.len(), 90);
    assert_eq!(reloaded.get(89), cache.get(89));
}

#[test]
fn full_crud_and_per_cycle_paid_isolation_across_all_repositories() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("crud.db");
    let db = EncryptedDatabase::open(&db_path, &key_a()).unwrap();
    let conn = db.conn();

    // 1. LedgerRepository settings + salary schedule
    assert_eq!(LedgerRepository::get_anchor_cycle_index(conn).unwrap(), None);
    assert!(!LedgerRepository::get_debt_module_enabled(conn).unwrap());
    assert!(!LedgerRepository::get_debt_prompt_dismissed(conn).unwrap());
    assert_eq!(LedgerRepository::get_backup_folder(conn).unwrap(), None);
    assert!(LedgerRepository::get_privacy_blur_on_unfocus(conn).unwrap());
    assert_eq!(LedgerRepository::get_opening_balance_cents(conn).unwrap(), 0);

    let base_cycle = 2026 * 12 + 10; // Nov start
    LedgerRepository::set_anchor_cycle_index(conn, base_cycle).unwrap();
    LedgerRepository::set_debt_module_enabled(conn, true).unwrap();
    LedgerRepository::set_debt_prompt_dismissed(conn, true).unwrap();
    LedgerRepository::set_backup_folder(conn, Some("C:\\Backups\\FiT")).unwrap();
    LedgerRepository::set_privacy_blur_on_unfocus(conn, false).unwrap();
    LedgerRepository::set_opening_balance_cents(conn, 50_000).unwrap();

    assert_eq!(
        LedgerRepository::get_anchor_cycle_index(conn).unwrap(),
        Some(base_cycle)
    );
    assert!(LedgerRepository::get_debt_module_enabled(conn).unwrap());
    assert!(LedgerRepository::get_debt_prompt_dismissed(conn).unwrap());
    assert_eq!(
        LedgerRepository::get_backup_folder(conn).unwrap().as_deref(),
        Some("C:\\Backups\\FiT")
    );
    assert!(!LedgerRepository::get_privacy_blur_on_unfocus(conn).unwrap());
    assert_eq!(
        LedgerRepository::get_opening_balance_cents(conn).unwrap(),
        50_000
    );

    LedgerRepository::set_backup_folder(conn, None).unwrap();
    assert_eq!(LedgerRepository::get_backup_folder(conn).unwrap(), None);

    // 2. CategoryRepository CRUD + seed + reassign_and_delete
    CategoryRepository::seed_defaults_if_empty(conn).unwrap();
    let cats = CategoryRepository::list_all(conn).unwrap();
    assert_eq!(cats.len(), 12);

    let custom_cat = Category {
        id: "cat_custom_cloud".to_string(),
        title: "Cloud".to_string(),
        color_token: "sky".to_string(),
        scope: CategoryScope::Subscriptions,
        sort_rank: LexoRank::between(None, Some(&cats[0].sort_rank)),
    };
    CategoryRepository::upsert(conn, &custom_cat).unwrap();
    CategoryRepository::rename(conn, "cat_custom_cloud", "Cloud Services").unwrap();
    assert_eq!(
        CategoryRepository::get(conn, "cat_custom_cloud")
            .unwrap()
            .unwrap()
            .title,
        "Cloud Services"
    );

    // 3. SubscriptionRepository + per-cycle paid isolation
    let sub = Subscription {
        id: "sub_1".to_string(),
        title: "Music Plus".to_string(),
        amount_cents: 1_299,
        cadence: BillingCadence::Monthly,
        billing_day: 5,
        category_id: "cat_custom_cloud".to_string(),
        active: true,
        created_cycle_index: base_cycle,
        sort_rank: LexoRank::initial(),
        payment_status: PaymentStatus::Open,
        paid_at: None,
        billing_month: None,
    };
    SubscriptionRepository::upsert(conn, &sub).unwrap();
    assert_eq!(CategoryRepository::count_items(conn, "cat_custom_cloud").unwrap(), 1);

    // Cannot delete category while items reference it.
    let del_in_use = CategoryRepository::delete(conn, "cat_custom_cloud");
    assert!(matches!(del_in_use, Err(DomainError::CategoryInUse(_))));
    assert!(!contains_forbidden_dash(&del_in_use.unwrap_err().to_string()));

    // Toggle paid ONLY in base_cycle, verify base_cycle + 1 stays Open.
    assert_eq!(
        SubscriptionRepository::toggle_paid(conn, "sub_1", base_cycle).unwrap(),
        PaymentStatus::Paid
    );
    let cycle_curr = SubscriptionRepository::list_for_cycle(conn, base_cycle).unwrap();
    let cycle_next = SubscriptionRepository::list_for_cycle(conn, base_cycle + 1).unwrap();
    let cycle_prev = SubscriptionRepository::list_for_cycle(conn, base_cycle - 1).unwrap();
    assert_eq!(cycle_curr[0].payment_status, PaymentStatus::Paid);
    assert!(cycle_curr[0].paid_at.is_some());
    assert_eq!(cycle_next[0].payment_status, PaymentStatus::Open);
    assert!(cycle_next[0].paid_at.is_none());
    assert!(cycle_prev.is_empty());

    SubscriptionRepository::rename(conn, "sub_1", "Audio Streaming").unwrap();
    // Reassign and delete custom category -> moves sub_1 into cat_sub_streaming.
    CategoryRepository::reassign_and_delete(conn, "cat_custom_cloud", "cat_sub_streaming").unwrap();
    assert!(CategoryRepository::get(conn, "cat_custom_cloud").unwrap().is_none());
    let moved_sub = SubscriptionRepository::get(conn, "sub_1", base_cycle)
        .unwrap()
        .unwrap();
    assert_eq!(moved_sub.category_id, "cat_sub_streaming");
    assert_eq!(moved_sub.title, "Audio Streaming");

    SubscriptionRepository::move_rank_and_category(
        conn,
        "sub_1",
        "cat_sub_software",
        &LexoRank("z".to_string()),
    )
    .unwrap();
    assert_eq!(
        SubscriptionRepository::get(conn, "sub_1", base_cycle)
            .unwrap()
            .unwrap()
            .category_id,
        "cat_sub_software"
    );

    // 4. ExpenseRepository CRUD
    let exp = OneTimeExpense {
        id: "exp_1".to_string(),
        title: "Fresh Market".to_string(),
        amount_cents: 4_550,
        occurred_on: NaiveDate::from_ymd_opt(2026, 11, 18).unwrap(),
        cycle_index: base_cycle,
        category_id: "cat_exp_groceries".to_string(),
        payment_status: PaymentStatus::Open,
        sort_rank: LexoRank::initial(),
    };
    ExpenseRepository::upsert(conn, &exp).unwrap();
    assert_eq!(
        ExpenseRepository::earliest_cycle_index(conn).unwrap(),
        Some(base_cycle)
    );
    assert_eq!(
        ExpenseRepository::toggle_paid(conn, "exp_1").unwrap(),
        PaymentStatus::Paid
    );
    ExpenseRepository::rename(conn, "exp_1", "Organic Market").unwrap();
    ExpenseRepository::move_rank_and_category(
        conn,
        "exp_1",
        "cat_exp_household",
        &LexoRank("a0".to_string()),
    )
    .unwrap();
    let loaded_exp = ExpenseRepository::get(conn, "exp_1").unwrap().unwrap();
    assert_eq!(loaded_exp.title, "Organic Market");
    assert_eq!(loaded_exp.category_id, "cat_exp_household");
    assert_eq!(loaded_exp.payment_status, PaymentStatus::Paid);
    assert_eq!(
        ExpenseRepository::list_for_cycle(conn, base_cycle + 1)
            .unwrap()
            .len(),
        0
    );

    // 5. DebtRepository CRUD + remaining balance calculation
    let debt = DebtObligation {
        id: "debt_1".to_string(),
        creditor_name: "Nordic Credit".to_string(),
        iban: Some(IbanCode::parse("DE89 3704 0044 0532 0130 00").unwrap()),
        category_id: "cat_debt_bank_loan".to_string(),
        total_principal_cents: 100_000,
        monthly_installment_cents: 20_000,
        initial_paid_cents: 10_000,
        remaining_balance_cents: 90_000,
        active: true,
        created_cycle_index: base_cycle,
        sort_rank: LexoRank::initial(),
        payment_status: PaymentStatus::Open,
        amount_paid_this_cycle_cents: 0,
        planned_installment_cents: 20_000,
        paid_at: None,
    };
    DebtRepository::upsert(conn, &debt).unwrap();
    let before_pay = DebtRepository::list_for_cycle(conn, base_cycle).unwrap();
    assert_eq!(before_pay[0].remaining_balance_cents, 90_000);

    // Pay cycle base_cycle -> remaining becomes 70_000 for base_cycle and base_cycle + 1.
    assert_eq!(
        DebtRepository::toggle_paid(conn, "debt_1", base_cycle, 20_000).unwrap(),
        PaymentStatus::Paid
    );
    let after_pay_curr = DebtRepository::list_for_cycle(conn, base_cycle).unwrap();
    assert_eq!(after_pay_curr[0].payment_status, PaymentStatus::Paid);
    assert_eq!(after_pay_curr[0].amount_paid_this_cycle_cents, 20_000);
    assert_eq!(after_pay_curr[0].remaining_balance_cents, 70_000);

    let after_pay_next = DebtRepository::list_for_cycle(conn, base_cycle + 1).unwrap();
    assert_eq!(after_pay_next[0].payment_status, PaymentStatus::Open);
    assert_eq!(after_pay_next[0].remaining_balance_cents, 70_000);

    DebtRepository::rename(conn, "debt_1", "Nordic Bank").unwrap();
    DebtRepository::move_rank_and_category(
        conn,
        "debt_1",
        "cat_debt_private",
        &LexoRank("k".to_string()),
    )
    .unwrap();
    let loaded_debt = DebtRepository::get(conn, "debt_1", base_cycle)
        .unwrap()
        .unwrap();
    assert_eq!(loaded_debt.creditor_name, "Nordic Bank");
    assert_eq!(loaded_debt.category_id, "cat_debt_private");

    // 6. Deletions + CheckpointRepository clear_all
    SubscriptionRepository::delete(conn, "sub_1").unwrap();
    ExpenseRepository::delete(conn, "exp_1").unwrap();
    DebtRepository::delete(conn, "debt_1").unwrap();
    assert!(SubscriptionRepository::list_for_cycle(conn, base_cycle)
        .unwrap()
        .is_empty());
    assert!(ExpenseRepository::list_for_cycle(conn, base_cycle)
        .unwrap()
        .is_empty());
    assert!(DebtRepository::list_for_cycle(conn, base_cycle)
        .unwrap()
        .is_empty());

    CheckpointRepository::clear_all(conn).unwrap();
    assert!(CheckpointRepository::load_all(conn).unwrap().is_empty());
}

#[test]
fn v2_billing_cadence_and_mark_many_paid_batch_savepoint() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("v2_cadence.db");
    let db = EncryptedDatabase::open(&db_path, &key_a()).unwrap();
    let conn = db.conn();

    CategoryRepository::seed_defaults_if_empty(conn).unwrap();
    let base_cycle = 2026 * 12 + 10;
    let ranks = LexoRank::rebalance(3);

    let sub_yearly = Subscription {
        id: "sub_annual".to_string(),
        title: "Annual Security Suite".to_string(),
        amount_cents: 11_999,
        cadence: BillingCadence::Yearly,
        billing_day: 8,
        category_id: "cat_sub_software".to_string(),
        active: true,
        created_cycle_index: base_cycle,
        sort_rank: ranks[0].clone(),
        payment_status: PaymentStatus::Open,
        paid_at: None,
        billing_month: None,
    };
    let sub_monthly = Subscription {
        id: "sub_monthly".to_string(),
        title: "Video Streaming".to_string(),
        amount_cents: 1_499,
        cadence: BillingCadence::Monthly,
        billing_day: 12,
        category_id: "cat_sub_streaming".to_string(),
        active: true,
        created_cycle_index: base_cycle,
        sort_rank: ranks[1].clone(),
        payment_status: PaymentStatus::Open,
        paid_at: None,
        billing_month: None,
    };

    SubscriptionRepository::upsert(conn, &sub_yearly).unwrap();
    SubscriptionRepository::upsert(conn, &sub_monthly).unwrap();

    let fetched = SubscriptionRepository::get(conn, "sub_annual", base_cycle)
        .unwrap()
        .unwrap();
    assert_eq!(fetched.cadence, BillingCadence::Yearly);
    assert_eq!(fetched.monthly_equivalent_cents(), 1_000);

    let ids = vec!["sub_annual".to_string(), "sub_monthly".to_string()];
    let settled = SubscriptionRepository::mark_many_paid(conn, &ids, base_cycle).unwrap();
    assert_eq!(settled, 2);

    // Calling mark_many_paid again on already settled items transitions 0 records.
    let settled_again = SubscriptionRepository::mark_many_paid(conn, &ids, base_cycle).unwrap();
    assert_eq!(settled_again, 0);

    let curr_list = SubscriptionRepository::list_for_cycle(conn, base_cycle).unwrap();
    assert_eq!(curr_list.len(), 2);
    for item in &curr_list {
        assert_eq!(item.payment_status, PaymentStatus::Paid);
        let paid_at = item.paid_at.as_deref().expect("paid_at must be set");
        assert!(!contains_forbidden_dash(paid_at));
    }

    // Next cycle remains Open.
    let next_list = SubscriptionRepository::list_for_cycle(conn, base_cycle + 1).unwrap();
    assert!(next_list
        .iter()
        .all(|s| s.payment_status == PaymentStatus::Open));
}

#[test]
fn v3_subscription_revisions_end_from_cycle_and_salary_history() {
    let dir = tempdir().unwrap();
    let db = EncryptedDatabase::open(&dir.path().join("v3.db"), &key_a()).unwrap();
    let conn = db.conn();
    CategoryRepository::seed_defaults_if_empty(conn).unwrap();
    let c0 = 2026 * 12 + 9;

    let sub = Subscription {
        id: "sub_v3".to_string(),
        title: "Gym".to_string(),
        amount_cents: 3_000,
        cadence: BillingCadence::Monthly,
        billing_day: 3,
        category_id: "cat_sub_fitness".to_string(),
        active: true,
        created_cycle_index: c0,
        sort_rank: LexoRank::initial(),
        payment_status: PaymentStatus::Open,
        paid_at: None,
        billing_month: None,
    };
    SubscriptionRepository::upsert(conn, &sub).unwrap();

    // Price increase from c0 + 2, pause from c0 + 4.
    let mut terms = fit_storage::SubscriptionTerms::of(&sub);
    terms.amount_cents = 3_500;
    SubscriptionRepository::upsert_revision(conn, "sub_v3", c0 + 2, &terms).unwrap();
    terms.active = false;
    SubscriptionRepository::upsert_revision(conn, "sub_v3", c0 + 4, &terms).unwrap();

    let at = |c: i32| SubscriptionRepository::get(conn, "sub_v3", c).unwrap().unwrap();
    assert_eq!(at(c0).amount_cents, 3_000);
    assert_eq!(at(c0 + 1).amount_cents, 3_000);
    assert_eq!(at(c0 + 2).amount_cents, 3_500);
    assert!(at(c0 + 3).active);
    assert!(!at(c0 + 4).active);

    // Ending from c0 + 3 keeps earlier cycles and drops later revisions and payments.
    SubscriptionRepository::toggle_paid(conn, "sub_v3", c0 + 3).unwrap();
    assert!(!SubscriptionRepository::end_from_cycle(conn, "sub_v3", c0 + 3).unwrap());
    assert_eq!(SubscriptionRepository::list_for_cycle(conn, c0 + 2).unwrap().len(), 1);
    assert!(SubscriptionRepository::list_for_cycle(conn, c0 + 3).unwrap().is_empty());
    assert_eq!(SubscriptionRepository::ended_cycle_index(conn, "sub_v3").unwrap(), Some(c0 + 3));

    // Ending at or before creation removes it entirely.
    assert!(SubscriptionRepository::end_from_cycle(conn, "sub_v3", c0).unwrap());
    assert!(SubscriptionRepository::get(conn, "sub_v3", c0).unwrap().is_none());

    // Salary history: first change keeps the previous amount for earlier cycles.
    assert_eq!(LedgerRepository::salary_for_cycle(conn, c0).unwrap(), None);
    LedgerRepository::record_salary_from_cycle(conn, c0 + 2, 320_000, 300_000).unwrap();
    assert_eq!(LedgerRepository::salary_for_cycle(conn, c0).unwrap(), Some(300_000));
    assert_eq!(LedgerRepository::salary_for_cycle(conn, c0 + 5).unwrap(), Some(320_000));
    LedgerRepository::record_salary_from_cycle(conn, c0 + 4, 350_000, 320_000).unwrap();
    assert_eq!(LedgerRepository::salary_for_cycle(conn, c0 + 3).unwrap(), Some(320_000));
    assert_eq!(LedgerRepository::salary_for_cycle(conn, c0 + 4).unwrap(), Some(350_000));
}

#[test]
fn v3_vault_is_backed_up_encrypted_before_contracts_are_added() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("vault.db");
    let copy = dir.path().join("vault.db.premigration");
    {
        let mut db = EncryptedDatabase::open(&path, &key_a()).unwrap();
        fit_storage::migrations().to_version(db.conn_mut(), 4).unwrap();
        // Auf den Stand vor den Verträgen zurückstellen.
        db.conn()
            .execute_batch("DROP TABLE contracts; DROP TABLE contract_ignores; PRAGMA user_version = 3;")
            .unwrap();
        LedgerRepository::set_opening_balance_cents(db.conn(), 4_242).unwrap();
    }
    let open = || EncryptedDatabase::open_with_migration_backup(&path, &key_a(), Some(&copy)).unwrap();
    {
        let db = open();
        assert_eq!(LedgerRepository::get_opening_balance_cents(db.conn()).unwrap(), 4_242);
        assert!(fit_storage::ContractRepository::list(db.conn()).unwrap().is_empty());
        let raw = std::fs::read(&copy).unwrap();
        assert!(!raw.starts_with(b"SQLite format 3"));
        assert!(EncryptedDatabase::open(&copy, &key_b()).is_err());
    }
    // Nach dem nächsten Öffnen mit aktuellem Schema wird die Kopie nicht mehr gebraucht.
    drop(open());
    assert!(!copy.exists());
}
