// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  commands,
  DashboardBootstrapPayload_Serialize,
  VaultBootstrapState,
} from "./bindings";
import { parseDecimalToCentsClient, unwrapCommand } from "./api/client";
import { STRINGS } from "./strings";
import { seedSampleData } from "./api/sampleData";
import { DeleteLocalFilesModal } from "./components/DeleteLocalFilesModal";
import { PrivacyVeil } from "./components/PrivacyVeil";
import { TitleBar } from "./components/TitleBar";
import { OnboardingPayload, UnlockScreen } from "./components/UnlockScreen";
import { OverviewView } from "./views/OverviewView";

const STORAGE_AUTOLOCK_KEY = "fit_auto_lock_minutes";
const DEFAULT_AUTOLOCK_MINUTES = 5;
// setTimeout läuft über 2^31 ms über und würde sofort auslösen.
const MAX_AUTOLOCK_MINUTES = 1440;

async function ensureDebtModuleEnabled(
  dash: DashboardBootstrapPayload_Serialize,
  cycleOffset: number
): Promise<DashboardBootstrapPayload_Serialize> {
  if (dash.debt_module.enabled) return dash;
  return unwrapCommand(commands.configureDebtModule(true, true, cycleOffset));
}

/** Kleines Sperrfenster oder großes App-Fenster. Scheitert nie, die App läuft in jeder Größe. */
async function showLockWindow(locked: boolean): Promise<void> {
  if (!("__TAURI_INTERNALS__" in window)) return;
  await commands.setLockWindow(locked).catch(() => {});
}

export const App: React.FC = () => {
  const [bootstrap, setBootstrap] = useState<VaultBootstrapState | null>(null);
  const [payload, setPayload] = useState<DashboardBootstrapPayload_Serialize | null>(null);
  const [cycleOffset, setCycleOffset] = useState(0);
  const cycleOffsetRef = useRef(0);
  useEffect(() => {
    cycleOffsetRef.current = cycleOffset;
  }, [cycleOffset]);

  const [autoLockMinutes, setAutoLockMinutes] = useState<number>(() => {
    try {
      const raw = window.localStorage.getItem(STORAGE_AUTOLOCK_KEY);
      if (raw === null) return DEFAULT_AUTOLOCK_MINUTES;
      const parsed = Number.parseInt(raw, 10);
      return Number.isFinite(parsed) && parsed >= 0
        ? Math.min(parsed, MAX_AUTOLOCK_MINUTES)
        : DEFAULT_AUTOLOCK_MINUTES;
    } catch {
      return DEFAULT_AUTOLOCK_MINUTES;
    }
  });
  const [notice, setNotice] = useState<string | null>(null);
  const [windowFocused, setWindowFocused] = useState(true);
  const [nativeDialogOpenCount, setNativeDialogOpenCount] = useState(0);
  const [bootError, setBootError] = useState<string | null>(null);
  const [deleteModalOpen, setDeleteModalOpen] = useState(false);
  // Nach dem Entsperren wächst erst das leere Fenster, dann erscheinen die Daten.
  const [entering, setEntering] = useState(false);
  const lockCountRef = useRef(0);

  const refreshBootstrap = useCallback(async () => {
    try {
      const state = await unwrapCommand(commands.getVaultBootstrapState());
      setBootstrap(state);
      if (state.unlocked) {
        const dash = await unwrapCommand(commands.buildDashboardBootstrap(0));
        setPayload(await ensureDebtModuleEnabled(dash, 0));
      }
    } catch (err) {
      setBootError(err instanceof Error ? err.message : "Unable to load local vault.");
    }
  }, []);

  useEffect(() => {
    refreshBootstrap();
  }, [refreshBootstrap]);

  const handleLockVault = useCallback(async () => {
    lockCountRef.current += 1;
    await unwrapCommand(commands.lockVault()).catch(() => {});
    setPayload(null);
    setCycleOffset(0);
    setBootstrap((prev) => (prev ? { ...prev, unlocked: false } : prev));
  }, []);

  useEffect(() => {
    let unlistenFocus: (() => void) | undefined;
    let unlistenLocked: (() => void) | undefined;
    let unlistenBackups: (() => void) | undefined;

    listen<boolean>("fit://window-focus", (event) => {
      setWindowFocused(Boolean(event.payload));
    })
      .then((fn) => {
        unlistenFocus = fn;
      })
      .catch(() => {});

    listen("fit://vault-locked", () => {
      lockCountRef.current += 1;
      setPayload(null);
      setCycleOffset(0);
      setBootstrap((prev) => (prev ? { ...prev, unlocked: false } : prev));
    })
      .then((fn) => {
        unlistenLocked = fn;
      })
      .catch(() => {});

    listen("fit://backups-updated", () => {
      void unwrapCommand(commands.buildDashboardBootstrap(cycleOffsetRef.current))
        .then((dash) => setPayload(dash))
        .catch(() => {});
    })
      .then((fn) => {
        unlistenBackups = fn;
      })
      .catch(() => {});

    return () => {
      if (unlistenFocus) unlistenFocus();
      if (unlistenLocked) unlistenLocked();
      if (unlistenBackups) unlistenBackups();
    };
  }, []);

  useEffect(() => {
    const onContextMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && target.closest("input, textarea, .selectable-text")) {
        return;
      }
      e.preventDefault();
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l" && payload) {
        e.preventDefault();
        handleLockVault();
      }
    };

    window.addEventListener("contextmenu", onContextMenu);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("contextmenu", onContextMenu);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [payload, handleLockVault]);

  useEffect(() => {
    if (!payload || autoLockMinutes <= 0) return;

    let timerId = window.setTimeout(() => {
      handleLockVault();
    }, autoLockMinutes * 60 * 1000);

    const resetInactivityTimer = () => {
      window.clearTimeout(timerId);
      timerId = window.setTimeout(() => {
        handleLockVault();
      }, autoLockMinutes * 60 * 1000);
    };

    window.addEventListener("pointerdown", resetInactivityTimer);
    window.addEventListener("keydown", resetInactivityTimer);
    return () => {
      window.clearTimeout(timerId);
      window.removeEventListener("pointerdown", resetInactivityTimer);
      window.removeEventListener("keydown", resetInactivityTimer);
    };
  }, [payload, autoLockMinutes, handleLockVault]);

  const handleChangeAutoLockMinutes = (minutes: number) => {
    setAutoLockMinutes(minutes);
    try {
      window.localStorage.setItem(STORAGE_AUTOLOCK_KEY, String(minutes));
    } catch {
      // ignore storage errors
    }
  };

  const withNativeDialogPaused = useCallback(async <T,>(fn: () => Promise<T>): Promise<T> => {
    setNativeDialogOpenCount((c) => c + 1);
    try {
      return await fn();
    } finally {
      setNativeDialogOpenCount((c) => Math.max(0, c - 1));
    }
  }, []);

  const showsLock = !payload && !entering;
  const booted = bootstrap !== null;
  useEffect(() => {
    if (booted) void showLockWindow(showsLock);
  }, [booted, showsLock]);

  const enterApp = async (dash: DashboardBootstrapPayload_Serialize) => {
    const lockCount = lockCountRef.current;
    setEntering(true);
    await showLockWindow(false);
    setEntering(false);
    // Wurde inzwischen wieder gesperrt, bleiben die Daten verborgen.
    if (lockCountRef.current !== lockCount) return;
    setPayload(dash);
    setCycleOffset(0);
    setBootstrap((prev) => (prev ? { ...prev, initialized: true, unlocked: true } : prev));
  };

  const handleInitialize = async (input: OnboardingPayload) => {
    const trimmedSalary = input.salaryRaw.trim() || "0,00";
    const salaryCents = parseDecimalToCentsClient(trimmedSalary, true);
    if (salaryCents === null) {
      throw new Error("Enter a valid income amount (e.g. 2.500,00 or leave blank for 0,00).");
    }
    let dash = await unwrapCommand(
      commands.initializePrimaryVault(input.pin, salaryCents, input.paydayDay, input.currencyCode)
    );
    const problems: string[] = [];
    if (input.secondaryPin) {
      try {
        await unwrapCommand(commands.configureSecondaryPin(input.pin, input.secondaryPin));
      } catch (err) {
        problems.push(
          `The secondary profile PIN was not saved (${
            err instanceof Error ? err.message : "unknown error"
          }).`
        );
      }
    }
    dash = await ensureDebtModuleEnabled(dash, 0).catch(() => dash);
    if (input.addSampleData) {
      const seededFrom = dash;
      dash = await seedSampleData(seededFrom).catch(() => seededFrom);
    }
    setNotice(problems.length ? problems.join(" ") : null);
    await enterApp(dash);
  };

  const handleUnlock = async (pin: string) => {
    const dash = await ensureDebtModuleEnabled(await unwrapCommand(commands.unlockVault(pin)), 0);
    await enterApp(dash);
  };

  const handleRestoreBackup = async (
    backupPath: string,
    backupPassword: string,
    newPin: string
  ) => {
    const dash = await ensureDebtModuleEnabled(
      await unwrapCommand(commands.restoreEncryptedBackup(backupPath, backupPassword, newPin)),
      0
    );
    setNotice(STRINGS.backupRestoredNotice);
    await enterApp(dash);
  };

  const handleConfirmDeleteLocalFiles = async (pin: string, deleteBackups: boolean) => {
    await unwrapCommand(commands.deleteLocalFiles(pin, deleteBackups));
    await commands.setAllowScreenCapture(false, 0).catch(() => {});
    try {
      window.localStorage.clear();
    } catch {
      // ignore
    }
    window.dispatchEvent(new Event("fit://local-storage-reset"));
    setAutoLockMinutes(DEFAULT_AUTOLOCK_MINUTES);
    setPayload(null);
    setCycleOffset(0);
    setNotice(null);
    const state = await unwrapCommand(commands.getVaultBootstrapState());
    setBootstrap(state);
  };

  const handleChangeCycleOffset = async (nextOffset: number) => {
    const dash = await unwrapCommand(commands.buildDashboardBootstrap(nextOffset));
    setCycleOffset(nextOffset);
    setPayload(dash);
  };

  const handleRecordSalary = async (
    salaryRaw: string,
    paydayDay: number,
    currencyCode: string | null
  ) => {
    const amountCents = parseDecimalToCentsClient(salaryRaw || "0,00", true);
    if (amountCents === null) {
      throw new Error("Enter a valid income amount (e.g. 2.500,00 or 0,00).");
    }
    const dash = await unwrapCommand(
      commands.recordSalaryAndPayday(amountCents, paydayDay, currencyCode, cycleOffset)
    );
    setPayload(dash);
  };

  const privacyVeilVisible = Boolean(
    payload &&
      payload.settings.privacy_blur_on_unfocus &&
      !windowFocused &&
      nativeDialogOpenCount === 0
  );

  return (
    <div className="app-shell">
      <TitleBar unlocked={Boolean(payload)} onLockVault={handleLockVault} />

      {bootError && (
        <div className="error-banner" style={{ margin: 16 }}>
          <span>{bootError}</span>
        </div>
      )}

      {notice && payload && (
        <div className="error-banner" style={{ margin: "8px 16px" }} role="status">
          <span>{notice}</span>
          <button type="button" className="btn btn-sm" onClick={() => setNotice(null)}>
            OK
          </button>
        </div>
      )}

      {showsLock && bootstrap ? (
        <UnlockScreen
          bootstrapState={bootstrap}
          onInitialize={handleInitialize}
          onUnlock={handleUnlock}
          onRestoreBackup={handleRestoreBackup}
          onWithNativeDialogPaused={withNativeDialogPaused}
          onOpenDeleteLocalFilesModal={() => setDeleteModalOpen(true)}
        />
      ) : payload ? (
        <OverviewView
          payload={payload}
          cycleOffset={cycleOffset}
          autoLockMinutes={autoLockMinutes}
          onChangeAutoLockMinutes={handleChangeAutoLockMinutes}
          onWithNativeDialogPaused={withNativeDialogPaused}
          onChangeCycleOffset={handleChangeCycleOffset}
          onRecordSalary={handleRecordSalary}
          onUpsertExpense={async (input) => {
            const dash = await unwrapCommand(commands.upsertSingleExpense(input, cycleOffset));
            setPayload(dash);
          }}
          onDeleteExpense={async (id) => {
            const dash = await unwrapCommand(commands.deleteSingleExpense(id, cycleOffset));
            setPayload(dash);
          }}
          onUpsertSubscription={async (input) => {
            const dash = await unwrapCommand(commands.upsertSubscription(input, cycleOffset));
            setPayload(dash);
          }}
          onDeleteSubscription={async (id) => {
            const dash = await unwrapCommand(commands.deleteSubscription(id, cycleOffset));
            setPayload(dash);
          }}
          onMarkDueSubscriptionsPaid={async () => {
            const dash = await unwrapCommand(commands.markDueSubscriptionsPaid(cycleOffset));
            setPayload(dash);
          }}
          onUpsertCategory={async (input) => {
            const dash = await unwrapCommand(commands.upsertCategory(input, cycleOffset));
            setPayload(dash);
            if (input.id) return input.id;
            const created = dash.categories.find(
              (c) =>
                c.scope === input.scope &&
                c.title.trim().toLowerCase() === input.title.trim().toLowerCase()
            );
            return created?.id;
          }}
          onDeleteCategory={async (id, reassignToCategoryId = null) => {
            const dash = await unwrapCommand(
              commands.deleteCategory(id, reassignToCategoryId ?? null, cycleOffset)
            );
            setPayload(dash);
          }}
          onUpsertDebt={async (input) => {
            const dash = await unwrapCommand(commands.upsertDebtObligation(input, cycleOffset));
            setPayload(dash);
          }}
          onDeleteDebt={async (id) => {
            const dash = await unwrapCommand(commands.deleteDebtObligation(id, cycleOffset));
            setPayload(dash);
          }}
          onValidateIban={(raw) => commands.validateIbanLive(raw)}
          onCopyIban={async (debtId) => {
            await unwrapCommand(commands.copyIbanSecret(debtId));
          }}
          onTogglePaid={async (kind, id, cycleIndex) => {
            const dash = await unwrapCommand(
              commands.toggleItemPaidStatus(kind, id, cycleIndex, cycleOffset)
            );
            setPayload(dash);
          }}
          onMoveRank={async (entityKind, id, targetCategoryId, prevRank, nextRank) => {
            const dash = await unwrapCommand(
              commands.moveItemRank(
                entityKind,
                id,
                targetCategoryId,
                prevRank,
                nextRank,
                cycleOffset
              )
            );
            setPayload(dash);
          }}
          onRenameInline={async (entityKind, id, newTitle) => {
            const dash = await unwrapCommand(
              commands.renameEntityInline(entityKind, id, newTitle, cycleOffset)
            );
            setPayload(dash);
          }}
          onUpdatePreferences={async (backupFolder, privacyBlur) => {
            const dash = await unwrapCommand(
              commands.updateVaultPreferences(backupFolder, privacyBlur, cycleOffset)
            );
            setPayload(dash);
          }}
          onSetAllowScreenCapture={async (allow) => {
            const dash = await unwrapCommand(commands.setAllowScreenCapture(allow, cycleOffset));
            if (dash) setPayload(dash);
          }}
          onUpsertBackupTarget={async (input) => {
            const dash = await unwrapCommand(commands.upsertBackupTarget(input, cycleOffset));
            setPayload(dash);
          }}
          onDeleteBackupTarget={async (id) => {
            const dash = await unwrapCommand(commands.deleteBackupTarget(id, cycleOffset));
            setPayload(dash);
          }}
          onTriggerBackupTarget={async (id) => {
            const dash = await unwrapCommand(commands.triggerBackupTarget(id, cycleOffset));
            setPayload(dash);
          }}
          onTriggerAllBackupTargets={async () => {
            const dash = await unwrapCommand(commands.triggerAllBackupTargets(cycleOffset));
            setPayload(dash);
          }}
          onOpenDeleteLocalFilesModal={() => setDeleteModalOpen(true)}
          onConfigureSecondaryPin={async (primaryPin, secondaryPin) => {
            await unwrapCommand(commands.configureSecondaryPin(primaryPin, secondaryPin));
          }}
          onRemoveSecondaryPin={async (primaryPin) => {
            await unwrapCommand(commands.removeSecondaryPin(primaryPin));
          }}
          onChangePrimaryPin={async (oldPin, newPin) => {
            await unwrapCommand(commands.changePrimaryPin(oldPin, newPin));
          }}
          onSetOpeningBalance={async (cents) => {
            const dash = await unwrapCommand(commands.setOpeningBalance(cents, cycleOffset));
            setPayload(dash);
          }}
          onExportEncryptedBackup={(folder, backupPin) =>
            unwrapCommand(commands.exportEncryptedBackup(folder, backupPin))
          }
          onExportCycleCsv={(filePath) =>
            unwrapCommand(commands.exportCycleCsv(filePath, cycleOffset))
          }
          onDismissGuardNotice={async () => {
            const dash = await unwrapCommand(commands.dismissGuardNotice(cycleOffset));
            setPayload(dash);
          }}
          onLoadGuardLog={() => unwrapCommand(commands.getGuardLog())}
        />
      ) : (
        <div className="unlock-stage" />
      )}

      <DeleteLocalFilesModal
        open={deleteModalOpen}
        onClose={() => setDeleteModalOpen(false)}
        onConfirmDelete={handleConfirmDeleteLocalFiles}
      />

      <PrivacyVeil visible={privacyVeilVisible} />
    </div>
  );
};
