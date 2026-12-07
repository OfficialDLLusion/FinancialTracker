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
use crate::money::{format_date_short, month_upper};

/// Anchor day of month (`1..=31`) defining billing cycle boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PaydayAnchor {
    pub day_of_month: u8,
}

impl PaydayAnchor {
    /// Creates a validated payday anchor (`1..=31`).
    pub fn new(day: u8) -> Result<Self, DomainError> {
        if !(1..=31).contains(&day) {
            return Err(DomainError::InvalidPaydayDay);
        }
        Ok(Self { day_of_month: day })
    }

    /// Returns the payday date in `(year, month)`, clamping to the final day of shorter months.
    pub fn clamped_date(&self, year: i32, month: u32) -> NaiveDate {
        let last_day = days_in_month(year, month);
        let day = u32::from(self.day_of_month).clamp(1, last_day.max(1));
        // Years outside chrono's range saturate instead of panicking (the service also
        // rejects cycle offsets beyond `MAX_CYCLE_OFFSET`).
        NaiveDate::from_ymd_opt(year, month.clamp(1, 12), day).unwrap_or(if year < 0 {
            NaiveDate::MIN
        } else {
            NaiveDate::MAX
        })
    }
}

/// Inclusive payday anchored billing cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BillingCycle {
    pub cycle_index: i32,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub label: String,
    pub short_range: String,
}

impl BillingCycle {
    /// Constructs the billing cycle identified by `cycle_index = start_year * 12 + (start_month - 1)`.
    pub fn from_index(anchor: PaydayAnchor, cycle_index: i32) -> Self {
        let start_year = cycle_index.div_euclid(12);
        let start_month = (cycle_index.rem_euclid(12) + 1) as u32;
        let start_date = anchor.clamped_date(start_year, start_month);

        let next_index = cycle_index.saturating_add(1);
        let next_year = next_index.div_euclid(12);
        let next_month = (next_index.rem_euclid(12) + 1) as u32;
        let next_start = anchor.clamped_date(next_year, next_month);
        let end_date = next_start.pred_opt().unwrap_or(next_start).max(start_date);

        let short_range = format!(
            "{} to {}",
            format_date_short(start_date),
            format_date_short(end_date)
        );
        let label = format!("{} {}", month_upper(end_date.month()), end_date.year());

        Self {
            cycle_index,
            start_date,
            end_date,
            label,
            short_range,
        }
    }

    /// Resolves the unique billing cycle containing `date`.
    pub fn cycle_for_date(anchor: PaydayAnchor, date: NaiveDate) -> Self {
        let candidate_index = date.year() * 12 + (date.month() as i32 - 1);
        let candidate = Self::from_index(anchor, candidate_index);

        if date < candidate.start_date {
            Self::from_index(anchor, candidate_index - 1)
        } else if date > candidate.end_date {
            Self::from_index(anchor, candidate_index + 1)
        } else {
            candidate
        }
    }

    /// Resolves the billing cycle at `offset` cycles relative to the cycle containing `today`.
    pub fn cycle_at_offset(anchor: PaydayAnchor, today: NaiveDate, offset: i32) -> Self {
        let current = Self::cycle_for_date(anchor, today);
        Self::from_index(anchor, current.cycle_index.saturating_add(offset))
    }

    /// Resolves a subscription `billing_day` (`1..=31`) to its concrete occurrence date within this cycle.
    pub fn occurrence_date_in_cycle(&self, billing_day: u8) -> NaiveDate {
        let anchor = PaydayAnchor {
            day_of_month: billing_day.clamp(1, 31),
        };
        let candidate_start = anchor.clamped_date(self.start_date.year(), self.start_date.month());
        if candidate_start >= self.start_date && candidate_start <= self.end_date {
            return candidate_start;
        }
        let candidate_end = anchor.clamped_date(self.end_date.year(), self.end_date.month());
        candidate_end.clamp(self.start_date, self.end_date)
    }

    /// Returns the inclusive day count of this billing cycle (`1..=31`).
    pub fn cycle_days(&self) -> u8 {
        ((self.end_date - self.start_date).num_days() + 1).clamp(1, 31) as u8
    }

    /// Returns the zero based day offset (`0..=30`) of `date` inside this cycle, or `None` if outside.
    pub fn day_offset(&self, date: NaiveDate) -> Option<u8> {
        if date >= self.start_date && date <= self.end_date {
            Some((date - self.start_date).num_days().clamp(0, 30) as u8)
        } else {
            None
        }
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}
