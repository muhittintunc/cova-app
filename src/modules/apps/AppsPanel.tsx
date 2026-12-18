/**
 * Uygulamalar: açık uygulama pencereleri arasında adadan geçiş. Liste en son
 * kullanılan önce gelir (Windows'un Z sırası); bir karta tıklayınca o pencere öne
 * gelir (simge durumundaysa geri yüklenir) ve ada kapanır.
 *
 * Liste sekme açıkken birkaç saniyede bir tazelenir; ada kapalıyken hiç sorulmaz.
 */
import { RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { type AppWindowView, commands } from "../../ipc/commands";
import { useIslandStore } from "../../stores/island";

const REFRESH_MS = 3000;

/** `chrome.exe` → `Chrome`; ad okunamadıysa pencere başlığı. */
export function appName(w: AppWindowView): string {
  const base = w.exe.replace(/\.exe$/i, "").trim();
  if (base.length === 0) return w.title;
  return base.charAt(0).toLocaleUpperCase("tr-TR") + base.slice(1);
}

/** Uygulamaya göre sabit bir renk tonu (aynı uygulama hep aynı renkte). */
export function hueOf(text: string): number {
  let h = 0;
  for (const ch of text.toLowerCase()) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return h;
}

export function AppsPanel() {
  const { t } = useTranslation();
  const send = useIslandStore((s) => s.send);
  const [apps, setApps] = useState<AppWindowView[] | null>(null);
  const [failed, setFailed] = useState(false);

  const refresh = useCallback(() => {
    commands
      .appsList()
      .then((list) => {
        setApps(list);
        setFailed(false);
      })
      .catch(() => {
        setFailed(true);
      });
  }, []);

  useEffect(() => {
    refresh();
    const id = window.setInterval(refresh, REFRESH_MS);
    return () => {
      window.clearInterval(id);
    };
  }, [refresh]);

  return (
    <div data-testid="apps-panel" className="flex h-full flex-col gap-2 text-xs">
      <div className="flex items-center justify-between">
        <span className="font-medium">{t("apps.title")}</span>
        <button
          type="button"
          title={t("apps.refresh")}
          aria-label={t("apps.refresh")}
          onClick={(e) => {
            e.stopPropagation();
            refresh();
          }}
          className="text-muted hover:text-[var(--island-fg)]"
        >
          <RefreshCw size={12} />
        </button>
      </div>

      {failed && (
        <div role="alert" className="text-muted py-4 text-center text-[11px]">
          {t("apps.failed")}
        </div>
      )}
      {!failed && apps !== null && apps.length === 0 && (
        <div className="text-muted py-4 text-center text-[11px]">
          {t("apps.empty")}
        </div>
      )}

      <ul className="grid min-h-0 flex-1 auto-rows-min grid-cols-2 gap-1.5 overflow-y-auto pr-1">
        {(apps ?? []).map((w) => {
          const name = appName(w);
          const hue = hueOf(w.exe || w.title);
          return (
            <li key={w.id}>
              <button
                type="button"
                title={`${name} — ${w.title}`}
                aria-label={t("apps.switchTo", { name: w.title })}
                onClick={(e) => {
                  e.stopPropagation();
                  run(commands.appsActivate(w.id));
                  send("dismiss");
                }}
                className="bg-faint flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition-colors hover:bg-[var(--island-faint)] hover:text-[var(--island-fg)]"
              >
                <span
                  aria-hidden
                  className="grid h-6 w-6 shrink-0 place-items-center rounded-md text-[11px] font-semibold text-white"
                  style={{ background: `hsl(${String(hue)} 55% 42%)` }}
                >
                  {name.charAt(0).toLocaleUpperCase("tr-TR")}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[11px] font-medium">
                    {name}
                  </span>
                  <span className="text-muted block truncate text-[10px]">
                    {w.title}
                  </span>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
