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
import { sanitizeDashFree, sanitizeLiveTextInput } from "../api/client";
import { useI18n } from "../i18n";

interface InlineEditableTextProps {
  value: string;
  onCommit: (nextValue: string) => Promise<void> | void;
  className?: string;
  style?: React.CSSProperties;
  /**
   * Bump this number (e.g. from a context menu "Rename" action) to switch the
   * text into edit mode programmatically. Initial value never starts editing.
   */
  editingTrigger?: number;
}

export const InlineEditableText: React.FC<InlineEditableTextProps> = ({
  value,
  onCommit,
  className,
  style,
  editingTrigger,
}) => {
  const { t } = useI18n();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(value);
  const inputRef = useRef<HTMLInputElement>(null);
  const cancellingRef = useRef(false);

  useEffect(() => {
    setDraft(value);
  }, [value]);

  useEffect(() => {
    if (editing && inputRef.current) {
      cancellingRef.current = false;
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [editing]);

  const startEdit = () => {
    cancellingRef.current = false;
    setDraft(value);
    setEditing(true);
  };

  const lastTriggerRef = useRef(editingTrigger);
  useEffect(() => {
    if (editingTrigger === undefined || editingTrigger === lastTriggerRef.current) return;
    lastTriggerRef.current = editingTrigger;
    cancellingRef.current = false;
    setDraft(value);
    setEditing(true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editingTrigger]);

  const commit = async () => {
    if (cancellingRef.current) {
      cancellingRef.current = false;
      return;
    }
    const trimmed = sanitizeDashFree(draft);
    setEditing(false);
    if (!trimmed || trimmed === value) {
      setDraft(value);
      return;
    }
    try {
      await onCommit(trimmed);
    } catch {
      setDraft(value);
    }
  };

  const cancel = () => {
    cancellingRef.current = true;
    setDraft(value);
    setEditing(false);
  };

  if (editing) {
    return (
      <input
        ref={inputRef}
        type="text"
        className="inline-rename-input"
        value={draft}
        onChange={(e) => setDraft(sanitizeLiveTextInput(e.target.value))}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            commit();
          } else if (e.key === "Escape") {
            e.preventDefault();
            cancel();
          }
        }}
        onClick={(e) => e.stopPropagation()}
        style={{
          width: Math.max(120, Math.min(300, draft.length * 8 + 24)),
          maxWidth: "100%",
          minWidth: 0,
          boxSizing: "border-box",
          ...style,
        }}
      />
    );
  }

  return (
    <span
      tabIndex={0}
      role="button"
      title={t.renameHint}
      className={`inline-rename-trigger selectable-text ${className ?? ""}`}
      style={style}
      onDoubleClick={(e) => {
        e.stopPropagation();
        startEdit();
      }}
      onKeyDown={(e) => {
        if (e.key === "F2") {
          e.preventDefault();
          e.stopPropagation();
          startEdit();
        }
      }}
    >
      {value}
    </span>
  );
};
