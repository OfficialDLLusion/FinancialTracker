// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useState } from "react";
import { AlertTriangleIcon, TrashIcon } from "./Icons";
import { useI18n } from "../i18n";

export interface DeleteLocalFilesModalProps {
  open: boolean;
  onClose: () => void;
  onConfirmDelete: (pin: string, deleteBackups: boolean) => Promise<void>;
}

export const DeleteLocalFilesModal: React.FC<DeleteLocalFilesModalProps> = ({
  open,
  onClose,
  onConfirmDelete,
}) => {
  const { t } = useI18n();
  const [deleteBackups, setDeleteBackups] = useState(false);
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // PIN und Fehlertext nie über das Schließen des Dialogs hinaus behalten.
  useEffect(() => {
    if (!open) {
      setPin("");
      setError(null);
    }
  }, [open]);

  if (!open) return null;

  const handleConfirm = async () => {
    setError(null);
    setBusy(true);
    try {
      await onConfirmDelete(pin, deleteBackups);
      onClose();
    } catch (err) {
      setPin("");
      setError(err instanceof Error ? err.message : "Reset failed.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={() => !busy && onClose()}>
      <div
        className="modal-panel"
        style={{ maxWidth: 480 }}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 10 }}>
          <AlertTriangleIcon size={20} className="text-coral" />
          <h3 style={{ margin: 0, fontSize: 16 }}>{t.deleteModalTitle}</h3>
        </div>

        <p style={{ margin: "0 0 12px 0", fontSize: 12.5, color: "var(--text-secondary)" }}>
          {t.deleteModalWarning}
        </p>

        {error && <div className="error-banner">{error}</div>}

        <div style={{ display: "flex", flexDirection: "column", gap: 8, marginBottom: 16 }}>
          <label
            className="fluent-card-compact"
            style={{
              display: "flex",
              alignItems: "flex-start",
              gap: 10,
              cursor: "pointer",
              borderColor: !deleteBackups ? "var(--accent)" : undefined,
              background: !deleteBackups ? "var(--accent-soft)" : "var(--bg-surface)",
            }}
          >
            <input
              type="radio"
              name="delete-local-mode"
              checked={!deleteBackups}
              onChange={() => setDeleteBackups(false)}
              style={{ marginTop: 3 }}
            />
            <span style={{ fontSize: 12.5, fontWeight: 500 }}>{t.deleteOptionVaultOnly}</span>
          </label>

          <label
            className="fluent-card-compact"
            style={{
              display: "flex",
              alignItems: "flex-start",
              gap: 10,
              cursor: "pointer",
              borderColor: deleteBackups ? "var(--accent-coral)" : undefined,
              background: deleteBackups ? "var(--accent-coral-soft)" : "var(--bg-surface)",
            }}
          >
            <input
              type="radio"
              name="delete-local-mode"
              checked={deleteBackups}
              onChange={() => setDeleteBackups(true)}
              style={{ marginTop: 3 }}
            />
            <span style={{ fontSize: 12.5, fontWeight: 500 }}>{t.deleteOptionVaultAndBackups}</span>
          </label>
        </div>

        <div style={{ marginBottom: 16 }}>
          <label className="field-label" htmlFor="delete-local-pin">
            {t.pinLabel}
          </label>
          <input
            id="delete-local-pin"
            type="password"
            className="input tabular-nums"
            value={pin}
            onChange={(e) => setPin(e.target.value)}
            autoComplete="off"
            disabled={busy}
          />
        </div>

        <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
          <button type="button" className="btn" disabled={busy} onClick={onClose}>
            {t.cancel}
          </button>
          <button
            type="button"
            className="btn btn-danger"
            disabled={busy || !pin}
            onClick={() => void handleConfirm()}
          >
            <TrashIcon size={13} />
            <span>{busy ? "…" : t.deleteConfirmButton}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
