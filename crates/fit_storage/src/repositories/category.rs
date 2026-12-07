// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use fit_domain::{
    default_categories, validate_title, Category, CategoryScope, DomainError, LexoRank,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error_ext::{map_sqlite_error, with_savepoint};

/// Repository managing categories across Subscriptions, SingleExpenses, and Debts.
pub struct CategoryRepository;

impl CategoryRepository {
    /// Lists all categories sorted by scope and `sort_rank`.
    pub fn list_all(conn: &Connection) -> Result<Vec<Category>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, title, color_token, scope, sort_rank
                 FROM categories
                 ORDER BY scope ASC, sort_rank ASC, id ASC;",
            )
            .map_err(map_sqlite_error)?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(map_sqlite_error)?;

        let mut out = Vec::new();
        for row in rows {
            let (id, title, color_token, scope_raw, sort_rank) = row.map_err(map_sqlite_error)?;
            out.push(Category {
                id,
                title,
                color_token,
                scope: CategoryScope::from_str(&scope_raw)?,
                sort_rank: LexoRank(sort_rank),
            });
        }
        Ok(out)
    }

    /// Lists categories belonging to a single `CategoryScope` ordered by `sort_rank`.
    pub fn list_by_scope(
        conn: &Connection,
        scope: CategoryScope,
    ) -> Result<Vec<Category>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, title, color_token, scope, sort_rank
                 FROM categories
                 WHERE scope = ?1
                 ORDER BY sort_rank ASC, id ASC;",
            )
            .map_err(map_sqlite_error)?;

        let rows = stmt
            .query_map([scope.as_str()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(map_sqlite_error)?;

        let mut out = Vec::new();
        for row in rows {
            let (id, title, color_token, scope_raw, sort_rank) = row.map_err(map_sqlite_error)?;
            out.push(Category {
                id,
                title,
                color_token,
                scope: CategoryScope::from_str(&scope_raw)?,
                sort_rank: LexoRank(sort_rank),
            });
        }
        Ok(out)
    }

    /// Fetches a category by ID.
    pub fn get(conn: &Connection, id: &str) -> Result<Option<Category>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, title, color_token, scope, sort_rank
                 FROM categories WHERE id = ?1;",
            )
            .map_err(map_sqlite_error)?;

        let row = stmt
            .query_row([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .optional()
            .map_err(map_sqlite_error)?;

        row.map(|(id, title, color_token, scope_raw, sort_rank)| {
            Ok(Category {
                id,
                title,
                color_token,
                scope: CategoryScope::from_str(&scope_raw)?,
                sort_rank: LexoRank(sort_rank),
            })
        })
        .transpose()
    }

    /// Seeds default categories when the `categories` table is currently empty.
    pub fn seed_defaults_if_empty(conn: &Connection) -> Result<(), DomainError> {
        let mut count_stmt = conn
            .prepare_cached("SELECT count(*) FROM categories;")
            .map_err(map_sqlite_error)?;
        let count: i64 = count_stmt
            .query_row([], |row| row.get(0))
            .map_err(map_sqlite_error)?;
        drop(count_stmt);

        if count > 0 {
            return Ok(());
        }

        with_savepoint(conn, "seed_default_categories", |c| {
            for cat in default_categories() {
                Self::upsert(c, &cat)?;
            }
            Ok(())
        })
    }

    /// Inserts or updates a category.
    pub fn upsert(conn: &Connection, category: &Category) -> Result<(), DomainError> {
        let clean_title = validate_title(&category.title)?;
        let mut stmt = conn
            .prepare_cached(
                "INSERT INTO categories (id, title, color_token, scope, sort_rank)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                     title = excluded.title,
                     color_token = excluded.color_token,
                     scope = excluded.scope,
                     sort_rank = excluded.sort_rank;",
            )
            .map_err(map_sqlite_error)?;

        stmt.execute(params![
            category.id,
            clean_title,
            category.color_token,
            category.scope.as_str(),
            category.sort_rank.0,
        ])
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Renames an existing category inline.
    pub fn rename(conn: &Connection, id: &str, new_title: &str) -> Result<(), DomainError> {
        let clean_title = validate_title(new_title)?;
        let mut stmt = conn
            .prepare_cached("UPDATE categories SET title = ?1 WHERE id = ?2;")
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![clean_title, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Category {id}")));
        }
        Ok(())
    }

    /// Updates a category's `LexoRank`.
    pub fn update_rank(
        conn: &Connection,
        id: &str,
        new_rank: &LexoRank,
    ) -> Result<(), DomainError> {
        let mut stmt = conn
            .prepare_cached("UPDATE categories SET sort_rank = ?1 WHERE id = ?2;")
            .map_err(map_sqlite_error)?;
        let updated = stmt
            .execute(params![new_rank.0, id])
            .map_err(map_sqlite_error)?;
        if updated == 0 {
            return Err(DomainError::EntityNotFound(format!("Category {id}")));
        }
        Ok(())
    }

    /// Counts how many subscriptions, single expenses, and debt obligations reference `id`.
    pub fn count_items(conn: &Connection, id: &str) -> Result<i64, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT
                    (SELECT count(*) FROM subscriptions WHERE category_id = ?1) +
                    (SELECT count(*) FROM one_time_expenses WHERE category_id = ?1) +
                    (SELECT count(*) FROM debt_obligations WHERE category_id = ?1);",
            )
            .map_err(map_sqlite_error)?;
        stmt.query_row([id], |row| row.get(0))
            .map_err(map_sqlite_error)
    }

    /// Returns a map of category ID to total linked records across all cycles.
    pub fn count_all_by_category(
        conn: &Connection,
    ) -> Result<std::collections::HashMap<String, u32>, DomainError> {
        let mut stmt = conn
            .prepare_cached(
                "SELECT c.id,
                        (SELECT count(*) FROM subscriptions s WHERE s.category_id = c.id) +
                        (SELECT count(*) FROM one_time_expenses e WHERE e.category_id = c.id) +
                        (SELECT count(*) FROM debt_obligations d WHERE d.category_id = c.id) AS total_cnt
                 FROM categories c;",
            )
            .map_err(map_sqlite_error)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))
            .map_err(map_sqlite_error)?;
        let mut map = std::collections::HashMap::new();
        for r in rows {
            let (id, cnt) = r.map_err(map_sqlite_error)?;
            map.insert(id, cnt.max(0) as u32);
        }
        Ok(map)
    }

    /// Deletes an unused category, returning `CategoryInUse` if items still reference it.
    pub fn delete(conn: &Connection, id: &str) -> Result<(), DomainError> {
        let item_count = Self::count_items(conn, id)?;
        if item_count > 0 {
            return Err(DomainError::CategoryInUse(format!(
                "{item_count} linked records remain assigned"
            )));
        }

        let mut stmt = conn
            .prepare_cached("DELETE FROM categories WHERE id = ?1;")
            .map_err(map_sqlite_error)?;
        let deleted = stmt.execute([id]).map_err(map_sqlite_error)?;
        if deleted == 0 {
            return Err(DomainError::EntityNotFound(format!("Category {id}")));
        }
        Ok(())
    }

    /// Atomically reassigns all records from `id` to `target_category_id` and deletes `id`.
    pub fn reassign_and_delete(
        conn: &Connection,
        id: &str,
        target_category_id: &str,
    ) -> Result<(), DomainError> {
        if id == target_category_id {
            return Err(DomainError::CategoryInUse(
                "Choose a different target category for reassignment.".to_string(),
            ));
        }

        let source = Self::get(conn, id)?
            .ok_or_else(|| DomainError::EntityNotFound(format!("Category {id}")))?;
        let target = Self::get(conn, target_category_id)?
            .ok_or_else(|| DomainError::EntityNotFound(format!("Category {target_category_id}")))?;

        if source.scope != target.scope {
            return Err(DomainError::CategoryInUse(
                "Target category must belong to the same section.".to_string(),
            ));
        }

        with_savepoint(conn, "reassign_and_delete_category", |c| {
            let mut s1 = c
                .prepare_cached(
                    "UPDATE subscriptions SET category_id = ?1 WHERE category_id = ?2;",
                )
                .map_err(map_sqlite_error)?;
            s1.execute(params![target_category_id, id])
                .map_err(map_sqlite_error)?;

            let mut s2 = c
                .prepare_cached(
                    "UPDATE one_time_expenses SET category_id = ?1 WHERE category_id = ?2;",
                )
                .map_err(map_sqlite_error)?;
            s2.execute(params![target_category_id, id])
                .map_err(map_sqlite_error)?;

            let mut s3 = c
                .prepare_cached(
                    "UPDATE debt_obligations SET category_id = ?1 WHERE category_id = ?2;",
                )
                .map_err(map_sqlite_error)?;
            s3.execute(params![target_category_id, id])
                .map_err(map_sqlite_error)?;

            let mut del = c
                .prepare_cached("DELETE FROM categories WHERE id = ?1;")
                .map_err(map_sqlite_error)?;
            del.execute([id]).map_err(map_sqlite_error)?;
            Ok(())
        })
    }
}
