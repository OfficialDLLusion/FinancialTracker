// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import type React from "react";
import { useCallback, useEffect, useRef, useState } from "react";

export interface DragItemMeta {
  id: string;
  label: string;
  subtitle?: string;
  categoryId: string | null;
  sortRank: string;
}

export interface DropTargetState {
  targetId: string | null;
  targetCategoryId: string | null;
  position: "before" | "after" | "into";
}

interface PendingDrag {
  item: DragItemMeta;
  startX: number;
  startY: number;
}

interface UsePointerDragOptions {
  items: DragItemMeta[];
  itemAttr?: string;
  categoryAttr?: string;
  dropContainerAttr?: string;
  onReorder: (
    draggedId: string,
    targetCategoryId: string | null,
    prevRank: string | null,
    nextRank: string | null
  ) => Promise<void> | void;
}

const DRAG_THRESHOLD_PX = 5;
const EDGE_SCROLL_ZONE_PX = 48;
const EDGE_SCROLL_STEP_PX = 14;

export function usePointerDrag({
  items,
  itemAttr = "data-drag-item-id",
  categoryAttr = "data-drag-category-id",
  dropContainerAttr = "data-drop-category-id",
  onReorder,
}: UsePointerDragOptions) {
  const [pending, setPending] = useState<PendingDrag | null>(null);
  const [dragging, setDragging] = useState<DragItemMeta | null>(null);
  const [pointer, setPointer] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [dropTarget, setDropTarget] = useState<DropTargetState | null>(null);

  const pendingRef = useRef<PendingDrag | null>(null);
  const draggingRef = useRef<DragItemMeta | null>(null);
  const dropTargetRef = useRef<DropTargetState | null>(null);
  const itemsRef = useRef<DragItemMeta[]>(items);
  itemsRef.current = items;

  const computeDropTarget = useCallback(
    (clientX: number, clientY: number, draggedId: string): DropTargetState | null => {
      const elem = document.elementFromPoint(clientX, clientY) as HTMLElement | null;
      if (!elem) return null;

      const rowEl = elem.closest(`[${itemAttr}]`) as HTMLElement | null;
      if (rowEl) {
        const targetId = rowEl.getAttribute(itemAttr);
        const targetCat = rowEl.getAttribute(categoryAttr);
        if (targetId && targetId !== draggedId) {
          const rect = rowEl.getBoundingClientRect();
          const pos = clientY < rect.top + rect.height / 2 ? "before" : "after";
          return {
            targetId,
            targetCategoryId: targetCat || null,
            position: pos,
          };
        }
      }

      if (dropContainerAttr) {
        const catEl = elem.closest(`[${dropContainerAttr}]`) as HTMLElement | null;
        if (catEl) {
          const targetCat = catEl.getAttribute(dropContainerAttr);
          return {
            targetId: null,
            targetCategoryId: targetCat || null,
            position: "into",
          };
        }
      }

      return null;
    },
    [itemAttr, categoryAttr, dropContainerAttr]
  );

  const autoScrollNearestContainer = useCallback((clientX: number, clientY: number) => {
    const elem = document.elementFromPoint(clientX, clientY) as HTMLElement | null;
    const scroller = (elem?.closest(".simple-pane-scroll") ??
      elem?.closest(".virtual-table-body") ??
      elem?.closest(".virtual-viewport") ??
      elem?.closest(".content-layer") ??
      elem?.closest(".app-main") ??
      document.querySelector(".content-layer") ??
      document.querySelector(".app-main")) as HTMLElement | null;
    if (!scroller) return;

    const rect = scroller.getBoundingClientRect();
    if (clientY < rect.top + EDGE_SCROLL_ZONE_PX) {
      scroller.scrollTop -= EDGE_SCROLL_STEP_PX;
    } else if (clientY > rect.bottom - EDGE_SCROLL_ZONE_PX) {
      scroller.scrollTop += EDGE_SCROLL_STEP_PX;
    }
  }, []);

  const clearDragState = useCallback(() => {
    pendingRef.current = null;
    draggingRef.current = null;
    dropTargetRef.current = null;
    setPending(null);
    setDragging(null);
    setDropTarget(null);
  }, []);

  useEffect(() => {
    if (!pending && !dragging) return;

    const onPointerMove = (e: PointerEvent) => {
      if (!draggingRef.current && pendingRef.current) {
        const dx = e.clientX - pendingRef.current.startX;
        const dy = e.clientY - pendingRef.current.startY;
        if (Math.hypot(dx, dy) < DRAG_THRESHOLD_PX) {
          return;
        }
        draggingRef.current = pendingRef.current.item;
        setDragging(pendingRef.current.item);
      }

      if (draggingRef.current) {
        setPointer({ x: e.clientX, y: e.clientY });
        autoScrollNearestContainer(e.clientX, e.clientY);
        const nextDrop = computeDropTarget(e.clientX, e.clientY, draggingRef.current.id);
        dropTargetRef.current = nextDrop;
        setDropTarget(nextDrop);
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        clearDragState();
      }
    };

    const onPointerUp = () => {
      const activeDrag = draggingRef.current;
      const activeDrop = dropTargetRef.current;
      clearDragState();

      if (!activeDrag || !activeDrop) return;

      const list = itemsRef.current.filter((i) => i.id !== activeDrag.id);
      const scoped = activeDrop.targetCategoryId
        ? list.filter((i) => i.categoryId === activeDrop.targetCategoryId)
        : list;

      if (activeDrop.position === "into" || !activeDrop.targetId) {
        const last = scoped.length > 0 ? scoped[scoped.length - 1] : null;
        onReorder(activeDrag.id, activeDrop.targetCategoryId, last ? last.sortRank : null, null);
        return;
      }

      const targetIndex = scoped.findIndex((i) => i.id === activeDrop.targetId);
      if (targetIndex === -1) return;

      if (activeDrop.position === "before") {
        const prev = targetIndex > 0 ? scoped[targetIndex - 1] : null;
        const next = scoped[targetIndex];
        onReorder(activeDrag.id, activeDrop.targetCategoryId, prev ? prev.sortRank : null, next.sortRank);
      } else {
        const prev = scoped[targetIndex];
        const next = targetIndex + 1 < scoped.length ? scoped[targetIndex + 1] : null;
        onReorder(activeDrag.id, activeDrop.targetCategoryId, prev.sortRank, next ? next.sortRank : null);
      }
    };

    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerUp);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerUp);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [pending, dragging, computeDropTarget, autoScrollNearestContainer, clearDragState, onReorder]);

  const startDrag = useCallback((item: DragItemMeta, e: React.PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const nextPending = { item, startX: e.clientX, startY: e.clientY };
    pendingRef.current = nextPending;
    setPending(nextPending);
    setPointer({ x: e.clientX, y: e.clientY });
  }, []);

  const handleKeyboardReorder = useCallback(
    (item: DragItemMeta, direction: "up" | "down", sameCategoryOnly = true) => {
      const pool =
        sameCategoryOnly && item.categoryId
          ? itemsRef.current.filter((i) => i.categoryId === item.categoryId)
          : itemsRef.current;
      const idx = pool.findIndex((i) => i.id === item.id);
      if (idx === -1) return;

      if (direction === "up" && idx > 0) {
        const prev = idx - 2 >= 0 ? pool[idx - 2] : null;
        const next = pool[idx - 1];
        onReorder(item.id, item.categoryId, prev ? prev.sortRank : null, next.sortRank);
      } else if (direction === "down" && idx + 1 < pool.length) {
        const prev = pool[idx + 1];
        const next = idx + 2 < pool.length ? pool[idx + 2] : null;
        onReorder(item.id, item.categoryId, prev.sortRank, next ? next.sortRank : null);
      }
    },
    [onReorder]
  );

  const applyPreviewOrder = useCallback(
    <T extends { id: string }>(sourceList: T[]): T[] => {
      if (!dragging || !dropTarget || !dropTarget.targetId) return sourceList;
      const dragIdx = sourceList.findIndex((x) => x.id === dragging.id);
      const targetIdx = sourceList.findIndex((x) => x.id === dropTarget.targetId);
      if (dragIdx === -1 || targetIdx === -1 || dragIdx === targetIdx) return sourceList;

      const copy = [...sourceList];
      const [moved] = copy.splice(dragIdx, 1);
      const adjustedTarget = copy.findIndex((x) => x.id === dropTarget.targetId);
      if (adjustedTarget === -1) return sourceList;
      const insertAt = dropTarget.position === "before" ? adjustedTarget : adjustedTarget + 1;
      copy.splice(insertAt, 0, moved);
      return copy;
    },
    [dragging, dropTarget]
  );

  return {
    dragging,
    pointer,
    dropTarget,
    startDrag,
    handleKeyboardReorder,
    applyPreviewOrder,
  };
}
