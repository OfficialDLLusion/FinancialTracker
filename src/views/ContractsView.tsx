// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useCallback, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import {
  commands,
  ContractsOverview_Serialize,
  ContractView_Serialize,
  DetectedContractView,
  NoticeUnit,
} from "../bindings";
import {
  blockMinusKeyDown,
  buildEuDate,
  CommandResult,
  formatLabelWithCurrency,
  sanitizeCurrencyInput,
  todayCalendarDate,
  unwrapCommand,
} from "../api/client";
import { AlertTriangleIcon, CheckIcon, CopyIcon, PlusIcon } from "../components/Icons";
import { useI18n } from "../i18n";
import { UiStrings } from "../strings";
import { DomainError } from "../bindings";

type Overview = ContractsOverview_Serialize;
type Contract = ContractView_Serialize;

type Screen =
  | { kind: "list" }
  | { kind: "form"; contract?: Contract; detected?: DetectedContractView }
  | { kind: "letter"; contract: Contract };

/** Lädt die Verträge neu, sobald sich die Daten des Tresors ändern. */
export function useContracts(payload: unknown) {
  const [overview, setOverview] = useState<Overview | null>(null);
  useEffect(() => {
    let current = true;
    unwrapCommand(commands.getContracts())
      .then((next) => {
        if (current) setOverview(next);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [payload]);
  return { overview, setOverview };
}

function daysLeftLabel(t: UiStrings, days: number): string {
  if (days <= 0) return t.upcomingToday;
  if (days === 1) return t.upcomingTomorrow;
  return `${t.upcomingInPrefix} ${days} ${t.upcomingDaysSuffix}`;
}

function intervalLabel(t: UiStrings, months: number): string {
  if (months === 1) return t.cadenceMonthly;
  if (months === 12) return t.cadenceYearly;
  return `${months} ${t.contractUnitMonths}`;
}

/** Ganzzahlige Cent als Text nach "12,34", ohne Umweg über Gleitkomma. */
function centsTextToInput(cents: string): string {
  const padded = cents.padStart(3, "0");
  return `${padded.slice(0, -2)},${padded.slice(-2)}`;
}

/** Erinnerung an anstehende Kündigungsfristen, nur im entsperrten Fenster. */
export const ContractReminder: React.FC<{
  overview: Overview | null;
  onOpen: () => void;
}> = ({ overview, onOpen }) => {
  const { t, formatDate } = useI18n();
  const [dismissed, setDismissed] = useState(false);
  const due = overview?.contracts.filter((c) => c.reminder_due) ?? [];
  if (dismissed || due.length === 0) return null;
  const text = due
    .map((c) => `${c.title} (${c.cancel_by ? formatDate(c.cancel_by) : ""})`)
    .join(" · ");
  return (
    <div className="contract-reminder" role="status">
      <AlertTriangleIcon size={15} />
      <span className="contract-reminder-text" title={text}>
        <strong>{t.contractReminder}:</strong> {text}
      </span>
      <button type="button" className="btn btn-sm" onClick={onOpen}>
        {t.contractsTitle}
      </button>
      <button type="button" className="btn btn-sm btn-ghost" onClick={() => setDismissed(true)}>
        {t.dismiss}
      </button>
    </div>
  );
};

interface ContractsDrawerProps {
  overview: Overview;
  currency: string;
  onChange: (next: Overview) => void;
  onClose: () => void;
}

export const ContractsDrawer: React.FC<ContractsDrawerProps> = ({
  overview,
  currency,
  onChange,
  onClose,
}) => {
  const { t, formatDate } = useI18n();
  const [screen, setScreen] = useState<Screen>({ kind: "list" });
  const [error, setError] = useState<string | null>(null);

  const back = useCallback(() => {
    setError(null);
    setScreen({ kind: "list" });
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (screen.kind === "list") onClose();
      else back();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [screen.kind, onClose, back]);

  /** Führt einen Befehl aus und übernimmt die neue Übersicht. Liefert, ob es geklappt hat. */
  const run = async (action: Promise<CommandResult<Overview, DomainError>>): Promise<boolean> => {
    setError(null);
    try {
      onChange(await unwrapCommand(action));
      return true;
    } catch (err) {
      setError(err instanceof Error ? err.message : t.actionFailed);
      return false;
    }
  };

  const heading =
    screen.kind === "letter"
      ? t.contractLetter
      : screen.kind === "form"
      ? screen.contract?.title ?? t.contractTrack
      : t.contractsTitle;

  return (
    <div
      className="simple-drawer-backdrop"
      // Im Formular und im Schreiben soll ein Klick daneben keine Eingaben verwerfen.
      onClick={screen.kind === "list" ? onClose : undefined}
      role="dialog"
      aria-modal="true"
      aria-label={heading}
    >
      <div className="simple-settings-drawer" onClick={(e) => e.stopPropagation()}>
        <div className="simple-drawer-header">
          <div>
            <div className="page-caption">
              {screen.kind === "letter"
                ? screen.contract.title
                : `${overview.monthly_total_formatted} ${t.perMonthUnit}`}
            </div>
            <h2 style={{ margin: 0, fontSize: 18, fontWeight: 700 }}>{heading}</h2>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            {screen.kind === "list" ? (
              <button
                type="button"
                className="btn btn-sm btn-primary"
                onClick={() => setScreen({ kind: "form" })}
              >
                <PlusIcon size={12} />
                <span>{t.quickAddSubmit}</span>
              </button>
            ) : (
              <button type="button" className="btn btn-sm" onClick={back}>
                {t.backStep}
              </button>
            )}
            <button type="button" className="btn btn-sm" onClick={onClose}>
              {t.close}
            </button>
          </div>
        </div>

        <div className="simple-drawer-body">
          {error && (
            <div className="error-banner" role="alert" style={{ marginBottom: 14 }}>
              {error}
            </div>
          )}

          {screen.kind === "list" && (
            <>
              <section className="contracts-section">
                {overview.contracts.length === 0 && (
                  <p style={{ color: "var(--text-muted)", margin: 0 }}>{t.contractsEmpty}</p>
                )}
                {overview.contracts.map((c) => (
                  <div
                    key={c.id}
                    className={`contract-row ${c.reminder_due ? "is-due" : ""} ${
                      c.cancelled ? "is-cancelled" : ""
                    }`}
                  >
                    <div className="contract-main">
                      <div className="contract-name">{c.title}</div>
                      <div className="contract-meta contract-deadline">
                        <ContractStatus contract={c} formatDate={formatDate} t={t} />
                      </div>
                    </div>
                    <div className="contract-amount tabular-nums">
                      {c.amount_formatted}
                      <div className="contract-meta">{intervalLabel(t, c.interval_months)}</div>
                    </div>
                    <div className="contract-actions">
                      {c.reminder_due && (
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => void run(commands.keepContract(c.id))}
                        >
                          {t.contractKeep}
                        </button>
                      )}
                      {!c.cancelled && (
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => setScreen({ kind: "letter", contract: c })}
                        >
                          {t.contractLetter}
                        </button>
                      )}
                      <button
                        type="button"
                        className="btn btn-sm btn-ghost"
                        onClick={() => setScreen({ kind: "form", contract: c })}
                      >
                        {t.editItem}
                      </button>
                    </div>
                  </div>
                ))}
              </section>

              {overview.detected.length > 0 && (
                <section className="contracts-section">
                  <h3>{t.contractsDetected}</h3>
                  {overview.detected.map((d) => (
                    <div key={d.source_key} className="contract-row">
                      <div className="contract-main">
                        <div className="contract-name">{d.title}</div>
                      </div>
                      <div className="contract-amount tabular-nums">
                        {d.amount_formatted}
                        <div className="contract-meta">{intervalLabel(t, d.interval_months)}</div>
                      </div>
                      <div className="contract-actions">
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => setScreen({ kind: "form", detected: d })}
                        >
                          {t.contractTrack}
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-ghost"
                          onClick={() => void run(commands.ignoreDetectedContract(d.source_key))}
                        >
                          {t.dismiss}
                        </button>
                      </div>
                    </div>
                  ))}
                </section>
              )}
            </>
          )}

          {screen.kind === "form" && (
            <ContractForm
              contract={screen.contract}
              detected={screen.detected}
              currency={currency}
              run={run}
              onDone={back}
            />
          )}

          {screen.kind === "letter" && (
            <LetterEditor
              contract={screen.contract}
              sender={overview.sender}
              onSenderSaved={(sender) => onChange({ ...overview, sender })}
              onError={setError}
              onMarkCancelled={async () => {
                if (await run(commands.setContractCancelled(screen.contract.id, true))) back();
              }}
            />
          )}
        </div>
      </div>
    </div>
  );
};

const ContractStatus: React.FC<{
  contract: Contract;
  formatDate: (d: { year: number; month: number; day: number }) => string;
  t: UiStrings;
}> = ({ contract: c, formatDate, t }) => {
  const ends = c.ends_on ? `${t.contractEndsOn} ${formatDate(c.ends_on)}` : "";
  if (c.cancelled) return <>{[t.contractCancelled, ends].filter(Boolean).join(" · ")}</>;
  if (c.cancel_by) {
    return (
      <span title={ends}>
        {`${t.contractCancelBy} ${formatDate(c.cancel_by)} · ${daysLeftLabel(t, c.days_left ?? 0)}`}
      </span>
    );
  }
  if (c.ends_on) return <span title={ends}>{t.contractOpenEnded}</span>;
  // Ohne Vertragsbeginn lässt sich keine Frist berechnen.
  return <>{`${t.contractStart}: ?`}</>;
};

interface ContractFormProps {
  contract?: Contract;
  detected?: DetectedContractView;
  currency: string;
  run: (action: Promise<CommandResult<Overview, DomainError>>) => Promise<boolean>;
  onDone: () => void;
}

const ContractForm: React.FC<ContractFormProps> = ({
  contract,
  detected,
  currency,
  run,
  onDone,
}) => {
  const { t } = useI18n();
  const source = contract ?? detected;
  const start = contract?.start_date;
  const [draft, setDraft] = useState({
    title: source?.title ?? "",
    provider: contract?.provider ?? detected?.title ?? "",
    address: contract?.provider_address ?? "",
    customerNo: contract?.customer_number ?? "",
    amount: source ? centsTextToInput(source.amount_cents) : "",
    interval: source?.interval_months ?? 1,
    start: start
      ? `${String(start.year).padStart(4, "0")}-${String(start.month).padStart(2, "0")}-${String(
          start.day
        ).padStart(2, "0")}`
      : "",
    term: String(contract?.term_months ?? 12),
    renewal: String(contract?.renewal_months ?? 0),
    notice: String(contract?.notice_value ?? 1),
    unit: (contract?.notice_unit ?? "Months") as NoticeUnit,
    remind: String(contract?.remind_days ?? 30),
  });
  const [saving, setSaving] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const set = (patch: Partial<typeof draft>) => setDraft((prev) => ({ ...prev, ...patch }));
  // Beträge verknüpfter Abos ändert man am Abo selbst.
  const amountLinked =
    contract?.from_subscription ?? detected?.source_key.startsWith("sub:") ?? false;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const [year, month, day] = draft.start.split("-").map(Number);
    const count = (raw: string) => Math.min(65535, Math.max(0, Number.parseInt(raw, 10) || 0));
    setSaving(true);
    const ok = await run(
      commands.upsertContract({
        id: contract?.id ?? null,
        source_key: detected?.source_key ?? null,
        title: draft.title,
        provider: draft.provider,
        provider_address: draft.address,
        customer_number: draft.customerNo,
        amount_raw: draft.amount,
        interval_months: draft.interval,
        start_date: draft.start ? { year, month, day } : null,
        term_months: count(draft.term),
        renewal_months: count(draft.renewal),
        notice_value: count(draft.notice),
        notice_unit: draft.unit,
        remind_days: count(draft.remind),
      })
    );
    setSaving(false);
    if (ok) onDone();
  };

  const textField = (
    label: string,
    key: "title" | "provider" | "customerNo",
    autoFocus = false
  ) => (
    <label>
      <span className="field-label">{label}</span>
      <input
        type="text"
        className="input"
        maxLength={160}
        value={draft[key]}
        autoFocus={autoFocus}
        required={key === "title"}
        onChange={(e) => set({ [key]: e.target.value })}
      />
    </label>
  );
  const numberInput = (key: "term" | "renewal" | "notice" | "remind", max: number) => (
    <input
      type="number"
      min={0}
      max={max}
      className="input tabular-nums"
      value={draft[key]}
      onKeyDown={blockMinusKeyDown}
      onChange={(e) => set({ [key]: e.target.value })}
    />
  );
  const intervals = [1, 3, 6, 12];

  return (
    <form className="contract-form" onSubmit={submit}>
      {textField(t.colName, "title", true)}
      {textField(t.contractProvider, "provider")}
      <label>
        <span className="field-label">{formatLabelWithCurrency(t.amountLabel, currency)}</span>
        <input
          type="text"
          className="input tabular-nums"
          value={draft.amount}
          disabled={amountLinked}
          onKeyDown={blockMinusKeyDown}
          onChange={(e) => set({ amount: sanitizeCurrencyInput(e.target.value) })}
        />
      </label>
      <label>
        <span className="field-label">{t.cadenceLabel}</span>
        <select
          className="input"
          value={draft.interval}
          disabled={amountLinked}
          onChange={(e) => set({ interval: Number(e.target.value) })}
        >
          {intervals.map((months) => (
            <option key={months} value={months}>
              {intervalLabel(t, months)}
            </option>
          ))}
        </select>
      </label>
      <label>
        <span className="field-label">{t.contractStart}</span>
        <input
          type="date"
          className="input"
          min="1900-01-01"
          max="2200-12-31"
          value={draft.start}
          onChange={(e) => set({ start: e.target.value })}
        />
      </label>
      <label>
        <span className="field-label">{t.contractTerm}</span>
        {numberInput("term", 600)}
      </label>
      <label>
        <span className="field-label">{t.contractRenewal}</span>
        {numberInput("renewal", 600)}
      </label>
      <div>
        <span className="field-label">{t.contractNotice}</span>
        <div className="contract-pair">
          {numberInput("notice", 3650)}
          <select
            className="input"
            value={draft.unit}
            aria-label={t.contractNotice}
            onChange={(e) => set({ unit: e.target.value as NoticeUnit })}
          >
            <option value="Days">{t.upcomingDaysSuffix}</option>
            <option value="Weeks">{t.contractUnitWeeks}</option>
            <option value="Months">{t.contractUnitMonths}</option>
          </select>
        </div>
      </div>
      <label>
        <span className="field-label">{t.contractRemind}</span>
        {numberInput("remind", 365)}
      </label>
      {textField(t.contractCustomerNo, "customerNo")}
      <label className="is-wide">
        <span className="field-label">{t.letterRecipient}</span>
        <textarea
          className="input"
          rows={3}
          maxLength={600}
          value={draft.address}
          onChange={(e) => set({ address: e.target.value })}
        />
      </label>
      <div className="contract-footer">
        {contract && (
          <div className="contract-footer-start" style={{ display: "flex", gap: 8 }}>
            <button
              type="button"
              className={`btn ${confirmDelete ? "btn-danger" : "btn-ghost"}`}
              onClick={async () => {
                // Erst der zweite Klick löscht.
                if (!confirmDelete) setConfirmDelete(true);
                else if (await run(commands.deleteContract(contract.id))) onDone();
              }}
            >
              {confirmDelete ? `${t.deleteItem}?` : t.deleteItem}
            </button>
            <button
              type="button"
              className={`btn ${contract.cancelled ? "is-on" : ""}`}
              aria-pressed={contract.cancelled}
              onClick={async () => {
                if (await run(commands.setContractCancelled(contract.id, !contract.cancelled))) {
                  onDone();
                }
              }}
            >
              {contract.cancelled && <CheckIcon size={12} />}
              <span>{contract.cancelled ? t.contractCancelled : t.contractMarkCancelled}</span>
            </button>
          </div>
        )}
        <button type="submit" className="btn btn-primary" disabled={saving}>
          {t.save}
        </button>
      </div>
    </form>
  );
};

interface LetterEditorProps {
  contract: Contract;
  sender: string;
  onSenderSaved: (sender: string) => void;
  onError: (message: string | null) => void;
  onMarkCancelled: () => Promise<void>;
}

const LetterEditor: React.FC<LetterEditorProps> = ({
  contract,
  sender: savedSender,
  onSenderSaved,
  onError,
  onMarkCancelled,
}) => {
  const { t } = useI18n();
  const now = todayCalendarDate();
  const today = buildEuDate(now.day, now.month, now.year);
  const ends = contract.ends_on;
  const [sender, setSender] = useState(savedSender);
  const [recipient, setRecipient] = useState(() =>
    [contract.provider || contract.title, contract.provider_address].filter(Boolean).join("\n")
  );
  const [subject, setSubject] = useState(() =>
    [
      `${t.letterSubject}: ${contract.title}`,
      contract.customer_number && `${t.contractCustomerNo}: ${contract.customer_number}`,
      ends && `${t.contractEndsOn}: ${buildEuDate(ends.day, ends.month, ends.year)}`,
    ]
      .filter(Boolean)
      .join("\n")
  );
  const [body, setBody] = useState(() =>
    [t.letterGreeting, t.letterBody, t.letterClosing].join("\n\n")
  );
  const [copied, setCopied] = useState(false);
  const [printing, setPrinting] = useState(false);
  const name = sender.trim().split("\n")[0];

  const saveSender = async () => {
    const clean = sender.trim();
    if (clean === savedSender) return;
    try {
      await unwrapCommand(commands.saveContractSender(clean));
      onSenderSaved(clean);
    } catch (err) {
      onError(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const copy = async () => {
    onError(null);
    try {
      await unwrapCommand(
        commands.copyContractLetter(
          [sender.trim(), recipient.trim(), today, subject.trim(), body.trim(), name]
            .filter(Boolean)
            .join("\n\n")
            .replace(/\n/g, "\r\n")
        )
      );
      setCopied(true);
    } catch (err) {
      onError(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 2500);
    return () => window.clearTimeout(timer);
  }, [copied]);

  // Nur solange gedruckt wird, steht das Schreiben druckbar in der Seite.
  useEffect(() => {
    if (!printing) return;
    const root = document.documentElement;
    const done = () => setPrinting(false);
    root.classList.add("printing-letter");
    window.addEventListener("afterprint", done);
    const timer = window.setTimeout(() => window.print(), 50);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("afterprint", done);
      root.classList.remove("printing-letter");
    };
  }, [printing]);

  const area = (
    label: string,
    value: string,
    rows: number,
    onChange: (next: string) => void,
    wide = false,
    onBlur?: () => void
  ) => (
    <label className={wide ? "is-wide" : undefined}>
      <span className="field-label">{label}</span>
      <textarea
        className="input"
        rows={rows}
        maxLength={wide ? 4000 : 600}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onBlur={onBlur}
      />
    </label>
  );

  return (
    <div className="contract-form">
      {area(t.letterSender, sender, 4, setSender, false, () => void saveSender())}
      {area(t.letterRecipient, recipient, 4, setRecipient)}
      {area(t.letterSubject, subject, 3, setSubject, true)}
      {area(t.contractLetter, body, 9, setBody, true)}
      <div className="contract-footer">
        <span className="contract-footer-start">{t.letterHint}</span>
        <button type="button" className="btn" onClick={() => void onMarkCancelled()}>
          {t.contractMarkCancelled}
        </button>
        <button type="button" className="btn" onClick={() => void copy()}>
          {copied ? <CheckIcon size={13} /> : <CopyIcon size={13} />}
          <span>{t.letterCopy}</span>
        </button>
        <button type="button" className="btn btn-primary" onClick={() => setPrinting(true)}>
          {t.letterPrint}
        </button>
      </div>
      {printing &&
        createPortal(
          <div className="letter-sheet">
            <p>{sender.trim()}</p>
            <p>{recipient.trim()}</p>
            <p className="letter-date">{today}</p>
            <p className="letter-subject">{subject.trim()}</p>
            <p>{body.trim()}</p>
            <p className="letter-name">{name}</p>
          </div>,
          document.body
        )}
    </div>
  );
};
