// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { sanitizeDashFree } from "../api/client";
import { CheckIcon, ChevronDownIcon, GlobeIcon } from "../components/Icons";
import { applyActiveStrings, EN_STRINGS, UiStrings } from "../strings";
import { BUILTIN_LANGUAGES, BUILTIN_TRANSLATIONS, LanguageMeta } from "./locales";

export const STORAGE_LOCALE_KEY = "fit_locale";
export const STORAGE_CUSTOM_LOCALES_KEY = "fit_custom_locales_v1";

const MAX_PACK_JSON_LENGTH = 1_000_000;
const MAX_PACK_TEXT_LENGTH = 2_000;
const VALID_PACK_CODE = /^[A-Za-z][A-Za-z0-9_-]{0,31}$/;

/** Entfernt Steuerzeichen und Richtungs-Overrides, die Texte anders anzeigen als sie sind. */
function cleanPackText(raw: string): string {
  // eslint-disable-next-line no-control-regex
  const stripped = raw.replace(/[\u0000-\u001F\u007F-\u009F\u202A-\u202E\u2066-\u2069\uFEFF]/g, "");
  return sanitizeDashFree(stripped).slice(0, MAX_PACK_TEXT_LENGTH);
}

function isValidPackCode(code: unknown): code is string {
  return typeof code === "string" && VALID_PACK_CODE.test(code) && !(code in Object.prototype);
}

const RTL_CODES = new Set(["ar", "fa", "he", "ur", "ps", "sd", "yi", "ckb", "ug", "dv"]);

export interface CustomLanguagePack {
  code: string;
  nativeName: string;
  englishName: string;
  rtl?: boolean;
  strings: Partial<UiStrings>;
}

function detectInitialLocale(): string {
  try {
    const stored = window.localStorage.getItem(STORAGE_LOCALE_KEY);
    if (stored && stored.trim()) return stored.trim();
  } catch {
    // ignore storage errors
  }
  const nav = (typeof navigator !== "undefined" ? navigator.language : "de") || "de";
  const lower = nav.toLowerCase();
  if (lower.startsWith("zh-tw") || lower.startsWith("zh-hk")) return "zh-TW";
  if (lower.startsWith("zh")) return "zh-CN";
  const base = lower.split("-")[0];
  const exact = BUILTIN_LANGUAGES.find((l) => l.code.toLowerCase() === lower);
  if (exact) return exact.code;
  const byBase = BUILTIN_LANGUAGES.find((l) => l.code.toLowerCase() === base);
  if (byBase) return byBase.code;
  return "de";
}

function loadCustomPacks(): Record<string, CustomLanguagePack> {
  try {
    const raw = window.localStorage.getItem(STORAGE_CUSTOM_LOCALES_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, CustomLanguagePack>;
    if (!parsed || typeof parsed !== "object") return {};
    // Beschädigte Einträge überspringen, sonst startet die App nicht mehr.
    const valid: Record<string, CustomLanguagePack> = {};
    for (const [key, pack] of Object.entries(parsed)) {
      if (
        isValidPackCode(key) &&
        pack?.code === key &&
        typeof pack.nativeName === "string" &&
        typeof pack.englishName === "string" &&
        pack.strings &&
        Object.values(pack.strings).every((v) => typeof v === "string")
      ) {
        valid[key] = pack;
      }
    }
    return valid;
  } catch {
    return {};
  }
}

function saveCustomPacks(packs: Record<string, CustomLanguagePack>): void {
  try {
    window.localStorage.setItem(STORAGE_CUSTOM_LOCALES_KEY, JSON.stringify(packs));
  } catch {
    // ignore
  }
}

function buildWorldLanguageList(customPacks: Record<string, CustomLanguagePack>): LanguageMeta[] {
  const out: LanguageMeta[] = [];
  const seen = new Set<string>();

  for (const pack of Object.values(customPacks)) {
    const key = pack.code.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push({
        code: pack.code,
        nativeName: pack.nativeName,
        englishName: pack.englishName,
        rtl: pack.rtl ?? RTL_CODES.has(key),
        isCustom: true,
      });
    }
  }

  for (const lang of BUILTIN_LANGUAGES) {
    const key = lang.code.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push(lang);
    }
  }

  return out;
}

export function resolveStringsForLocale(
  locale: string,
  customPacks: Record<string, CustomLanguagePack>
): UiStrings {
  const custom = Object.prototype.hasOwnProperty.call(customPacks, locale) ? customPacks[locale] : undefined;
  const baseCode = locale.split("-")[0];
  const builtinExact = BUILTIN_TRANSLATIONS[locale];
  const builtinBase = BUILTIN_TRANSLATIONS[baseCode];

  return {
    ...EN_STRINGS,
    ...(builtinBase ?? {}),
    ...(builtinExact ?? {}),
    ...(custom?.strings ?? {}),
  };
}

export interface I18nContextValue {
  locale: string;
  isRtl: boolean;
  t: UiStrings;
  languages: LanguageMeta[];
  setLocale: (code: string) => void;
  importLanguagePackJson: (rawJson: string) => LanguageMeta;
  exportLanguagePackJson: (code?: string) => string;
  monthNamesFull: string[];
  monthNamesShort: string[];
  weekdayShortEu: string[];
  /** Localized short date such as "14. Nov. 2026" or "Nov 14, 2026" (dash free). */
  formatDate: (date: CalendarDateLike) => string;
  /** Localized cycle range "Oct 15, 2026 to Nov 14, 2026". */
  formatCycleRange: (start: CalendarDateLike, end: CalendarDateLike) => string;
  /** Localized cycle title (month and year of the cycle end). */
  formatCycleLabel: (end: CalendarDateLike) => string;
}

export interface CalendarDateLike {
  year: number;
  month: number;
  day: number;
}

function buildDateFormatters(locale: string, rangeTo: string) {
  let dateFmt: Intl.DateTimeFormat | null = null;
  let monthYearFmt: Intl.DateTimeFormat | null = null;
  try {
    dateFmt = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" });
    monthYearFmt = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" });
  } catch {
    dateFmt = null;
    monthYearFmt = null;
  }
  const toJs = (d: CalendarDateLike) => new Date(d.year, Math.max(0, d.month - 1), d.day || 1, 12);
  const formatDate = (d: CalendarDateLike): string => {
    if (!d || !Number.isFinite(d.year)) return "";
    if (!dateFmt) return `${d.day}/${d.month}/${d.year}`;
    return sanitizeDashFree(dateFmt.format(toJs(d)));
  };
  const formatCycleRange = (start: CalendarDateLike, end: CalendarDateLike): string =>
    `${formatDate(start)} ${rangeTo} ${formatDate(end)}`;
  const formatCycleLabel = (end: CalendarDateLike): string => {
    if (!end || !Number.isFinite(end.year)) return "";
    if (!monthYearFmt) return `${end.month}/${end.year}`;
    const label = sanitizeDashFree(monthYearFmt.format(toJs(end)));
    return label.charAt(0).toLocaleUpperCase(locale) + label.slice(1);
  };
  return { formatDate, formatCycleRange, formatCycleLabel };
}

const initialCode = typeof window !== "undefined" ? detectInitialLocale() : "de";
const initialCustom = typeof window !== "undefined" ? loadCustomPacks() : {};
const initialDict = resolveStringsForLocale(initialCode, initialCustom);
applyActiveStrings(initialDict);

const I18nContext = createContext<I18nContextValue>({
  locale: initialCode,
  isRtl: false,
  t: initialDict,
  languages: [...BUILTIN_LANGUAGES],
  setLocale: () => {},
  importLanguagePackJson: () => BUILTIN_LANGUAGES[0],
  exportLanguagePackJson: () => "{}",
  monthNamesFull: [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
  ],
  monthNamesShort: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
  weekdayShortEu: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
  ...buildDateFormatters("en", "to"),
});

export const I18nProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [locale, setLocaleState] = useState<string>(initialCode);
  const [customPacks, setCustomPacks] = useState<Record<string, CustomLanguagePack>>(initialCustom);

  const languages = useMemo(() => buildWorldLanguageList(customPacks), [customPacks]);

  const activeMeta = useMemo(
    () =>
      languages.find((l) => l.code.toLowerCase() === locale.toLowerCase()) ?? {
        code: locale,
        nativeName: locale,
        englishName: locale,
        rtl: RTL_CODES.has(locale.split("-")[0].toLowerCase()),
      },
    [languages, locale]
  );

  const isRtl = Boolean(activeMeta.rtl);

  const t = useMemo(() => {
    const resolved = resolveStringsForLocale(locale, customPacks);
    applyActiveStrings(resolved);
    return resolved;
  }, [locale, customPacks]);

  useEffect(() => {
    applyActiveStrings(t);
    document.documentElement.lang = locale;
    document.documentElement.dir = isRtl ? "rtl" : "ltr";
  }, [locale, isRtl, t]);

  useEffect(() => {
    const onReset = () => {
      setCustomPacks({});
      setLocaleState(detectInitialLocale());
    };
    window.addEventListener("fit://local-storage-reset", onReset);
    return () => window.removeEventListener("fit://local-storage-reset", onReset);
  }, []);

  const setLocale = useCallback((nextCode: string) => {
    const clean = nextCode.trim() || "de";
    setLocaleState(clean);
    try {
      window.localStorage.setItem(STORAGE_LOCALE_KEY, clean);
    } catch {
      // ignore
    }
  }, []);

  const importLanguagePackJson = useCallback(
    (rawJson: string): LanguageMeta => {
      if (rawJson.length > MAX_PACK_JSON_LENGTH) {
        throw new Error("The language file is too large.");
      }
      const parsed = JSON.parse(rawJson) as Record<string, unknown>;
      if (!parsed || typeof parsed !== "object") {
        throw new Error("Invalid language JSON file.");
      }

      let code = typeof parsed.code === "string" ? parsed.code.trim() : "";
      let nativeName = typeof parsed.nativeName === "string" ? parsed.nativeName.trim() : "";
      let englishName = typeof parsed.englishName === "string" ? parsed.englishName.trim() : "";
      const rtl = typeof parsed.rtl === "boolean" ? parsed.rtl : undefined;

      const rawStrings =
        parsed.strings && typeof parsed.strings === "object"
          ? (parsed.strings as Record<string, unknown>)
          : parsed;

      const cleanStrings: Partial<UiStrings> = {};
      for (const key of Object.keys(EN_STRINGS) as Array<keyof UiStrings>) {
        const val = rawStrings[key];
        if (typeof val === "string" && val.trim()) {
          cleanStrings[key] = cleanPackText(val);
        }
      }

      if (Object.keys(cleanStrings).length === 0) {
        throw new Error("No valid translation keys found in JSON.");
      }

      if (!code) code = `custom_${Date.now().toString(36)}`;
      if (!isValidPackCode(code)) {
        throw new Error("Invalid language code.");
      }
      nativeName = cleanPackText(nativeName).slice(0, 60);
      englishName = cleanPackText(englishName).slice(0, 60);
      if (!nativeName) nativeName = code;
      if (!englishName) englishName = nativeName;

      const pack: CustomLanguagePack = {
        code,
        nativeName,
        englishName,
        rtl,
        strings: cleanStrings,
      };

      setCustomPacks((prev) => {
        const next = { ...prev, [code]: pack };
        saveCustomPacks(next);
        return next;
      });
      setLocale(code);

      return {
        code,
        nativeName,
        englishName,
        rtl,
        isCustom: true,
      };
    },
    [setLocale]
  );

  const exportLanguagePackJson = useCallback(
    (targetCode?: string): string => {
      const code = targetCode ?? locale;
      const meta = languages.find((l) => l.code === code) ?? activeMeta;
      const dict = resolveStringsForLocale(code, customPacks);
      return JSON.stringify(
        {
          code: meta.code,
          nativeName: meta.nativeName,
          englishName: meta.englishName,
          rtl: Boolean(meta.rtl),
          strings: dict,
        },
        null,
        2
      );
    },
    [locale, languages, activeMeta, customPacks]
  );

  const { monthNamesFull, monthNamesShort, weekdayShortEu } = useMemo(() => {
    try {
      const fmtFull = new Intl.DateTimeFormat(locale, { month: "long" });
      const fmtShort = new Intl.DateTimeFormat(locale, { month: "short" });
      const fmtDay = new Intl.DateTimeFormat(locale, { weekday: "short" });
      const full = Array.from({ length: 12 }, (_, m) =>
        sanitizeDashFree(fmtFull.format(new Date(2026, m, 15)))
      );
      const short = Array.from({ length: 12 }, (_, m) =>
        sanitizeDashFree(fmtShort.format(new Date(2026, m, 15)))
      );
      // 2026-01-05 is a Monday
      const days = Array.from({ length: 7 }, (_, d) =>
        sanitizeDashFree(fmtDay.format(new Date(2026, 0, 5 + d))).slice(0, 3)
      );
      return { monthNamesFull: full, monthNamesShort: short, weekdayShortEu: days };
    } catch {
      return {
        monthNamesFull: [
          "January", "February", "March", "April", "May", "June",
          "July", "August", "September", "October", "November", "December",
        ],
        monthNamesShort: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
        weekdayShortEu: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
      };
    }
  }, [locale]);

  const dateFormatters = useMemo(() => buildDateFormatters(locale, t.rangeTo), [locale, t.rangeTo]);

  const value = useMemo<I18nContextValue>(
    () => ({
      ...dateFormatters,
      locale,
      isRtl,
      t,
      languages,
      setLocale,
      importLanguagePackJson,
      exportLanguagePackJson,
      monthNamesFull,
      monthNamesShort,
      weekdayShortEu,
    }),
    [
      dateFormatters,
      locale,
      isRtl,
      t,
      languages,
      setLocale,
      importLanguagePackJson,
      exportLanguagePackJson,
      monthNamesFull,
      monthNamesShort,
      weekdayShortEu,
    ]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}

export interface LanguagePickerProps {
  compact?: boolean;
  /** Schlichter Textlink mit Weltkugel (Sperrbildschirm). */
  plain?: boolean;
  align?: "left" | "right";
}

export const LanguagePicker: React.FC<LanguagePickerProps> = ({
  compact = false,
  plain = false,
  align = "right",
}) => {
  const { locale, languages, setLocale, t } = useI18n();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const wrapRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const selected = useMemo(
    () =>
      languages.find((l) => l.code.toLowerCase() === locale.toLowerCase()) ?? {
        code: locale,
        nativeName: locale.toUpperCase(),
        englishName: locale.toUpperCase(),
      },
    [languages, locale]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return languages;
    return languages.filter(
      (l) =>
        l.nativeName.toLowerCase().includes(q) ||
        l.englishName.toLowerCase().includes(q) ||
        l.code.toLowerCase().includes(q)
    );
  }, [languages, query]);

  useEffect(() => {
    if (!open) return;
    const raf = window.requestAnimationFrame(() => inputRef.current?.focus());
    const onDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={wrapRef} style={{ position: "relative", display: "inline-flex" }}>
      <button
        type="button"
        className={plain ? "lock-link lock-language" : `btn btn-sm ${compact ? "btn-ghost" : ""}`}
        onClick={() => {
          setQuery("");
          setOpen((v) => !v);
        }}
        title={t.languageLabel}
        aria-label={t.languageLabel}
        style={{ gap: 6 }}
      >
        {plain ? (
          <GlobeIcon size={15} />
        ) : (
          <span style={{ fontWeight: 600, fontSize: 11, opacity: 0.8 }}>
            {selected.code.toUpperCase()}
          </span>
        )}
        {!compact && <span>{selected.nativeName}</span>}
        {!plain && <ChevronDownIcon size={11} />}
      </button>

      {open && (
        <div
          className="category-picker-popover language-picker-popover"
          style={{
            width: 248,
            minWidth: 0,
            maxWidth: "calc(100vw - 16px)",
            maxHeight: 330,
            insetInlineStart: align === "right" ? "auto" : 0,
            insetInlineEnd: align === "right" ? 0 : "auto",
            zIndex: 1200,
          }}
          onClick={(e) => e.stopPropagation()}
        >
          <input
            ref={inputRef}
            type="text"
            className="input input-sm category-picker-search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t.searchLanguagePlaceholder}
          />
          <div className="category-picker-list" style={{ maxHeight: 255 }}>
            {filtered.map((lang) => {
              const isSel = lang.code.toLowerCase() === locale.toLowerCase();
              return (
                <button
                  key={lang.code}
                  type="button"
                  className={`category-picker-option ${isSel ? "selected" : ""}`}
                  onClick={() => {
                    setLocale(lang.code);
                    setOpen(false);
                  }}
                >
                  <span style={{ display: "flex", flexDirection: "column", alignItems: "flex-start", minWidth: 0 }}>
                    <span style={{ fontWeight: 600, fontSize: 12.5 }}>
                      {lang.nativeName}
                      {lang.isCustom ? " ★" : ""}
                    </span>
                    <span style={{ fontSize: 10.5, color: "var(--text-muted)" }}>
                      {lang.englishName} · {lang.code}
                    </span>
                  </span>
                  {isSel && <CheckIcon size={12} className="text-emerald" />}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
