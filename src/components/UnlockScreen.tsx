// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { commands, VaultBootstrapState } from "../bindings";
import {
  blockMinusKeyDown,
  formatLabelWithCurrency,
  MIN_PIN_LEN,
  sanitizeCurrencyInput,
} from "../api/client";
import { LanguagePicker, useI18n } from "../i18n";
import { CurrencyPicker } from "./CurrencyPicker";
import { useThemeAndLayout } from "../theme/themes";
import { LockVisual } from "./DesignVisuals";
import { UnlockIcon } from "./Icons";

export interface OnboardingPayload {
  pin: string;
  secondaryPin: string | null;
  salaryRaw: string;
  paydayDay: number;
  currencyCode: string;
  addSampleData: boolean;
}

interface UnlockScreenProps {
  bootstrapState: VaultBootstrapState;
  onInitialize: (payload: OnboardingPayload) => Promise<void>;
  onUnlock: (pin: string) => Promise<void>;
  onRestoreBackup: (backupPath: string, backupPassword: string, newPin: string) => Promise<void>;
  onWithNativeDialogPaused: <T>(fn: () => Promise<T>) => Promise<T>;
  onOpenDeleteLocalFilesModal?: () => void;
}

/** "2. Titel" wird zu "Titel", die Nummer zeigt schon die Fortschrittsleiste. */
function withoutStepNumber(title: string): string {
  return title.replace(/^\s*\p{Nd}+\s*[.)]?\s*/u, "");
}

function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export const UnlockScreen: React.FC<UnlockScreenProps> = ({
  bootstrapState,
  onInitialize,
  onUnlock,
  onRestoreBackup,
  onWithNativeDialogPaused,
  onOpenDeleteLocalFilesModal,
}) => {
  const { t } = useI18n();
  const { design } = useThemeAndLayout();
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [addSampleData, setAddSampleData] = useState(false);
  const [restoreMode, setRestoreMode] = useState(false);
  const [backupPath, setBackupPath] = useState<string | null>(null);
  const [backupRequiresPassword, setBackupRequiresPassword] = useState(true);
  // Schnellbackups (Format 3 und 4) werden mit der Tresor-PIN statt einem Backup-Passwort geöffnet.
  const [backupUsesVaultPin, setBackupUsesVaultPin] = useState(false);
  const [backupPassword, setBackupPassword] = useState("");
  const [pin, setPin] = useState("");
  const [confirmPin, setConfirmPin] = useState("");
  const [secondaryPin, setSecondaryPin] = useState("");
  const [confirmSecondaryPin, setConfirmSecondaryPin] = useState("");
  const [salaryRaw, setSalaryRaw] = useState("");
  const [unknownIncome, setUnknownIncome] = useState(false);
  const [paydayDay, setPaydayDay] = useState("1");
  const [currencyCode, setCurrencyCode] = useState("EUR");

  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [showPin, setShowPin] = useState(false);
  const pinInputRef = useRef<HTMLInputElement>(null);

  const handleNextFromStep1 = (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (pin.trim().length < MIN_PIN_LEN) {
      setError(t.pinMinLengthError);
      return;
    }
    if (pin !== confirmPin) {
      setError(t.pinMismatchError);
      return;
    }
    setStep(2);
  };

  const handleNextFromStep2 = (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (secondaryPin.trim().length > 0) {
      if (secondaryPin.trim().length < MIN_PIN_LEN) {
        setError(t.secondaryPinMinError);
        return;
      }
      if (secondaryPin !== confirmSecondaryPin) {
        setError(t.secondaryPinMismatchError);
        return;
      }
      if (secondaryPin.trim() === pin.trim()) {
        setError(t.secondaryPinSameAsPrimaryError);
        return;
      }
    }
    setStep(3);
  };

  const handleCreateVault = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const parsedPayday = Number.parseInt(paydayDay, 10);
    if (!Number.isFinite(parsedPayday) || parsedPayday < 1 || parsedPayday > 31) {
      setError(t.paydayRangeError);
      return;
    }
    const effectiveSalary = unknownIncome || !salaryRaw.trim() ? "0,00" : salaryRaw.trim();
    setBusy(true);
    try {
      await onInitialize({
        pin,
        secondaryPin: secondaryPin.trim() ? secondaryPin.trim() : null,
        salaryRaw: effectiveSalary,
        paydayDay: parsedPayday,
        currencyCode: currencyCode.trim().toUpperCase() || "EUR",
        addSampleData,
      });
      setPin("");
      setConfirmPin("");
      setSecondaryPin("");
      setConfirmSecondaryPin("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to initialize local vault.");
    } finally {
      setBusy(false);
    }
  };

  const handleDailyUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!pin.trim()) {
      setError(t.unlockSubtitle);
      pinInputRef.current?.focus();
      return;
    }
    setBusy(true);
    try {
      await onUnlock(pin);
      setPin("");
    } catch (err) {
      setError(err instanceof Error ? err.message : t.wrongPinError);
      // Die falsche PIN lässt sich so direkt überschreiben.
      pinInputRef.current?.select();
    } finally {
      setBusy(false);
    }
  };

  const handlePickBackup = async () => {
    setError(null);
    try {
      const selected = await onWithNativeDialogPaused(() =>
        open({
          multiple: false,
          directory: false,
          title: t.selectBackupFileButton,
          filters: [{ name: "FiT backup", extensions: ["fitbackup"] }],
        })
      );
      if (typeof selected === "string" && selected.trim()) {
        setBackupPath(selected);
        try {
          const info = await commands.inspectBackupFile(selected);
          setBackupRequiresPassword(info.requires_password);
          setBackupUsesVaultPin(info.format_version === 3 || info.format_version === 4);
          if (!info.requires_password) {
            setBackupPassword("");
          }
        } catch {
          setBackupRequiresPassword(true);
          setBackupUsesVaultPin(false);
        }
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleRestore = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!backupPath) {
      setError(t.noBackupFileSelected);
      return;
    }
    if (backupRequiresPassword && !backupPassword) {
      setError(backupUsesVaultPin ? t.pinLabel : t.backupPasswordLabel);
      return;
    }
    if (pin.trim().length < MIN_PIN_LEN) {
      setError(t.pinMinLengthError);
      return;
    }
    if (pin !== confirmPin) {
      setError(t.pinMismatchError);
      return;
    }
    setBusy(true);
    try {
      await onRestoreBackup(backupPath, backupPassword, pin);
      setPin("");
      setConfirmPin("");
      setBackupPassword("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to restore the backup.");
    } finally {
      setBusy(false);
    }
  };

  const openRestore = () => {
    setError(null);
    setPin("");
    setConfirmPin("");
    setRestoreMode(true);
  };

  const closeRestore = () => {
    setError(null);
    setPin("");
    setConfirmPin("");
    setBackupPassword("");
    setRestoreMode(false);
  };

  const handleQuit = () => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    getCurrentWindow().close().catch(() => {});
  };

  const renderPinField = (opts: {
    id: string;
    label: string;
    value: string;
    onChange: (v: string) => void;
    placeholder?: string;
    autoFocus?: boolean;
    withToggle?: boolean;
    inputRef?: React.Ref<HTMLInputElement>;
  }) => (
    <div className="lock-field">
      <div className="lock-label-row">
        <label className="field-label" htmlFor={opts.id}>
          {opts.label}
        </label>
        {opts.withToggle && (
          <button
            type="button"
            className="lock-link"
            // Der Cursor bleibt im Eingabefeld.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setShowPin((v) => !v)}
          >
            {showPin ? t.hidePin : t.showPin}
          </button>
        )}
      </div>
      <input
        id={opts.id}
        ref={opts.inputRef}
        type={showPin ? "text" : "password"}
        className="input tabular-nums"
        value={opts.value}
        onChange={(e) => opts.onChange(e.target.value)}
        placeholder={opts.placeholder}
        autoFocus={opts.autoFocus}
        autoComplete="off"
        spellCheck={false}
      />
    </div>
  );

  const errorLine = error && (
    <p className="lock-error" role="alert">
      {error}
    </p>
  );

  const isSetup = !bootstrapState.initialized && !restoreMode;
  const isUnlock = bootstrapState.initialized && !restoreMode;

  let heading = t.lockedTitle;
  let subtitle: string | null = t.unlockSubtitle;
  if (restoreMode) {
    heading = t.restoreFromBackupButton;
    subtitle = null;
  } else if (isSetup) {
    heading = [
      t.setupTitle,
      withoutStepNumber(t.setupStep2Title),
      withoutStepNumber(t.setupStep3Title),
    ][step - 1];
    subtitle = [t.setupSubtitle, t.setupStep2Help, t.salaryNonRetroactiveHint][step - 1];
  }

  return (
    <div className="unlock-stage">
      <div className="lock-topline">
        <span className="lock-studio">STUDIO DLLusion</span>
        <LanguagePicker plain align="right" />
      </div>

      <div className="lock-column">
        {(isUnlock || (isSetup && step === 1)) && <LockVisual design={design} />}
        <h1 className="lock-title">{heading}</h1>
        {subtitle && <p className="lock-subtitle">{subtitle}</p>}

        {isSetup && (
          <div className="lock-steps" role="img" aria-label={`${step} / 3`}>
            {[1, 2, 3].map((n) => (
              <span key={n} className={step >= n ? "done" : ""} />
            ))}
          </div>
        )}

        {restoreMode ? (
          <form key="restore" onSubmit={handleRestore} className="lock-form">
            <div className="lock-file-row">
              <span className="lock-file selectable-text" title={backupPath ?? undefined}>
                {backupPath ? fileNameOf(backupPath) : t.noBackupFileSelected}
              </span>
              <button type="button" className="btn" onClick={handlePickBackup}>
                {t.selectBackupFileButton}
              </button>
            </div>

            {backupRequiresPassword ? (
              <div className="lock-field">
                <label className="field-label" htmlFor="restore-password">
                  {backupUsesVaultPin ? t.pinLabel : t.backupPasswordLabel}
                </label>
                <input
                  id="restore-password"
                  type="password"
                  className="input"
                  value={backupPassword}
                  onChange={(e) => setBackupPassword(e.target.value)}
                  autoComplete="off"
                />
              </div>
            ) : (
              <p className="lock-hint">{t.backupPasswordNotRequiredHint}</p>
            )}

            <div className="lock-two">
              {renderPinField({
                id: "restore-pin",
                label: t.newVaultPinLabel,
                value: pin,
                onChange: setPin,
              })}
              {renderPinField({
                id: "restore-pin-confirm",
                label: t.confirmPinLabel,
                value: confirmPin,
                onChange: setConfirmPin,
              })}
            </div>

            {errorLine}
            <div className="lock-actions">
              <button type="button" className="btn" onClick={closeRestore}>
                {t.backStep}
              </button>
              <button type="submit" className="btn btn-primary" disabled={busy}>
                {busy ? "…" : t.restoreBackupConfirmButton}
              </button>
            </div>
          </form>
        ) : isUnlock ? (
          <form key="unlock" onSubmit={handleDailyUnlock} className="lock-form">
            <div>
              {renderPinField({
                id: "vault-pin-input",
                label: t.pinLabel,
                value: pin,
                onChange: (next) => {
                  setPin(next);
                  setError(null);
                },
                autoFocus: true,
                withToggle: true,
                inputRef: pinInputRef,
              })}
              {errorLine}
            </div>

            <div className="lock-field lock-options">
              <span className="field-label">{t.moreOptionsHint}</span>
              <div className="lock-option-row">
                <button type="button" className="btn" data-action="restore" onClick={openRestore}>
                  {t.restoreFromBackupButton}
                </button>
                {onOpenDeleteLocalFilesModal && (
                  <button type="button" className="btn" onClick={onOpenDeleteLocalFilesModal}>
                    {t.deleteLocalFilesButton}
                  </button>
                )}
              </div>
            </div>

            <div className="lock-submit-group">
              <button type="submit" className="btn btn-primary lock-submit" disabled={busy}>
                <UnlockIcon size={16} />
                <span>{busy ? "…" : t.unlockButton}</span>
              </button>
              <button type="button" className="lock-link lock-quit" onClick={handleQuit}>
                {t.quitApp}
              </button>
            </div>
          </form>
        ) : step === 1 ? (
          <form key="setup-1" onSubmit={handleNextFromStep1} className="lock-form">
            {renderPinField({
              id: "vault-pin-input",
              label: t.pinLabel,
              value: pin,
              onChange: setPin,
              placeholder: t.pinPlaceholder,
              autoFocus: true,
              withToggle: true,
            })}
            {renderPinField({
              id: "vault-confirm-pin",
              label: t.confirmPinLabel,
              value: confirmPin,
              onChange: setConfirmPin,
              placeholder: t.confirmPinPlaceholder,
            })}
            {errorLine}
            <div className="lock-submit-group">
              <button type="submit" className="btn btn-primary lock-submit">
                {t.continueStep}
              </button>
              <button type="button" className="lock-link lock-quit" onClick={openRestore}>
                {t.restoreInsteadButton}
              </button>
            </div>
          </form>
        ) : step === 2 ? (
          <form key="setup-2" onSubmit={handleNextFromStep2} className="lock-form">
            {renderPinField({
              id: "vault-secondary-input",
              label: t.optionalSecondaryPinLabel,
              value: secondaryPin,
              onChange: setSecondaryPin,
              autoFocus: true,
              withToggle: true,
            })}
            {renderPinField({
              id: "vault-secondary-confirm",
              label: t.confirmSecondaryPinLabel,
              value: confirmSecondaryPin,
              onChange: setConfirmSecondaryPin,
            })}
            {errorLine}
            <div className="lock-actions">
              <button
                type="button"
                className="btn"
                onClick={() => {
                  setError(null);
                  setStep(1);
                }}
              >
                {t.backStep}
              </button>
              <button
                type="button"
                className="btn"
                onClick={() => {
                  setSecondaryPin("");
                  setConfirmSecondaryPin("");
                  setError(null);
                  setStep(3);
                }}
              >
                {t.skipStep}
              </button>
              <button type="submit" className="btn btn-primary">
                {t.continueStep}
              </button>
            </div>
          </form>
        ) : (
          <form key="setup-3" onSubmit={handleCreateVault} className="lock-form">
            <div className="lock-field">
              <label className="field-label" htmlFor="vault-salary-input">
                {formatLabelWithCurrency(t.monthlySalaryLabel, currencyCode)}
              </label>
              <input
                id="vault-salary-input"
                type="text"
                className="input tabular-nums"
                value={unknownIncome ? "" : salaryRaw}
                disabled={unknownIncome}
                onKeyDown={blockMinusKeyDown}
                onChange={(e) => setSalaryRaw(sanitizeCurrencyInput(e.target.value))}
                placeholder={t.salaryPlaceholder}
                autoFocus
              />
            </div>
            <div className="lock-two">
              <div className="lock-field">
                <label className="field-label" htmlFor="vault-payday-input">
                  {t.paydayLabel}
                </label>
                <input
                  id="vault-payday-input"
                  type="number"
                  min={1}
                  max={31}
                  className="input tabular-nums"
                  value={paydayDay}
                  onKeyDown={blockMinusKeyDown}
                  onChange={(e) => setPaydayDay(e.target.value)}
                />
              </div>
              <div className="lock-field">
                <label className="field-label" htmlFor="vault-currency-input">
                  {t.currencyLabel}
                </label>
                <CurrencyPicker
                  id="vault-currency-input"
                  value={currencyCode}
                  onChange={setCurrencyCode}
                  align="right"
                />
              </div>
            </div>

            <div className="lock-checks">
              <label>
                <input
                  type="checkbox"
                  checked={unknownIncome}
                  onChange={(e) => {
                    setUnknownIncome(e.target.checked);
                    if (e.target.checked) setSalaryRaw("");
                  }}
                />
                <span>{t.salaryUnknownCheckbox}</span>
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={addSampleData}
                  onChange={(e) => setAddSampleData(e.target.checked)}
                />
                <span>{t.addSampleDataCheckbox}</span>
              </label>
            </div>

            {errorLine}
            <div className="lock-actions">
              <button
                type="button"
                className="btn"
                onClick={() => {
                  setError(null);
                  setStep(2);
                }}
              >
                {t.backStep}
              </button>
              <button type="submit" className="btn btn-primary" disabled={busy}>
                {busy ? "…" : t.createVaultButton}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
};
