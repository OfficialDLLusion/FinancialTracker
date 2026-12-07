// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { commands } from "../bindings";

export type LayoutMode = "default" | "simple";

/** Aufbau von Sperrfenster und Hauptansicht, siehe styles/designs.css. */
export type DesignId = "studio" | "console" | "glass" | "flow" | "vault";

export interface CustomGradientConfig {
  color1: string;
  color2: string;
  color3: string;
  angle: number;
  accent: string;
  isLight: boolean;
}

export interface ThemeDefinition {
  id: string;
  name: string;
  category: "design" | "solid" | "gradient" | "custom";
  /** Ohne Angabe gilt das Studio-Design in den Farben des Themes. */
  design?: DesignId;
  isLight: boolean;
  previewBackground: string;
  previewAccent: string;
  vars: Record<string, string>;
}

export const STORAGE_THEME_KEY = "fit_theme_id";
export const STORAGE_CUSTOM_THEME_KEY = "fit_custom_theme_v1";
const STORAGE_DESIGN_REV_KEY = "fit_design_rev";
const DESIGN_REV = "2";
const DEFAULT_THEME_ID = "fit_dark";
export const STORAGE_LAYOUT_KEY = "fit_layout_mode";
export const STORAGE_DEFAULT_LAYOUT_KEY = "fit_default_layout_v1";

export const DEFAULT_CUSTOM_GRADIENT: CustomGradientConfig = {
  color1: "#181030",
  color2: "#2c1238",
  color3: "#0f2438",
  angle: 135,
  accent: "#a855f7",
  isLight: false,
};

function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace("#", "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.slice(0, 6);
  const num = Number.parseInt(full, 16);
  if (!Number.isFinite(num)) return `rgba(127, 109, 242, ${alpha})`;
  const r = (num >> 16) & 255;
  const g = (num >> 8) & 255;
  const b = num & 255;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function buildGradientThemeVars(
  c1: string,
  c2: string,
  c3: string,
  angle: number,
  accent: string,
  isLight: boolean
): Record<string, string> {
  const grad = `linear-gradient(${angle}deg, ${c1} 0%, ${c2} 52%, ${c3} 100%)`;
  const heroGrad = isLight
    ? `linear-gradient(${angle}deg, rgba(255,255,255,0.88) 0%, rgba(255,255,255,0.72) 100%)`
    : `linear-gradient(${angle}deg, ${hexToRgba(accent, 0.16)} 0%, rgba(16, 18, 26, 0.78) 65%, rgba(12, 14, 22, 0.88) 100%)`;

  if (isLight) {
    return {
      "--bg-canvas": c1,
      "--bg-canvas-gradient": grad,
      "--bg-nav-gradient": "rgba(255, 255, 255, 0.56)",
      "--bg-hero-gradient": heroGrad,
      "--bg-surface": "rgba(255, 255, 255, 0.72)",
      "--bg-card": "rgba(255, 255, 255, 0.84)",
      "--bg-hover": "rgba(15, 23, 42, 0.06)",
      "--bg-active": "rgba(15, 23, 42, 0.11)",
      "--bg-elevated": "#ffffff",
      "--bg-input": "rgba(255, 255, 255, 0.92)",
      "--border-subtle": "rgba(15, 23, 42, 0.10)",
      "--border-strong": "rgba(15, 23, 42, 0.20)",
      "--border-input-bottom": "rgba(15, 23, 42, 0.24)",
      "--text-primary": "#141824",
      "--text-secondary": "#3e4659",
      "--text-muted": "#667085",
      "--accent": accent,
      "--accent-hover": accent,
      "--accent-soft": hexToRgba(accent, 0.15),
      "--accent-line": hexToRgba(accent, 0.45),
      "--accent-on": "#ffffff",
      "--accent-emerald": "#059669",
      "--accent-emerald-hover": "#10b981",
      "--accent-emerald-soft": "rgba(5, 150, 105, 0.14)",
      "--accent-emerald-line": "rgba(5, 150, 105, 0.36)",
      "--accent-blue": "#0284c7",
      "--accent-blue-soft": "rgba(2, 132, 199, 0.14)",
      "--accent-coral": "#e11d48",
      "--accent-coral-soft": "rgba(225, 29, 72, 0.12)",
      "--accent-amber": "#d97706",
      "--accent-amber-soft": "rgba(217, 119, 6, 0.14)",
    };
  }

  return {
    "--bg-canvas": c1,
    "--bg-canvas-gradient": grad,
    "--bg-nav-gradient": "rgba(8, 9, 15, 0.46)",
    "--bg-hero-gradient": heroGrad,
    "--bg-surface": "rgba(12, 14, 22, 0.62)",
    "--bg-card": "rgba(18, 20, 30, 0.74)",
    "--bg-hover": "rgba(255, 255, 255, 0.07)",
    "--bg-active": "rgba(255, 255, 255, 0.12)",
    "--bg-elevated": "#1b1d2b",
    "--bg-input": "rgba(10, 12, 19, 0.75)",
    "--border-subtle": "rgba(255, 255, 255, 0.09)",
    "--border-strong": "rgba(255, 255, 255, 0.18)",
    "--border-input-bottom": "rgba(255, 255, 255, 0.22)",
    "--text-primary": "#f1f3f9",
    "--text-secondary": "#c3c9d9",
    "--text-muted": "#929ab0",
    "--accent": accent,
    "--accent-hover": accent,
    "--accent-soft": hexToRgba(accent, 0.20),
    "--accent-line": hexToRgba(accent, 0.52),
    "--accent-on": "#ffffff",
    "--accent-emerald": "#34d399",
    "--accent-emerald-hover": "#4ade80",
    "--accent-emerald-soft": "rgba(52, 211, 153, 0.16)",
    "--accent-emerald-line": "rgba(52, 211, 153, 0.42)",
    "--accent-blue": "#38bdf8",
    "--accent-blue-soft": "rgba(56, 189, 248, 0.16)",
    "--accent-coral": "#fb7185",
    "--accent-coral-soft": "rgba(251, 113, 133, 0.16)",
    "--accent-amber": "#fbbf24",
    "--accent-amber-soft": "rgba(251, 191, 36, 0.16)",
  };
}

export const BUILTIN_THEMES: readonly ThemeDefinition[] = [
  {
    id: "fit_dark",
    name: "Studio",
    category: "design",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #1b2027 0%, #0f1114 100%)",
    previewAccent: "#34d399",
    vars: {
      "--bg-canvas": "#15181d",
      "--bg-canvas-gradient": "none",
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-surface": "#1a1e24",
      "--bg-card": "#1a1e24",
      "--bg-hover": "#20252c",
      "--bg-active": "#2a303a",
      "--bg-elevated": "#232830",
      "--bg-input": "#0f1114",
      "--border-subtle": "#282e36",
      "--border-strong": "#3a414c",
      "--border-input-bottom": "#3a414c",
      "--text-primary": "#e7eaee",
      "--text-secondary": "#b4bcc6",
      "--text-muted": "#8d97a3",
      "--accent": "#34d399",
      "--accent-hover": "#5be0b0",
      "--accent-soft": "rgba(52, 211, 153, 0.13)",
      "--accent-line": "rgba(52, 211, 153, 0.45)",
      "--accent-on": "#07140e",
      "--accent-emerald": "#34d399",
      "--accent-emerald-hover": "#5be0b0",
      "--accent-emerald-soft": "rgba(52, 211, 153, 0.13)",
      "--accent-emerald-line": "rgba(52, 211, 153, 0.4)",
      "--accent-blue": "#7fb8e6",
      "--accent-blue-soft": "rgba(127, 184, 230, 0.14)",
      "--accent-coral": "#f58a8a",
      "--accent-coral-soft": "rgba(245, 138, 138, 0.13)",
      "--accent-amber": "#e6b566",
      "--accent-amber-soft": "rgba(230, 181, 102, 0.14)",
    },
  },
  {
    id: "fit_console",
    name: "Konsole",
    category: "design",
    design: "console",
    isLight: false,
    previewBackground: "#0a0a0a",
    previewAccent: "#8fd694",
    vars: {
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-canvas": "#0a0a0a",
      "--bg-canvas-gradient": "none",
      "--bg-surface": "#121211",
      "--bg-card": "#121211",
      "--bg-hover": "#1b1a18",
      "--bg-active": "#2b2a27",
      "--bg-elevated": "#1b1a18",
      "--bg-input": "#121211",
      "--border-subtle": "#2b2a27",
      "--border-strong": "#57544b",
      "--border-input-bottom": "#57544b",
      "--text-primary": "#d8d4c8",
      "--text-secondary": "#b5b1a5",
      "--text-muted": "#8f8b80",
      "--accent": "#8fd694",
      "--accent-hover": "#aee6b2",
      "--accent-on": "#0a0a0a",
      "--accent-soft": "rgba(143, 214, 148, 0.14)",
      "--accent-line": "rgba(143, 214, 148, 0.45)",
      "--accent-emerald": "#8fd694",
      "--accent-emerald-hover": "#aee6b2",
      "--accent-emerald-soft": "rgba(143, 214, 148, 0.14)",
      "--accent-emerald-line": "rgba(143, 214, 148, 0.45)",
      "--accent-blue": "#7fb8e6",
      "--accent-blue-soft": "color-mix(in srgb, #7fb8e6 15%, transparent)",
      "--accent-coral": "#f08a7d",
      "--accent-coral-soft": "color-mix(in srgb, #f08a7d 15%, transparent)",
      "--accent-amber": "#e9b44c",
      "--accent-amber-soft": "color-mix(in srgb, #e9b44c 15%, transparent)",
    },
  },
  {
    id: "fit_glass",
    name: "Glas",
    category: "design",
    design: "glass",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #2b4fb8, #17577f 50%, #45c4b0)",
    previewAccent: "#ffffff",
    vars: {
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-canvas": "#17577f",
      "--bg-canvas-gradient": "radial-gradient(900px 600px at 85% 0%, rgba(47, 150, 135, 0.95), transparent 65%), radial-gradient(900px 700px at 0% 100%, #2b4fb8, transparent 65%)",
      "--bg-surface": "rgba(255, 255, 255, 0.1)",
      "--bg-card": "#1b5f88",
      "--bg-hover": "rgba(255, 255, 255, 0.1)",
      "--bg-active": "rgba(255, 255, 255, 0.2)",
      "--bg-elevated": "#1f688f",
      "--bg-input": "rgba(4, 32, 58, 0.35)",
      "--border-subtle": "rgba(255, 255, 255, 0.14)",
      "--border-strong": "rgba(255, 255, 255, 0.34)",
      "--border-input-bottom": "rgba(255, 255, 255, 0.34)",
      "--text-primary": "#ffffff",
      "--text-secondary": "#e3eff6",
      "--text-muted": "#cbdeeb",
      "--accent": "#ffffff",
      "--accent-hover": "#e3f1f8",
      "--accent-on": "#0d3a5c",
      "--accent-soft": "rgba(255, 255, 255, 0.16)",
      "--accent-line": "rgba(255, 255, 255, 0.5)",
      "--accent-emerald": "#ffffff",
      "--accent-emerald-hover": "#e3f1f8",
      "--accent-emerald-soft": "rgba(255, 255, 255, 0.16)",
      "--accent-emerald-line": "rgba(255, 255, 255, 0.5)",
      "--accent-blue": "#bfe6ff",
      "--accent-blue-soft": "color-mix(in srgb, #bfe6ff 15%, transparent)",
      "--accent-coral": "#ffc2c0",
      "--accent-coral-soft": "color-mix(in srgb, #ffc2c0 15%, transparent)",
      "--accent-amber": "#ffd88a",
      "--accent-amber-soft": "color-mix(in srgb, #ffd88a 15%, transparent)",
    },
  },
  {
    id: "fit_flow",
    name: "Geldfluss",
    category: "design",
    design: "flow",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #1c2250, #101432)",
    previewAccent: "#6ee7ff",
    vars: {
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-canvas": "#101432",
      "--bg-canvas-gradient": "none",
      "--bg-surface": "#151a40",
      "--bg-card": "#181e4a",
      "--bg-hover": "#1c2250",
      "--bg-active": "#283070",
      "--bg-elevated": "#1e2558",
      "--bg-input": "#0a0d26",
      "--border-subtle": "#232a5c",
      "--border-strong": "#3b4485",
      "--border-input-bottom": "#3b4485",
      "--text-primary": "#eef0ff",
      "--text-secondary": "#c3c9ee",
      "--text-muted": "#9aa2d4",
      "--accent": "#6ee7ff",
      "--accent-hover": "#9af0ff",
      "--accent-on": "#04222b",
      "--accent-soft": "rgba(110, 231, 255, 0.14)",
      "--accent-line": "rgba(110, 231, 255, 0.45)",
      "--accent-emerald": "#6ee7ff",
      "--accent-emerald-hover": "#9af0ff",
      "--accent-emerald-soft": "rgba(110, 231, 255, 0.14)",
      "--accent-emerald-line": "rgba(110, 231, 255, 0.45)",
      "--accent-blue": "#53b4f0",
      "--accent-blue-soft": "color-mix(in srgb, #53b4f0 15%, transparent)",
      "--accent-coral": "#ff8d9b",
      "--accent-coral-soft": "color-mix(in srgb, #ff8d9b 15%, transparent)",
      "--accent-amber": "#ffb86b",
      "--accent-amber-soft": "color-mix(in srgb, #ffb86b 15%, transparent)",
    },
  },
  {
    id: "fit_vault",
    name: "Tresor",
    category: "design",
    design: "vault",
    isLight: false,
    previewBackground: "linear-gradient(#45433d, #262522)",
    previewAccent: "#d4a850",
    vars: {
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-canvas": "#262522",
      "--bg-canvas-gradient": "repeating-linear-gradient(90deg, rgba(255, 255, 255, 0.02) 0 1px, transparent 1px 3px), linear-gradient(#35342f, #262522)",
      "--bg-surface": "#33322d",
      "--bg-card": "#33322d",
      "--bg-hover": "#403f39",
      "--bg-active": "#4b4942",
      "--bg-elevated": "#3a3935",
      "--bg-input": "#1c1c1a",
      "--border-subtle": "#4a4942",
      "--border-strong": "#6a675e",
      "--border-input-bottom": "#6a675e",
      "--text-primary": "#ece8de",
      "--text-secondary": "#cbc6ba",
      "--text-muted": "#aaa598",
      "--accent": "#d4a850",
      "--accent-hover": "#e8c277",
      "--accent-on": "#221803",
      "--accent-soft": "rgba(212, 168, 80, 0.15)",
      "--accent-line": "rgba(212, 168, 80, 0.5)",
      "--accent-emerald": "#d4a850",
      "--accent-emerald-hover": "#e8c277",
      "--accent-emerald-soft": "rgba(212, 168, 80, 0.15)",
      "--accent-emerald-line": "rgba(212, 168, 80, 0.5)",
      "--accent-blue": "#9cc3dc",
      "--accent-blue-soft": "color-mix(in srgb, #9cc3dc 15%, transparent)",
      "--accent-coral": "#f08a7d",
      "--accent-coral-soft": "color-mix(in srgb, #f08a7d 15%, transparent)",
      "--accent-amber": "#e58a5f",
      "--accent-amber-soft": "color-mix(in srgb, #e58a5f 15%, transparent)",
    },
  },
  {
    id: "obsidian",
    name: "Obsidian Dark",
    category: "solid",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #161616 0%, #0f0f0f 100%)",
    previewAccent: "#7f6df2",
    vars: {
      "--bg-canvas": "#161616",
      "--bg-canvas-gradient": "none",
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-surface": "#0f0f0f",
      "--bg-card": "#171717",
      "--bg-hover": "#1f1f1f",
      "--bg-active": "#262626",
      "--bg-elevated": "#1a1a1a",
      "--bg-input": "#141414",
      "--border-subtle": "#232323",
      "--border-strong": "#333333",
      "--border-input-bottom": "#333333",
      "--text-primary": "#dadada",
      "--text-secondary": "#b3b3b3",
      "--text-muted": "#8f8f8f",
      "--accent": "#7f6df2",
      "--accent-hover": "#8f7ff5",
      "--accent-soft": "rgba(127, 109, 242, 0.16)",
      "--accent-line": "rgba(127, 109, 242, 0.45)",
      "--accent-on": "#ffffff",
      "--accent-emerald": "#44c08a",
      "--accent-emerald-hover": "#5bcc9a",
      "--accent-emerald-soft": "rgba(68, 192, 138, 0.14)",
      "--accent-emerald-line": "rgba(68, 192, 138, 0.4)",
      "--accent-blue": "#53b4f0",
      "--accent-blue-soft": "rgba(83, 180, 240, 0.14)",
      "--accent-coral": "#fb7185",
      "--accent-coral-soft": "rgba(251, 113, 133, 0.14)",
      "--accent-amber": "#e8a94f",
      "--accent-amber-soft": "rgba(232, 169, 79, 0.14)",
    },
  },
  {
    id: "midnight",
    name: "Midnight AMOLED",
    category: "solid",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #000000 0%, #0a0a0f 100%)",
    previewAccent: "#6366f1",
    vars: {
      "--bg-canvas": "#050507",
      "--bg-canvas-gradient": "none",
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-surface": "#000000",
      "--bg-card": "#0b0b10",
      "--bg-hover": "#15151f",
      "--bg-active": "#1e1e2c",
      "--bg-elevated": "#101018",
      "--bg-input": "#08080c",
      "--border-subtle": "#191924",
      "--border-strong": "#29293a",
      "--border-input-bottom": "#29293a",
      "--text-primary": "#f4f4f8",
      "--text-secondary": "#b8b8c8",
      "--text-muted": "#7c7c92",
      "--accent": "#6366f1",
      "--accent-hover": "#818cf8",
      "--accent-soft": "rgba(99, 102, 241, 0.18)",
      "--accent-line": "rgba(99, 102, 241, 0.50)",
      "--accent-on": "#ffffff",
      "--accent-emerald": "#34d399",
      "--accent-emerald-hover": "#4ade80",
      "--accent-emerald-soft": "rgba(52, 211, 153, 0.14)",
      "--accent-emerald-line": "rgba(52, 211, 153, 0.4)",
      "--accent-blue": "#38bdf8",
      "--accent-blue-soft": "rgba(56, 189, 248, 0.14)",
      "--accent-coral": "#fb7185",
      "--accent-coral-soft": "rgba(251, 113, 133, 0.14)",
      "--accent-amber": "#fbbf24",
      "--accent-amber-soft": "rgba(251, 191, 36, 0.14)",
    },
  },
  {
    id: "discord_ash",
    name: "Discord Blurple",
    category: "solid",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #2b2d31 0%, #1e1f22 100%)",
    previewAccent: "#5865f2",
    vars: {
      "--bg-canvas": "#2b2d31",
      "--bg-canvas-gradient": "none",
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-surface": "#313338",
      "--bg-card": "#232428",
      "--bg-hover": "#383a40",
      "--bg-active": "#404249",
      "--bg-elevated": "#1e1f22",
      "--bg-input": "#1e1f22",
      "--border-subtle": "#3b3d44",
      "--border-strong": "#4e5058",
      "--border-input-bottom": "#4e5058",
      "--text-primary": "#f2f3f5",
      "--text-secondary": "#b5bac1",
      "--text-muted": "#949ba4",
      "--accent": "#5865f2",
      "--accent-hover": "#6d78f7",
      "--accent-soft": "rgba(88, 101, 242, 0.20)",
      "--accent-line": "rgba(88, 101, 242, 0.55)",
      "--accent-on": "#ffffff",
      "--accent-emerald": "#23a55a",
      "--accent-emerald-hover": "#2dc770",
      "--accent-emerald-soft": "rgba(35, 165, 90, 0.18)",
      "--accent-emerald-line": "rgba(35, 165, 90, 0.45)",
      "--accent-blue": "#00a8fc",
      "--accent-blue-soft": "rgba(0, 168, 252, 0.16)",
      "--accent-coral": "#f23f43",
      "--accent-coral-soft": "rgba(242, 63, 67, 0.16)",
      "--accent-amber": "#f0b232",
      "--accent-amber-soft": "rgba(240, 178, 50, 0.16)",
    },
  },
  {
    id: "snow_light",
    name: "Daylight Snow",
    category: "solid",
    isLight: true,
    previewBackground: "linear-gradient(135deg, #f8fafc 0%, #e2e8f0 100%)",
    previewAccent: "#4f46e5",
    vars: {
      "--bg-canvas": "#f1f5f9",
      "--bg-canvas-gradient": "none",
      "--bg-nav-gradient": "none",
      "--bg-hero-gradient": "none",
      "--bg-surface": "#f8fafc",
      "--bg-card": "#ffffff",
      "--bg-hover": "#e2e8f0",
      "--bg-active": "#cbd5e1",
      "--bg-elevated": "#ffffff",
      "--bg-input": "#ffffff",
      "--border-subtle": "#e2e8f0",
      "--border-strong": "#cbd5e1",
      "--border-input-bottom": "#94a3b8",
      "--text-primary": "#0f172a",
      "--text-secondary": "#334155",
      "--text-muted": "#64748b",
      "--accent": "#4f46e5",
      "--accent-hover": "#4338ca",
      "--accent-soft": "rgba(79, 70, 229, 0.12)",
      "--accent-line": "rgba(79, 70, 229, 0.40)",
      "--accent-on": "#ffffff",
      "--accent-emerald": "#059669",
      "--accent-emerald-hover": "#047857",
      "--accent-emerald-soft": "rgba(5, 150, 105, 0.12)",
      "--accent-emerald-line": "rgba(5, 150, 105, 0.35)",
      "--accent-blue": "#0284c7",
      "--accent-blue-soft": "rgba(2, 132, 199, 0.12)",
      "--accent-coral": "#e11d48",
      "--accent-coral-soft": "rgba(225, 29, 72, 0.12)",
      "--accent-amber": "#d97706",
      "--accent-amber-soft": "rgba(217, 119, 6, 0.12)",
    },
  },
  {
    id: "sunset_bliss",
    name: "Sunset Bliss",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #211033 0%, #4a1932 52%, #472415 100%)",
    previewAccent: "#ff7b54",
    vars: buildGradientThemeVars("#211033", "#42162d", "#3d2014", 135, "#ff7b54", false),
  },
  {
    id: "cyberpunk_neon",
    name: "Cyberpunk Neon",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #090d24 0%, #2d0f3a 52%, #082b38 100%)",
    previewAccent: "#06b6d4",
    vars: buildGradientThemeVars("#090d24", "#280e35", "#082733", 135, "#06b6d4", false),
  },
  {
    id: "aurora_borealis",
    name: "Aurora Borealis",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #071d18 0%, #0e2e29 52%, #0c2138 100%)",
    previewAccent: "#2dd4bf",
    vars: buildGradientThemeVars("#071d18", "#0c2925", "#0c1f35", 140, "#2dd4bf", false),
  },
  {
    id: "cotton_candy",
    name: "Cotton Candy",
    category: "gradient",
    isLight: true,
    previewBackground: "linear-gradient(135deg, #fce7f3 0%, #ede9fe 52%, #e0f2fe 100%)",
    previewAccent: "#db2777",
    vars: buildGradientThemeVars("#fce7f3", "#ede9fe", "#e0f2fe", 135, "#db2777", true),
  },
  {
    id: "crimson_dusk",
    name: "Crimson Dusk",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #1b090e 0%, #38101c 52%, #18111b 100%)",
    previewAccent: "#f43f5e",
    vars: buildGradientThemeVars("#1b090e", "#330f1a", "#161019", 135, "#f43f5e", false),
  },
  {
    id: "ocean_trench",
    name: "Ocean Trench",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #071124 0%, #0d2547 52%, #092c34 100%)",
    previewAccent: "#38bdf8",
    vars: buildGradientThemeVars("#071124", "#0c2240", "#092830", 135, "#38bdf8", false),
  },
  {
    id: "retro_synthwave",
    name: "Retro Synthwave",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #16082e 0%, #33104f 52%, #11153a 100%)",
    previewAccent: "#d946ef",
    vars: buildGradientThemeVars("#16082e", "#2e0e47", "#101436", 135, "#d946ef", false),
  },
  {
    id: "mintberry",
    name: "Mintberry",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #0c221e 0%, #1c1930 55%, #2b1329 100%)",
    previewAccent: "#10b981",
    vars: buildGradientThemeVars("#0c221e", "#1a182c", "#281226", 135, "#10b981", false),
  },
  {
    id: "solar_flare",
    name: "Solar Flare",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #1f140b 0%, #36210e 52%, #1c1512 100%)",
    previewAccent: "#f59e0b",
    vars: buildGradientThemeVars("#1f140b", "#321e0d", "#1a1411", 135, "#f59e0b", false),
  },
  {
    id: "sakura_bloom",
    name: "Sakura Night",
    category: "gradient",
    isLight: false,
    previewBackground: "linear-gradient(135deg, #21121e 0%, #381a2f 52%, #191528 100%)",
    previewAccent: "#ec4899",
    vars: buildGradientThemeVars("#21121e", "#34182b", "#181426", 135, "#ec4899", false),
  },
];

export interface ThemeAndLayoutContextValue {
  themeId: string;
  design: DesignId;
  themes: readonly ThemeDefinition[];
  customGradient: CustomGradientConfig;
  layout: LayoutMode;
  /** Layout FiT opens with on start. Switching the live layout does not change it. */
  defaultLayout: LayoutMode;
  setThemeId: (id: string) => void;
  setCustomGradient: (next: CustomGradientConfig) => void;
  setLayout: (next: LayoutMode) => void;
  setDefaultLayout: (next: LayoutMode) => void;
}

function loadInitialThemeId(): string {
  try {
    // Einmalig auf das neue Design umstellen, danach gilt wieder die eigene Auswahl.
    if (window.localStorage.getItem(STORAGE_DESIGN_REV_KEY) !== DESIGN_REV) {
      window.localStorage.setItem(STORAGE_DESIGN_REV_KEY, DESIGN_REV);
      window.localStorage.removeItem(STORAGE_THEME_KEY);
    }
    return window.localStorage.getItem(STORAGE_THEME_KEY) || DEFAULT_THEME_ID;
  } catch {
    return DEFAULT_THEME_ID;
  }
}

function loadInitialCustomGradient(): CustomGradientConfig {
  try {
    const raw = window.localStorage.getItem(STORAGE_CUSTOM_THEME_KEY);
    if (!raw) return DEFAULT_CUSTOM_GRADIENT;
    const parsed = JSON.parse(raw) as Partial<CustomGradientConfig>;
    return {
      color1: parsed.color1 || DEFAULT_CUSTOM_GRADIENT.color1,
      color2: parsed.color2 || DEFAULT_CUSTOM_GRADIENT.color2,
      color3: parsed.color3 || DEFAULT_CUSTOM_GRADIENT.color3,
      angle: typeof parsed.angle === "number" ? parsed.angle : DEFAULT_CUSTOM_GRADIENT.angle,
      accent: parsed.accent || DEFAULT_CUSTOM_GRADIENT.accent,
      isLight: Boolean(parsed.isLight),
    };
  } catch {
    return DEFAULT_CUSTOM_GRADIENT;
  }
}

/** Accepts the legacy stored value "microsoft" and maps it to "default". */
export function parseLayoutMode(raw: string | null | undefined): LayoutMode | null {
  if (raw === "simple") return "simple";
  if (raw === "default" || raw === "microsoft") return "default";
  return null;
}

function loadInitialDefaultLayout(): LayoutMode {
  return "simple";
}

const ThemeContext = createContext<ThemeAndLayoutContextValue>({
  themeId: DEFAULT_THEME_ID,
  design: "studio",
  themes: BUILTIN_THEMES,
  customGradient: DEFAULT_CUSTOM_GRADIENT,
  layout: "simple",
  defaultLayout: "simple",
  setThemeId: () => {},
  setCustomGradient: () => {},
  setLayout: () => {},
  setDefaultLayout: () => {},
});

export const ThemeAndLayoutProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [themeId, setThemeIdState] = useState<string>(loadInitialThemeId);
  const [customGradient, setCustomGradientState] =
    useState<CustomGradientConfig>(loadInitialCustomGradient);
  const [defaultLayout, setDefaultLayoutState] = useState<LayoutMode>(loadInitialDefaultLayout);
  const [layout, setLayoutState] = useState<LayoutMode>(() => defaultLayout);

  const customThemeDef = useMemo<ThemeDefinition>(() => {
    const { color1, color2, color3, angle, accent, isLight } = customGradient;
    return {
      id: "custom",
      name: "Custom Gradient",
      category: "custom",
      isLight,
      previewBackground: `linear-gradient(${angle}deg, ${color1} 0%, ${color2} 52%, ${color3} 100%)`,
      previewAccent: accent,
      vars: buildGradientThemeVars(color1, color2, color3, angle, accent, isLight),
    };
  }, [customGradient]);

  const allThemes = useMemo<readonly ThemeDefinition[]>(
    () => [...BUILTIN_THEMES, customThemeDef],
    [customThemeDef]
  );

  const activeTheme = useMemo(
    () => allThemes.find((t) => t.id === themeId) ?? BUILTIN_THEMES[0],
    [allThemes, themeId]
  );

  useEffect(() => {
    const root = document.documentElement;
    for (const [k, v] of Object.entries(activeTheme.vars)) {
      root.style.setProperty(k, v);
    }

    // Use the active theme translucent/soft border directly so gradient themes never get harsh white frames.
    root.style.setProperty("--simple-divider-color", activeTheme.vars["--border-strong"] ?? "#333333");
    root.style.setProperty("--simple-salary-color", activeTheme.vars["--accent-emerald"] ?? "#44c08a");
    root.style.setProperty("--simple-paid-color", activeTheme.vars["--accent-emerald"] ?? "#44c08a");
    root.style.setProperty("--simple-open-color", activeTheme.vars["--accent-amber"] ?? "#e8a94f");
    root.style.setProperty("--simple-free-color", activeTheme.vars["--accent-blue"] ?? "#53b4f0");
    root.style.setProperty("--simple-subs-accent", activeTheme.vars["--accent"] ?? "#7f6df2");
    root.style.setProperty("--simple-expenses-accent", activeTheme.vars["--text-primary"] ?? "#dadada");

    root.dataset.theme = activeTheme.id;
    root.dataset.design = activeTheme.design ?? "studio";
    root.dataset.themeMode = activeTheme.isLight ? "light" : "dark";
    if ("__TAURI_INTERNALS__" in window) {
      void commands.setWindowDarkFrame(!activeTheme.isLight).catch(() => {});
    }
  }, [activeTheme]);

  useEffect(() => {
    document.documentElement.dataset.layout = layout;
  }, [layout]);

  useEffect(() => {
    const onReset = () => {
      try {
        window.localStorage.setItem(STORAGE_DESIGN_REV_KEY, DESIGN_REV);
      } catch {
        // ignore
      }
      setThemeIdState(DEFAULT_THEME_ID);
      setCustomGradientState(DEFAULT_CUSTOM_GRADIENT);
      setLayoutState("simple");
      setDefaultLayoutState("simple");
    };
    window.addEventListener("fit://local-storage-reset", onReset);
    return () => window.removeEventListener("fit://local-storage-reset", onReset);
  }, []);

  const setThemeId = useCallback((id: string) => {
    setThemeIdState(id);
    try {
      window.localStorage.setItem(STORAGE_THEME_KEY, id);
    } catch {
      // ignore
    }
  }, []);

  const setCustomGradient = useCallback((next: CustomGradientConfig) => {
    setCustomGradientState(next);
    setThemeIdState("custom");
    try {
      window.localStorage.setItem(STORAGE_CUSTOM_THEME_KEY, JSON.stringify(next));
      window.localStorage.setItem(STORAGE_THEME_KEY, "custom");
    } catch {
      // ignore
    }
  }, []);

  const setLayout = useCallback((next: LayoutMode) => {
    setLayoutState(next);
    try {
      window.localStorage.setItem(STORAGE_LAYOUT_KEY, next);
    } catch {
      // ignore
    }
  }, []);

  const setDefaultLayout = useCallback((next: LayoutMode) => {
    setDefaultLayoutState(next);
    try {
      window.localStorage.setItem(STORAGE_DEFAULT_LAYOUT_KEY, next);
    } catch {
      // ignore
    }
  }, []);

  const value = useMemo<ThemeAndLayoutContextValue>(
    () => ({
      themeId,
      design: activeTheme.design ?? "studio",
      themes: allThemes,
      customGradient,
      layout,
      defaultLayout,
      setThemeId,
      setCustomGradient,
      setLayout,
      setDefaultLayout,
    }),
    [
      themeId,
      activeTheme,
      allThemes,
      customGradient,
      layout,
      defaultLayout,
      setThemeId,
      setCustomGradient,
      setLayout,
      setDefaultLayout,
    ]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
};

export function useThemeAndLayout(): ThemeAndLayoutContextValue {
  return useContext(ThemeContext);
}
