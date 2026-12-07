// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { BaseUiStrings, EN_STRINGS, UiStrings } from "../strings";
import { contractStringsFor } from "./contractStrings";
import { EAST_EUROPE_LOCALES } from "./locales/eastEurope";
import { EAST_SOUTHEAST_ASIA_LOCALES } from "./locales/eastSoutheastAsia";
import { MIDDLE_EAST_SOUTH_ASIA_LOCALES } from "./locales/middleEastSouthAsia";
import { NORDIC_BALTIC_LOCALES } from "./locales/nordicBaltic";
import { OTHER_LOCALES } from "./locales/other";
import { WEST_EUROPE_LOCALES } from "./locales/westEurope";

export interface LanguageMeta {
  code: string;
  nativeName: string;
  englishName: string;
  rtl?: boolean;
  isCustom?: boolean;
}

export const BUILTIN_LANGUAGES: readonly LanguageMeta[] = [
  { code: "de", nativeName: "Deutsch", englishName: "German" },
  { code: "en", nativeName: "English", englishName: "English" },
  { code: "es", nativeName: "Español", englishName: "Spanish" },
  { code: "fr", nativeName: "Français", englishName: "French" },
  { code: "it", nativeName: "Italiano", englishName: "Italian" },
  { code: "pt", nativeName: "Português", englishName: "Portuguese" },
  { code: "nl", nativeName: "Nederlands", englishName: "Dutch" },
  { code: "pl", nativeName: "Polski", englishName: "Polish" },
  { code: "tr", nativeName: "Türkçe", englishName: "Turkish" },
  { code: "ru", nativeName: "Русский", englishName: "Russian" },
  { code: "uk", nativeName: "Українська", englishName: "Ukrainian" },
  { code: "cs", nativeName: "Čeština", englishName: "Czech" },
  { code: "sk", nativeName: "Slovenčina", englishName: "Slovak" },
  { code: "hu", nativeName: "Magyar", englishName: "Hungarian" },
  { code: "ro", nativeName: "Română", englishName: "Romanian" },
  { code: "bg", nativeName: "Български", englishName: "Bulgarian" },
  { code: "hr", nativeName: "Hrvatski", englishName: "Croatian" },
  { code: "sr", nativeName: "Српски / Srpski", englishName: "Serbian" },
  { code: "sl", nativeName: "Slovenščina", englishName: "Slovenian" },
  { code: "el", nativeName: "Ελληνικά", englishName: "Greek" },
  { code: "sv", nativeName: "Svenska", englishName: "Swedish" },
  { code: "no", nativeName: "Norsk", englishName: "Norwegian" },
  { code: "da", nativeName: "Dansk", englishName: "Danish" },
  { code: "fi", nativeName: "Suomi", englishName: "Finnish" },
  { code: "lt", nativeName: "Lietuvių", englishName: "Lithuanian" },
  { code: "lv", nativeName: "Latviešu", englishName: "Latvian" },
  { code: "et", nativeName: "Eesti", englishName: "Estonian" },
  { code: "ca", nativeName: "Català", englishName: "Catalan" },
  { code: "ar", nativeName: "العربية", englishName: "Arabic", rtl: true },
  { code: "fa", nativeName: "فارسی", englishName: "Persian", rtl: true },
  { code: "he", nativeName: "עברית", englishName: "Hebrew", rtl: true },
  { code: "ur", nativeName: "اردو", englishName: "Urdu", rtl: true },
  { code: "hi", nativeName: "हिन्दी", englishName: "Hindi" },
  { code: "bn", nativeName: "বাংলা", englishName: "Bengali" },
  { code: "ta", nativeName: "தமிழ்", englishName: "Tamil" },
  { code: "th", nativeName: "ไทย", englishName: "Thai" },
  { code: "vi", nativeName: "Tiếng Việt", englishName: "Vietnamese" },
  { code: "id", nativeName: "Bahasa Indonesia", englishName: "Indonesian" },
  { code: "ms", nativeName: "Bahasa Melayu", englishName: "Malay" },
  { code: "tl", nativeName: "Tagalog / Filipino", englishName: "Tagalog" },
  { code: "zh-CN", nativeName: "简体中文", englishName: "Chinese (Simplified)" },
  { code: "zh-TW", nativeName: "繁體中文", englishName: "Chinese (Traditional)" },
  { code: "ja", nativeName: "日本語", englishName: "Japanese" },
  { code: "ko", nativeName: "한국어", englishName: "Korean" },
  { code: "sw", nativeName: "Kiswahili", englishName: "Swahili" },
  { code: "af", nativeName: "Afrikaans", englishName: "Afrikaans" },
] as const;

const BASE_TRANSLATIONS: Record<string, BaseUiStrings> = {
  ...WEST_EUROPE_LOCALES,
  ...EAST_EUROPE_LOCALES,
  ...NORDIC_BALTIC_LOCALES,
  ...MIDDLE_EAST_SOUTH_ASIA_LOCALES,
  ...EAST_SOUTHEAST_ASIA_LOCALES,
  ...OTHER_LOCALES,
};

export const BUILTIN_TRANSLATIONS: Record<string, UiStrings> = {
  en: EN_STRINGS,
  ...Object.fromEntries(
    Object.entries(BASE_TRANSLATIONS).map(([code, base]) => [
      code,
      { ...base, ...contractStringsFor(code) },
    ])
  ),
};
