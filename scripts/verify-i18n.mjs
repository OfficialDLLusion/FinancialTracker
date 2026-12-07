// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { build } from "esbuild";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");

async function loadTsModule(entryRelative) {
  const entry = path.join(rootDir, entryRelative);
  const result = await build({
    entryPoints: [entry],
    bundle: true,
    write: false,
    format: "esm",
    platform: "neutral",
    target: "es2022",
    mainFields: ["module", "main"],
    external: ["@tauri-apps/*"],
  });
  const code = result.outputFiles[0].text;
  const dataUrl = `data:text/javascript;base64,${Buffer.from(code, "utf8").toString("base64")}`;
  return import(dataUrl);
}

const FORBIDDEN_EN_LEFTOVERS = [
  "Microsoft Sorted",
  "Delete Local Files",
  "Opening Balance",
  "Folder Path",
  "Folder path",
  "Change Primary PIN",
  "Session lock only",
  "Session Lock Only",
];

async function main() {
  const errors = [];

  const { EN_STRINGS } = await loadTsModule("src/strings.ts");
  const { BUILTIN_LANGUAGES, BUILTIN_TRANSLATIONS } = await loadTsModule("src/i18n/locales.ts");
  const { formatCentsClient } = await loadTsModule("src/api/client.ts");

  const enKeys = Object.keys(EN_STRINGS);
  console.log(`Checking ${BUILTIN_LANGUAGES.length} built-in languages against ${enKeys.length} keys...`);

  if (BUILTIN_LANGUAGES.length !== 46) {
    errors.push(`Expected 46 built-in languages, found ${BUILTIN_LANGUAGES.length}`);
  }

  // 1 & 2. Every language exists and has 100% of EN_STRINGS keys non-empty.
  for (const meta of BUILTIN_LANGUAGES) {
    const dict = BUILTIN_TRANSLATIONS[meta.code];
    if (!dict) {
      errors.push(`[${meta.code}] Missing dictionary in BUILTIN_TRANSLATIONS`);
      continue;
    }

    const missing = [];
    const empty = [];
    for (const key of enKeys) {
      if (!(key in dict)) {
        missing.push(key);
      } else if (typeof dict[key] !== "string" || dict[key].trim().length === 0) {
        empty.push(key);
      }
    }

    if (missing.length > 0) {
      errors.push(`[${meta.code}] Missing ${missing.length} keys: ${missing.slice(0, 8).join(", ")}`);
    }
    if (empty.length > 0) {
      errors.push(`[${meta.code}] Empty ${empty.length} keys: ${empty.slice(0, 8).join(", ")}`);
    }

    // 3. No English leftovers in non-English locales.
    if (meta.code !== "en") {
      for (const [k, v] of Object.entries(dict)) {
        if (typeof v !== "string") continue;
        for (const phrase of FORBIDDEN_EN_LEFTOVERS) {
          if (v.includes(phrase)) {
            errors.push(`[${meta.code}] Key "${k}" still contains untranslated English phrase "${phrase}": "${v}"`);
          }
        }
      }
    }
  }

  // Ensure "Microsoft Sorted" is gone even from English strings.
  for (const [k, v] of Object.entries(EN_STRINGS)) {
    if (typeof v === "string" && v.includes("Microsoft Sorted")) {
      errors.push(`[en] Key "${k}" still references "Microsoft Sorted"`);
    }
  }

  // 4. Verify no parentheses or dashes in formatted money amounts (TS & Rust source check).
  const sampleAmounts = [
    formatCentsClient(0, "EUR", false),
    formatCentsClient(1999, "EUR", true),
    formatCentsClient(-4500, "EUR", false),
    formatCentsClient(-125050, "USD", true),
    formatCentsClient(250000, "CHF", false),
  ];
  for (const formatted of sampleAmounts) {
    if (/[()\-–—]/.test(formatted)) {
      errors.push(`formatCentsClient produced forbidden parentheses or dash: "${formatted}"`);
    }
  }

  const moneyRs = fs.readFileSync(path.join(rootDir, "crates/fit_domain/src/money.rs"), "utf8");
  const formatAmountFn = moneyRs.slice(
    moneyRs.indexOf("pub fn format_amount"),
    moneyRs.indexOf("fn format_with_dots")
  );
  if (formatAmountFn.includes("({whole_str}") || formatAmountFn.includes("({")) {
    errors.push("crates/fit_domain/src/money.rs format_amount still wraps amounts in parentheses");
  }

  if (errors.length > 0) {
    console.error(`\ni18n & formatting verification FAILED with ${errors.length} error(s):`);
    for (const err of errors) {
      console.error(`  - ${err}`);
    }
    process.exit(1);
  }

  console.log(
    `OK: All ${BUILTIN_LANGUAGES.length} languages have 100% (${enKeys.length}/${enKeys.length}) keys, zero English leftovers, and bracket-free money formatting (${sampleAmounts.join(" | ")}).`
  );
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
