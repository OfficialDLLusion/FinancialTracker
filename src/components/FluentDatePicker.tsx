// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  calendarDatesEqual,
  CalendarDateValue,
  daysInMonth,
  FORBIDDEN_DASH_REGEX,
  mondayBasedWeekday,
  MONTH_NAMES_FULL,
  parseSmartDateInput,
  stepCalendarDate,
  todayCalendarDate,
  WEEKDAY_EU,
  yesterdayCalendarDate,
} from "../api/client";
import { useI18n } from "../i18n";
import { STRINGS } from "../strings";
import { CalendarIcon, ChevronLeftIcon, ChevronRightIcon } from "./Icons";

export interface FluentDatePickerProps {
  value?: CalendarDateValue;
  onChange: (next: CalendarDateValue) => void;
  compact?: boolean;
  showQuickChips?: boolean;
  title?: string;
}

export const FluentDatePicker: React.FC<FluentDatePickerProps> = ({
  value,
  onChange,
  compact = false,
  showQuickChips = true,
  title,
}) => {
  const { t, monthNamesFull, weekdayShortEu, formatDate } = useI18n();
  const effectiveTitle = title ?? t.dateFieldTitle;
  const [fallbackDate, setFallbackDate] = useState<CalendarDateValue>(() => todayCalendarDate());
  const selected = value ?? fallbackDate;

  const [focused, setFocused] = useState(false);
  const [draft, setDraft] = useState<string>(() => formatDate(selected));
  const [open, setOpen] = useState(false);
  const [viewYear, setViewYear] = useState<number>(selected.year);
  const [viewMonth, setViewMonth] = useState<number>(selected.month);

  const wrapperRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const today = useMemo(() => todayCalendarDate(), [open, selected.year, selected.month, selected.day]);
  const yesterday = useMemo(() => yesterdayCalendarDate(), [open, selected.year, selected.month, selected.day]);

  useEffect(() => {
    if (!focused) {
      setDraft(formatDate(selected));
    }
  }, [selected.year, selected.month, selected.day, focused, formatDate]);

  useEffect(() => {
    if (!open) return;
    setViewYear(selected.year);
    setViewMonth(selected.month);
  }, [open, selected.year, selected.month]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (wrapperRef.current && !wrapperRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [open]);

  const commitDate = (next: CalendarDateValue) => {
    setFallbackDate(next);
    setDraft(formatDate(next));
    setViewYear(next.year);
    setViewMonth(next.month);
    onChange(next);
  };

  const commitDraft = () => {
    const parsed = parseSmartDateInput(draft, selected.year);
    if (parsed) {
      if (!calendarDatesEqual(parsed, selected)) {
        commitDate(parsed);
      } else {
        setDraft(formatDate(selected));
      }
    } else {
      setDraft(formatDate(selected));
    }
  };

  const handleInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const sanitized = e.target.value.replace(FORBIDDEN_DASH_REGEX, "/");
    setDraft(sanitized);
  };

  const handleInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowUp") {
      e.preventDefault();
      commitDate(stepCalendarDate(selected, 1));
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      commitDate(stepCalendarDate(selected, -1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      commitDraft();
      setOpen(false);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setDraft(formatDate(selected));
      if (open) {
        setOpen(false);
      } else {
        inputRef.current?.blur();
      }
    }
  };

  const shiftMonth = (delta: number) => {
    let nextMonth = viewMonth + delta;
    let nextYear = viewYear;
    if (nextMonth < 1) {
      nextMonth = 12;
      nextYear -= 1;
    } else if (nextMonth > 12) {
      nextMonth = 1;
      nextYear += 1;
    }
    setViewYear(nextYear);
    setViewMonth(nextMonth);
  };

  const firstWeekday = mondayBasedWeekday(viewYear, viewMonth, 1);
  const totalDays = daysInMonth(viewYear, viewMonth);
  const cells: Array<number | null> = [];
  for (let i = 0; i < firstWeekday; i += 1) cells.push(null);
  for (let d = 1; d <= totalDays; d += 1) cells.push(d);

  const isTodaySelected = calendarDatesEqual(selected, today);
  const isYesterdaySelected = calendarDatesEqual(selected, yesterday);

  return (
    <div ref={wrapperRef} className={`fluent-date-control ${compact ? "compact" : ""}`}>
      <div className="date-picker-wrapper">
        <input
          ref={inputRef}
          type="text"
          className={`input ${compact ? "input-sm" : ""} date-picker-input tabular-nums`}
          value={draft}
          onFocus={() => setFocused(true)}
          onBlur={() => {
            setFocused(false);
            commitDraft();
          }}
          onChange={handleInputChange}
          onKeyDown={handleInputKeyDown}
          placeholder={STRINGS.dateInputPlaceholder}
          title={effectiveTitle}
          aria-label={effectiveTitle}
        />
        <button
          type="button"
          className="date-picker-trigger"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => setOpen((v) => !v)}
          title={t.openCalendar}
          aria-label={t.openCalendar}
        >
          <CalendarIcon />
        </button>

        {open && (
          <div className="date-picker-popover" role="dialog" aria-label={t.selectDateDialog}>
            <div className="date-picker-header">
              <button
                type="button"
                className="icon-btn"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => shiftMonth(-1)}
                title={t.previousMonth}
                aria-label={t.previousMonth}
              >
                <ChevronLeftIcon />
              </button>
              <strong className="tabular-nums" style={{ fontSize: 12.5 }}>
                {monthNamesFull[viewMonth - 1] ?? MONTH_NAMES_FULL[viewMonth - 1]} {viewYear}
              </strong>
              <button
                type="button"
                className="icon-btn"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => shiftMonth(1)}
                title={t.nextMonth}
                aria-label={t.nextMonth}
              >
                <ChevronRightIcon />
              </button>
            </div>

            <div className="date-grid">
              {(weekdayShortEu.length === 7 ? weekdayShortEu : WEEKDAY_EU).map((dayLabel, wIdx) => (
                <div key={`${dayLabel}_${wIdx}`} className="date-weekday">
                  {dayLabel}
                </div>
              ))}
              {cells.map((dayNum, idx) => {
                if (dayNum === null) {
                  return <div key={`slot_${idx}`} />;
                }
                const cellDate: CalendarDateValue = {
                  year: viewYear,
                  month: viewMonth,
                  day: dayNum,
                };
                const isSelected = calendarDatesEqual(cellDate, selected);
                const isToday = calendarDatesEqual(cellDate, today);

                return (
                  <button
                    key={dayNum}
                    type="button"
                    className={`date-cell tabular-nums ${isSelected ? "selected" : ""} ${
                      isToday && !isSelected ? "today" : ""
                    }`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => {
                      commitDate(cellDate);
                      setOpen(false);
                    }}
                  >
                    {dayNum}
                  </button>
                );
              })}
            </div>

            <div className="date-picker-footer">
              <button
                type="button"
                className="btn btn-sm btn-ghost"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => {
                  commitDate(todayCalendarDate());
                  setOpen(false);
                }}
              >
                {t.todayChip}
              </button>
              <button
                type="button"
                className="btn btn-sm btn-ghost"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setOpen(false)}
              >
                {t.close}
              </button>
            </div>
          </div>
        )}
      </div>

      {showQuickChips && (
        <div className="fluent-date-chips">
          <button
            type="button"
            className={`fluent-date-chip ${isTodaySelected ? "active" : ""}`}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => commitDate(todayCalendarDate())}
          >
            {t.todayChip}
          </button>
          <button
            type="button"
            className={`fluent-date-chip ${isYesterdaySelected ? "active" : ""}`}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => commitDate(yesterdayCalendarDate())}
          >
            {t.yesterdayChip}
          </button>
          <button
            type="button"
            className="fluent-date-chip stepper"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => commitDate(stepCalendarDate(selected, -1))}
            title={t.previousDay}
            aria-label={t.previousDay}
          >
            &lt;
          </button>
          <button
            type="button"
            className="fluent-date-chip stepper"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => commitDate(stepCalendarDate(selected, 1))}
            title={t.nextDay}
            aria-label={t.nextDay}
          >
            &gt;
          </button>
        </div>
      )}
    </div>
  );
};
