// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::fs;
use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use chrono::NaiveDate;
use fit_domain::entities::{
    BillingCadence, CategoryScope, OneTimeExpense, PaymentStatus, SalarySchedule, Subscription,
};
use fit_domain::error::DomainError;
use fit_domain::lexorank::LexoRank;
use fit_domain::money::format_date_csv;
use fit_domain::payday::{BillingCycle, PaydayAnchor};
use fit_storage::{
    CategoryRepository, EncryptedDatabase, ExpenseRepository, LedgerRepository,
    SubscriptionRepository,
};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

pub const MANIFEST_FILE_NAME: &str = "vault_manifest.json";
pub const PRIMARY_DB_FILE_NAME: &str = "vault.db";
pub const SECONDARY_DB_FILE_NAME: &str = "vault_ext.db";
pub const MANIFEST_MIRROR_FILE_NAME: &str = "vault_manifest.mirror.json";

const MANIFEST_VERSION: u32 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
pub const DEK_LEN: usize = 32;
/// Minimum length of a backup password. Backups are protected by Argon2id only (no DPAPI),
/// so they must withstand offline guessing.
pub const MIN_BACKUP_PASSWORD_LEN: usize = 10;

const ARGON2_M_COST_KIB: u32 = 65_536;
const ARGON2_T_COST: u32 = 3;
const ARGON2_P_COST: u32 = 1;

/// Minimum length of a newly chosen PIN. Existing shorter PINs keep working.
pub const MIN_PIN_LEN: usize = 6;

/// Magic header of portable password backups.
pub const PORTABLE_BACKUP_MAGIC: &[u8; 8] = b"FITBKP05";
// Portable Backups haben keinen DPAPI-Schutz und müssen Offline-Raten standhalten.
const BACKUP_M_COST_KIB: u32 = 131_072;
const BACKUP_T_COST: u32 = 4;
const BACKUP_P_COST: u32 = 1;

/// Operating vault mode kept strictly in volatile backend session memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultMode {
    Primary,
    Secondary,
}

/// Port implemented by `fit_shell` using Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`).
pub trait DpapiKeyPort: Send + Sync {
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>, DomainError>;
    fn unprotect(&self, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, DomainError>;
}

/// Encrypted key slot in `vault_manifest.json`.
///
/// Primary and secondary slots share identical JSON schema and byte lengths so
/// disk inspection cannot determine whether a secondary profile PIN is configured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySlot {
    pub salt_b64: String,
    pub nonce_b64: String,
    pub wrapped_dek_b64: String,
}

/// On disk manifest stored at `<vault_dir>/vault_manifest.json`.
///
/// Deliberately omits any plaintext `secondary_configured` flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultManifest {
    pub version: u32,
    pub primary_slot: KeySlot,
    pub secondary_slot: KeySlot,
}

impl VaultManifest {
    /// Creates a new manifest with a fresh Primary DEK sealed under `primary_pin` + DPAPI
    /// and a cryptographically random `secondary_slot` of identical decoded byte lengths.
    pub fn create_primary(
        primary_pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<(Self, Zeroizing<String>), DomainError> {
        validate_pin_format(primary_pin)?;
        let mut raw_dek = Zeroizing::new([0u8; DEK_LEN]);
        OsRng.fill_bytes(raw_dek.as_mut());

        let primary_slot = seal_key_slot(primary_pin, &raw_dek, dpapi)?;
        let secondary_slot = sealed_decoy_slot(dpapi)?;
        let dek_hex = dek_bytes_to_hex(&raw_dek);

        let manifest = Self {
            version: MANIFEST_VERSION,
            primary_slot,
            secondary_slot,
        };
        Ok((manifest, dek_hex))
    }

    /// Creates a manifest that seals an existing DEK (for example from a restored backup)
    /// under `primary_pin` + DPAPI, with a fresh random `secondary_slot`.
    pub fn create_with_dek(
        primary_pin: &str,
        raw_dek: &[u8; DEK_LEN],
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<Self, DomainError> {
        validate_pin_format(primary_pin)?;
        let primary_slot = seal_key_slot(primary_pin, raw_dek, dpapi)?;
        let secondary_slot = sealed_decoy_slot(dpapi)?;
        Ok(Self {
            version: MANIFEST_VERSION,
            primary_slot,
            secondary_slot,
        })
    }

    /// Returns `true` if a manifest (or its mirror copy) exists in `vault_dir`.
    pub fn exists(vault_dir: &Path) -> bool {
        vault_dir.join(MANIFEST_FILE_NAME).exists()
            || vault_dir.join(MANIFEST_MIRROR_FILE_NAME).exists()
    }

    /// Loads `vault_manifest.json` from `vault_dir`, falling back to the mirror copy when the
    /// main file is missing or unreadable (for example after disk corruption).
    pub fn load(vault_dir: &Path) -> Result<Self, DomainError> {
        let main = vault_dir.join(MANIFEST_FILE_NAME);
        let mirror = vault_dir.join(MANIFEST_MIRROR_FILE_NAME);
        if !main.exists() && !mirror.exists() {
            return Err(DomainError::VaultNotInitialized);
        }
        match Self::load_file(&main) {
            Ok(manifest) => Ok(manifest),
            Err(main_err) => match Self::load_file(&mirror) {
                Ok(manifest) => Ok(manifest),
                Err(_) => Err(main_err),
            },
        }
    }

    fn load_file(path: &Path) -> Result<Self, DomainError> {
        let raw = fs::read_to_string(path)
            .map_err(|e| DomainError::StorageFailure(format!("Cannot read vault manifest: {e}")))?;
        let manifest: Self = serde_json::from_str(&raw).map_err(|e| {
            DomainError::CryptoFailure(format!("Invalid vault manifest format: {e}"))
        })?;
        if manifest.version != MANIFEST_VERSION {
            return Err(DomainError::CryptoFailure(
                "Unsupported vault manifest version.".into(),
            ));
        }
        Ok(manifest)
    }

    /// Atomically persists `vault_manifest.json` inside `vault_dir`.
    ///
    /// The new content is written to a temporary file and flushed to disk (`sync_all`)
    /// before it atomically replaces the old manifest (`MoveFileEx` with replace on Windows),
    /// so a crash at any point leaves either the old or the new manifest, never none.
    /// A mirror copy is refreshed the same way afterwards.
    pub fn save(&self, vault_dir: &Path) -> Result<(), DomainError> {
        fs::create_dir_all(vault_dir).map_err(|e| {
            DomainError::StorageFailure(format!("Cannot create vault directory: {e}"))
        })?;
        let json = serde_json::to_string_pretty(self).map_err(|e| {
            DomainError::CryptoFailure(format!("Cannot serialize vault manifest: {e}"))
        })?;
        write_file_atomically(&vault_dir.join(MANIFEST_FILE_NAME), json.as_bytes())?;
        write_file_atomically(&vault_dir.join(MANIFEST_MIRROR_FILE_NAME), json.as_bytes())?;
        Ok(())
    }

    /// Re seals the Primary DEK under `new_pin` after verifying `old_pin`.
    ///
    /// Rejects a `new_pin` that already opens the Secondary slot, which would otherwise
    /// make the Secondary profile unreachable.
    pub fn change_primary_pin(
        &mut self,
        old_pin: &str,
        new_pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<(), DomainError> {
        validate_pin_format(new_pin)?;
        let dek = try_unseal_slot_raw(&self.primary_slot, old_pin, dpapi, true)?;
        if try_unseal_slot_raw(&self.secondary_slot, new_pin, dpapi, false).is_ok() {
            return Err(DomainError::CryptoFailure(
                "The new PIN must differ from every other PIN of this vault.".into(),
            ));
        }
        self.primary_slot = seal_key_slot(new_pin, &dek, dpapi)?;
        Ok(())
    }

    /// Re seals the Secondary DEK, so changing the PIN works the same in both profiles.
    pub fn change_secondary_pin(
        &mut self,
        old_pin: &str,
        new_pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<(), DomainError> {
        validate_pin_format(new_pin)?;
        let dek = try_unseal_slot_raw(&self.secondary_slot, old_pin, dpapi, false)?;
        if try_unseal_slot_raw(&self.primary_slot, new_pin, dpapi, false).is_ok() {
            return Err(DomainError::CryptoFailure(
                "The new PIN must differ from every other PIN of this vault.".into(),
            ));
        }
        self.secondary_slot = seal_key_slot(new_pin, &dek, dpapi)?;
        Ok(())
    }

    /// Replaces the raw random Secondary slot of older vaults with a sealed decoy.
    ///
    /// A real slot is a DPAPI blob with a recognisable header, random bytes are not, so the old
    /// decoys revealed that no Secondary profile exists. Returns `true` when something changed.
    pub fn upgrade_decoy_slot(&mut self, dpapi: &dyn DpapiKeyPort) -> Result<bool, DomainError> {
        let is_real_blob = B64
            .decode(&self.secondary_slot.wrapped_dek_b64)
            .ok()
            .is_some_and(|wrapped| dpapi.unprotect(&wrapped).is_ok());
        if is_real_blob {
            return Ok(false);
        }
        // Nur ersetzen, wenn DPAPI für den Haupt-Slot nachweislich funktioniert. Sonst könnte
        // ein vorübergehender DPAPI-Fehler ein echtes Zweitprofil zerstören.
        let primary_ok = B64
            .decode(&self.primary_slot.wrapped_dek_b64)
            .ok()
            .is_some_and(|wrapped| dpapi.unprotect(&wrapped).is_ok());
        if !primary_ok {
            return Ok(false);
        }
        self.secondary_slot = sealed_decoy_slot(dpapi)?;
        Ok(true)
    }

    /// Attempts to unlock either the Primary slot or the Secondary slot using `pin`.
    pub fn unlock(
        &self,
        pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<(VaultMode, Zeroizing<String>), DomainError> {
        if pin.is_empty() {
            return Err(DomainError::InvalidPin);
        }

        // Immer beide Slots rechnen: die Entsperrdauer darf nicht verraten, welches Profil passt.
        let primary = try_unseal_slot(&self.primary_slot, pin, dpapi, true);
        let secondary = try_unseal_slot(&self.secondary_slot, pin, dpapi, false);
        match (primary, secondary) {
            (Ok(dek_hex), _) => Ok((VaultMode::Primary, dek_hex)),
            (Err(DomainError::InvalidPin), Ok(dek_hex)) => Ok((VaultMode::Secondary, dek_hex)),
            (Err(other), _) => Err(other),
        }
    }

    /// Verifies `primary_pin` against `primary_slot` and seals a fresh Secondary DEK into `secondary_slot`.
    pub fn set_secondary_pin(
        &mut self,
        primary_pin: &str,
        secondary_pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<Zeroizing<String>, DomainError> {
        validate_pin_format(secondary_pin)?;
        if primary_pin == secondary_pin {
            return Err(DomainError::CryptoFailure(
                "Secondary Profile PIN must differ from the Primary PIN.".into(),
            ));
        }

        // Verify caller actually knows the Primary PIN.
        let _primary_dek = try_unseal_slot(&self.primary_slot, primary_pin, dpapi, true)?;

        let mut secondary_dek = Zeroizing::new([0u8; DEK_LEN]);
        OsRng.fill_bytes(secondary_dek.as_mut());

        self.secondary_slot = seal_key_slot(secondary_pin, &secondary_dek, dpapi)?;
        Ok(dek_bytes_to_hex(&secondary_dek))
    }

    /// Verifies `primary_pin` against `primary_slot` and replaces `secondary_slot` with indistinguishable random bytes.
    pub fn clear_secondary_pin(
        &mut self,
        primary_pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<(), DomainError> {
        let _primary_dek = try_unseal_slot(&self.primary_slot, primary_pin, dpapi, true)?;
        self.secondary_slot = sealed_decoy_slot(dpapi)?;
        Ok(())
    }
}

/// Validates the policy for newly chosen PINs (`>= MIN_PIN_LEN` characters).
pub fn validate_pin_format(pin: &str) -> Result<(), DomainError> {
    if pin.trim().is_empty() || pin.chars().count() < MIN_PIN_LEN {
        return Err(DomainError::InvalidPin);
    }
    Ok(())
}

/// Validates the backup password policy (`>= MIN_BACKUP_PASSWORD_LEN` characters).
pub fn validate_backup_password(password: &str) -> Result<(), DomainError> {
    if password.trim().is_empty() || password.chars().count() < MIN_BACKUP_PASSWORD_LEN {
        return Err(DomainError::CryptoFailure(format!(
            "Backup passwords need at least {MIN_BACKUP_PASSWORD_LEN} characters."
        )));
    }
    Ok(())
}

/// Writes `bytes` to `path` crash safely: temporary file, `sync_all`, atomic rename.
pub fn write_file_atomically(path: &Path, bytes: &[u8]) -> Result<(), DomainError> {
    use std::io::Write as _;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "fit_file".to_string());
    // Zufälliger Name plus create_new: niemand kann die Datei vorab als Link unterschieben.
    let tmp_path =
        path.with_file_name(format!("{file_name}.{}.tmp", Uuid::new_v4().simple()));
    {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .map_err(|e| {
            DomainError::StorageFailure(format!("Cannot write temporary file: {e}"))
        })?;
        file.write_all(bytes).map_err(|e| {
            DomainError::StorageFailure(format!("Cannot write temporary file: {e}"))
        })?;
        file.sync_all().map_err(|e| {
            DomainError::StorageFailure(format!("Cannot flush temporary file: {e}"))
        })?;
    }
    // `fs::rename` replaces an existing destination atomically on NTFS (MOVEFILE_REPLACE_EXISTING).
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        DomainError::StorageFailure(format!("Cannot finalize file: {e}"))
    })?;
    Ok(())
}

/// Converts a 64 character hex DEK back into raw bytes.
pub fn dek_hex_to_bytes(hex: &str) -> Result<Zeroizing<[u8; DEK_LEN]>, DomainError> {
    let trimmed = hex.trim();
    if trimmed.len() != DEK_LEN * 2 || !trimmed.is_ascii() {
        return Err(DomainError::CryptoFailure("Invalid vault key material.".into()));
    }
    let mut out = Zeroizing::new([0u8; DEK_LEN]);
    for (idx, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&trimmed[idx * 2..idx * 2 + 2], 16)
            .map_err(|_| DomainError::CryptoFailure("Invalid vault key material.".into()))?;
    }
    Ok(out)
}

/// Returns a fresh random DEK as hex (used for indistinguishable decoy databases).
pub fn random_dek_hex() -> Zeroizing<String> {
    let mut raw = Zeroizing::new([0u8; DEK_LEN]);
    OsRng.fill_bytes(raw.as_mut());
    dek_bytes_to_hex(&raw)
}

/// Converts raw DEK bytes into the hex form used by SQLCipher.
pub fn dek_to_hex(dek: &[u8; DEK_LEN]) -> Zeroizing<String> {
    dek_bytes_to_hex(dek)
}

/// Derives a 256 bit key using Argon2id (`m = 65536 KiB`, `t = 3`, `p = 1`).
pub fn derive_argon2id_key(pin: &str, salt: &[u8]) -> Result<Zeroizing<[u8; DEK_LEN]>, DomainError> {
    derive_argon2id_key_with(pin, salt, ARGON2_M_COST_KIB, ARGON2_T_COST, ARGON2_P_COST)
}

fn derive_argon2id_key_with(
    pin: &str,
    salt: &[u8],
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
) -> Result<Zeroizing<[u8; DEK_LEN]>, DomainError> {
    let params = Params::new(m_cost, t_cost, p_cost, Some(DEK_LEN))
        .map_err(|e| DomainError::CryptoFailure(format!("Invalid Argon2id parameters: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut out = Zeroizing::new([0u8; DEK_LEN]);
    argon2
        .hash_password_into(pin.as_bytes(), salt, out.as_mut())
        .map_err(|e| DomainError::CryptoFailure(format!("Key derivation failed: {e}")))?;
    Ok(out)
}

/// Builds a portable password backup (`FITBKP05`, no DPAPI, opens on any PC).
///
/// Layout: magic | Argon2id m, t, p (u32 LE each) | salt | nonce | ciphertext. The header is
/// authenticated as AAD, so neither the format nor the key derivation can be downgraded.
/// Callers validate the password policy (`validate_backup_password`) first.
pub fn seal_portable_backup(plaintext: &[u8], password: &str) -> Result<Vec<u8>, DomainError> {
    if password.is_empty() {
        return Err(DomainError::InvalidPin);
    }
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);

    let mut out = Vec::with_capacity(PORTABLE_HEADER_LEN + plaintext.len() + 16);
    out.extend_from_slice(PORTABLE_BACKUP_MAGIC);
    for cost in [BACKUP_M_COST_KIB, BACKUP_T_COST, BACKUP_P_COST] {
        out.extend_from_slice(&cost.to_le_bytes());
    }
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);

    let kek = derive_argon2id_key_with(
        password,
        &salt,
        BACKUP_M_COST_KIB,
        BACKUP_T_COST,
        BACKUP_P_COST,
    )?;
    let ciphertext = ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()))
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &out,
            },
        )
        .map_err(|_| DomainError::CryptoFailure("Backup encryption failed.".into()))?;
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

const PORTABLE_HEADER_LEN: usize = 8 + 12 + SALT_LEN + NONCE_LEN;

/// Opens a `FITBKP05` backup.
pub fn open_portable_backup(
    bytes: &[u8],
    password: &str,
) -> Result<Zeroizing<Vec<u8>>, DomainError> {
    if !bytes.starts_with(PORTABLE_BACKUP_MAGIC) || bytes.len() <= PORTABLE_HEADER_LEN {
        return Err(DomainError::CryptoFailure("Backup content is incomplete.".into()));
    }
    if password.is_empty() {
        return Err(DomainError::InvalidPin);
    }
    let cost = |start: usize| {
        let mut raw = [0u8; 4];
        raw.copy_from_slice(&bytes[start..start + 4]);
        u32::from_le_bytes(raw)
    };
    let (m_cost, t_cost, p_cost) = (cost(8), cost(12), cost(16));
    // Grenzen gegen manipulierte Header: nie schwächer als bisher, nie speicherfressend.
    if !(ARGON2_M_COST_KIB..=262_144).contains(&m_cost)
        || !(ARGON2_T_COST..=10).contains(&t_cost)
        || !(1..=4).contains(&p_cost)
    {
        return Err(DomainError::CryptoFailure("The backup file is damaged.".into()));
    }
    let kek = derive_argon2id_key_with(password, &bytes[20..20 + SALT_LEN], m_cost, t_cost, p_cost)?;
    ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()))
        .decrypt(
            Nonce::from_slice(&bytes[20 + SALT_LEN..PORTABLE_HEADER_LEN]),
            Payload {
                msg: &bytes[PORTABLE_HEADER_LEN..],
                aad: &bytes[..PORTABLE_HEADER_LEN],
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| DomainError::InvalidPin)
}

/// Decrypts a legacy portable payload (`FITBKP01`, `FITBKP02`).
pub fn decrypt_portable_payload(
    salt: &[u8],
    nonce_bytes: &[u8],
    ciphertext: &[u8],
    pin: &str,
) -> Result<Zeroizing<Vec<u8>>, DomainError> {
    if pin.is_empty() || salt.len() != SALT_LEN || nonce_bytes.len() != NONCE_LEN {
        return Err(DomainError::InvalidPin);
    }
    let kek = derive_argon2id_key(pin, salt)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()));
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| DomainError::InvalidPin)?;
    Ok(Zeroizing::new(plaintext))
}

/// Magic header of PIN bound quick backups.
pub const PIN_BACKUP_MAGIC: &[u8; 8] = b"FITBKP04";
/// Obergrenze für den DPAPI-Block im Header, schützt vor absurden Längenangaben.
const MAX_WRAPPED_BACKUP_KEY_LEN: usize = 4096;

/// Seals quick backups (`FITBKP04`) of one unlocked session without keeping the PIN in memory.
///
/// A random backup key is sealed once with Argon2id(PIN) + ChaCha20Poly1305 + DPAPI, like the
/// vault key itself. Opening a backup therefore needs the PIN and the same Windows account.
/// The sealed key is never shared with the manifest, so a backup does not show which profile
/// wrote it.
///
/// Layout: magic | salt | key nonce | wrapped length (u32 LE) | wrapped key | nonce | ciphertext.
/// Everything before the second nonce is authenticated as AAD of the ciphertext.
pub struct BackupSeal {
    key: Zeroizing<[u8; DEK_LEN]>,
    header: Vec<u8>,
}

impl BackupSeal {
    /// Creates a fresh backup key and seals it under `pin`.
    pub fn create(pin: &str, dpapi: &dyn DpapiKeyPort) -> Result<Self, DomainError> {
        let mut key = Zeroizing::new([0u8; DEK_LEN]);
        let mut salt = [0u8; SALT_LEN];
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(key.as_mut());
        OsRng.fill_bytes(&mut salt);
        OsRng.fill_bytes(&mut nonce);

        let mut header = Vec::with_capacity(512);
        header.extend_from_slice(PIN_BACKUP_MAGIC);
        header.extend_from_slice(&salt);
        header.extend_from_slice(&nonce);

        let kek = derive_argon2id_key(pin, &salt)?;
        let sealed = ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()))
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: key.as_slice(),
                    aad: &header,
                },
            )
            .map_err(|_| DomainError::CryptoFailure("Failed to seal the backup key.".into()))?;
        let wrapped = dpapi.protect(&sealed)?;
        if wrapped.len() > MAX_WRAPPED_BACKUP_KEY_LEN {
            return Err(DomainError::CryptoFailure(
                "Wrapped backup key exceeds supported size.".into(),
            ));
        }
        header.extend_from_slice(&(wrapped.len() as u32).to_le_bytes());
        header.extend_from_slice(&wrapped);
        Ok(Self { key, header })
    }

    /// Builds the complete backup file content for `plaintext`.
    pub fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, DomainError> {
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce);
        let ciphertext = ChaCha20Poly1305::new(Key::from_slice(self.key.as_ref()))
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &self.header,
                },
            )
            .map_err(|_| DomainError::CryptoFailure("Backup encryption failed.".into()))?;
        let mut out = Vec::with_capacity(self.header.len() + NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&self.header);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Opens a backup file content with the PIN that was valid when it was written.
    pub fn open(
        bytes: &[u8],
        pin: &str,
        dpapi: &dyn DpapiKeyPort,
    ) -> Result<Zeroizing<Vec<u8>>, DomainError> {
        let incomplete = || DomainError::CryptoFailure("Backup content is incomplete.".into());
        if pin.is_empty() {
            return Err(DomainError::InvalidPin);
        }
        let salt_start = PIN_BACKUP_MAGIC.len();
        let nonce_start = salt_start + SALT_LEN;
        let len_start = nonce_start + NONCE_LEN;
        let wrapped_start = len_start + 4;
        if !bytes.starts_with(PIN_BACKUP_MAGIC) || bytes.len() < wrapped_start {
            return Err(incomplete());
        }
        let mut len_raw = [0u8; 4];
        len_raw.copy_from_slice(&bytes[len_start..wrapped_start]);
        let wrapped_len = u32::from_le_bytes(len_raw) as usize;
        let header_end = wrapped_start + wrapped_len.min(MAX_WRAPPED_BACKUP_KEY_LEN);
        let ct_start = header_end + NONCE_LEN;
        if wrapped_len > MAX_WRAPPED_BACKUP_KEY_LEN || bytes.len() <= ct_start {
            return Err(incomplete());
        }

        let kek = derive_argon2id_key(pin, &bytes[salt_start..nonce_start])?;
        let sealed = dpapi.unprotect(&bytes[wrapped_start..header_end])?;
        let key = Zeroizing::new(
            ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()))
                .decrypt(
                    Nonce::from_slice(&bytes[nonce_start..len_start]),
                    Payload {
                        msg: sealed.as_slice(),
                        aad: &bytes[..len_start],
                    },
                )
                .map_err(|_| DomainError::InvalidPin)?,
        );
        if key.len() != DEK_LEN {
            return Err(incomplete());
        }
        // Ab hier ist die PIN nachweislich richtig, ein Fehler bedeutet eine veränderte Datei.
        ChaCha20Poly1305::new(Key::from_slice(&key))
            .decrypt(
                Nonce::from_slice(&bytes[header_end..ct_start]),
                Payload {
                    msg: &bytes[ct_start..],
                    aad: &bytes[..header_end],
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| DomainError::CryptoFailure("The backup file is damaged.".into()))
    }
}

fn seal_key_slot(
    pin: &str,
    raw_dek: &[u8; DEK_LEN],
    dpapi: &dyn DpapiKeyPort,
) -> Result<KeySlot, DomainError> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce_bytes);

    let kek = derive_argon2id_key(pin, &salt)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()));
    let nonce = Nonce::from_slice(&nonce_bytes);
    let aead_ct = Zeroizing::new(
        cipher
            .encrypt(nonce, raw_dek.as_slice())
            .map_err(|_| DomainError::CryptoFailure("Failed to wrap vault key.".into()))?,
    );

    let dpapi_wrapped = dpapi.protect(&aead_ct)?;

    Ok(KeySlot {
        salt_b64: B64.encode(salt),
        nonce_b64: B64.encode(nonce_bytes),
        wrapped_dek_b64: B64.encode(&dpapi_wrapped),
    })
}

fn try_unseal_slot(
    slot: &KeySlot,
    pin: &str,
    dpapi: &dyn DpapiKeyPort,
    propagate_dpapi_error: bool,
) -> Result<Zeroizing<String>, DomainError> {
    let raw = try_unseal_slot_raw(slot, pin, dpapi, propagate_dpapi_error)?;
    Ok(dek_bytes_to_hex(&raw))
}

fn try_unseal_slot_raw(
    slot: &KeySlot,
    pin: &str,
    dpapi: &dyn DpapiKeyPort,
    propagate_dpapi_error: bool,
) -> Result<Zeroizing<[u8; DEK_LEN]>, DomainError> {
    let salt = B64
        .decode(&slot.salt_b64)
        .map_err(|e| DomainError::CryptoFailure(format!("Malformed key salt: {e}")))?;
    let nonce_bytes = B64
        .decode(&slot.nonce_b64)
        .map_err(|e| DomainError::CryptoFailure(format!("Malformed key nonce: {e}")))?;
    let wrapped_bytes = B64
        .decode(&slot.wrapped_dek_b64)
        .map_err(|e| DomainError::CryptoFailure(format!("Malformed wrapped key: {e}")))?;

    if salt.len() != SALT_LEN || nonce_bytes.len() != NONCE_LEN {
        return Err(DomainError::CryptoFailure("Invalid key slot dimensions.".into()));
    }

    // Derive KEK before DPAPI unprotect to keep timing uniform across slots.
    let kek = derive_argon2id_key(pin, &salt)?;

    let aead_ct = match dpapi.unprotect(&wrapped_bytes) {
        Ok(ct) => ct,
        Err(err) => {
            if propagate_dpapi_error {
                return Err(err);
            }
            return Err(DomainError::InvalidPin);
        }
    };

    let cipher = ChaCha20Poly1305::new(Key::from_slice(kek.as_ref()));
    let nonce = Nonce::from_slice(&nonce_bytes);
    let mut dek_vec = Zeroizing::new(
        cipher
            .decrypt(nonce, aead_ct.as_slice())
            .map_err(|_| DomainError::InvalidPin)?,
    );

    if dek_vec.len() != DEK_LEN {
        dek_vec.zeroize();
        return Err(DomainError::CryptoFailure("Decoded vault key has invalid length.".into()));
    }

    let mut dek_arr = Zeroizing::new([0u8; DEK_LEN]);
    dek_arr.copy_from_slice(&dek_vec);
    Ok(dek_arr)
}

/// Ein echter, aber unerreichbarer Slot: zufälliger Schlüssel unter zufälliger 256-Bit-PIN.
/// Auf der Platte nicht von einem eingerichteten Zweitprofil zu unterscheiden.
fn sealed_decoy_slot(dpapi: &dyn DpapiKeyPort) -> Result<KeySlot, DomainError> {
    let mut dek = Zeroizing::new([0u8; DEK_LEN]);
    OsRng.fill_bytes(dek.as_mut());
    seal_key_slot(&random_dek_hex(), &dek, dpapi)
}

fn dek_bytes_to_hex(dek: &[u8; DEK_LEN]) -> Zeroizing<String> {
    let mut hex = Zeroizing::new(String::with_capacity(DEK_LEN * 2));
    for byte in dek {
        use std::fmt::Write as _;
        let _ = write!(&mut *hex, "{byte:02x}");
    }
    hex
}

/// Builds a Secondary workspace database at `path` sealed with `dek_hex` and seeded with
/// starter entries. Used both for a real Secondary profile and for the decoy that exists
/// while no Secondary PIN is configured, so the folder never reveals whether one is set up.
pub fn build_secondary_db(
    path: &Path,
    dek_hex: &Zeroizing<String>,
    today: NaiveDate,
    currency_code: &str,
) -> Result<(), DomainError> {
    let db = EncryptedDatabase::open(path, dek_hex)?;
    let seed_res = seed_secondary_workspace(db.conn(), today, currency_code);
    db.lock_and_wipe();
    seed_res
}

/// Populates a newly initialized Secondary workspace ledger with starter categories and entries.
pub fn seed_secondary_workspace(
    conn: &Connection,
    today: NaiveDate,
    currency_code: &str,
) -> Result<(), DomainError> {
    CategoryRepository::seed_defaults_if_empty(conn)?;

    let anchor = PaydayAnchor::new(1)?;
    let cycle = BillingCycle::cycle_for_date(anchor, today);

    LedgerRepository::set_anchor_cycle_index(conn, cycle.cycle_index)?;
    LedgerRepository::set_debt_module_enabled(conn, false)?;
    LedgerRepository::set_debt_prompt_dismissed(conn, false)?;
    LedgerRepository::set_privacy_blur_on_unfocus(conn, true)?;
    LedgerRepository::set_opening_balance_cents(conn, 0)?;

    let clean_currency = currency_code.trim();
    let effective_currency = if clean_currency.is_empty() {
        "EUR".to_string()
    } else {
        clean_currency.to_uppercase()
    };

    LedgerRepository::upsert_salary_schedule(
        conn,
        &SalarySchedule {
            base_net_salary_cents: 245_000,
            currency_code: effective_currency,
            payday_day: 1,
            updated_at: format_date_csv(today),
        },
    )?;

    let sub_ranks = LexoRank::rebalance(3);
    let initial_subs = [
        (
            "Cloud Music Family",
            1_699,
            5u8,
            "cat_sub_streaming",
            &sub_ranks[0],
        ),
        (
            "Neighborhood Gym",
            3_990,
            10u8,
            "cat_sub_fitness",
            &sub_ranks[1],
        ),
        (
            "Desktop Office Suite",
            999,
            15u8,
            "cat_sub_software",
            &sub_ranks[2],
        ),
    ];

    for (title, amount_cents, billing_day, category_id, rank) in initial_subs {
        let id = format!("sub_{}", Uuid::new_v4().simple());
        SubscriptionRepository::upsert(
            conn,
            &Subscription {
                id: id.clone(),
                title: title.to_string(),
                amount_cents,
                cadence: BillingCadence::Monthly,
                billing_day,
                category_id: category_id.to_string(),
                active: true,
                created_cycle_index: cycle.cycle_index,
                sort_rank: rank.clone(),
                payment_status: PaymentStatus::Open,
                paid_at: None,
                billing_month: None,
            },
        )?;
        // Mark the first subscription paid for standard ledger appearance.
        if billing_day == 5 {
            SubscriptionRepository::toggle_paid(conn, &id, cycle.cycle_index)?;
        }
    }

    let exp_ranks = LexoRank::rebalance(4);
    let day_1 = cycle.start_date;
    let day_2 = (cycle.start_date + chrono::Duration::days(2)).min(cycle.end_date);
    let day_3 = (cycle.start_date + chrono::Duration::days(5)).min(cycle.end_date);
    let day_4 = today.clamp(cycle.start_date, cycle.end_date);

    let initial_expenses = [
        (
            "Weekly Supermarket",
            6_420,
            day_1,
            "cat_exp_groceries",
            PaymentStatus::Paid,
            &exp_ranks[0],
        ),
        (
            "Bakery and Coffee",
            1_150,
            day_2,
            "cat_exp_dining",
            PaymentStatus::Paid,
            &exp_ranks[1],
        ),
        (
            "Transit Monthly Pass",
            4_900,
            day_3,
            "cat_exp_transport",
            PaymentStatus::Paid,
            &exp_ranks[2],
        ),
        (
            "Pharmacy Essentials",
            1_875,
            day_4,
            "cat_exp_household",
            PaymentStatus::Open,
            &exp_ranks[3],
        ),
    ];

    for (title, amount_cents, occurred_on, category_id, payment_status, rank) in initial_expenses {
        let _ = CategoryScope::SingleExpenses;
        ExpenseRepository::upsert(
            conn,
            &OneTimeExpense {
                id: format!("exp_{}", Uuid::new_v4().simple()),
                title: title.to_string(),
                amount_cents,
                occurred_on,
                cycle_index: cycle.cycle_index,
                category_id: category_id.to_string(),
                payment_status,
                sort_rank: rank.clone(),
            },
        )?;
    }

    Ok(())
}

#[cfg(test)]
#[derive(Debug, Default)]
pub struct MockDpapiPort;

#[cfg(test)]
impl MockDpapiPort {
    const TAG: &'static [u8; 8] = b"MOCKDPAP";
}

#[cfg(test)]
impl DpapiKeyPort for MockDpapiPort {
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>, DomainError> {
        let mut out = Vec::with_capacity(Self::TAG.len() + data.len());
        out.extend_from_slice(Self::TAG);
        for (idx, b) in data.iter().enumerate() {
            out.push(b ^ 0xA5 ^ (idx as u8));
        }
        Ok(out)
    }

    fn unprotect(&self, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, DomainError> {
        if data.len() < Self::TAG.len() || &data[..Self::TAG.len()] != Self::TAG {
            return Err(DomainError::OsSecurityFailure(
                "DPAPI payload integrity check failed.".into(),
            ));
        }
        let mut plain = Zeroizing::new(Vec::with_capacity(data.len() - Self::TAG.len()));
        for (idx, b) in data[Self::TAG.len()..].iter().enumerate() {
            plain.push(b ^ 0xA5 ^ (idx as u8));
        }
        Ok(plain)
    }
}
