/**
 * Ayarlar Stüdyosu penceresi (Faz 5, §10). Ada penceresinden ayrı bir pencerede
 * açılır (`index.html#/<bölüm>`), kapanınca yok edilir.
 */
import {
  Bell,
  Bot,
  ClipboardList,
  Info,
  KeyRound,
  LayoutGrid,
  Maximize,
  Monitor,
  NotebookPen,
  Palette,
  Settings2,
  Timer,
  Inbox,
  Keyboard,
} from "lucide-react";
import { type ComponentType, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { setLanguage } from "../i18n";
import { commands } from "../ipc/commands";
import type { StudioRoute } from "../ipc/commands";
import { describeError } from "../lib/errors";
import { useDataStore } from "../stores/data";
import { Onboarding } from "./Onboarding";
import { AboutSection } from "./sections/About";
import { AiSection } from "./sections/Ai";
import { AppearanceSection } from "./sections/Appearance";
import { GeneralSection } from "./sections/General";
import { LicenseSection } from "./sections/License";
import { ModulesSection } from "./sections/Modules";
import {
  ClipboardSection,
  NotesSection,
  ShelfSection,
} from "./sections/Productivity";
import { ShortcutsSection } from "./sections/Shortcuts";
import { FullscreenSection, SystemSection } from "./sections/System";
import { parseRoute, ROUTES, startStudio, useStudio } from "./store";
import { CovaLogo } from "../components/ui/CovaLogo";

type Icon = ComponentType<{ size?: number; "aria-hidden"?: boolean }>;

const NAV: Record<Exclude<StudioRoute, "onboarding">, [Icon, ComponentType]> = {
  general: [Settings2, GeneralSection],
  appearance: [Palette, AppearanceSection],
  modules: [LayoutGrid, ModulesSection],
  ai: [Bot, AiSection],
  shelf: [Inbox, ShelfSection],
  system: [Monitor, SystemSection],
  fullscreen: [Maximize, FullscreenSection],
  clipboard: [ClipboardList, ClipboardSection],
  notes: [NotebookPen, NotesSection],
  shortcuts: [Keyboard, ShortcutsSection],
  license: [KeyRound, LicenseSection],
  about: [Info, AboutSection],
};

function ErrorBanner() {
  const { t } = useTranslation();
  const studioError = useStudio((s) => s.error);
  const islandError = useDataStore((s) => s.error);
  const error = studioError ?? islandError;
  if (error === null) return null;
  return (
    <p
      role="alert"
      className="mb-4 flex items-center gap-2 rounded-lg bg-[#f43f5e]/15 px-3 py-2 text-sm text-[#fda4af]"
    >
      <Bell size={14} aria-hidden />
      {describeError(error, t)}
    </p>
  );
}

/** Son kayıttan sonra kısa süre "Kaydedildi" yazar. */
function SavedHint() {
  const { t } = useTranslation();
  const savedAt = useStudio((s) => s.savedAt);
  const [hiddenFor, setHiddenFor] = useState<number | null>(null);
  useEffect(() => {
    if (savedAt === null) return;
    const id = window.setTimeout(() => {
      setHiddenFor(savedAt);
    }, 1500);
    return () => {
      window.clearTimeout(id);
    };
  }, [savedAt]);
  const visible = savedAt !== null && hiddenFor !== savedAt;
  return (
    <p
      aria-live="polite"
      className={`text-right text-xs text-[#86efac] transition-opacity ${visible ? "opacity-100" : "opacity-0"}`}
    >
      {visible ? t("studio.saved") : ""}
    </p>
  );
}

export function SettingsApp() {
  const { t } = useTranslation();
  const route = useStudio((s) => s.route);
  const settings = useStudio((s) => s.settings);
  const license = useStudio((s) => s.license);
  const navigate = useStudio((s) => s.navigate);
  const [failed, setFailed] = useState<unknown>(null);

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.window = "settings";
    navigate(parseRoute(window.location.hash));
    let stop: (() => void) | undefined;
    let cancelled = false;
    startStudio()
      .then((s) => {
        if (cancelled) s();
        else stop = s;
      })
      .catch(setFailed);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [navigate]);

  const lang = settings?.general.language;
  const theme = settings?.appearance.theme;
  useEffect(() => {
    if (lang) {
      setLanguage(lang);
      document.documentElement.lang = lang;
      document.title = t("studio.windowTitle");
    }
  }, [lang, t]);
  useEffect(() => {
    if (theme) document.documentElement.dataset.theme = theme;
  }, [theme]);

  if (failed !== null) {
    return (
      <p role="alert" className="p-6 text-sm text-[#fda4af]">
        {t("errors.startup", { message: describeError(failed, t) })}
      </p>
    );
  }
  if (!settings || !license) {
    return <p className="p-6 text-sm text-white/60">{t("studio.loading")}</p>;
  }
  if (route === "onboarding") return <Onboarding />;

  const [, Section] = NAV[route];
  return (
    <div className="flex h-full" data-testid="settings-app">
      <nav
        aria-label={t("studio.windowTitle")}
        className="w-52 shrink-0 space-y-0.5 overflow-y-auto border-r border-white/5 p-3"
      >
        <div className="mb-3 flex items-center gap-2 px-1.5 pt-1">
          <CovaLogo size={26} />
          <span className="text-sm font-semibold tracking-tight">Cova</span>
        </div>
        {/* Odak artık kendi penceresidir (Odak Stüdyosu, §26). */}
        <button
          type="button"
          onClick={() => {
            void useStudio.getState().attempt(commands.openFocus());
          }}
          className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-sm text-white/70 hover:bg-white/5"
        >
          <Timer size={15} aria-hidden />
          {t("studio.nav.focusStudio")}
        </button>
        {ROUTES.map((r) => {
          if (r === "onboarding") return null;
          const [Icon] = NAV[r];
          const active = r === route;
          return (
            <button
              key={r}
              type="button"
              aria-current={active ? "page" : undefined}
              onClick={() => {
                navigate(r);
              }}
              className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-sm ${
                active
                  ? "bg-white/10 font-medium"
                  : "text-white/70 hover:bg-white/5"
              }`}
            >
              <Icon size={15} aria-hidden />
              {t(`studio.nav.${r}`)}
            </button>
          );
        })}
      </nav>
      <main className="flex-1 overflow-y-auto px-8 py-6">
        <SavedHint />
        <ErrorBanner />
        <Section />
      </main>
    </div>
  );
}
