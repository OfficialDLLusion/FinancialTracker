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
    validate_billing_month, validate_title, BillingCadence, DomainError, LexoRank, PaydayAnchor,
    PaymentStatus, Subscription,
};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error_ext::{map_sqlite_error, with_savepoint};

/// Effective subscription terms (amount, cadence, billing day/month, paused state) from one cycle onward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionTerms {
    pub amount_cents: i64,
    pub cadence: BillingCadence,
    pub billing_day: u8,
    pub billing_month: Option<u8>,
    pub active: bool,
}

impl SubscriptionTerms {
    /// Extracts the versioned terms of `sub`.
    pub fn of(sub: &Subscription) -> Self {
        Self {
            amount_cents: sub.amount_cents,
            cadence: sub.cadence,
            billing_day: sub.billing_day,
            billing_month: sub.billing_month,
            active: sub.active,
        }
    }
}

/// Selects the effective terms for cycle `?CYCLE` (latest revision `<=` cycle, else base row).
const SELECT_EFFECTIVE: &str = "SELECT
        s.id,
        s.title,
        COALESCE(r.amount_cents, s.amount_cents),
        COALESCE(r.billing_cadence, s.billing_cadence),
        COALESCE(r.billing_day, s.billing_day),
        s.category_id,
        COALESCE(r.active, s.active),
        s.created_cycle_index,
        s.sort_rank,
        COALESCE(p.payment_status, 'Open') AS payment_status,
        p.paid_at,
        CASE WHEN r.subscription_id IS NULL THEN s.billing_month ELSE r.billing_month END
     FROM subscriptions s
     LEFT JOIN subscription_revisions r
        ON r.subscription_id = s.id
       AND r.effective_cycle_index = (
            SELECT MAX(r2.effective_cycle_index) FROM subscription_revisions r2
             WHERE r2.subscription_id = s.id AND r2.effective_cycle_index <= :cycle
       )
     LEFT JOIN subscription_cycle_payments p
        ON p.subscription_id = s.id AND p.cycle_index = :cycle";

fn map_row(row: &Row<'_>) -> rusqlite::Result<RawSubscriptionRow> {
    Ok(RawSubscriptionRow {
        id: row.get(0)?,
        title: row.get(1)?,
        amount_cents: row.get(2)?,
        cadence_raw: row.get(3)?,
        billing_day_raw: row.get(4)?,
        category_id: row.get(5)?,
        active_raw: row.get(6)?,
        created_cycle_index: row.get(7)?,
        sort_rank: row.get(8)?,
        payment_status_raw: row.get(9)?,
        paid_at: row.get(10)?,
        billing_month_raw: row.get(11)?,
    })
}

struct RawSubscriptionRow {
    id: String,
    title: String,
    amount_cents: i64,
    cadence_raw: String,
    billing_day_raw: i64,
    category_id: String,
    active_raw: i64,
    created_cycle_index: i32,
    sort_rank: String,
    payment_status_raw: String,
    paid_at: Option<String>,
    billing_month_raw: Option<i64>,
}

impl RawSubscriptionRow {
    fn into_domain(self) -> Result<Subscription, DomainError> {
        let billing_day = u8::try_from(self.billing_day_raw)
            .map_err(|_| DomainError::InvalidPaydayDay)
            .and_then(|d| PaydayAnchor::new(d).map(|a| a.day_of_month))?;
        let billing_month = self
            .billing_month_raw
            .and_then(|m| u8::try_from(m).ok())
            .filter(|m| (1..=12).contains(m));
        Ok(Subscription {
            id: self.id,
            title: self.title,
            amount_cents: self.amount_cents,
            cadence: BillingCadence::from_str(&self.cadence_raw)?,
            billing_day,
            category_id: self.category_id,
            active: self.active_raw != 0,
            created_cycle_index: self.created_cycle_index,
            sort_rank: LexoRank(self.sort_rank),
            payment_status: PaymentStatus::from_str(&self.payment_status_raw)?,
            paid_at: self.paid_at,
            billing_month,
        })
    }
}

/// Repository for recurring subscriptions and per cycle settlement state.
pub struct SubscriptionRepository;

impl SubscriptionRepository {
    /// Lists subscriptions that exist in `cycle_index` (created on or before it and not ended),
    /// with the terms effective in that cycle joined with its per cycle payment state.
    pub fn list_for_cycle(
        conn: &Connection,
        cycle_index: i32,
    ) -> Result<Vec<Subscription>, DomainError> {
        let sql = format!(
            "{SELECT_EFFECTIVE}
             WHERE s.created_cycle_index <= :cycle
               AND (s.ended_cycle_index IS NULL OR s.ended_cycle_index > :cycle)
             ORDER BY s.sort_rank ASC, s.id ASC;"
        );
        let mut stmt = conn.prepare_cached(&sql).map_err(map_sqlite_error)?;
        let rows = stmt
            .query_map(&[(":cycle", &cycle_index)], map_row)
            .map_err(map_sqlite_error)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sqlite_error)?.into_domain()?);
        }
        Ok(out)
    }

    /// Fetches a single subscription with the terms effective in `cycle_index`.
    pub fn get(
        conn: &Connection,
        id: &str,
        cycle_index: i32,
    ) -> Result<Option<Subscription>, DomainError> {
        let sql = format!("{SELECT_EFFECTIVE} WHERE s.id = :id;");
        let mut stmt = conn.prepare_cached(&sql).map_err(map_sqlite_error)?;
        let row = stmt
            .query_row(
                rusqlite::named_params! { ":cycle": cycle_index, ":id": id },
                map_row,
            )
            .optional()
            .map_err(map_sqlite_error)?;
        row.map(RawSubscriptionRow::into_domain).transpose()
    }

    /// Returns the exclusive end cycle of a subscription deleted "from a cycle onward".
    pub fn ended_cycle_index(conn: &Connection, id: &str) -> Result<Option<i32>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT ended_cycle_index FROM subscriptions WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        Ok(stmt
            .query_row([id], |row| row.get::<_, Option<i32>>(0))
            .optional()
            .map_err(map_sqlite_error)?
            .flatten())
    }

    /// Inserts or updates a subscription template (base row; applies from its creation cycle).
    pub fn upsert(conn: &Connection, sub: &Subscription) -> Result<(), DomainError> {
        let clean_title = validate_title(&sub.title)?;
        if sub.amount_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }
        PaydayAnchor::new(sub.billing_day)?;
        let billing_month = validate_billing_month(sub.billing_month)?;

        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO subscriptions (
                    id, title, amount_cents, billing_cadence, billing_day, category_id,
                    active, created_cycle_index, sort_rank, billing_month
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    amount_cents = excluded.amount_cents,
                    billing_cadence = excluded.billing_cadence,
                    billing_day = excluded.billing_day,
                    category_id = excluded.category_id,
                    active = excluded.active,
                    sort_rank = excluded.sort_rank,
                    billing_month = excluded.billing_month;",
            )
            .map_err(map_sqlite_error)?;

        stmt.execute(params![
            sub.id,
            clean_title,
            sub.amount_cents,
            sub.cadence.as_str(),
            i64::from(sub.billing_day),
            sub.category_id,
            i64::from(sub.active),
            sub.created_cycle_index,
            sub.sort_rank.0,
            billing_month.map(i64::from),
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Updates only the non versioned attributes (title and category) of a subscription.
    pub fn update_title_and_category(
        conn: &Connection,
        id: &str,
        title: &str,
        category_id: &str,
    ) -> Result<(), DomainError> {
        let clean_title = validate_title(title)?;
        let updated = conn
            .prepare_cached("UPDATE subscriptions SET title = ?1, category_id = ?2 WHERE id = ?3;")
            .map_err(map_sqlite_error)?
            .execute(params![clean_title, category_id, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Subscription {id}")));
        }
        Ok(())
    }

    /// Records new terms effective from `effective_cycle_index` onward. Later revisions stay intact.
    pub fn upsert_revision(
        conn: &Connection,
        id: &str,
        effective_cycle_index: i32,
        terms: &SubscriptionTerms,
    ) -> Result<(), DomainError> {
        if terms.amount_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }
        PaydayAnchor::new(terms.billing_day)?;
        let billing_month = validate_billing_month(terms.billing_month)?;
        conn.prepare_cached(
            "INSERT INTO subscription_revisions (
                subscription_id, effective_cycle_index, amount_cents, billing_cadence,
                billing_day, billing_month, active
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(subscription_id, effective_cycle_index) DO UPDATE SET
                amount_cents = excluded.amount_cents,
                billing_cadence = excluded.billing_cadence,
                billing_day = excluded.billing_day,
                billing_month = excluded.billing_month,
                active = excluded.active;",
        )
        .map_err(map_sqlite_error)?
        .execute(params![
            id,
            effective_cycle_index,
            terms.amount_cents,
            terms.cadence.as_str(),
            i64::from(terms.billing_day),
            billing_month.map(i64::from),
            i64::from(terms.active),
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Ends a subscription from `from_cycle_index` onward (exclusive end). Earlier cycles keep it.
    ///
    /// Returns `true` when the subscription was removed entirely because it did not exist
    /// before `from_cycle_index`.
    pub fn end_from_cycle(
        conn: &Connection,
        id: &str,
        from_cycle_index: i32,
    ) -> Result<bool, DomainError> {
        with_savepoint(conn, "end_subscription_from_cycle", |c| {
            let created: Option<i32> = c
                .prepare_cached("SELECT created_cycle_index FROM subscriptions WHERE id = ?1;")
                .map_err(map_sqlite_error)?
                .query_row([id], |row| row.get(0))
                .optional()
                .map_err(map_sqlite_error)?;
            let created =
                created.ok_or_else(|| DomainError::EntityNotFound(format!("Subscription {id}")))?;

            if from_cycle_index <= created {
                Self::delete(c, id)?;
                return Ok(true);
            }

            c.prepare_cached("UPDATE subscriptions SET ended_cycle_index = ?1 WHERE id = ?2;")
                .map_err(map_sqlite_error)?
                .execute(params![from_cycle_index, id])
                .map_err(map_sqlite_error)?;
            c.prepare_cached(
                "DELETE FROM subscription_cycle_payments WHERE subscription_id = ?1 AND cycle_index >= ?2;",
            )
            .map_err(map_sqlite_error)?
            .execute(params![id, from_cycle_index])
            .map_err(map_sqlite_error)?;
            c.prepare_cached(
                "DELETE FROM subscription_revisions WHERE subscription_id = ?1 AND effective_cycle_index >= ?2;",
            )
            .map_err(map_sqlite_error)?
            .execute(params![id, from_cycle_index])
            .map_err(map_sqlite_error)?;
            Ok(false)
        })
    }

    /// Deletes a subscription entirely, cascading its per cycle payment records and revisions.
    pub fn delete(conn: &Connection, id: &str) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("DELETE FROM subscriptions WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let deleted = stmt.execute([id]).map_err(map_sqlite_error)?;
        if deleted == 0 {
            return Err(DomainError::EntityNotFound(format!("Subscription {id}")));
        }
        Ok(())
    }

    /// Toggles `Open <-> Paid` for a subscription exclusively within `cycle_index`.
    pub fn toggle_paid(
        conn: &Connection,
        id: &str,
        cycle_index: i32,
    ) -> Result<PaymentStatus, DomainError> {
        let mut exists_stmt = conn
            .prepare_cached("SELECT 1 FROM subscriptions WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let exists = exists_stmt
            .query_row([id], |_| Ok(()))
            .optional()
            .map_err(map_sqlite_error)?
            .is_some();
        if !exists {
            return Err(DomainError::EntityNotFound(format!("Subscription {id}")));
        }

        let mut status_stmt = conn
            .prepare_cached(
                "SELECT payment_status FROM subscription_cycle_payments
                 WHERE subscription_id = ?1 AND cycle_index = ?2;",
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
        let paid_at = match next {
            PaymentStatus::Paid => Some(Utc::now().format("%Y/%m/%d %H:%M:%S").to_string()),
            PaymentStatus::Open => None,
        };

        let mut upsert_stmt = conn
            .prepare_cached(
                "INSERT INTO subscription_cycle_payments (
                    subscription_id, cycle_index, payment_status, paid_at
                 )
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(subscription_id, cycle_index) DO UPDATE SET
                    payment_status = excluded.payment_status,
                    paid_at = excluded.paid_at;",
            )
            .map_err(map_sqlite_error)?;
        upsert_stmt
            .execute(params![id, cycle_index, next.as_str(), paid_at])
            .map_err(map_sqlite_error)?;

        Ok(next)
    }

    /// Atomically marks multiple subscriptions as `Paid` within `cycle_index`, returning how many transitioned to `Paid`.
    pub fn mark_many_paid(
        conn: &Connection,
        ids: &[String],
        cycle_index: i32,
    ) -> Result<u32, DomainError> {
        if ids.is_empty() {
            return Ok(0);
        }

        with_savepoint(conn, "mark_many_subscriptions_paid", |c| {
            let paid_at = Utc::now().format("%Y/%m/%d %H:%M:%S").to_string();
            let mut exists_stmt = c
                .prepare_cached("SELECT 1 FROM subscriptions WHERE id = ?1;")
                .map_err(map_sqlite_error)?;
            let mut status_stmt = c
                .prepare_cached(
                    "SELECT payment_status FROM subscription_cycle_payments
                     WHERE subscription_id = ?1 AND cycle_index = ?2;",
                )
                .map_err(map_sqlite_error)?;
            let mut upsert_stmt = c
                .prepare_cached(
                    "INSERT INTO subscription_cycle_payments (
                        subscription_id, cycle_index, payment_status, paid_at
                     )
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(subscription_id, cycle_index) DO UPDATE SET
                        payment_status = excluded.payment_status,
                        paid_at = excluded.paid_at;",
                )
                .map_err(map_sqlite_error)?;

            let mut settled_count = 0u32;
            for id in ids {
                let exists = exists_stmt
                    .query_row([id.as_str()], |_| Ok(()))
                    .optional()
                    .map_err(map_sqlite_error)?
                    .is_some();
                if !exists {
                    return Err(DomainError::EntityNotFound(format!("Subscription {id}")));
                }

                let current = status_stmt
                    .query_row(params![id, cycle_index], |row| row.get::<_, String>(0))
                    .optional()
                    .map_err(map_sqlite_error)?
                    .map(|raw| PaymentStatus::from_str(&raw))
                    .transpose()?
                    .unwrap_or(PaymentStatus::Open);

                if current != PaymentStatus::Paid {
                    upsert_stmt
                        .execute(params![
                            id,
                            cycle_index,
                            PaymentStatus::Paid.as_str(),
                            &paid_at
                        ])
                        .map_err(map_sqlite_error)?;
                    settled_count = settled_count.saturating_add(1);
                }
            }
            Ok(settled_count)
        })
    }

    /// Renames a subscription inline.
    pub fn rename(conn: &Connection, id: &str, new_title: &str) -> Result<(), DomainError> {
        let clean_title = validate_title(new_title)?;
        let mut stmt = conn
            .prepare_cached("UPDATE subscriptions SET title = ?1 WHERE id = ?2;")
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![clean_title, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Subscription {id}")));
        }
        Ok(())
    }

    /// Moves a subscription to a target category and updates its `LexoRank`.
    pub fn move_rank_and_category(
        conn: &Connection,
        id: &str,
        target_category_id: &str,
        new_rank: &LexoRank,
    ) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "UPDATE subscriptions SET category_id = ?1, sort_rank = ?2 WHERE id = ?3;",
            )
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![target_category_id, new_rank.0, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Subscription {id}")));
        }
        Ok(())
    }

    /// Returns the earliest `created_cycle_index` across all subscriptions, if any exist.
    pub fn earliest_cycle_index(conn: &Connection) -> Result<Option<i32>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT MIN(created_cycle_index) FROM subscriptions;")
            .map_err(map_sqlite_error)?;
        stmt.query_row([], |row| row.get::<_, Option<i32>>(0))
            .map_err(map_sqlite_error)
    }
}
