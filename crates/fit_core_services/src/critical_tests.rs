// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Regressionstests für die kritischen Audit-Funde FIT-001 bis FIT-004.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDate;
use fit_domain::entities::{BillingCadence, PaymentStatus};
use fit_domain::error::DomainError;
use uuid::Uuid;

use crate::crypto::{DpapiKeyPort, MockDpapiPort, PRIMARY_DB_FILE_NAME};
use crate::dto::{BackupTriggerKind, UpsertBackupTargetInput};
use crate::guard::MemoryGuardLogPort;
use crate::{FiTService, ItemKind, UpsertDebtInput, UpsertSubscriptionInput};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("fit_crit_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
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

fn debt_input(total: &str, installment: &str) -> UpsertDebtInput {
    UpsertDebtInput {
        id: None,
        creditor_name: "Nord Bank".into(),
        iban_raw: None,
        category_id: "cat_debt_bank_loan".into(),
        total_principal_raw: total.into(),
        monthly_installment_raw: installment.into(),
        initial_paid_raw: None,
        active: true,
    }
}

fn gym_input() -> UpsertSubscriptionInput {
    UpsertSubscriptionInput {
        id: None,
        title: "Gym".into(),
        amount_raw: "20,00".into(),
        cadence: Some(BillingCadence::Monthly),
        billing_day: 20,
        billing_month: None,
        category_id: "cat_sub_fitness".into(),
        active: true,
    }
}

/// Legt ein Schnellbackup der laufenden Sitzung an und liefert dessen Pfad.
fn quick_backup(svc: &FiTService, folder: &TestDir) -> PathBuf {
    let dash = svc
        .upsert_backup_target(
            UpsertBackupTargetInput {
                id: None,
                label: None,
                folder_path: folder.0.to_string_lossy().to_string(),
                trigger_kind: BackupTriggerKind::Manual,
                interval_minutes: 5,
                enabled: true,
                backup_password: None,
                clear_password: false,
            },
            0,
        )
        .unwrap();
    let target = dash.settings.backup_targets.last().unwrap().id.clone();
    svc.trigger_backup_target(&target, 0).unwrap();
    fs::read_dir(&folder.0)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "fitbackup"))
        .unwrap()
}

/// Baut ein altes FITBKP03 aus dem Inhalt eines aktuellen Backups nach.
fn legacy_v3_from(v4: &std::path::Path, pin: &str, folder: &TestDir) -> PathBuf {
    let contents = crate::decrypt_backup_auto(v4, pin, &MockDpapiPort).unwrap();
    let wrapped = MockDpapiPort.protect(contents.dek.unwrap().as_slice()).unwrap();
    let mut bytes = b"FITBKP03".to_vec();
    bytes.extend_from_slice(&(wrapped.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&wrapped);
    bytes.extend_from_slice(&contents.database);
    let path = folder.0.join(format!("legacy_{}.fitbackup", Uuid::new_v4().simple()));
    fs::write(&path, bytes).unwrap();
    path
}

// ---------------------------------------------------------------------------
// FIT-001: Schnellbackups
// ---------------------------------------------------------------------------

#[test]
fn fit001_quick_backup_needs_the_pin_and_hides_the_key_from_dpapi() {
    let (dir, fresh_dir, out) = (TestDir::new(), TestDir::new(), TestDir::new());
    let today = date(2026, 12, 10);
    let svc = new_service(&dir, today);
    svc.initialize_primary_vault("12341234", 280_000, 1, "EUR").unwrap();
    let path = quick_backup(&svc, &out);
    let bytes = fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"FITBKP04"));

    // DPAPI allein liefert nur noch ein PIN-verschlüsseltes Paket, nicht den Tresorschlüssel.
    let wrapped_len = u32::from_le_bytes(bytes[36..40].try_into().unwrap()) as usize;
    let unwrapped = MockDpapiPort.unprotect(&bytes[40..40 + wrapped_len]).unwrap();
    let dek = crate::decrypt_backup_auto(&path, "12341234", &MockDpapiPort).unwrap().dek.unwrap();
    assert!(!unwrapped.windows(dek.len()).any(|w| w == dek.as_slice()));

    // Der SQLCipher-Salt der Live-Datenbank darf nicht auftauchen (verriete das Profil).
    let salt = fs::read(dir.0.join(PRIMARY_DB_FILE_NAME)).unwrap()[..16].to_vec();
    assert!(!bytes.windows(16).any(|w| w == salt.as_slice()));

    let fresh = new_service(&fresh_dir, today);
    for wrong in ["", "99999999"] {
        assert_eq!(
            fresh.restore_encrypted_backup(&path, wrong, "56785678").unwrap_err(),
            DomainError::InvalidPin
        );
    }
    assert!(!fresh.get_vault_bootstrap_state().unwrap().initialized);
    let restored = fresh.restore_encrypted_backup(&path, "12341234", "56785678").unwrap();
    assert_eq!(restored.salary_schedule.base_net_salary_cents, 280_000);
}

#[test]
fn fit001_tampered_or_truncated_quick_backup_is_rejected() {
    let (dir, out) = (TestDir::new(), TestDir::new());
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let path = quick_backup(&svc, &out);
    let good = fs::read(&path).unwrap();
    let wrapped_len = u32::from_le_bytes(good[36..40].try_into().unwrap()) as usize;
    let probe = out.0.join("probe.bin");
    // Salt, Nonce, Längenfeld, Nutzdaten-Nonce, Chiffrat und Tag.
    for pos in [8, 24, 36, 39, 40 + wrapped_len, 60 + wrapped_len, good.len() - 1] {
        let mut bad = good.clone();
        bad[pos] ^= 0x01;
        fs::write(&probe, &bad).unwrap();
        assert!(
            crate::decrypt_backup_auto(&probe, "12341234", &MockDpapiPort).is_err(),
            "byte {pos}"
        );
    }
    for len in [8, 20, 39, 40, 41 + wrapped_len, good.len() - 1] {
        fs::write(&probe, &good[..len]).unwrap();
        assert!(
            crate::decrypt_backup_auto(&probe, "12341234", &MockDpapiPort).is_err(),
            "length {len}"
        );
    }
}

#[test]
fn fit001_quick_backup_follows_a_pin_change() {
    let (dir, out) = (TestDir::new(), TestDir::new());
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    svc.change_primary_pin("12341234", "56785678").unwrap();
    let path = quick_backup(&svc, &out);
    assert_eq!(
        crate::decrypt_backup_auto(&path, "12341234", &MockDpapiPort).unwrap_err(),
        DomainError::InvalidPin
    );
    crate::decrypt_backup_auto(&path, "56785678", &MockDpapiPort).unwrap();
}

#[test]
fn fit001_legacy_v3_needs_the_vault_pin_while_a_vault_exists() {
    let (dir, fresh_dir, out) = (TestDir::new(), TestDir::new(), TestDir::new());
    let today = date(2026, 12, 10);
    let svc = new_service(&dir, today);
    svc.initialize_primary_vault("12341234", 280_000, 1, "EUR").unwrap();
    svc.configure_secondary_pin("12341234", "43214321").unwrap();
    let v3 = legacy_v3_from(&quick_backup(&svc, &out), "12341234", &out);
    svc.lock_vault().unwrap();

    // Ohne PIN, mit falscher PIN und mit der zweiten PIN bleibt der Haupttresor zu.
    assert!(svc.inspect_backup(&v3).requires_password);
    for wrong in ["", "99999999", "43214321"] {
        assert_eq!(
            svc.restore_encrypted_backup(&v3, wrong, "56785678").unwrap_err(),
            DomainError::InvalidPin
        );
    }
    svc.restore_encrypted_backup(&v3, "12341234", "56785678").unwrap();

    // Ohne vorhandenen Tresor bleibt das alte Format lesbar (kein Datenverlust).
    let fresh = new_service(&fresh_dir, today);
    assert!(!fresh.inspect_backup(&v3).requires_password);
    let restored = fresh.restore_encrypted_backup(&v3, "", "88888888").unwrap();
    assert_eq!(restored.salary_schedule.base_net_salary_cents, 280_000);
}

#[test]
fn fit001_secondary_backups_look_like_primary_backups() {
    let (dir, out_a, out_b) = (TestDir::new(), TestDir::new(), TestDir::new());
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    svc.configure_secondary_pin("12341234", "43214321").unwrap();
    let a = fs::read(quick_backup(&svc, &out_a)).unwrap();
    svc.lock_vault().unwrap();
    svc.unlock_vault("43214321").unwrap();
    let path_b = quick_backup(&svc, &out_b);
    let b = fs::read(&path_b).unwrap();
    // Gleicher Aufbau, gleiche Headerlänge, kein Bezug zur jeweiligen Datenbankdatei.
    assert_eq!(a[..8], b[..8]);
    assert_eq!(a[36..40], b[36..40]);
    for name in ["vault.db", "vault_ext.db"] {
        let salt = fs::read(dir.0.join(name)).unwrap()[..16].to_vec();
        assert!(!b.windows(16).any(|w| w == salt.as_slice()), "{name}");
    }
    assert_eq!(
        crate::decrypt_backup_auto(&path_b, "12341234", &MockDpapiPort).unwrap_err(),
        DomainError::InvalidPin
    );
}

// ---------------------------------------------------------------------------
// FIT-002: Löschen und Screenshot-Schutz im gesperrten Zustand
// ---------------------------------------------------------------------------

#[test]
fn fit002_deleting_local_files_needs_a_valid_pin() {
    let (dir, out) = (TestDir::new(), TestDir::new());
    let svc = new_service(&dir, date(2026, 12, 10));
    assert_eq!(
        svc.delete_local_files_and_reset("12341234", true).unwrap_err(),
        DomainError::VaultNotInitialized
    );
    svc.initialize_primary_vault("12341234", 280_000, 1, "EUR").unwrap();
    let backup = quick_backup(&svc, &out);

    // Weder entsperrt noch gesperrt genügt ein Aufruf ohne richtige PIN.
    assert_eq!(
        svc.delete_local_files_and_reset("", true).unwrap_err(),
        DomainError::InvalidPin
    );
    assert!(svc.is_unlocked());
    svc.lock_vault().unwrap();
    assert_eq!(
        svc.delete_local_files_and_reset("99999999", true).unwrap_err(),
        DomainError::InvalidPin
    );
    assert!(backup.exists());
    svc.unlock_vault("12341234").unwrap();
    svc.lock_vault().unwrap();

    fs::write(dir.0.join("uninstall.exe"), b"x").unwrap();
    let res = svc.delete_local_files_and_reset("12341234", true).unwrap();
    assert_eq!(res.deleted_backup_files, 1);
    // Das Programm selbst gehört nicht zu den Daten.
    assert!(dir.0.join("uninstall.exe").exists());
    assert!(!svc.get_vault_bootstrap_state().unwrap().initialized);
}

#[test]
fn fit002_screen_capture_cannot_be_allowed_while_locked() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    svc.lock_vault().unwrap();
    assert_eq!(
        svc.set_allow_screen_capture(true).unwrap_err(),
        DomainError::VaultLocked
    );
    assert!(!svc.is_screen_capture_allowed());

    svc.unlock_vault("12341234").unwrap();
    svc.set_allow_screen_capture(true).unwrap();
    svc.lock_vault().unwrap();
    // Wieder einschalten geht immer.
    svc.set_allow_screen_capture(false).unwrap();
    assert!(!svc.is_screen_capture_allowed());
}

// ---------------------------------------------------------------------------
// FIT-005 bis FIT-016: hohe Funde
// ---------------------------------------------------------------------------

#[test]
fn fit005_service_rejects_network_paths() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let unc = std::path::Path::new(r"\\fit-invalid-host\share");
    let start = std::time::Instant::now();
    assert!(svc.export_encrypted_backup(unc, "long backup password").is_err());
    assert!(svc.export_cycle_csv(&unc.join("a.csv"), 0).is_err());
    assert!(!svc.inspect_backup(&unc.join("a.fitbackup")).valid);
    assert!(svc.restore_encrypted_backup(&unc.join("a.fitbackup"), "x", "123456").is_err());
    assert!(svc
        .update_vault_preferences(Some(unc.to_string_lossy().to_string()), true, 0)
        .is_err());
    // Ein echter Verbindungsversuch würde Sekunden dauern.
    assert!(start.elapsed().as_secs() < 5);
}

#[test]
fn fit007_relabelled_backup_headers_are_rejected() {
    let (dir, out) = (TestDir::new(), TestDir::new());
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let res = svc.export_encrypted_backup(&out.0, "long backup password").unwrap();
    let good = fs::read(&res.file_path).unwrap();
    assert!(good.starts_with(b"FITBKP05"));
    let probe = out.0.join("probe.bin");
    for (pos, value) in [(7usize, b'1'), (7, b'2'), (8, 0), (12, 1), (25, good[25] ^ 1)] {
        let mut bad = good.clone();
        bad[pos] = value;
        if bad == good {
            continue;
        }
        fs::write(&probe, &bad).unwrap();
        assert!(
            crate::decrypt_backup_auto(&probe, "long backup password", &MockDpapiPort).is_err(),
            "byte {pos}"
        );
    }
}

#[test]
fn fit008_empty_secondary_slot_is_a_real_blob_and_old_vaults_are_upgraded() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let slot_is_blob = || {
        use base64::Engine as _;
        let m = crate::VaultManifest::load(&dir.0).unwrap();
        let raw = base64::engine::general_purpose::STANDARD
            .decode(&m.secondary_slot.wrapped_dek_b64)
            .unwrap();
        MockDpapiPort.unprotect(&raw).is_ok()
    };
    assert!(slot_is_blob());

    // Alter Tresor: rein zufällige Bytes im zweiten Slot.
    let mut old = crate::VaultManifest::load(&dir.0).unwrap();
    old.secondary_slot.wrapped_dek_b64 = "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVphYmNk".into();
    old.save(&dir.0).unwrap();
    svc.lock_vault().unwrap();
    assert!(!slot_is_blob());
    svc.unlock_vault("12341234").unwrap();
    assert!(slot_is_blob());

    // Ein echtes Zweitprofil überlebt weitere Entsperrungen.
    svc.configure_secondary_pin("12341234", "43214321").unwrap();
    svc.lock_vault().unwrap();
    svc.unlock_vault("12341234").unwrap();
    svc.lock_vault().unwrap();
    svc.unlock_vault("43214321").unwrap();

    // Auch dort lässt sich die PIN ändern, sonst verriete sich das Profil.
    svc.change_primary_pin("43214321", "87658765").unwrap();
    svc.lock_vault().unwrap();
    assert_eq!(svc.unlock_vault("43214321").unwrap_err(), DomainError::InvalidPin);
    let sec = svc.unlock_vault("87658765").unwrap();
    assert_eq!(sec.salary_schedule.base_net_salary_cents, 245_000);
    svc.lock_vault().unwrap();
    svc.unlock_vault("12341234").unwrap();
}

#[test]
fn fit009_new_pins_need_six_characters() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    let short = ["1", "2", "3", "4", "5"].concat();
    assert!(svc.initialize_primary_vault(&short, 0, 1, "EUR").is_err());
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    assert!(svc.change_primary_pin("12341234", &short).is_err());
}

#[test]
fn fit010_amounts_and_currencies_are_bounded() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    assert!(svc.initialize_primary_vault("12341234", i64::MAX, 1, "EUR").is_err());
    assert!(svc.initialize_primary_vault("12341234", 0, 1, "XYZ").is_err());
    svc.initialize_primary_vault("12341234", 100_000, 1, "JPY").unwrap();
    assert!(svc.record_salary_and_payday(1_000_000_000_001, 1, None, 0).is_err());
    assert!(svc.record_salary_and_payday(100_050, 1, None, 0).is_err());
    assert!(svc.upsert_debt_obligation(debt_input("100,50", "10,00"), 0).is_err());
    svc.upsert_debt_obligation(debt_input("100,00", "10,00"), 0).unwrap();
}

#[test]
fn fit016_parallel_pin_guesses_run_one_after_another() {
    let dir = TestDir::new();
    let svc = Arc::new(new_service(&dir, date(2026, 12, 10)));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    svc.lock_vault().unwrap();
    let start = std::time::Instant::now();
    let handles: Vec<_> = (0..5)
        .map(|_| {
            let svc = Arc::clone(&svc);
            std::thread::spawn(move || svc.unlock_vault("00000000").unwrap_err())
        })
        .collect();
    for h in handles {
        assert_eq!(h.join().unwrap(), DomainError::InvalidPin);
    }
    // Drei Versuche sind frei, der vierte wartet 1 s, der fünfte 2 s.
    assert!(start.elapsed().as_millis() >= 2_900);
}

// ---------------------------------------------------------------------------
// FIT-003: Schulden-Tilgung
// ---------------------------------------------------------------------------

#[test]
fn fit003_open_installments_stop_once_the_debt_is_fully_planned() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    svc.upsert_debt_obligation(debt_input("1.000,00", "300,00"), 0).unwrap();

    // 300 + 300 + 300 + 100 (Schlussrate), danach nichts mehr.
    let due: Vec<i64> = (0..6)
        .map(|o| {
            svc.build_dashboard_bootstrap(o)
                .unwrap()
                .rollover_strip
                .debt_installments_total_cents
        })
        .collect();
    assert_eq!(due, vec![30_000, 30_000, 30_000, 10_000, 0, 0]);
    let far = svc.build_dashboard_bootstrap(24).unwrap();
    assert_eq!(far.rollover_strip.available_for_next_cycle_cents, -100_000);
    // Getilgte Zyklen tauchen nicht mehr als offener Posten auf.
    assert_eq!(far.cycle_progress.total_item_count, 0);
}

#[test]
fn fit003_paying_cycles_out_of_order_never_exceeds_the_principal() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    let init = svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let c0 = init.cycle_header.cycle_index;
    let id = svc
        .upsert_debt_obligation(debt_input("500,00", "300,00"), 0)
        .unwrap()
        .debts[0]
        .id
        .clone();

    // Checkpoints vorab füllen, damit auch deren Invalidierung geprüft wird.
    svc.build_dashboard_bootstrap(3).unwrap();

    // Erst der spätere, dann der frühere Zyklus: 300 + 200, nicht 300 + 300.
    svc.toggle_item_paid_status(ItemKind::Debt, &id, c0 + 1, 1).unwrap();
    let first = svc.toggle_item_paid_status(ItemKind::Debt, &id, c0, 0).unwrap();
    assert_eq!(first.debts[0].amount_paid_this_cycle_cents, 20_000);
    let end = svc.build_dashboard_bootstrap(3).unwrap();
    assert_eq!(end.debts[0].remaining_balance_cents, 0);
    assert_eq!(end.rollover_strip.available_for_next_cycle_cents, -50_000);

    // Rücknahme öffnet genau diesen Betrag wieder.
    let undone = svc.toggle_item_paid_status(ItemKind::Debt, &id, c0, 0).unwrap();
    assert_eq!(undone.debts[0].payment_status, PaymentStatus::Open);
    assert_eq!(undone.rollover_strip.debt_installments_total_cents, 20_000);
}

#[test]
fn fit003_later_payment_updates_earlier_planned_cycles() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    let init = svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let c0 = init.cycle_header.cycle_index;
    let id = svc
        .upsert_debt_obligation(debt_input("500,00", "300,00"), 0)
        .unwrap()
        .debts[0]
        .id
        .clone();
    svc.build_dashboard_bootstrap(5).unwrap();

    // Zahlung im Zyklus 4: die Planraten davor dürfen zusammen nur noch 200 betragen.
    let paid = svc.toggle_item_paid_status(ItemKind::Debt, &id, c0 + 4, 4).unwrap();
    assert_eq!(paid.rollover_strip.available_for_next_cycle_cents, -50_000);
    assert_eq!(
        svc.build_dashboard_bootstrap(0).unwrap().rollover_strip.debt_installments_total_cents,
        20_000
    );
}

#[test]
fn fit003_marking_a_settled_debt_paid_adds_no_phantom_installment() {
    let dir = TestDir::new();
    let out = TestDir::new();
    let svc = new_service(&dir, date(2026, 12, 10));
    let init = svc.initialize_primary_vault("12341234", 0, 1, "EUR").unwrap();
    let c0 = init.cycle_header.cycle_index;
    let id = svc
        .upsert_debt_obligation(debt_input("300,00", "300,00"), 0)
        .unwrap()
        .debts[0]
        .id
        .clone();
    svc.toggle_item_paid_status(ItemKind::Debt, &id, c0, 0).unwrap();
    let next = svc.toggle_item_paid_status(ItemKind::Debt, &id, c0 + 1, 1).unwrap();
    assert_eq!(next.rollover_strip.debt_installments_total_cents, 0);
    assert_eq!(next.rollover_strip.available_for_next_cycle_cents, -30_000);
    let cat = next.categories.iter().find(|c| c.id == "cat_debt_bank_loan").unwrap();
    assert_eq!(cat.subtotal_cents, 0);

    let csv_path = out.0.join("cycle.csv");
    svc.export_cycle_csv(&csv_path, 1).unwrap();
    assert!(!fs::read_to_string(&csv_path).unwrap().contains("300,00"));
}

// ---------------------------------------------------------------------------
// FIT-004: Zahltagswechsel
// ---------------------------------------------------------------------------

#[test]
fn fit004_payday_change_backward_keeps_salary_subscriptions_and_payments() {
    let dir = TestDir::new();
    // Zahltag 1 -> 15 am 10.12.: der aktuelle Zyklus wandert vom Dezember- auf den November-Index.
    let svc = new_service(&dir, date(2026, 12, 10));
    let init = svc.initialize_primary_vault("12341234", 280_000, 1, "EUR").unwrap();
    let c0 = init.cycle_header.cycle_index;
    let sub = svc.upsert_subscription(gym_input(), 0).unwrap().subscriptions[0].id.clone();
    let debt = svc
        .upsert_debt_obligation(debt_input("1.000,00", "100,00"), 0)
        .unwrap()
        .debts[0]
        .id
        .clone();
    svc.toggle_item_paid_status(ItemKind::Subscription, &sub, c0, 0).unwrap();
    let before = svc.toggle_item_paid_status(ItemKind::Debt, &debt, c0, 0).unwrap();

    let after = svc.record_salary_and_payday(280_000, 15, None, 0).unwrap();
    assert_eq!(after.cycle_header.cycle_index, c0 - 1);
    assert!(!after.cycle_header.is_before_vault_start);
    assert_eq!(after.salary_schedule.base_net_salary_cents, 280_000);
    assert_eq!(after.rollover_strip.salary_cents, 280_000);
    assert_eq!(after.rollover_strip.available_for_next_cycle_cents, 280_000 - 2_000 - 10_000);
    assert_eq!(after.subscriptions.len(), 1);
    assert_eq!(after.subscriptions[0].payment_status, PaymentStatus::Paid);
    assert_eq!(after.debts[0].payment_status, PaymentStatus::Paid);
    assert_eq!(
        after.rollover_strip.available_for_next_cycle_cents,
        before.rollover_strip.available_for_next_cycle_cents
    );

    // Hin und zurück ist verlustfrei.
    let back = svc.record_salary_and_payday(280_000, 1, None, 0).unwrap();
    assert_eq!(back.cycle_header.cycle_index, c0);
    assert_eq!(
        back.rollover_strip.available_for_next_cycle_cents,
        before.rollover_strip.available_for_next_cycle_cents
    );
}

#[test]
fn fit004_payday_change_forward_does_not_double_charge() {
    let dir = TestDir::new();
    // Zahltag 15 -> 1 am 10.12.: November-Index wird zum Dezember-Index.
    let svc = new_service(&dir, date(2026, 12, 10));
    let init = svc.initialize_primary_vault("12341234", 280_000, 15, "EUR").unwrap();
    let c0 = init.cycle_header.cycle_index;
    let sub = svc.upsert_subscription(gym_input(), 0).unwrap().subscriptions[0].id.clone();
    svc.toggle_item_paid_status(ItemKind::Subscription, &sub, c0, 0).unwrap();

    let after = svc.record_salary_and_payday(280_000, 1, None, 0).unwrap();
    assert_eq!(after.cycle_header.cycle_index, c0 + 1);
    assert_eq!(after.rollover_strip.previous_carryover_cents, 0);
    assert_eq!(after.rollover_strip.available_for_next_cycle_cents, 278_000);
    assert_eq!(after.subscriptions[0].payment_status, PaymentStatus::Paid);
}

#[test]
fn fit004_payday_change_preserves_history_of_several_cycles() {
    let dir = TestDir::new();
    let svc = new_service(&dir, date(2026, 10, 20));
    svc.initialize_primary_vault("12341234", 100_000, 1, "EUR").unwrap();
    // Abo mit Preisänderung und Ende sowie Gehaltserhöhung in aufeinanderfolgenden Zyklen.
    let sub = svc.upsert_subscription(gym_input(), 0).unwrap().subscriptions[0].id.clone();
    let mut pricier = gym_input();
    pricier.id = Some(sub.clone());
    pricier.amount_raw = "30,00".into();
    svc.upsert_subscription(pricier, 1).unwrap();
    svc.delete_subscription(&sub, 2).unwrap();
    svc.record_salary_and_payday(120_000, 1, None, 1).unwrap();
    svc.record_salary_and_payday(150_000, 1, None, 2).unwrap();

    svc.set_today_for_test(Some(date(2026, 12, 10)));
    let expected = 100_000 + 120_000 + 150_000 - 2_000 - 3_000;
    let before = svc.build_dashboard_bootstrap(0).unwrap();
    assert_eq!(before.rollover_strip.available_for_next_cycle_cents, expected);

    for payday in [15u8, 31, 5, 28, 1] {
        let after = svc.record_salary_and_payday(150_000, payday, None, 0).unwrap();
        assert_eq!(
            after.rollover_strip.available_for_next_cycle_cents, expected,
            "payday {payday}"
        );
        assert_eq!(after.rollover_strip.salary_cents, 150_000, "payday {payday}");
        assert_eq!(
            svc.build_dashboard_bootstrap(-2).unwrap().rollover_strip.salary_cents,
            100_000,
            "payday {payday}"
        );
        let before_start = svc.build_dashboard_bootstrap(-3).unwrap();
        assert!(before_start.cycle_header.is_before_vault_start, "payday {payday}");
        assert_eq!(before_start.rollover_strip.salary_cents, 0, "payday {payday}");
    }
}
