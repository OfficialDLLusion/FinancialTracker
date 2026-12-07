// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/// Forbidden dash characters banned across all user facing UI copy.
pub const FORBIDDEN_DASHES: [char; 11] = [
    '-',
    '\u{2010}',
    '\u{2011}',
    '\u{2012}',
    '\u{2013}',
    '\u{2014}',
    '\u{2015}',
    '\u{2212}',
    '\u{FE58}',
    '\u{FE63}',
    '\u{FF0D}',
];

/// Returns `true` if `input` contains any forbidden hyphen, en dash, em dash, or minus sign.
pub fn contains_forbidden_dash(input: &str) -> bool {
    input.chars().any(|ch| FORBIDDEN_DASHES.contains(&ch))
}

/// Replaces ASCII hyphen and Unicode dash or minus characters with spaces and collapses duplicate spaces while preserving `·` and `/`.
pub fn sanitize_ui_copy(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;

    for ch in input.chars() {
        let mapped = if FORBIDDEN_DASHES.contains(&ch) {
            ' '
        } else {
            ch
        };

        if mapped == ' ' {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }

    while out.ends_with(' ') {
        out.pop();
    }

    out
}

/// Centralized English UI copy dictionary containing zero hyphens or dashes.
pub struct UiCopy;

impl UiCopy {
    pub const APP_NAME: &'static str = "Financial Tracker";
    pub const APP_SHORT_NAME: &'static str = "FiT";
    pub const ADD_SINGLE_EXPENSE: &'static str = "Add Single Expense";
    pub const MANAGE_SUBSCRIPTIONS: &'static str = "Manage Subscriptions";
    pub const COMBINED_LAYOUT: &'static str = "Combined Layout";
    pub const GROUPED_LAYOUT: &'static str = "Grouped Layout";
    pub const SELECT_BACKUP_FOLDER: &'static str = "Select Backup Folder";
    pub const NO_FOLDER_SELECTED: &'static str = "No folder selected";
    pub const NO_SINGLE_EXPENSES_RECORDED: &'static str =
        "No single expenses recorded for this cycle";
    pub const OFFLINE_VAULT_SAVED_LOCALLY: &'static str = "Offline Vault · Saved Locally";
    pub const CAPTURE_SHIELD_ACTIVE: &'static str = "Capture Shield Active";
    pub const CAPTURE_SHIELD_INACTIVE: &'static str = "Capture Shield Inactive";
    pub const LOCAL_GUARD_NOTICE: &'static str = "Local Guard Notice";

    pub const NAV_DASHBOARD: &'static str = "Dashboard";
    pub const NAV_SUBSCRIPTIONS: &'static str = "Subscriptions";
    pub const NAV_SINGLE_EXPENSES: &'static str = "Single Expenses";
    pub const NAV_DEBTS: &'static str = "Debts";
    pub const NAV_LOCAL_VAULT: &'static str = "Local Vault";
    pub const LOCK_VAULT: &'static str = "Lock Vault";

    pub const UNLOCK_LOCAL_VAULT: &'static str = "Unlock Local Vault";
    pub const CREATE_LOCAL_VAULT: &'static str = "Create Local Vault";
    pub const ENTER_PIN: &'static str = "Enter PIN";
    pub const CONFIRM_PIN: &'static str = "Confirm PIN";
    pub const INITIAL_NET_SALARY: &'static str = "Initial Net Salary";
    pub const PAYDAY_ANCHOR_DAY: &'static str = "Payday Anchor Day";
    pub const CURRENCY_CODE: &'static str = "Currency Code";
    pub const UNLOCK_BUTTON: &'static str = "Unlock";
    pub const INITIALIZE_VAULT: &'static str = "Initialize Vault";
    pub const PORTABLE_MODE_ACTIVE: &'static str = "Portable Mode · bound to this Windows account";
    pub const STANDARD_LOCAL_MODE: &'static str = "Standard Local Vault";

    pub const CYCLE_NET_SALARY: &'static str = "Cycle Net Salary";
    pub const PRIOR_CARRYOVER: &'static str = "Prior Carryover";
    pub const COMMITTED_OUTFLOWS: &'static str = "Committed Outflows";
    pub const AVAILABLE_NEXT_CYCLE: &'static str = "Available for Next Cycle";
    pub const CYCLE_PROGRESS: &'static str = "Cycle Progress";
    pub const SETTLED_ITEMS: &'static str = "Settled Items";
    pub const PREVIOUS_CYCLE: &'static str = "Previous Cycle";
    pub const NEXT_CYCLE: &'static str = "Next Cycle";
    pub const CURRENT_CYCLE: &'static str = "Current Cycle";
    pub const PRIOR_CYCLE_PREVIEW: &'static str = "Prior Cycle Preview";

    pub const FILTER_ALL_ITEMS: &'static str = "All Items";
    pub const FILTER_OPEN_ITEMS: &'static str = "Open Items";
    pub const FILTER_PAID_ITEMS: &'static str = "Paid Items";
    pub const STATUS_OPEN: &'static str = "Open";
    pub const STATUS_PAID: &'static str = "Paid";
    pub const STATE_ACTIVE: &'static str = "Active";
    pub const STATE_PAUSED: &'static str = "Paused";
    pub const SEARCH_PLACEHOLDER: &'static str = "Search title or amount";

    pub const ADD_SUBSCRIPTION: &'static str = "Add Subscription";
    pub const EDIT_SUBSCRIPTION: &'static str = "Edit Subscription";
    pub const EDIT_SINGLE_EXPENSE: &'static str = "Edit Single Expense";
    pub const NEW_CATEGORY: &'static str = "New Category";
    pub const RENAME_LABEL: &'static str = "Rename";
    pub const DELETE_LABEL: &'static str = "Delete";
    pub const SAVE_CHANGES: &'static str = "Save Changes";
    pub const CANCEL_LABEL: &'static str = "Cancel";
    pub const NO_SUBSCRIPTIONS_CONFIGURED: &'static str =
        "No recurring subscriptions configured yet";
    pub const NO_CATEGORIES_CONFIGURED: &'static str = "No categories configured yet";

    pub const DEBT_ONBOARDING_PROMPT: &'static str =
        "Do you currently track any active debts or installments?";
    pub const DEBT_ENABLE_BUTTON: &'static str = "Yes, enable debt tracking";
    pub const DEBT_KEEP_HIDDEN_BUTTON: &'static str = "No, keep hidden";
    pub const ADD_DEBT_OBLIGATION: &'static str = "Add Debt Obligation";
    pub const EDIT_DEBT_OBLIGATION: &'static str = "Edit Debt Obligation";
    pub const CREDITOR_NAME: &'static str = "Creditor Name";
    pub const IBAN_LABEL: &'static str = "IBAN";
    pub const IBAN_VALID_BADGE: &'static str = "Valid IBAN";
    pub const IBAN_INVALID_BADGE: &'static str = "Invalid IBAN";
    pub const COPY_IBAN: &'static str = "Copy IBAN";
    pub const COPIED_CLEARS_20S: &'static str = "Copied · clears in 20s";
    pub const REMAINING_BALANCE: &'static str = "Remaining Balance";
    pub const TOTAL_PRINCIPAL: &'static str = "Total Principal";
    pub const MONTHLY_INSTALLMENT: &'static str = "Monthly Installment";
    pub const PAYOFF_PROGRESS: &'static str = "Payoff Progress";
    pub const NO_DEBTS_CONFIGURED: &'static str = "No debt obligations recorded yet";

    pub const EDIT_SALARY_AND_PAYDAY: &'static str = "Edit Salary and Payday";
    pub const SAVE_ENCRYPTED_SNAPSHOT: &'static str = "Save Encrypted Snapshot";
    pub const EXPORT_CYCLE_CSV: &'static str = "Export Cycle CSV";
    pub const SECONDARY_PROFILE: &'static str = "Secondary Profile PIN";
    pub const SECONDARY_PROFILE_SUBTITLE: &'static str = "Separate workspace ledger";
    pub const CONFIGURE_SECONDARY_PIN: &'static str = "Configure Secondary Profile PIN";
    pub const REMOVE_SECONDARY_PIN: &'static str = "Remove Secondary Profile PIN";
    pub const PRIVACY_VEIL_UNFOCUS: &'static str = "Privacy Veil on Focus Loss";
    pub const LOCAL_GUARD_LOG: &'static str = "Local Guard Log";
    pub const DISMISS_NOTICE: &'static str = "Dismiss Notice";
    pub const NO_GUARD_INCIDENTS: &'static str =
        "No external local cache access events recorded";
    pub const ZERO_NETWORK_BADGE: &'static str = "100% Offline · Zero Network Access";
    pub const NTFS_USER_ONLY_BADGE: &'static str = "NTFS User Isolated";
    pub const SQLCIPHER_BADGE: &'static str = "SQLCipher AES 256";

    pub const CSV_HEADER_TYPE: &'static str = "Record Type";
    pub const CSV_HEADER_TITLE: &'static str = "Title";
    pub const CSV_HEADER_CATEGORY: &'static str = "Category";
    pub const CSV_HEADER_DATE: &'static str = "Date";
    pub const CSV_HEADER_STATUS: &'static str = "Status";
    pub const CSV_HEADER_AMOUNT: &'static str = "Amount";

    /// Returns all constant copy strings for automated verification.
    pub const fn all_constants() -> &'static [&'static str] {
        &[
            Self::APP_NAME,
            Self::APP_SHORT_NAME,
            Self::ADD_SINGLE_EXPENSE,
            Self::MANAGE_SUBSCRIPTIONS,
            Self::COMBINED_LAYOUT,
            Self::GROUPED_LAYOUT,
            Self::SELECT_BACKUP_FOLDER,
            Self::NO_FOLDER_SELECTED,
            Self::NO_SINGLE_EXPENSES_RECORDED,
            Self::OFFLINE_VAULT_SAVED_LOCALLY,
            Self::CAPTURE_SHIELD_ACTIVE,
            Self::CAPTURE_SHIELD_INACTIVE,
            Self::LOCAL_GUARD_NOTICE,
            Self::NAV_DASHBOARD,
            Self::NAV_SUBSCRIPTIONS,
            Self::NAV_SINGLE_EXPENSES,
            Self::NAV_DEBTS,
            Self::NAV_LOCAL_VAULT,
            Self::LOCK_VAULT,
            Self::UNLOCK_LOCAL_VAULT,
            Self::CREATE_LOCAL_VAULT,
            Self::ENTER_PIN,
            Self::CONFIRM_PIN,
            Self::INITIAL_NET_SALARY,
            Self::PAYDAY_ANCHOR_DAY,
            Self::CURRENCY_CODE,
            Self::UNLOCK_BUTTON,
            Self::INITIALIZE_VAULT,
            Self::PORTABLE_MODE_ACTIVE,
            Self::STANDARD_LOCAL_MODE,
            Self::CYCLE_NET_SALARY,
            Self::PRIOR_CARRYOVER,
            Self::COMMITTED_OUTFLOWS,
            Self::AVAILABLE_NEXT_CYCLE,
            Self::CYCLE_PROGRESS,
            Self::SETTLED_ITEMS,
            Self::PREVIOUS_CYCLE,
            Self::NEXT_CYCLE,
            Self::CURRENT_CYCLE,
            Self::PRIOR_CYCLE_PREVIEW,
            Self::FILTER_ALL_ITEMS,
            Self::FILTER_OPEN_ITEMS,
            Self::FILTER_PAID_ITEMS,
            Self::STATUS_OPEN,
            Self::STATUS_PAID,
            Self::STATE_ACTIVE,
            Self::STATE_PAUSED,
            Self::SEARCH_PLACEHOLDER,
            Self::ADD_SUBSCRIPTION,
            Self::EDIT_SUBSCRIPTION,
            Self::EDIT_SINGLE_EXPENSE,
            Self::NEW_CATEGORY,
            Self::RENAME_LABEL,
            Self::DELETE_LABEL,
            Self::SAVE_CHANGES,
            Self::CANCEL_LABEL,
            Self::NO_SUBSCRIPTIONS_CONFIGURED,
            Self::NO_CATEGORIES_CONFIGURED,
            Self::DEBT_ONBOARDING_PROMPT,
            Self::DEBT_ENABLE_BUTTON,
            Self::DEBT_KEEP_HIDDEN_BUTTON,
            Self::ADD_DEBT_OBLIGATION,
            Self::EDIT_DEBT_OBLIGATION,
            Self::CREDITOR_NAME,
            Self::IBAN_LABEL,
            Self::IBAN_VALID_BADGE,
            Self::IBAN_INVALID_BADGE,
            Self::COPY_IBAN,
            Self::COPIED_CLEARS_20S,
            Self::REMAINING_BALANCE,
            Self::TOTAL_PRINCIPAL,
            Self::MONTHLY_INSTALLMENT,
            Self::PAYOFF_PROGRESS,
            Self::NO_DEBTS_CONFIGURED,
            Self::EDIT_SALARY_AND_PAYDAY,
            Self::SAVE_ENCRYPTED_SNAPSHOT,
            Self::EXPORT_CYCLE_CSV,
            Self::SECONDARY_PROFILE,
            Self::SECONDARY_PROFILE_SUBTITLE,
            Self::CONFIGURE_SECONDARY_PIN,
            Self::REMOVE_SECONDARY_PIN,
            Self::PRIVACY_VEIL_UNFOCUS,
            Self::LOCAL_GUARD_LOG,
            Self::DISMISS_NOTICE,
            Self::NO_GUARD_INCIDENTS,
            Self::ZERO_NETWORK_BADGE,
            Self::NTFS_USER_ONLY_BADGE,
            Self::SQLCIPHER_BADGE,
            Self::CSV_HEADER_TYPE,
            Self::CSV_HEADER_TITLE,
            Self::CSV_HEADER_CATEGORY,
            Self::CSV_HEADER_DATE,
            Self::CSV_HEADER_STATUS,
            Self::CSV_HEADER_AMOUNT,
        ]
    }
}
