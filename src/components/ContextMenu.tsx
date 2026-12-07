// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

export interface ContextMenuAction {
  id: string;
  label: string;
  icon?: React.ReactNode;
  /** Shown in coral, e.g. for "Delete". */
  danger?: boolean;
  disabled?: boolean;
  /** Optional colored dot, e.g. for category colors. */
  swatch?: string;
  onSelect: () => void | Promise<void>;
}

export interface ContextMenuSeparator {
  id: string;
  separator: true;
}

export interface ContextMenuHeader {
  id: string;
  header: string;
}

export type ContextMenuEntry = ContextMenuAction | ContextMenuSeparator | ContextMenuHeader;

function isAction(entry: ContextMenuEntry): entry is ContextMenuAction {
  return !("separator" in entry) && !("header" in entry);
}

interface ContextMenuState {
  x: number;
  y: number;
  entries: ContextMenuEntry[];
}

const VIEWPORT_MARGIN = 8;

interface ContextMenuPopoverProps {
  state: ContextMenuState;
  onClose: () => void;
}

const ContextMenuPopover: React.FC<ContextMenuPopoverProps> = ({ state, onClose }) => {
  const menuRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number }>({ left: state.x, top: state.y });
  const actionIndexes = state.entries
    .map((entry, idx) => (isAction(entry) && !entry.disabled ? idx : -1))
    .filter((idx) => idx >= 0);
  const [activeIdx, setActiveIdx] = useState<number>(-1);

  // Clamp into the viewport once the real size is known.
  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const maxLeft = window.innerWidth - rect.width - VIEWPORT_MARGIN;
    const maxTop = window.innerHeight - rect.height - VIEWPORT_MARGIN;
    let left = state.x;
    let top = state.y;
    if (left > maxLeft) left = Math.max(VIEWPORT_MARGIN, state.x - rect.width);
    if (top > maxTop) top = Math.max(VIEWPORT_MARGIN, state.y - rect.height);
    setPos({
      left: Math.max(VIEWPORT_MARGIN, Math.min(left, maxLeft)),
      top: Math.max(VIEWPORT_MARGIN, Math.min(top, maxTop)),
    });
    el.focus();
  }, [state]);

  useEffect(() => {
    const onPointerDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const onScroll = (e: Event) => {
      if (menuRef.current && menuRef.current.contains(e.target as Node)) return;
      onClose();
    };
    const onBlur = () => onClose();
    window.addEventListener("mousedown", onPointerDown, true);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", onBlur);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("mousedown", onPointerDown, true);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", onBlur);
      window.removeEventListener("blur", onBlur);
    };
  }, [onClose]);

  const runAction = (entry: ContextMenuAction) => {
    if (entry.disabled) return;
    onClose();
    void entry.onSelect();
  };

  const moveActive = (dir: 1 | -1) => {
    if (actionIndexes.length === 0) return;
    const current = actionIndexes.indexOf(activeIdx);
    const nextPos =
      current === -1
        ? dir === 1
          ? 0
          : actionIndexes.length - 1
        : (current + dir + actionIndexes.length) % actionIndexes.length;
    setActiveIdx(actionIndexes[nextPos]);
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      moveActive(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      moveActive(-1);
    } else if (e.key === "Home") {
      e.preventDefault();
      if (actionIndexes.length) setActiveIdx(actionIndexes[0]);
    } else if (e.key === "End") {
      e.preventDefault();
      if (actionIndexes.length) setActiveIdx(actionIndexes[actionIndexes.length - 1]);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      const entry = state.entries[activeIdx];
      if (entry && isAction(entry)) runAction(entry);
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  };

  return (
    <div
      ref={menuRef}
      className="context-menu-popover"
      role="menu"
      tabIndex={-1}
      style={{ left: pos.left, top: pos.top }}
      onKeyDown={onKeyDown}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
    >
      {state.entries.map((entry, idx) => {
        if ("separator" in entry) {
          return <div key={entry.id} className="context-menu-separator" role="separator" />;
        }
        if ("header" in entry) {
          return (
            <div key={entry.id} className="context-menu-header">
              {entry.header}
            </div>
          );
        }
        return (
          <button
            key={entry.id}
            type="button"
            role="menuitem"
            disabled={entry.disabled}
            className={`context-menu-item ${entry.danger ? "is-danger" : ""} ${
              activeIdx === idx ? "is-active" : ""
            }`}
            onMouseEnter={() => setActiveIdx(idx)}
            onMouseLeave={() => setActiveIdx(-1)}
            onClick={() => runAction(entry)}
          >
            <span className="context-menu-icon" aria-hidden="true">
              {entry.swatch ? (
                <span className="category-dot" style={{ background: entry.swatch }} />
              ) : (
                entry.icon
              )}
            </span>
            <span className="context-menu-label">{entry.label}</span>
          </button>
        );
      })}
    </div>
  );
};

/**
 * Small hook that owns one context menu. Call `openAt(event, entries)` from any
 * `onContextMenu` handler and render `menu` once somewhere in the component.
 */
export function useContextMenu() {
  const [state, setState] = useState<ContextMenuState | null>(null);

  const close = useCallback(() => setState(null), []);

  const openAt = useCallback((e: React.MouseEvent, entries: ContextMenuEntry[]) => {
    e.preventDefault();
    e.stopPropagation();
    if (entries.length === 0) return;
    setState({ x: e.clientX, y: e.clientY, entries });
  }, []);

  const openAtElement = useCallback((el: HTMLElement, entries: ContextMenuEntry[]) => {
    if (entries.length === 0) return;
    const rect = el.getBoundingClientRect();
    setState({ x: rect.left, y: rect.bottom + 4, entries });
  }, []);

  const menu =
    state && typeof document !== "undefined"
      ? createPortal(<ContextMenuPopover state={state} onClose={close} />, document.body)
      : null;

  return { isOpen: state !== null, openAt, openAtElement, close, menu };
}
