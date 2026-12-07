// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useRef, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  BackupTargetView,
  BackupTriggerKind,
  DashboardBootstrapPayload_Serialize,
  ExportResultView,
  GuardIncident,
  UpsertBackupTargetInput,
} from "../bindings";
import {
  blockMinusKeyDown,
  centsToEuInput,
  MIN_BACKUP_PASSWORD_LEN,
  MIN_PIN_LEN,
  parseDecimalToCentsClient,
  sanitizeCurrencyInput,
  sanitizeLiveTextInput,
} from "../api/client";
import { DLLusionWordmark, PlusIcon, TrashIcon } from "../components/Icons";
import { LanguagePicker, useI18n } from "../i18n";
import { fillTemplate } from "../i18n/labels";
import { useThemeAndLayout } from "../theme/themes";

interface SettingsViewProps {
  payload: DashboardBootstrapPayload_Serialize;
  autoLockMinutes: number;
  onChangeAutoLockMinutes: (minutes: number) => void;
  onWithNativeDialogPaused: <T>(fn: () => Promise<T>) => Promise<T>;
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
  onLoadGuardLog: () => Promise<GuardIncident[]>;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  payload,
  autoLockMinutes,
  onChangeAutoLockMinutes,
  onWithNativeDialogPaused,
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
  onLoadGuardLog,
}) => {
  const { settings } = payload;
  const { t, importLanguagePackJson, exportLanguagePackJson } = useI18n();
  const {
    themeId,
    themes,
    customGradient,
    setThemeId,
    setCustomGradient,
  } = useThemeAndLayout();

  // Multi-folder backup creation state
  const [newBkpFolder, setNewBkpFolder] = useState("");
  const [newBkpLabel, setNewBkpLabel] = useState("");
  const [newBkpTrigger, setNewBkpTrigger] = useState<BackupTriggerKind>("OnChange");
  const [newBkpMinutes, setNewBkpMinutes] = useState("5");
  const [newBkpUsePassword, setNewBkpUsePassword] = useState(false);
  const [newBkpPassword, setNewBkpPassword] = useState("");
  const [addingTarget, setAddingTarget] = useState(false);

  // Legacy manual snapshot state
  const [backupPin, setBackupPin] = useState("");
  const [backupPinConfirm, setBackupPinConfirm] = useState("");

  // PINs & Opening balance
  const [oldPin, setOldPin] = useState("");
  const [newPin, setNewPin] = useState("");
  const [newPinConfirm, setNewPinConfirm] = useState("");
  const [openingBalanceRaw, setOpeningBalanceRaw] = useState(
    centsToEuInput(settings.opening_balance_cents)
  );
  const [openingNegative, setOpeningNegative] = useState(settings.opening_balance_cents < 0);
  const [primaryPinForSecondary, setPrimaryPinForSecondary] = useState("");
  const [secondaryPin, setSecondaryPin] = useState("");

  const [activeTab, setActiveTab] = useState<"appearance" | "backups" | "security" | "logs">(
    "appearance"
  );
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [guardIncidents, setGuardIncidents] = useState<GuardIncident[]>([]);
  const langFileInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    onLoadGuardLog()
      .then(setGuardIncidents)
      .catch(() => setGuardIncidents([]));
  }, [onLoadGuardLog]);

  const handlePickNewBackupTargetFolder = async () => {
    setErrorMsg(null);
    try {
      const selected = await onWithNativeDialogPaused(() =>
        open({ directory: true, multiple: false, title: t.selectBackupFolder })
      );
      if (typeof selected === "string" && selected.trim()) {
        setNewBkpFolder(selected.trim());
        setAddingTarget(true);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Unable to open folder dialog.");
    }
  };

  const handleCreateBackupTarget = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setStatusMessage(null);
    if (!newBkpFolder.trim()) {
      setErrorMsg(t.selectBackupFolderFirst);
      return;
    }
    if (newBkpUsePassword && newBkpPassword.trim().length < MIN_BACKUP_PASSWORD_LEN) {
      setErrorMsg(fillTemplate(t.backupPasswordMinError, { n: MIN_BACKUP_PASSWORD_LEN }));
      return;
    }
    const mins = Math.max(1, Number.parseInt(newBkpMinutes, 10) || 5);
    try {
      await onUpsertBackupTarget({
        id: null,
        label: newBkpLabel.trim() || null,
        folder_path: newBkpFolder.trim(),
        trigger_kind: newBkpTrigger,
        interval_minutes: mins,
        enabled: true,
        backup_password: newBkpUsePassword ? newBkpPassword : null,
        clear_password: !newBkpUsePassword,
      });
      setNewBkpFolder("");
      setNewBkpLabel("");
      setNewBkpPassword("");
      setAddingTarget(false);
      setStatusMessage(t.backupRuleSaved);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleUpdateExistingTarget = async (
    target: BackupTargetView,
    patch: Partial<{
      trigger_kind: BackupTriggerKind;
      interval_minutes: number;
      enabled: boolean;
    }>
  ) => {
    setErrorMsg(null);
    try {
      await onUpsertBackupTarget({
        id: target.id,
        label: target.label,
        folder_path: target.folder_path,
        trigger_kind: patch.trigger_kind ?? target.trigger_kind,
        interval_minutes: patch.interval_minutes ?? target.interval_minutes,
        enabled: patch.enabled ?? target.enabled,
        backup_password: null,
        clear_password: false,
      });
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Unable to update backup rule.");
    }
  };

  const handleSelectBackupFolder = async () => {
    setErrorMsg(null);
    try {
      const selected = await onWithNativeDialogPaused(() =>
        open({ directory: true, multiple: false, title: t.selectBackupFolder })
      );
      if (typeof selected === "string" && selected.trim()) {
        await onUpdatePreferences(selected, settings.privacy_blur_on_unfocus);
        setStatusMessage(t.backupFolderSaved);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleSaveEncryptedBackup = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setStatusMessage(null);
    const targetFolder =
      settings.backup_folder || settings.backup_targets[0]?.folder_path || "";
    if (!targetFolder) {
      setErrorMsg(t.selectBackupFolderFirst);
      return;
    }
    if (backupPin.trim().length < MIN_BACKUP_PASSWORD_LEN) {
      setErrorMsg(fillTemplate(t.backupPasswordMinError, { n: MIN_BACKUP_PASSWORD_LEN }));
      return;
    }
    if (backupPin !== backupPinConfirm) {
      setErrorMsg(t.backupPasswordMismatchError);
      return;
    }
    try {
      const result = await onExportEncryptedBackup(targetFolder, backupPin);
      setBackupPin("");
      setBackupPinConfirm("");
      setStatusMessage(`${result.summary} · ${result.file_path}`);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleExportCsv = async () => {
    setErrorMsg(null);
    setStatusMessage(null);
    try {
      const target = await onWithNativeDialogPaused(() =>
        save({
          title: t.exportCycleCsv,
          defaultPath: "FiT_Cycle_EU.csv",
          filters: [{ name: "EU CSV Spreadsheet", extensions: ["csv"] }],
        })
      );
      if (target) {
        const result = await onExportCycleCsv(target);
        setStatusMessage(`${result.summary} · ${result.file_path}`);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "CSV export failed.");
    }
  };

  const handleExportLanguageTemplate = () => {
    const json = exportLanguagePackJson();
    const blob = new Blob([json], { type: "application/json;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "FiT_Language_Pack.json";
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
    setStatusMessage(t.languageExportedNotice);
  };

  const handleImportLanguageFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    setErrorMsg(null);
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      const raw = await file.text();
      const imported = importLanguagePackJson(raw);
      setStatusMessage(`${t.languageImportedPrefix}: ${imported.nativeName} (${imported.code})`);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleSetSecondary = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setStatusMessage(null);
    if (!primaryPinForSecondary.trim() || secondaryPin.trim().length < MIN_PIN_LEN) {
      setErrorMsg(t.secondaryPinMinError);
      return;
    }
    try {
      await onConfigureSecondaryPin(primaryPinForSecondary, secondaryPin);
      setPrimaryPinForSecondary("");
      setSecondaryPin("");
      setStatusMessage(t.secondaryPinSaved);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleChangePin = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setStatusMessage(null);
    if (newPin.trim().length < MIN_PIN_LEN) {
      setErrorMsg(t.pinMinLengthError);
      return;
    }
    if (newPin !== newPinConfirm) {
      setErrorMsg(t.pinMismatchError);
      return;
    }
    try {
      await onChangePrimaryPin(oldPin, newPin);
      setOldPin("");
      setNewPin("");
      setNewPinConfirm("");
      setStatusMessage(t.primaryPinChanged);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleSaveOpeningBalance = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setStatusMessage(null);
    const cents = parseDecimalToCentsClient(openingBalanceRaw || "0", true);
    if (cents === null) {
      setErrorMsg(t.invalidOpeningBalanceError);
      return;
    }
    try {
      await onSetOpeningBalance(openingNegative ? -cents : cents);
      setStatusMessage(t.openingBalanceSaved);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };

  const handleRemoveSecondary = async () => {
    setErrorMsg(null);
    setStatusMessage(null);
    if (!primaryPinForSecondary.trim()) {
      setErrorMsg(t.pinMinLengthError);
      return;
    }
    try {
      await onRemoveSecondaryPin(primaryPinForSecondary);
      setPrimaryPinForSecondary("");
      setSecondaryPin("");
      setStatusMessage(t.secondaryPinRemoved);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
    }
  };


  const designThemes = themes.filter((th) => th.category === "design");
  const solidThemes = themes.filter((th) => th.category === "solid");
  const gradientThemes = themes.filter((th) => th.category === "gradient" || th.category === "custom");

  const renderToggleSwitch = (checked: boolean, onToggle: () => void, label: string) => (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={`toggle-switch ${checked ? "on" : ""}`}
      onClick={onToggle}
    >
      <span className="toggle-switch-thumb" />
    </button>
  );

  return (
    <div className="settings-hub">
      {/* 4 Clean Settings Navigation Tabs */}
      <div className="settings-tabs" role="tablist" aria-label={t.localVaultTitle}>
        {(
          [
            { id: "appearance" as const, label: t.settingsTabAppearance },
            { id: "backups" as const, label: t.settingsTabBackups },
            { id: "security" as const, label: t.settingsTabSecurity },
            {
              id: "logs" as const,
              label:
                guardIncidents.length > 0
                  ? `${t.settingsTabLogs} (${guardIncidents.length})`
                  : t.settingsTabLogs,
            },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={activeTab === tab.id}
            className={`settings-tab-btn ${activeTab === tab.id ? "active" : ""}`}
            onClick={() => setActiveTab(tab.id)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {errorMsg && <div className="error-banner">{errorMsg}</div>}
      {statusMessage && (
        <div
          className="fluent-card-compact selectable-text"
          style={{
            marginBottom: 12,
            borderColor: "var(--accent-emerald-line)",
            background: "var(--accent-emerald-soft)",
            color: "var(--text-primary)",
          }}
        >
          {statusMessage}
        </div>
      )}

      {/* TAB 1: DESIGN & LANGUAGE */}
      {activeTab === "appearance" && (
        <div className="settings-tab-panel">
          <div className="settings-section-card">
            <div className="settings-section-head">
              <div>
                <h3 className="settings-section-title">{t.languageLabel}</h3>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                <LanguagePicker align="right" />
                <button type="button" className="btn btn-sm" onClick={handleExportLanguageTemplate}>
                  {t.exportLanguagePack}
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => langFileInputRef.current?.click()}
                >
                  {t.importLanguagePack}
                </button>
                <input
                  ref={langFileInputRef}
                  type="file"
                  accept=".json,application/json"
                  style={{ display: "none" }}
                  onChange={(e) => void handleImportLanguageFile(e)}
                />
              </div>
            </div>
          </div>

          <div className="settings-section-card">
            <h3 className="settings-section-title" style={{ marginBottom: 10 }}>
              {t.themeLabel}
            </h3>

            <div className="theme-swatch-grid" style={{ marginBottom: 14 }}>
              {designThemes.map((th) => (
                <button
                  key={th.id}
                  type="button"
                  className={`theme-swatch-btn ${themeId === th.id ? "active" : ""}`}
                  onClick={() => setThemeId(th.id)}
                >
                  <div
                    className="theme-swatch-preview"
                    style={{ background: th.previewBackground }}
                  >
                    <span
                      className="theme-swatch-accent-dot"
                      style={{ background: th.previewAccent }}
                    />
                  </div>
                  <span className="theme-swatch-name">{th.name}</span>
                </button>
              ))}
            </div>

            <div className="field-label" style={{ marginBottom: 6 }}>
              {t.solidThemesLabel}
            </div>
            <div className="theme-swatch-grid" style={{ marginBottom: 14 }}>
              {solidThemes.map((th) => {
                const active = themeId === th.id;
                return (
                  <button
                    key={th.id}
                    type="button"
                    className={`theme-swatch-btn ${active ? "active" : ""}`}
                    onClick={() => setThemeId(th.id)}
                  >
                    <div
                      className="theme-swatch-preview"
                      style={{ background: th.previewBackground }}
                    >
                      <span
                        className="theme-swatch-accent-dot"
                        style={{ background: th.previewAccent }}
                      />
                    </div>
                    <span className="theme-swatch-name">{th.name}</span>
                  </button>
                );
              })}
            </div>

            <div className="field-label" style={{ marginBottom: 6 }}>
              {t.gradientThemesLabel}
            </div>
            <div className="theme-swatch-grid" style={{ marginBottom: 14 }}>
              {gradientThemes.map((th) => {
                const active = themeId === th.id;
                return (
                  <button
                    key={th.id}
                    type="button"
                    className={`theme-swatch-btn ${active ? "active" : ""}`}
                    onClick={() => setThemeId(th.id)}
                  >
                    <div
                      className="theme-swatch-preview"
                      style={{ background: th.previewBackground }}
                    >
                      <span
                        className="theme-swatch-accent-dot"
                        style={{ background: th.previewAccent }}
                      />
                    </div>
                    <span className="theme-swatch-name">{th.name}</span>
                  </button>
                );
              })}
            </div>

            <div className="settings-custom-gradient-bar">
              <span style={{ fontSize: 12.5, fontWeight: 600 }}>{t.customThemeTitle}</span>
              <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }}>
                  <span>1</span>
                  <input
                    type="color"
                    className="color-native-input"
                    value={customGradient.color1}
                    onChange={(e) =>
                      setCustomGradient({ ...customGradient, color1: e.target.value })
                    }
                  />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }}>
                  <span>2</span>
                  <input
                    type="color"
                    className="color-native-input"
                    value={customGradient.color2}
                    onChange={(e) =>
                      setCustomGradient({ ...customGradient, color2: e.target.value })
                    }
                  />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }}>
                  <span>3</span>
                  <input
                    type="color"
                    className="color-native-input"
                    value={customGradient.color3}
                    onChange={(e) =>
                      setCustomGradient({ ...customGradient, color3: e.target.value })
                    }
                  />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 12 }}>
                  <span>{t.colorSlotAccent}</span>
                  <input
                    type="color"
                    className="color-native-input"
                    value={customGradient.accent}
                    onChange={(e) =>
                      setCustomGradient({ ...customGradient, accent: e.target.value })
                    }
                  />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12 }}>
                  <span className="tabular-nums">{customGradient.angle}°</span>
                  <input
                    type="range"
                    min={0}
                    max={360}
                    value={customGradient.angle}
                    onChange={(e) =>
                      setCustomGradient({
                        ...customGradient,
                        angle: Number.parseInt(e.target.value, 10) || 135,
                      })
                    }
                    style={{ width: 84 }}
                  />
                </label>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setCustomGradient({ ...customGradient, isLight: !customGradient.isLight })
                  }
                >
                  {customGradient.isLight ? t.lightSurface : t.darkSurface}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: BACKUPS & CSV EXPORT */}
      {activeTab === "backups" && (
        <div className="settings-tab-panel">
          <div className="settings-section-card">
            <div className="settings-section-head">
              <div>
                <h3 className="settings-section-title">{t.encryptedLocalBackupsTitle}</h3>
                <div style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 2 }}>
                  {t.unlimitedBackupsHint}
                </div>
              </div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                {settings.backup_targets.length > 0 && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={async () => {
                      setErrorMsg(null);
                      try {
                        await onTriggerAllBackupTargets();
                        setStatusMessage(t.allBackupsUpdated);
                      } catch (err) {
                        setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
                      }
                    }}
                  >
                    {t.backupAllNow}
                  </button>
                )}
                <button type="button" className="btn btn-sm" onClick={handleExportCsv}>
                  {t.exportCycleCsv}
                </button>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  onClick={handlePickNewBackupTargetFolder}
                >
                  <PlusIcon size={12} />
                  <span>{t.addBackupFolderRule}</span>
                </button>
              </div>
            </div>

            {addingTarget && (
              <form
                onSubmit={handleCreateBackupTarget}
                className="settings-subcard"
                style={{ marginTop: 12 }}
              >
                <div style={{ display: "grid", gridTemplateColumns: "1.2fr 1fr 1fr", gap: 10 }}>
                  <div>
                    <label className="field-label">{t.folderPathLabel}</label>
                    <div style={{ display: "flex", gap: 6 }}>
                      <input
                        type="text"
                        className="input input-sm selectable-text"
                        value={newBkpFolder}
                        onChange={(e) => setNewBkpFolder(e.target.value)}
                      />
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={handlePickNewBackupTargetFolder}
                      >
                        …
                      </button>
                    </div>
                  </div>
                  <div>
                    <label className="field-label">{t.labelOptional}</label>
                    <input
                      type="text"
                      className="input input-sm"
                      value={newBkpLabel}
                      onChange={(e) => setNewBkpLabel(sanitizeLiveTextInput(e.target.value))}
                      placeholder={t.labelPlaceholder}
                    />
                  </div>
                  <div>
                    <label className="field-label">{t.triggerLabel}</label>
                    <div style={{ display: "flex", gap: 6 }}>
                      <select
                        className="input input-sm"
                        value={newBkpTrigger}
                        onChange={(e) => setNewBkpTrigger(e.target.value as BackupTriggerKind)}
                      >
                        <option value="OnChange">{t.triggerOnChange}</option>
                        <option value="IntervalMinutes">{t.triggerInterval}</option>
                        <option value="Manual">{t.triggerManual}</option>
                      </select>
                      {newBkpTrigger === "IntervalMinutes" && (
                        <input
                          type="number"
                          min={1}
                          max={10080}
                          className="input input-sm tabular-nums"
                          style={{ width: 78 }}
                          value={newBkpMinutes}
                          onKeyDown={blockMinusKeyDown}
                          onChange={(e) => setNewBkpMinutes(e.target.value)}
                          title={t.intervalMinutesLabel}
                        />
                      )}
                    </div>
                  </div>
                </div>

                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    flexWrap: "wrap",
                    gap: 8,
                    marginTop: 10,
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
                    <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12 }}>
                      <input
                        type="checkbox"
                        checked={newBkpUsePassword}
                        onChange={(e) => setNewBkpUsePassword(e.target.checked)}
                      />
                      <span>
                        {newBkpUsePassword ? t.passwordBackupModeLabel : t.quickBackupModeLabel}
                      </span>
                    </label>
                    {newBkpUsePassword && (
                      <input
                        type="password"
                        className="input input-sm"
                        style={{ width: 230 }}
                        value={newBkpPassword}
                        onChange={(e) => setNewBkpPassword(e.target.value)}
                        placeholder={fillTemplate(t.backupPasswordPlaceholder, { n: MIN_BACKUP_PASSWORD_LEN })}
                        autoComplete="off"
                      />
                    )}
                  </div>

                  <div style={{ display: "flex", gap: 6 }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => setAddingTarget(false)}
                    >
                      {t.cancel}
                    </button>
                    <button type="submit" className="btn btn-sm btn-primary">
                      {t.save}
                    </button>
                  </div>
                </div>
              </form>
            )}

            {settings.backup_targets.length > 0 && (
              <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 12 }}>
                {settings.backup_targets.map((target) => (
                  <div key={target.id} className="settings-subcard settings-target-row">
                    <div style={{ minWidth: 200, flex: 1 }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                        <strong style={{ fontSize: 13 }}>{target.label}</strong>
                        <span className={`status-badge ${target.enabled ? "emerald" : "amber"}`}>
                          {target.enabled ? t.activeLabel : t.pausedLabel}
                        </span>
                        <span className="status-badge blue tabular-nums">
                          {target.backup_count} {t.backupsCountSuffix}
                        </span>
                      </div>
                      <div
                        className="selectable-text"
                        style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 3 }}
                      >
                        {target.folder_path}
                      </div>
                      {target.last_backup_at && (
                        <div className="tabular-nums" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                          {t.lastBackupPrefix}: {target.last_backup_at}
                        </div>
                      )}
                      {target.last_error && (
                        <div className="text-coral" style={{ fontSize: 11.5 }}>
                          {target.last_error}
                        </div>
                      )}
                    </div>

                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <select
                        className="input input-sm"
                        style={{ width: 205 }}
                        value={target.trigger_kind}
                        onChange={(e) =>
                          void handleUpdateExistingTarget(target, {
                            trigger_kind: e.target.value as BackupTriggerKind,
                          })
                        }
                      >
                        <option value="OnChange">{t.triggerOnChange}</option>
                        <option value="IntervalMinutes">{t.triggerInterval}</option>
                        <option value="Manual">{t.triggerManual}</option>
                      </select>

                      {target.trigger_kind === "IntervalMinutes" && (
                        <input
                          type="number"
                          min={1}
                          max={10080}
                          className="input input-sm tabular-nums"
                          style={{ width: 70 }}
                          value={target.interval_minutes}
                          onKeyDown={blockMinusKeyDown}
                          onChange={(e) => {
                            const mins = Math.max(1, Number.parseInt(e.target.value, 10) || 1);
                            void handleUpdateExistingTarget(target, { interval_minutes: mins });
                          }}
                          title={t.intervalMinutesLabel}
                        />
                      )}

                      {renderToggleSwitch(
                        target.enabled,
                        () => void handleUpdateExistingTarget(target, { enabled: !target.enabled }),
                        target.label
                      )}

                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        onClick={async () => {
                          setErrorMsg(null);
                          try {
                            await onTriggerBackupTarget(target.id);
                            setStatusMessage(`${t.backupSavedToPrefix} ${target.folder_path}`);
                          } catch (err) {
                            setErrorMsg(err instanceof Error ? err.message : t.actionFailed);
                          }
                        }}
                      >
                        {t.backupNow}
                      </button>

                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() => void onDeleteBackupTarget(target.id)}
                        title={t.deleteItem}
                      >
                        <TrashIcon />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="settings-section-card">
            <div className="settings-section-head">
              <div>
                <h3 className="settings-section-title">{t.saveEncryptedSnapshot}</h3>
                <div className="selectable-text" style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 2 }}>
                  {settings.backup_folder_display || t.noFolderSelected}
                </div>
              </div>
              <button type="button" className="btn btn-sm" onClick={handleSelectBackupFolder}>
                {t.selectBackupFolder}
              </button>
            </div>
            <form
              onSubmit={handleSaveEncryptedBackup}
              style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 12 }}
            >
              <input
                type="password"
                className="input"
                style={{ flex: 1, minWidth: 180 }}
                value={backupPin}
                onChange={(e) => setBackupPin(e.target.value)}
                placeholder={fillTemplate(t.backupPasswordPlaceholder, { n: MIN_BACKUP_PASSWORD_LEN })}
                autoComplete="off"
              />
              <input
                type="password"
                className="input"
                style={{ flex: 1, minWidth: 180 }}
                value={backupPinConfirm}
                onChange={(e) => setBackupPinConfirm(e.target.value)}
                placeholder={t.repeatBackupPasswordPlaceholder}
                autoComplete="off"
              />
              <button type="submit" className="btn btn-primary">
                {t.saveEncryptedSnapshot}
              </button>
            </form>
          </div>
        </div>
      )}

      {/* TAB 3: SECURITY, PRIVACY & PINS */}
      {activeTab === "security" && (
        <div className="settings-tab-panel">
          <div className="settings-grid-two">
            <div className="settings-section-card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
              <h3 className="settings-section-title">{t.modulesTitle}</h3>

              <div className="settings-switch-row">
                <div>
                  <div style={{ fontSize: 13, fontWeight: 500 }}>{t.privacyVeilToggleLabel}</div>
                </div>
                {renderToggleSwitch(
                  settings.privacy_blur_on_unfocus,
                  () => void onUpdatePreferences(settings.backup_folder, !settings.privacy_blur_on_unfocus),
                  t.privacyVeilToggleLabel
                )}
              </div>

              <div className="settings-switch-row">
                <div>
                  <div style={{ fontSize: 13, fontWeight: 500 }}>{t.allowScreenCaptureLabel}</div>
                  <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                    {t.allowScreenCaptureDesc}
                  </div>
                </div>
                {renderToggleSwitch(
                  settings.allow_screen_capture,
                  () => void onSetAllowScreenCapture(!settings.allow_screen_capture),
                  t.allowScreenCaptureLabel
                )}
              </div>

              <div className="settings-switch-row">
                <span style={{ fontSize: 13, fontWeight: 500 }}>{t.autoLockTimeoutLabel}</span>
                <select
                  className="input input-sm tabular-nums"
                  style={{ width: 165 }}
                  value={autoLockMinutes}
                  onChange={(e) => onChangeAutoLockMinutes(Number.parseInt(e.target.value, 10) || 0)}
                >
                  <option value={0}>{t.autoLockSessionOnly}</option>
                  <option value={1}>{t.autoLock1Minute}</option>
                  <option value={5}>{fillTemplate(t.autoLockMinutes, { n: 5 })}</option>
                  <option value={15}>{fillTemplate(t.autoLockMinutes, { n: 15 })}</option>
                  <option value={30}>{fillTemplate(t.autoLockMinutes, { n: 30 })}</option>
                  <option value={60}>{fillTemplate(t.autoLockMinutes, { n: 60 })}</option>
                </select>
              </div>
            </div>

            <form
              onSubmit={handleSaveOpeningBalance}
              className="settings-section-card"
              style={{ display: "flex", flexDirection: "column", gap: 10 }}
            >
              <h3 className="settings-section-title">{t.openingBalanceTitle}</h3>
              <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                {t.currentPrefix}: {settings.opening_balance_formatted}
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center", marginTop: 4 }}>
                <button
                  type="button"
                  className={`btn btn-sm ${openingNegative ? "btn-danger" : ""}`}
                  onClick={() => setOpeningNegative((v) => !v)}
                >
                  {openingNegative ? t.overdraftLabel : t.balanceLabel}
                </button>
                <input
                  type="text"
                  className="input tabular-nums"
                  value={openingBalanceRaw}
                  onKeyDown={blockMinusKeyDown}
                  onChange={(e) => setOpeningBalanceRaw(sanitizeCurrencyInput(e.target.value))}
                  placeholder="0,00"
                />
                <button type="submit" className="btn btn-primary">
                  {t.save}
                </button>
              </div>
            </form>

            <form
              onSubmit={handleChangePin}
              className="settings-section-card"
              style={{ display: "flex", flexDirection: "column", gap: 10 }}
            >
              <h3 className="settings-section-title">{t.changePrimaryPinTitle}</h3>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: 8 }}>
                <input
                  type="password"
                  className="input"
                  value={oldPin}
                  onChange={(e) => setOldPin(e.target.value)}
                  placeholder={t.currentPinPlaceholder}
                  autoComplete="off"
                />
                <input
                  type="password"
                  className="input"
                  value={newPin}
                  onChange={(e) => setNewPin(e.target.value)}
                  placeholder={t.newPinPlaceholder}
                  autoComplete="off"
                />
                <input
                  type="password"
                  className="input"
                  value={newPinConfirm}
                  onChange={(e) => setNewPinConfirm(e.target.value)}
                  placeholder={t.repeatPinPlaceholder}
                  autoComplete="off"
                />
              </div>
              <div style={{ display: "flex", justifyContent: "flex-end" }}>
                <button type="submit" className="btn btn-primary">
                  {t.save}
                </button>
              </div>
            </form>

            <form
              onSubmit={handleSetSecondary}
              className="settings-section-card"
              style={{ display: "flex", flexDirection: "column", gap: 10 }}
            >
              <div>
                <h3 className="settings-section-title">{t.secondaryProfileTitle}</h3>
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  {t.secondaryProfileSubtitle}
                </div>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                <div>
                  <label className="field-label">{t.secondaryPrimaryPinLabel}</label>
                  <input
                    type="password"
                    className="input"
                    value={primaryPinForSecondary}
                    onChange={(e) => setPrimaryPinForSecondary(e.target.value)}
                    autoComplete="off"
                  />
                </div>
                <div>
                  <label className="field-label">{t.secondaryPinLabel}</label>
                  <input
                    type="password"
                    className="input"
                    value={secondaryPin}
                    onChange={(e) => setSecondaryPin(e.target.value)}
                    autoComplete="off"
                  />
                </div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button type="submit" className="btn btn-primary">
                  {t.configureSecondaryPin}
                </button>
                <button type="button" className="btn btn-danger" onClick={handleRemoveSecondary}>
                  {t.removeSecondaryPin}
                </button>
              </div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                <strong>{t.vaultLocationLabel}:</strong>{" "}
                <span className="selectable-text">{settings.vault_path}</span>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* TAB 4: SECURITY LOGS & RESET */}
      {activeTab === "logs" && (
        <div className="settings-tab-panel">
          <div className="settings-section-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <h3 className="settings-section-title">{t.localGuardLogTitle}</h3>
            {guardIncidents.length === 0 ? (
              <p style={{ margin: 0, color: "var(--text-muted)", fontSize: 13 }}>
                {t.noGuardIncidents}
              </p>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 240, overflowY: "auto" }}>
                {guardIncidents.map((inc) => (
                  <div key={inc.id} className="settings-subcard">
                    <div style={{ display: "flex", justifyContent: "space-between" }}>
                      <strong className="text-amber">{inc.process_name}</strong>
                      <span className="tabular-nums" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {inc.timestamp_human}
                      </span>
                    </div>
                    <div className="selectable-text" style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                      {inc.file_touched}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div
            className="settings-section-card"
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 16,
              flexWrap: "wrap",
              borderColor: "rgba(251, 113, 133, 0.35)",
            }}
          >
            <div>
              <div className="text-coral" style={{ fontWeight: 700, fontSize: 14 }}>
                {t.dangerZoneTitle}
              </div>
              <p style={{ margin: "4px 0 0 0", fontSize: 12.5, color: "var(--text-secondary)" }}>
                {t.dangerZoneDesc}
              </p>
            </div>
            <button
              type="button"
              className="btn btn-danger"
              onClick={onOpenDeleteLocalFilesModal}
            >
              <TrashIcon size={13} />
              <span>{t.deleteLocalFilesButton}</span>
            </button>
          </div>
        </div>
      )}

      {/* Quiet version and Studio DLLusion credit line at the very bottom of Settings */}
      <div className="settings-about">
        <span>FiT {t.appVersion}</span>
        <span aria-hidden="true">·</span>
        <span>Studio</span>
        <DLLusionWordmark />
        <span aria-hidden="true">·</span>
        <span className="selectable-text">www.dllusion.com</span>
        <span aria-hidden="true">·</span>
        <span>.keng</span>
      </div>
    </div>
  );
};
