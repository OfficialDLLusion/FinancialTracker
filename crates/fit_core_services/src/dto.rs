// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use fit_domain::copy::{sanitize_ui_copy, UiCopy};
use fit_domain::entities::{BillingCadence, CalendarDate, CategoryScope, PaymentStatus};
use serde::{Deserialize, Serialize};

/// Startup state of the local vault before or after unlocking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct VaultBootstrapState {
    pub initialized: bool,
    pub unlocked: bool,
    pub vault_path: String,
    pub portable_mode: bool,
}

impl VaultBootstrapState {
    pub fn sanitized(self) -> Self {
        self
    }
}

/// Active billing cycle header rendered in the Overview cycle selector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CycleHeaderView {
    pub cycle_index: i32,
    pub cycle_offset: i32,
    pub is_current_cycle: bool,
    pub is_before_vault_start: bool,
    pub vault_start_cycle_index: i32,
    pub label: String,
    pub short_range: String,
    pub start_date_human: String,
    pub end_date_human: String,
    pub start_date: CalendarDate,
    pub end_date: CalendarDate,
    pub today_date: CalendarDate,
    pub cycle_days: u8,
    pub today_day_offset: Option<u8>,
}

/// Four card Rollover Formula Strip view model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct RolloverStripView {
    pub previous_carryover_cents: i64,
    pub previous_carryover_formatted: String,
    pub salary_cents: i64,
    pub salary_formatted: String,
    pub salary_subtitle: String,
    pub total_committed_cents: i64,
    pub total_committed_formatted: String,
    pub settled_summary: String,
    pub available_for_next_cycle_cents: i64,
    pub available_for_next_cycle_formatted: String,
    pub available_is_negative: bool,
    pub subscriptions_total_cents: i64,
    pub subscriptions_total_formatted: String,
    pub single_expenses_total_cents: i64,
    pub single_expenses_total_formatted: String,
    pub debt_installments_total_cents: i64,
    pub debt_installments_total_formatted: String,
}

/// Popover summary for the cycle immediately preceding the viewed cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PriorCyclePreviewView {
    pub cycle_index: i32,
    pub label: String,
    pub short_range: String,
    pub previous_carryover_formatted: String,
    pub salary_formatted: String,
    pub committed_formatted: String,
    pub carryover_out_formatted: String,
    pub settled_summary: String,
}

/// Paid vs Scheduled progress bar summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CycleProgressView {
    pub paid_cents: i64,
    pub paid_formatted: String,
    pub scheduled_cents: i64,
    pub scheduled_formatted: String,
    pub percent_paid: u8,
    pub settled_count: u32,
    pub total_item_count: u32,
    pub summary_label: String,
}

/// Category display DTO with live cycle subtotal and count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CategoryView {
    pub id: String,
    pub title: String,
    pub color_token: String,
    pub scope: CategoryScope,
    pub sort_rank: String,
    pub item_count: u32,
    pub total_item_count: u32,
    pub subtotal_cents: i64,
    pub subtotal_formatted: String,
}

/// Subscription display DTO for Grouped and Combined layouts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SubscriptionView {
    pub id: String,
    pub title: String,
    pub amount_cents: i64,
    pub amount_formatted: String,
    pub cadence: BillingCadence,
    pub cadence_label: String,
    pub monthly_equivalent_cents: i64,
    pub monthly_equivalent_formatted: String,
    /// Amount actually charged in the viewed cycle (full amount for yearly subscriptions in their billing month).
    pub cycle_charge_cents: i64,
    pub cycle_charge_formatted: String,
    /// False for a yearly subscription whose billing month lies outside the viewed cycle.
    pub charged_in_cycle: bool,
    pub billing_month: Option<u8>,
    pub billing_day: u8,
    pub billing_day_label: String,
    pub occurrence_date: CalendarDate,
    pub occurrence_date_human: String,
    pub cycle_day_offset: u8,
    pub is_due: bool,
    pub category_id: String,
    pub category_title: String,
    pub category_color: String,
    pub active: bool,
    pub state_label: String,
    pub created_cycle_index: i32,
    pub sort_rank: String,
    pub payment_status: PaymentStatus,
    pub status_label: String,
    pub paid_at: Option<String>,
}

/// Single variable expense display DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SingleExpenseView {
    pub id: String,
    pub title: String,
    pub amount_cents: i64,
    pub amount_formatted: String,
    pub occurred_date: CalendarDate,
    pub occurred_on: String,
    pub occurred_on_human: String,
    pub cycle_index: i32,
    pub category_id: String,
    pub category_title: String,
    pub category_color: String,
    pub payment_status: PaymentStatus,
    pub status_label: String,
    pub sort_rank: String,
}

/// Debt obligation display DTO with masked and formatted IBAN representations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DebtObligationView {
    pub id: String,
    pub creditor_name: String,
    pub iban_masked: Option<String>,
    pub has_iban: bool,
    pub category_id: String,
    pub category_title: String,
    pub category_color: String,
    pub total_principal_cents: i64,
    pub total_principal_formatted: String,
    pub monthly_installment_cents: i64,
    pub monthly_installment_formatted: String,
    pub initial_paid_cents: i64,
    pub remaining_balance_cents: i64,
    pub remaining_balance_formatted: String,
    pub payoff_percent: u8,
    pub active: bool,
    pub created_cycle_index: i32,
    pub sort_rank: String,
    pub payment_status: PaymentStatus,
    pub status_label: String,
    pub amount_paid_this_cycle_cents: i64,
    /// Amount this debt takes out of the viewed cycle (paid or still planned).
    pub cycle_charge_cents: i64,
    pub paid_at: Option<String>,
}

/// Conditional debt tracking module visibility state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DebtModuleStateView {
    pub enabled: bool,
    pub prompt_dismissed: bool,
    pub show_onboarding_card: bool,
}

/// Salary and payday anchor display DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SalaryScheduleView {
    pub base_net_salary_cents: i64,
    pub salary_formatted: String,
    pub currency_code: String,
    pub payday_day: u8,
    pub updated_at: String,
}

/// Trigger rule for an automated or manual backup destination folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, specta::Type)]
pub enum BackupTriggerKind {
    #[default]
    Manual,
    IntervalMinutes,
    OnChange,
}

/// Configured backup folder rule returned in `VaultSettingsView`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BackupTargetView {
    pub id: String,
    pub label: String,
    pub folder_path: String,
    pub folder_display: String,
    pub trigger_kind: BackupTriggerKind,
    pub interval_minutes: u32,
    pub enabled: bool,
    pub password_protected: bool,
    pub last_backup_at: Option<String>,
    pub backup_count: u32,
    pub last_error: Option<String>,
}

/// Input payload for creating or updating a backup folder rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UpsertBackupTargetInput {
    pub id: Option<String>,
    pub label: Option<String>,
    pub folder_path: String,
    pub trigger_kind: BackupTriggerKind,
    pub interval_minutes: u32,
    pub enabled: bool,
    pub backup_password: Option<String>,
    pub clear_password: bool,
}

/// Header inspection summary for a `.fitbackup` file prior to restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BackupFileInspection {
    pub valid: bool,
    pub format_version: u8,
    pub requires_password: bool,
}

/// Summary returned after deleting local vault files and optional backups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DeleteLocalFilesResult {
    pub deleted_vault_entries: u32,
    pub deleted_backup_files: u32,
}

/// Local vault preferences DTO (never contains secondary profile configuration status).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct VaultSettingsView {
    pub vault_path: String,
    pub portable_mode: bool,
    pub mode_label: String,
    pub backup_folder: Option<String>,
    pub backup_folder_display: String,
    pub backup_targets: Vec<BackupTargetView>,
    pub privacy_blur_on_unfocus: bool,
    pub capture_shield_active: bool,
    pub allow_screen_capture: bool,
    pub opening_balance_cents: i64,
    pub opening_balance_formatted: String,
}

/// Unacknowledged local cache access incident banner DTO surfaced exclusively in Primary mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct GuardNoticeView {
    pub incident_count: u32,
    pub latest_process_name: String,
    pub latest_timestamp_human: String,
    pub banner_message: String,
}

/// Security status badge labels for the TitleBar and Local Vault view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SecurityBadgesView {
    pub offline_label: String,
    pub capture_shield_label: String,
    pub capture_shield_active: bool,
    pub ntfs_label: String,
    pub sqlcipher_label: String,
    pub zero_network_label: String,
}

/// Complete dashboard state returned after unlock and on every state mutating command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DashboardBootstrapPayload {
    pub cycle_header: CycleHeaderView,
    pub rollover_strip: RolloverStripView,
    pub prior_cycle_preview: Option<PriorCyclePreviewView>,
    pub cycle_progress: CycleProgressView,
    pub categories: Vec<CategoryView>,
    pub subscriptions: Vec<SubscriptionView>,
    pub expenses: Vec<SingleExpenseView>,
    pub debts: Vec<DebtObligationView>,
    pub debt_module: DebtModuleStateView,
    pub salary_schedule: SalaryScheduleView,
    pub settings: VaultSettingsView,
    pub guard_notice: Option<GuardNoticeView>,
    pub security_badges: SecurityBadgesView,
}

impl DashboardBootstrapPayload {
    /// Ensures every display string in the payload passes through `sanitize_ui_copy`.
    pub fn sanitize_all(mut self) -> Self {
        self.cycle_header.label = sanitize_ui_copy(&self.cycle_header.label);
        self.cycle_header.short_range = sanitize_ui_copy(&self.cycle_header.short_range);
        self.cycle_header.start_date_human = sanitize_ui_copy(&self.cycle_header.start_date_human);
        self.cycle_header.end_date_human = sanitize_ui_copy(&self.cycle_header.end_date_human);

        self.rollover_strip.previous_carryover_formatted =
            sanitize_ui_copy(&self.rollover_strip.previous_carryover_formatted);
        self.rollover_strip.salary_formatted =
            sanitize_ui_copy(&self.rollover_strip.salary_formatted);
        self.rollover_strip.salary_subtitle =
            sanitize_ui_copy(&self.rollover_strip.salary_subtitle);
        self.rollover_strip.total_committed_formatted =
            sanitize_ui_copy(&self.rollover_strip.total_committed_formatted);
        self.rollover_strip.settled_summary =
            sanitize_ui_copy(&self.rollover_strip.settled_summary);
        self.rollover_strip.available_for_next_cycle_formatted =
            sanitize_ui_copy(&self.rollover_strip.available_for_next_cycle_formatted);
        self.rollover_strip.subscriptions_total_formatted =
            sanitize_ui_copy(&self.rollover_strip.subscriptions_total_formatted);
        self.rollover_strip.single_expenses_total_formatted =
            sanitize_ui_copy(&self.rollover_strip.single_expenses_total_formatted);
        self.rollover_strip.debt_installments_total_formatted =
            sanitize_ui_copy(&self.rollover_strip.debt_installments_total_formatted);

        if let Some(ref mut prior) = self.prior_cycle_preview {
            prior.label = sanitize_ui_copy(&prior.label);
            prior.short_range = sanitize_ui_copy(&prior.short_range);
            prior.previous_carryover_formatted =
                sanitize_ui_copy(&prior.previous_carryover_formatted);
            prior.salary_formatted = sanitize_ui_copy(&prior.salary_formatted);
            prior.committed_formatted = sanitize_ui_copy(&prior.committed_formatted);
            prior.carryover_out_formatted = sanitize_ui_copy(&prior.carryover_out_formatted);
            prior.settled_summary = sanitize_ui_copy(&prior.settled_summary);
        }

        self.cycle_progress.paid_formatted = sanitize_ui_copy(&self.cycle_progress.paid_formatted);
        self.cycle_progress.scheduled_formatted =
            sanitize_ui_copy(&self.cycle_progress.scheduled_formatted);
        self.cycle_progress.summary_label = sanitize_ui_copy(&self.cycle_progress.summary_label);

        for cat in &mut self.categories {
            cat.title = sanitize_ui_copy(&cat.title);
            cat.subtotal_formatted = sanitize_ui_copy(&cat.subtotal_formatted);
        }

        for sub in &mut self.subscriptions {
            sub.title = sanitize_ui_copy(&sub.title);
            sub.amount_formatted = sanitize_ui_copy(&sub.amount_formatted);
            sub.cadence_label = sanitize_ui_copy(&sub.cadence_label);
            sub.monthly_equivalent_formatted =
                sanitize_ui_copy(&sub.monthly_equivalent_formatted);
            sub.cycle_charge_formatted = sanitize_ui_copy(&sub.cycle_charge_formatted);
            sub.billing_day_label = sanitize_ui_copy(&sub.billing_day_label);
            sub.occurrence_date_human = sanitize_ui_copy(&sub.occurrence_date_human);
            sub.category_title = sanitize_ui_copy(&sub.category_title);
            sub.state_label = sanitize_ui_copy(&sub.state_label);
            sub.status_label = sanitize_ui_copy(&sub.status_label);
            if let Some(ref mut paid_at) = sub.paid_at {
                *paid_at = sanitize_ui_copy(paid_at);
            }
        }

        for exp in &mut self.expenses {
            exp.title = sanitize_ui_copy(&exp.title);
            exp.amount_formatted = sanitize_ui_copy(&exp.amount_formatted);
            exp.occurred_on = sanitize_ui_copy(&exp.occurred_on);
            exp.occurred_on_human = sanitize_ui_copy(&exp.occurred_on_human);
            exp.category_title = sanitize_ui_copy(&exp.category_title);
            exp.status_label = sanitize_ui_copy(&exp.status_label);
        }

        for debt in &mut self.debts {
            debt.creditor_name = sanitize_ui_copy(&debt.creditor_name);
            if let Some(ref mut m) = debt.iban_masked {
                *m = sanitize_ui_copy(m);
            }
            debt.category_title = sanitize_ui_copy(&debt.category_title);
            debt.total_principal_formatted = sanitize_ui_copy(&debt.total_principal_formatted);
            debt.monthly_installment_formatted =
                sanitize_ui_copy(&debt.monthly_installment_formatted);
            debt.remaining_balance_formatted =
                sanitize_ui_copy(&debt.remaining_balance_formatted);
            debt.status_label = sanitize_ui_copy(&debt.status_label);
            if let Some(ref mut paid_at) = debt.paid_at {
                *paid_at = sanitize_ui_copy(paid_at);
            }
        }

        self.salary_schedule.salary_formatted =
            sanitize_ui_copy(&self.salary_schedule.salary_formatted);
        self.salary_schedule.currency_code = sanitize_ui_copy(&self.salary_schedule.currency_code);
        self.salary_schedule.updated_at = sanitize_ui_copy(&self.salary_schedule.updated_at);

        self.settings.mode_label = sanitize_ui_copy(&self.settings.mode_label);
        self.settings.backup_folder_display =
            sanitize_ui_copy(&self.settings.backup_folder_display);
        self.settings.opening_balance_formatted =
            sanitize_ui_copy(&self.settings.opening_balance_formatted);
        for target in &mut self.settings.backup_targets {
            target.label = sanitize_ui_copy(&target.label);
            target.folder_display = sanitize_ui_copy(&target.folder_display);
            if let Some(ref mut ts) = target.last_backup_at {
                *ts = sanitize_ui_copy(ts);
            }
            if let Some(ref mut err) = target.last_error {
                *err = sanitize_ui_copy(err);
            }
        }

        if let Some(ref mut notice) = self.guard_notice {
            notice.latest_process_name = sanitize_ui_copy(&notice.latest_process_name);
            notice.latest_timestamp_human = sanitize_ui_copy(&notice.latest_timestamp_human);
            notice.banner_message = sanitize_ui_copy(&notice.banner_message);
        }

        self.security_badges.offline_label = sanitize_ui_copy(&self.security_badges.offline_label);
        self.security_badges.capture_shield_label =
            sanitize_ui_copy(&self.security_badges.capture_shield_label);
        self.security_badges.ntfs_label = sanitize_ui_copy(&self.security_badges.ntfs_label);
        self.security_badges.sqlcipher_label =
            sanitize_ui_copy(&self.security_badges.sqlcipher_label);
        self.security_badges.zero_network_label =
            sanitize_ui_copy(&self.security_badges.zero_network_label);

        self
    }
}

/// Input payload for creating or updating a recurring subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UpsertSubscriptionInput {
    pub id: Option<String>,
    pub title: String,
    pub amount_raw: String,
    pub cadence: Option<BillingCadence>,
    pub billing_day: u8,
    /// Billing month (1 to 12) for yearly subscriptions. `None` keeps the stored month when
    /// editing, `0` clears it so the yearly amount is spread across all cycles.
    #[serde(default)]
    pub billing_month: Option<u8>,
    pub category_id: String,
    pub active: bool,
}

/// Input payload for creating or updating a single variable expense.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UpsertExpenseInput {
    pub id: Option<String>,
    pub title: String,
    pub amount_raw: String,
    pub occurred_on: Option<String>,
    pub occurred_date: Option<CalendarDate>,
    pub category_id: String,
    pub payment_status: Option<PaymentStatus>,
}

/// Input payload for creating or updating a category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UpsertCategoryInput {
    pub id: Option<String>,
    pub title: String,
    pub color_token: String,
    pub scope: CategoryScope,
}

/// Input payload for creating or updating a debt obligation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UpsertDebtInput {
    pub id: Option<String>,
    pub creditor_name: String,
    pub iban_raw: Option<String>,
    pub category_id: String,
    pub total_principal_raw: String,
    pub monthly_installment_raw: String,
    pub initial_paid_raw: Option<String>,
    pub active: bool,
}

/// Discriminator for toggling cycle payment status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum ItemKind {
    Subscription,
    SingleExpense,
    Debt,
}

/// Discriminator for LexoRank drag and drop or keyboard reordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum RankEntityKind {
    Category,
    Subscription,
    SingleExpense,
    Debt,
}

/// Discriminator for inline title or creditor renaming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum RenameEntityKind {
    Category,
    Subscription,
    SingleExpense,
    Debt,
}

/// Live offline ISO 13616 Mod 97 IBAN validation result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct IbanValidationView {
    pub valid: bool,
    pub formatted_chunks: String,
    pub masked_display: String,
    pub message: String,
}

impl IbanValidationView {
    pub fn sanitized(mut self) -> Self {
        self.formatted_chunks = sanitize_ui_copy(&self.formatted_chunks);
        self.masked_display = sanitize_ui_copy(&self.masked_display);
        self.message = sanitize_ui_copy(&self.message);
        self
    }
}

/// Result summary returned after exporting a `.fitbackup` snapshot or cycle CSV.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ExportResultView {
    pub file_path: String,
    pub summary: String,
}

impl ExportResultView {
    pub fn sanitized(mut self) -> Self {
        self.summary = sanitize_ui_copy(&self.summary);
        self
    }
}

/// Helper building default security badges with zero hyphens.
pub fn build_security_badges(capture_shield_active: bool) -> SecurityBadgesView {
    SecurityBadgesView {
        offline_label: UiCopy::OFFLINE_VAULT_SAVED_LOCALLY.to_string(),
        capture_shield_label: if capture_shield_active {
            UiCopy::CAPTURE_SHIELD_ACTIVE.to_string()
        } else {
            UiCopy::CAPTURE_SHIELD_INACTIVE.to_string()
        },
        capture_shield_active,
        ntfs_label: UiCopy::NTFS_USER_ONLY_BADGE.to_string(),
        sqlcipher_label: UiCopy::SQLCIPHER_BADGE.to_string(),
        zero_network_label: UiCopy::ZERO_NETWORK_BADGE.to_string(),
    }
}
