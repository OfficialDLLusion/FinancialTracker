// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React from "react";
import ReactDOM from "react-dom/client";
import "./styles/fluent.css";
import "./styles/studio.css";
import "./styles/workspace.css";
import "./styles/contracts.css";
import "./styles/designs.css";
import { App } from "./App";
import { I18nProvider } from "./i18n";
import { ThemeAndLayoutProvider } from "./theme/themes";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <I18nProvider>
      <ThemeAndLayoutProvider>
        <App />
      </ThemeAndLayoutProvider>
    </I18nProvider>
  </React.StrictMode>
);
