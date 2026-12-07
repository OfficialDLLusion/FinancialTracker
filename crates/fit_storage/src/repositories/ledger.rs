// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use fit_domain::{DomainError, PaydayAnchor, SalarySchedule};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error_ext::{map_sqlite_error, with_savepoint};

const KEY_ANCHOR_CYCLE_INDEX: &str = "anchor_cycle_index";
const KEY_VAULT_START_DATE: &str = "vault_start_date";
const KEY_DEBT_MODULE_ENABLED: &str = "debt_module_enabled";
const KEY_DEBT_PROMPT_DISMISSED: &str = "debt_prompt_dismissed";
const KEY_BACKUP_FOLDER: &str = "backup_folder";
const KEY_BACKUP_TARGETS_JSON: &str = "backup_targets_json";
const KEY_PRIVACY_BLUR_ON_UNFOCUS: &str = "privacy_blur_on_unfocus";
const KEY_OPENING_BALANCE_CENTS: &str = "opening_balance_cents";
const KEY_ROLLOVER_ENGINE_VERSION: &str = "rollover_engine_version";
/// Zwischenablage beim Verschieben der Zyklusindizes (weit außerhalb realer Indizes).
const CYCLE_SHIFT_PARKING: i64 = 100_000_000;

/// Repository for vault settings key/value pairs and the primary salary schedule.
pub struct LedgerRepository;

impl LedgerRepository {
    /// Reads a raw string value from `vault_settings` by key.
    pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, DomainError> {
        let mut stmt = conn
            .prepare_cached("SELECT value FROM vault_settings WHERE key = ?1;")
            .map_err(map_sqlite_error)?;
        stmt.query_row([key], |row| row.get::<_, String>(0))
            .optional()
            .map_err(map_sqlite_error)
    }

    /// Inserts or updates a key/value entry in `vault_settings`.
    pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO vault_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
            )
            .map_err(map_sqlite_error)?;
        stmt.execute(params![key, value]).map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Deletes a key from `vault_settings` if present.
    pub fn delete_setting(conn: &Connection, key: &str) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("DELETE FROM vault_settings WHERE key = ?1;")
            .map_err(map_sqlite_error)?;
        stmt.execute([key]).map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Reads the stored anchor billing cycle index.
    pub fn get_anchor_cycle_index(conn: &Connection) -> Result<Option<i32>, DomainError> {
        match Self::get_setting(conn, KEY_ANCHOR_CYCLE_INDEX)? {
            Some(raw) => raw.trim().parse::<i32>().map(Some).map_err(|_| {
                DomainError::StorageFailure("Stored anchor cycle index is invalid.".to_string())
            }),
            None => Ok(None),
        }
    }

    /// Stores the anchor billing cycle index.
    pub fn set_anchor_cycle_index(conn: &Connection, cycle_index: i32) -> Result<(), DomainError> {
        Self::set_setting(conn, KEY_ANCHOR_CYCLE_INDEX, &cycle_index.to_string())
    }

    /// Reads the stored calendar date (`YYYY/MM/DD`) on which this vault was originally started.
    pub fn get_vault_start_date(conn: &Connection) -> Result<Option<String>, DomainError> {
        match Self::get_setting(conn, KEY_VAULT_START_DATE)? {
            Some(v) if !v.trim().is_empty() => Ok(Some(v)),
            _ => Ok(None),
        }
    }

    /// Persists the calendar date (`YYYY/MM/DD`) on which this vault was originally started.
    pub fn set_vault_start_date(conn: &Connection, slash_date: &str) -> Result<(), DomainError> {
        Self::set_setting(conn, KEY_VAULT_START_DATE, slash_date.trim())
    }

    /// Reads the JSON serialized multi folder backup rules stored inside the encrypted vault.
    pub fn get_backup_targets_json(conn: &Connection) -> Result<Option<String>, DomainError> {
        match Self::get_setting(conn, KEY_BACKUP_TARGETS_JSON)? {
            Some(v) if !v.trim().is_empty() => Ok(Some(v)),
            _ => Ok(None),
        }
    }

    /// Persists the JSON serialized multi folder backup rules inside the encrypted vault.
    pub fn set_backup_targets_json(conn: &Connection, json: &str) -> Result<(), DomainError> {
        if json.trim().is_empty() {
            Self::delete_setting(conn, KEY_BACKUP_TARGETS_JSON)
        } else {
            Self::set_setting(conn, KEY_BACKUP_TARGETS_JSON, json)
        }
    }

    /// Returns whether the optional debt tracking module is enabled (defaults to `false`).
    pub fn get_debt_module_enabled(conn: &Connection) -> Result<bool, DomainError> {
        Self::get_bool_setting(conn, KEY_DEBT_MODULE_ENABLED, false)
    }

    /// Persists whether the debt tracking module is enabled.
    pub fn set_debt_module_enabled(conn: &Connection, enabled: bool) -> Result<(), DomainError> {
        Self::set_bool_setting(conn, KEY_DEBT_MODULE_ENABLED, enabled)
    }

    /// Returns whether the debt onboarding prompt was dismissed (defaults to `false`).
    pub fn get_debt_prompt_dismissed(conn: &Connection) -> Result<bool, DomainError> {
        Self::get_bool_setting(conn, KEY_DEBT_PROMPT_DISMISSED, false)
    }

    /// Persists whether the debt onboarding prompt was dismissed.
    pub fn set_debt_prompt_dismissed(
        conn: &Connection,
        dismissed: bool,
    ) -> Result<(), DomainError> {
        Self::set_bool_setting(conn, KEY_DEBT_PROMPT_DISMISSED, dismissed)
    }

    /// Reads the preferred local backup folder path if configured.
    pub fn get_backup_folder(conn: &Connection) -> Result<Option<String>, DomainError> {
        match Self::get_setting(conn, KEY_BACKUP_FOLDER)? {
            Some(v) if !v.trim().is_empty() => Ok(Some(v)),
            _ => Ok(None),
        }
    }

    /// Persists or clears the preferred local backup folder path.
    pub fn set_backup_folder(
        conn: &Connection,
        folder: Option<&str>,
    ) -> Result<(), DomainError> {
        match folder.map(str::trim).filter(|s| !s.is_empty()) {
            Some(path) => Self::set_setting(conn, KEY_BACKUP_FOLDER, path),
            None => Self::delete_setting(conn, KEY_BACKUP_FOLDER),
        }
    }

    /// Returns whether privacy blur on window unfocus is enabled (defaults to `true`).
    pub fn get_privacy_blur_on_unfocus(conn: &Connection) -> Result<bool, DomainError> {
        Self::get_bool_setting(conn, KEY_PRIVACY_BLUR_ON_UNFOCUS, true)
    }

    /// Persists whether privacy blur on window unfocus is enabled.
    pub fn set_privacy_blur_on_unfocus(conn: &Connection, enabled: bool) -> Result<(), DomainError> {
        Self::set_bool_setting(conn, KEY_PRIVACY_BLUR_ON_UNFOCUS, enabled)
    }

    /// Reads the vault opening balance in integer cents (defaults to `0`).
    pub fn get_opening_balance_cents(conn: &Connection) -> Result<i64, DomainError> {
        match Self::get_setting(conn, KEY_OPENING_BALANCE_CENTS)? {
            Some(raw) => raw.trim().parse::<i64>().map_err(|_| {
                DomainError::StorageFailure("Stored opening balance is invalid.".to_string())
            }),
            None => Ok(0),
        }
    }

    /// Stores the vault opening balance in integer cents.
    pub fn set_opening_balance_cents(conn: &Connection, cents: i64) -> Result<(), DomainError> {
        Self::set_setting(conn, KEY_OPENING_BALANCE_CENTS, &cents.to_string())
    }

    /// Loads the configured `SalarySchedule` (`id = 1`) if present.
    pub fn get_salary_schedule(conn: &Connection) -> Result<Option<SalarySchedule>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT base_net_salary_cents, currency_code, payday_day, updated_at
                 FROM salary_schedule WHERE id = 1;",
            )
            .map_err(map_sqlite_error)?;

        stmt.query_row([], |row| {
            let payday_raw: i64 = row.get(2)?;
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                payday_raw,
                row.get::<_, String>(3)?,
            ))
        })
        .optional()
        .map_err(map_sqlite_error)?
        .map(
            |(base_net_salary_cents, currency_code, payday_raw, updated_at)| {
                let payday_day = u8::try_from(payday_raw)
                    .map_err(|_| DomainError::InvalidPaydayDay)
                    .and_then(|d| PaydayAnchor::new(d).map(|a| a.day_of_month))?;
                Ok(SalarySchedule {
                    base_net_salary_cents,
                    currency_code,
                    payday_day,
                    updated_at,
                })
            },
        )
        .transpose()
    }

    /// Inserts or updates the singleton `SalarySchedule` (`id = 1`).
    pub fn upsert_salary_schedule(
        conn: &Connection,
        schedule: &SalarySchedule,
    ) -> Result<(), DomainError> {
        if schedule.base_net_salary_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }
        PaydayAnchor::new(schedule.payday_day)?;

        let currency = schedule.currency_code.trim();
        if currency.is_empty() || currency.chars().count() > 8 {
            return Err(DomainError::InvalidTitle);
        }

        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO salary_schedule (id, base_net_salary_cents, currency_code, payday_day, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                     base_net_salary_cents = excluded.base_net_salary_cents,
                     currency_code = excluded.currency_code,
                     payday_day = excluded.payday_day,
                     updated_at = excluded.updated_at;",
            )
            .map_err(map_sqlite_error)?;

        stmt.execute(params![
            schedule.base_net_salary_cents,
            currency,
            i64::from(schedule.payday_day),
            schedule.updated_at,
        ])
        .map_err(map_sqlite_error)?;

        Ok(())
    }

    /// Returns the net salary effective in `cycle_index` from `salary_history`
    /// (latest entry at or before the cycle), or `None` when no history exists yet.
    pub fn salary_for_cycle(conn: &Connection, cycle_index: i32) -> Result<Option<i64>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT base_net_salary_cents FROM salary_history
                 WHERE effective_cycle_index <= ?1
                 ORDER BY effective_cycle_index DESC LIMIT 1;",
            )
            .map_err(map_sqlite_error)?;
        stmt.query_row([cycle_index], |row| row.get::<_, i64>(0))
            .optional()
            .map_err(map_sqlite_error)
    }

    /// Records `amount_cents` as the net salary from `effective_cycle_index` onward.
    ///
    /// On the first change, `previous_cents` is stored as the salary of all earlier cycles,
    /// so history before the change keeps its old value.
    pub fn record_salary_from_cycle(
        conn: &Connection,
        effective_cycle_index: i32,
        amount_cents: i64,
        previous_cents: i64,
    ) -> Result<(), DomainError> {
        if amount_cents < 0 || previous_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }
        let has_history: bool = conn
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM salary_history);")
            .map_err(map_sqlite_error)?
            .query_row([], |row| row.get(0))
            .map_err(map_sqlite_error)?;
        let mut upsert = conn
            .prepare_cached(
                "INSERT INTO salary_history (effective_cycle_index, base_net_salary_cents)
                 VALUES (?1, ?2)
                 ON CONFLICT(effective_cycle_index) DO UPDATE SET
                     base_net_salary_cents = excluded.base_net_salary_cents;",
            )
            .map_err(map_sqlite_error)?;
        if !has_history {
            upsert
                .execute(params![i32::MIN, previous_cents])
                .map_err(map_sqlite_error)?;
        }
        upsert
            .execute(params![effective_cycle_index, amount_cents])
            .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Records `amount_cents` from `effective_cycle_index` onward while guaranteeing `0` salary before `start_cycle_index`.
    pub fn record_salary_from_cycle_bounded(
        conn: &Connection,
        effective_cycle_index: i32,
        amount_cents: i64,
        previous_cents: i64,
        start_cycle_index: i32,
    ) -> Result<(), DomainError> {
        if amount_cents < 0 || previous_cents < 0 {
            return Err(DomainError::InvalidAmount);
        }
        let clamped_effective = effective_cycle_index.max(start_cycle_index);
        let has_history: bool = conn
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM salary_history);")
            .map_err(map_sqlite_error)?
            .query_row([], |row| row.get(0))
            .map_err(map_sqlite_error)?;
        let mut upsert = conn
            .prepare_cached(
                "INSERT INTO salary_history (effective_cycle_index, base_net_salary_cents)
                 VALUES (?1, ?2)
                 ON CONFLICT(effective_cycle_index) DO UPDATE SET
                     base_net_salary_cents = excluded.base_net_salary_cents;",
            )
            .map_err(map_sqlite_error)?;
        if !has_history {
            upsert
                .execute(params![i32::MIN, 0i64])
                .map_err(map_sqlite_error)?;
            if clamped_effective > start_cycle_index {
                upsert
                    .execute(params![start_cycle_index, previous_cents])
                    .map_err(map_sqlite_error)?;
            }
        }
        upsert
            .execute(params![clamped_effective, amount_cents])
            .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Returns the version of the rollover arithmetic that produced the stored checkpoints.
    pub fn get_rollover_engine_version(conn: &Connection) -> Result<Option<String>, DomainError> {
        Self::get_setting(conn, KEY_ROLLOVER_ENGINE_VERSION)
    }

    /// Stores the version of the rollover arithmetic that produced the stored checkpoints.
    pub fn set_rollover_engine_version(conn: &Connection, version: &str) -> Result<(), DomainError> {
        Self::set_setting(conn, KEY_ROLLOVER_ENGINE_VERSION, version)
    }

    /// Moves all cycle bound history (salary, subscriptions, debts and their payments) by
    /// `delta` cycles. Single expenses are excluded because they follow their calendar date.
    pub fn shift_cycle_indices(conn: &Connection, delta: i32) -> Result<(), DomainError> {
        if delta == 0 {
            return Ok(());
        }
        // Alle Namen sind Konstanten, es fließt keine Nutzereingabe in das SQL.
        const COLUMNS: [(&str, &str); 7] = [
            ("salary_history", "effective_cycle_index"),
            ("subscriptions", "created_cycle_index"),
            ("subscriptions", "ended_cycle_index"),
            ("subscription_revisions", "effective_cycle_index"),
            ("subscription_cycle_payments", "cycle_index"),
            ("debt_obligations", "created_cycle_index"),
            ("debt_cycle_payments", "cycle_index"),
        ];
        with_savepoint(conn, "shift_cycle_indices", |c| {
            for (table, column) in COLUMNS {
                // Zwei Schritte, weil SQLite Primärschlüssel zeilenweise prüft und benachbarte
                // Zyklen sonst kollidieren. Der Startwert i32::MIN in salary_history bleibt stehen.
                c.execute(
                    &format!(
                        "UPDATE {table} SET {column} = {column} + ?1 WHERE {column} > ?2;"
                    ),
                    params![CYCLE_SHIFT_PARKING, i64::from(i32::MIN)],
                )
                .map_err(map_sqlite_error)?;
                c.execute(
                    &format!(
                        "UPDATE {table} SET {column} = {column} - ?1 + ?2 WHERE {column} > ?3;"
                    ),
                    params![CYCLE_SHIFT_PARKING, i64::from(delta), i64::from(i32::MIN)],
                )
                .map_err(map_sqlite_error)?;
            }
            Ok(())
        })
    }

    fn get_bool_setting(
        conn: &Connection,
        key: &str,
        default: bool,
    ) -> Result<bool, DomainError> {
        match Self::get_setting(conn, key)? {
            Some(val) => match val.trim() {
                "true" | "1" => Ok(true),
                "false" | "0" => Ok(false),
                _ => Err(DomainError::StorageFailure(format!(
                    "Invalid boolean value stored for setting {key}."
                ))),
            },
            None => Ok(default),
        }
    }

    fn set_bool_setting(conn: &Connection, key: &str, value: bool) -> Result<(), DomainError> {
        Self::set_setting(conn, key, if value { "true" } else { "false" })
    }
}
