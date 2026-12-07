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
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::str::FromStr;

use crate::copy::{contains_forbidden_dash, sanitize_ui_copy};
use crate::error::DomainError;

/// Largest amount accepted anywhere (10 billion in major units). Keeps every sum far below the
/// 53 bit integer limit of JavaScript and below `i64` overflow.
pub const MAX_SAFE_AMOUNT_CENTS: i64 = 1_000_000_000_000;

/// Returns `true` for currencies without minor units, where amounts must be whole.
pub fn is_zero_decimal_currency(currency: &str) -> bool {
    currency.trim().eq_ignore_ascii_case("JPY") || currency.trim() == "¥"
}

/// Rejects fractional amounts in currencies without minor units.
pub fn check_minor_units(cents: i64, currency: &str) -> Result<(), DomainError> {
    if is_zero_decimal_currency(currency) && cents % 100 != 0 {
        return Err(DomainError::InvalidAmount);
    }
    Ok(())
}

/// Parses a user entered decimal string (EU `1.250,50` / `19,99` or dot `1250.50`)
/// into exact integer cents using base 10 arithmetic.
///
/// Rejects negative values, invalid characters, and inputs with more than two fractional digits.
pub fn parse_decimal_to_cents(raw: &str) -> Result<i64, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::InvalidAmount);
    }

    let normalized = normalize_decimal_input(trimmed)?;
    let decimal = Decimal::from_str(&normalized).map_err(|_| DomainError::InvalidAmount)?;

    if decimal.is_sign_negative() || decimal.scale() > 2 {
        return Err(DomainError::InvalidAmount);
    }

    let scaled = decimal
        .checked_mul(Decimal::from(100i64))
        .ok_or(DomainError::InvalidAmount)?;

    scaled
        .to_i64()
        .filter(|cents| *cents <= MAX_SAFE_AMOUNT_CENTS)
        .ok_or(DomainError::InvalidAmount)
}

/// Metadata for a predefined user selectable currency option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PredefinedCurrency {
    pub code: &'static str,
    pub unit: &'static str,
    pub name: &'static str,
}

/// Canonical list of predefined currencies selectable next to Monthly Net Salary.
pub const PREDEFINED_CURRENCIES: &[PredefinedCurrency] = &[
    PredefinedCurrency { code: "EUR", unit: "€", name: "Euro" },
    PredefinedCurrency { code: "USD", unit: "$", name: "US Dollar" },
    PredefinedCurrency { code: "CHF", unit: "CHF", name: "Swiss Franc" },
    PredefinedCurrency { code: "GBP", unit: "£", name: "British Pound" },
    PredefinedCurrency { code: "PLN", unit: "zł", name: "Polish Zloty" },
    PredefinedCurrency { code: "CZK", unit: "Kč", name: "Czech Koruna" },
    PredefinedCurrency { code: "SEK", unit: "kr", name: "Swedish Krona" },
    PredefinedCurrency { code: "NOK", unit: "kr", name: "Norwegian Krone" },
    PredefinedCurrency { code: "DKK", unit: "kr", name: "Danish Krone" },
    PredefinedCurrency { code: "HUF", unit: "Ft", name: "Hungarian Forint" },
    PredefinedCurrency { code: "RON", unit: "lei", name: "Romanian Leu" },
    PredefinedCurrency { code: "TRY", unit: "₺", name: "Turkish Lira" },
    PredefinedCurrency { code: "CAD", unit: "CA$", name: "Canadian Dollar" },
    PredefinedCurrency { code: "AUD", unit: "A$", name: "Australian Dollar" },
    PredefinedCurrency { code: "JPY", unit: "¥", name: "Japanese Yen" },
    PredefinedCurrency { code: "INR", unit: "₹", name: "Indian Rupee" },
    PredefinedCurrency { code: "BRL", unit: "R$", name: "Brazilian Real" },
];

/// Resolves an ISO currency code or symbol into its canonical display unit (such as `"€"`, `"$"`, or `"CHF"`).
pub fn currency_display_unit(currency: &str) -> String {
    let clean = sanitize_ui_copy(currency.trim());
    if clean.is_empty() || clean == "€" {
        return "€".to_string();
    }
    for item in PREDEFINED_CURRENCIES {
        if clean.eq_ignore_ascii_case(item.code) || clean == item.unit {
            return item.unit.to_string();
        }
    }
    clean
}

fn normalize_decimal_input(trimmed: &str) -> Result<String, DomainError> {
    if contains_forbidden_dash(trimmed) || trimmed.contains('+') {
        return Err(DomainError::InvalidAmount);
    }

    let compact: String = trimmed
        .chars()
        .filter(|ch| !ch.is_whitespace() && !matches!(*ch, '€' | '$' | '£' | '¥' | '₺' | '₹'))
        .collect();
    if compact.is_empty() {
        return Err(DomainError::InvalidAmount);
    }

    if let (Some(dot_pos), Some(comma_pos)) = (compact.rfind('.'), compact.rfind(',')) {
        if comma_pos > dot_pos {
            // EU format e.g. "1.250,50": dots are thousand separators, comma is decimal.
            check_thousands_groups(&compact[..comma_pos], '.')?;
            let without_dots = compact.replace('.', "");
            if without_dots.chars().filter(|&c| c == ',').count() != 1 {
                return Err(DomainError::InvalidAmount);
            }
            return Ok(without_dots.replace(',', "."));
        } else {
            // Dot decimal with comma thousands e.g. "1,250.50".
            check_thousands_groups(&compact[..dot_pos], ',')?;
            let without_commas = compact.replace(',', "");
            if without_commas.chars().filter(|&c| c == '.').count() != 1 {
                return Err(DomainError::InvalidAmount);
            }
            return Ok(without_commas);
        }
    }

    if compact.contains(',') {
        let comma_count = compact.chars().filter(|&ch| ch == ',').count();
        if comma_count == 1 {
            if let Some((_, frac)) = compact.split_once(',') {
                if frac.len() <= 2 {
                    return Ok(compact.replace(',', "."));
                }
                return Err(DomainError::InvalidAmount);
            }
        }
        return Err(DomainError::InvalidAmount);
    }

    Ok(compact)
}

/// Accepts only real thousand groups such as `1.250` or `12.345.678`, so a typo like `1.2,50`
/// is rejected instead of silently becoming another amount.
fn check_thousands_groups(whole: &str, separator: char) -> Result<(), DomainError> {
    let mut groups = whole.split(separator);
    let first = groups.next().unwrap_or_default();
    if !(1..=3).contains(&first.len()) || groups.any(|g| g.len() != 3) {
        return Err(DomainError::InvalidAmount);
    }
    Ok(())
}

/// Formats integer cents into EU display (`1.250,00 €`) with dot thousand separators,
/// comma decimals, and zero minus signs.
///
/// Amounts are always shown plainly (`19,99 €`): no accounting parentheses and no minus
/// sign. Outflows and overdrawn balances are marked by color and by their label in the UI.
/// `_force_outflow` is kept so existing call sites stay source compatible.
pub fn format_amount(cents: i64, currency: &str, _force_outflow: bool) -> String {
    let abs_cents = cents.unsigned_abs();
    let whole = abs_cents / 100;
    let frac = abs_cents % 100;
    let whole_str = format_with_dots(whole);
    let unit = currency_display_unit(currency);
    if frac == 0 && is_zero_decimal_currency(currency) {
        return format!("{whole_str} {unit}");
    }
    format!("{whole_str},{frac:02} {unit}")
}

fn format_with_dots(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);

    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }

    out
}

pub(crate) fn month_upper(month: u32) -> &'static str {
    match month {
        1 => "JANUARY",
        2 => "FEBRUARY",
        3 => "MARCH",
        4 => "APRIL",
        5 => "MAY",
        6 => "JUNE",
        7 => "JULY",
        8 => "AUGUST",
        9 => "SEPTEMBER",
        10 => "OCTOBER",
        11 => "NOVEMBER",
        12 => "DECEMBER",
        _ => "",
    }
}

/// Returns the three letter English month abbreviation (`"Jan"` through `"Dec"`).
pub fn month_short(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}

/// Formats a date in deterministic English short month format (`"Nov 14, 2026"`).
pub fn format_date_human(date: NaiveDate) -> String {
    format!("{} {}, {:04}", month_short(date.month()), date.day(), date.year())
}

/// Formats a date in deterministic English short month format (`"Nov 14, 2026"`).
pub fn format_date_short(date: NaiveDate) -> String {
    format!("{} {}, {:04}", month_short(date.month()), date.day(), date.year())
}

/// Formats a date in canonical slash format (`"2026/11/14"`) with zero hyphens for CSV and logs.
pub fn format_date_csv(date: NaiveDate) -> String {
    format!("{:04}/{:02}/{:02}", date.year(), date.month(), date.day())
}
