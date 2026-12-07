// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

pub mod contract;
pub mod copy;
pub mod debt;
pub mod entities;
pub mod error;
pub mod lexorank;
pub mod money;
pub mod payday;
pub mod rollover;

pub use contract::{CancellationWindow, ContractTerms, NoticeUnit, PaymentRecord, RecurringPayment};
pub use copy::{contains_forbidden_dash, sanitize_ui_copy, UiCopy, FORBIDDEN_DASHES};
pub use debt::{planned_installment_cents, DebtObligation, IbanCode};
pub use entities::{
    default_categories, validate_billing_month, validate_title, BillingCadence, CalendarDate,
    Category, CategoryScope, OneTimeExpense, PaymentStatus, SalarySchedule, Subscription,
};
pub use error::DomainError;
pub use lexorank::LexoRank;
pub use money::{
    currency_display_unit, format_amount, format_date_csv, format_date_human, format_date_short,
    check_minor_units, is_zero_decimal_currency, month_short, parse_decimal_to_cents,
    PredefinedCurrency, MAX_SAFE_AMOUNT_CENTS, PREDEFINED_CURRENCIES,
};
pub use payday::{BillingCycle, PaydayAnchor};
pub use rollover::{MonthlyRollover, PeriodSnapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn payday_clamping_handles_leap_and_non_leap_february() {
        let anchor_31 = PaydayAnchor::new(31).unwrap();
        assert_eq!(
            anchor_31.clamped_date(2026, 2),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
        assert_eq!(
            anchor_31.clamped_date(2024, 2),
            NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
        );
        assert_eq!(
            anchor_31.clamped_date(2026, 4),
            NaiveDate::from_ymd_opt(2026, 4, 30).unwrap()
        );

        assert_eq!(PaydayAnchor::new(0), Err(DomainError::InvalidPaydayDay));
        assert_eq!(PaydayAnchor::new(32), Err(DomainError::InvalidPaydayDay));
    }

    #[test]
    fn billing_cycles_are_gapless_across_36_months() {
        for day in [1u8, 15, 29, 30, 31] {
            let anchor = PaydayAnchor::new(day).unwrap();
            let start_idx = 2024 * 12; // Jan 2024
            let mut prev_end: Option<NaiveDate> = None;

            for offset in 0..36 {
                let cycle = BillingCycle::from_index(anchor, start_idx + offset);
                assert!(cycle.start_date <= cycle.end_date);
                assert!(!contains_forbidden_dash(&cycle.label));
                assert!(!contains_forbidden_dash(&cycle.short_range));

                if let Some(prev) = prev_end {
                    assert_eq!(
                        prev.succ_opt().unwrap(),
                        cycle.start_date,
                        "gap found at day={day}, offset={offset}"
                    );
                }

                // Every day inside [start_date, end_date] resolves back to this cycle.
                assert_eq!(
                    BillingCycle::cycle_for_date(anchor, cycle.start_date).cycle_index,
                    cycle.cycle_index
                );
                assert_eq!(
                    BillingCycle::cycle_for_date(anchor, cycle.end_date).cycle_index,
                    cycle.cycle_index
                );

                prev_end = Some(cycle.end_date);
            }
        }

        let anchor_15 = PaydayAnchor::new(15).unwrap();
        let nov_cycle = BillingCycle::cycle_for_date(
            anchor_15,
            NaiveDate::from_ymd_opt(2026, 10, 20).unwrap(),
        );
        assert_eq!(nov_cycle.label, "NOVEMBER 2026");
        assert_eq!(nov_cycle.short_range, "Oct 15, 2026 to Nov 14, 2026");
        assert_eq!(nov_cycle.cycle_days(), 31);
        assert_eq!(
            nov_cycle.day_offset(NaiveDate::from_ymd_opt(2026, 10, 15).unwrap()),
            Some(0)
        );
        assert_eq!(
            nov_cycle.day_offset(NaiveDate::from_ymd_opt(2026, 11, 14).unwrap()),
            Some(30)
        );
        assert_eq!(
            nov_cycle.day_offset(NaiveDate::from_ymd_opt(2026, 10, 14).unwrap()),
            None
        );
        assert_eq!(
            nov_cycle.occurrence_date_in_cycle(20),
            NaiveDate::from_ymd_opt(2026, 10, 20).unwrap()
        );
        assert_eq!(
            nov_cycle.occurrence_date_in_cycle(5),
            NaiveDate::from_ymd_opt(2026, 11, 5).unwrap()
        );
        assert_eq!(
            nov_cycle.occurrence_date_in_cycle(31),
            NaiveDate::from_ymd_opt(2026, 10, 31).unwrap()
        );

        let march_cycle = BillingCycle::cycle_for_date(
            anchor_15,
            NaiveDate::from_ymd_opt(2026, 2, 20).unwrap(),
        );
        assert_eq!(
            march_cycle.occurrence_date_in_cycle(31),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );

        let next = BillingCycle::cycle_at_offset(
            anchor_15,
            NaiveDate::from_ymd_opt(2026, 10, 20).unwrap(),
            1,
        );
        assert_eq!(next.cycle_index, nov_cycle.cycle_index + 1);
    }

    #[test]
    fn iban_mod97_validation_chunking_and_masking() {
        let valid = IbanCode::parse("de89 3704 0044 0532 0130 00").unwrap();
        assert_eq!(valid.electronic(), "DE89370400440532013000");
        assert_eq!(valid.formatted_chunks(), "DE89 3704 0044 0532 0130 00");
        assert_eq!(valid.masked_display(), "DE89 •••• •••• 3000");

        let nl = IbanCode::parse("NL91 ABNA 0417 1643 00").unwrap();
        assert_eq!(nl.masked_display(), "NL91 •••• •••• 4300");

        let invalid_checksum = IbanCode::parse("DE89 3704 0044 0532 0130 01");
        assert!(matches!(invalid_checksum, Err(DomainError::InvalidIban(_))));

        let invalid_empty = IbanCode::parse("   ");
        assert!(matches!(invalid_empty, Err(DomainError::InvalidIban(_))));
    }

    #[test]
    fn lexorank_ordering_between_and_rebalance() {
        let initial = LexoRank::initial();
        let before = LexoRank::between(None, Some(&initial));
        let after = LexoRank::between(Some(&initial), None);
        assert!(before < initial);
        assert!(initial < after);

        let mid = LexoRank::between(Some(&before), Some(&initial));
        assert!(before < mid && mid < initial);

        // Stress repeated adjacent insertions at the front and middle.
        let mut a = LexoRank("a".to_string());
        let b = LexoRank("b".to_string());
        for _ in 0..32 {
            let next = LexoRank::between(Some(&a), Some(&b));
            assert!(a < next && next < b, "failed ordering: {a:?} < {next:?} < {b:?}");
            a = next;
        }

        let rebalanced = LexoRank::rebalance(25);
        assert_eq!(rebalanced.len(), 25);
        for pair in rebalanced.windows(2) {
            assert!(pair[0] < pair[1]);
        }
    }

    #[test]
    fn decimal_parsing_and_zero_hyphen_formatting() {
        assert_eq!(parse_decimal_to_cents("1250").unwrap(), 125_000);
        assert_eq!(parse_decimal_to_cents("1.250,50").unwrap(), 125_050);
        assert_eq!(parse_decimal_to_cents("1,250.50").unwrap(), 125_050);
        assert_eq!(parse_decimal_to_cents("19,99").unwrap(), 1_999);
        assert_eq!(parse_decimal_to_cents("2.500,00 €").unwrap(), 250_000);
        assert_eq!(parse_decimal_to_cents("1250.50 $").unwrap(), 125_050);
        assert_eq!(parse_decimal_to_cents("49,99 £").unwrap(), 4_999);
        assert_eq!(parse_decimal_to_cents("0,00").unwrap(), 0);
        assert_eq!(parse_decimal_to_cents("12,345"), Err(DomainError::InvalidAmount));
        assert_eq!(parse_decimal_to_cents("12.345"), Err(DomainError::InvalidAmount));
        assert_eq!(parse_decimal_to_cents("-10,00"), Err(DomainError::InvalidAmount));
        assert_eq!(parse_decimal_to_cents("abc"), Err(DomainError::InvalidAmount));

        assert_eq!(format_amount(125_000, "EUR", false), "1.250,00 €");
        assert_eq!(format_amount(1_999, "EUR", true), "19,99 €");
        assert_eq!(format_amount(-4_500, "EUR", false), "45,00 €");
        assert_eq!(format_amount(0, "EUR", true), "0,00 €");
        assert_eq!(format_amount(125_000, "CHF", false), "1.250,00 CHF");
        assert_eq!(format_amount(250_000, "USD", false), "2.500,00 $");
        assert_eq!(format_amount(1_999, "USD", true), "19,99 $");
        assert_eq!(format_amount(250_000, "GBP", false), "2.500,00 £");
        assert_eq!(format_amount(250_000, "PLN", false), "2.500,00 zł");
        assert_eq!(format_amount(250_000, "CZK", false), "2.500,00 Kč");
        assert_eq!(format_amount(250_000, "SEK", false), "2.500,00 kr");
        assert_eq!(format_amount(250_000, "CAD", false), "2.500,00 CA$");
        assert_eq!(format_amount(250_000, "AED", false), "2.500,00 AED");

        let sample_date = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        assert_eq!(format_date_human(sample_date), "Nov 14, 2026");
        assert_eq!(format_date_short(sample_date), "Nov 14, 2026");
        assert_eq!(format_date_csv(sample_date), "2026/11/14");

        let cal = CalendarDate::from_naive(sample_date);
        assert_eq!(
            cal,
            CalendarDate {
                year: 2026,
                month: 11,
                day: 14
            }
        );
        assert_eq!(cal.to_naive().unwrap(), sample_date);
        assert_eq!(cal.format_slash(), "2026/11/14");
        assert!(CalendarDate {
            year: 2026,
            month: 2,
            day: 30
        }
        .to_naive()
        .is_err());
    }

    #[test]
    fn monthly_rollover_computes_exact_i64_snapshot() {
        let cycle_index = 2026 * 12 + 9; // Oct start
        let subs = vec![
            Subscription {
                id: "s1".into(),
                title: "Music".into(),
                amount_cents: 1_099,
                cadence: BillingCadence::Monthly,
                billing_day: 5,
                category_id: "cat_sub_streaming".into(),
                active: true,
                created_cycle_index: cycle_index - 1,
                sort_rank: LexoRank::initial(),
                payment_status: PaymentStatus::Paid,
                paid_at: Some("2026/10/20".into()),
                billing_month: None,
            },
            Subscription {
                id: "s2".into(),
                title: "Paused Gym".into(),
                amount_cents: 3_000,
                cadence: BillingCadence::Monthly,
                billing_day: 10,
                category_id: "cat_sub_fitness".into(),
                active: false,
                created_cycle_index: cycle_index - 2,
                sort_rank: LexoRank::initial(),
                payment_status: PaymentStatus::Open,
                paid_at: None,
                billing_month: None,
            },
            Subscription {
                id: "s3".into(),
                title: "Annual Cloud".into(),
                amount_cents: 11_999,
                cadence: BillingCadence::Yearly,
                billing_day: 18,
                category_id: "cat_sub_software".into(),
                active: true,
                created_cycle_index: cycle_index,
                sort_rank: LexoRank::initial(),
                payment_status: PaymentStatus::Paid,
                paid_at: Some("2026/10/20".into()),
                billing_month: None,
            },
        ];
        assert_eq!(subs[0].monthly_equivalent_cents(), 1_099);
        assert_eq!(subs[2].monthly_equivalent_cents(), 1_000);

        let mut yearly_probe = subs[2].clone();
        yearly_probe.amount_cents = 102;
        assert_eq!(yearly_probe.monthly_equivalent_cents(), 9);
        yearly_probe.amount_cents = 101;
        assert_eq!(yearly_probe.monthly_equivalent_cents(), 8);

        let expenses = vec![
            OneTimeExpense {
                id: "e1".into(),
                title: "Groceries".into(),
                amount_cents: 8_550,
                occurred_on: NaiveDate::from_ymd_opt(2026, 10, 21).unwrap(),
                cycle_index,
                category_id: "cat_exp_groceries".into(),
                payment_status: PaymentStatus::Paid,
                sort_rank: LexoRank::initial(),
            },
            OneTimeExpense {
                id: "e2".into(),
                title: "Future Cycle Item".into(),
                amount_cents: 9_999,
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(),
                cycle_index: cycle_index + 1,
                category_id: "cat_exp_groceries".into(),
                payment_status: PaymentStatus::Open,
                sort_rank: LexoRank::initial(),
            },
        ];

        let debts = vec![DebtObligation {
            id: "d1".into(),
            creditor_name: "Nord Bank".into(),
            iban: Some(IbanCode::parse("DE89 3704 0044 0532 0130 00").unwrap()),
            category_id: "cat_debt_bank_loan".into(),
            total_principal_cents: 100_000,
            monthly_installment_cents: 15_000,
            initial_paid_cents: 0,
            remaining_balance_cents: 85_000,
            active: true,
            created_cycle_index: cycle_index,
            sort_rank: LexoRank::initial(),
            payment_status: PaymentStatus::Open,
            amount_paid_this_cycle_cents: 0,
            planned_installment_cents: 15_000,
            paid_at: None,
        }];

        let snap = MonthlyRollover::compute_snapshot(
            cycle_index,
            25_000,
            300_000,
            &subs,
            &expenses,
            &debts,
        );

        assert_eq!(snap.subscriptions_total_cents, 2_099);
        assert_eq!(snap.single_expenses_total_cents, 8_550);
        assert_eq!(snap.debt_installments_total_cents, 15_000);
        assert_eq!(snap.total_committed_cents, 25_649);
        assert_eq!(snap.total_paid_cents, 10_649);
        assert_eq!(snap.settled_count, 3);
        assert_eq!(snap.total_item_count, 4);
        assert_eq!(snap.available_for_next_cycle_cents, 25_000 + 300_000 - 25_649);
    }

    #[test]
    fn yearly_billing_month_charges_full_amount_once_per_year() {
        let anchor = PaydayAnchor::new(15).unwrap();
        let sub = Subscription {
            id: "y1".into(),
            title: "Annual Insurance".into(),
            amount_cents: 24_000,
            cadence: BillingCadence::Yearly,
            billing_day: 20,
            category_id: "cat_sub_software".into(),
            active: true,
            created_cycle_index: 0,
            sort_rank: LexoRank::initial(),
            payment_status: PaymentStatus::Open,
            paid_at: None,
            billing_month: Some(3),
        };

        // Exactly one cycle in any 12 consecutive cycles charges the full amount.
        let start = 2026 * 12;
        let mut charged = Vec::new();
        for idx in start..start + 12 {
            let cycle = BillingCycle::from_index(anchor, idx);
            if let Some(cents) = sub.charge_for_cycle(&cycle) {
                charged.push((idx, cents));
            }
        }
        assert_eq!(charged.len(), 1);
        assert_eq!(charged[0].1, 24_000);
        let cycle = BillingCycle::from_index(anchor, charged[0].0);
        assert_eq!(
            sub.charge_date_in_cycle(&cycle),
            NaiveDate::from_ymd_opt(2026, 3, 20)
        );

        // Without a billing month the yearly amount is spread across cycles (1.0 behaviour).
        let mut spread = sub.clone();
        spread.billing_month = None;
        assert_eq!(
            spread.charge_for_cycle(&BillingCycle::from_index(anchor, start)),
            Some(2_000)
        );

        let snap = MonthlyRollover::compute_snapshot_for_cycle(&cycle, 0, 100_000, &[sub], &[], &[]);
        assert_eq!(snap.subscriptions_total_cents, 24_000);
        assert_eq!(snap.available_for_next_cycle_cents, 76_000);

        assert_eq!(validate_billing_month(Some(13)), Err(DomainError::InvalidDate));
        assert_eq!(validate_billing_month(Some(12)), Ok(Some(12)));
    }

    #[test]
    fn amounts_are_bounded_grouped_and_respect_currency_units() {
        // FIT-010: Obergrenze
        assert_eq!(parse_decimal_to_cents("10000000000").unwrap(), MAX_SAFE_AMOUNT_CENTS);
        assert!(parse_decimal_to_cents("10000000000,01").is_err());
        // FIT-029: Tausendergruppen
        assert_eq!(parse_decimal_to_cents("12.345.678,90").unwrap(), 1_234_567_890);
        for bad in ["1.2,50", "1.2.3,45", "1234.567,00", "1,2.50", ".250,00"] {
            assert!(parse_decimal_to_cents(bad).is_err(), "{bad}");
        }
        // FIT-028: Yen kennt keine Nachkommastellen
        assert_eq!(format_amount(150_000, "JPY", false), "1.500 ¥");
        assert!(check_minor_units(150_050, "JPY").is_err());
        assert!(check_minor_units(150_050, "EUR").is_ok());
        // FIT-042: Richtungs-Overrides und Steuerzeichen
        assert_eq!(validate_title("Mie\u{202E}te\u{0007}").unwrap(), "Miete");
        assert!(validate_title("\u{202E}").is_err());
        assert!(LexoRank::parse("a1z".into()).is_some());
        assert!(LexoRank::parse("A".into()).is_none());
        assert!(LexoRank::parse("z".repeat(600)).is_none());
    }

    #[test]
    fn spread_yearly_subscription_sums_exactly_to_the_yearly_amount() {
        let anchor = PaydayAnchor::new(1).unwrap();
        for amount in [1i64, 11, 100, 11_999, 99_995] {
            let sub = Subscription {
                id: "y".into(),
                title: "Yearly".into(),
                amount_cents: amount,
                cadence: BillingCadence::Yearly,
                billing_day: 1,
                category_id: "c".into(),
                active: true,
                created_cycle_index: 0,
                sort_rank: LexoRank::initial(),
                payment_status: PaymentStatus::Open,
                paid_at: None,
                billing_month: None,
            };
            // Auch über einen Jahreswechsel hinweg, also ab beliebigem Monat.
            let sum: i64 = (24_317..24_329)
                .map(|c| sub.charge_for_cycle(&BillingCycle::from_index(anchor, c)).unwrap())
                .sum();
            assert_eq!(sum, amount);
        }
    }

    #[test]
    fn extreme_cycle_indices_never_panic() {
        let anchor = PaydayAnchor::new(31).unwrap();
        for idx in [i32::MIN, i32::MIN + 1, -1, 0, i32::MAX - 1, i32::MAX] {
            let cycle = BillingCycle::from_index(anchor, idx);
            assert!(cycle.start_date <= cycle.end_date);
        }
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let _ = BillingCycle::cycle_at_offset(anchor, today, i32::MAX);
        let _ = BillingCycle::cycle_at_offset(anchor, today, i32::MIN);
    }

    #[test]
    fn strict_zero_hyphen_audit_across_copy_errors_and_formatters() {
        for text in UiCopy::all_constants() {
            assert!(
                !contains_forbidden_dash(text),
                "UiCopy constant contains forbidden dash: {text}"
            );
        }

        assert_eq!(sanitize_ui_copy("one-time auto–lock — test − end"), "one time auto lock test end");
        assert_eq!(
            sanitize_ui_copy("Offline Vault · Saved Locally / 2026/11/14"),
            "Offline Vault · Saved Locally / 2026/11/14"
        );
        for ch in FORBIDDEN_DASHES {
            let sample = format!("a{ch}b");
            assert!(
                contains_forbidden_dash(&sample),
                "contains_forbidden_dash must detect U+{:04X}",
                ch as u32
            );
            assert_eq!(
                sanitize_ui_copy(&sample),
                "a b",
                "sanitize_ui_copy must replace U+{:04X}",
                ch as u32
            );
        }

        let errors = [
            DomainError::InvalidPin,
            DomainError::VaultLocked,
            DomainError::VaultAlreadyInitialized,
            DomainError::VaultNotInitialized,
            DomainError::InvalidPaydayDay,
            DomainError::InvalidAmount,
            DomainError::InvalidTitle,
            DomainError::InvalidDate,
            DomainError::InvalidCurrency,
            DomainError::CycleOutOfRange,
            DomainError::TooManyAttempts,
            DomainError::InvalidIban("Invalid checksum".into()),
            DomainError::EntityNotFound("Record 42".into()),
            DomainError::CategoryInUse("Groceries".into()),
            DomainError::StorageFailure("Read error".into()),
            DomainError::CryptoFailure("Decryption failed".into()),
            DomainError::ExportFailure("Write failed".into()),
            DomainError::OsSecurityFailure("DPAPI failed".into()),
        ];

        for err in errors {
            let msg = err.to_string();
            assert!(
                !contains_forbidden_dash(&msg),
                "DomainError display contains forbidden dash: {msg}"
            );
        }

        for amount in [0i64, 1999, -4500, 125_000, i64::MIN + 1] {
            for outflow in [false, true] {
                for curr in PREDEFINED_CURRENCIES {
                    assert!(!contains_forbidden_dash(curr.code));
                    assert!(!contains_forbidden_dash(curr.unit));
                    assert!(!contains_forbidden_dash(curr.name));
                    let s = format_amount(amount, curr.code, outflow);
                    assert!(!contains_forbidden_dash(&s), "Formatted amount has dash: {s}");
                    assert!(
                        !s.contains('(') && !s.contains(')'),
                        "Formatted amount has parentheses: {s}"
                    );
                }
            }
        }

        let d = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        assert!(!contains_forbidden_dash(&format_date_human(d)));
        assert!(!contains_forbidden_dash(&format_date_short(d)));
        assert!(!contains_forbidden_dash(&format_date_csv(d)));

        for cat in default_categories() {
            assert!(!contains_forbidden_dash(&cat.title));
        }
    }
}
