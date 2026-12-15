/** TR/EN çeviri iskeleti. Varsayılan dil Türkçe; ayar değişince `setLanguage` çağrılır. */
import i18next from "i18next";
import { initReactI18next } from "react-i18next";
import type { Language } from "../ipc/bindings/Language";
import en from "./en.json";
import tr from "./tr.json";

export const resources = {
  tr: { translation: tr },
  en: { translation: en },
} as const;

declare module "i18next" {
  interface CustomTypeOptions {
    defaultNS: "translation";
    resources: (typeof resources)["tr"];
  }
}

export const i18n = i18next.createInstance();

void i18n.use(initReactI18next).init({
  resources,
  lng: "tr",
  fallbackLng: "tr",
  interpolation: { escapeValue: false },
  initAsync: false,
});

export function setLanguage(lang: Language): void {
  if (i18n.language !== lang) void i18n.changeLanguage(lang);
}

/** Sayı biçimlendirme için BCP 47 dil etiketi. */
export function locale(lang: Language): string {
  return lang === "tr" ? "tr-TR" : "en-US";
}
