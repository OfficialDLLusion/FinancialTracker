// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React from "react";
import { createPortal } from "react-dom";
import { useI18n } from "../i18n";
import { LockIcon } from "./Icons";

interface PrivacyVeilProps {
  visible: boolean;
}

export const PrivacyVeil: React.FC<PrivacyVeilProps> = ({ visible }) => {
  const { t } = useI18n();
  // Direkt unter body, damit kein Stapelkontext der App den Schleier überdeckt.
  return createPortal(
    <div
      className={`privacy-veil ${visible ? "visible" : ""}`}
      role="status"
      aria-live="polite"
      aria-hidden={!visible}
    >
      <div
        style={{
          width: 48,
          height: 48,
          borderRadius: 12,
          background: "var(--bg-card)",
          border: "1px solid var(--border-strong)",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          color: "var(--accent-blue)",
          marginBottom: 14,
        }}
      >
        <LockIcon size={21} />
      </div>
      <h2 style={{ margin: "0 0 6px 0", fontSize: 17, fontWeight: 600 }}>{t.privacyVeilTitle}</h2>
      <p style={{ margin: 0, color: "var(--text-secondary)", fontSize: 13 }}>{t.privacyVeilSubtitle}</p>
    </div>,
    document.body
  );
};
