// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use chrono::Utc;
use fit_domain::{
    planned_installment_cents, validate_title, DebtObligation, DomainError, IbanCode, LexoRank,
    PaymentStatus,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error_ext::map_sqlite_error;

/// Repository for debt obligations and per cycle installment settlements.
pub struct DebtRepository;

impl DebtRepository {
    /// Lists debt obligations created on or before `cycle_index`, computing remaining principal balances.
    pub fn list_for_cycle(
        conn: &Connection,
        cycle_index: i32,
    ) -> Result<Vec<DebtObligation>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT
                    d.id,
                    d.creditor_name,
                    d.iban_electronic,
                    d.category_id,
                    d.total_principal_cents,
                    d.monthly_installment_cents,
                    d.initial_paid_cents,
                    d.active,
                    d.created_cycle_index,
                    d.sort_rank,
                    COALESCE(p.payment_status, 'Open') AS payment_status,
                    COALESCE(p.amount_paid_cents, 0) AS amount_paid_this_cycle_cents,
                    p.paid_at,
                    COALESCE((
                        SELECT SUM(dp.amount_paid_cents)
                        FROM debt_cycle_payments dp
                        WHERE dp.debt_id = d.id
                          AND dp.payment_status = 'Paid'
                          AND dp.cycle_index <= ?1
                    ), 0) AS paid_installments_sum_cents,
                    COALESCE((
                        SELECT SUM(dp.amount_paid_cents)
                        FROM debt_cycle_payments dp
                        WHERE dp.debt_id = d.id AND dp.payment_status = 'Paid'
                    ), 0) AS paid_all_cycles_cents,
                    (
                        SELECT COUNT(*)
                        FROM debt_cycle_payments dp
                        WHERE dp.debt_id = d.id
                          AND dp.payment_status = 'Paid'
                          AND dp.cycle_index >= d.created_cycle_index
                          AND dp.cycle_index < ?1
                    ) AS paid_cycles_before
                 FROM debt_obligations d
                 LEFT JOIN debt_cycle_payments p
                    ON p.debt_id = d.id AND p.cycle_index = ?1
                 WHERE d.created_cycle_index <= ?1
                 ORDER BY d.sort_rank ASC, d.id ASC;",
            )
            .map_err(map_sqlite_error)?;

        let rows = stmt
            .query_map([cycle_index], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i32>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, Option<String>>(12)?,
                    row.get::<_, i64>(13)?,
                    row.get::<_, i64>(14)?,
                    row.get::<_, i64>(15)?,
                ))
            })
            .map_err(map_sqlite_error)?;

        let mut out = Vec::new();
        for row in rows {
            let (
                id,
                creditor_name,
                iban_electronic,
                category_id,
                total_principal_cents,
                monthly_installment_cents,
                initial_paid_cents,
                active_raw,
                created_cycle_index,
                sort_rank,
                payment_status_raw,
                amount_paid_this_cycle_cents,
                paid_at,
                paid_installments_sum_cents,
                paid_all_cycles_cents,
                paid_cycles_before,
            ) = row.map_err(map_sqlite_error)?;

            let iban = iban_electronic
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(IbanCode::parse)
                .transpose()?;

            let remaining_balance_cents = total_principal_cents
                .saturating_sub(initial_paid_cents)
                .saturating_sub(paid_installments_sum_cents)
                .max(0);

            out.push(DebtObligation {
                id,
                creditor_name,
                iban,
                category_id,
                total_principal_cents,
                monthly_installment_cents,
                initial_paid_cents,
                remaining_balance_cents,
                active: active_raw != 0,
                created_cycle_index,
                sort_rank: LexoRank(sort_rank),
                payment_status: PaymentStatus::from_str(&payment_status_raw)?,
                amount_paid_this_cycle_cents,
                planned_installment_cents: planned_installment_cents(
                    total_principal_cents
                        .saturating_sub(initial_paid_cents)
                        .saturating_sub(paid_all_cycles_cents),
                    monthly_installment_cents,
                    i64::from(cycle_index) - i64::from(created_cycle_index) - paid_cycles_before,
                ),
                paid_at,
            });
        }
        Ok(out)
    }

    /// Fetches a single debt obligation for `cycle_index`.
    pub fn get(
        conn: &Connection,
        id: &str,
        cycle_index: i32,
    ) -> Result<Option<DebtObligation>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT
                    d.id,
                    d.creditor_name,
                    d.iban_electronic,
                    d.category_id,
                    d.total_principal_cents,
                    d.monthly_installment_cents,
                    d.initial_paid_cents,
                    d.active,
                    d.created_cycle_index,
                    d.sort_rank,
                    COALESCE(p.payment_status, 'Open') AS payment_status,
                    COALESCE(p.amount_paid_cents, 0) AS amount_paid_this_cycle_cents,
                    p.paid_at,
                    COALESCE((
                        SELECT SUM(dp.amount_paid_cents)
                        FROM debt_cycle_payments dp
                        WHERE dp.debt_id = d.id
                          AND dp.payment_status = 'Paid'
                          AND dp.cycle_index <= ?2
                    ), 0) AS paid_installments_sum_cents,
                    COALESCE((
                        SELECT SUM(dp.amount_paid_cents)
                        FROM debt_cycle_payments dp
                        WHERE dp.debt_id = d.id AND dp.payment_status = 'Paid'
                    ), 0) AS paid_all_cycles_cents,
                    (
                        SELECT COUNT(*)
                        FROM debt_cycle_payments dp
                        WHERE dp.debt_id = d.id
                          AND dp.payment_status = 'Paid'
                          AND dp.cycle_index >= d.created_cycle_index
                          AND dp.cycle_index < ?2
                    ) AS paid_cycles_before
                 FROM debt_obligations d
                 LEFT JOIN debt_cycle_payments p
                    ON p.debt_id = d.id AND p.cycle_index = ?2
                 WHERE d.id = ?1;",
            )
            .map_err(map_sqlite_error)?;

        let row = stmt
            .query_row(params![id, cycle_index], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i32>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, Option<String>>(12)?,
                    row.get::<_, i64>(13)?,
                    row.get::<_, i64>(14)?,
                    row.get::<_, i64>(15)?,
                ))
            })
            .optional()
            .map_err(map_sqlite_error)?;

        row.map(
            |(
                id,
                creditor_name,
                iban_electronic,
                category_id,
                total_principal_cents,
                monthly_installment_cents,
                initial_paid_cents,
                active_raw,
                created_cycle_index,
                sort_rank,
                payment_status_raw,
                amount_paid_this_cycle_cents,
                paid_at,
                paid_installments_sum_cents,
                paid_all_cycles_cents,
                paid_cycles_before,
            )| {
                let iban = iban_electronic
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(IbanCode::parse)
                    .transpose()?;

                let remaining_balance_cents = total_principal_cents
                    .saturating_sub(initial_paid_cents)
                    .saturating_sub(paid_installments_sum_cents)
                    .max(0);

                Ok(DebtObligation {
                    id,
                    creditor_name,
                    iban,
                    category_id,
                    total_principal_cents,
                    monthly_installment_cents,
                    initial_paid_cents,
                    remaining_balance_cents,
                    active: active_raw != 0,
                    created_cycle_index,
                    sort_rank: LexoRank(sort_rank),
                    payment_status: PaymentStatus::from_str(&payment_status_raw)?,
                    amount_paid_this_cycle_cents,
                    planned_installment_cents: planned_installment_cents(
                        total_principal_cents
                            .saturating_sub(initial_paid_cents)
                            .saturating_sub(paid_all_cycles_cents),
                        monthly_installment_cents,
                        i64::from(cycle_index)
                            - i64::from(created_cycle_index)
                            - paid_cycles_before,
                    ),
                    paid_at,
                })
            },
        )
        .transpose()
    }

    /// Inserts or updates a debt obligation template.
    pub fn upsert(conn: &Connection, debt: &DebtObligation) -> Result<(), DomainError> {
        let clean_creditor = validate_title(&debt.creditor_name)?;
        if debt.total_principal_cents < 0
            || debt.monthly_installment_cents < 0
            || debt.initial_paid_cents < 0
        {
            return Err(DomainError::InvalidAmount);
        }

        let iban_electronic = debt.iban.as_ref().map(|i| i.electronic().to_string());
        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO debt_obligations (
                    id, creditor_name, iban_electronic, category_id,
                    total_principal_cents, monthly_installment_cents, initial_paid_cents,
                    active, created_cycle_index, sort_rank
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    creditor_name = excluded.creditor_name,
                    iban_electronic = excluded.iban_electronic,
                    category_id = excluded.category_id,
                    total_principal_cents = excluded.total_principal_cents,
                    monthly_installment_cents = excluded.monthly_installment_cents,
                    initial_paid_cents = excluded.initial_paid_cents,
                    active = excluded.active,
                    sort_rank = excluded.sort_rank;",
            )
            .map_err(map_sqlite_error)?;

        stmt.execute(params![
            debt.id,
            clean_creditor,
            iban_electronic,
            debt.category_id,
            debt.total_principal_cents,
            debt.monthly_installment_cents,
            debt.initial_paid_cents,
            i64::from(debt.active),
            debt.created_cycle_index,
            debt.sort_rank.0,
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Deletes a debt obligation and cascades its per cycle payment records.
    pub fn delete(conn: &Connection, id: &str) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("DELETE FROM debt_obligations WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let deleted = stmt.execute([id]).map_err(map_sqlite_error)?;
        if deleted == 0 {
            return Err(DomainError::EntityNotFound(format!("Debt {id}")));
        }
        Ok(())
    }

    /// Returns everything paid on a debt across all cycles (without the initial payment).
    pub fn total_paid_cents(conn: &Connection, id: &str) -> Result<i64, DomainError> {
        conn.prepare_cached(
            "SELECT COALESCE(SUM(amount_paid_cents), 0) FROM debt_cycle_payments
             WHERE debt_id = ?1 AND payment_status = 'Paid';",
        )
        .map_err(map_sqlite_error)?
        .query_row([id], |row| row.get(0))
        .map_err(map_sqlite_error)
    }

    /// Toggles `Open <-> Paid` for a debt installment within `cycle_index`.
    pub fn toggle_paid(
        conn: &Connection,
        id: &str,
        cycle_index: i32,
        installment_cents: i64,
    ) -> Result<PaymentStatus, DomainError> {
        if installment_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }

        let mut exists_stmt = conn
            .prepare_cached("SELECT 1 FROM debt_obligations WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let exists = exists_stmt
            .query_row([id], |_| Ok(()))
            .optional()
            .map_err(map_sqlite_error)?
            .is_some();
        if !exists {
            return Err(DomainError::EntityNotFound(format!("Debt {id}")));
        }

        let mut status_stmt = conn
            .prepare_cached(
                "SELECT payment_status FROM debt_cycle_payments
                 WHERE debt_id = ?1 AND cycle_index = ?2;",
            )
            .map_err(map_sqlite_error)?;
        let current = status_stmt
            .query_row(params![id, cycle_index], |row| row.get::<_, String>(0))
            .optional()
            .map_err(map_sqlite_error)?
            .map(|raw| PaymentStatus::from_str(&raw))
            .transpose()?
            .unwrap_or(PaymentStatus::Open);

        let next = current.toggle();
        let (amount_paid, paid_at) = match next {
            PaymentStatus::Paid => (
                installment_cents,
                Some(Utc::now().format("%Y/%m/%d %H:%M:%S").to_string()),
            ),
            PaymentStatus::Open => (0, None),
        };

        let mut upsert_stmt = conn
            .prepare_cached(
                "INSERT INTO debt_cycle_payments (
                    debt_id, cycle_index, payment_status, amount_paid_cents, paid_at
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(debt_id, cycle_index) DO UPDATE SET
                    payment_status = excluded.payment_status,
                    amount_paid_cents = excluded.amount_paid_cents,
                    paid_at = excluded.paid_at;",
            )
            .map_err(map_sqlite_error)?;
        upsert_stmt
            .execute(params![id, cycle_index, next.as_str(), amount_paid, paid_at])
            .map_err(map_sqlite_error)?;

        Ok(next)
    }

    /// Renames a debt obligation's creditor inline.
    pub fn rename(
        conn: &Connection,
        id: &str,
        new_creditor_name: &str,
    ) -> Result<(), DomainError> {
        let clean_name = validate_title(new_creditor_name)?;
        let mut stmt = conn
            .prepare_cached("UPDATE debt_obligations SET creditor_name = ?1 WHERE id = ?2;")
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![clean_name, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Debt {id}")));
        }
        Ok(())
    }

    /// Moves a debt obligation to a target category and updates its `LexoRank`.
    pub fn move_rank_and_category(
        conn: &Connection,
        id: &str,
        target_category_id: &str,
        new_rank: &LexoRank,
    ) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "UPDATE debt_obligations SET category_id = ?1, sort_rank = ?2 WHERE id = ?3;",
            )
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![target_category_id, new_rank.0, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Debt {id}")));
        }
        Ok(())
    }

    /// Returns the earliest `created_cycle_index` across all debt obligations, if any exist.
    pub fn earliest_cycle_index(conn: &Connection) -> Result<Option<i32>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT MIN(created_cycle_index) FROM debt_obligations;")
            .map_err(map_sqlite_error)?;
        stmt.query_row([], |row| row.get::<_, Option<i32>>(0))
            .map_err(map_sqlite_error)
    }
}
