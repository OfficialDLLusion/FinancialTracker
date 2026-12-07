// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use rusqlite_migration::{Migrations, M};

const V1_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS vault_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS salary_schedule (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    base_net_salary_cents INTEGER NOT NULL,
    currency_code TEXT NOT NULL,
    payday_day INTEGER NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    color_token TEXT NOT NULL,
    scope TEXT NOT NULL,
    sort_rank TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS subscriptions (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    billing_day INTEGER NOT NULL,
    category_id TEXT NOT NULL REFERENCES categories(id),
    active INTEGER NOT NULL,
    created_cycle_index INTEGER NOT NULL,
    sort_rank TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS subscription_cycle_payments (
    subscription_id TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
    cycle_index INTEGER NOT NULL,
    payment_status TEXT NOT NULL,
    paid_at TEXT,
    PRIMARY KEY (subscription_id, cycle_index)
);

CREATE TABLE IF NOT EXISTS one_time_expenses (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    occurred_on TEXT NOT NULL,
    cycle_index INTEGER NOT NULL,
    category_id TEXT NOT NULL REFERENCES categories(id),
    payment_status TEXT NOT NULL,
    sort_rank TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS debt_obligations (
    id TEXT PRIMARY KEY,
    creditor_name TEXT NOT NULL,
    iban_electronic TEXT,
    category_id TEXT NOT NULL REFERENCES categories(id),
    total_principal_cents INTEGER NOT NULL,
    monthly_installment_cents INTEGER NOT NULL,
    initial_paid_cents INTEGER NOT NULL,
    active INTEGER NOT NULL,
    created_cycle_index INTEGER NOT NULL,
    sort_rank TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS debt_cycle_payments (
    debt_id TEXT NOT NULL REFERENCES debt_obligations(id) ON DELETE CASCADE,
    cycle_index INTEGER NOT NULL,
    payment_status TEXT NOT NULL,
    amount_paid_cents INTEGER NOT NULL,
    paid_at TEXT,
    PRIMARY KEY (debt_id, cycle_index)
);

CREATE TABLE IF NOT EXISTS cycle_checkpoints (
    cycle_index INTEGER PRIMARY KEY,
    previous_carryover_cents INTEGER NOT NULL,
    salary_cents INTEGER NOT NULL,
    subscriptions_total_cents INTEGER NOT NULL,
    single_expenses_total_cents INTEGER NOT NULL,
    debt_installments_total_cents INTEGER NOT NULL,
    total_committed_cents INTEGER NOT NULL,
    total_paid_cents INTEGER NOT NULL,
    settled_count INTEGER NOT NULL,
    total_item_count INTEGER NOT NULL,
    available_for_next_cycle_cents INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_categories_scope_rank
    ON categories (scope, sort_rank);

CREATE INDEX IF NOT EXISTS idx_subscriptions_category_rank
    ON subscriptions (category_id, sort_rank);

CREATE INDEX IF NOT EXISTS idx_subscriptions_cycle_rank
    ON subscriptions (created_cycle_index, sort_rank);

CREATE INDEX IF NOT EXISTS idx_one_time_expenses_cycle_rank
    ON one_time_expenses (cycle_index, sort_rank);

CREATE INDEX IF NOT EXISTS idx_one_time_expenses_category_rank
    ON one_time_expenses (category_id, sort_rank);

CREATE INDEX IF NOT EXISTS idx_debt_obligations_category_rank
    ON debt_obligations (category_id, sort_rank);

CREATE INDEX IF NOT EXISTS idx_debt_obligations_cycle_rank
    ON debt_obligations (created_cycle_index, sort_rank);
"#;

const V2_SCHEMA: &str = r#"
ALTER TABLE subscriptions ADD COLUMN billing_cadence TEXT NOT NULL DEFAULT 'Monthly';
DELETE FROM cycle_checkpoints;
"#;

/// V3: history so that edits only apply from the chosen cycle onward.
///
/// * `salary_history`: net salary per effective cycle (latest entry `<=` cycle wins).
/// * `subscription_revisions`: amount, cadence, billing day/month and paused state per
///   effective cycle. Without a revision the base row in `subscriptions` applies.
/// * `subscriptions.ended_cycle_index`: a subscription deleted "from cycle X" keeps its
///   history before X (exclusive end).
/// * `subscriptions.billing_month`: billing month for yearly subscriptions.
const V3_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS salary_history (
    effective_cycle_index INTEGER PRIMARY KEY,
    base_net_salary_cents INTEGER NOT NULL
);

ALTER TABLE subscriptions ADD COLUMN billing_month INTEGER;
ALTER TABLE subscriptions ADD COLUMN ended_cycle_index INTEGER;

CREATE TABLE IF NOT EXISTS subscription_revisions (
    subscription_id TEXT NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
    effective_cycle_index INTEGER NOT NULL,
    amount_cents INTEGER NOT NULL,
    billing_cadence TEXT NOT NULL,
    billing_day INTEGER NOT NULL,
    billing_month INTEGER,
    active INTEGER NOT NULL,
    PRIMARY KEY (subscription_id, effective_cycle_index)
);
"#;

/// V4: contracts with notice periods. Only adds tables, existing rows stay untouched.
const V4_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS contracts (
    id TEXT PRIMARY KEY,
    source_key TEXT UNIQUE,
    title TEXT NOT NULL,
    provider TEXT NOT NULL,
    provider_address TEXT NOT NULL,
    customer_number TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    interval_months INTEGER NOT NULL,
    start_date TEXT,
    term_months INTEGER NOT NULL,
    renewal_months INTEGER NOT NULL,
    notice_value INTEGER NOT NULL,
    notice_unit TEXT NOT NULL,
    remind_days INTEGER NOT NULL,
    kept_deadline TEXT,
    cancelled_on TEXT,
    ends_on TEXT
);

CREATE TABLE IF NOT EXISTS contract_ignores (
    source_key TEXT PRIMARY KEY
);
"#;

/// Schema version reached after all migrations.
pub const LATEST_SCHEMA_VERSION: i64 = 4;

/// Returns the versioned SQLCipher schema migrations for FiT.
pub fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(V1_SCHEMA),
        M::up(V2_SCHEMA),
        M::up(V3_SCHEMA),
        M::up(V4_SCHEMA),
    ])
}
