// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::error::DomainError;
use crate::lexorank::LexoRank;
use crate::payday::BillingCycle;

/// Structured calendar date exchanged without locale ambiguity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    /// Converts a `NaiveDate` into a structured `CalendarDate`.
    pub fn from_naive(date: NaiveDate) -> Self {
        Self {
            year: date.year(),
            month: date.month() as u8,
            day: date.day() as u8,
        }
    }

    /// Validates and converts this `CalendarDate` into a `NaiveDate`.
    pub fn to_naive(self) -> Result<NaiveDate, DomainError> {
        if !(1..=9999).contains(&self.year) {
            return Err(DomainError::InvalidDate);
        }
        NaiveDate::from_ymd_opt(self.year, u32::from(self.month), u32::from(self.day))
            .ok_or(DomainError::InvalidDate)
    }

    /// Formats as canonical zero hyphen slash date (`"2026/11/14"`).
    pub fn format_slash(self) -> String {
        format!("{:04}/{:02}/{:02}", self.year.max(0), self.month, self.day)
    }
}

/// Billing frequency for recurring subscriptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, specta::Type)]
pub enum BillingCadence {
    #[default]
    Monthly,
    Yearly,
}

impl BillingCadence {
    /// Returns the canonical database storage key.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Monthly => "Monthly",
            Self::Yearly => "Yearly",
        }
    }

    /// Parses a stored billing cadence string.
    pub fn from_str(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "Monthly" | "monthly" => Ok(Self::Monthly),
            "Yearly" | "yearly" => Ok(Self::Yearly),
            other => Err(DomainError::StorageFailure(format!(
                "Unknown billing cadence: {}",
                crate::copy::sanitize_ui_copy(other)
            ))),
        }
    }

    /// Returns the human readable English cadence label.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Monthly => "Monthly",
            Self::Yearly => "Yearly",
        }
    }
}

/// User salary and payday anchor schedule stored in the local vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SalarySchedule {
    pub base_net_salary_cents: i64,
    pub currency_code: String,
    pub payday_day: u8,
    pub updated_at: String,
}

/// Ledger domain a category belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum CategoryScope {
    Subscriptions,
    SingleExpenses,
    Debts,
}

impl CategoryScope {
    /// Returns the canonical database storage key for this scope.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Subscriptions => "Subscriptions",
            Self::SingleExpenses => "SingleExpenses",
            Self::Debts => "Debts",
        }
    }

    /// Parses a stored scope string.
    pub fn from_str(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "Subscriptions" => Ok(Self::Subscriptions),
            "SingleExpenses" => Ok(Self::SingleExpenses),
            "Debts" => Ok(Self::Debts),
            other => Err(DomainError::StorageFailure(format!(
                "Unknown category scope: {other}"
            ))),
        }
    }
}

/// User customizable category for subscriptions, single expenses, or debts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Category {
    pub id: String,
    pub title: String,
    pub color_token: String,
    pub scope: CategoryScope,
    pub sort_rank: LexoRank,
}

/// Settlement status of a cycle item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum PaymentStatus {
    Open,
    Paid,
}

impl PaymentStatus {
    /// Returns the canonical database storage key.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Paid => "Paid",
        }
    }

    /// Parses a stored payment status string.
    pub fn from_str(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "Open" => Ok(Self::Open),
            "Paid" => Ok(Self::Paid),
            other => Err(DomainError::StorageFailure(format!(
                "Unknown payment status: {other}"
            ))),
        }
    }

    /// Returns the toggled payment status.
    pub fn toggle(self) -> Self {
        match self {
            Self::Open => Self::Paid,
            Self::Paid => Self::Open,
        }
    }
}

/// Recurring subscription template combined with per cycle settlement state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Subscription {
    pub id: String,
    pub title: String,
    pub amount_cents: i64,
    pub cadence: BillingCadence,
    pub billing_day: u8,
    pub category_id: String,
    pub active: bool,
    pub created_cycle_index: i32,
    pub sort_rank: LexoRank,
    pub payment_status: PaymentStatus,
    pub paid_at: Option<String>,
    /// Billing month (`1..=12`) for yearly subscriptions. `None` spreads a yearly
    /// amount evenly across all cycles (legacy behaviour of FiT 1.0).
    pub billing_month: Option<u8>,
}

impl Subscription {
    /// Returns the monthly equivalent load in integer cents using half up rounding for yearly items.
    pub fn monthly_equivalent_cents(&self) -> i64 {
        match self.cadence {
            BillingCadence::Monthly => self.amount_cents,
            BillingCadence::Yearly => self.amount_cents.saturating_add(6) / 12,
        }
    }

    /// Returns the concrete calendar date this subscription is charged on inside `cycle`,
    /// or `None` when a yearly subscription with a billing month is not due in `cycle`.
    pub fn charge_date_in_cycle(&self, cycle: &BillingCycle) -> Option<NaiveDate> {
        match (self.cadence, self.billing_month) {
            (BillingCadence::Yearly, Some(month)) if (1..=12).contains(&month) => {
                let anchor = crate::payday::PaydayAnchor {
                    day_of_month: self.billing_day.clamp(1, 31),
                };
                let mut years = vec![cycle.start_date.year()];
                if cycle.end_date.year() != cycle.start_date.year() {
                    years.push(cycle.end_date.year());
                }
                years
                    .into_iter()
                    .map(|y| anchor.clamped_date(y, u32::from(month)))
                    .find(|d| *d >= cycle.start_date && *d <= cycle.end_date)
            }
            _ => Some(cycle.occurrence_date_in_cycle(self.billing_day)),
        }
    }

    /// Returns the amount in cents this subscription costs inside `cycle`, or `None` if it is
    /// not charged in this cycle at all (yearly subscription outside its billing month).
    pub fn charge_for_cycle(&self, cycle: &BillingCycle) -> Option<i64> {
        match (self.cadence, self.billing_month) {
            (BillingCadence::Yearly, Some(_)) => {
                self.charge_date_in_cycle(cycle).map(|_| self.amount_cents)
            }
            (BillingCadence::Yearly, None) => {
                // Zwölf Zyklen ergeben zusammen exakt den Jahresbetrag, ohne Rundungsrest.
                let slot = i64::from(cycle.cycle_index.rem_euclid(12));
                let up_to = |n: i64| self.amount_cents.saturating_mul(n) / 12;
                Some(up_to(slot + 1) - up_to(slot))
            }
            _ => Some(self.monthly_equivalent_cents()),
        }
    }
}

/// Validates an optional yearly billing month (`1..=12`).
pub fn validate_billing_month(month: Option<u8>) -> Result<Option<u8>, DomainError> {
    match month {
        None => Ok(None),
        Some(m) if (1..=12).contains(&m) => Ok(Some(m)),
        Some(_) => Err(DomainError::InvalidDate),
    }
}

/// Single variable expense recorded on a specific calendar date within a billing cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct OneTimeExpense {
    pub id: String,
    pub title: String,
    pub amount_cents: i64,
    pub occurred_on: NaiveDate,
    pub cycle_index: i32,
    pub category_id: String,
    pub payment_status: PaymentStatus,
    pub sort_rank: LexoRank,
}

/// Validates and trims a user supplied entity title.
pub fn validate_title(raw: &str) -> Result<String, DomainError> {
    // Steuerzeichen und Richtungs-Overrides könnten Einträge anders anzeigen, als sie sind.
    // Verbinder wie ZWJ/ZWNJ bleiben, manche Schriften brauchen sie.
    let cleaned: String = raw
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 160 {
        return Err(DomainError::InvalidTitle);
    }
    Ok(trimmed.to_string())
}

/// Returns the default category set seeded on vault initialization.
pub fn default_categories() -> Vec<Category> {
    let sub_ranks = LexoRank::rebalance(4);
    let exp_ranks = LexoRank::rebalance(4);
    let debt_ranks = LexoRank::rebalance(4);

    vec![
        Category {
            id: "cat_sub_streaming".to_string(),
            title: "Streaming".to_string(),
            color_token: "sky".to_string(),
            scope: CategoryScope::Subscriptions,
            sort_rank: sub_ranks[0].clone(),
        },
        Category {
            id: "cat_sub_gaming".to_string(),
            title: "Gaming".to_string(),
            color_token: "violet".to_string(),
            scope: CategoryScope::Subscriptions,
            sort_rank: sub_ranks[1].clone(),
        },
        Category {
            id: "cat_sub_software".to_string(),
            title: "Software".to_string(),
            color_token: "teal".to_string(),
            scope: CategoryScope::Subscriptions,
            sort_rank: sub_ranks[2].clone(),
        },
        Category {
            id: "cat_sub_fitness".to_string(),
            title: "Fitness".to_string(),
            color_token: "emerald".to_string(),
            scope: CategoryScope::Subscriptions,
            sort_rank: sub_ranks[3].clone(),
        },
        Category {
            id: "cat_exp_groceries".to_string(),
            title: "Groceries".to_string(),
            color_token: "emerald".to_string(),
            scope: CategoryScope::SingleExpenses,
            sort_rank: exp_ranks[0].clone(),
        },
        Category {
            id: "cat_exp_dining".to_string(),
            title: "Dining".to_string(),
            color_token: "amber".to_string(),
            scope: CategoryScope::SingleExpenses,
            sort_rank: exp_ranks[1].clone(),
        },
        Category {
            id: "cat_exp_transport".to_string(),
            title: "Transport".to_string(),
            color_token: "sky".to_string(),
            scope: CategoryScope::SingleExpenses,
            sort_rank: exp_ranks[2].clone(),
        },
        Category {
            id: "cat_exp_household".to_string(),
            title: "Household".to_string(),
            color_token: "slate".to_string(),
            scope: CategoryScope::SingleExpenses,
            sort_rank: exp_ranks[3].clone(),
        },
        Category {
            id: "cat_debt_bank_loan".to_string(),
            title: "Bank Loan".to_string(),
            color_token: "sky".to_string(),
            scope: CategoryScope::Debts,
            sort_rank: debt_ranks[0].clone(),
        },
        Category {
            id: "cat_debt_bnpl".to_string(),
            title: "BNPL".to_string(),
            color_token: "amber".to_string(),
            scope: CategoryScope::Debts,
            sort_rank: debt_ranks[1].clone(),
        },
        Category {
            id: "cat_debt_private".to_string(),
            title: "Private".to_string(),
            color_token: "violet".to_string(),
            scope: CategoryScope::Debts,
            sort_rank: debt_ranks[2].clone(),
        },
        Category {
            id: "cat_debt_telecom".to_string(),
            title: "Telecom".to_string(),
            color_token: "teal".to_string(),
            scope: CategoryScope::Debts,
            sort_rank: debt_ranks[3].clone(),
        },
    ]
}
