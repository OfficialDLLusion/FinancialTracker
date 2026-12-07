// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::collections::BTreeMap;

use chrono::{Days, Months, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::error::DomainError;

/// Longest supported term, renewal or notice period in months.
pub const MAX_CONTRACT_MONTHS: u16 = 600;
/// Schutz gegen Endlosschleifen bei sehr alten Verträgen mit kurzer Verlängerung.
const MAX_RENEWAL_STEPS: u32 = 5_000;

/// Unit of a cancellation notice period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, specta::Type)]
pub enum NoticeUnit {
    Days,
    Weeks,
    #[default]
    Months,
}

impl NoticeUnit {
    /// Returns the canonical database storage key.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Days => "Days",
            Self::Weeks => "Weeks",
            Self::Months => "Months",
        }
    }

    /// Parses a stored notice unit.
    pub fn from_str(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "Days" => Ok(Self::Days),
            "Weeks" => Ok(Self::Weeks),
            "Months" => Ok(Self::Months),
            _ => Err(DomainError::StorageFailure("Unknown notice unit.".into())),
        }
    }
}

/// Dates and periods that decide when a contract can be cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractTerms {
    pub start_date: Option<NaiveDate>,
    /// Minimum term in months, `0` without a minimum term.
    pub term_months: u16,
    /// Automatic renewal in months, `0` when the contract runs open ended after its term.
    pub renewal_months: u16,
    pub notice_value: u16,
    pub notice_unit: NoticeUnit,
}

/// Next chance to leave a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancellationWindow {
    /// Last day on which the notice must reach the provider. `None` for open ended contracts.
    pub cancel_by: Option<NaiveDate>,
    /// Last contract day if the notice arrives in time.
    pub ends_on: NaiveDate,
}

impl ContractTerms {
    /// Rejects periods and dates outside the supported range.
    pub fn validate(&self) -> Result<(), DomainError> {
        use chrono::Datelike;
        let notice_limit = match self.notice_unit {
            NoticeUnit::Days => 3_650,
            NoticeUnit::Weeks => 520,
            NoticeUnit::Months => 120,
        };
        if self.term_months > MAX_CONTRACT_MONTHS
            || self.renewal_months > MAX_CONTRACT_MONTHS
            || self.notice_value > notice_limit
            || self
                .start_date
                .is_some_and(|d| !(1900..=2200).contains(&d.year()))
        {
            return Err(DomainError::InvalidDate);
        }
        Ok(())
    }

    fn shift_by_notice(&self, date: NaiveDate, backwards: bool) -> Option<NaiveDate> {
        let n = self.notice_value;
        match (self.notice_unit, backwards) {
            // Monatsenden werden abgerundet, die Frist liegt also nie zu spät.
            (NoticeUnit::Months, true) => date.checked_sub_months(Months::new(u32::from(n))),
            (NoticeUnit::Months, false) => date.checked_add_months(Months::new(u32::from(n))),
            (unit, back) => {
                let days = Days::new(u64::from(n) * if unit == NoticeUnit::Weeks { 7 } else { 1 });
                if back {
                    date.checked_sub_days(days)
                } else {
                    date.checked_add_days(days)
                }
            }
        }
    }

    /// Last contract day after `months` full months, counted from the start date.
    fn last_day_after(start: NaiveDate, months: u32) -> Option<NaiveDate> {
        start.checked_add_months(Months::new(months))?.pred_opt()
    }

    /// Computes the next cancellation window as seen on `today`, or `None` without enough data.
    pub fn next_window(&self, today: NaiveDate) -> Option<CancellationWindow> {
        let Some(start) = self.start_date else {
            // Ohne Beginn lässt sich nur ein jederzeit kündbarer Vertrag berechnen.
            if self.term_months > 0 || self.renewal_months > 0 {
                return None;
            }
            return Some(CancellationWindow {
                cancel_by: None,
                ends_on: self.shift_by_notice(today, false)?,
            });
        };

        let fixed_window = |months: u32| -> Option<CancellationWindow> {
            let ends_on = Self::last_day_after(start, months)?;
            Some(CancellationWindow {
                cancel_by: Some(self.shift_by_notice(ends_on, true)?),
                ends_on,
            })
        };
        let still_possible =
            |w: &CancellationWindow| w.cancel_by.is_some_and(|deadline| deadline >= today);

        let term = u32::from(self.term_months);
        if term > 0 {
            let window = fixed_window(term)?;
            if still_possible(&window) {
                return Some(window);
            }
        }
        if self.renewal_months == 0 {
            let earliest = self.shift_by_notice(today.max(start), false)?;
            let term_end = if term > 0 {
                Self::last_day_after(start, term)?
            } else {
                earliest
            };
            return Some(CancellationWindow {
                cancel_by: None,
                ends_on: earliest.max(term_end),
            });
        }
        // Immer vom Beginn aus rechnen, sonst wandert der 31. durch kurze Monate.
        (1..=MAX_RENEWAL_STEPS)
            .map_while(|k| fixed_window(term + k * u32::from(self.renewal_months)))
            .find(still_possible)
    }
}

/// One recorded payment used to find repeating expenses.
#[derive(Debug, Clone)]
pub struct PaymentRecord {
    pub title: String,
    pub amount_cents: i64,
    pub date: NaiveDate,
}

/// A series of similar payments that looks like a running contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringPayment {
    /// Normalized title, stable across payments.
    pub key: String,
    pub title: String,
    pub amount_cents: i64,
    pub interval_months: u16,
    pub payments: u32,
}

/// Reduces a title to its words so that "Strom 03/2026" and "Strom 04/2026" match.
pub fn normalize_payment_title(raw: &str) -> String {
    raw.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().any(|c| !c.is_numeric()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Finds payments that repeat monthly, quarterly, half yearly or yearly and are still running.
pub fn detect_recurring(payments: &[PaymentRecord], today: NaiveDate) -> Vec<RecurringPayment> {
    // Monate, erlaubte Abstände in Tagen, nötige Zahlungen.
    const PATTERNS: [(u16, i64, i64, usize); 4] = [
        (1, 24, 38, 3),
        (3, 80, 102, 3),
        (6, 168, 198, 2),
        (12, 350, 381, 2),
    ];

    let mut groups: BTreeMap<String, Vec<&PaymentRecord>> = BTreeMap::new();
    for payment in payments.iter().filter(|p| p.date <= today && p.amount_cents > 0) {
        let key = normalize_payment_title(&payment.title);
        if !key.is_empty() {
            groups.entry(key).or_default().push(payment);
        }
    }

    let mut found = Vec::new();
    for (key, mut group) in groups {
        group.sort_by_key(|p| p.date);
        let Some(last) = group.last().copied() else {
            continue;
        };
        let gaps: Vec<i64> = group
            .windows(2)
            .map(|pair| (pair[1].date - pair[0].date).num_days())
            .collect();
        let mut amounts: Vec<i64> = group.iter().map(|p| p.amount_cents).collect();
        amounts.sort_unstable();
        let median = amounts[amounts.len() / 2];
        // Höchstens 25 % Abweichung, sonst sind es eher Einkäufe als ein Vertrag.
        let steady = amounts
            .iter()
            .all(|a| (a - median).abs().saturating_mul(4) <= median);
        if !steady {
            continue;
        }
        let matching = PATTERNS.iter().find(|(_, min, max, needed)| {
            group.len() >= *needed
                && gaps.iter().all(|g| (*min..=*max).contains(g))
                && (today - last.date).num_days() <= *max + *max / 2
        });
        if let Some((interval_months, ..)) = matching {
            found.push(RecurringPayment {
                key,
                title: last.title.clone(),
                amount_cents: last.amount_cents,
                interval_months: *interval_months,
                payments: group.len() as u32,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn terms(start: NaiveDate, term: u16, renewal: u16, notice: u16, unit: NoticeUnit) -> ContractTerms {
        ContractTerms {
            start_date: Some(start),
            term_months: term,
            renewal_months: renewal,
            notice_value: notice,
            notice_unit: unit,
        }
    }

    #[test]
    fn minimum_term_deadline_then_open_ended() {
        let t = terms(d(2025, 1, 15), 24, 0, 1, NoticeUnit::Months);
        let w = t.next_window(d(2026, 12, 7)).unwrap();
        assert_eq!(w.ends_on, d(2027, 1, 14));
        assert_eq!(w.cancel_by, Some(d(2026, 12, 14)));
        // Am letzten Tag geht es noch, danach läuft der Vertrag unbefristet weiter.
        assert_eq!(t.next_window(d(2026, 12, 14)).unwrap(), w);
        let late = t.next_window(d(2026, 12, 15)).unwrap();
        assert_eq!(late.cancel_by, None);
        assert_eq!(late.ends_on, d(2027, 1, 15));
        // Frist kürzer als der Rest der Laufzeit: nie vor dem Laufzeitende.
        let short = terms(d(2026, 1, 1), 12, 0, 60, NoticeUnit::Days);
        assert_eq!(short.next_window(d(2026, 11, 2)).unwrap().ends_on, d(2027, 1, 1));
    }

    #[test]
    fn missed_deadline_moves_to_next_renewal() {
        let t = terms(d(2024, 1, 1), 12, 12, 3, NoticeUnit::Months);
        let w = t.next_window(d(2026, 9, 30)).unwrap();
        assert_eq!(w.cancel_by, Some(d(2026, 9, 30)));
        assert_eq!(w.ends_on, d(2026, 12, 31));
        let next = t.next_window(d(2026, 10, 1)).unwrap();
        assert_eq!(next.ends_on, d(2027, 12, 31));
    }

    #[test]
    fn month_ends_and_leap_days_do_not_drift() {
        let t = terms(d(2024, 8, 31), 0, 1, 14, NoticeUnit::Days);
        let w = t.next_window(d(2027, 3, 10)).unwrap();
        assert_eq!(w.ends_on, d(2027, 3, 30));
        assert_eq!(w.cancel_by, Some(d(2027, 3, 16)));
        let leap = terms(d(2024, 2, 29), 12, 12, 6, NoticeUnit::Weeks);
        assert_eq!(leap.next_window(d(2024, 3, 1)).unwrap().ends_on, d(2025, 2, 27));
        assert_eq!(leap.next_window(d(2027, 12, 1)).unwrap().ends_on, d(2028, 2, 28));
    }

    #[test]
    fn missing_start_and_extreme_values_never_panic() {
        let mut t = terms(d(1900, 1, 1), 0, 1, 1, NoticeUnit::Months);
        assert!(t.next_window(d(2026, 12, 7)).is_some());
        t.start_date = None;
        assert_eq!(t.next_window(d(2026, 12, 7)), None);
        t.renewal_months = 0;
        assert_eq!(t.next_window(d(2026, 12, 7)).unwrap().ends_on, d(2027, 1, 7));
        t.start_date = Some(NaiveDate::MAX);
        assert!(t.validate().is_err());
        let _ = t.next_window(NaiveDate::MAX);
        t.start_date = Some(d(2026, 1, 1));
        t.term_months = MAX_CONTRACT_MONTHS + 1;
        assert!(t.validate().is_err());
    }

    #[test]
    fn detection_finds_contracts_but_not_groceries() {
        let pay = |title: &str, cents: i64, date: NaiveDate| PaymentRecord {
            title: title.into(),
            amount_cents: cents,
            date,
        };
        let list = vec![
            pay("Strom 09/2026", 8_900, d(2026, 9, 3)),
            pay("Strom 10/2026", 8_900, d(2026, 10, 2)),
            pay("Strom 11/2026", 9_400, d(2026, 11, 3)),
            pay("Haftpflicht", 6_500, d(2025, 11, 20)),
            pay("Haftpflicht", 6_700, d(2026, 11, 18)),
            pay("Supermarkt", 4_000, d(2026, 11, 1)),
            pay("Supermarkt", 4_100, d(2026, 11, 8)),
            pay("Supermarkt", 4_050, d(2026, 11, 15)),
            pay("Altes Abo", 999, d(2025, 1, 1)),
            pay("Altes Abo", 999, d(2025, 2, 1)),
            pay("Altes Abo", 999, d(2025, 3, 1)),
            pay("Tanken", 3_000, d(2026, 9, 1)),
            pay("Tanken", 9_000, d(2026, 10, 1)),
            pay("Tanken", 5_000, d(2026, 11, 1)),
            pay("2026", 5_000, d(2026, 11, 1)),
        ];
        let found = detect_recurring(&list, d(2026, 12, 7));
        let names: Vec<_> = found.iter().map(|f| (f.key.as_str(), f.interval_months)).collect();
        assert_eq!(names, [("haftpflicht", 12), ("strom", 1)]);
        assert_eq!(found[1].amount_cents, 9_400);
    }
}