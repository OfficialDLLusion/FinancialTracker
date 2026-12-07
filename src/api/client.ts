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
import { DomainError } from "../bindings";
import { STRINGS } from "../strings";

export type CommandResult<T, E> =
  | { status: "ok"; data: T }
  | { status: "error"; error: E };

export interface CalendarDateValue {
  year: number;
  month: number;
  day: number;
}

export const MONTH_NAMES_FULL = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
] as const;

export const MONTH_NAMES_SHORT = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
] as const;

/** European ISO 8601 week starting Monday */
export const WEEKDAY_EU = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] as const;

export interface CategoryColorOption {
  readonly token: string;
  readonly hex: string;
  readonly cssBackground?: string;
  readonly label: string;
}

export const CATEGORY_COLOR_OPTIONS: readonly CategoryColorOption[] = [
  { token: "emerald", hex: "#16C772", label: "Emerald" },
  { token: "mint", hex: "#34D399", label: "Fresh Mint" },
  { token: "lime", hex: "#84CC16", label: "Lime" },
  { token: "forest", hex: "#15803D", label: "Forest Green" },
  { token: "teal", hex: "#2DD4BF", label: "Teal" },
  { token: "cyan", hex: "#06B6D4", label: "Cyan" },
  { token: "sky", hex: "#38BDF8", label: "Sky Blue" },
  { token: "ocean", hex: "#0284C7", label: "Ocean Blue" },
  { token: "royal", hex: "#3B82F6", label: "Royal Blue" },
  { token: "blurple", hex: "#5865F2", label: "Discord Blurple" },
  { token: "indigo", hex: "#6366F1", label: "Indigo" },
  { token: "violet", hex: "#A78BFA", label: "Soft Violet" },
  { token: "purple", hex: "#9333EA", label: "Deep Purple" },
  { token: "orchid", hex: "#C084FC", label: "Orchid" },
  { token: "fuchsia", hex: "#D946EF", label: "Neon Fuchsia" },
  { token: "pink", hex: "#F472B6", label: "Rose Pink" },
  { token: "sakura", hex: "#FB7185", label: "Sakura" },
  { token: "crimson", hex: "#E11D48", label: "Crimson" },
  { token: "coral", hex: "#F87171", label: "Soft Coral" },
  { token: "scarlet", hex: "#EF4444", label: "Scarlet Red" },
  { token: "tangerine", hex: "#F97316", label: "Tangerine" },
  { token: "peach", hex: "#FB923C", label: "Warm Peach" },
  { token: "amber", hex: "#FBBF24", label: "Warm Amber" },
  { token: "gold", hex: "#EAB308", label: "Solar Gold" },
  { token: "bronze", hex: "#B45309", label: "Bronze" },
  { token: "taupe", hex: "#A8A29E", label: "Warm Stone" },
  { token: "slate", hex: "#94A3B8", label: "Cool Slate" },
  { token: "ice", hex: "#CBD5E1", label: "Frost Silver" },
  {
    token: "grad_sunset",
    hex: "#FF7B54",
    cssBackground: "linear-gradient(135deg, #FF7B54 0%, #EC4899 100%)",
    label: "Sunset Gradient",
  },
  {
    token: "grad_cyber",
    hex: "#06B6D4",
    cssBackground: "linear-gradient(135deg, #06B6D4 0%, #8B5CF6 100%)",
    label: "Cyber Gradient",
  },
  {
    token: "grad_aurora",
    hex: "#10B981",
    cssBackground: "linear-gradient(135deg, #10B981 0%, #0EA5E9 100%)",
    label: "Aurora Gradient",
  },
  {
    token: "grad_berry",
    hex: "#EC4899",
    cssBackground: "linear-gradient(135deg, #EC4899 0%, #6366F1 100%)",
    label: "Berry Gradient",
  },
] as const;

const SEMANTIC_COLOR_MAP: Record<string, string> = {
  emerald: "#16C772",
  green: "#16C772",
  mint: "#34D399",
  lime: "#84CC16",
  forest: "#15803D",
  sky: "#38BDF8",
  blue: "#38BDF8",
  ocean: "#0284C7",
  royal: "#3B82F6",
  blurple: "#5865F2",
  amber: "#FBBF24",
  yellow: "#FBBF24",
  gold: "#EAB308",
  tangerine: "#F97316",
  peach: "#FB923C",
  bronze: "#B45309",
  coral: "#F87171",
  red: "#F87171",
  scarlet: "#EF4444",
  crimson: "#E11D48",
  sakura: "#FB7185",
  violet: "#A78BFA",
  purple: "#9333EA",
  indigo: "#6366F1",
  orchid: "#C084FC",
  fuchsia: "#D946EF",
  teal: "#2DD4BF",
  cyan: "#06B6D4",
  pink: "#F472B6",
  rose: "#F472B6",
  taupe: "#A8A29E",
  ice: "#CBD5E1",
  slate: "#94A3B8",
  gray: "#94A3B8",
  grey: "#94A3B8",
  grad_sunset: "linear-gradient(135deg, #FF7B54 0%, #EC4899 100%)",
  grad_cyber: "linear-gradient(135deg, #06B6D4 0%, #8B5CF6 100%)",
  grad_aurora: "linear-gradient(135deg, #10B981 0%, #0EA5E9 100%)",
  grad_berry: "linear-gradient(135deg, #EC4899 0%, #6366F1 100%)",
};

export function resolveCategoryColor(token: string): string {
  const trimmed = (token ?? "").trim();
  if (!trimmed) {
    return "#38BDF8";
  }
  if (/^#[0-9a-fA-F]{3,8}$/.test(trimmed)) {
    return trimmed;
  }
  const mapped = SEMANTIC_COLOR_MAP[trimmed.toLowerCase()];
  return mapped ?? "#38BDF8";
}

export function resolveCategoryHexFallback(token: string): string {
  const trimmed = (token ?? "").trim();
  if (/^#[0-9a-fA-F]{6}$/.test(trimmed)) {
    return trimmed;
  }
  if (/^#[0-9a-fA-F]{3}$/.test(trimmed)) {
    const r = trimmed[1];
    const g = trimmed[2];
    const b = trimmed[3];
    return `#${r}${r}${g}${g}${b}${b}`;
  }
  const opt = CATEGORY_COLOR_OPTIONS.find(
    (o) => o.token.toLowerCase() === trimmed.toLowerCase() || o.hex.toLowerCase() === trimmed.toLowerCase()
  );
  return opt ? opt.hex : "#38BDF8";
}

export function formatDomainError(err: unknown): string {
  if (typeof err === "string") {
    return sanitizeDashFree(mapSimpleVariant(err));
  }
  if (err && typeof err === "object") {
    const obj = err as Record<string, unknown>;
    if ("InvalidPin" in obj) return STRINGS.wrongPinError;
    if ("VaultLocked" in obj) return "The vault is currently locked.";
    if ("VaultAlreadyInitialized" in obj) return "A local vault already exists on this device.";
    if ("VaultNotInitialized" in obj) return "No local vault has been initialized yet.";
    if ("InvalidPaydayDay" in obj) return "Payday must be a day between 1 and 31.";
    if ("InvalidAmount" in obj) return "Enter a valid positive amount with up to 2 decimal places (e.g. 19,99).";
    if ("InvalidTitle" in obj) return "Enter a valid non empty title.";
    if ("InvalidDate" in obj) return "Enter a valid calendar date.";
    if ("InvalidCurrency" in obj) return "Enter a valid currency code with up to 8 letters.";
    if ("CycleOutOfRange" in obj) return "This billing cycle is outside the supported range.";
    if ("TooManyAttempts" in obj) return STRINGS.tooManyAttemptsError;
    if ("InvalidIban" in obj) return sanitizeDashFree(`Invalid IBAN: ${String(obj.InvalidIban)}`);
    if ("EntityNotFound" in obj) return sanitizeDashFree(`Item not found: ${String(obj.EntityNotFound)}`);
    if ("CategoryInUse" in obj) return sanitizeDashFree(`Category is still in use: ${String(obj.CategoryInUse)}`);
    if ("StorageFailure" in obj) return sanitizeDashFree(`Local database error: ${String(obj.StorageFailure)}`);
    if ("CryptoFailure" in obj) return sanitizeDashFree(`Vault encryption error: ${String(obj.CryptoFailure)}`);
    if ("ExportFailure" in obj) return sanitizeDashFree(`Export failed: ${String(obj.ExportFailure)}`);
    if ("OsSecurityFailure" in obj) return sanitizeDashFree(`Windows security error: ${String(obj.OsSecurityFailure)}`);
    if ("message" in obj) return sanitizeDashFree(String(obj.message));
  }
  return "An unexpected local operation error occurred.";
}

function mapSimpleVariant(variant: string): string {
  switch (variant) {
    case "InvalidPin":
      return STRINGS.wrongPinError;
    case "VaultLocked":
      return "The vault is currently locked.";
    case "VaultAlreadyInitialized":
      return "A local vault already exists on this device.";
    case "VaultNotInitialized":
      return "No local vault has been initialized yet.";
    case "InvalidPaydayDay":
      return "Payday must be a day between 1 and 31.";
    case "InvalidAmount":
      return "Enter a valid positive amount with up to 2 decimal places (e.g. 19,99).";
    case "InvalidTitle":
      return "Enter a valid non empty title.";
    case "InvalidDate":
      return "Enter a valid calendar date.";
    case "InvalidCurrency":
      return "Enter a valid currency code with up to 8 letters.";
    case "CycleOutOfRange":
      return "This billing cycle is outside the supported range.";
    case "TooManyAttempts":
      return STRINGS.tooManyAttemptsError;
    default:
      return variant;
  }
}

export const FORBIDDEN_DASH_REGEX = /[-\u2010-\u2015\u2212\uFE58\uFE63\uFF0D]/g;
export const FORBIDDEN_DASH_TEST_REGEX = /[-\u2010-\u2015\u2212\uFE58\uFE63\uFF0D]/;

export function sanitizeLiveTextInput(raw: string): string {
  return raw.replace(FORBIDDEN_DASH_REGEX, " ");
}

export function sanitizeDashFree(text: string): string {
  return text.replace(FORBIDDEN_DASH_REGEX, " ").replace(/\s{2,}/g, " ").trim();
}

export async function unwrapCommand<T>(
  promise: Promise<CommandResult<T, DomainError>>
): Promise<T> {
  const res = await promise;
  if (res.status === "ok") {
    return res.data;
  }
  throw new Error(formatDomainError(res.error));
}

export interface CurrencyOption {
  readonly code: string;
  readonly unit: string;
  readonly name: string;
}

export const PREDEFINED_CURRENCIES: readonly CurrencyOption[] = [
  { code: "EUR", unit: "€", name: "Euro" },
  { code: "USD", unit: "$", name: "US Dollar" },
  { code: "CHF", unit: "CHF", name: "Swiss Franc" },
  { code: "GBP", unit: "£", name: "British Pound" },
  { code: "PLN", unit: "zł", name: "Polish Zloty" },
  { code: "CZK", unit: "Kč", name: "Czech Koruna" },
  { code: "SEK", unit: "kr", name: "Swedish Krona" },
  { code: "NOK", unit: "kr", name: "Norwegian Krone" },
  { code: "DKK", unit: "kr", name: "Danish Krone" },
  { code: "HUF", unit: "Ft", name: "Hungarian Forint" },
  { code: "RON", unit: "lei", name: "Romanian Leu" },
  { code: "TRY", unit: "₺", name: "Turkish Lira" },
  { code: "CAD", unit: "CA$", name: "Canadian Dollar" },
  { code: "AUD", unit: "A$", name: "Australian Dollar" },
  { code: "JPY", unit: "¥", name: "Japanese Yen" },
  { code: "INR", unit: "₹", name: "Indian Rupee" },
  { code: "BRL", unit: "R$", name: "Brazilian Real" },
] as const;

export function resolveCurrencyOption(currency: string): CurrencyOption {
  const clean = sanitizeDashFree(currency ?? "").trim();
  if (!clean || clean === "€") {
    return PREDEFINED_CURRENCIES[0];
  }
  const upper = clean.toUpperCase();
  const byCode = PREDEFINED_CURRENCIES.find((c) => c.code === upper);
  if (byCode) return byCode;
  const byUnit = PREDEFINED_CURRENCIES.find((c) => c.unit === clean);
  if (byUnit) return byUnit;
  return { code: upper, unit: upper, name: upper };
}

export function resolveCurrencyUnit(currency: string): string {
  return resolveCurrencyOption(currency).unit;
}

export function formatLabelWithCurrency(baseLabel: string, currency: string): string {
  return `${baseLabel} (${resolveCurrencyUnit(currency)})`;
}

/**
 * Strips forbidden dash characters while allowing EU comma decimals (`42,50` / `1.250,50`) and dot decimals.
 */
export function sanitizeCurrencyInput(raw: string): string {
  return raw.replace(/[-\u2010-\u2015\u2212\uFE58\uFE63\uFF0D\s€$£¥₺₹]/g, "").replace(/[^0-9.,]/g, "");
}

export function blockMinusKeyDown(e: React.KeyboardEvent<HTMLInputElement>): void {
  if (e.key.length === 1 && FORBIDDEN_DASH_TEST_REGEX.test(e.key)) {
    e.preventDefault();
  }
}

export function centsToEuInput(cents: number): string {
  const abs = Math.abs(Math.trunc(cents));
  const whole = Math.floor(abs / 100);
  const frac = String(abs % 100).padStart(2, "0");
  return `${whole},${frac}`;
}

/**
 * Parses EU (`1.250,50` / `19,99`) or dot (`1250.50`) strings into integer cents (allows `0,00` for salary/initial).
 */
export function parseDecimalToCentsClient(raw: string, allowZero = false): number | null {
  const compact = raw.trim().replace(/[\s€$£¥₺₹]/g, "");
  if (!compact || /[-\u2010-\u2015\u2212\uFE58\uFE63\uFF0D+]/.test(compact)) return null;

  let normalized = compact;
  const lastDot = compact.lastIndexOf(".");
  const lastComma = compact.lastIndexOf(",");

  if (lastDot !== -1 && lastComma !== -1) {
    // Nur echte Tausendergruppen, damit ein Tippfehler keinen anderen Betrag ergibt.
    const whole = compact.slice(0, Math.max(lastDot, lastComma));
    if (!/^\d{1,3}(?:\.\d{3})+$|^\d{1,3}(?:,\d{3})+$/.test(whole)) return null;
    if (lastComma > lastDot) {
      normalized = compact.replace(/\./g, "").replace(",", ".");
    } else {
      normalized = compact.replace(/,/g, "");
    }
  } else if (lastComma !== -1) {
    const parts = compact.split(",");
    if (parts.length !== 2 || parts[1].length > 2) return null;
    normalized = `${parts[0]}.${parts[1]}`;
  }

  if (!/^\d+(\.\d{1,2})?$/.test(normalized)) {
    return null;
  }

  const [wholePart, fracPart = ""] = normalized.split(".");
  const whole = Number.parseInt(wholePart, 10);
  const frac = Number.parseInt(fracPart.padEnd(2, "0"), 10);
  if (!Number.isSafeInteger(whole) || !Number.isSafeInteger(frac)) {
    return null;
  }
  const total = whole * 100 + frac;
  if (total > MAX_SAFE_AMOUNT_CENTS) return null;
  if (!allowZero && total <= 0) return null;
  return total >= 0 ? total : null;
}

function addThousandDots(digits: string): string {
  let out = "";
  let count = 0;
  for (let i = digits.length - 1; i >= 0; i -= 1) {
    if (count > 0 && count % 3 === 0) {
      out = `.${out}`;
    }
    out = digits[i] + out;
    count += 1;
  }
  return out;
}

/**
 * Formats integer cents in EU format (`1.250,00 €`). Amounts never get parentheses or
 * a minus sign; outflows and overdrawn balances are shown by color and label instead.
 * `_forceOutflow` is kept so existing call sites stay source compatible.
 */
export function formatCentsClient(cents: number, currency: string, _forceOutflow = false): string {
  const abs = Math.abs(Math.trunc(cents));
  const whole = addThousandDots(String(Math.floor(abs / 100)));
  const frac = String(abs % 100).padStart(2, "0");
  const option = resolveCurrencyOption(currency);
  const unit = option.unit;
  // Der Yen kennt keine Nachkommastellen.
  if (option.code === "JPY" && frac === "00") return `${whole} ${unit}`;
  return `${whole},${frac} ${unit}`;
}

export function formatBillingDayBadge(day: number): string {
  return `${STRINGS.billingDayPrefix} ${String(day).padStart(2, "0")}`;
}

export function daysInMonth(year: number, month1Based: number): number {
  return new Date(year, month1Based, 0).getDate();
}

export function mondayBasedWeekday(year: number, month1Based: number, day: number): number {
  const jsDay = new Date(year, month1Based - 1, day).getDay();
  return (jsDay + 6) % 7;
}

function makeValidatedCalendarDate(
  year: number,
  month: number,
  day: number
): CalendarDateValue | null {
  if (!Number.isInteger(year) || year < 1900 || year > 9999) return null;
  if (!Number.isInteger(month) || month < 1 || month > 12) return null;
  const maxDay = daysInMonth(year, month);
  if (!Number.isInteger(day) || day < 1 || day > maxDay) return null;
  return { year, month, day };
}

/** Strips a leading "+ " from localized button labels when a `<PlusIcon />` is already rendered. */
export function stripLeadingPlus(label: string): string {
  return label.replace(/^\s*\+\s*/, "").trim();
}

const LOCALIZED_MONTH_ALIASES: Record<string, number> = {
  januar: 1,
  jänner: 1,
  februar: 2,
  mär: 3,
  märz: 3,
  maerz: 3,
  mai: 5,
  juni: 6,
  juli: 7,
  okt: 10,
  oktober: 10,
  dez: 12,
  dezember: 12,
};

function lookupMonthName(rawToken: string): number | null {
  const clean = rawToken.replace(/\./g, "").trim().toLowerCase();
  if (!clean) return null;
  if (LOCALIZED_MONTH_ALIASES[clean]) return LOCALIZED_MONTH_ALIASES[clean];
  for (let i = 0; i < 12; i += 1) {
    if (
      MONTH_NAMES_SHORT[i].toLowerCase() === clean ||
      MONTH_NAMES_FULL[i].toLowerCase() === clean
    ) {
      return i + 1;
    }
  }
  // Monatsnamen der eingestellten Sprache, auch in gebeugter Form ("14 listopada").
  try {
    const lang = document.documentElement.lang || "en";
    const formats: Intl.DateTimeFormatOptions[] = [
      { month: "long" },
      { month: "short" },
      { day: "numeric", month: "long" },
      { day: "numeric", month: "short" },
    ];
    for (const options of formats) {
      const fmt = new Intl.DateTimeFormat(lang, options);
      for (let m = 0; m < 12; m += 1) {
        const name = fmt
          .formatToParts(new Date(2026, m, 15))
          .find((p) => p.type === "month")?.value;
        if (name && name.replace(/\./g, "").trim().toLowerCase() === clean) return m + 1;
      }
    }
  } catch {
    // unbekannte Sprache: nur die Namen oben gelten
  }
  return null;
}

export function todayCalendarDate(): CalendarDateValue {
  const now = new Date();
  return {
    year: now.getFullYear(),
    month: now.getMonth() + 1,
    day: now.getDate(),
  };
}

export function stepCalendarDate(date: CalendarDateValue, deltaDays: number): CalendarDateValue {
  const utc = new Date(Date.UTC(date.year, date.month - 1, date.day + Math.trunc(deltaDays)));
  return {
    year: utc.getUTCFullYear(),
    month: utc.getUTCMonth() + 1,
    day: utc.getUTCDate(),
  };
}

export function yesterdayCalendarDate(): CalendarDateValue {
  return stepCalendarDate(todayCalendarDate(), -1);
}

export function calendarDatesEqual(a: CalendarDateValue, b: CalendarDateValue): boolean {
  return a.year === b.year && a.month === b.month && a.day === b.day;
}

export function formatCalendarDateHuman(date: CalendarDateValue): string {
  const safeMonth = Math.min(12, Math.max(1, Math.trunc(date.month)));
  return `${MONTH_NAMES_SHORT[safeMonth - 1]} ${Math.trunc(date.day)}, ${Math.trunc(date.year)}`;
}

export function formatCalendarDateSlash(date: CalendarDateValue): string {
  const y = String(Math.trunc(date.year)).padStart(4, "0");
  const m = String(Math.trunc(date.month)).padStart(2, "0");
  const d = String(Math.trunc(date.day)).padStart(2, "0");
  return `${y}/${m}/${d}`;
}

export function parseSmartDateInput(
  raw: string,
  referenceYear?: number
): CalendarDateValue | null {
  const fallbackYear =
    referenceYear !== undefined && Number.isInteger(referenceYear)
      ? referenceYear
      : new Date().getFullYear();

  const normalized = raw
    .replace(FORBIDDEN_DASH_REGEX, "/")
    .replace(/\s{2,}/g, " ")
    .trim();
  if (!normalized) return null;

  // 1. Short day/month: "14/11" or "14.11"
  const shortNumeric = /^(\d{1,2})[./](\d{1,2})$/.exec(normalized);
  if (shortNumeric) {
    const day = Number.parseInt(shortNumeric[1], 10);
    const month = Number.parseInt(shortNumeric[2], 10);
    return makeValidatedCalendarDate(fallbackYear, month, day);
  }

  // 2. Year first numeric: "2026/11/14" or "2026.11.14" or "2026 11 14"
  const yearFirst = /^(\d{4})[./\s](\d{1,2})[./\s](\d{1,2})$/.exec(normalized);
  if (yearFirst) {
    const year = Number.parseInt(yearFirst[1], 10);
    const month = Number.parseInt(yearFirst[2], 10);
    const day = Number.parseInt(yearFirst[3], 10);
    return makeValidatedCalendarDate(year, month, day);
  }

  // 3. Day first numeric: "14/11/2026" or "14.11.2026"
  const dayFirst = /^(\d{1,2})[./](\d{1,2})[./](\d{4})$/.exec(normalized);
  if (dayFirst) {
    const day = Number.parseInt(dayFirst[1], 10);
    const month = Number.parseInt(dayFirst[2], 10);
    const year = Number.parseInt(dayFirst[3], 10);
    return makeValidatedCalendarDate(year, month, day);
  }

  // 4. Month name first: "Nov 14, 2026", "November 14, 2026", "Nov 14"
  const monthNameFirst = /^([\p{L}\p{M}]+)\.?\s+(\d{1,2})(?:[,\s]+(\d{4}))?$/u.exec(normalized);
  if (monthNameFirst) {
    const month = lookupMonthName(monthNameFirst[1]);
    if (month !== null) {
      const day = Number.parseInt(monthNameFirst[2], 10);
      const year = monthNameFirst[3] ? Number.parseInt(monthNameFirst[3], 10) : fallbackYear;
      return makeValidatedCalendarDate(year, month, day);
    }
  }

  // 5. Day first with month name: "14 Nov 2026", "14. Dez. 2026", "14 Nov"
  const dayMonthName = /^(\d{1,2})\.?\s+([\p{L}\p{M}]+)\.?(?:[,\s]+(\d{4}))?$/u.exec(normalized);
  if (dayMonthName) {
    const month = lookupMonthName(dayMonthName[2]);
    if (month !== null) {
      const day = Number.parseInt(dayMonthName[1], 10);
      const year = dayMonthName[3] ? Number.parseInt(dayMonthName[3], 10) : fallbackYear;
      return makeValidatedCalendarDate(year, month, day);
    }
  }

  return null;
}

export function buildEuDate(day: number, month: number, year: number): string {
  const d = String(day).padStart(2, "0");
  const m = String(month).padStart(2, "0");
  const y = String(year).padStart(4, "0");
  return `${d}.${m}.${y}`;
}

export function todayEuDate(): string {
  const today = todayCalendarDate();
  return buildEuDate(today.day, today.month, today.year);
}

export function parseEuDateParts(
  raw: string
): { day: number; month: number; year: number } | null {
  const parsed = parseSmartDateInput(raw);
  if (!parsed) return null;
  return { day: parsed.day, month: parsed.month, year: parsed.year };
}

/** Normalizes a typed date to `dd.mm.yyyy`; returns `null` for unreadable input instead of silently using today. */
export function normalizeToEuDateString(raw: string): string | null {
  const parts = parseEuDateParts(raw);
  if (!parts) return null;
  return buildEuDate(parts.day, parts.month, parts.year);
}

/** Minimum backup password length (mirrors `MIN_BACKUP_PASSWORD_LEN` in the backend). */
export const MIN_BACKUP_PASSWORD_LEN = 10;

/** Minimum length of a new PIN (mirrors `MIN_PIN_LEN` in the backend). */
export const MIN_PIN_LEN = 6;

/** Largest accepted amount (mirrors `MAX_SAFE_AMOUNT_CENTS` in the backend). */
export const MAX_SAFE_AMOUNT_CENTS = 1_000_000_000_000;

/**
 * Detects whether a configured payday above 28 clamped to an earlier day in the cycle start month.
 */
export function detectClampedPayday(
  paydayDay: number,
  startDate: CalendarDateValue | string
): number | null {
  if (paydayDay <= 28) return null;
  const parsed: CalendarDateValue | null =
    typeof startDate === "string" ? parseSmartDateInput(startDate) : startDate;
  if (!parsed) return null;
  if (parsed.day < paydayDay) {
    return parsed.day;
  }
  return null;
}
