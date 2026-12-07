// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::collections::BTreeMap;

use fit_domain::{DomainError, PeriodSnapshot};
use rusqlite::Connection;

use crate::repositories::CheckpointRepository;

/// In memory ordered cache of computed `PeriodSnapshot` checkpoints backed by `cycle_checkpoints`.
#[derive(Debug, Default, Clone)]
pub struct CheckpointCache {
    snapshots: BTreeMap<i32, PeriodSnapshot>,
}

impl CheckpointCache {
    /// Creates an empty checkpoint cache.
    pub fn new() -> Self {
        Self {
            snapshots: BTreeMap::new(),
        }
    }

    /// Loads all persisted cycle checkpoints from SQLCipher into the ordered `BTreeMap`.
    pub fn load_from_db(conn: &Connection) -> Result<Self, DomainError> {
        let rows = CheckpointRepository::load_all(conn)?;
        let mut snapshots = BTreeMap::new();
        for snap in rows {
            snapshots.insert(snap.cycle_index, snap);
        }
        Ok(Self { snapshots })
    }

    /// Returns a cached snapshot for `cycle_index` in `O(log n)` time without touching disk.
    pub fn get(&self, cycle_index: i32) -> Option<&PeriodSnapshot> {
        self.snapshots.get(&cycle_index)
    }

    /// Persists `snapshot` to SQLCipher and inserts or updates it in the in memory cache.
    pub fn upsert(
        &mut self,
        conn: &Connection,
        snapshot: PeriodSnapshot,
    ) -> Result<(), DomainError> {
        CheckpointRepository::upsert(conn, &snapshot)?;
        self.snapshots.insert(snapshot.cycle_index, snapshot);
        Ok(())
    }

    /// Invalidates `cycle_index` and all subsequent cycles in `O(log n)` memory + one SQL delete.
    pub fn invalidate_from(
        &mut self,
        conn: &Connection,
        cycle_index: i32,
    ) -> Result<(), DomainError> {
        CheckpointRepository::delete_from(conn, cycle_index)?;
        let _discarded = self.snapshots.split_off(&cycle_index);
        Ok(())
    }

    /// Clears all checkpoints from both memory and the database.
    pub fn clear(&mut self, conn: &Connection) -> Result<(), DomainError> {
        CheckpointRepository::clear_all(conn)?;
        self.snapshots.clear();
        Ok(())
    }

    /// Returns the number of cached cycle checkpoints.
    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    /// Returns `true` when no cycle checkpoints are cached.
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }
}
