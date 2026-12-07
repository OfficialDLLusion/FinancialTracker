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

use crate::debt::DebtObligation;
use crate::entities::{OneTimeExpense, PaymentStatus, Subscription};
use crate::payday::BillingCycle;

/// Deterministic financial summary for a single billing cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PeriodSnapshot {
    pub cycle_index: i32,
    pub previous_carryover_cents: i64,
    pub salary_cents: i64,
    pub subscriptions_total_cents: i64,
    pub single_expenses_total_cents: i64,
    pub debt_installments_total_cents: i64,
    pub total_committed_cents: i64,
    pub total_paid_cents: i64,
    pub settled_count: u32,
    pub total_item_count: u32,
    pub available_for_next_cycle_cents: i64,
}

/// Pure stack allocated rollover engine using exact base 10 integer cents.
pub struct MonthlyRollover;

impl MonthlyRollover {
    /// Computes the exact `PeriodSnapshot` for `cycle_index` with zero heap allocations.
    ///
    /// Yearly subscriptions always count with their monthly equivalent here. Use
    /// [`MonthlyRollover::compute_snapshot_for_cycle`] to honour yearly billing months.
    pub fn compute_snapshot(
        cycle_index: i32,
        previous_carryover_cents: i64,
        salary_cents: i64,
        subscriptions: &[Subscription],
        expenses: &[OneTimeExpense],
        debts: &[DebtObligation],
    ) -> PeriodSnapshot {
        Self::compute_with(
            cycle_index,
            previous_carryover_cents,
            salary_cents,
            subscriptions,
            expenses,
            debts,
            |sub| Some(sub.monthly_equivalent_cents()),
        )
    }

    /// Computes the `PeriodSnapshot` for `cycle`, charging yearly subscriptions with a billing
    /// month only in the cycle that contains their billing date (full yearly amount).
    pub fn compute_snapshot_for_cycle(
        cycle: &BillingCycle,
        previous_carryover_cents: i64,
        salary_cents: i64,
        subscriptions: &[Subscription],
        expenses: &[OneTimeExpense],
        debts: &[DebtObligation],
    ) -> PeriodSnapshot {
        Self::compute_with(
            cycle.cycle_index,
            previous_carryover_cents,
            salary_cents,
            subscriptions,
            expenses,
            debts,
            |sub| sub.charge_for_cycle(cycle),
        )
    }

    fn compute_with<F>(
        cycle_index: i32,
        previous_carryover_cents: i64,
        salary_cents: i64,
        subscriptions: &[Subscription],
        expenses: &[OneTimeExpense],
        debts: &[DebtObligation],
        sub_charge: F,
    ) -> PeriodSnapshot
    where
        F: Fn(&Subscription) -> Option<i64>,
    {
        let mut subscriptions_total_cents: i64 = 0;
        let mut single_expenses_total_cents: i64 = 0;
        let mut debt_installments_total_cents: i64 = 0;
        let mut total_paid_cents: i64 = 0;
        let mut settled_count: u32 = 0;
        let mut total_item_count: u32 = 0;

        for sub in subscriptions {
            if !sub.active || sub.created_cycle_index > cycle_index {
                continue;
            }
            let Some(charge_cents) = sub_charge(sub) else {
                continue;
            };
            subscriptions_total_cents = subscriptions_total_cents.saturating_add(charge_cents);
            total_item_count = total_item_count.saturating_add(1);
            if sub.payment_status == PaymentStatus::Paid {
                total_paid_cents = total_paid_cents.saturating_add(charge_cents);
                settled_count = settled_count.saturating_add(1);
            }
        }

        for exp in expenses {
            if exp.cycle_index != cycle_index {
                continue;
            }
            single_expenses_total_cents =
                single_expenses_total_cents.saturating_add(exp.amount_cents);
            total_item_count = total_item_count.saturating_add(1);
            if exp.payment_status == PaymentStatus::Paid {
                total_paid_cents = total_paid_cents.saturating_add(exp.amount_cents);
                settled_count = settled_count.saturating_add(1);
            }
        }

        for debt in debts {
            if !debt.active || debt.created_cycle_index > cycle_index {
                continue;
            }
            let charge_cents = debt.cycle_charge_cents();
            match debt.payment_status {
                PaymentStatus::Paid => {
                    debt_installments_total_cents =
                        debt_installments_total_cents.saturating_add(charge_cents);
                    total_paid_cents = total_paid_cents.saturating_add(charge_cents);
                    settled_count = settled_count.saturating_add(1);
                    total_item_count = total_item_count.saturating_add(1);
                }
                PaymentStatus::Open => {
                    if charge_cents > 0 {
                        debt_installments_total_cents =
                            debt_installments_total_cents.saturating_add(charge_cents);
                        total_item_count = total_item_count.saturating_add(1);
                    }
                }
            }
        }

        let total_committed_cents = subscriptions_total_cents
            .saturating_add(single_expenses_total_cents)
            .saturating_add(debt_installments_total_cents);

        let available_for_next_cycle_cents = previous_carryover_cents
            .saturating_add(salary_cents)
            .saturating_sub(total_committed_cents);

        PeriodSnapshot {
            cycle_index,
            previous_carryover_cents,
            salary_cents,
            subscriptions_total_cents,
            single_expenses_total_cents,
            debt_installments_total_cents,
            total_committed_cents,
            total_paid_cents,
            settled_count,
            total_item_count,
            available_for_next_cycle_cents,
        }
    }
}
