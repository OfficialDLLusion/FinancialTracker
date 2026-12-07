// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tests for the contract manager.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDate;
use fit_domain::entities::{BillingCadence, CalendarDate};
use fit_domain::error::DomainError;
use fit_domain::NoticeUnit;
use uuid::Uuid;

use crate::contracts::UpsertContractInput;
use crate::crypto::MockDpapiPort;
use crate::guard::MemoryGuardLogPort;
use crate::{FiTService, UpsertExpenseInput, UpsertSubscriptionInput};

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn service() -> (TestDir, FiTService) {
    let dir = std::env::temp_dir().join(format!("fit_contract_{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&dir).unwrap();
    let svc = FiTService::new(
        dir.clone(),
        false,
        Arc::new(MockDpapiPort),
        Arc::new(MemoryGuardLogPort::default()),
    );
    svc.set_today_for_test(Some(day(2026, 12, 7)));
    svc.initialize_primary_vault("135790", 200_000, 1, "EUR").unwrap();
    (TestDir(dir), svc)
}

fn input(title: &str) -> UpsertContractInput {
    UpsertContractInput {
        id: None,
        source_key: None,
        title: title.into(),
        provider: "Fitness-Studio Nord".into(),
        provider_address: "Nord-Straße 1\r\n20095 Hamburg".into(),
        customer_number: "K-123".into(),
        amount_raw: "29,99".into(),
        interval_months: 1,
        start_date: Some(CalendarDate { year: 2025, month: 1, day: 1 }),
        term_months: 24,
        renewal_months: 0,
        notice_value: 1,
        notice_unit: NoticeUnit::Weeks,
        remind_days: 30,
    }
}

fn add_subscription(svc: &FiTService, title: &str) {
    svc.upsert_subscription(
        UpsertSubscriptionInput {
            id: None,
            title: title.into(),
            amount_raw: "120,00".into(),
            cadence: Some(BillingCadence::Yearly),
            billing_day: 20,
            billing_month: None,
            category_id: "cat_sub_fitness".into(),
            active: true,
        },
        0,
    )
    .unwrap();
}

#[test]
fn every_contract_command_needs_an_unlocked_vault() {
    let (_dir, svc) = service();
    svc.lock_vault().unwrap();
    let locked = Some(DomainError::VaultLocked);
    assert_eq!(svc.get_contracts().err(), locked);
    assert_eq!(svc.upsert_contract(input("Gym")).err(), locked);
    assert_eq!(svc.delete_contract("x").err(), locked);
    assert_eq!(svc.set_contract_cancelled("x", true).err(), locked);
    assert_eq!(svc.keep_contract("x").err(), locked);
    assert_eq!(svc.ignore_detected_contract("sub:x").err(), locked);
    assert_eq!(svc.save_contract_sender("x").err(), locked);
}

#[test]
fn reminder_keep_and_cancel_flow() {
    let (_dir, svc) = service();
    let view = svc.upsert_contract(input("Gym")).unwrap().contracts.remove(0);
    // Laufzeit bis 31.12.2026, eine Woche Frist.
    assert_eq!(view.cancel_by, Some(CalendarDate { year: 2026, month: 12, day: 24 }));
    assert_eq!(view.days_left, Some(17));
    assert!(view.reminder_due);
    assert_eq!(view.amount_cents, "2999");
    // Bindestriche in Adressen bleiben erhalten, Steuerzeichen nicht.
    assert_eq!(view.provider_address, "Nord-Straße 1\n20095 Hamburg");

    let kept = svc.keep_contract(&view.id).unwrap().contracts.remove(0);
    assert!(!kept.reminder_due);
    let mut edit = input("Gym");
    edit.id = Some(view.id.clone());
    edit.notice_value = 2;
    // Eine geänderte Frist erinnert wieder.
    assert!(svc.upsert_contract(edit).unwrap().contracts[0].reminder_due);

    let overview = svc.set_contract_cancelled(&view.id, true).unwrap();
    let cancelled = &overview.contracts[0];
    assert!(cancelled.cancelled && !cancelled.reminder_due);
    assert_eq!(cancelled.ends_on, Some(CalendarDate { year: 2026, month: 12, day: 31 }));
    assert_eq!(overview.monthly_total_formatted, "0,00 €");
    assert!(svc.set_contract_cancelled(&view.id, false).unwrap().contracts[0].reminder_due);

    // Das Enddatum einer Kündigung bleibt auch Jahre später stehen.
    svc.set_contract_cancelled(&view.id, true).unwrap();
    svc.set_today_for_test(Some(day(2028, 1, 1)));
    assert_eq!(
        svc.get_contracts().unwrap().contracts[0].ends_on,
        Some(CalendarDate { year: 2026, month: 12, day: 31 })
    );
    assert!(svc.delete_contract(&view.id).unwrap().contracts.is_empty());
}

#[test]
fn detection_take_over_and_ignore() {
    let (_dir, svc) = service();
    add_subscription(&svc, "Cloud");
    add_subscription(&svc, "Musik");
    for month in [9, 10, 11] {
        svc.upsert_single_expense(
            UpsertExpenseInput {
                id: None,
                title: format!("Strom {month}/2026"),
                amount_raw: "80,00".into(),
                occurred_on: None,
                occurred_date: Some(CalendarDate { year: 2026, month, day: 5 }),
                category_id: "cat_exp_household".into(),
                payment_status: None,
            },
            0,
        )
        .unwrap();
    }
    let detected = svc.get_contracts().unwrap().detected;
    let find = |title: &str| detected.iter().find(|d| d.title.starts_with(title)).unwrap().clone();
    assert_eq!(detected.len(), 3);
    assert_eq!(find("Cloud").interval_months, 12);
    assert_eq!(find("Strom").source_key, "exp:strom");

    let mut take = input("Cloud Speicher");
    take.source_key = Some(find("Cloud").source_key);
    take.amount_raw = "1,00".into();
    let overview = svc.upsert_contract(take.clone()).unwrap();
    // Der Betrag kommt aus dem Abo: 120 im Jahr sind 10 im Monat.
    assert!(overview.contracts[0].from_subscription);
    assert_eq!(overview.contracts[0].amount_cents, "12000");
    assert_eq!(overview.monthly_total_formatted, "10,00 €");
    assert_eq!(overview.detected.len(), 2);
    // Dieselbe Quelle lässt sich nicht doppelt übernehmen.
    assert!(svc.upsert_contract(take).is_err());

    let left = svc.ignore_detected_contract(&find("Musik").source_key).unwrap().detected;
    assert_eq!(left.len(), 1);
    assert!(svc.ignore_detected_contract("../x").is_err());

    // Endet das Abo, bleibt der Vertrag mit seinem letzten gespeicherten Betrag bestehen.
    let sub_id = find("Cloud").source_key.trim_start_matches("sub:").to_string();
    svc.delete_subscription(&sub_id, 0).unwrap();
    assert!(!svc.get_contracts().unwrap().contracts[0].from_subscription);
}

#[test]
fn invalid_input_is_rejected() {
    let (_dir, svc) = service();
    let mut bad = input("x");
    bad.interval_months = 0;
    assert!(svc.upsert_contract(bad).is_err());
    let mut bad = input("x");
    bad.start_date = Some(CalendarDate { year: 2026, month: 2, day: 30 });
    assert_eq!(svc.upsert_contract(bad).err(), Some(DomainError::InvalidDate));
    let mut bad = input("x");
    bad.amount_raw = "1,2,3".into();
    assert_eq!(svc.upsert_contract(bad).err(), Some(DomainError::InvalidAmount));
    let mut bad = input("x");
    bad.term_months = u16::MAX;
    assert!(svc.upsert_contract(bad).is_err());
    assert!(svc.save_contract_sender(&"x".repeat(601)).is_err());
    assert!(svc.get_contracts().unwrap().contracts.is_empty());
}

#[test]
fn contracts_stay_inside_their_profile() {
    let (dir, svc) = service();
    svc.configure_secondary_pin("135790", "111222").unwrap();
    svc.upsert_contract(input("Geheim")).unwrap();
    svc.save_contract_sender("Alex Beispiel\nWeg 1").unwrap();
    svc.lock_vault().unwrap();

    svc.unlock_vault("111222").unwrap();
    let other = svc.get_contracts().unwrap();
    assert!(other.contracts.is_empty());
    assert_eq!(other.sender, "");
    svc.upsert_contract(input("Zweitprofil")).unwrap();
    svc.lock_vault().unwrap();

    svc.unlock_vault("135790").unwrap();
    let own = svc.get_contracts().unwrap();
    assert_eq!(own.contracts.len(), 1);
    assert_eq!(own.contracts[0].title, "Geheim");
    assert_eq!(own.sender, "Alex Beispiel\nWeg 1");
    svc.lock_vault().unwrap();

    // Kein Tresorfile verrät Vertragsdaten im Klartext.
    for entry in fs::read_dir(&dir.0).unwrap().flatten().filter(|e| e.path().is_file()) {
        let raw = fs::read(entry.path()).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Geheim"));
    }
}
