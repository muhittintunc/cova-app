import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { IslandApp } from "./app/IslandApp";
import { i18n } from "./i18n";
import "./styles.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <I18nextProvider i18n={i18n}>
        <IslandApp />
      </I18nextProvider>
    </StrictMode>,
  );
}
