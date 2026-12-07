// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  BillingCadence,
  CategoryScope,
  commands,
  DashboardBootstrapPayload_Serialize,
  DebtObligationView_Serialize,
  ExportResultView,
  GuardIncident,
  IbanValidationView,
  ItemKind,
  PaymentStatus,
  RankEntityKind,
  RenameEntityKind,
  SingleExpenseView,
  SubscriptionView_Serialize,
  UpsertBackupTargetInput,
  UpsertCategoryInput_Deserialize,
  UpsertDebtInput_Deserialize,
  UpsertExpenseInput_Deserialize,
  UpsertSubscriptionInput_Deserialize,
} from "../bindings";
import {
  blockMinusKeyDown,
  CalendarDateValue,
  CATEGORY_COLOR_OPTIONS,
  centsToEuInput,
  formatCalendarDateSlash,
  formatLabelWithCurrency,
  parseDecimalToCentsClient,
  sanitizeCurrencyInput,
  sanitizeDashFree,
  sanitizeLiveTextInput,
  stripLeadingPlus,
  todayCalendarDate,
  unwrapCommand,
} from "../api/client";
import { CategoryPicker } from "../components/CategoryPicker";
import { CurrencyPicker } from "../components/CurrencyPicker";
import { FluentDatePicker } from "../components/FluentDatePicker";
import { PlusIcon } from "../components/Icons";
import { useI18n } from "../i18n";
import { ContractReminder, ContractsDrawer, useContracts } from "./ContractsView";
import { SimpleSinglePageView } from "./SimpleSinglePageView";

type EntryModalTab = "expense" | "subscription" | "debt" | "income";

function chunkIbanInput(raw: string): string {
  const clean = raw.replace(/[^a-zA-Z0-9]/g, "").toUpperCase();
  const chunks: string[] = [];
  for (let i = 0; i < clean.length; i += 4) {
    chunks.push(clean.slice(i, i + 4));
  }
  return chunks.join(" ");
}

interface OverviewViewProps {
  payload: DashboardBootstrapPayload_Serialize;
  cycleOffset: number;
  autoLockMinutes: number;
  onChangeAutoLockMinutes: (minutes: number) => void;
  onWithNativeDialogPaused: <T>(fn: () => Promise<T>) => Promise<T>;
  onChangeCycleOffset: (nextOffset: number) => void;
  onRecordSalary: (salaryRaw: string, paydayDay: number, currencyCode: string | null) => Promise<void>;
  onUpsertExpense: (input: UpsertExpenseInput_Deserialize) => Promise<void>;
  onDeleteExpense: (id: string) => Promise<void>;
  onUpsertSubscription: (input: UpsertSubscriptionInput_Deserialize) => Promise<void>;
  onDeleteSubscription: (id: string) => Promise<void>;
  onMarkDueSubscriptionsPaid: () => Promise<void>;
  onUpsertCategory: (input: UpsertCategoryInput_Deserialize) => Promise<string | void>;
  onDeleteCategory: (id: string, reassignToCategoryId?: string | null) => Promise<void>;
  onUpsertDebt: (input: UpsertDebtInput_Deserialize) => Promise<void>;
  onDeleteDebt: (id: string) => Promise<void>;
  onValidateIban: (raw: string) => Promise<IbanValidationView>;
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
  onUpdatePreferences: (backupFolder: string | null, privacyBlurOnUnfocus: boolean) => Promise<void>;
  onSetAllowScreenCapture: (allow: boolean) => Promise<void>;
  onUpsertBackupTarget: (input: UpsertBackupTargetInput) => Promise<void>;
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
  onLoadGuardLog: () => Promise<GuardIncident[]>;
}

export const OverviewView: React.FC<OverviewViewProps> = ({
  payload,
  cycleOffset,
  autoLockMinutes,
  onChangeAutoLockMinutes,
  onWithNativeDialogPaused,
  onChangeCycleOffset,
  onRecordSalary,
  onUpsertExpense,
  onDeleteExpense,
  onUpsertSubscription,
  onDeleteSubscription,
  onMarkDueSubscriptionsPaid,
  onUpsertCategory,
  onDeleteCategory,
  onUpsertDebt,
  onDeleteDebt,
  onValidateIban,
  onCopyIban,
  onTogglePaid,
  onMoveRank,
  onRenameInline,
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
  onLoadGuardLog,
}) => {
  const { t, monthNamesFull } = useI18n();
  const { cycle_header, categories, salary_schedule, settings } = payload;

  const { overview: contracts, setOverview: setContracts } = useContracts(payload);
  const [contractsOpen, setContractsOpen] = useState(false);
  const dueContracts = contracts?.contracts.filter((c) => c.reminder_due).length ?? 0;

  const [activeModal, setActiveModal] = useState<null | "entry" | "guardLog">(null);
  const [entryTab, setEntryTab] = useState<EntryModalTab>("expense");

  const expenseCategories = useMemo(
    () => categories.filter((c) => c.scope === "SingleExpenses"),
    [categories]
  );
  const subCategories = useMemo(
    () => categories.filter((c) => c.scope === "Subscriptions"),
    [categories]
  );
  const debtCategories = useMemo(
    () => categories.filter((c) => c.scope === "Debts"),
    [categories]
  );

  // 1. Single Expense Form State
  const [editingExpense, setEditingExpense] = useState<SingleExpenseView | null>(null);
  const [expTitle, setExpTitle] = useState("");
  const [expAmount, setExpAmount] = useState("");
  const [expDate, setExpDate] = useState<CalendarDateValue>(
    () => cycle_header.today_date ?? todayCalendarDate()
  );
  const [expCategoryId, setExpCategoryId] = useState(expenseCategories[0]?.id ?? "");
  const [expStatus, setExpStatus] = useState<PaymentStatus>("Open");

  // 2. Subscription Form State
  const [editingSub, setEditingSub] = useState<SubscriptionView_Serialize | null>(null);
  const [subTitle, setSubTitle] = useState("");
  const [subAmount, setSubAmount] = useState("");
  const [subCadence, setSubCadence] = useState<BillingCadence>("Monthly");
  const [subBillingDay, setSubBillingDay] = useState("1");
  const [subBillingMonth, setSubBillingMonth] = useState<number>(0);
  const [subCategoryId, setSubCategoryId] = useState(subCategories[0]?.id ?? "");
  const [subActive, setSubActive] = useState(true);

  // 3. Debt Form State
  const [editingDebt, setEditingDebt] = useState<DebtObligationView_Serialize | null>(null);
  const [debtCreditor, setDebtCreditor] = useState("");
  const [debtIban, setDebtIban] = useState("");
  const [debtIbanStatus, setDebtIbanStatus] = useState<IbanValidationView | null>(null);
  const [debtCategoryId, setDebtCategoryId] = useState(debtCategories[0]?.id ?? "");
  const [debtPrincipal, setDebtPrincipal] = useState("");
  const [debtInstallment, setDebtInstallment] = useState("");
  const [debtInitialPaid, setDebtInitialPaid] = useState("0,00");
  const [debtActive, setDebtActive] = useState(true);
  const debtIbanReqIdRef = useRef(0);
  // false, solange eine gespeicherte IBAN noch lädt: Speichern würde sie sonst löschen.
  const debtIbanReadyRef = useRef(true);
  const debtIbanCheckIdRef = useRef(0);

  // 4. Income / Payday / Opening Balance Form State
  const [salaryDraft, setSalaryDraft] = useState(
    centsToEuInput(salary_schedule.base_net_salary_cents)
  );
  const [paydayDraft, setPaydayDraft] = useState(String(salary_schedule.payday_day));
  const [currencyDraft, setCurrencyDraft] = useState(salary_schedule.currency_code);
  const [openingDraft, setOpeningDraft] = useState(
    centsToEuInput(settings.opening_balance_cents)
  );
  const [openingNegDraft, setOpeningNegDraft] = useState(settings.opening_balance_cents < 0);

  const [modalError, setModalError] = useState<string | null>(null);
  const [modalSaving, setModalSaving] = useState(false);
  const [guardLog, setGuardLog] = useState<GuardIncident[]>([]);

  useEffect(() => {
    if (!activeModal) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setActiveModal(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeModal]);

  const resetAllModalDrafts = () => {
    setEditingExpense(null);
    setExpTitle("");
    setExpAmount("");
    setExpDate(cycle_header.today_date ?? todayCalendarDate());
    setExpCategoryId(expenseCategories[0]?.id ?? "");
    setExpStatus("Open");

    setEditingSub(null);
    setSubTitle("");
    setSubAmount("");
    setSubCadence("Monthly");
    setSubBillingDay("1");
    setSubBillingMonth(0);
    setSubCategoryId(subCategories[0]?.id ?? "");
    setSubActive(true);

    setEditingDebt(null);
    debtIbanReqIdRef.current += 1;
    debtIbanReadyRef.current = true;
    debtIbanCheckIdRef.current += 1;
    setDebtCreditor("");
    setDebtIban("");
    setDebtIbanStatus(null);
    setDebtCategoryId(debtCategories[0]?.id ?? "");
    setDebtPrincipal("");
    setDebtInstallment("");
    setDebtInitialPaid("0,00");
    setDebtActive(true);

    setSalaryDraft(centsToEuInput(salary_schedule.base_net_salary_cents));
    setPaydayDraft(String(salary_schedule.payday_day));
    setCurrencyDraft(salary_schedule.currency_code);
    setOpeningDraft(centsToEuInput(settings.opening_balance_cents));
    setOpeningNegDraft(settings.opening_balance_cents < 0);

    setModalError(null);
  };

  const openEntryModal = (tab: EntryModalTab) => {
    resetAllModalDrafts();
    setEntryTab(tab);
    setActiveModal("entry");
  };

  const openEditExpenseModal = (exp: SingleExpenseView) => {
    resetAllModalDrafts();
    setEditingExpense(exp);
    setExpTitle(exp.title);
    setExpAmount(centsToEuInput(exp.amount_cents));
    setExpDate(exp.occurred_date);
    setExpCategoryId(exp.category_id);
    setExpStatus(exp.payment_status);
    setEntryTab("expense");
    setActiveModal("entry");
  };

  const openEditSubModal = (sub: SubscriptionView_Serialize) => {
    resetAllModalDrafts();
    setEditingSub(sub);
    setSubTitle(sub.title);
    setSubAmount(centsToEuInput(sub.amount_cents));
    setSubCadence(sub.cadence);
    setSubBillingDay(String(sub.billing_day));
    setSubBillingMonth(sub.billing_month ?? 0);
    setSubCategoryId(sub.category_id);
    setSubActive(sub.active);
    setEntryTab("subscription");
    setActiveModal("entry");
  };

  const openEditDebtModal = (debt: DebtObligationView_Serialize) => {
    resetAllModalDrafts();
    setEditingDebt(debt);
    setDebtCreditor(debt.creditor_name);
    if (debt.has_iban) {
      const reqId = ++debtIbanReqIdRef.current;
      debtIbanReadyRef.current = false;
      void unwrapCommand(commands.revealDebtIban(debt.id))
        .then((iban) => {
          if (debtIbanReqIdRef.current === reqId) {
            debtIbanReadyRef.current = true;
            setDebtIban(iban);
          }
        })
        .catch(() => {});
    }
    setDebtCategoryId(debt.category_id);
    setDebtPrincipal(centsToEuInput(debt.total_principal_cents));
    setDebtInstallment(centsToEuInput(debt.monthly_installment_cents));
    setDebtInitialPaid(centsToEuInput(debt.initial_paid_cents));
    setDebtActive(debt.active);
    setEntryTab("debt");
    setActiveModal("entry");
  };

  const ensureCategoryInScope = async (
    chosenId: string,
    scope: CategoryScope
  ): Promise<string> => {
    if (categories.some((c) => c.id === chosenId && c.scope === scope)) {
      return chosenId;
    }
    const existing = categories.find((c) => c.scope === scope);
    if (existing) return existing.id;
    const created = await onUpsertCategory({
      id: null,
      title: "General",
      color_token: CATEGORY_COLOR_OPTIONS[0].hex,
      scope,
    });
    return typeof created === "string" ? created : "";
  };

  const handleSaveEntryModal = async (e: React.FormEvent) => {
    e.preventDefault();
    setModalError(null);
    setModalSaving(true);
    try {
      if (entryTab === "expense") {
        if (
          !expDate ||
          !Number.isInteger(expDate.year) ||
          expDate.month < 1 ||
          expDate.month > 12 ||
          expDate.day < 1 ||
          expDate.day > 31
        ) {
          throw new Error("Select a valid transaction date.");
        }
        const catId = await ensureCategoryInScope(expCategoryId, "SingleExpenses");
        if (!catId) throw new Error("Select or create an expense category.");
        await onUpsertExpense({
          id: editingExpense ? editingExpense.id : null,
          title: sanitizeDashFree(expTitle),
          amount_raw: expAmount.trim(),
          occurred_date: expDate,
          occurred_on: formatCalendarDateSlash(expDate),
          category_id: catId,
          payment_status: expStatus,
        });
      } else if (entryTab === "subscription") {
        const day = Number.parseInt(subBillingDay, 10);
        if (!Number.isFinite(day) || day < 1 || day > 31) {
          throw new Error("Billing day must be between 1 and 31.");
        }
        const catId = await ensureCategoryInScope(subCategoryId, "Subscriptions");
        if (!catId) throw new Error("Select or create a subscription category.");
        await onUpsertSubscription({
          id: editingSub ? editingSub.id : null,
          title: sanitizeDashFree(subTitle),
          amount_raw: subAmount.trim(),
          cadence: subCadence,
          billing_day: day,
          billing_month: subCadence === "Yearly" ? subBillingMonth : 0,
          category_id: catId,
          active: subActive,
        });
      } else if (entryTab === "debt") {
        if (!debtIbanReadyRef.current) {
          throw new Error("The stored IBAN is still loading. Close this dialog and try again.");
        }
        const catId = await ensureCategoryInScope(debtCategoryId, "Debts");
        if (!catId) throw new Error("Select or create a debt category.");
        await onUpsertDebt({
          id: editingDebt ? editingDebt.id : null,
          creditor_name: sanitizeDashFree(debtCreditor),
          iban_raw: debtIban.trim() ? debtIban.trim() : null,
          category_id: catId,
          total_principal_raw: debtPrincipal.trim(),
          monthly_installment_raw: debtInstallment.trim(),
          initial_paid_raw: debtInitialPaid.trim() || "0,00",
          active: debtActive,
        });
      } else {
        const parsedDay = Number.parseInt(paydayDraft, 10);
        if (!Number.isFinite(parsedDay) || parsedDay < 1 || parsedDay > 31) {
          throw new Error("Payday must be a day between 1 and 31.");
        }
        const openCents = parseDecimalToCentsClient(openingDraft || "0", true);
        if (openCents === null) {
          throw new Error(t.invalidOpeningBalanceError);
        }
        const signedOpen = openingNegDraft ? -openCents : openCents;
        if (signedOpen !== settings.opening_balance_cents) {
          await onSetOpeningBalance(signedOpen);
        }
        await onRecordSalary(
          salaryDraft.trim() || "0,00",
          parsedDay,
          currencyDraft.trim().toUpperCase() || null
        );
      }
      setActiveModal(null);
      // Die IBAN nicht länger als nötig im Speicher der Oberfläche halten.
      setDebtIban("");
    } catch (err) {
      setModalError(err instanceof Error ? err.message : "Unable to save entry.");
    } finally {
      setModalSaving(false);
    }
  };

  const handleDebtIbanChange = async (rawValue: string) => {
    const chunked = chunkIbanInput(rawValue);
    // Eine Eingabe von Hand gewinnt gegen eine noch ladende gespeicherte IBAN.
    debtIbanReqIdRef.current += 1;
    debtIbanReadyRef.current = true;
    const checkId = ++debtIbanCheckIdRef.current;
    setDebtIban(chunked);
    const compact = chunked.replace(/\s+/g, "");
    if (!compact) {
      setDebtIbanStatus(null);
      return;
    }
    try {
      const check = await onValidateIban(compact);
      if (checkId === debtIbanCheckIdRef.current) setDebtIbanStatus(check);
    } catch {
      if (checkId === debtIbanCheckIdRef.current) setDebtIbanStatus(null);
    }
  };

  const currency = salary_schedule.currency_code;

  return (
    <>
      <ContractReminder overview={contracts} onOpen={() => setContractsOpen(true)} />
      <SimpleSinglePageView
        topbarExtra={
          <button type="button" className="btn btn-sm" onClick={() => setContractsOpen(true)}>
            <span>{t.contractsTitle}</span>
            {dueContracts > 0 && <span className="contract-badge">{dueContracts}</span>}
          </button>
        }
        payload={payload}
        cycleOffset={cycleOffset}
        autoLockMinutes={autoLockMinutes}
        onChangeAutoLockMinutes={onChangeAutoLockMinutes}
        onWithNativeDialogPaused={onWithNativeDialogPaused}
        onChangeCycleOffset={onChangeCycleOffset}
        onOpenEntryModal={openEntryModal}
        onUpsertExpense={onUpsertExpense}
        ensureCategoryInScope={ensureCategoryInScope}
        onEditExpense={openEditExpenseModal}
        onDeleteExpense={onDeleteExpense}
        onUpsertSubscription={onUpsertSubscription}
        onEditSubscription={openEditSubModal}
        onDeleteSubscription={onDeleteSubscription}
        onMarkDueSubscriptionsPaid={onMarkDueSubscriptionsPaid}
        onEditDebt={openEditDebtModal}
        onDeleteDebt={onDeleteDebt}
        onCopyIban={onCopyIban}
        onTogglePaid={onTogglePaid}
        onMoveRank={onMoveRank}
        onRenameInline={onRenameInline}
        onUpsertCategory={onUpsertCategory}
        onDeleteCategory={onDeleteCategory}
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
        onDismissGuardNotice={onDismissGuardNotice}
        onOpenGuardLog={async () => {
          setActiveModal("guardLog");
          const items = await onLoadGuardLog().catch(() => []);
          setGuardLog(items);
        }}
        onLoadGuardLog={onLoadGuardLog}
      />

      {contractsOpen && contracts && (
        <ContractsDrawer
          overview={contracts}
          currency={salary_schedule.currency_code}
          onChange={setContracts}
          onClose={() => setContractsOpen(false)}
        />
      )}

      {/* Unified Entry Modal: Single Expense | Subscription | Debt | Income & Balance */}
      {activeModal === "entry" && (
        <div className="modal-backdrop" onClick={() => setActiveModal(null)}>
          <div
            className="modal-panel"
            style={{ overflow: "visible", maxWidth: 570 }}
            onClick={(e) => e.stopPropagation()}
          >
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                marginBottom: 12,
              }}
            >
              <h3 style={{ margin: 0, fontSize: 16 }}>
                {editingExpense
                  ? `${t.editItem}: ${editingExpense.title}`
                  : editingSub
                  ? `${t.editItem}: ${editingSub.title}`
                  : editingDebt
                  ? `${t.editItem}: ${editingDebt.creditor_name}`
                  : stripLeadingPlus(t.addEntryButton)}
              </h3>
              <button type="button" className="btn btn-sm" onClick={() => setActiveModal(null)}>
                {t.close}
              </button>
            </div>

            {!editingExpense && !editingSub && !editingDebt && (
              <div className="pill-group" style={{ marginBottom: 14 }}>
                {(
                  [
                    { id: "expense" as EntryModalTab, label: t.entryTypeExpense },
                    { id: "subscription" as EntryModalTab, label: t.entryTypeSubscription },
                    { id: "debt" as EntryModalTab, label: t.entryTypeDebt },
                    { id: "income" as EntryModalTab, label: t.entryTypeIncome },
                  ] as const
                ).map((tab) => (
                  <button
                    key={tab.id}
                    type="button"
                    className={`pill-btn ${entryTab === tab.id ? "active" : ""}`}
                    style={{
                      flex: "1 1 auto",
                      height: 30,
                      padding: "0 10px",
                      fontSize: 11.5,
                      whiteSpace: "nowrap",
                    }}
                    onClick={() => {
                      setModalError(null);
                      setEntryTab(tab.id);
                    }}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>
            )}

            {modalError && <div className="error-banner">{modalError}</div>}

            <form
              onSubmit={handleSaveEntryModal}
              style={{ display: "flex", flexDirection: "column", gap: 12 }}
            >
              {entryTab === "expense" && (
                <>
                  <div>
                    <label className="field-label">{t.colTitle}</label>
                    <input
                      type="text"
                      className="input"
                      value={expTitle}
                      onChange={(e) => setExpTitle(sanitizeLiveTextInput(e.target.value))}
                      placeholder={t.quickTitlePlaceholder}
                      autoFocus
                    />
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr 1.25fr", gap: 10 }}>
                    <div>
                      <label className="field-label">
                        {formatLabelWithCurrency(t.amountLabel, currency)}
                      </label>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={expAmount}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setExpAmount(sanitizeCurrencyInput(e.target.value))}
                        placeholder={t.quickAmountPlaceholder}
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.quickDateLabel}</label>
                      <FluentDatePicker value={expDate} onChange={setExpDate} />
                    </div>
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 10, alignItems: "end" }}>
                    <div>
                      <label className="field-label">{t.categoryLabel}</label>
                      <CategoryPicker
                        scope="SingleExpenses"
                        variant="input"
                        categories={categories}
                        selectedId={expCategoryId || (expenseCategories[0]?.id ?? "")}
                        onSelect={setExpCategoryId}
                        onCreateCategory={(title, colorToken, scope) =>
                          onUpsertCategory({ id: null, title, color_token: colorToken, scope })
                        }
                        onRenameCategory={(catId, nextTitle) => onRenameInline("Category", catId, nextTitle)}
                        onUpdateCategoryColor={async (cat, nextColorToken) => {
                          await onUpsertCategory({
                            id: cat.id,
                            title: cat.title,
                            color_token: nextColorToken,
                            scope: cat.scope,
                          });
                        }}
                        onDeleteCategory={onDeleteCategory}
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.colStatus}</label>
                      <button
                        type="button"
                        className={`status-toggle-pill ${expStatus === "Paid" ? "paid" : "open"}`}
                        style={{ height: 30, padding: "0 14px" }}
                        onClick={() => setExpStatus((v) => (v === "Paid" ? "Open" : "Paid"))}
                      >
                        {expStatus === "Paid" ? t.paidStatus : t.openStatus}
                      </button>
                    </div>
                  </div>
                </>
              )}

              {entryTab === "subscription" && (
                <>
                  <div>
                    <label className="field-label">{t.colTitle}</label>
                    <input
                      type="text"
                      className="input"
                      value={subTitle}
                      onChange={(e) => setSubTitle(sanitizeLiveTextInput(e.target.value))}
                      placeholder={t.quickAddSubPlaceholder}
                      autoFocus
                    />
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 90px", gap: 10 }}>
                    <div>
                      <label className="field-label">
                        {formatLabelWithCurrency(t.amountLabel, currency)}
                      </label>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={subAmount}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setSubAmount(sanitizeCurrencyInput(e.target.value))}
                        placeholder={t.quickAddAmountPlaceholder}
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.cadenceLabel}</label>
                      <select
                        className="input"
                        value={subCadence}
                        onChange={(e) => setSubCadence(e.target.value as BillingCadence)}
                      >
                        <option value="Monthly">{t.cadenceMonthly}</option>
                        <option value="Yearly">{t.cadenceYearly}</option>
                      </select>
                    </div>
                    <div>
                      <label className="field-label">{t.billingDayPrefix}</label>
                      <input
                        type="number"
                        min={1}
                        max={31}
                        className="input tabular-nums"
                        value={subBillingDay}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setSubBillingDay(e.target.value)}
                      />
                    </div>
                  </div>

                  {subCadence === "Yearly" && (
                    <div>
                      <label className="field-label">{t.billingMonthLabel}</label>
                      <select
                        className="input"
                        value={subBillingMonth}
                        onChange={(e) => setSubBillingMonth(Number.parseInt(e.target.value, 10) || 0)}
                      >
                        <option value={0}>{t.spreadMonthlyOption}</option>
                        {monthNamesFull.map((mName, idx) => (
                          <option key={idx + 1} value={idx + 1}>
                            {mName}
                          </option>
                        ))}
                      </select>
                    </div>
                  )}

                  <div style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 10, alignItems: "end" }}>
                    <div>
                      <label className="field-label">{t.categoryLabel}</label>
                      <CategoryPicker
                        scope="Subscriptions"
                        variant="input"
                        categories={categories}
                        selectedId={subCategoryId || (subCategories[0]?.id ?? "")}
                        onSelect={setSubCategoryId}
                        onCreateCategory={(title, colorToken, scope) =>
                          onUpsertCategory({ id: null, title, color_token: colorToken, scope })
                        }
                        onRenameCategory={(catId, nextTitle) => onRenameInline("Category", catId, nextTitle)}
                        onUpdateCategoryColor={async (cat, nextColorToken) => {
                          await onUpsertCategory({
                            id: cat.id,
                            title: cat.title,
                            color_token: nextColorToken,
                            scope: cat.scope,
                          });
                        }}
                        onDeleteCategory={onDeleteCategory}
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.colStatus}</label>
                      <button
                        type="button"
                        className={`status-toggle-pill ${subActive ? "paid" : "open"}`}
                        style={{ height: 30, padding: "0 14px" }}
                        onClick={() => setSubActive((v) => !v)}
                      >
                        {subActive ? t.activeLabel : t.pausedLabel}
                      </button>
                    </div>
                  </div>
                </>
              )}

              {entryTab === "debt" && (
                <>
                  <div style={{ display: "grid", gridTemplateColumns: "1.2fr 1fr auto", gap: 10, alignItems: "end" }}>
                    <div>
                      <label className="field-label">{t.creditorNameLabel}</label>
                      <input
                        type="text"
                        className="input"
                        value={debtCreditor}
                        onChange={(e) => setDebtCreditor(sanitizeLiveTextInput(e.target.value))}
                        placeholder={t.creditorPlaceholder}
                        autoFocus
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.categoryLabel}</label>
                      <CategoryPicker
                        scope="Debts"
                        variant="input"
                        categories={categories}
                        selectedId={debtCategoryId || (debtCategories[0]?.id ?? "")}
                        onSelect={setDebtCategoryId}
                        onCreateCategory={(title, colorToken, scope) =>
                          onUpsertCategory({ id: null, title, color_token: colorToken, scope })
                        }
                        onRenameCategory={(catId, nextTitle) => onRenameInline("Category", catId, nextTitle)}
                        onUpdateCategoryColor={async (cat, nextColorToken) => {
                          await onUpsertCategory({
                            id: cat.id,
                            title: cat.title,
                            color_token: nextColorToken,
                            scope: cat.scope,
                          });
                        }}
                        onDeleteCategory={onDeleteCategory}
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.colStatus}</label>
                      <button
                        type="button"
                        className={`status-toggle-pill ${debtActive ? "paid" : "open"}`}
                        style={{ height: 30, padding: "0 14px" }}
                        onClick={() => setDebtActive((v) => !v)}
                      >
                        {debtActive ? t.activeLabel : t.pausedLabel}
                      </button>
                    </div>
                  </div>

                  <div>
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                      <label className="field-label">{t.ibanLabel}</label>
                      {debtIbanStatus && (
                        <span className={`status-badge ${debtIbanStatus.valid ? "emerald" : "coral"}`}>
                          {debtIbanStatus.message}
                        </span>
                      )}
                    </div>
                    <input
                      type="text"
                      className="input tabular-nums"
                      value={debtIban}
                      onChange={(e) => void handleDebtIbanChange(e.target.value)}
                      placeholder={t.ibanPlaceholder}
                    />
                  </div>

                  <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: 10 }}>
                    <div>
                      <label className="field-label">
                        {formatLabelWithCurrency(t.totalPrincipalLabel, currency)}
                      </label>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={debtPrincipal}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setDebtPrincipal(sanitizeCurrencyInput(e.target.value))}
                        placeholder="500,00"
                      />
                    </div>
                    <div>
                      <label className="field-label">
                        {formatLabelWithCurrency(t.monthlyInstallmentLabel, currency)}
                      </label>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={debtInstallment}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setDebtInstallment(sanitizeCurrencyInput(e.target.value))}
                        placeholder="50,00"
                      />
                    </div>
                    <div>
                      <label className="field-label">
                        {formatLabelWithCurrency(t.initialPaidLabel, currency)}
                      </label>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={debtInitialPaid}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setDebtInitialPaid(sanitizeCurrencyInput(e.target.value))}
                        placeholder="0,00"
                      />
                    </div>
                  </div>
                </>
              )}

              {entryTab === "income" && (
                <>
                  <div style={{ display: "grid", gridTemplateColumns: "1fr 104px 120px", gap: 10 }}>
                    <div>
                      <label className="field-label">
                        {formatLabelWithCurrency(t.monthlySalaryLabel, currencyDraft)}
                      </label>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={salaryDraft}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setSalaryDraft(sanitizeCurrencyInput(e.target.value))}
                        placeholder="0,00"
                        autoFocus
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.paydayLabel}</label>
                      <input
                        type="number"
                        min={1}
                        max={31}
                        className="input tabular-nums"
                        value={paydayDraft}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setPaydayDraft(e.target.value)}
                      />
                    </div>
                    <div>
                      <label className="field-label">{t.currencyLabel}</label>
                      <CurrencyPicker
                        value={currencyDraft}
                        onChange={setCurrencyDraft}
                        align="right"
                      />
                    </div>
                  </div>

                  <div>
                    <label className="field-label">{t.openingBalanceTitle}</label>
                    <div style={{ display: "flex", gap: 8 }}>
                      <button
                        type="button"
                        className={`btn btn-sm ${openingNegDraft ? "btn-danger" : ""}`}
                        onClick={() => setOpeningNegDraft((v) => !v)}
                      >
                        {openingNegDraft ? t.overdraftLabel : t.balanceLabel}
                      </button>
                      <input
                        type="text"
                        className="input tabular-nums"
                        value={openingDraft}
                        onKeyDown={blockMinusKeyDown}
                        onChange={(e) => setOpeningDraft(sanitizeCurrencyInput(e.target.value))}
                        placeholder="0,00"
                      />
                    </div>
                  </div>

                  <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                    {t.salaryNonRetroactiveHint}
                  </div>
                </>
              )}

              <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
                <button type="button" className="btn" onClick={() => setActiveModal(null)}>
                  {t.cancel}
                </button>
                <button type="submit" className="btn btn-primary" disabled={modalSaving}>
                  <PlusIcon />
                  <span>{t.save}</span>
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Guard Log Modal */}
      {activeModal === "guardLog" && (
        <div className="modal-backdrop" onClick={() => setActiveModal(null)}>
          <div className="modal-panel" onClick={(e) => e.stopPropagation()}>
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                marginBottom: 14,
              }}
            >
              <h3 style={{ margin: 0, fontSize: 16 }}>{t.localGuardLogTitle}</h3>
              <button type="button" className="btn btn-sm" onClick={() => setActiveModal(null)}>
                {t.close}
              </button>
            </div>
            {guardLog.length === 0 ? (
              <p style={{ color: "var(--text-secondary)", margin: 0 }}>{t.noGuardIncidents}</p>
            ) : (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: 8,
                  maxHeight: 300,
                  overflowY: "auto",
                }}
              >
                {guardLog.map((inc) => (
                  <div key={inc.id} className="fluent-card-compact">
                    <div
                      style={{
                        display: "flex",
                        justifyContent: "space-between",
                        marginBottom: 4,
                      }}
                    >
                      <strong className="text-amber">{inc.process_name}</strong>
                      <span
                        className="tabular-nums"
                        style={{ color: "var(--text-muted)", fontSize: 11.5 }}
                      >
                        {inc.timestamp_human}
                      </span>
                    </div>
                    <div
                      className="selectable-text"
                      style={{ color: "var(--text-secondary)", fontSize: 12 }}
                    >
                      {inc.file_touched}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </>
  );
};
