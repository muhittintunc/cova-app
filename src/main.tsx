import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { IslandApp } from "./app/IslandApp";
import { i18n } from "./i18n";
import { SettingsApp } from "./settings/SettingsApp";
import "./styles.css";

// Ada penceresi `index.html`, Ayarlar Stüdyosu `index.html#/<bölüm>` ile açılır.
const isSettings = window.location.hash.startsWith("#/");

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <I18nextProvider i18n={i18n}>
        {isSettings ? <SettingsApp /> : <IslandApp />}
      </I18nextProvider>
    </StrictMode>,
  );
}
