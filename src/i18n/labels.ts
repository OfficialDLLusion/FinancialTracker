// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Localized replacements for the English labels the Rust backend sends
// (`status_label`, `state_label`, `cadence_label`, `billing_day_label`, ...).

import type { BillingCadence, PaymentStatus } from "../bindings";
import type { UiStrings } from "../strings";

export function paymentStatusLabel(t: UiStrings, status: PaymentStatus): string {
  return status === "Paid" ? t.paidStatus : t.openStatus;
}

export function cadenceLabel(t: UiStrings, cadence: BillingCadence): string {
  return cadence === "Yearly" ? t.cadenceYearly : t.cadenceMonthly;
}

export function subscriptionStateLabel(t: UiStrings, active: boolean): string {
  return active ? t.activeLabel : t.pausedLabel;
}

export function billingDayLabel(t: UiStrings, day: number): string {
  return `${t.billingDayPrefix} ${String(day).padStart(2, "0")}`;
}

/** "3 of 7 paid · 42 %" style progress text without backend English. */
export function settledSummaryLabel(t: UiStrings, settled: number, total: number, percent: number): string {
  return `${settled} ${t.ofConnector} ${total} ${t.paidSuffix} · ${percent}%`;
}

/** Fills `{n}` style placeholders. */
export function fillTemplate(template: string, values: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (_, key: string) =>
    values[key] !== undefined ? String(values[key]) : `{${key}}`
  );
}
