// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { CategoryScope, commands, DashboardBootstrapPayload_Serialize } from "../bindings";
import { formatCalendarDateSlash, unwrapCommand } from "./client";

/**
 * Neutral sample entries, created only when the user ticks "Add sample entries" during setup.
 * They are clearly marked as examples so they can be recognised and deleted later.
 * Titles avoid dash characters (the domain rejects them) and stay under 160 characters.
 */
const SAMPLE_CATEGORIES: { title: string; color: string; scope: CategoryScope }[] = [
  { title: "Examples", color: "#53B4F0", scope: "Subscriptions" },
  { title: "Examples", color: "#E8A94F", scope: "SingleExpenses" },
  { title: "Examples", color: "#A88BFA", scope: "Debts" },
];

const SAMPLE_SUBSCRIPTIONS = [
  { title: "Example · Music streaming", amount: "10,99", day: 1 },
  { title: "Example · Mobile phone plan", amount: "15,00", day: 20 },
];

const SAMPLE_EXPENSES = [
  { title: "Example · Groceries", amount: "42,50" },
  { title: "Example · Cinema tickets", amount: "18,00" },
];

const SAMPLE_DEBTS = [
  {
    creditor: "Example · Laptop installment plan",
    principal: "600,00",
    installment: "50,00",
    paid: "100,00",
  },
];

function findCategoryId(
  dash: DashboardBootstrapPayload_Serialize,
  title: string,
  scope: CategoryScope
): string | null {
  const hit = dash.categories.find(
    (c) => c.scope === scope && c.title.trim().toLowerCase() === title.toLowerCase()
  );
  return hit ? hit.id : null;
}

/** Seeds the sample data into the freshly created vault and returns the final dashboard. */
export async function seedSampleData(
  initial: DashboardBootstrapPayload_Serialize
): Promise<DashboardBootstrapPayload_Serialize> {
  let dash = initial;
  const catIds: Partial<Record<CategoryScope, string>> = {};

  for (const cat of SAMPLE_CATEGORIES) {
    let id = findCategoryId(dash, cat.title, cat.scope);
    if (!id) {
      dash = await unwrapCommand(
        commands.upsertCategory(
          { id: null, title: cat.title, color_token: cat.color, scope: cat.scope },
          0
        )
      );
      id = findCategoryId(dash, cat.title, cat.scope);
    }
    if (id) catIds[cat.scope] = id;
  }

  const subCat = catIds.Subscriptions;
  if (subCat) {
    for (const s of SAMPLE_SUBSCRIPTIONS) {
      dash = await unwrapCommand(
        commands.upsertSubscription(
          {
            id: null,
            title: s.title,
            amount_raw: s.amount,
            cadence: "Monthly",
            billing_day: s.day,
            category_id: subCat,
            active: true,
          },
          0
        )
      );
    }
  }

  const expCat = catIds.SingleExpenses;
  if (expCat) {
    const today = dash.cycle_header.today_date;
    for (const e of SAMPLE_EXPENSES) {
      dash = await unwrapCommand(
        commands.upsertSingleExpense(
          {
            id: null,
            title: e.title,
            amount_raw: e.amount,
            occurred_date: today,
            occurred_on: formatCalendarDateSlash(today),
            category_id: expCat,
            payment_status: "Open",
          },
          0
        )
      );
    }
  }

  const debtCat = catIds.Debts;
  if (debtCat) {
    for (const d of SAMPLE_DEBTS) {
      dash = await unwrapCommand(
        commands.upsertDebtObligation(
          {
            id: null,
            creditor_name: d.creditor,
            iban_raw: null,
            category_id: debtCat,
            total_principal_raw: d.principal,
            monthly_installment_raw: d.installment,
            initial_paid_raw: d.paid,
            active: true,
          },
          0
        )
      );
    }
  }

  return dash;
}
