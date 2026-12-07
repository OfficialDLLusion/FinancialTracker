// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use iban::{Iban, IbanLike};
use serde::{Deserialize, Serialize};

use crate::error::DomainError;
use crate::lexorank::LexoRank;
use crate::entities::PaymentStatus;

/// Validated ISO 13616 Mod 97 IBAN stored in electronic uppercase representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct IbanCode(String);

impl IbanCode {
    /// Validates and normalizes an IBAN offline using ISO 13616 Mod 97 checksum rules.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let normalized: String = raw
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect::<String>()
            .to_uppercase();

        if normalized.is_empty() {
            return Err(DomainError::InvalidIban(
                "Enter an IBAN to validate.".to_string(),
            ));
        }

        let parsed: Iban = normalized.parse().map_err(|_| {
            DomainError::InvalidIban(
                "Invalid IBAN country code, length, or Mod 97 checksum.".to_string(),
            )
        })?;

        Ok(Self(parsed.electronic_str().to_string()))
    }

    /// Returns the unspaced uppercase electronic IBAN string.
    pub fn electronic(&self) -> &str {
        &self.0
    }

    /// Formats the IBAN into space separated 4 character groups such as `"DE89 3704 0044 0532 0130 00"`.
    pub fn formatted_chunks(&self) -> String {
        let bytes = self.0.as_bytes();
        let mut out = String::with_capacity(self.0.len() + self.0.len() / 4);
        for (idx, chunk) in bytes.chunks(4).enumerate() {
            if idx > 0 {
                out.push(' ');
            }
            if let Ok(part) = std::str::from_utf8(chunk) {
                out.push_str(part);
            }
        }
        out
    }

    /// Masks middle IBAN characters for calm privacy at rest such as `"DE89 •••• •••• 0130"`.
    pub fn masked_display(&self) -> String {
        let len = self.0.len();
        if len <= 8 {
            return self.formatted_chunks();
        }
        let prefix = &self.0[..4];
        let suffix = &self.0[len - 4..];
        format!("{prefix} •••• •••• {suffix}")
    }
}

/// Recurring debt or installment obligation tracked across billing cycles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DebtObligation {
    pub id: String,
    pub creditor_name: String,
    pub iban: Option<IbanCode>,
    pub category_id: String,
    pub total_principal_cents: i64,
    pub monthly_installment_cents: i64,
    pub initial_paid_cents: i64,
    pub remaining_balance_cents: i64,
    pub active: bool,
    pub created_cycle_index: i32,
    pub sort_rank: LexoRank,
    pub payment_status: PaymentStatus,
    pub amount_paid_this_cycle_cents: i64,
    /// Planned installment while this cycle is still open (see [`planned_installment_cents`]).
    pub planned_installment_cents: i64,
    pub paid_at: Option<String>,
}

impl DebtObligation {
    /// Amount this debt takes out of the current cycle: the real payment once paid,
    /// otherwise the planned installment.
    pub fn cycle_charge_cents(&self) -> i64 {
        match self.payment_status {
            // Kein Rückfall auf die Monatsrate: eine Zahlung über 0 belastet den Zyklus nicht.
            PaymentStatus::Paid => self.amount_paid_this_cycle_cents.max(0),
            PaymentStatus::Open => self.planned_installment_cents.max(0),
        }
    }
}

/// Planned installment of an open cycle.
///
/// `unpaid_total_cents` is the principal minus every payment in any cycle, and
/// `open_cycles_before` the number of earlier open cycles. Those already reserve one installment
/// each in the carryover, so all payments and planned installments together never exceed the debt.
pub fn planned_installment_cents(
    unpaid_total_cents: i64,
    monthly_installment_cents: i64,
    open_cycles_before: i64,
) -> i64 {
    let installment = monthly_installment_cents.max(0);
    // Sättigung ist hier unkritisch: ein Überlauf bedeutet nur "längst vollständig verplant".
    let reserved = installment.saturating_mul(open_cycles_before.max(0));
    unpaid_total_cents
        .saturating_sub(reserved)
        .clamp(0, installment)
}
