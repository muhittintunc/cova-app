import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { IslandApp } from "./app/IslandApp";
import { AiStatsApp } from "./aistats/AiStatsApp";
import { windowFor } from "./app/route";
import { FocusApp } from "./focus/FocusApp";
import { i18n } from "./i18n";
import { SettingsApp } from "./settings/SettingsApp";
import "./styles.css";

const kind = windowFor(window.location.hash);

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <I18nextProvider i18n={i18n}>
        {kind === "focus" ? (
          <FocusApp />
        ) : kind === "ai-stats" ? (
          <AiStatsApp />
        ) : kind === "settings" ? (
          <SettingsApp />
        ) : (
          <IslandApp />
        )}
      </I18nextProvider>
    </StrictMode>,
  );
}
