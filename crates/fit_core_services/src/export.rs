// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;
use fit_domain::copy::{sanitize_ui_copy, UiCopy};
use fit_domain::debt::DebtObligation;
use fit_domain::entities::{Category, OneTimeExpense, PaymentStatus, Subscription};
use fit_domain::error::DomainError;
use fit_domain::money::{format_amount, format_date_csv};
use fit_domain::payday::BillingCycle;
use fit_storage::EncryptedDatabase;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{
    decrypt_portable_payload, open_portable_backup, seal_portable_backup,
    validate_backup_password, write_file_atomically, BackupSeal, DpapiKeyPort, DEK_LEN,
    PIN_BACKUP_MAGIC, PORTABLE_BACKUP_MAGIC,
};
use crate::dto::{BackupFileInspection, ExportResultView};
use crate::path_guard::ensure_local_path;

const BACKUP_MAGIC_V1: &[u8; 8] = b"FITBKP01";
const BACKUP_MAGIC_V2: &[u8; 8] = b"FITBKP02";
const BACKUP_MAGIC_V3: &[u8; 8] = b"FITBKP03";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
/// SQLCipher-Seitengröße: eine gültige Datenbank ist immer ein Vielfaches davon.
const DB_PAGE_LEN: usize = 4096;
/// Größere Dateien sind kein FiT-Backup und würden nur den Speicher füllen.
const MAX_BACKUP_FILE_LEN: u64 = 1024 * 1024 * 1024;

/// Reads a backup file from a local drive with a size limit.
fn read_backup_file(path: &Path) -> Result<Vec<u8>, DomainError> {
    use std::io::Read as _;
    ensure_local_path(path)?;
    let read = || -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_BACKUP_FILE_LEN + 1)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = read().map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!("Cannot read backup file: {e}")))
    })?;
    if bytes.len() as u64 > MAX_BACKUP_FILE_LEN {
        return Err(DomainError::ExportFailure("The backup file is too large.".into()));
    }
    Ok(bytes)
}

struct TempSnapshotGuard {
    path: PathBuf,
}

impl Drop for TempSnapshotGuard {
    fn drop(&mut self) {
        if self.path.exists() {
            if let Ok(meta) = fs::metadata(&self.path) {
                let len = meta.len() as usize;
                if len > 0 {
                    if let Ok(mut file) = OpenOptions::new().write(true).open(&self.path) {
                        let zeros = vec![0u8; len.min(1024 * 1024)];
                        let mut remaining = len;
                        while remaining > 0 {
                            let chunk = remaining.min(zeros.len());
                            if file.write_all(&zeros[..chunk]).is_err() {
                                break;
                            }
                            remaining -= chunk;
                        }
                        let _ = file.flush();
                    }
                }
            }
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Decrypted content of a `.fitbackup` file.
pub struct BackupContents {
    /// Backup format version (`1` = FiT 1.0 without key, `2` = password, `3` = legacy DPAPI, `4` = PIN).
    pub format_version: u8,
    /// SQLCipher database key carried inside format 2 to 4 backups.
    pub dek: Option<Zeroizing<[u8; DEK_LEN]>>,
    /// Raw SQLCipher database bytes (still encrypted with `dek`).
    pub database: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for BackupContents {
    /// Never prints key material or database bytes.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupContents")
            .field("format_version", &self.format_version)
            .field("has_key", &self.dek.is_some())
            .field("database_len", &self.database.len())
            .finish()
    }
}

/// Exports a portable `.fitbackup` snapshot encrypted with Argon2id + ChaCha20Poly1305 (no machine DPAPI).
///
/// Format 5 (`FITBKP05`) stores the SQLCipher key next to the database inside the
/// encrypted payload, so the backup can be restored on any PC with the backup password.
pub fn export_encrypted_backup(
    db: &EncryptedDatabase,
    dek: &[u8; DEK_LEN],
    destination_folder: &Path,
    backup_pin: &str,
) -> Result<ExportResultView, DomainError> {
    validate_backup_password(backup_pin)?;

    if destination_folder.as_os_str().is_empty() {
        return Err(DomainError::ExportFailure(
            "Select a valid backup folder first.".to_string(),
        ));
    }
    ensure_local_path(destination_folder)?;

    if destination_folder.exists() && !destination_folder.is_dir() {
        return Err(DomainError::ExportFailure(
            "Backup destination must be a folder.".to_string(),
        ));
    }

    fs::create_dir_all(destination_folder).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot prepare backup folder: {e}"
        )))
    })?;

    let temp_path = destination_folder.join(format!(".fit_tmp_{}.db", Uuid::new_v4().simple()));
    let _guard = TempSnapshotGuard {
        path: temp_path.clone(),
    };

    db.vacuum_into(&temp_path)?;

    let snapshot = Zeroizing::new(fs::read(&temp_path).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot read temporary snapshot: {e}"
        )))
    })?);

    let mut plaintext = Zeroizing::new(Vec::with_capacity(DEK_LEN + snapshot.len()));
    plaintext.extend_from_slice(dek);
    plaintext.extend_from_slice(&snapshot);
    drop(snapshot);

    let payload = seal_portable_backup(&plaintext, backup_pin)?;

    let out_path = next_backup_file_path(destination_folder);

    write_file_atomically(&out_path, &payload).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot write encrypted backup file: {e}"
        )))
    })?;

    Ok(ExportResultView {
        file_path: out_path.to_string_lossy().to_string(),
        summary: "Encrypted backup saved. Keep the backup password safe, it is needed to restore."
            .to_string(),
    }
    .sanitized())
}

fn next_backup_file_path(destination_folder: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d_%H%M%S_%3f").to_string();
    let mut out_path = destination_folder.join(format!("FiT_Backup_{stamp}.fitbackup"));
    if out_path.exists() {
        let short = &Uuid::new_v4().simple().to_string()[..6];
        out_path = destination_folder.join(format!("FiT_Backup_{stamp}_{short}.fitbackup"));
    }
    out_path
}

/// Exports a quick snapshot (`FITBKP04`) sealed with the vault PIN and Windows DPAPI (no prompt).
///
/// Replaces `FITBKP03`, which carried the vault key under DPAPI alone and so bypassed the PIN.
pub fn export_quick_pin_backup(
    db: &EncryptedDatabase,
    dek: &[u8; DEK_LEN],
    seal: &BackupSeal,
    destination_folder: &Path,
) -> Result<ExportResultView, DomainError> {
    if destination_folder.as_os_str().is_empty() {
        return Err(DomainError::ExportFailure(
            "Select a valid backup folder first.".to_string(),
        ));
    }
    ensure_local_path(destination_folder)?;
    if destination_folder.exists() && !destination_folder.is_dir() {
        return Err(DomainError::ExportFailure(
            "Backup destination must be a folder.".to_string(),
        ));
    }
    fs::create_dir_all(destination_folder).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot prepare backup folder: {e}"
        )))
    })?;

    let temp_path = destination_folder.join(format!(".fit_tmp_{}.db", Uuid::new_v4().simple()));
    let _guard = TempSnapshotGuard {
        path: temp_path.clone(),
    };

    db.vacuum_into(&temp_path)?;
    let snapshot = Zeroizing::new(fs::read(&temp_path).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot read temporary snapshot: {e}"
        )))
    })?);

    let mut plaintext = Zeroizing::new(Vec::with_capacity(DEK_LEN + snapshot.len()));
    plaintext.extend_from_slice(dek);
    plaintext.extend_from_slice(&snapshot);
    drop(snapshot);
    let payload = seal.seal(&plaintext)?;

    let out_path = next_backup_file_path(destination_folder);

    write_file_atomically(&out_path, &payload).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot write encrypted backup file: {e}"
        )))
    })?;

    Ok(ExportResultView {
        file_path: out_path.to_string_lossy().to_string(),
        summary: "Quick encrypted backup saved locally.".to_string(),
    }
    .sanitized())
}

/// Inspects the magic header of a `.fitbackup` file to determine format version and whether a password is required.
pub fn inspect_backup_file(backup_path: &Path) -> BackupFileInspection {
    use std::io::Read as _;
    let mut buf = [0u8; 40];
    let opened = ensure_local_path(backup_path)
        .ok()
        .and_then(|()| fs::File::open(backup_path).ok());
    let Some(mut file) = opened else {
        return BackupFileInspection {
            valid: false,
            format_version: 0,
            requires_password: true,
        };
    };
    let Ok(n) = file.read(&mut buf) else {
        return BackupFileInspection {
            valid: false,
            format_version: 0,
            requires_password: true,
        };
    };
    if n == buf.len() && buf.starts_with(PORTABLE_BACKUP_MAGIC) {
        BackupFileInspection {
            valid: true,
            format_version: 5,
            requires_password: true,
        }
    } else if n == buf.len() && buf.starts_with(PIN_BACKUP_MAGIC) {
        BackupFileInspection {
            valid: true,
            format_version: 4,
            requires_password: true,
        }
    } else if n >= BACKUP_MAGIC_V3.len() + 4 && &buf[..BACKUP_MAGIC_V3.len()] == BACKUP_MAGIC_V3 {
        BackupFileInspection {
            valid: true,
            format_version: 3,
            requires_password: false,
        }
    } else if n > BACKUP_MAGIC_V2.len() + SALT_LEN + NONCE_LEN
        && &buf[..BACKUP_MAGIC_V2.len()] == BACKUP_MAGIC_V2
    {
        BackupFileInspection {
            valid: true,
            format_version: 2,
            requires_password: true,
        }
    } else if n > BACKUP_MAGIC_V1.len() + SALT_LEN + NONCE_LEN
        && &buf[..BACKUP_MAGIC_V1.len()] == BACKUP_MAGIC_V1
    {
        BackupFileInspection {
            valid: true,
            format_version: 1,
            requires_password: true,
        }
    } else {
        BackupFileInspection {
            valid: false,
            format_version: 0,
            requires_password: true,
        }
    }
}

/// Decrypts any `.fitbackup` file (`FITBKP01`, `FITBKP02` via password, `FITBKP04` via vault PIN,
/// or legacy `FITBKP03` via Windows DPAPI). Callers must authorize `FITBKP03` themselves.
pub fn decrypt_backup_auto(
    backup_path: &Path,
    backup_pin: &str,
    dpapi: &dyn DpapiKeyPort,
) -> Result<BackupContents, DomainError> {
    let bytes = read_backup_file(backup_path)?;
    if bytes.starts_with(PIN_BACKUP_MAGIC) {
        let plaintext = BackupSeal::open(&bytes, backup_pin, dpapi)?;
        return split_key_and_database(4, &plaintext);
    }
    if bytes.len() > BACKUP_MAGIC_V3.len() + 4 && &bytes[..BACKUP_MAGIC_V3.len()] == BACKUP_MAGIC_V3
    {
        let mut len_arr = [0u8; 4];
        len_arr.copy_from_slice(&bytes[BACKUP_MAGIC_V3.len()..BACKUP_MAGIC_V3.len() + 4]);
        let wrapped_len = u32::from_le_bytes(len_arr) as usize;
        let wrapped_start = BACKUP_MAGIC_V3.len() + 4;
        let db_start = wrapped_start.saturating_add(wrapped_len);
        if bytes.len() <= db_start {
            return Err(DomainError::CryptoFailure(
                "Backup content is incomplete.".to_string(),
            ));
        }
        let unwrapped = dpapi.unprotect(&bytes[wrapped_start..db_start])?;
        if unwrapped.len() != DEK_LEN {
            return Err(DomainError::CryptoFailure(
                "Decoded backup key has invalid length.".to_string(),
            ));
        }
        let mut dek = Zeroizing::new([0u8; DEK_LEN]);
        dek.copy_from_slice(&unwrapped);
        return Ok(BackupContents {
            format_version: 3,
            dek: Some(dek),
            database: Zeroizing::new(bytes[db_start..].to_vec()),
        });
    }
    decrypt_encrypted_backup(backup_path, backup_pin)
}

/// Decrypts a `.fitbackup` file (format 1 or 2) using `backup_pin`.
pub fn decrypt_encrypted_backup(
    backup_path: &Path,
    backup_pin: &str,
) -> Result<BackupContents, DomainError> {
    let bytes = read_backup_file(backup_path)?;

    if bytes.starts_with(PORTABLE_BACKUP_MAGIC) {
        let plaintext = open_portable_backup(&bytes, backup_pin)?;
        return split_key_and_database(5, &plaintext);
    }

    let header_len = BACKUP_MAGIC_V1.len() + SALT_LEN + NONCE_LEN;
    let format_version = if bytes.len() <= header_len {
        0
    } else if &bytes[..BACKUP_MAGIC_V2.len()] == BACKUP_MAGIC_V2 {
        2
    } else if &bytes[..BACKUP_MAGIC_V1.len()] == BACKUP_MAGIC_V1 {
        1
    } else {
        0
    };
    if format_version == 0 {
        return Err(DomainError::CryptoFailure(
            "Selected file is not a valid FiT backup.".to_string(),
        ));
    }

    let salt_start = BACKUP_MAGIC_V1.len();
    let nonce_start = salt_start + SALT_LEN;
    let ct_start = nonce_start + NONCE_LEN;

    let plaintext = decrypt_portable_payload(
        &bytes[salt_start..nonce_start],
        &bytes[nonce_start..ct_start],
        &bytes[ct_start..],
        backup_pin,
    )?;

    if format_version == 1 {
        // Ein zu Format 1 umetikettiertes Format 2 brächte den Tresorschlüssel als angebliche
        // Datenbank im Klartext auf die Platte. Es ist an der Länge sicher erkennbar.
        if plaintext.len() % DB_PAGE_LEN != 0 {
            return Err(DomainError::CryptoFailure("The backup file is damaged.".into()));
        }
        return Ok(BackupContents {
            format_version,
            dek: None,
            database: plaintext,
        });
    }

    split_key_and_database(format_version, &plaintext)
}

/// Splits a decrypted payload into vault key and database and checks its shape.
fn split_key_and_database(
    format_version: u8,
    plaintext: &[u8],
) -> Result<BackupContents, DomainError> {
    if plaintext.len() <= DEK_LEN || (plaintext.len() - DEK_LEN) % DB_PAGE_LEN != 0 {
        return Err(DomainError::CryptoFailure(
            "Backup content is incomplete.".to_string(),
        ));
    }
    let mut dek = Zeroizing::new([0u8; DEK_LEN]);
    dek.copy_from_slice(&plaintext[..DEK_LEN]);
    Ok(BackupContents {
        format_version,
        dek: Some(dek),
        database: Zeroizing::new(plaintext[DEK_LEN..].to_vec()),
    })
}

/// Exports the active cycle's ledger rows into an RFC 4180 CSV file with zero hyphen formatting.
pub fn export_cycle_csv(
    destination_path: &Path,
    cycle: &BillingCycle,
    currency: &str,
    categories: &[Category],
    subscriptions: &[Subscription],
    expenses: &[OneTimeExpense],
    debts: &[DebtObligation],
) -> Result<ExportResultView, DomainError> {
    ensure_local_path(destination_path)?;
    if let Some(parent) = destination_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| {
                DomainError::ExportFailure(sanitize_ui_copy(&format!(
                    "Cannot create export folder: {e}"
                )))
            })?;
        }
    }

    let cat_names: HashMap<&str, &str> = categories
        .iter()
        .map(|c| (c.id.as_str(), c.title.as_str()))
        .collect();

    let mut csv = String::with_capacity(2048);
    csv_push_row(
        &mut csv,
        &[
            UiCopy::CSV_HEADER_TYPE,
            UiCopy::CSV_HEADER_TITLE,
            UiCopy::CSV_HEADER_CATEGORY,
            UiCopy::CSV_HEADER_DATE,
            UiCopy::CSV_HEADER_STATUS,
            UiCopy::CSV_HEADER_AMOUNT,
        ],
    );

    let mut exported_count = 0usize;

    for sub in subscriptions {
        if !sub.active || sub.created_cycle_index > cycle.cycle_index {
            continue;
        }
        let (Some(charge_cents), Some(occ_date)) =
            (sub.charge_for_cycle(cycle), sub.charge_date_in_cycle(cycle))
        else {
            continue;
        };
        let cat_title = cat_names.get(sub.category_id.as_str()).copied().unwrap_or("Other");
        let status = match sub.payment_status {
            PaymentStatus::Paid => UiCopy::STATUS_PAID,
            PaymentStatus::Open => UiCopy::STATUS_OPEN,
        };
        let amount = format_amount(charge_cents, currency, true);
        csv_push_row(
            &mut csv,
            &[
                "Subscription",
                &sanitize_ui_copy(&sub.title),
                &sanitize_ui_copy(cat_title),
                &format_date_csv(occ_date),
                status,
                &amount,
            ],
        );
        exported_count += 1;
    }

    for exp in expenses {
        if exp.cycle_index != cycle.cycle_index {
            continue;
        }
        let cat_title = cat_names.get(exp.category_id.as_str()).copied().unwrap_or("Other");
        let status = match exp.payment_status {
            PaymentStatus::Paid => UiCopy::STATUS_PAID,
            PaymentStatus::Open => UiCopy::STATUS_OPEN,
        };
        let amount = format_amount(exp.amount_cents, currency, true);
        csv_push_row(
            &mut csv,
            &[
                "Single Expense",
                &sanitize_ui_copy(&exp.title),
                &sanitize_ui_copy(cat_title),
                &format_date_csv(exp.occurred_on),
                status,
                &amount,
            ],
        );
        exported_count += 1;
    }

    for debt in debts {
        if !debt.active || debt.created_cycle_index > cycle.cycle_index {
            continue;
        }
        let due_cents = debt.cycle_charge_cents();
        if due_cents == 0 && debt.payment_status == PaymentStatus::Open {
            continue;
        }
        let cat_title = cat_names.get(debt.category_id.as_str()).copied().unwrap_or("Other");
        let status = match debt.payment_status {
            PaymentStatus::Paid => UiCopy::STATUS_PAID,
            PaymentStatus::Open => UiCopy::STATUS_OPEN,
        };
        let amount = format_amount(due_cents, currency, true);
        csv_push_row(
            &mut csv,
            &[
                "Debt Installment",
                &sanitize_ui_copy(&debt.creditor_name),
                &sanitize_ui_copy(cat_title),
                &format_date_csv(cycle.end_date),
                status,
                &amount,
            ],
        );
        exported_count += 1;
    }

    // Mit BOM erkennt Excel die Umlaute, atomar bleibt nie eine halbe Datei liegen.
    let mut bytes = Vec::with_capacity(csv.len() + 3);
    bytes.extend_from_slice("\u{FEFF}".as_bytes());
    bytes.extend_from_slice(csv.as_bytes());
    write_file_atomically(destination_path, &bytes).map_err(|e| {
        DomainError::ExportFailure(sanitize_ui_copy(&format!(
            "Cannot write CSV file: {e}"
        )))
    })?;

    Ok(ExportResultView {
        file_path: destination_path.to_string_lossy().to_string(),
        summary: format!("Exported {exported_count} cycle records to CSV."),
    }
    .sanitized())
}

fn csv_push_row(out: &mut String, fields: &[&str]) {
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(';');
        }
        let mut clean = sanitize_ui_copy(field);
        // Formel-Injektion entschärfen, auch hinter Leerraum und unsichtbaren Zeichen.
        let visible = clean.trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, '\u{FEFF}' | '\u{200B}'..='\u{200F}' | '\u{2060}')
        });
        if visible.starts_with(['=', '+', '-', '@', '|', '＝', '＋', '＠'])
            || clean.starts_with(['\t', '\r', '\n'])
        {
            clean.insert(0, '\'');
        }
        if clean.contains([';', '"', '\n', '\r']) {
            out.push('"');
            for ch in clean.chars() {
                if ch == '"' {
                    out.push('"');
                    out.push('"');
                } else {
                    out.push(ch);
                }
            }
            out.push('"');
        } else {
            out.push_str(&clean);
        }
    }
    out.push_str("\r\n");
}
