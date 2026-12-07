// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { CategoryScope, CategoryView } from "../bindings";
import {
  blockMinusKeyDown,
  CATEGORY_COLOR_OPTIONS,
  resolveCategoryColor,
  sanitizeDashFree,
  sanitizeLiveTextInput,
} from "../api/client";
import { useI18n } from "../i18n";
import { ColorPaletteSelector } from "./CategoryPicker";
import { ContextMenuEntry, useContextMenu } from "./ContextMenu";
import { InlineEditableText } from "./InlineEditableText";
import { PaletteIcon, PlusIcon, RenameIcon, TagIcon, TrashIcon } from "./Icons";

export interface CategoryManagerActions {
  onCreateCategory: (title: string, colorToken: string, scope: CategoryScope) => Promise<unknown>;
  onRenameCategory: (categoryId: string, nextTitle: string) => Promise<void>;
  onUpdateCategoryColor: (category: CategoryView, nextColorToken: string) => Promise<void>;
  onDeleteCategory: (categoryId: string, reassignToCategoryId?: string | null) => Promise<void>;
}

export interface CategoryManagerButtonProps extends CategoryManagerActions {
  categories: CategoryView[];
  showDebts?: boolean;
  initialScope?: CategoryScope;
  /** Extra class for the trigger button. */
  buttonClassName?: string;
  /** Hide the text label and only show the icon. */
  iconOnly?: boolean;
}

const POPOVER_WIDTH = 320;

function colorForIndex(index: number): string {
  const opt = CATEGORY_COLOR_OPTIONS[index % CATEGORY_COLOR_OPTIONS.length];
  return opt.cssBackground ? opt.token : opt.hex;
}

/**
 * Compact category quick manager: create (name + color + Enter), rename on click,
 * recolor, right-click menu and one-click delete, grouped by area.
 */
export const CategoryManagerButton: React.FC<CategoryManagerButtonProps> = ({
  categories,
  showDebts = true,
  initialScope = "SingleExpenses",
  buttonClassName,
  iconOnly = false,
  onCreateCategory,
  onRenameCategory,
  onUpdateCategoryColor,
  onDeleteCategory,
}) => {
  const { t } = useI18n();
  const ctx = useContextMenu();
  const [open, setOpen] = useState(false);
  const [scope, setScope] = useState<CategoryScope>(initialScope);
  const [title, setTitle] = useState("");
  const [color, setColor] = useState<string>(colorForIndex(0));
  const [colorOpen, setColorOpen] = useState(false);
  const [recolorId, setRecolorId] = useState<string | null>(null);
  const [pendingDeleteId, setPendingDeleteId] = useState<string | null>(null);
  const [renameTriggers, setRenameTriggers] = useState<Record<string, number>>({});
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [pos, setPos] = useState<{ top: number; left: number; maxHeight: number } | null>(null);

  const triggerRef = useRef<HTMLButtonElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const scopes = useMemo(() => {
    const list: { scope: CategoryScope; label: string }[] = [
      { scope: "SingleExpenses", label: t.simpleOneTimeHeading },
      { scope: "Subscriptions", label: t.simpleSubsHeading },
    ];
    if (showDebts) list.push({ scope: "Debts", label: t.debtsButton });
    return list;
  }, [t, showDebts]);

  const scoped = useMemo(() => categories.filter((c) => c.scope === scope), [categories, scope]);

  const updatePos = useCallback(() => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const width = Math.min(POPOVER_WIDTH, window.innerWidth - 16);
    const left = Math.max(8, Math.min(rect.right - width, window.innerWidth - width - 8));
    const top = Math.min(rect.bottom + 6, window.innerHeight - 240);
    const maxHeight = Math.max(240, window.innerHeight - top - 12);
    setPos({ top, left, maxHeight });
  }, []);

  const openPanel = () => {
    setTitle("");
    setError(null);
    setRecolorId(null);
    setPendingDeleteId(null);
    setColorOpen(false);
    setColor(colorForIndex(categories.filter((c) => c.scope === scope).length));
    updatePos();
    setOpen(true);
  };

  useLayoutEffect(() => {
    if (open) updatePos();
  }, [open, updatePos]);

  useEffect(() => {
    if (!open) return;
    const raf = window.requestAnimationFrame(() => inputRef.current?.focus());
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (popoverRef.current?.contains(target) || triggerRef.current?.contains(target)) return;
      // Category picker popovers / color inputs rendered in portals count as inside.
      const el = target as HTMLElement;
      if (el.closest?.(".context-menu-popover")) return;
      setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !ctx.isOpen) {
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    const onResize = () => updatePos();
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    window.addEventListener("resize", onResize);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("resize", onResize);
    };
  }, [open, updatePos, ctx.isOpen]);

  const handleCreate = async () => {
    const clean = sanitizeDashFree(title);
    if (!clean || saving) return;
    if (scoped.some((c) => c.title.trim().toLowerCase() === clean.toLowerCase())) {
      setError(t.categoryExistsError);
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await onCreateCategory(clean, color, scope);
      setTitle("");
      setColor(colorForIndex(scoped.length + 1));
      inputRef.current?.focus();
    } catch (err) {
      setError(sanitizeDashFree(err instanceof Error ? err.message : t.categoryActionFailed));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (cat: CategoryView, force: boolean) => {
    setError(null);
    const linked = cat.total_item_count ?? cat.item_count;
    if (!force && linked > 0) {
      setPendingDeleteId((prev) => (prev === cat.id ? null : cat.id));
      return;
    }
    try {
      await onDeleteCategory(cat.id, force ? "__auto__" : null);
      setPendingDeleteId(null);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "";
      if (msg.toLowerCase().includes("in use") || msg.toLowerCase().includes("categoryinuse")) {
        setPendingDeleteId(cat.id);
      } else {
        setError(sanitizeDashFree(msg || t.categoryActionFailed));
      }
    }
  };

  const triggerRename = (catId: string) => {
    setRecolorId(null);
    setRenameTriggers((prev) => ({ ...prev, [catId]: (prev[catId] ?? 0) + 1 }));
  };

  const buildMenu = (cat: CategoryView): ContextMenuEntry[] => [
    { id: "head", header: sanitizeDashFree(cat.title) },
    { id: "rename", label: t.contextRename, icon: <RenameIcon />, onSelect: () => triggerRename(cat.id) },
    {
      id: "color",
      label: t.contextChangeColor,
      icon: <PaletteIcon size={13} />,
      onSelect: () => setRecolorId(cat.id),
    },
    { id: "sep", separator: true },
    {
      id: "delete",
      label: t.deleteItem,
      icon: <TrashIcon size={12} />,
      danger: true,
      onSelect: () => void handleDelete(cat, false),
    },
  ];

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className={buttonClassName ?? `btn btn-sm ${open ? "is-on" : ""}`}
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => (open ? setOpen(false) : openPanel())}
        title={t.categoryManagerTitle}
        aria-label={t.categoryManagerTitle}
      >
        <TagIcon size={13} />
        {!iconOnly && <span>{t.manageCategories}</span>}
      </button>

      {open &&
        pos &&
        createPortal(
          <div
            ref={popoverRef}
            className="category-manager-popover"
            role="dialog"
            aria-label={t.categoryManagerTitle}
            style={{ top: pos.top, left: pos.left, maxHeight: pos.maxHeight }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="category-manager-head">
              <strong>{t.categoryManagerTitle}</strong>
              <span className="category-manager-sub">{t.categoryManagerHint}</span>
            </div>

            <div className="pill-group category-manager-scopes" role="tablist">
              {scopes.map((opt) => (
                <button
                  key={opt.scope}
                  type="button"
                  role="tab"
                  aria-selected={scope === opt.scope}
                  className={`pill-btn ${scope === opt.scope ? "active" : ""}`}
                  onClick={() => {
                    setScope(opt.scope);
                    setPendingDeleteId(null);
                    setRecolorId(null);
                    setColor(colorForIndex(categories.filter((c) => c.scope === opt.scope).length));
                  }}
                >
                  {opt.label}
                  <span className="category-manager-scope-count tabular-nums">
                    {categories.filter((c) => c.scope === opt.scope).length}
                  </span>
                </button>
              ))}
            </div>

            <form
              className="category-manager-create"
              onSubmit={(e) => {
                e.preventDefault();
                void handleCreate();
              }}
            >
              <button
                type="button"
                className={`category-dot-trigger category-quick-color ${colorOpen ? "is-open" : ""}`}
                style={{ background: resolveCategoryColor(color) }}
                onClick={() => setColorOpen((v) => !v)}
                title={t.chooseCategoryColorLabel}
                aria-label={t.chooseCategoryColorLabel}
              />
              <input
                ref={inputRef}
                type="text"
                className="input input-sm"
                value={title}
                onChange={(e) => {
                  setTitle(sanitizeLiveTextInput(e.target.value));
                  if (error) setError(null);
                }}
                onKeyDown={blockMinusKeyDown}
                placeholder={t.newCategoryPlaceholder}
                aria-label={t.newCategoryButton}
              />
              <button
                type="submit"
                className="btn btn-sm btn-primary category-quick-create-btn"
                disabled={!sanitizeDashFree(title) || saving}
                title={t.createCategoryPrefix}
                aria-label={t.createCategoryPrefix}
              >
                <PlusIcon size={12} />
              </button>
            </form>
            {colorOpen && (
              <div className="category-manager-palette">
                <ColorPaletteSelector value={color} compact dotsOnly onChange={setColor} />
              </div>
            )}

            {error && <div className="error-banner category-picker-error">{error}</div>}

            <div className="category-manager-list">
              {scoped.length === 0 && <div className="category-picker-empty">{t.noCategoriesFound}</div>}
              {scoped.map((cat) => {
                const linked = cat.total_item_count ?? cat.item_count;
                return (
                  <div key={cat.id} className="category-manager-item">
                    <div
                      className="category-manager-row"
                      onContextMenu={(e) => ctx.openAt(e, buildMenu(cat))}
                    >
                      <button
                        type="button"
                        className="category-dot-trigger"
                        style={{ background: resolveCategoryColor(cat.color_token) }}
                        onClick={() => setRecolorId((prev) => (prev === cat.id ? null : cat.id))}
                        title={t.cycleCategoryColorHint}
                        aria-label={t.cycleCategoryColorHint}
                      />
                      <div
                        className="category-manager-title"
                        onClick={() => triggerRename(cat.id)}
                        title={t.renameHint}
                      >
                        <InlineEditableText
                          value={cat.title}
                          editingTrigger={renameTriggers[cat.id] ?? 0}
                          onCommit={(next) => onRenameCategory(cat.id, next)}
                        />
                      </div>
                      <span className="category-manager-meta tabular-nums">
                        {linked > 0 ? linked : ""}
                      </span>
                      <span className="category-manager-amount tabular-nums">
                        {cat.subtotal_cents > 0 ? cat.subtotal_formatted : ""}
                      </span>
                      <button
                        type="button"
                        className="icon-btn category-picker-mini-btn is-danger"
                        onClick={() => void handleDelete(cat, false)}
                        title={t.deleteEmptyCategoryHint}
                        aria-label={t.deleteEmptyCategoryHint}
                      >
                        <TrashIcon size={11} />
                      </button>
                    </div>
                    {pendingDeleteId === cat.id && (
                      <div className="category-delete-confirm">
                        <span>
                          {t.categoryInUsePrefix} {linked} {t.categoryInUseSuffix}
                        </span>
                        <div className="category-delete-confirm-actions">
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            onClick={() => setPendingDeleteId(null)}
                          >
                            {t.cancel}
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm btn-danger"
                            onClick={() => void handleDelete(cat, true)}
                          >
                            {t.moveAndDeleteCategory}
                          </button>
                        </div>
                      </div>
                    )}
                    {recolorId === cat.id && (
                      <div className="category-recolor-box">
                        <ColorPaletteSelector
                          value={cat.color_token}
                          compact
                          onChange={(next) => void onUpdateCategoryColor(cat, next)}
                        />
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>,
          document.body
        )}
      {ctx.menu}
    </>
  );
};
