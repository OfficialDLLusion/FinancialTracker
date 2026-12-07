// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use fit_domain::{DomainError, PeriodSnapshot};
use rusqlite::{params, Connection};

use crate::error_ext::map_sqlite_error;

/// Repository persisting materialized cycle rollover checkpoints in `cycle_checkpoints`.
pub struct CheckpointRepository;

impl CheckpointRepository {
    /// Loads all saved cycle checkpoints ordered by `cycle_index ASC`.
    pub fn load_all(conn: &Connection) -> Result<Vec<PeriodSnapshot>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT
                    cycle_index,
                    previous_carryover_cents,
                    salary_cents,
                    subscriptions_total_cents,
                    single_expenses_total_cents,
                    debt_installments_total_cents,
                    total_committed_cents,
                    total_paid_cents,
                    settled_count,
                    total_item_count,
                    available_for_next_cycle_cents
                 FROM cycle_checkpoints
                 ORDER BY cycle_index ASC;",
            )
            .map_err(map_sqlite_error)?;

        let rows = stmt
            .query_map([], |row| {
                Ok(PeriodSnapshot {
                    cycle_index: row.get(0)?,
                    previous_carryover_cents: row.get(1)?,
                    salary_cents: row.get(2)?,
                    subscriptions_total_cents: row.get(3)?,
                    single_expenses_total_cents: row.get(4)?,
                    debt_installments_total_cents: row.get(5)?,
                    total_committed_cents: row.get(6)?,
                    total_paid_cents: row.get(7)?,
                    settled_count: row.get(8)?,
                    total_item_count: row.get(9)?,
                    available_for_next_cycle_cents: row.get(10)?,
                })
            })
            .map_err(map_sqlite_error)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sqlite_error)?);
        }
        Ok(out)
    }

    /// Inserts or updates a single `PeriodSnapshot` row.
    pub fn upsert(conn: &Connection, snapshot: &PeriodSnapshot) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO cycle_checkpoints (
                    cycle_index,
                    previous_carryover_cents,
                    salary_cents,
                    subscriptions_total_cents,
                    single_expenses_total_cents,
                    debt_installments_total_cents,
                    total_committed_cents,
                    total_paid_cents,
                    settled_count,
                    total_item_count,
                    available_for_next_cycle_cents
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(cycle_index) DO UPDATE SET
                    previous_carryover_cents = excluded.previous_carryover_cents,
                    salary_cents = excluded.salary_cents,
                    subscriptions_total_cents = excluded.subscriptions_total_cents,
                    single_expenses_total_cents = excluded.single_expenses_total_cents,
                    debt_installments_total_cents = excluded.debt_installments_total_cents,
                    total_committed_cents = excluded.total_committed_cents,
                    total_paid_cents = excluded.total_paid_cents,
                    settled_count = excluded.settled_count,
                    total_item_count = excluded.total_item_count,
                    available_for_next_cycle_cents = excluded.available_for_next_cycle_cents;",
            )
            .map_err(map_sqlite_error)?;

        stmt.execute(params![
            snapshot.cycle_index,
            snapshot.previous_carryover_cents,
            snapshot.salary_cents,
            snapshot.subscriptions_total_cents,
            snapshot.single_expenses_total_cents,
            snapshot.debt_installments_total_cents,
            snapshot.total_committed_cents,
            snapshot.total_paid_cents,
            snapshot.settled_count,
            snapshot.total_item_count,
            snapshot.available_for_next_cycle_cents,
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Deletes all persisted checkpoints with `cycle_index >= ?1`.
    pub fn delete_from(conn: &Connection, cycle_index: i32) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("DELETE FROM cycle_checkpoints WHERE cycle_index >= ?1;")
            .map_err(map_sqlite_error)?;
        stmt.execute([cycle_index]).map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Deletes all persisted checkpoints from `cycle_checkpoints`.
    pub fn clear_all(conn: &Connection) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("DELETE FROM cycle_checkpoints;")
            .map_err(map_sqlite_error)?;
        stmt.execute([]).map_err(map_sqlite_error)?;
        Ok(())
    }
}
