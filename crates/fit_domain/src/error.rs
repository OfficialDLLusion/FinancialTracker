// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use serde::{Deserialize, Serialize};

/// Domain and application error variants with strictly zero hyphen English messages.
#[derive(Debug, thiserror::Error, Serialize, Deserialize, specta::Type, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("Invalid PIN entered. Please verify your vault credentials and try again.")]
    InvalidPin,

    #[error("The local vault is locked. Unlock the vault to continue.")]
    VaultLocked,

    #[error("A local vault is already initialized at this location.")]
    VaultAlreadyInitialized,

    #[error("No local vault has been initialized yet.")]
    VaultNotInitialized,

    #[error("Payday anchor must be between day 1 and day 31 of the month.")]
    InvalidPaydayDay,

    #[error("Enter a valid non negative monetary amount with up to two decimal places.")]
    InvalidAmount,

    #[error("Enter a valid non empty title.")]
    InvalidTitle,

    #[error("Enter a valid calendar date.")]
    InvalidDate,

    #[error("Enter a valid currency code with up to 8 letters.")]
    InvalidCurrency,

    #[error("Billing cycle is outside the supported range.")]
    CycleOutOfRange,

    #[error("Too many failed attempts. Wait a few seconds and try again.")]
    TooManyAttempts,

    #[error("Invalid IBAN: {0}")]
    InvalidIban(String),

    #[error("Requested record was not found: {0}")]
    EntityNotFound(String),

    #[error("Category is currently assigned to existing records: {0}")]
    CategoryInUse(String),

    #[error("Local encrypted storage error: {0}")]
    StorageFailure(String),

    #[error("Local cryptographic error: {0}")]
    CryptoFailure(String),

    #[error("Local export error: {0}")]
    ExportFailure(String),

    #[error("Local Windows security error: {0}")]
    OsSecurityFailure(String),
}
