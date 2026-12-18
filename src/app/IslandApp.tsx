import { MotionConfig } from "motion/react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { IslandShell } from "../components/island/IslandShell";
import { i18n, setLanguage } from "../i18n";
import { insideTauri } from "../ipc/transport";
import { useDataStore } from "../stores/data";
import { applyTheme } from "../theme/themes";
import { startBridge } from "./bridge";

type Boot =
  | { state: "loading" }
  | { state: "ready" }
  | { state: "failed"; message: string };

export function IslandApp({ requireTauri = true }: { requireTauri?: boolean }) {
  const { t } = useTranslation();
  const desktopOnly = requireTauri && !insideTauri();
  const [boot, setBoot] = useState<Boot>(() =>
    desktopOnly
      ? { state: "failed", message: t("errors.desktopOnly") }
      : { state: "loading" },
  );
  const settings = useDataStore((s) => s.settings);
  const media = useDataStore((s) => s.media);

  useEffect(() => {
    if (desktopOnly) return;
    let stop: (() => void) | null = null;
    let cancelled = false;
    startBridge()
      .then((unlisten) => {
        if (cancelled) {
          unlisten();
          return;
        }
        stop = unlisten;
        setBoot({ state: "ready" });
      })
      .catch((e: unknown) => {
        setBoot({
          state: "failed",
          message: i18n.t("errors.startup", { message: String(e) }),
        });
      });
    return () => {
      cancelled = true;
      stop?.();
    };
    // `t` bilerek bağımlılıkta yok: dil değişince köprü yeniden kurulursa
    // arada gelen olaylar kaybolur ve eski anlık görüntü yenisinin üzerine yazılır.
  }, [desktopOnly]);

  const theme = settings?.appearance.theme ?? "obsidian_dark";
  const reduced = settings?.general.reducedMotion ?? false;
  const lang = settings?.general.language ?? "tr";

  useEffect(() => {
    applyTheme(document.documentElement, theme, media, reduced);
  }, [theme, media, reduced]);

  useEffect(() => {
    setLanguage(lang);
    document.documentElement.lang = lang;
  }, [lang]);

  if (boot.state === "failed") {
    return (
      <div
        className="island-surface mx-auto mt-2 w-fit rounded-full px-4 py-2 text-xs"
        role="alert"
      >
        {boot.message}
      </div>
    );
  }
  if (boot.state === "loading") return null;

  return (
    <MotionConfig reducedMotion={reduced ? "always" : "user"}>
      <IslandShell />
    </MotionConfig>
  );
}
