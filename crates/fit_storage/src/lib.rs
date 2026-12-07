// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Encrypted local SQLCipher persistence layer for FiT.

pub mod checkpoint_cache;
pub mod connection;
mod error_ext;
pub mod migrations;
pub mod repositories;

pub use checkpoint_cache::CheckpointCache;
pub use connection::EncryptedDatabase;
pub use error_ext::with_savepoint;
pub use migrations::migrations;
pub use repositories::{
    CategoryRepository, CheckpointRepository, ContractRepository, DebtRepository,
    ExpenseRepository, LedgerRepository, StoredContract, SubscriptionRepository, SubscriptionTerms,
};
