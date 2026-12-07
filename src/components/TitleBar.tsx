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
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LanguagePicker, useI18n } from "../i18n";
import {
  CloseIcon,
  FiTLogoIcon,
  LockIcon,
  MaximizeIcon,
  MinimizeIcon,
  RestoreIcon,
} from "./Icons";

interface TitleBarProps {
  unlocked: boolean;
  onLockVault: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  unlocked,
  onLockVault,
}) => {
  const { t } = useI18n();
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let unlisten: (() => void) | undefined;
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized).catch(() => {});
    win
      .onResized(() => {
        win.isMaximized().then(setIsMaximized).catch(() => {});
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleMinimize = () => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    getCurrentWindow().minimize().catch(() => {});
  };

  const handleToggleMaximize = () => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const win = getCurrentWindow();
    win
      .toggleMaximize()
      .then(() => win.isMaximized().then(setIsMaximized))
      .catch(() => {});
  };

  const handleClose = () => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    getCurrentWindow().close().catch(() => {});
  };

  return (
    <header
      className="titlebar"
      data-tauri-drag-region
      onDoubleClick={(e) => {
        const target = e.target as HTMLElement;
        if (!unlocked || target.closest("button, input")) return;
        handleToggleMaximize();
      }}
    >
      <div className="titlebar-left" data-tauri-drag-region>
        <div className="titlebar-brand" data-tauri-drag-region>
          <FiTLogoIcon size={18} />
          <span className="titlebar-app-name" data-tauri-drag-region>{t.exeTitleBar}</span>
        </div>
      </div>

      <div className="titlebar-right" style={{ gap: 4 }}>
        {unlocked && <LanguagePicker compact align="right" />}
        {unlocked && (
          <button
            type="button"
            className="titlebar-icon-action"
            onClick={onLockVault}
            title={t.lockVault}
            aria-label={t.lockVault}
          >
            <LockIcon size={13} />
          </button>
        )}
        <div className="window-controls">
          <button
            type="button"
            className="window-btn"
            onClick={handleMinimize}
            aria-label={t.minimizeWindow}
            title={t.minimizeWindow}
          >
            <MinimizeIcon />
          </button>
          {unlocked && (
            <button
              type="button"
              className="window-btn"
              onClick={handleToggleMaximize}
              aria-label={isMaximized ? t.restoreWindow : t.maximizeWindow}
              title={isMaximized ? t.restoreWindow : t.maximizeWindow}
            >
              {isMaximized ? <RestoreIcon /> : <MaximizeIcon />}
            </button>
          )}
          <button
            type="button"
            className="window-btn close"
            onClick={handleClose}
            aria-label={t.closeWindow}
            title={t.closeWindow}
          >
            <CloseIcon />
          </button>
        </div>
      </div>
    </header>
  );
};
