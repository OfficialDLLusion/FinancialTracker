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
use fit_domain::{
    format_date_csv, validate_title, DomainError, LexoRank, OneTimeExpense, PaymentStatus,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error_ext::map_sqlite_error;

/// Repository for single variable expenses recorded within specific billing cycles.
pub struct ExpenseRepository;

impl ExpenseRepository {
    /// Lists all single expenses belonging to `cycle_index`, ordered by `sort_rank`.
    pub fn list_for_cycle(
        conn: &Connection,
        cycle_index: i32,
    ) -> Result<Vec<OneTimeExpense>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, title, amount_cents, occurred_on, cycle_index, category_id, payment_status, sort_rank
                 FROM one_time_expenses
                 WHERE cycle_index = ?1
                 ORDER BY sort_rank ASC, id ASC;",
            )
            .map_err(map_sqlite_error)?;

        let rows = stmt
            .query_map([cycle_index], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i32>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .map_err(map_sqlite_error)?;

        let mut out = Vec::new();
        for row in rows {
            let (
                id,
                title,
                amount_cents,
                occurred_on_raw,
                cycle_index,
                category_id,
                payment_status_raw,
                sort_rank,
            ) = row.map_err(map_sqlite_error)?;

            out.push(OneTimeExpense {
                id,
                title,
                amount_cents,
                occurred_on: parse_stored_date(&occurred_on_raw)?,
                cycle_index,
                category_id,
                payment_status: PaymentStatus::from_str(&payment_status_raw)?,
                sort_rank: LexoRank(sort_rank),
            });
        }
        Ok(out)
    }

    /// Fetches a single expense by ID.
    pub fn get(conn: &Connection, id: &str) -> Result<Option<OneTimeExpense>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, title, amount_cents, occurred_on, cycle_index, category_id, payment_status, sort_rank
                 FROM one_time_expenses
                 WHERE id = ?1;",
            )
            .map_err(map_sqlite_error)?;

        let row = stmt
            .query_row([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i32>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .optional()
            .map_err(map_sqlite_error)?;

        row.map(
            |(
                id,
                title,
                amount_cents,
                occurred_on_raw,
                cycle_index,
                category_id,
                payment_status_raw,
                sort_rank,
            )| {
                Ok(OneTimeExpense {
                    id,
                    title,
                    amount_cents,
                    occurred_on: parse_stored_date(&occurred_on_raw)?,
                    cycle_index,
                    category_id,
                    payment_status: PaymentStatus::from_str(&payment_status_raw)?,
                    sort_rank: LexoRank(sort_rank),
                })
            },
        )
        .transpose()
    }

    /// Inserts or updates a single expense.
    pub fn upsert(conn: &Connection, expense: &OneTimeExpense) -> Result<(), DomainError> {
        let clean_title = validate_title(&expense.title)?;
        if expense.amount_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }

        let occurred_on_str = format_date_csv(expense.occurred_on);
        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO one_time_expenses (
                    id, title, amount_cents, occurred_on, cycle_index, category_id, payment_status, sort_rank
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    amount_cents = excluded.amount_cents,
                    occurred_on = excluded.occurred_on,
                    cycle_index = excluded.cycle_index,
                    category_id = excluded.category_id,
                    payment_status = excluded.payment_status,
                    sort_rank = excluded.sort_rank;",
            )
            .map_err(map_sqlite_error)?;

        stmt.execute(params![
            expense.id,
            clean_title,
            expense.amount_cents,
            occurred_on_str,
            expense.cycle_index,
            expense.category_id,
            expense.payment_status.as_str(),
            expense.sort_rank.0,
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Deletes a single expense by ID.
    pub fn delete(conn: &Connection, id: &str) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("DELETE FROM one_time_expenses WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let deleted = stmt.execute([id]).map_err(map_sqlite_error)?;
        if deleted == 0 {
            return Err(DomainError::EntityNotFound(format!("Single Expense {id}")));
        }
        Ok(())
    }

    /// Toggles `Open <-> Paid` on a single expense and returns the updated status.
    pub fn toggle_paid(conn: &Connection, id: &str) -> Result<PaymentStatus, DomainError> {
        let mut read_stmt = conn
            .prepare_cached("SELECT payment_status FROM one_time_expenses WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let current_raw = read_stmt
            .query_row([id], |row| row.get::<_, String>(0))
            .optional()
            .map_err(map_sqlite_error)?
            .ok_or_else(|| DomainError::EntityNotFound(format!("Single Expense {id}")))?;

        let next = PaymentStatus::from_str(&current_raw)?.toggle();
        let mut update_stmt = conn
            .prepare_cached("UPDATE one_time_expenses SET payment_status = ?1 WHERE id = ?2;")
            .map_err(map_sqlite_error)?;
        update_stmt
            .execute(params![next.as_str(), id])
            .map_err(map_sqlite_error)?;

        Ok(next)
    }

    /// Renames a single expense inline.
    pub fn rename(conn: &Connection, id: &str, new_title: &str) -> Result<(), DomainError> {
        let clean_title = validate_title(new_title)?;
        let mut stmt = conn
            .prepare_cached("UPDATE one_time_expenses SET title = ?1 WHERE id = ?2;")
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![clean_title, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Single Expense {id}")));
        }
        Ok(())
    }

    /// Moves a single expense to a target category and updates its `LexoRank`.
    pub fn move_rank_and_category(
        conn: &Connection,
        id: &str,
        target_category_id: &str,
        new_rank: &LexoRank,
    ) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "UPDATE one_time_expenses SET category_id = ?1, sort_rank = ?2 WHERE id = ?3;",
            )
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![target_category_id, new_rank.0, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Single Expense {id}")));
        }
        Ok(())
    }

    /// Returns the earliest `cycle_index` present in `one_time_expenses`.
    pub fn earliest_cycle_index(conn: &Connection) -> Result<Option<i32>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT MIN(cycle_index) FROM one_time_expenses;")
            .map_err(map_sqlite_error)?;
        stmt.query_row([], |row| row.get::<_, Option<i32>>(0))
            .map_err(map_sqlite_error)
    }
}

pub(crate) fn parse_stored_date(raw: &str) -> Result<NaiveDate, DomainError> {
    let trimmed = raw.trim();
    for fmt in ["%Y/%m/%d", "%d.%m.%Y", "%d/%m/%Y", "%Y-%m-%d", "%Y %m %d"] {
        if let Ok(date) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Ok(date);
        }
    }
    Err(DomainError::StorageFailure(
        "Stored expense date could not be parsed.".to_string(),
    ))
}
