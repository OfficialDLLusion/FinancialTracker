// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  CategoryScope,
  CategoryView,
  DashboardBootstrapPayload_Serialize,
  DebtObligationView_Serialize,
  ExportResultView,
  ItemKind,
  PaymentStatus,
  RankEntityKind,
  RenameEntityKind,
  SingleExpenseView,
  SubscriptionView_Serialize,
  UpsertCategoryInput_Deserialize,
  UpsertExpenseInput_Deserialize,
  UpsertSubscriptionInput_Deserialize,
} from "../bindings";
import {
  blockMinusKeyDown,
  centsToEuInput,
  detectClampedPayday,
  formatCalendarDateSlash,
  formatCentsClient,
  parseDecimalToCentsClient,
  resolveCategoryColor,
  sanitizeCurrencyInput,
  sanitizeDashFree,
  sanitizeLiveTextInput,
  stripLeadingPlus,
  todayCalendarDate,
} from "../api/client";
import { CategoryManagerButton } from "../components/CategoryManagerPopover";
import { CategoryPicker } from "../components/CategoryPicker";
import { ContextMenuEntry, useContextMenu } from "../components/ContextMenu";
import {
  AlertTriangleIcon,
  CheckIcon,
  ChevronDownIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  CopyIcon,
  DragGripIcon,
  EditIcon,
  InfoIcon,
  PlusIcon,
  RenameIcon,
  SparkleCheckIcon,
  TrashIcon,
} from "../components/Icons";
import { BudgetVisual } from "../components/DesignVisuals";
import { InlineEditableText } from "../components/InlineEditableText";
import { DragItemMeta, usePointerDrag } from "../components/usePointerDrag";
import { useI18n } from "../i18n";
import {
  billingDayLabel,
  cadenceLabel,
  paymentStatusLabel,
  subscriptionStateLabel,
} from "../i18n/labels";
import { useThemeAndLayout } from "../theme/themes";
import { SettingsView } from "./SettingsView";

export interface SimpleSinglePageViewProps {
  payload: DashboardBootstrapPayload_Serialize;
  cycleOffset: number;
  autoLockMinutes: number;
  onChangeAutoLockMinutes: (minutes: number) => void;
  onWithNativeDialogPaused: <T>(fn: () => Promise<T>) => Promise<T>;
  onChangeCycleOffset: (nextOffset: number) => void | Promise<void>;
  onOpenEntryModal: (tab: "expense" | "subscription" | "debt" | "income") => void;
  onUpsertExpense: (input: UpsertExpenseInput_Deserialize) => Promise<void>;
  ensureCategoryInScope: (chosenId: string, scope: CategoryScope) => Promise<string>;
  onEditExpense: (exp: SingleExpenseView) => void;
  onDeleteExpense: (id: string) => Promise<void>;
  onUpsertSubscription: (input: UpsertSubscriptionInput_Deserialize) => Promise<void>;
  onEditSubscription: (sub: SubscriptionView_Serialize) => void;
  onDeleteSubscription: (id: string) => Promise<void>;
  onMarkDueSubscriptionsPaid: () => Promise<void>;
  onEditDebt: (debt: DebtObligationView_Serialize) => void;
  onDeleteDebt: (id: string) => Promise<void>;
  onCopyIban: (debtId: string) => Promise<void>;
  onTogglePaid: (kind: ItemKind, id: string, cycleIndex: number) => Promise<void>;
  onMoveRank: (
    entityKind: RankEntityKind,
    id: string,
    targetCategoryId: string | null,
    prevRank: string | null,
    nextRank: string | null
  ) => Promise<void>;
  onRenameInline: (entityKind: RenameEntityKind, id: string, newTitle: string) => Promise<void>;
  onUpsertCategory: (input: UpsertCategoryInput_Deserialize) => Promise<string | void>;
  onDeleteCategory: (id: string, reassignToCategoryId?: string | null) => Promise<void>;
  onUpdatePreferences: (backupFolder: string | null, privacyBlur: boolean) => Promise<void>;
  onSetAllowScreenCapture: (allow: boolean) => Promise<void>;
  onUpsertBackupTarget: (
    input: Parameters<typeof SettingsView>[0]["onUpsertBackupTarget"] extends (a: infer A) => unknown
      ? A
      : never
  ) => Promise<void>;
  onDeleteBackupTarget: (id: string) => Promise<void>;
  onTriggerBackupTarget: (id: string) => Promise<void>;
  onTriggerAllBackupTargets: () => Promise<void>;
  onOpenDeleteLocalFilesModal: () => void;
  onConfigureSecondaryPin: (primaryPin: string, secondaryPin: string) => Promise<void>;
  onRemoveSecondaryPin: (primaryPin: string) => Promise<void>;
  onChangePrimaryPin: (oldPin: string, newPin: string) => Promise<void>;
  onSetOpeningBalance: (cents: number) => Promise<void>;
  onExportEncryptedBackup: (folder: string, backupPin: string) => Promise<ExportResultView>;
  onExportCycleCsv: (filePath: string) => Promise<ExportResultView>;
  onDismissGuardNotice: () => Promise<void>;
  onOpenGuardLog: () => Promise<void>;
  onLoadGuardLog: Parameters<typeof SettingsView>[0]["onLoadGuardLog"];
  /** Zusätzliche Knöpfe in der Kopfzeile, z. B. Verträge. */
  topbarExtra?: React.ReactNode;
}

// ---- Resizable split between the left (Fixkosten & Schulden) and right (Einmalausgaben) column ----
const SPLIT_STORAGE_KEY = "fit_simple_split_pct_v2";
export const SIMPLE_SPLIT_DEFAULT_PCT = 44;
const SPLIT_MIN_PCT = 30;
const SPLIT_MAX_PCT = 68;
const SPLIT_MIN_LEFT_PX = 424;
const SPLIT_MIN_RIGHT_PX = 414;

function loadSplitPct(): number {
  try {
    const raw = window.localStorage.getItem(SPLIT_STORAGE_KEY);
    const parsed = raw === null ? Number.NaN : Number.parseFloat(raw);
    if (Number.isFinite(parsed)) {
      return Math.min(SPLIT_MAX_PCT, Math.max(SPLIT_MIN_PCT, parsed));
    }
  } catch {
    // ignore
  }
  return SIMPLE_SPLIT_DEFAULT_PCT;
}

function saveSplitPct(pct: number): void {
  try {
    window.localStorage.setItem(SPLIT_STORAGE_KEY, pct.toFixed(2));
  } catch {
    // ignore
  }
}

function clampSplitPct(pct: number, gridWidth: number): number {
  const minPct = gridWidth > 0 ? Math.max(SPLIT_MIN_PCT, (SPLIT_MIN_LEFT_PX / gridWidth) * 100) : SPLIT_MIN_PCT;
  const maxPct =
    gridWidth > 0 ? Math.min(SPLIT_MAX_PCT, 100 - (SPLIT_MIN_RIGHT_PX / gridWidth) * 100) : SPLIT_MAX_PCT;
  if (maxPct <= minPct) return Math.min(SPLIT_MAX_PCT, Math.max(SPLIT_MIN_PCT, pct));
  return Math.min(maxPct, Math.max(minPct, pct));
}

type DropClass = "" | "drop-before" | "drop-after";

export const SimpleSinglePageView: React.FC<SimpleSinglePageViewProps> = ({
  payload,
  cycleOffset,
  autoLockMinutes,
  onChangeAutoLockMinutes,
  onWithNativeDialogPaused,
  onChangeCycleOffset,
  onOpenEntryModal,
  onUpsertExpense,
  ensureCategoryInScope,
  onEditExpense,
  onDeleteExpense,
  onUpsertSubscription,
  onEditSubscription,
  onDeleteSubscription,
  onMarkDueSubscriptionsPaid,
  onEditDebt,
  onDeleteDebt,
  onCopyIban,
  onTogglePaid,
  onMoveRank,
  onRenameInline,
  onUpsertCategory,
  onDeleteCategory,
  onUpdatePreferences,
  onSetAllowScreenCapture,
  onUpsertBackupTarget,
  onDeleteBackupTarget,
  onTriggerBackupTarget,
  onTriggerAllBackupTargets,
  onOpenDeleteLocalFilesModal,
  onConfigureSecondaryPin,
  onRemoveSecondaryPin,
  onChangePrimaryPin,
  onSetOpeningBalance,
  onExportEncryptedBackup,
  onExportCycleCsv,
  onDismissGuardNotice,
  onOpenGuardLog,
  topbarExtra,
  onLoadGuardLog,
}) => {
  const { t, isRtl, formatDate, formatCycleRange, formatCycleLabel } = useI18n();
  const { design } = useThemeAndLayout();
  const ctx = useContextMenu();

  const [searchQuery, setSearchQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "open" | "paid">("all");
  const [categoryFilter, setCategoryFilter] = useState<string>("all");
  const [groupExpensesByCat, setGroupExpensesByCat] = useState(false);
  const [debtsCollapsed, setDebtsCollapsed] = useState(false);
  const [priorPopoverOpen, setPriorPopoverOpen] = useState(false);
  const priorPopoverRef = useRef<HTMLDivElement>(null);
  const priorTriggerRef = useRef<HTMLButtonElement>(null);
  const [settingsDrawerOpen, setSettingsDrawerOpen] = useState(false);
  const [copiedDebtId, setCopiedDebtId] = useState<string | null>(null);
  const [renameTriggers, setRenameTriggers] = useState<Record<string, number>>({});
  const [selectedRowKey, setSelectedRowKey] = useState<string | null>(null);
  const [rowError, setRowError] = useState<string | null>(null);

  const {
    cycle_header,
    rollover_strip,
    prior_cycle_preview,
    categories,
    expenses,
    subscriptions,
    debts,
    salary_schedule,
    guard_notice,
  } = payload;

  const expenseCategories = useMemo(
    () => categories.filter((c) => c.scope === "SingleExpenses"),
    [categories]
  );
  const subCategories = useMemo(
    () => categories.filter((c) => c.scope === "Subscriptions"),
    [categories]
  );

  // ---------------- Resizable split ----------------
  const gridRef = useRef<HTMLDivElement>(null);
  const [splitPct, setSplitPct] = useState<number>(loadSplitPct);
  const [splitDragging, setSplitDragging] = useState(false);
  const splitPctRef = useRef(splitPct);
  splitPctRef.current = splitPct;

  const pctFromClientX = useCallback(
    (clientX: number): number | null => {
      const grid = gridRef.current;
      if (!grid) return null;
      const rect = grid.getBoundingClientRect();
      if (rect.width <= 0) return null;
      const offset = isRtl ? rect.right - clientX : clientX - rect.left;
      return clampSplitPct((offset / rect.width) * 100, rect.width);
    },
    [isRtl]
  );

  const commitSplit = useCallback((pct: number) => {
    const grid = gridRef.current;
    const clamped = clampSplitPct(pct, grid?.getBoundingClientRect().width ?? 0);
    setSplitPct(clamped);
    saveSplitPct(clamped);
  }, []);

  const handleSplitPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setSplitDragging(true);
  };

  const handleSplitPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!splitDragging) return;
    const next = pctFromClientX(e.clientX);
    if (next !== null) setSplitPct(next);
  };

  const handleSplitPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!splitDragging) return;
    setSplitDragging(false);
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    saveSplitPct(splitPctRef.current);
  };

  const handleSplitKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 5 : 2;
    const towardsStart = isRtl ? "ArrowRight" : "ArrowLeft";
    const towardsEnd = isRtl ? "ArrowLeft" : "ArrowRight";
    if (e.key === towardsStart) {
      e.preventDefault();
      commitSplit(splitPct - step);
    } else if (e.key === towardsEnd) {
      e.preventDefault();
      commitSplit(splitPct + step);
    } else if (e.key === "Home") {
      e.preventDefault();
      commitSplit(SPLIT_MIN_PCT);
    } else if (e.key === "End") {
      e.preventDefault();
      commitSplit(SPLIT_MAX_PCT);
    } else if (e.key === "Enter") {
      e.preventDefault();
      commitSplit(SIMPLE_SPLIT_DEFAULT_PCT);
    }
  };

  // Keep the split valid when the window shrinks.
  useEffect(() => {
    const grid = gridRef.current;
    if (!grid) return;
    const obs = new ResizeObserver(() => {
      const width = grid.getBoundingClientRect().width;
      setSplitPct((prev) => clampSplitPct(prev, width));
    });
    obs.observe(grid);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
    const onReset = () => setSplitPct(SIMPLE_SPLIT_DEFAULT_PCT);
    window.addEventListener("fit://local-storage-reset", onReset);
    return () => window.removeEventListener("fit://local-storage-reset", onReset);
  }, []);

  // Inline quick-add state for One-Time Expenses (Name | Kategorie | Preis)
  const [expTitle, setExpTitle] = useState("");
  const [expCategoryId, setExpCategoryId] = useState<string>(expenseCategories[0]?.id ?? "");
  const [expAmount, setExpAmount] = useState("");
  const [expStatus, setExpStatus] = useState<PaymentStatus>("Open");
  const [expSaving, setExpSaving] = useState(false);
  const [expError, setExpError] = useState<string | null>(null);
  const expTitleRef = useRef<HTMLInputElement>(null);

  // Inline quick-add state for Subscriptions (Abos)
  const [subTitle, setSubTitle] = useState("");
  const [subCategoryId, setSubCategoryId] = useState<string>(subCategories[0]?.id ?? "");
  const [subAmount, setSubAmount] = useState("");
  const [subSaving, setSubSaving] = useState(false);
  const [subError, setSubError] = useState<string | null>(null);
  const subTitleRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!expenseCategories.some((c) => c.id === expCategoryId)) {
      setExpCategoryId(expenseCategories[0]?.id ?? "");
    }
  }, [expenseCategories, expCategoryId]);

  useEffect(() => {
    if (!subCategories.some((c) => c.id === subCategoryId)) {
      setSubCategoryId(subCategories[0]?.id ?? "");
    }
  }, [subCategories, subCategoryId]);

  useEffect(() => {
    if (categoryFilter !== "all" && !categories.some((c) => c.id === categoryFilter)) {
      setCategoryFilter("all");
    }
  }, [categories, categoryFilter]);

  useEffect(() => {
    if (!settingsDrawerOpen && !priorPopoverOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSettingsDrawerOpen(false);
        setPriorPopoverOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [settingsDrawerOpen, priorPopoverOpen]);

  useEffect(() => {
    if (!priorPopoverOpen) return;
    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as Node | null;
      if (
        target &&
        !priorPopoverRef.current?.contains(target) &&
        !priorTriggerRef.current?.contains(target)
      ) {
        setPriorPopoverOpen(false);
      }
    };
    window.addEventListener("pointerdown", onPointerDown);
    return () => window.removeEventListener("pointerdown", onPointerDown);
  }, [priorPopoverOpen]);

  const currency = salary_schedule.currency_code;
  const fmt = (cents: number) => formatCentsClient(cents, currency, false);

  const clampedDay = useMemo(
    () => detectClampedPayday(salary_schedule.payday_day, cycle_header.start_date),
    [salary_schedule.payday_day, cycle_header.start_date]
  );

  // Compute Paid | Open | Free (Bezahlt | Offen | Frei) + item counts
  const {
    paidCents,
    openCents,
    freeCents,
    paidCount,
    openCount,
    totalItemCount,
    fixedMonthlyCents,
    barPaidPct,
    barOpenPct,
    barFreePct,
  } = useMemo(() => {
    let paid = 0;
    let open = 0;
    let pCount = 0;
    let oCount = 0;
    for (const e of expenses) {
      if (e.payment_status === "Paid") {
        paid += e.amount_cents;
        pCount += 1;
      } else {
        open += e.amount_cents;
        oCount += 1;
      }
    }
    for (const s of subscriptions) {
      if (!s.active || !s.charged_in_cycle) continue;
      if (s.payment_status === "Paid") {
        paid += s.cycle_charge_cents;
        pCount += 1;
      } else {
        open += s.cycle_charge_cents;
        oCount += 1;
      }
    }
    for (const d of debts) {
      if (!d.active) continue;
      if (d.payment_status === "Paid") {
        paid += d.cycle_charge_cents;
        pCount += 1;
      } else if (d.cycle_charge_cents > 0) {
        open += d.cycle_charge_cents;
        oCount += 1;
      }
    }
    const free = Math.max(0, rollover_strip.available_for_next_cycle_cents);
    const total = Math.max(1, paid + open + free);
    const fixed =
      rollover_strip.subscriptions_total_cents + rollover_strip.debt_installments_total_cents;
    return {
      paidCents: paid,
      openCents: open,
      freeCents: free,
      paidCount: pCount,
      openCount: oCount,
      totalItemCount: expenses.length + subscriptions.length + debts.length,
      fixedMonthlyCents: fixed,
      barPaidPct: `${(paid / total) * 100}%`,
      barOpenPct: `${(open / total) * 100}%`,
      barFreePct: `${(free / total) * 100}%`,
    };
  }, [
    expenses,
    subscriptions,
    debts,
    rollover_strip.available_for_next_cycle_cents,
    rollover_strip.subscriptions_total_cents,
    rollover_strip.debt_installments_total_cents,
  ]);

  const activeCategoryBreakdown = useMemo(() => {
    const nonZero = categories
      .filter((c) => c.subtotal_cents > 0)
      .sort((a, b) => b.subtotal_cents - a.subtotal_cents);
    const total = Math.max(
      1,
      nonZero.reduce((sum, c) => sum + c.subtotal_cents, 0)
    );
    return nonZero.map((c) => ({
      ...c,
      pct: Math.round((c.subtotal_cents / total) * 100),
      color: resolveCategoryColor(c.color_token),
    }));
  }, [categories]);

  const nextUpcomingSub = useMemo(() => {
    const todayOffset = cycle_header.today_day_offset ?? null;
    const candidates = subscriptions
      .filter((s) => s.active && s.charged_in_cycle && s.payment_status === "Open")
      .filter((s) => todayOffset === null || s.cycle_day_offset >= todayOffset || s.is_due)
      .sort((a, b) => a.cycle_day_offset - b.cycle_day_offset);
    const first = candidates[0];
    if (!first) return null;
    const delta = todayOffset === null ? null : first.cycle_day_offset - todayOffset;
    let when: string;
    if (delta === null) when = formatDate(first.occurrence_date);
    else if (delta < 0) when = t.dueNowBadge;
    else if (delta === 0) when = t.upcomingToday;
    else if (delta === 1) when = t.upcomingTomorrow;
    else when = `${t.upcomingInPrefix} ${delta} ${t.upcomingDaysSuffix}`;
    return { sub: first, when, isDue: delta !== null && delta <= 0 };
  }, [subscriptions, cycle_header.today_day_offset, formatDate, t]);

  const q = searchQuery.trim().toLowerCase();

  const matchesStatus = useCallback(
    (ps: "Open" | "Paid") => {
      if (statusFilter === "open") return ps === "Open";
      if (statusFilter === "paid") return ps === "Paid";
      return true;
    },
    [statusFilter]
  );

  const filteredExpenses = useMemo(() => {
    return expenses.filter((e) => {
      if (!matchesStatus(e.payment_status)) return false;
      if (categoryFilter !== "all" && e.category_id !== categoryFilter) return false;
      if (!q) return true;
      return (
        e.title.toLowerCase().includes(q) ||
        e.category_title.toLowerCase().includes(q) ||
        e.amount_formatted.toLowerCase().includes(q)
      );
    });
  }, [expenses, q, matchesStatus, categoryFilter]);

  const filteredSubscriptions = useMemo(() => {
    return subscriptions.filter((s) => {
      if (statusFilter !== "all" && (!s.active || !s.charged_in_cycle)) return false;
      if (!matchesStatus(s.payment_status)) return false;
      if (categoryFilter !== "all" && s.category_id !== categoryFilter) return false;
      if (!q) return true;
      return (
        s.title.toLowerCase().includes(q) ||
        s.category_title.toLowerCase().includes(q) ||
        cadenceLabel(t, s.cadence).toLowerCase().includes(q)
      );
    });
  }, [subscriptions, q, statusFilter, matchesStatus, categoryFilter, t]);

  const filteredDebts = useMemo(() => {
    return debts.filter((d) => {
      if (statusFilter !== "all" && !d.active) return false;
      if (!matchesStatus(d.payment_status)) return false;
      if (categoryFilter !== "all" && d.category_id !== categoryFilter) return false;
      if (!q) return true;
      return (
        d.creditor_name.toLowerCase().includes(q) ||
        d.category_title.toLowerCase().includes(q)
      );
    });
  }, [debts, q, statusFilter, matchesStatus, categoryFilter]);

  // ---------------- Drag & drop sorting (LexoRank persisted by the backend) ----------------
  const subDragMetas = useMemo<DragItemMeta[]>(
    () =>
      subscriptions.map((s) => ({
        id: s.id,
        label: s.title,
        subtitle: s.charged_in_cycle ? s.cycle_charge_formatted : s.amount_formatted,
        categoryId: null,
        sortRank: s.sort_rank,
      })),
    [subscriptions]
  );
  const expDragMetas = useMemo<DragItemMeta[]>(
    () =>
      expenses.map((e) => ({
        id: e.id,
        label: e.title,
        subtitle: e.amount_formatted,
        categoryId: null,
        sortRank: e.sort_rank,
      })),
    [expenses]
  );
  const debtDragMetas = useMemo<DragItemMeta[]>(
    () =>
      debts.map((d) => ({
        id: d.id,
        label: d.creditor_name,
        subtitle: d.monthly_installment_formatted,
        categoryId: null,
        sortRank: d.sort_rank,
      })),
    [debts]
  );

  const subDrag = usePointerDrag({
    items: subDragMetas,
    itemAttr: "data-sub-drag-id",
    dropContainerAttr: "",
    onReorder: (id, _cat, prevRank, nextRank) =>
      onMoveRank("Subscription", id, null, prevRank, nextRank),
  });
  const expDrag = usePointerDrag({
    items: expDragMetas,
    itemAttr: "data-exp-drag-id",
    dropContainerAttr: "",
    onReorder: (id, _cat, prevRank, nextRank) =>
      onMoveRank("SingleExpense", id, null, prevRank, nextRank),
  });
  const debtDrag = usePointerDrag({
    items: debtDragMetas,
    itemAttr: "data-debt-drag-id",
    dropContainerAttr: "",
    onReorder: (id, _cat, prevRank, nextRank) => onMoveRank("Debt", id, null, prevRank, nextRank),
  });

  const orderedSubscriptions = useMemo(
    () => subDrag.applyPreviewOrder(filteredSubscriptions),
    [subDrag, filteredSubscriptions]
  );
  const orderedExpenses = useMemo(
    () => expDrag.applyPreviewOrder(filteredExpenses),
    [expDrag, filteredExpenses]
  );
  const orderedDebts = useMemo(
    () => debtDrag.applyPreviewOrder(filteredDebts),
    [debtDrag, filteredDebts]
  );

  const dropClassFor = (drag: ReturnType<typeof usePointerDrag>, id: string): DropClass => {
    if (drag.dropTarget?.targetId !== id) return "";
    return drag.dropTarget.position === "before" ? "drop-before" : "drop-after";
  };

  const handleRowKeyDown = (
    e: React.KeyboardEvent,
    drag: ReturnType<typeof usePointerDrag>,
    meta: DragItemMeta
  ) => {
    if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      e.preventDefault();
      drag.handleKeyboardReorder(meta, e.key === "ArrowUp" ? "up" : "down", false);
    }
  };

  const dueSubCount = useMemo(
    () =>
      subscriptions.filter(
        (s) => s.active && s.charged_in_cycle && s.is_due && s.payment_status === "Open"
      ).length,
    [subscriptions]
  );

  // ---------------- Category helpers wired into every picker ----------------
  const handleUpdateCategoryColor = async (cat: CategoryView, nextColorToken: string) => {
    await onUpsertCategory({
      id: cat.id,
      title: cat.title,
      color_token: nextColorToken,
      scope: cat.scope,
    });
  };
  const handleRenameCategory = (categoryId: string, nextTitle: string) =>
    onRenameInline("Category", categoryId, nextTitle);
  const handleCreateCategory = (title: string, colorToken: string, scope: CategoryScope) =>
    onUpsertCategory({ id: null, title, color_token: colorToken, scope });

  const categoryPickerActions = {
    onCreateCategory: handleCreateCategory,
    onUpdateCategoryColor: handleUpdateCategoryColor,
    onRenameCategory: handleRenameCategory,
    onDeleteCategory,
  };

  // ---------------- Quick add ----------------
  const handleQuickAddExpense = async (e: React.FormEvent) => {
    e.preventDefault();
    setExpError(null);
    const cleanedTitle = sanitizeDashFree(expTitle);
    const parsed = parseDecimalToCentsClient(expAmount.trim(), false);
    if (!cleanedTitle) {
      expTitleRef.current?.focus();
      return;
    }
    if (parsed === null) {
      setExpError(`${t.colPrice}: ${t.quickAmountPlaceholder}`);
      return;
    }
    setExpSaving(true);
    try {
      const catId = await ensureCategoryInScope(expCategoryId, "SingleExpenses");
      const dateVal = cycle_header.today_date ?? todayCalendarDate();
      await onUpsertExpense({
        id: null,
        title: cleanedTitle,
        amount_raw: expAmount.trim(),
        occurred_date: dateVal,
        occurred_on: formatCalendarDateSlash(dateVal),
        category_id: catId,
        payment_status: expStatus,
      });
      setExpTitle("");
      setExpAmount("");
      expTitleRef.current?.focus();
    } catch (err) {
      setExpError(err instanceof Error ? err.message : t.addExpenseFailed);
    } finally {
      setExpSaving(false);
    }
  };

  const handleQuickAddSubscription = async (e: React.FormEvent) => {
    e.preventDefault();
    setSubError(null);
    const cleanedTitle = sanitizeDashFree(subTitle);
    const parsed = parseDecimalToCentsClient(subAmount.trim(), false);
    if (!cleanedTitle) {
      subTitleRef.current?.focus();
      return;
    }
    if (parsed === null) {
      setSubError(`${t.colPrice}: ${t.quickAddAmountPlaceholder}`);
      return;
    }
    setSubSaving(true);
    try {
      const catId = await ensureCategoryInScope(subCategoryId, "Subscriptions");
      const today = cycle_header.today_date ?? todayCalendarDate();
      await onUpsertSubscription({
        id: null,
        title: cleanedTitle,
        amount_raw: subAmount.trim(),
        cadence: "Monthly",
        billing_day: Math.max(1, Math.min(31, today.day)),
        billing_month: null,
        category_id: catId,
        active: true,
      });
      setSubTitle("");
      setSubAmount("");
      subTitleRef.current?.focus();
    } catch (err) {
      setSubError(err instanceof Error ? err.message : t.addSubscriptionFailed);
    } finally {
      setSubSaving(false);
    }
  };

  const handleCopyIbanClick = async (debtId: string) => {
    await onCopyIban(debtId);
    setCopiedDebtId(debtId);
    window.setTimeout(() => {
      setCopiedDebtId((prev) => (prev === debtId ? null : prev));
    }, 2000);
  };

  const bumpRename = (key: string) =>
    setRenameTriggers((prev) => ({ ...prev, [key]: (prev[key] ?? 0) + 1 }));

  const runRowAction = async (fn: () => Promise<unknown> | unknown) => {
    setRowError(null);
    try {
      await fn();
    } catch (err) {
      setRowError(sanitizeDashFree(err instanceof Error ? err.message : t.actionFailed));
    }
  };

  // ---------------- Right-click menus ----------------
  const subscriptionMenu = (sub: SubscriptionView_Serialize): ContextMenuEntry[] => {
    const canToggle = sub.active && sub.charged_in_cycle;
    const isPaid = sub.payment_status === "Paid";
    const entries: ContextMenuEntry[] = [
      { id: "head", header: sub.title },
      { id: "rename", label: t.contextRename, icon: <RenameIcon />, onSelect: () => bumpRename(`sub:${sub.id}`) },
      { id: "edit", label: t.editItem, icon: <EditIcon />, onSelect: () => onEditSubscription(sub) },
    ];
    if (canToggle) {
      entries.push({
        id: "toggle",
        label: isPaid ? t.markAsOpen : t.markAsPaid,
        icon: <CheckIcon size={12} />,
        onSelect: () =>
          runRowAction(() => onTogglePaid("Subscription", sub.id, cycle_header.cycle_index)),
      });
    }
    entries.push({
      id: "pause",
      label: sub.active ? t.pauseSubscriptionHint : t.resumeSubscriptionHint,
      onSelect: () =>
        runRowAction(() =>
          onUpsertSubscription({
            id: sub.id,
            title: sub.title,
            amount_raw: centsToEuInput(sub.amount_cents),
            cadence: sub.cadence,
            billing_day: sub.billing_day,
            billing_month: sub.cadence === "Yearly" ? sub.billing_month ?? 0 : 0,
            category_id: sub.category_id,
            active: !sub.active,
          })
        ),
    });
    entries.push({ id: "sep", separator: true });
    entries.push({
      id: "delete",
      label: t.deleteItem,
      icon: <TrashIcon size={12} />,
      danger: true,
      onSelect: () => runRowAction(() => onDeleteSubscription(sub.id)),
    });
    return entries;
  };

  const expenseMenu = (exp: SingleExpenseView): ContextMenuEntry[] => [
    { id: "head", header: exp.title },
    { id: "rename", label: t.contextRename, icon: <RenameIcon />, onSelect: () => bumpRename(`exp:${exp.id}`) },
    { id: "edit", label: t.editItem, icon: <EditIcon />, onSelect: () => onEditExpense(exp) },
    {
      id: "toggle",
      label: exp.payment_status === "Paid" ? t.markAsOpen : t.markAsPaid,
      icon: <CheckIcon size={12} />,
      onSelect: () => runRowAction(() => onTogglePaid("SingleExpense", exp.id, exp.cycle_index)),
    },
    { id: "sep", separator: true },
    {
      id: "delete",
      label: t.deleteItem,
      icon: <TrashIcon size={12} />,
      danger: true,
      onSelect: () => runRowAction(() => onDeleteExpense(exp.id)),
    },
  ];

  const debtMenu = (debt: DebtObligationView_Serialize): ContextMenuEntry[] => {
    const entries: ContextMenuEntry[] = [
      { id: "head", header: debt.creditor_name },
      { id: "rename", label: t.contextRename, icon: <RenameIcon />, onSelect: () => bumpRename(`debt:${debt.id}`) },
      { id: "edit", label: t.editItem, icon: <EditIcon />, onSelect: () => onEditDebt(debt) },
    ];
    if (debt.active) {
      entries.push({
        id: "toggle",
        label: debt.payment_status === "Paid" ? t.markAsOpen : t.markAsPaid,
        icon: <CheckIcon size={12} />,
        onSelect: () => runRowAction(() => onTogglePaid("Debt", debt.id, cycle_header.cycle_index)),
      });
    }
    if (debt.has_iban) {
      entries.push({
        id: "iban",
        label: t.copyIban,
        icon: <CopyIcon size={12} />,
        onSelect: () => runRowAction(() => handleCopyIbanClick(debt.id)),
      });
    }
    entries.push({ id: "sep", separator: true });
    entries.push({
      id: "delete",
      label: t.deleteItem,
      icon: <TrashIcon size={12} />,
      danger: true,
      onSelect: () => runRowAction(() => onDeleteDebt(debt.id)),
    });
    return entries;
  };

  const canAddExpense =
    sanitizeDashFree(expTitle).length > 0 && parseDecimalToCentsClient(expAmount.trim(), false) !== null;
  const canAddSub =
    sanitizeDashFree(subTitle).length > 0 && parseDecimalToCentsClient(subAmount.trim(), false) !== null;

  const renderDragHandle = (
    drag: ReturnType<typeof usePointerDrag>,
    meta: DragItemMeta
  ) => (
    <button
      type="button"
      className="drag-handle simple-drag-handle"
      onPointerDown={(e) => drag.startDrag(meta, e)}
      title={t.dragToReorder}
      aria-label={t.dragToReorder}
    >
      <DragGripIcon size={12} />
    </button>
  );

  const activeDrag = subDrag.dragging ?? expDrag.dragging ?? debtDrag.dragging;
  const activePointer = subDrag.dragging
    ? subDrag.pointer
    : expDrag.dragging
    ? expDrag.pointer
    : debtDrag.pointer;

  const gridStyle: React.CSSProperties = {
    gridTemplateColumns: `minmax(0, ${splitPct}%) 7px minmax(0, 1fr)`,
  };

  const daysLeft = Math.max(
    1,
    (cycle_header.cycle_days || 30) - (cycle_header.today_day_offset ?? 0)
  );
  const perDayCents =
    rollover_strip.available_for_next_cycle_cents > 0
      ? Math.floor(rollover_strip.available_for_next_cycle_cents / daysLeft)
      : 0;
  const debtsTotalCents = orderedDebts
    .filter((d) => d.active)
    .reduce((s, d) => s + d.cycle_charge_cents, 0);
  const debtsRemainingTotalCents = orderedDebts.reduce((s, d) => s + d.remaining_balance_cents, 0);
  const filteredExpensesTotalCents = orderedExpenses.reduce((s, e) => s + e.amount_cents, 0);
  const expensesPaidCents = orderedExpenses
    .filter((e) => e.payment_status === "Paid")
    .reduce((s, e) => s + e.amount_cents, 0);
  const expensesOpenCents = Math.max(0, filteredExpensesTotalCents - expensesPaidCents);
  const filteredSubsTotalCents = orderedSubscriptions
    .filter((s) => s.active && s.charged_in_cycle)
    .reduce((sum, s) => sum + s.cycle_charge_cents, 0);
  const subsPaidCents = orderedSubscriptions
    .filter((s) => s.active && s.charged_in_cycle && s.payment_status === "Paid")
    .reduce((sum, s) => sum + s.cycle_charge_cents, 0);
  const subsOpenCents = Math.max(0, filteredSubsTotalCents - subsPaidCents);

  const activeCategoryObj =
    categoryFilter !== "all" ? categories.find((c) => c.id === categoryFilter) ?? null : null;

  const groupedExpenses = useMemo(() => {
    if (!groupExpensesByCat) return [];
    const groups = new Map<
      string,
      { id: string; title: string; color: string; totalCents: number; items: SingleExpenseView[] }
    >();
    for (const exp of orderedExpenses) {
      let grp = groups.get(exp.category_id);
      if (!grp) {
        grp = {
          id: exp.category_id,
          title: exp.category_title,
          color: resolveCategoryColor(exp.category_color),
          totalCents: 0,
          items: [],
        };
        groups.set(exp.category_id, grp);
      }
      grp.totalCents += exp.amount_cents;
      grp.items.push(exp);
    }
    return Array.from(groups.values());
  }, [groupExpensesByCat, orderedExpenses]);

  // ---------------- Tastatur im Konsolen-Design ----------------
  const groupedIds = groupExpensesByCat ? groupedExpenses.flatMap((g) => g.items) : orderedExpenses;
  const keyRows = [
    ...orderedSubscriptions.map((s) => ({
      key: `sub:${s.id}`,
      edit: () => onEditSubscription(s),
      toggle:
        s.active && s.charged_in_cycle
          ? () => onTogglePaid("Subscription", s.id, cycle_header.cycle_index)
          : null,
    })),
    ...(debtsCollapsed ? [] : orderedDebts).map((d) => ({
      key: `debt:${d.id}`,
      edit: () => onEditDebt(d),
      toggle: d.active ? () => onTogglePaid("Debt", d.id, cycle_header.cycle_index) : null,
    })),
    ...groupedIds.map((e) => ({
      key: `exp:${e.id}`,
      edit: () => onEditExpense(e),
      toggle: () => onTogglePaid("SingleExpense", e.id, e.cycle_index),
    })),
  ];
  const selectedRow = keyRows.find((r) => r.key === selectedRowKey);
  const moveSelection = (step: 1 | -1) => {
    const at = keyRows.findIndex((r) => r.key === selectedRowKey);
    const next = at < 0 ? (step === 1 ? 0 : keyRows.length - 1) : at + step;
    if (!keyRows[next]) return;
    setSelectedRowKey(keyRows[next].key);
    window.requestAnimationFrame(() =>
      document.querySelector(".is-selected-row")?.scrollIntoView({ block: "nearest" })
    );
  };
  const focusSearch = () => document.querySelector<HTMLInputElement>(".simple-search-input")?.focus();
  const consoleKeys = [
    { key: " ", label: "␣", text: t.heroLegendPaid, run: () => selectedRow?.toggle && void runRowAction(selectedRow.toggle) },
    { key: "n", label: "N", text: stripLeadingPlus(t.addEntryButton), run: () => onOpenEntryModal("expense") },
    { key: "e", label: "E", text: t.editItem, run: () => selectedRow?.edit() },
    { key: "/", label: "/", text: t.searchLabel, run: focusSearch },
    { key: "ArrowLeft", label: "←", text: t.previousCycle, run: () => void onChangeCycleOffset(cycleOffset - 1) },
    { key: "ArrowRight", label: "→", text: t.nextCycle, run: () => void onChangeCycleOffset(cycleOffset + 1) },
    { key: "F9", label: "F9", text: t.settingsButton, run: () => setSettingsDrawerOpen(true) },
  ];
  const onConsoleKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.altKey || e.metaKey || e.defaultPrevented) return;
    if (!(e.target instanceof Element)) return;
    if (e.target.closest("input, textarea, select, button, [role=separator]")) return;
    // Dialoge und Menüs behalten ihre eigenen Tasten.
    if (document.querySelector(".modal-backdrop, .simple-drawer-backdrop, .category-picker-popover, .category-manager-popover, .context-menu-popover, .privacy-veil.visible")) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      moveSelection(e.key === "ArrowDown" ? 1 : -1);
      return;
    }
    const hit = consoleKeys.find((k) => k.key === e.key || k.key === e.key.toLowerCase());
    if (!hit) return;
    e.preventDefault();
    hit.run();
  };
  const onConsoleKeyRef = useRef(onConsoleKey);
  onConsoleKeyRef.current = onConsoleKey;
  useEffect(() => {
    if (design !== "console") return;
    const listener = (e: KeyboardEvent) => onConsoleKeyRef.current(e);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, [design]);

  const renderExpenseRow = (exp: SingleExpenseView, idx: number) => {
    const isPaid = exp.payment_status === "Paid";
    const rowKey = `exp:${exp.id}`;
    const isSelected = selectedRowKey === rowKey;
    const statusText = paymentStatusLabel(t, exp.payment_status);
    const meta: DragItemMeta = {
      id: exp.id,
      label: exp.title,
      subtitle: exp.amount_formatted,
      categoryId: null,
      sortRank: exp.sort_rank,
    };
    return (
      <div
        key={exp.id}
        data-exp-drag-id={exp.id}
        className={`simple-sheet-row simple-exp-grid ${idx % 2 === 1 ? "is-zebra" : ""} ${
          isSelected ? "is-selected-row" : ""
        } ${isPaid ? "is-paid" : ""} ${
          expDrag.dragging?.id === exp.id ? "is-dragging" : ""
        } ${dropClassFor(expDrag, exp.id)}`}
        onClick={() => setSelectedRowKey(rowKey)}
        onContextMenu={(e) => {
          setSelectedRowKey(rowKey);
          ctx.openAt(e, expenseMenu(exp));
        }}
        onKeyDown={(e) => handleRowKeyDown(e, expDrag, meta)}
      >
        <div className="ss-cell ss-idx tabular-nums">{idx + 1}</div>
        <div className="ss-cell ss-check">
          {renderDragHandle(expDrag, meta)}
          <button
            type="button"
            className={`simple-check-btn ${isPaid ? "checked" : ""}`}
            onClick={(e) => {
              e.stopPropagation();
              void onTogglePaid("SingleExpense", exp.id, exp.cycle_index);
            }}
            title={statusText}
            aria-label={`${exp.title}: ${statusText}`}
          >
            {isPaid && <CheckIcon size={11} />}
          </button>
        </div>
        <div className="ss-cell ss-name" title={exp.title}>
          <div className="simple-row-title">
            <InlineEditableText
              value={exp.title}
              editingTrigger={renameTriggers[rowKey] ?? 0}
              onCommit={(nextTitle) => onRenameInline("SingleExpense", exp.id, nextTitle)}
            />
          </div>
          <span className="ss-meta tabular-nums">{formatDate(exp.occurred_date)}</span>
        </div>
        <div className="ss-cell ss-cat-cell">
          <CategoryPicker
            variant="pill"
            scope="SingleExpenses"
            categories={categories}
            selectedId={exp.category_id}
            onSelect={(nextCatId) => onMoveRank("SingleExpense", exp.id, nextCatId, null, null)}
            {...categoryPickerActions}
          />
        </div>
        <div className="ss-cell ss-num tabular-nums selectable-text">{exp.amount_formatted}</div>
        <div className="ss-cell ss-act row-hover-actions">
          <button
            type="button"
            className="icon-btn"
            onClick={(e) => {
              e.stopPropagation();
              onEditExpense(exp);
            }}
            title={t.editItem}
            aria-label={t.editItem}
          >
            <EditIcon size={12} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={(e) => {
              e.stopPropagation();
              void runRowAction(() => onDeleteExpense(exp.id));
            }}
            title={t.deleteItem}
            aria-label={t.deleteItem}
          >
            <TrashIcon size={12} />
          </button>
        </div>
      </div>
    );
  };

  return (
    <div className={`simple-shell simple-1win-shell ${splitDragging ? "is-resizing" : ""}`}>
      {/* Slim Unified Top Utility Bar */}
      <header className="simple-topbar simple-1win-topbar">
        <div className="simple-1win-topbar-inner">
          <div className="simple-topbar-left">
            <h1 className="merged-cycle-title tabular-nums">
              {formatCycleLabel(cycle_header.end_date)}
            </h1>
            <div className="cycle-switcher">
              <button
                type="button"
                className="cycle-switcher-btn"
                onClick={() => onChangeCycleOffset(cycleOffset - 1)}
                title={t.previousCycle}
                aria-label={t.previousCycle}
              >
                <ChevronLeftIcon />
              </button>
              <span className="cycle-switcher-label tabular-nums">
                {formatCycleRange(cycle_header.start_date, cycle_header.end_date)}
              </span>
              <button
                type="button"
                className="cycle-switcher-btn"
                onClick={() => onChangeCycleOffset(cycleOffset + 1)}
                title={t.nextCycle}
                aria-label={t.nextCycle}
              >
                <ChevronRightIcon />
              </button>
            </div>

            {!cycle_header.is_current_cycle && (
              <button type="button" className="btn btn-sm" onClick={() => onChangeCycleOffset(0)}>
                {t.todayCycle}
              </button>
            )}
            {cycle_header.is_before_vault_start && (
              <span className="status-badge amber" title={t.beforeVaultStartNote}>
                {t.beforeVaultStartBadge}
              </span>
            )}
            {clampedDay !== null && (
              <span
                className="status-badge blue tabular-nums"
                title={`${t.paydayShortPrefix} ${salary_schedule.payday_day} -> ${clampedDay}`}
              >
                <InfoIcon size={11} />
                {t.paydayShortPrefix} {clampedDay}
              </span>
            )}
          </div>

          <div className="merged-topbar-center">
            <div className="simple-search-wrap merged-global-search">
              <svg width={13} height={13} viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <circle cx="7" cy="7" r="4.8" stroke="currentColor" strokeWidth="1.4" />
                <path
                  d="M10.7 10.7L14 14"
                  stroke="currentColor"
                  strokeWidth="1.4"
                  strokeLinecap="round"
                />
              </svg>
              <input
                type="search"
                className="simple-search-input"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={`${t.searchLabel}...`}
                aria-label={t.searchLabel}
              />
            </div>

            <div className="merged-status-pills" role="group" aria-label={t.colStatus}>
              <button
                type="button"
                className={`merged-status-pill tabular-nums ${statusFilter === "all" ? "active" : ""}`}
                onClick={() => setStatusFilter("all")}
              >
                {t.allFilter} ({totalItemCount})
              </button>
              <button
                type="button"
                className={`merged-status-pill tabular-nums ${statusFilter === "open" ? "active" : ""}`}
                onClick={() => setStatusFilter("open")}
              >
                {t.openFilter} ({openCount})
              </button>
              <button
                type="button"
                className={`merged-status-pill tabular-nums ${statusFilter === "paid" ? "active" : ""}`}
                onClick={() => setStatusFilter("paid")}
              >
                {t.paidFilter} ({paidCount})
              </button>
            </div>
          </div>

          <div className="simple-topbar-right">
            {topbarExtra}
            <CategoryManagerButton
              categories={categories}
              showDebts={debts.length > 0 || payload.debt_module.enabled}
              onCreateCategory={handleCreateCategory}
              onRenameCategory={handleRenameCategory}
              onUpdateCategoryColor={handleUpdateCategoryColor}
              onDeleteCategory={onDeleteCategory}
            />

            <button
              type="button"
              className="btn btn-sm btn-primary merged-add-btn"
              onClick={() => onOpenEntryModal("expense")}
            >
              <PlusIcon size={12} />
              <span>{stripLeadingPlus(t.addEntryButton)}</span>
            </button>

            <button
              type="button"
              className="btn btn-sm simple-settings-btn"
              onClick={() => setSettingsDrawerOpen(true)}
              title={t.settingsButton}
              aria-label={t.settingsButton}
            >
              <SettingsIconSvg />
            </button>
          </div>
        </div>
      </header>

      {guard_notice && (
        <div className="guard-banner simple-1win-guard" role="alert">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <AlertTriangleIcon size={15} className="text-amber" />
            <span>
              {`${t.guardNoticeBannerPrefix}${guard_notice.latest_process_name}${t.guardNoticeBannerSuffix}`}
            </span>
          </div>
          <div className="guard-banner-actions">
            <button type="button" className="btn btn-sm" onClick={onOpenGuardLog}>
              {t.inspectLocalLog}
            </button>
            <button type="button" className="btn btn-sm btn-ghost" onClick={onDismissGuardNotice}>
              {t.dismiss}
            </button>
          </div>
        </div>
      )}

      {rowError && (
        <div className="error-banner simple-1win-guard" role="status">
          <span>{rowError}</span>
          <button type="button" className="btn btn-sm btn-ghost" onClick={() => setRowError(null)}>
            {t.dismiss}
          </button>
        </div>
      )}

      {/* Unified Merged Single-Window Workspace */}
      <main className="simple-1win-stage simple-sheets-stage">
        {/* Compact Full-Width KPI Summary Ribbon */}
        <section className="simple-kpi-ribbon" aria-label={t.heroAvailableLabel}>
          <BudgetVisual
            design={design}
            paidCents={paidCents}
            openCents={openCents}
            freeCents={freeCents}
            label={rollover_strip.available_is_negative ? t.heroOverspentLabel : t.heroAvailableLabel}
            value={rollover_strip.available_for_next_cycle_formatted}
            negative={rollover_strip.available_is_negative}
            sources={[
              { label: t.heroCarryoverPrefix, cents: rollover_strip.previous_carryover_cents, text: rollover_strip.previous_carryover_formatted, color: "var(--accent-emerald)" },
              { label: t.kpiSalary, cents: rollover_strip.salary_cents, text: rollover_strip.salary_formatted, color: "var(--text-primary)" },
            ]}
            targets={[
              { label: t.heroCarryoverPrefix, cents: -rollover_strip.previous_carryover_cents, text: fmt(-rollover_strip.previous_carryover_cents), color: "var(--accent-coral)" },
              { label: t.navSubscriptions, cents: rollover_strip.subscriptions_total_cents, text: fmt(rollover_strip.subscriptions_total_cents), color: "#53b4f0" },
              { label: t.navDebts, cents: rollover_strip.debt_installments_total_cents, text: fmt(rollover_strip.debt_installments_total_cents), color: "#e8a94f" },
              { label: t.simpleOneTimeHeading, cents: rollover_strip.single_expenses_total_cents, text: fmt(rollover_strip.single_expenses_total_cents), color: "#fb7185" },
              { label: t.heroLegendFree, cents: freeCents, text: fmt(freeCents), color: "var(--accent)" },
            ]}
          />
          <div className="simple-kpi-cells">
            <div
              className={`simple-kpi-cell is-hero ${
                rollover_strip.available_is_negative ? "is-negative" : ""
              }`}
            >
              <div className="simple-kpi-hero-head">
                <span className="simple-kpi-label">
                  {rollover_strip.available_is_negative ? t.heroOverspentLabel : t.heroAvailableLabel}
                </span>
                {prior_cycle_preview && (
                  <button
                    ref={priorTriggerRef}
                    type="button"
                    className="hero-link simple-kpi-prior-btn"
                    onClick={() => setPriorPopoverOpen((v) => !v)}
                    title={t.priorCycleBreakdown}
                  >
                    <InfoIcon size={11} />
                    <span>{t.heroCarryoverPrefix}</span>
                  </button>
                )}
              </div>
              <span className="simple-kpi-value simple-kpi-value-hero tabular-nums selectable-text">
                {rollover_strip.available_for_next_cycle_formatted}
              </span>
              <span className="simple-kpi-meta tabular-nums">
                {daysLeft} {t.heroDaysLeftSuffix}
                {perDayCents > 0 && (
                  <>
                    {" · "}
                    <strong>
                      {fmt(perDayCents)} {t.heroPerDaySuffix}
                    </strong>
                  </>
                )}
              </span>
            </div>

            <button
              type="button"
              className="simple-kpi-cell simple-kpi-btn is-salary"
              onClick={() => onOpenEntryModal("income")}
              title={t.adjustSalaryButton}
            >
              <span className="simple-kpi-label">
                {t.kpiSalary} · {t.paydayShortPrefix} {salary_schedule.payday_day}
              </span>
              <span className="simple-kpi-value tabular-nums selectable-text">
                {rollover_strip.salary_formatted}
              </span>
              {rollover_strip.previous_carryover_cents !== 0 && (
                <span
                  className={`simple-kpi-meta tabular-nums ${
                    rollover_strip.previous_carryover_cents < 0 ? "text-coral" : ""
                  }`}
                >
                  {t.heroCarryoverPrefix}
                  {rollover_strip.previous_carryover_cents < 0 ? ` · ${t.heroOverspentLabel}` : ""}: {rollover_strip.previous_carryover_formatted}
                </span>
              )}
            </button>

            <button
              type="button"
              className={`simple-kpi-cell simple-kpi-btn is-paid ${statusFilter === "paid" ? "is-active" : ""}`}
              onClick={() => setStatusFilter((prev) => (prev === "paid" ? "all" : "paid"))}
              title={t.paidFilter}
            >
              <span className="simple-kpi-label">{t.heroLegendPaid}</span>
              <span className="simple-kpi-value tabular-nums selectable-text">{fmt(paidCents)}</span>
              <span className="simple-kpi-meta tabular-nums">
                {paidCount} {t.paidSuffix}
              </span>
            </button>

            <button
              type="button"
              className={`simple-kpi-cell simple-kpi-btn is-open ${statusFilter === "open" ? "is-active" : ""}`}
              onClick={() => setStatusFilter((prev) => (prev === "open" ? "all" : "open"))}
              title={t.openFilter}
            >
              <span className="simple-kpi-label">{t.heroLegendOpen}</span>
              <span className="simple-kpi-value tabular-nums selectable-text">{fmt(openCents)}</span>
              <span className="simple-kpi-meta tabular-nums">
                {openCount} {t.openFilter}
              </span>
            </button>

            <div className="simple-kpi-cell is-fixed">
              <span className="simple-kpi-label">{t.kpiFixed}</span>
              <span className="simple-kpi-value tabular-nums selectable-text">
                {fmt(fixedMonthlyCents)}
              </span>
              <span className="simple-kpi-meta tabular-nums">
                {t.heroLegendFree}: {fmt(freeCents)}
              </span>
            </div>
          </div>

          <div className="simple-pof-progress simple-kpi-progress" aria-hidden="true">
            <span className="simple-pof-seg-paid" style={{ width: barPaidPct }} />
            <span className="simple-pof-seg-open" style={{ width: barOpenPct }} />
            <span className="simple-pof-seg-free" style={{ width: barFreePct }} />
          </div>

          {priorPopoverOpen && prior_cycle_preview && (
            <div
              ref={priorPopoverRef}
              className="popover-panel"
              style={{ insetInlineStart: 16, top: "calc(100% + 4px)" }}
              onClick={(e) => e.stopPropagation()}
            >
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  marginBottom: 8,
                }}
              >
                <strong style={{ fontSize: 13 }}>{t.priorCycleBreakdown}</strong>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => setPriorPopoverOpen(false)}
                >
                  {t.close}
                </button>
              </div>
              <div
                style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: 12.5 }}
                className="tabular-nums"
              >
                <div style={{ display: "flex", justifyContent: "space-between" }}>
                  <span style={{ color: "var(--text-secondary)" }}>{t.kpiSalary}</span>
                  <span className="selectable-text">{prior_cycle_preview.salary_formatted}</span>
                </div>
                <div style={{ display: "flex", justifyContent: "space-between" }}>
                  <span style={{ color: "var(--text-secondary)" }}>{t.ledgerTitle}</span>
                  <span className="selectable-text">{prior_cycle_preview.committed_formatted}</span>
                </div>
                <div
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    paddingTop: 6,
                    borderTop: "1px solid var(--border-subtle)",
                    fontWeight: 600,
                  }}
                >
                  <span>{t.heroCarryoverPrefix}</span>
                  <span className="text-emerald selectable-text">
                    {prior_cycle_preview.carryover_out_formatted}
                  </span>
                </div>
              </div>
            </div>
          )}
        </section>

        {/* Compact Interactive Category Breakdown & Upcoming Due Strip */}
        {(activeCategoryBreakdown.length > 0 || nextUpcomingSub !== null) && (
          <div className="merged-insights-bar">
            <div className="merged-cat-strip" role="group" aria-label={t.navCategories}>
              <button
                type="button"
                className={`merged-cat-chip ${categoryFilter === "all" ? "active" : ""}`}
                onClick={() => setCategoryFilter("all")}
              >
                {t.allFilter}
              </button>
              {activeCategoryBreakdown.map((cat) => {
                const isSelected = categoryFilter === cat.id;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    className={`merged-cat-chip tabular-nums ${isSelected ? "active" : ""}`}
                    style={{ "--cat": cat.color, "--pct": `${cat.pct}%` } as React.CSSProperties}
                    onClick={() => setCategoryFilter((prev) => (prev === cat.id ? "all" : cat.id))}
                    title={`${cat.title}: ${cat.subtotal_formatted} (${cat.pct}%)`}
                  >
                    <span className="merged-cat-dot" style={{ background: cat.color }} />
                    <span className="merged-cat-name">{cat.title}</span>
                    <span className="merged-cat-amt">{cat.subtotal_formatted}</span>
                    <span className="merged-cat-pct">{cat.pct}%</span>
                  </button>
                );
              })}
            </div>

            {nextUpcomingSub && (
              <div className={`merged-upcoming-chip ${nextUpcomingSub.isDue ? "is-due" : ""}`}>
                <span className="merged-upcoming-label">{t.upcomingTitle}:</span>
                <strong className="merged-upcoming-title">{nextUpcomingSub.sub.title}</strong>
                <span className="merged-upcoming-when">{nextUpcomingSub.when}</span>
                <span className="merged-upcoming-amt tabular-nums">
                  {nextUpcomingSub.sub.cycle_charge_formatted}
                </span>
                <button
                  type="button"
                  className="simple-check-btn merged-upcoming-check"
                  onClick={() =>
                    void runRowAction(() =>
                      onTogglePaid("Subscription", nextUpcomingSub.sub.id, cycle_header.cycle_index)
                    )
                  }
                  title={t.markAsPaid}
                  aria-label={`${nextUpcomingSub.sub.title}: ${t.markAsPaid}`}
                >
                  <CheckIcon size={10} />
                </button>
              </div>
            )}
          </div>
        )}

        {/* Full-Height Split 2-Column Merged Workspace */}
        <div ref={gridRef} className="simple-sheets-split" style={gridStyle}>
          {/* LEFT COLUMN: Stacked Abos & Fixkosten + Schulden & Ratenzahlungen (BOTH visible in 1 window!) */}
          <div className="merged-left-column">
            {/* TOP PANE: Abos & Fixkosten */}
            <section className="simple-sheet merged-pane-subs" aria-label={t.navSubscriptions}>
              <div className="simple-pane-header">
                <div className="simple-pane-title-group">
                  <h2 className="simple-pane-title is-subs">{t.navSubscriptions}</h2>
                  <span className="simple-section-count tabular-nums">
                    {orderedSubscriptions.length}
                  </span>
                </div>

                <div className="simple-pane-header-right">
                  {dueSubCount > 0 && (
                    <button
                      type="button"
                      className="btn btn-sm btn-emerald"
                      onClick={onMarkDueSubscriptionsPaid}
                      title={t.markDueItemsPaid}
                    >
                      <SparkleCheckIcon size={12} />
                      <span>{dueSubCount}</span>
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    onClick={() => onOpenEntryModal("subscription")}
                    title={t.moreOptionsHint}
                    aria-label={t.moreOptionsHint}
                  >
                    <PlusIcon size={12} />
                  </button>
                </div>
              </div>

              <div className="simple-sheet-colhead simple-sub-grid" role="row">
                <span className="ss-cell ss-idx">#</span>
                <span className="ss-cell ss-check" />
                <span className="ss-cell">{t.colName}</span>
                <span className="ss-cell">{t.colCategory}</span>
                <span className="ss-cell ss-num">{t.colPrice}</span>
                <span className="ss-cell ss-act" />
              </div>

              <form className="simple-sheet-quickadd simple-sub-grid" onSubmit={handleQuickAddSubscription}>
                <span className="ss-cell ss-idx ss-plus">+</span>
                <span className="ss-cell ss-check" />
                <div className="ss-cell ss-input-cell">
                  <input
                    ref={subTitleRef}
                    type="text"
                    className="simple-cell-input"
                    value={subTitle}
                    onChange={(e) => {
                      setSubTitle(sanitizeLiveTextInput(e.target.value));
                      if (subError) setSubError(null);
                    }}
                    onKeyDown={blockMinusKeyDown}
                    placeholder={t.quickAddSubShortPlaceholder}
                    aria-label={t.quickAddSubShortPlaceholder}
                    autoComplete="off"
                  />
                </div>
                <div className="ss-cell ss-cat-cell">
                  <CategoryPicker
                    scope="Subscriptions"
                    variant="pill"
                    categories={categories}
                    selectedId={subCategoryId || (subCategories[0]?.id ?? "")}
                    onSelect={setSubCategoryId}
                    {...categoryPickerActions}
                  />
                </div>
                <div className="ss-cell ss-input-cell">
                  <div className="simple-inline-price-wrap">
                    <input
                      type="text"
                      inputMode="decimal"
                      className="simple-cell-input simple-price-input tabular-nums"
                      value={subAmount}
                      onKeyDown={blockMinusKeyDown}
                      onChange={(e) => {
                        setSubAmount(sanitizeCurrencyInput(e.target.value));
                        if (subError) setSubError(null);
                      }}
                      placeholder={t.quickAddAmountPlaceholder}
                      aria-label={t.colPrice}
                      autoComplete="off"
                    />
                    <span className="simple-price-currency">{currency}</span>
                  </div>
                </div>
                <div className="ss-cell ss-act">
                  <button
                    type="submit"
                    className="btn btn-sm btn-primary simple-inline-add-btn"
                    disabled={!canAddSub || subSaving}
                    title={t.quickAddSubmit}
                    aria-label={t.quickAddSubmit}
                  >
                    <PlusIcon size={12} />
                  </button>
                </div>
              </form>
              {subError && (
                <div className="simple-inline-error" style={{ padding: "4px 10px" }}>
                  {subError}
                </div>
              )}

              <div className="simple-pane-scroll simple-sheet-body">
                {orderedSubscriptions.length === 0 ? (
                  <div className="simple-empty-row">{t.noSubscriptions}</div>
                ) : (
                  <div className="simple-sheet-rows">
                    {orderedSubscriptions.map((sub, idx) => {
                      const isPaid = sub.payment_status === "Paid";
                      const canToggle = sub.active && sub.charged_in_cycle;
                      const rowKey = `sub:${sub.id}`;
                      const isSelected = selectedRowKey === rowKey;
                      const meta: DragItemMeta = {
                        id: sub.id,
                        label: sub.title,
                        subtitle: sub.charged_in_cycle
                          ? sub.cycle_charge_formatted
                          : sub.amount_formatted,
                        categoryId: null,
                        sortRank: sub.sort_rank,
                      };
                      const statusText = paymentStatusLabel(t, sub.payment_status);
                      return (
                        <div
                          key={sub.id}
                          data-sub-drag-id={sub.id}
                          className={`simple-sheet-row simple-sub-grid ${
                            idx % 2 === 1 ? "is-zebra" : ""
                          } ${isSelected ? "is-selected-row" : ""} ${isPaid ? "is-paid" : ""} ${
                            !sub.active ? "is-paused" : ""
                          } ${subDrag.dragging?.id === sub.id ? "is-dragging" : ""} ${dropClassFor(
                            subDrag,
                            sub.id
                          )}`}
                          onClick={() => setSelectedRowKey(rowKey)}
                          onContextMenu={(e) => {
                            setSelectedRowKey(rowKey);
                            ctx.openAt(e, subscriptionMenu(sub));
                          }}
                          onKeyDown={(e) => handleRowKeyDown(e, subDrag, meta)}
                        >
                          <div className="ss-cell ss-idx tabular-nums">{idx + 1}</div>
                          <div className="ss-cell ss-check">
                            {renderDragHandle(subDrag, meta)}
                            {canToggle ? (
                              <button
                                type="button"
                                className={`simple-check-btn ${isPaid ? "checked" : ""}`}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  void onTogglePaid("Subscription", sub.id, cycle_header.cycle_index);
                                }}
                                title={statusText}
                                aria-label={`${sub.title}: ${statusText}`}
                              >
                                {isPaid && <CheckIcon size={11} />}
                              </button>
                            ) : (
                              <span
                                className="simple-check-inactive"
                                title={
                                  !sub.active
                                    ? subscriptionStateLabel(t, sub.active)
                                    : cadenceLabel(t, sub.cadence)
                                }
                                aria-label={
                                  !sub.active
                                    ? subscriptionStateLabel(t, sub.active)
                                    : cadenceLabel(t, sub.cadence)
                                }
                              >
                                –
                              </span>
                            )}
                          </div>
                          <div className="ss-cell ss-name" title={sub.title}>
                            <div className="simple-row-title">
                              <InlineEditableText
                                value={sub.title}
                                editingTrigger={renameTriggers[rowKey] ?? 0}
                                onCommit={(nextTitle) =>
                                  onRenameInline("Subscription", sub.id, nextTitle)
                                }
                              />
                            </div>
                            <span className="ss-meta tabular-nums">
                              {!sub.active ? (
                                <span className="merged-paused-pill">
                                  {subscriptionStateLabel(t, sub.active)}
                                </span>
                              ) : sub.is_due && !isPaid ? (
                                <span className="merged-due-pill">{t.dueNowBadge}</span>
                              ) : (
                                <>
                                  {billingDayLabel(t, sub.billing_day)}
                                  {sub.cadence === "Yearly"
                                    ? ` · ${cadenceLabel(t, sub.cadence)}`
                                    : ""}
                                </>
                              )}
                            </span>
                          </div>
                          <div className="ss-cell ss-cat-cell">
                            <CategoryPicker
                              variant="pill"
                              scope="Subscriptions"
                              categories={categories}
                              selectedId={sub.category_id}
                              onSelect={(nextCatId) =>
                                onMoveRank("Subscription", sub.id, nextCatId, null, null)
                              }
                              {...categoryPickerActions}
                            />
                          </div>
                          <div className="ss-cell ss-num tabular-nums selectable-text">
                            {sub.charged_in_cycle
                              ? sub.cycle_charge_formatted
                              : sub.amount_formatted}
                          </div>
                          <div className="ss-cell ss-act row-hover-actions">
                            <button
                              type="button"
                              className="icon-btn"
                              onClick={(e) => {
                                e.stopPropagation();
                                onEditSubscription(sub);
                              }}
                              title={t.editItem}
                              aria-label={t.editItem}
                            >
                              <EditIcon size={12} />
                            </button>
                            <button
                              type="button"
                              className="icon-btn"
                              onClick={(e) => {
                                e.stopPropagation();
                                void runRowAction(() => onDeleteSubscription(sub.id));
                              }}
                              title={t.deleteItem}
                              aria-label={t.deleteItem}
                            >
                              <TrashIcon size={12} />
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              <div className="simple-sheet-footer simple-sub-grid tabular-nums">
                <div className="ss-cell ss-idx sheet-sigma">Σ</div>
                <div className="ss-cell ss-check ss-meta">{orderedSubscriptions.length}</div>
                <div className="ss-cell ss-footer-breakdown">
                  <span className="text-emerald">{fmt(subsPaidCents)}</span>
                  <span style={{ opacity: 0.4 }}>·</span>
                  <span className="text-amber">{fmt(subsOpenCents)}</span>
                </div>
                <div className="ss-cell" />
                <div className="ss-cell ss-num ss-footer-total selectable-text">
                  {fmt(filteredSubsTotalCents)}
                </div>
                <div className="ss-cell ss-act" />
              </div>
            </section>

            {/* BOTTOM PANE: Schulden & Ratenzahlungen (always visible & collapsible in the same window!) */}
            <section
              className={`simple-sheet merged-pane-debts ${debtsCollapsed ? "is-collapsed" : ""}`}
              aria-label={t.navDebts}
            >
              <div className="simple-pane-header merged-debts-header">
                <button
                  type="button"
                  className="merged-collapse-btn"
                  onClick={() => setDebtsCollapsed((v) => !v)}
                  aria-expanded={!debtsCollapsed}
                >
                  <span
                    className={`merged-collapse-chevron ${debtsCollapsed ? "is-collapsed" : ""}`}
                    aria-hidden="true"
                  >
                    <ChevronDownIcon size={12} />
                  </span>
                  <h2 className="simple-pane-title is-debts">{t.navDebts}</h2>
                  <span className="simple-section-count tabular-nums">{orderedDebts.length}</span>
                  {debtsRemainingTotalCents > 0 && (
                    <span className="merged-debt-remaining-pill tabular-nums">
                      {fmt(debtsRemainingTotalCents)} {t.debtRemainingSuffix}
                    </span>
                  )}
                </button>

                <div className="simple-pane-header-right">
                  {debtsCollapsed && debtsTotalCents > 0 && (
                    <span className="ss-footer-total tabular-nums" style={{ marginInlineEnd: 6 }}>
                      {fmt(debtsTotalCents)}
                    </span>
                  )}
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    onClick={() => onOpenEntryModal("debt")}
                    title={t.addDebt}
                    aria-label={t.addDebt}
                  >
                    <PlusIcon size={12} />
                  </button>
                </div>
              </div>

              {!debtsCollapsed && (
                <>
                  <div className="simple-pane-scroll simple-sheet-body">
                    {orderedDebts.length === 0 ? (
                      <div className="simple-empty-row">{t.noDebts}</div>
                    ) : (
                      <div className="simple-sheet-rows">
                        {orderedDebts.map((debt, idx) => {
                          const isPaid = debt.payment_status === "Paid";
                          const rowKey = `debt:${debt.id}`;
                          const isSelected = selectedRowKey === rowKey;
                          const statusText = paymentStatusLabel(t, debt.payment_status);
                          const meta: DragItemMeta = {
                            id: debt.id,
                            label: debt.creditor_name,
                            subtitle: debt.monthly_installment_formatted,
                            categoryId: null,
                            sortRank: debt.sort_rank,
                          };
                          return (
                            <div
                              key={debt.id}
                              data-debt-drag-id={debt.id}
                              className={`simple-sheet-row simple-debt-grid ${
                                idx % 2 === 1 ? "is-zebra" : ""
                              } ${isSelected ? "is-selected-row" : ""} ${
                                isPaid ? "is-paid" : ""
                              } ${!debt.active ? "is-paused" : ""} ${
                                debtDrag.dragging?.id === debt.id ? "is-dragging" : ""
                              } ${dropClassFor(debtDrag, debt.id)}`}
                              onClick={() => setSelectedRowKey(rowKey)}
                              onContextMenu={(e) => {
                                setSelectedRowKey(rowKey);
                                ctx.openAt(e, debtMenu(debt));
                              }}
                              onKeyDown={(e) => handleRowKeyDown(e, debtDrag, meta)}
                            >
                              <div className="ss-cell ss-idx tabular-nums">{idx + 1}</div>
                              <div className="ss-cell ss-check">
                                {renderDragHandle(debtDrag, meta)}
                                {debt.active ? (
                                  <button
                                    type="button"
                                    className={`simple-check-btn ${isPaid ? "checked" : ""}`}
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      void onTogglePaid("Debt", debt.id, cycle_header.cycle_index);
                                    }}
                                    title={statusText}
                                    aria-label={`${debt.creditor_name}: ${statusText}`}
                                  >
                                    {isPaid && <CheckIcon size={11} />}
                                  </button>
                                ) : (
                                  <span
                                    className="simple-check-inactive"
                                    title={subscriptionStateLabel(t, false)}
                                    aria-label={subscriptionStateLabel(t, false)}
                                  >
                                    –
                                  </span>
                                )}
                              </div>
                              <div className="ss-cell ss-debt-name" title={debt.creditor_name}>
                                <div className="ss-debt-top">
                                  <div className="simple-row-title">
                                    <InlineEditableText
                                      value={debt.creditor_name}
                                      editingTrigger={renameTriggers[rowKey] ?? 0}
                                      onCommit={(nextTitle) =>
                                        onRenameInline("Debt", debt.id, nextTitle)
                                      }
                                    />
                                  </div>
                                  <span className="ss-meta tabular-nums">
                                    {!debt.active ? (
                                      <span className="merged-paused-pill">
                                        {subscriptionStateLabel(t, false)}
                                      </span>
                                    ) : (
                                      <>
                                        {debt.payoff_percent}% · {debt.remaining_balance_formatted}
                                      </>
                                    )}
                                  </span>
                                </div>
                                <div className="merged-debt-bar" aria-hidden="true">
                                  <span
                                    className="merged-debt-bar-fill"
                                    style={{
                                      width: `${Math.min(100, Math.max(0, debt.payoff_percent))}%`,
                                    }}
                                  />
                                </div>
                              </div>
                              <div className="ss-cell ss-cat-cell">
                                <CategoryPicker
                                  variant="pill"
                                  scope="Debts"
                                  categories={categories}
                                  selectedId={debt.category_id}
                                  onSelect={(nextCatId) =>
                                    onMoveRank("Debt", debt.id, nextCatId, null, null)
                                  }
                                  {...categoryPickerActions}
                                />
                              </div>
                              <div className="ss-cell ss-num tabular-nums selectable-text">
                                {debt.monthly_installment_formatted}
                              </div>
                              <div className="ss-cell ss-act row-hover-actions">
                                {debt.has_iban && (
                                  <button
                                    type="button"
                                    className="icon-btn"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      void handleCopyIbanClick(debt.id);
                                    }}
                                    title={debt.iban_masked || t.copyIban}
                                    aria-label={t.copyIban}
                                  >
                                    {copiedDebtId === debt.id ? (
                                      <CheckIcon size={11} />
                                    ) : (
                                      <CopyIcon size={11} />
                                    )}
                                  </button>
                                )}
                                <button
                                  type="button"
                                  className="icon-btn"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    onEditDebt(debt);
                                  }}
                                  title={t.editItem}
                                  aria-label={t.editItem}
                                >
                                  <EditIcon size={12} />
                                </button>
                                <button
                                  type="button"
                                  className="icon-btn"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    void runRowAction(() => onDeleteDebt(debt.id));
                                  }}
                                  title={t.deleteItem}
                                  aria-label={t.deleteItem}
                                >
                                  <TrashIcon size={12} />
                                </button>
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>

                  <div className="simple-sheet-footer simple-debt-grid tabular-nums">
                    <div className="ss-cell ss-idx sheet-sigma">Σ</div>
                    <div className="ss-cell ss-check ss-meta">{orderedDebts.length}</div>
                    <div className="ss-cell ss-footer-breakdown">
                      <span style={{ color: "var(--text-muted)" }}>
                        {fmt(debtsRemainingTotalCents)} {t.debtRemainingSuffix}
                      </span>
                    </div>
                    <div className="ss-cell" />
                    <div className="ss-cell ss-num ss-footer-total selectable-text">
                      {fmt(debtsTotalCents)}
                    </div>
                    <div className="ss-cell ss-act" />
                  </div>
                </>
              )}
            </section>
          </div>

          {/* Draggable vertical splitter between left (Fixkosten & Schulden) and right (Einmalausgaben) */}
          <div
            className={`simple-split-divider ${splitDragging ? "is-dragging" : ""}`}
            role="separator"
            aria-orientation="vertical"
            aria-label={t.splitResizeHint}
            aria-valuemin={SPLIT_MIN_PCT}
            aria-valuemax={SPLIT_MAX_PCT}
            aria-valuenow={Math.round(splitPct)}
            tabIndex={0}
            title={t.splitResizeHint}
            onPointerDown={handleSplitPointerDown}
            onPointerMove={handleSplitPointerMove}
            onPointerUp={handleSplitPointerUp}
            onPointerCancel={handleSplitPointerUp}
            onDoubleClick={() => commitSplit(SIMPLE_SPLIT_DEFAULT_PCT)}
            onKeyDown={handleSplitKeyDown}
          >
            <span className="simple-split-grip" aria-hidden="true">
              <span />
              <span />
              <span />
            </span>
          </div>

          {/* RIGHT COLUMN: Einmalausgaben */}
          <section className="simple-sheet simple-sheet-right" aria-label={t.simpleOneTimeHeading}>
            <div className="simple-pane-header">
              <div className="simple-pane-title-group">
                <h2 className="simple-pane-title is-expenses">{t.simpleOneTimeHeading}</h2>
                <span className="simple-section-count tabular-nums">{orderedExpenses.length}</span>
                {statusFilter !== "all" && (
                  <button
                    type="button"
                    className="simple-active-filter-chip"
                    onClick={() => setStatusFilter("all")}
                    title={t.allFilter}
                  >
                    <span>{statusFilter === "paid" ? t.paidFilter : t.openFilter}</span>
                    <span>×</span>
                  </button>
                )}
                {activeCategoryObj && (
                  <button
                    type="button"
                    className="simple-active-filter-chip"
                    onClick={() => setCategoryFilter("all")}
                    title={t.allFilter}
                  >
                    <span
                      className="merged-cat-dot"
                      style={{ background: resolveCategoryColor(activeCategoryObj.color_token) }}
                    />
                    <span>{activeCategoryObj.title}</span>
                    <span>×</span>
                  </button>
                )}
              </div>

              <div className="simple-pane-header-right">
                <button
                  type="button"
                  className={`btn btn-sm ${groupExpensesByCat ? "btn-primary" : "btn-ghost"}`}
                  onClick={() => setGroupExpensesByCat((v) => !v)}
                >
                  {t.groupByCategory}
                </button>
              </div>
            </div>

            {/* Column Header Bar: # | ✓ | Name | Kategorie | Preis | Actions */}
            <div className="simple-sheet-colhead simple-exp-grid" role="row">
              <span className="ss-cell ss-idx">#</span>
              <span className="ss-cell ss-check" />
              <span className="ss-cell">{t.colName}</span>
              <span className="ss-cell">{t.colCategory}</span>
              <span className="ss-cell ss-num">{t.colPrice}</span>
              <span className="ss-cell ss-act" />
            </div>

            {/* Inline Quick-Add Row aligned to exact sheet columns */}
            <form className="simple-sheet-quickadd simple-exp-grid" onSubmit={handleQuickAddExpense}>
              <span className="ss-cell ss-idx ss-plus">+</span>
              <div className="ss-cell ss-check">
                <button
                  type="button"
                  className={`simple-check-btn ${expStatus === "Paid" ? "checked" : ""}`}
                  onClick={() => setExpStatus((s) => (s === "Paid" ? "Open" : "Paid"))}
                  title={paymentStatusLabel(t, expStatus)}
                  aria-label={paymentStatusLabel(t, expStatus)}
                >
                  {expStatus === "Paid" && <CheckIcon size={11} />}
                </button>
              </div>
              <div className="ss-cell ss-input-cell">
                <input
                  ref={expTitleRef}
                  type="text"
                  className="simple-cell-input"
                  value={expTitle}
                  onChange={(e) => {
                    setExpTitle(sanitizeLiveTextInput(e.target.value));
                    if (expError) setExpError(null);
                  }}
                  onKeyDown={blockMinusKeyDown}
                  placeholder={t.quickAddNamePlaceholder}
                  aria-label={t.colName}
                  autoComplete="off"
                />
              </div>
              <div className="ss-cell ss-cat-cell">
                <CategoryPicker
                  scope="SingleExpenses"
                  variant="pill"
                  categories={categories}
                  selectedId={expCategoryId || (expenseCategories[0]?.id ?? "")}
                  onSelect={setExpCategoryId}
                  {...categoryPickerActions}
                />
              </div>
              <div className="ss-cell ss-input-cell">
                <div className="simple-inline-price-wrap">
                  <input
                    type="text"
                    inputMode="decimal"
                    className="simple-cell-input simple-price-input tabular-nums"
                    value={expAmount}
                    onKeyDown={blockMinusKeyDown}
                    onChange={(e) => {
                      setExpAmount(sanitizeCurrencyInput(e.target.value));
                      if (expError) setExpError(null);
                    }}
                    placeholder={t.quickAmountPlaceholder}
                    aria-label={t.colPrice}
                    autoComplete="off"
                  />
                  <span className="simple-price-currency">{currency}</span>
                </div>
              </div>
              <div className="ss-cell ss-act">
                <button
                  type="submit"
                  className="btn btn-sm btn-primary simple-inline-add-btn"
                  disabled={!canAddExpense || expSaving}
                  title={t.quickAddSubmit}
                  aria-label={t.quickAddSubmit}
                >
                  <PlusIcon size={12} />
                </button>
              </div>
            </form>
            {expError && (
              <div className="simple-inline-error" style={{ padding: "4px 10px" }}>
                {expError}
              </div>
            )}

            {/* Flat or Grouped Spreadsheet Rows for One-Time Expenses */}
            <div className="simple-pane-scroll simple-sheet-body">
              {orderedExpenses.length === 0 ? (
                <div className="simple-empty-row">
                  {expenses.length === 0 ? t.emptyCycleTitle : t.noMatchingExpenses}
                </div>
              ) : groupExpensesByCat ? (
                <div className="simple-sheet-rows">
                  {groupedExpenses.map((grp) => (
                    <div key={grp.id} className="merged-exp-group">
                      <div className="merged-exp-group-header tabular-nums">
                        <span className="merged-cat-dot" style={{ background: grp.color }} />
                        <span className="merged-exp-group-title">{grp.title}</span>
                        <span className="simple-section-count">{grp.items.length}</span>
                        <span className="merged-exp-group-total">{fmt(grp.totalCents)}</span>
                      </div>
                      {grp.items.map((exp, idx) => renderExpenseRow(exp, idx))}
                    </div>
                  ))}
                </div>
              ) : (
                <div className="simple-sheet-rows">
                  {orderedExpenses.map((exp, idx) => renderExpenseRow(exp, idx))}
                </div>
              )}
            </div>

            {/* Sticky Σ Summary Footer for One-Time Expenses */}
            <div className="simple-sheet-footer simple-exp-grid tabular-nums">
              <div className="ss-cell ss-idx sheet-sigma">Σ</div>
              <div className="ss-cell ss-check ss-meta">{orderedExpenses.length}</div>
              <div className="ss-cell ss-footer-breakdown">
                <span className="text-emerald">
                  {t.heroLegendPaid}: {fmt(expensesPaidCents)}
                </span>
                <span style={{ opacity: 0.4 }}>·</span>
                <span className="text-amber">
                  {t.heroLegendOpen}: {fmt(expensesOpenCents)}
                </span>
              </div>
              <div className="ss-cell" />
              <div className="ss-cell ss-num ss-footer-total selectable-text">
                {fmt(filteredExpensesTotalCents)}
              </div>
              <div className="ss-cell ss-act" />
            </div>
          </section>
        </div>
      </main>

      {design === "console" && (
        <footer className="console-keys">
          {consoleKeys.map((k) => (
            <button key={k.key} type="button" tabIndex={-1} onClick={k.run}>
              <kbd>{k.label}</kbd>
              {k.text}
            </button>
          ))}
        </footer>
      )}

      {activeDrag && (
        <div className="drag-ghost" style={{ left: activePointer.x + 14, top: activePointer.y + 10 }}>
          <span style={{ fontWeight: 600 }}>{activeDrag.label}</span>
          {activeDrag.subtitle && <span className="tabular-nums">{activeDrag.subtitle}</span>}
        </div>
      )}

      {ctx.menu}

      {/* Slide-Over Settings Drawer */}
      {settingsDrawerOpen && (
        <div
          className="simple-drawer-backdrop"
          onClick={() => setSettingsDrawerOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label={t.localVaultTitle}
        >
          <div className="simple-settings-drawer" onClick={(e) => e.stopPropagation()}>
            <div className="simple-drawer-header">
              <div>
                <div className="page-caption">
                  {payload.settings.portable_mode ? t.portableModeLabel : t.standardModeLabel}
                </div>
                <h2 style={{ margin: 0, fontSize: 18, fontWeight: 700 }}>{t.localVaultTitle}</h2>
              </div>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => setSettingsDrawerOpen(false)}
              >
                {t.close}
              </button>
            </div>
            <div className="simple-drawer-body">
              <SettingsView
                payload={payload}
                autoLockMinutes={autoLockMinutes}
                onChangeAutoLockMinutes={onChangeAutoLockMinutes}
                onWithNativeDialogPaused={onWithNativeDialogPaused}
                onUpdatePreferences={onUpdatePreferences}
                onSetAllowScreenCapture={onSetAllowScreenCapture}
                onUpsertBackupTarget={onUpsertBackupTarget}
                onDeleteBackupTarget={onDeleteBackupTarget}
                onTriggerBackupTarget={onTriggerBackupTarget}
                onTriggerAllBackupTargets={onTriggerAllBackupTargets}
                onOpenDeleteLocalFilesModal={onOpenDeleteLocalFilesModal}
                onConfigureSecondaryPin={onConfigureSecondaryPin}
                onRemoveSecondaryPin={onRemoveSecondaryPin}
                onChangePrimaryPin={onChangePrimaryPin}
                onSetOpeningBalance={onSetOpeningBalance}
                onExportEncryptedBackup={onExportEncryptedBackup}
                onExportCycleCsv={onExportCycleCsv}
                onLoadGuardLog={onLoadGuardLog}
              />
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

const SettingsIconSvg: React.FC = () => (
  <svg width={15} height={15} viewBox="0 0 16 16" fill="none" aria-hidden="true">
    <circle cx="8" cy="8" r="2.1" stroke="currentColor" strokeWidth="1.4" />
    <path
      d="M8 1.8v1.6M8 12.6v1.6M14.2 8h-1.6M3.4 8H1.8M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1M12.4 12.4l-1.1-1.1M4.7 4.7 3.6 3.6"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
    />
    <circle cx="8" cy="8" r="4.4" stroke="currentColor" strokeWidth="1.4" />
  </svg>
);
