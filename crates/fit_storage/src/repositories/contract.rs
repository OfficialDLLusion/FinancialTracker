// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use chrono::NaiveDate;
use fit_domain::{format_date_csv, ContractTerms, DomainError, NoticeUnit, PaymentRecord};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error_ext::map_sqlite_error;
use crate::repositories::expense::parse_stored_date;

/// Contract as stored inside the encrypted vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredContract {
    pub id: String,
    /// `sub:<id>` or `exp:<title>` for contracts taken over from the detection.
    pub source_key: Option<String>,
    pub title: String,
    pub provider: String,
    pub provider_address: String,
    pub customer_number: String,
    pub amount_cents: i64,
    pub interval_months: u16,
    pub terms: ContractTerms,
    pub remind_days: u16,
    /// Frist, zu der bewusst nicht gekündigt wird. Sie erinnert nicht mehr.
    pub kept_deadline: Option<NaiveDate>,
    pub cancelled_on: Option<NaiveDate>,
    pub ends_on: Option<NaiveDate>,
}

const COLUMNS: &str = "id, source_key, title, provider, provider_address, customer_number, \
    amount_cents, interval_months, start_date, term_months, renewal_months, notice_value, \
    notice_unit, remind_days, kept_deadline, cancelled_on, ends_on";

struct RawContract {
    contract: StoredContract,
    notice_unit: String,
    dates: [Option<String>; 4],
}

fn map_row(row: &Row<'_>) -> rusqlite::Result<RawContract> {
    Ok(RawContract {
        contract: StoredContract {
            id: row.get(0)?,
            source_key: row.get(1)?,
            title: row.get(2)?,
            provider: row.get(3)?,
            provider_address: row.get(4)?,
            customer_number: row.get(5)?,
            amount_cents: row.get(6)?,
            interval_months: row.get(7)?,
            terms: ContractTerms {
                start_date: None,
                term_months: row.get(9)?,
                renewal_months: row.get(10)?,
                notice_value: row.get(11)?,
                notice_unit: NoticeUnit::default(),
            },
            remind_days: row.get(13)?,
            kept_deadline: None,
            cancelled_on: None,
            ends_on: None,
        },
        notice_unit: row.get(12)?,
        dates: [row.get(8)?, row.get(14)?, row.get(15)?, row.get(16)?],
    })
}

impl RawContract {
    fn into_domain(self) -> Result<StoredContract, DomainError> {
        let mut contract = self.contract;
        let [start, kept, cancelled, ends] = self.dates;
        let parse = |raw: Option<String>| raw.as_deref().map(parse_stored_date).transpose();
        contract.terms.start_date = parse(start)?;
        contract.terms.notice_unit = NoticeUnit::from_str(&self.notice_unit)?;
        contract.kept_deadline = parse(kept)?;
        contract.cancelled_on = parse(cancelled)?;
        contract.ends_on = parse(ends)?;
        Ok(contract)
    }
}

/// Repository for contracts and the detection ignore list.
pub struct ContractRepository;

impl ContractRepository {
    /// Lists all contracts.
    pub fn list(conn: &Connection) -> Result<Vec<StoredContract>, DomainError> {
        let mut stmt = conn
            .prepare_cached(&format!("SELECT {COLUMNS} FROM contracts ORDER BY title, id;"))
            .map_err(map_sqlite_error)?;
        let rows = stmt.query_map([], map_row).map_err(map_sqlite_error)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sqlite_error)?.into_domain()?);
        }
        Ok(out)
    }

    /// Fetches one contract.
    pub fn get(conn: &Connection, id: &str) -> Result<Option<StoredContract>, DomainError> {
        conn.prepare_cached(&format!("SELECT {COLUMNS} FROM contracts WHERE id = ?1;"))
            .map_err(map_sqlite_error)?
            .query_row([id], map_row)
            .optional()
            .map_err(map_sqlite_error)?
            .map(RawContract::into_domain)
            .transpose()
    }

    /// Inserts or fully updates a contract.
    pub fn upsert(conn: &Connection, c: &StoredContract) -> Result<(), DomainError> {
        let date = |d: Option<NaiveDate>| d.map(format_date_csv);
        conn.prepare_cached(&format!(
            "INSERT INTO contracts ({COLUMNS})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                provider = excluded.provider,
                provider_address = excluded.provider_address,
                customer_number = excluded.customer_number,
                amount_cents = excluded.amount_cents,
                interval_months = excluded.interval_months,
                start_date = excluded.start_date,
                term_months = excluded.term_months,
                renewal_months = excluded.renewal_months,
                notice_value = excluded.notice_value,
                notice_unit = excluded.notice_unit,
                remind_days = excluded.remind_days,
                kept_deadline = excluded.kept_deadline,
                cancelled_on = excluded.cancelled_on,
                ends_on = excluded.ends_on;"
        ))
        .map_err(map_sqlite_error)?
        .execute(params![
            c.id,
            c.source_key,
            c.title,
            c.provider,
            c.provider_address,
            c.customer_number,
            c.amount_cents,
            c.interval_months,
            date(c.terms.start_date),
            c.terms.term_months,
            c.terms.renewal_months,
            c.terms.notice_value,
            c.terms.notice_unit.as_str(),
            c.remind_days,
            date(c.kept_deadline),
            date(c.cancelled_on),
            date(c.ends_on),
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Deletes a contract. Subscriptions and expenses stay untouched.
    pub fn delete(conn: &Connection, id: &str) -> Result<bool, DomainError> {
        let removed = conn
            .execute("DELETE FROM contracts WHERE id = ?1;", [id])
            .map_err(map_sqlite_error)?;
        Ok(removed > 0)
    }

    /// Hides a detected contract for good.
    pub fn ignore_source(conn: &Connection, source_key: &str) -> Result<(), DomainError> {
        conn.execute(
            "INSERT OR IGNORE INTO contract_ignores (source_key) VALUES (?1);",
            [source_key],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Lists the sources hidden with `ignore_source`.
    pub fn ignored_sources(conn: &Connection) -> Result<Vec<String>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT source_key FROM contract_ignores;")
            .map_err(map_sqlite_error)?;
        let rows = stmt.query_map([], |row| row.get(0)).map_err(map_sqlite_error)?;
        rows.collect::<Result<_, _>>().map_err(map_sqlite_error)
    }

    /// Reads all single expenses as plain payments for the contract detection.
    pub fn expense_payments(conn: &Connection) -> Result<Vec<PaymentRecord>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT title, amount_cents, occurred_on FROM one_time_expenses;")
            .map_err(map_sqlite_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?))
            })
            .map_err(map_sqlite_error)?;
        let mut out = Vec::new();
        for row in rows {
            let (title, amount_cents, date) = row.map_err(map_sqlite_error)?;
            out.push(PaymentRecord {
                title,
                amount_cents,
                date: parse_stored_date(&date)?,
            });
        }
        Ok(out)
    }
}
