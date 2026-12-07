// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Contract manager: detection, cancellation deadlines and data for cancellation letters.
//!
//! Alles bleibt im entsperrten Tresor. Beide Profile verhalten sich gleich.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use fit_domain::contract::{detect_recurring, normalize_payment_title};
use fit_domain::entities::{validate_title, BillingCadence, CalendarDate, Subscription};
use fit_domain::error::DomainError;
use fit_domain::money::{check_minor_units, format_amount, parse_decimal_to_cents};
use fit_domain::payday::{BillingCycle, PaydayAnchor};
use fit_domain::{ContractTerms, NoticeUnit, SalarySchedule};
use fit_storage::{ContractRepository, LedgerRepository, StoredContract, SubscriptionRepository};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::service::FiTService;

const KEY_CONTRACT_SENDER: &str = "contract_sender";
const MAX_LINE_CHARS: usize = 160;
const MAX_BLOCK_CHARS: usize = 600;
const MAX_REMIND_DAYS: u16 = 365;
const SUBSCRIPTION_SOURCE: &str = "sub:";
const EXPENSE_SOURCE: &str = "exp:";

/// Contract with its computed cancellation dates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ContractView {
    pub id: String,
    /// True while the amount comes from a linked subscription.
    pub from_subscription: bool,
    pub title: String,
    pub provider: String,
    pub provider_address: String,
    pub customer_number: String,
    /// Integer cents as text, safe beyond the 53 bit limit of JavaScript.
    pub amount_cents: String,
    pub amount_formatted: String,
    pub interval_months: u16,
    pub start_date: Option<CalendarDate>,
    pub term_months: u16,
    pub renewal_months: u16,
    pub notice_value: u16,
    pub notice_unit: NoticeUnit,
    pub remind_days: u16,
    pub cancelled: bool,
    /// Last day on which a cancellation must reach the provider.
    pub cancel_by: Option<CalendarDate>,
    pub days_left: Option<i32>,
    pub ends_on: Option<CalendarDate>,
    pub reminder_due: bool,
}

/// Running contract found among subscriptions or repeating expenses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DetectedContractView {
    pub source_key: String,
    pub title: String,
    pub amount_cents: String,
    pub amount_formatted: String,
    pub interval_months: u16,
}

/// Everything the contract manager shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ContractsOverview {
    pub contracts: Vec<ContractView>,
    pub detected: Vec<DetectedContractView>,
    /// Name and address printed on cancellation letters.
    pub sender: String,
    /// Monthly cost of all contracts that are not cancelled.
    pub monthly_total_formatted: String,
}

/// Input payload for creating or updating a contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UpsertContractInput {
    pub id: Option<String>,
    /// Only used when creating: the detected source this contract takes over.
    pub source_key: Option<String>,
    pub title: String,
    pub provider: String,
    pub provider_address: String,
    pub customer_number: String,
    pub amount_raw: String,
    pub interval_months: u16,
    pub start_date: Option<CalendarDate>,
    pub term_months: u16,
    pub renewal_months: u16,
    pub notice_value: u16,
    pub notice_unit: NoticeUnit,
    pub remind_days: u16,
}

impl FiTService {
    /// Returns contracts, detected contracts and the letter sender.
    pub fn get_contracts(&self) -> Result<ContractsOverview, DomainError> {
        let today = self.current_date();
        self.with_session(|session| build_overview(session.db.conn(), today))
    }

    /// Creates or updates a contract.
    pub fn upsert_contract(
        &self,
        input: UpsertContractInput,
    ) -> Result<ContractsOverview, DomainError> {
        let title = validate_title(&input.title)?;
        let provider = clean_text(&input.provider, false)?;
        let provider_address = clean_text(&input.provider_address, true)?;
        let customer_number = clean_text(&input.customer_number, false)?;
        let terms = ContractTerms {
            start_date: input.start_date.map(CalendarDate::to_naive).transpose()?,
            term_months: input.term_months,
            renewal_months: input.renewal_months,
            notice_value: input.notice_value,
            notice_unit: input.notice_unit,
        };
        terms.validate()?;
        if !matches!(input.interval_months, 1 | 3 | 6 | 12) || input.remind_days > MAX_REMIND_DAYS {
            return Err(DomainError::InvalidDate);
        }
        let amount_cents = if input.amount_raw.trim().is_empty() {
            0
        } else {
            parse_decimal_to_cents(&input.amount_raw)?
        };
        let today = self.current_date();

        self.with_session(|session| {
            let conn = session.db.conn();
            check_minor_units(amount_cents, &load_schedule(conn)?.currency_code)?;
            let existing = match input.id.as_deref().filter(|id| !id.trim().is_empty()) {
                Some(id) => Some(load_contract(conn, id)?),
                None => None,
            };
            let contract = match existing {
                Some(prev) => StoredContract {
                    title,
                    provider,
                    provider_address,
                    customer_number,
                    amount_cents,
                    interval_months: input.interval_months,
                    terms,
                    remind_days: input.remind_days,
                    ..prev
                },
                None => StoredContract {
                    id: format!("con_{}", Uuid::new_v4().simple()),
                    source_key: input.source_key.map(check_source_key).transpose()?,
                    title,
                    provider,
                    provider_address,
                    customer_number,
                    amount_cents,
                    interval_months: input.interval_months,
                    terms,
                    remind_days: input.remind_days,
                    kept_deadline: None,
                    cancelled_on: None,
                    ends_on: None,
                },
            };
            ContractRepository::upsert(conn, &contract)?;
            build_overview(conn, today)
        })
    }

    /// Deletes a contract without touching its subscription or expenses.
    pub fn delete_contract(&self, id: &str) -> Result<ContractsOverview, DomainError> {
        let today = self.current_date();
        self.with_session(|session| {
            let conn = session.db.conn();
            if !ContractRepository::delete(conn, id)? {
                return Err(DomainError::EntityNotFound("Contract".into()));
            }
            build_overview(conn, today)
        })
    }

    /// Marks a contract as cancelled to its next end date, or takes that back.
    pub fn set_contract_cancelled(
        &self,
        id: &str,
        cancelled: bool,
    ) -> Result<ContractsOverview, DomainError> {
        let today = self.current_date();
        self.with_session(|session| {
            let conn = session.db.conn();
            let mut contract = load_contract(conn, id)?;
            contract.cancelled_on = cancelled.then_some(today);
            contract.ends_on = if cancelled {
                contract.terms.next_window(today).map(|w| w.ends_on)
            } else {
                None
            };
            ContractRepository::upsert(conn, &contract)?;
            build_overview(conn, today)
        })
    }

    /// Keeps a contract on purpose: the current deadline no longer reminds, the next one does.
    pub fn keep_contract(&self, id: &str) -> Result<ContractsOverview, DomainError> {
        let today = self.current_date();
        self.with_session(|session| {
            let conn = session.db.conn();
            let mut contract = load_contract(conn, id)?;
            contract.kept_deadline = contract.terms.next_window(today).and_then(|w| w.cancel_by);
            ContractRepository::upsert(conn, &contract)?;
            build_overview(conn, today)
        })
    }

    /// Hides a detected contract for good.
    pub fn ignore_detected_contract(
        &self,
        source_key: &str,
    ) -> Result<ContractsOverview, DomainError> {
        let key = check_source_key(source_key.to_string())?;
        let today = self.current_date();
        self.with_session(|session| {
            let conn = session.db.conn();
            ContractRepository::ignore_source(conn, &key)?;
            build_overview(conn, today)
        })
    }

    /// Stores the name and address used on cancellation letters inside the encrypted vault.
    pub fn save_contract_sender(&self, sender: &str) -> Result<(), DomainError> {
        let clean = clean_text(sender, true)?;
        self.with_session(|session| {
            LedgerRepository::set_setting(session.db.conn(), KEY_CONTRACT_SENDER, &clean)
        })
    }
}

fn load_schedule(conn: &Connection) -> Result<SalarySchedule, DomainError> {
    LedgerRepository::get_salary_schedule(conn)?.ok_or(DomainError::VaultNotInitialized)
}

fn load_contract(conn: &Connection, id: &str) -> Result<StoredContract, DomainError> {
    ContractRepository::get(conn, id)?.ok_or_else(|| DomainError::EntityNotFound("Contract".into()))
}

/// Removes control characters and direction overrides. Hyphens stay, addresses need them.
fn clean_text(raw: &str, multiline: bool) -> Result<String, DomainError> {
    let cleaned: String = raw
        .chars()
        .filter(|c| {
            (*c == '\n' && multiline)
                || (!c.is_control()
                    && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'))
        })
        .collect();
    let limit = if multiline { MAX_BLOCK_CHARS } else { MAX_LINE_CHARS };
    let trimmed = cleaned.trim();
    if trimmed.chars().count() > limit {
        return Err(DomainError::InvalidTitle);
    }
    Ok(trimmed.to_string())
}

fn check_source_key(key: String) -> Result<String, DomainError> {
    let known = key.starts_with(SUBSCRIPTION_SOURCE) || key.starts_with(EXPENSE_SOURCE);
    if !known || key.chars().count() > 400 || key.chars().any(char::is_control) {
        return Err(DomainError::EntityNotFound("Contract source".into()));
    }
    Ok(key)
}

fn subscription_interval(sub: &Subscription) -> u16 {
    match sub.cadence {
        BillingCadence::Monthly => 1,
        BillingCadence::Yearly => 12,
    }
}

fn build_overview(conn: &Connection, today: NaiveDate) -> Result<ContractsOverview, DomainError> {
    let schedule = load_schedule(conn)?;
    let currency = schedule.currency_code.as_str();
    let cycle = BillingCycle::cycle_for_date(PaydayAnchor::new(schedule.payday_day)?, today);
    let subscriptions = SubscriptionRepository::list_for_cycle(conn, cycle.cycle_index)?;
    let by_source: HashMap<String, &Subscription> = subscriptions
        .iter()
        .map(|s| (format!("{SUBSCRIPTION_SOURCE}{}", s.id), s))
        .collect();

    let stored = ContractRepository::list(conn)?;
    let mut monthly_total = 0i64;
    let mut contracts: Vec<ContractView> = Vec::with_capacity(stored.len());
    for contract in &stored {
        let linked = contract.source_key.as_ref().and_then(|key| by_source.get(key));
        let (amount, interval) = match linked {
            Some(sub) => (sub.amount_cents, subscription_interval(sub)),
            None => (contract.amount_cents, contract.interval_months),
        };
        let cancelled = contract.cancelled_on.is_some();
        if !cancelled {
            let months = i64::from(interval.max(1));
            // Kaufmännisch gerundet, Beträge sind auf 10^12 Cent begrenzt.
            let share = amount
                .checked_add(months / 2)
                .ok_or(DomainError::InvalidAmount)?
                / months;
            monthly_total = monthly_total
                .checked_add(share)
                .ok_or(DomainError::InvalidAmount)?;
        }
        let window = if cancelled { None } else { contract.terms.next_window(today) };
        let cancel_by = window.and_then(|w| w.cancel_by);
        let days_left = cancel_by.map(|d| (d - today).num_days() as i32);
        contracts.push(ContractView {
            id: contract.id.clone(),
            from_subscription: linked.is_some(),
            title: contract.title.clone(),
            provider: contract.provider.clone(),
            provider_address: contract.provider_address.clone(),
            customer_number: contract.customer_number.clone(),
            amount_cents: amount.to_string(),
            amount_formatted: format_amount(amount, currency, true),
            interval_months: interval,
            start_date: contract.terms.start_date.map(CalendarDate::from_naive),
            term_months: contract.terms.term_months,
            renewal_months: contract.terms.renewal_months,
            notice_value: contract.terms.notice_value,
            notice_unit: contract.terms.notice_unit,
            remind_days: contract.remind_days,
            cancelled,
            cancel_by: cancel_by.map(CalendarDate::from_naive),
            days_left,
            ends_on: if cancelled {
                contract.ends_on
            } else {
                window.map(|w| w.ends_on)
            }
            .map(CalendarDate::from_naive),
            reminder_due: days_left.is_some_and(|d| d <= i32::from(contract.remind_days))
                && contract.kept_deadline != cancel_by,
        });
    }
    contracts.sort_by_key(|c| {
        (c.cancelled, c.days_left.unwrap_or(i32::MAX), c.title.to_lowercase())
    });

    Ok(ContractsOverview {
        contracts,
        detected: detect(conn, today, currency, &subscriptions, &stored)?,
        sender: LedgerRepository::get_setting(conn, KEY_CONTRACT_SENDER)?.unwrap_or_default(),
        monthly_total_formatted: format_amount(monthly_total, currency, true),
    })
}

fn detect(
    conn: &Connection,
    today: NaiveDate,
    currency: &str,
    subscriptions: &[Subscription],
    stored: &[StoredContract],
) -> Result<Vec<DetectedContractView>, DomainError> {
    let mut hidden: HashSet<String> =
        ContractRepository::ignored_sources(conn)?.into_iter().collect();
    hidden.extend(stored.iter().filter_map(|c| c.source_key.clone()));
    let mut known_titles: HashSet<String> =
        stored.iter().map(|c| normalize_payment_title(&c.title)).collect();

    let view = |source_key, title: &str, cents: i64, interval_months| DetectedContractView {
        source_key,
        title: title.to_string(),
        amount_cents: cents.to_string(),
        amount_formatted: format_amount(cents, currency, true),
        interval_months,
    };
    let mut out = Vec::new();
    for sub in subscriptions {
        let key = format!("{SUBSCRIPTION_SOURCE}{}", sub.id);
        let title = normalize_payment_title(&sub.title);
        if sub.active && !hidden.contains(&key) && !known_titles.contains(&title) {
            out.push(view(key, &sub.title, sub.amount_cents, subscription_interval(sub)));
        }
    }
    known_titles.extend(subscriptions.iter().map(|s| normalize_payment_title(&s.title)));
    for found in detect_recurring(&ContractRepository::expense_payments(conn)?, today) {
        let key = format!("{EXPENSE_SOURCE}{}", found.key);
        if !hidden.contains(&key) && !known_titles.contains(&found.key) {
            out.push(view(key, &found.title, found.amount_cents, found.interval_months));
        }
    }
    Ok(out)
}
