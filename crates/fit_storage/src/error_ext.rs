// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use fit_domain::{sanitize_ui_copy, DomainError};
use rusqlite::{Connection, ErrorCode};

/// Converts a `rusqlite::Error` into a `DomainError` with strictly zero hyphen English text.
pub(crate) fn map_sqlite_error(err: rusqlite::Error) -> DomainError {
    if let rusqlite::Error::SqliteFailure(ffi_err, _) = &err {
        if ffi_err.code == ErrorCode::NotADatabase {
            return DomainError::InvalidPin;
        }
    }
    let clean = sanitize_ui_copy(&err.to_string());
    DomainError::StorageFailure(clean)
}

/// Converts a `rusqlite_migration::Error` into a `DomainError` with strictly zero hyphen English text.
pub(crate) fn map_migration_error(err: rusqlite_migration::Error) -> DomainError {
    let clean = sanitize_ui_copy(&err.to_string());
    DomainError::StorageFailure(clean)
}

/// Runs `f` inside an atomic SQLite `SAVEPOINT`, rolling back on any error.
pub fn with_savepoint<T, F>(conn: &Connection, name: &'static str, f: F) -> Result<T, DomainError>
where
    F: FnOnce(&Connection) -> Result<T, DomainError>,
{
    conn.execute_batch(&format!("SAVEPOINT {name};"))
        .map_err(map_sqlite_error)?;

    match f(conn) {
        Ok(val) => {
            conn.execute_batch(&format!("RELEASE SAVEPOINT {name};"))
                .map_err(map_sqlite_error)?;
            Ok(val)
        }
        Err(err) => {
            let _ = conn.execute_batch(&format!(
                "ROLLBACK TO SAVEPOINT {name}; RELEASE SAVEPOINT {name};"
            ));
            Err(err)
        }
    }
}
