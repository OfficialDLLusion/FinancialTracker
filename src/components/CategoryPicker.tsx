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
  resolveCategoryHexFallback,
  sanitizeDashFree,
  sanitizeLiveTextInput,
} from "../api/client";
import { useI18n } from "../i18n";
import { ContextMenuEntry, useContextMenu } from "./ContextMenu";
import { CheckIcon, ChevronDownIcon, PaletteIcon, PlusIcon, RenameIcon, TrashIcon } from "./Icons";

/** Width of every category / language / currency dropdown. Kept compact on purpose. */
export const PICKER_POPOVER_WIDTH = 264;

export interface ColorPaletteSelectorProps {
  value: string;
  onChange: (nextColorToken: string) => void;
  compact?: boolean;
  /** Hides the hex text field and custom label (used in tight spots). */
  dotsOnly?: boolean;
}

export const ColorPaletteSelector: React.FC<ColorPaletteSelectorProps> = ({
  value,
  onChange,
  compact = false,
  dotsOnly = false,
}) => {
  const { t } = useI18n();
  const hexValue = resolveCategoryHexFallback(value);

  return (
    <div onClick={(e) => e.stopPropagation()}>
      <div className="color-palette-grid" aria-label={t.chooseCategoryColorLabel}>
        {CATEGORY_COLOR_OPTIONS.map((opt) => {
          const storeVal = opt.cssBackground ? opt.token : opt.hex;
          const isColorSelected =
            value.trim().toLowerCase() === storeVal.toLowerCase() ||
            value.trim().toLowerCase() === opt.token.toLowerCase();
          return (
            <button
              key={opt.token}
              type="button"
              className={`color-dot-btn ${isColorSelected ? "selected" : ""}`}
              style={{
                width: compact ? 15 : 17,
                height: compact ? 15 : 17,
                background: opt.cssBackground ?? opt.hex,
              }}
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => {
                e.stopPropagation();
                onChange(storeVal);
              }}
              title={opt.label}
              aria-label={opt.label}
            />
          );
        })}
        {dotsOnly && (
          <input
            type="color"
            className="color-native-input color-native-input-dot"
            value={hexValue}
            onChange={(e) => onChange(e.target.value)}
            title={t.customColorLabel}
            aria-label={t.customColorLabel}
          />
        )}
      </div>

      {!dotsOnly && (
        <div className="color-custom-row">
          <input
            type="color"
            className="color-native-input"
            value={hexValue}
            onChange={(e) => onChange(e.target.value)}
            title={t.customColorLabel}
            aria-label={t.customColorLabel}
          />
          <input
            type="text"
            className="input input-sm tabular-nums"
            style={{ height: 24, fontSize: 11.5, padding: "0 7px", width: 88 }}
            value={value.startsWith("#") ? value : hexValue}
            onChange={(e) => {
              const cleaned = e.target.value.replace(/[^#0-9a-fA-F]/g, "").slice(0, 7);
              if (/^#[0-9a-fA-F]{3,6}$/.test(cleaned)) {
                onChange(cleaned);
              }
            }}
            placeholder="#38BDF8"
            aria-label={t.customColorLabel}
          />
          <span style={{ fontSize: 11, color: "var(--text-muted)" }}>{t.customColorLabel}</span>
        </div>
      )}
    </div>
  );
};

export interface CategoryPickerProps {
  scope: CategoryScope;
  categories: CategoryView[];
  selectedId: string;
  onSelect: (categoryId: string) => void | Promise<void>;
  onCreateCategory: (
    title: string,
    colorToken: string,
    scope: CategoryScope
  ) => Promise<string | void>;
  onUpdateCategoryColor?: (category: CategoryView, nextColorToken: string) => Promise<void>;
  onRenameCategory?: (categoryId: string, nextTitle: string) => Promise<void>;
  onDeleteCategory?: (
    categoryId: string,
    reassignToCategoryId?: string | null
  ) => Promise<void>;
  variant?: "input" | "pill";
  placeholder?: string;
}

function isCategoryInUseError(msg: string): boolean {
  const lower = msg.toLowerCase();
  return lower.includes("in use") || lower.includes("categoryinuse");
}

export const CategoryPicker: React.FC<CategoryPickerProps> = ({
  scope,
  categories,
  selectedId,
  onSelect,
  onCreateCategory,
  onUpdateCategoryColor,
  onRenameCategory,
  onDeleteCategory,
  variant = "input",
  placeholder,
}) => {
  const { t } = useI18n();
  const effectivePlaceholder = placeholder ?? t.selectCategoryPlaceholder;
  const ctx = useContextMenu();

  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [highlightIndex, setHighlightIndex] = useState(0);
  const [creating, setCreating] = useState(false);
  const [pendingDeleteId, setPendingDeleteId] = useState<string | null>(null);
  const [recoloringCatId, setRecoloringCatId] = useState<string | null>(null);
  const [renamingCatId, setRenamingCatId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [actionError, setActionError] = useState<string | null>(null);
  const [newTitle, setNewTitle] = useState("");
  const [newColorOpen, setNewColorOpen] = useState(false);
  const [popoverPos, setPopoverPos] = useState<{
    top: number;
    left: number;
    width: number;
    maxHeight: number;
  } | null>(null);

  const scopedCategories = useMemo(
    () => categories.filter((c) => c.scope === scope),
    [categories, scope]
  );

  const nextDefaultColor = useCallback(() => {
    const opt = CATEGORY_COLOR_OPTIONS[scopedCategories.length % CATEGORY_COLOR_OPTIONS.length];
    return opt.cssBackground ? opt.token : opt.hex;
  }, [scopedCategories.length]);

  const [chosenColor, setChosenColor] = useState<string>(nextDefaultColor);

  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);
  const filterInputRef = useRef<HTMLInputElement>(null);
  const newTitleRef = useRef<HTMLInputElement>(null);
  const renameInputRef = useRef<HTMLInputElement>(null);

  const updatePopoverPosition = useCallback(() => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const width = Math.min(PICKER_POPOVER_WIDTH, window.innerWidth - 16);
    const spaceBelow = window.innerHeight - rect.bottom - 12;
    const spaceAbove = rect.top - 12;
    const openAbove = spaceBelow < 260 && spaceAbove > spaceBelow;
    const maxHeight = Math.max(200, Math.min(420, openAbove ? spaceAbove : spaceBelow));
    const estHeight = Math.min(maxHeight, popoverRef.current?.offsetHeight ?? 340);
    const top = openAbove
      ? Math.max(8, rect.top - estHeight - 6)
      : Math.min(window.innerHeight - 200, rect.bottom + 6);
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8));
    setPopoverPos({ top, left, width, maxHeight });
  }, []);

  const selectedCategory = useMemo(
    () =>
      scopedCategories.find((c) => c.id === selectedId) ??
      categories.find((c) => c.id === selectedId) ??
      null,
    [scopedCategories, categories, selectedId]
  );

  const trimmedQuery = useMemo(() => sanitizeDashFree(query), [query]);
  const queryLower = trimmedQuery.toLowerCase();

  const filteredCategories = useMemo(() => {
    if (!queryLower) return scopedCategories;
    return scopedCategories.filter((c) => c.title.toLowerCase().includes(queryLower));
  }, [scopedCategories, queryLower]);

  const titleExists = useCallback(
    (title: string) => {
      const lower = title.trim().toLowerCase();
      return lower.length > 0 && scopedCategories.some((c) => c.title.trim().toLowerCase() === lower);
    },
    [scopedCategories]
  );

  const canCreateFromQuery = trimmedQuery.length > 0 && !titleExists(trimmedQuery);
  const totalOptions = filteredCategories.length + (canCreateFromQuery ? 1 : 0);
  const activeIdx =
    totalOptions === 0 ? -1 : Math.min(Math.max(0, highlightIndex), totalOptions - 1);

  const resetTransientState = () => {
    setPendingDeleteId(null);
    setRecoloringCatId(null);
    setRenamingCatId(null);
    setActionError(null);
    setNewColorOpen(false);
  };

  const openPopover = (opts?: { renameId?: string; recolorId?: string }) => {
    setQuery("");
    setNewTitle("");
    resetTransientState();
    const currentIdx = scopedCategories.findIndex((c) => c.id === selectedId);
    setHighlightIndex(currentIdx >= 0 ? currentIdx : 0);
    setChosenColor(nextDefaultColor());
    if (opts?.renameId) {
      const cat = scopedCategories.find((c) => c.id === opts.renameId);
      setRenamingCatId(opts.renameId);
      setRenameDraft(cat?.title ?? "");
    }
    if (opts?.recolorId) {
      setRecoloringCatId(opts.recolorId);
    }
    updatePopoverPosition();
    setOpen(true);
  };

  const closePopover = useCallback((refocus = false) => {
    setOpen(false);
    setPendingDeleteId(null);
    setRecoloringCatId(null);
    setRenamingCatId(null);
    setNewColorOpen(false);
    if (refocus) triggerRef.current?.focus();
  }, []);

  useLayoutEffect(() => {
    if (!open) return;
    updatePopoverPosition();
  }, [open, updatePopoverPosition, recoloringCatId, canCreateFromQuery, newColorOpen, pendingDeleteId]);

  useEffect(() => {
    if (!open) return;
    const raf = window.requestAnimationFrame(() => {
      if (renamingCatId) {
        renameInputRef.current?.focus();
        renameInputRef.current?.select();
      } else {
        filterInputRef.current?.focus();
      }
    });
    return () => window.cancelAnimationFrame(raf);
  }, [open, renamingCatId]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        wrapRef.current &&
        !wrapRef.current.contains(target) &&
        (!popoverRef.current || !popoverRef.current.contains(target))
      ) {
        closePopover();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !ctx.isOpen) {
        e.stopPropagation();
        closePopover(true);
      }
    };
    const onWindowResize = () => updatePopoverPosition();
    const onWindowScroll = (e: Event) => {
      if (popoverRef.current && popoverRef.current.contains(e.target as Node)) {
        return;
      }
      updatePopoverPosition();
    };
    window.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("resize", onWindowResize);
    window.addEventListener("scroll", onWindowScroll, true);
    return () => {
      window.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("resize", onWindowResize);
      window.removeEventListener("scroll", onWindowScroll, true);
    };
  }, [open, updatePopoverPosition, closePopover, ctx.isOpen]);

  const handleSelectExisting = async (categoryId: string) => {
    closePopover();
    setQuery("");
    await onSelect(categoryId);
  };

  const createCategory = async (rawTitle: string, colorToken: string) => {
    const title = sanitizeDashFree(rawTitle);
    if (!title || creating) return;
    if (titleExists(title)) {
      const existing = scopedCategories.find(
        (c) => c.title.trim().toLowerCase() === title.toLowerCase()
      );
      if (existing) await handleSelectExisting(existing.id);
      return;
    }
    setCreating(true);
    setActionError(null);
    try {
      const newId = await onCreateCategory(title, colorToken, scope);
      if (newId) {
        await onSelect(newId);
      }
      setQuery("");
      setNewTitle("");
      closePopover();
    } catch (err) {
      setActionError(sanitizeDashFree(err instanceof Error ? err.message : t.categoryActionFailed));
    } finally {
      setCreating(false);
    }
  };

  const handleDeleteOption = async (cat: CategoryView, forceAutoMove: boolean) => {
    if (!onDeleteCategory) return;
    setActionError(null);
    const totalLinked = cat.total_item_count ?? cat.item_count;
    if (!forceAutoMove && totalLinked > 0) {
      setPendingDeleteId((prev) => (prev === cat.id ? null : cat.id));
      return;
    }
    try {
      const fallbackOther = scopedCategories.find((c) => c.id !== cat.id);
      await onDeleteCategory(cat.id, forceAutoMove ? "__auto__" : null);
      setPendingDeleteId(null);
      if (selectedId === cat.id && fallbackOther) {
        await onSelect(fallbackOther.id);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : "";
      if (isCategoryInUseError(msg)) {
        setPendingDeleteId(cat.id);
      } else {
        setActionError(sanitizeDashFree(msg || t.categoryActionFailed));
      }
    }
  };

  const startRename = (cat: CategoryView) => {
    if (!onRenameCategory) return;
    setRecoloringCatId(null);
    setPendingDeleteId(null);
    setRenamingCatId(cat.id);
    setRenameDraft(cat.title);
  };

  const commitRename = async () => {
    const catId = renamingCatId;
    if (!catId || !onRenameCategory) return;
    const cat = scopedCategories.find((c) => c.id === catId);
    const next = sanitizeDashFree(renameDraft);
    setRenamingCatId(null);
    if (!cat || !next || next === cat.title) return;
    try {
      await onRenameCategory(catId, next);
    } catch (err) {
      setActionError(sanitizeDashFree(err instanceof Error ? err.message : t.categoryActionFailed));
    }
  };

  const buildCategoryMenu = (cat: CategoryView, fromTrigger: boolean): ContextMenuEntry[] => {
    const entries: ContextMenuEntry[] = [
      { id: "head", header: sanitizeDashFree(cat.title) },
    ];
    if (fromTrigger) {
      entries.push({
        id: "open",
        label: t.selectCategoryLabel,
        icon: <ChevronDownIcon size={12} />,
        onSelect: () => openPopover(),
      });
    }
    if (onRenameCategory) {
      entries.push({
        id: "rename",
        label: t.contextRename,
        icon: <RenameIcon />,
        onSelect: () => {
          if (fromTrigger || !open) {
            openPopover({ renameId: cat.id });
          } else {
            startRename(cat);
          }
        },
      });
    }
    if (onUpdateCategoryColor) {
      entries.push({
        id: "color",
        label: t.contextChangeColor,
        icon: <PaletteIcon size={13} />,
        onSelect: () => {
          if (fromTrigger || !open) {
            openPopover({ recolorId: cat.id });
          } else {
            setRenamingCatId(null);
            setRecoloringCatId(cat.id);
          }
        },
      });
    }
    if (onDeleteCategory) {
      entries.push({ id: "sep", separator: true });
      entries.push({
        id: "delete",
        label: t.deleteItem,
        icon: <TrashIcon size={12} />,
        danger: true,
        onSelect: () => {
          const linked = cat.total_item_count ?? cat.item_count;
          if (linked > 0) {
            if (fromTrigger || !open) openPopover();
            setPendingDeleteId(cat.id);
          } else {
            void handleDeleteOption(cat, false);
          }
        },
      });
    }
    return entries;
  };

  const handleTriggerKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === "Enter" || e.key === " " || e.key === "ArrowDown") {
      e.preventDefault();
      if (!open) {
        openPopover();
      }
    } else if (e.key === "F2" && selectedCategory && onRenameCategory) {
      e.preventDefault();
      openPopover({ renameId: selectedCategory.id });
    }
  };

  const handleFilterKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    blockMinusKeyDown(e);
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (totalOptions > 0) {
        setHighlightIndex((prev) => (prev + 1) % totalOptions);
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (totalOptions > 0) {
        setHighlightIndex((prev) => (prev - 1 + totalOptions) % totalOptions);
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      if (activeIdx >= 0 && activeIdx < filteredCategories.length) {
        void handleSelectExisting(filteredCategories[activeIdx].id);
      } else if (canCreateFromQuery && activeIdx === filteredCategories.length) {
        void createCategory(trimmedQuery, chosenColor);
      }
    } else if (e.key === "F2" && activeIdx >= 0 && activeIdx < filteredCategories.length) {
      e.preventDefault();
      startRename(filteredCategories[activeIdx]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closePopover(true);
    }
  };

  const displayDotColor = selectedCategory
    ? resolveCategoryColor(selectedCategory.color_token)
    : "#646E80";

  const triggerLabel = selectedCategory
    ? sanitizeDashFree(selectedCategory.title)
    : effectivePlaceholder;

  const canSubmitNew = sanitizeDashFree(newTitle).length > 0 && !creating;

  return (
    <div
      ref={wrapRef}
      className={`category-picker-wrap ${variant === "pill" ? "is-pill" : "is-input"}`}
    >
      <button
        ref={triggerRef}
        type="button"
        role="combobox"
        aria-expanded={open}
        aria-haspopup="listbox"
        aria-label={t.selectCategoryLabel}
        title={`${triggerLabel} · ${t.contextMenuHint}`}
        className={`category-picker-trigger ${
          variant === "pill" ? "variant-pill" : "variant-input"
        } ${open ? "open" : ""}`}
        onClick={() => {
          if (open) {
            closePopover();
          } else {
            openPopover();
          }
        }}
        onContextMenu={(e) => {
          if (!selectedCategory || selectedCategory.scope !== scope) {
            e.preventDefault();
            e.stopPropagation();
            openPopover();
            return;
          }
          ctx.openAt(e, buildCategoryMenu(selectedCategory, true));
        }}
        onKeyDown={handleTriggerKeyDown}
      >
        <span className="category-dot" style={{ background: displayDotColor }} />
        <span className="category-picker-label">{triggerLabel}</span>
        <ChevronDownIcon size={12} className="category-picker-chevron" />
      </button>

      {open &&
        popoverPos &&
        createPortal(
          <div
            ref={popoverRef}
            className="category-picker-popover category-picker-popover-portal"
            role="listbox"
            aria-label={t.selectCategoryLabel}
            style={{
              position: "fixed",
              top: popoverPos.top,
              left: popoverPos.left,
              width: popoverPos.width,
              maxHeight: popoverPos.maxHeight,
              zIndex: 9000,
              display: "flex",
              flexDirection: "column",
            }}
            onClick={(e) => e.stopPropagation()}
          >
            <input
              ref={filterInputRef}
              type="text"
              className="input input-sm category-picker-search"
              value={query}
              onChange={(e) => {
                const cleaned = sanitizeLiveTextInput(e.target.value);
                setQuery(cleaned);
                setHighlightIndex(0);
              }}
              onKeyDown={handleFilterKeyDown}
              placeholder={t.findOrCreateCategoryPlaceholder}
              aria-label={t.findOrCreateCategoryPlaceholder}
            />

            {actionError && (
              <div className="error-banner category-picker-error">
                <span>{actionError}</span>
              </div>
            )}

            <div className="category-picker-list" style={{ overflowY: "auto", flex: "1 1 auto" }}>
              {filteredCategories.map((cat, idx) => {
                const isHighlighted = activeIdx === idx;
                const isSelected = cat.id === selectedId;
                const catBg = resolveCategoryColor(cat.color_token);
                const isConfirmingDelete = pendingDeleteId === cat.id;
                const isRecoloring = recoloringCatId === cat.id;
                const isRenaming = renamingCatId === cat.id;
                const linkedCount = cat.total_item_count ?? cat.item_count;

                return (
                  <div key={cat.id}>
                    <div
                      className={`category-picker-option ${isHighlighted ? "highlighted" : ""} ${
                        isSelected ? "selected" : ""
                      }`}
                      onMouseEnter={() => setHighlightIndex(idx)}
                      onContextMenu={(e) => ctx.openAt(e, buildCategoryMenu(cat, false))}
                    >
                      <div className="category-picker-option-main">
                        {onUpdateCategoryColor ? (
                          <button
                            type="button"
                            className="category-dot-trigger"
                            style={{ background: catBg }}
                            onMouseDown={(e) => e.preventDefault()}
                            onClick={(e) => {
                              e.stopPropagation();
                              setRecoloringCatId((prev) => (prev === cat.id ? null : cat.id));
                            }}
                            title={t.cycleCategoryColorHint}
                            aria-label={t.cycleCategoryColorHint}
                          />
                        ) : (
                          <span className="category-dot" style={{ background: catBg }} />
                        )}
                        {isRenaming ? (
                          <input
                            ref={renameInputRef}
                            type="text"
                            className="inline-rename-input category-picker-rename-input"
                            value={renameDraft}
                            onChange={(e) => setRenameDraft(sanitizeLiveTextInput(e.target.value))}
                            onKeyDown={(e) => {
                              blockMinusKeyDown(e);
                              if (e.key === "Enter") {
                                e.preventDefault();
                                e.stopPropagation();
                                void commitRename();
                              } else if (e.key === "Escape") {
                                e.preventDefault();
                                e.stopPropagation();
                                setRenamingCatId(null);
                              }
                            }}
                            onBlur={() => void commitRename()}
                            aria-label={t.contextRename}
                          />
                        ) : (
                          <button
                            type="button"
                            role="option"
                            aria-selected={isSelected}
                            className="category-picker-option-select"
                            onMouseDown={(e) => e.preventDefault()}
                            onClick={() => void handleSelectExisting(cat.id)}
                            onDoubleClick={(e) => {
                              if (!onRenameCategory) return;
                              e.preventDefault();
                              e.stopPropagation();
                              startRename(cat);
                            }}
                          >
                            <span className="category-picker-option-text">
                              {sanitizeDashFree(cat.title)}
                            </span>
                            {linkedCount > 0 && (
                              <span className="category-picker-option-count tabular-nums">
                                {linkedCount}
                              </span>
                            )}
                          </button>
                        )}
                      </div>

                      {!isRenaming && (
                        <span className="category-picker-option-actions">
                          {isSelected && !isConfirmingDelete && (
                            <CheckIcon size={12} className="text-emerald" />
                          )}
                          {onRenameCategory && (
                            <button
                              type="button"
                              className="icon-btn category-picker-mini-btn"
                              onMouseDown={(e) => e.preventDefault()}
                              onClick={(e) => {
                                e.stopPropagation();
                                startRename(cat);
                              }}
                              title={t.contextRename}
                              aria-label={t.contextRename}
                            >
                              <RenameIcon size={11} />
                            </button>
                          )}
                          {onDeleteCategory && (
                            <button
                              type="button"
                              className="icon-btn category-picker-mini-btn is-danger"
                              onMouseDown={(e) => e.preventDefault()}
                              onClick={(e) => {
                                e.stopPropagation();
                                void handleDeleteOption(cat, false);
                              }}
                              title={t.deleteEmptyCategoryHint}
                              aria-label={t.deleteEmptyCategoryHint}
                            >
                              <TrashIcon size={11} />
                            </button>
                          )}
                        </span>
                      )}
                    </div>

                    {isConfirmingDelete && onDeleteCategory && (
                      <div className="category-delete-confirm" onClick={(e) => e.stopPropagation()}>
                        <span>
                          {t.categoryInUsePrefix} {linkedCount} {t.categoryInUseSuffix}
                        </span>
                        <div className="category-delete-confirm-actions">
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            onMouseDown={(e) => e.preventDefault()}
                            onClick={() => setPendingDeleteId(null)}
                          >
                            {t.cancel}
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm btn-danger"
                            onMouseDown={(e) => e.preventDefault()}
                            onClick={() => void handleDeleteOption(cat, true)}
                          >
                            {t.moveAndDeleteCategory}
                          </button>
                        </div>
                      </div>
                    )}

                    {isRecoloring && onUpdateCategoryColor && (
                      <div className="category-recolor-box" onClick={(e) => e.stopPropagation()}>
                        <ColorPaletteSelector
                          value={cat.color_token}
                          compact
                          onChange={(nextToken) => {
                            void onUpdateCategoryColor(cat, nextToken);
                          }}
                        />
                      </div>
                    )}
                  </div>
                );
              })}

              {canCreateFromQuery && (
                <button
                  type="button"
                  role="option"
                  aria-selected={activeIdx === filteredCategories.length}
                  disabled={creating}
                  className={`category-picker-option create-action ${
                    activeIdx === filteredCategories.length ? "highlighted" : ""
                  }`}
                  onMouseEnter={() => setHighlightIndex(filteredCategories.length)}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => void createCategory(trimmedQuery, chosenColor)}
                >
                  <span className="category-picker-option-main">
                    <PlusIcon size={12} className="text-emerald" />
                    <span
                      className="category-dot"
                      style={{ background: resolveCategoryColor(chosenColor) }}
                    />
                    <span className="category-picker-option-text">
                      {`${t.createCategoryPrefix} "${trimmedQuery}"`}
                    </span>
                  </span>
                </button>
              )}

              {filteredCategories.length === 0 && !canCreateFromQuery && (
                <div className="category-picker-empty">{t.noCategoriesFound}</div>
              )}
            </div>

            {/* Always visible quick create: name + color + Enter creates and selects in one step */}
            <form
              className="category-picker-create"
              onSubmit={(e) => {
                e.preventDefault();
                e.stopPropagation();
                void createCategory(newTitle || trimmedQuery, chosenColor);
              }}
            >
              <div className="category-quick-create-row">
                <button
                  type="button"
                  className={`category-dot-trigger category-quick-color ${newColorOpen ? "is-open" : ""}`}
                  style={{ background: resolveCategoryColor(chosenColor) }}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => setNewColorOpen((v) => !v)}
                  title={t.chooseCategoryColorLabel}
                  aria-label={t.chooseCategoryColorLabel}
                  aria-expanded={newColorOpen}
                />
                <input
                  ref={newTitleRef}
                  type="text"
                  className="input input-sm category-quick-create-input"
                  value={newTitle}
                  onChange={(e) => setNewTitle(sanitizeLiveTextInput(e.target.value))}
                  onKeyDown={(e) => {
                    blockMinusKeyDown(e);
                    if (e.key === "Escape") {
                      e.preventDefault();
                      e.stopPropagation();
                      closePopover(true);
                    }
                  }}
                  placeholder={t.newCategoryButton}
                  aria-label={t.newCategoryButton}
                />
                <button
                  type="submit"
                  className="btn btn-sm btn-primary category-quick-create-btn"
                  disabled={!canSubmitNew}
                  title={t.createCategoryPrefix}
                  aria-label={t.createCategoryPrefix}
                >
                  <PlusIcon size={12} />
                </button>
              </div>
              {(newColorOpen || canCreateFromQuery) && (
                <ColorPaletteSelector
                  value={chosenColor}
                  compact
                  dotsOnly
                  onChange={(nextToken) => {
                    setChosenColor(nextToken);
                    if (canCreateFromQuery) setHighlightIndex(filteredCategories.length);
                  }}
                />
              )}
              <div className="category-picker-footer-hint">
                <span>{t.categoryDropdownHint}</span>
              </div>
            </form>
          </div>,
          document.body
        )}

      {ctx.menu}
    </div>
  );
};
