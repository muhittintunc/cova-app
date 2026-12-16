/**
 * Odak Stüdyosu (16 Aralık 2026, ARCHITECTURE.md §26). Pomodoro adanın içindeki
 * bir sekme olmaktan çıktı; kendi penceresinde (`index.html#/focus`) durur:
 * 25/5, 50/10 ve özel süre, "Bu oturum" görev etiketi, günlük/haftalık
 * istatistik ve odak sırasında "Rahatsız Etmeyin". Zamanlayıcı Rust'ta döner;
 * ada odak sürerken yalnızca gözlerin çevresindeki ince halkayı gösterir.
 */
import { BellOff, ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CovaLogo } from "../components/ui/CovaLogo";
import { setLanguage } from "../i18n";
import type { FocusSession } from "../ipc/bindings/FocusSession";
import { commands } from "../ipc/commands";
import { subscribe } from "../ipc/events";
import type { Unlisten } from "../ipc/transport";
import { describeError } from "../lib/errors";
import { FocusPanel } from "../modules/focus/FocusPanel";
import { Button, Card, Row, Toggle } from "../settings/controls";
import { useDataStore } from "../stores/data";
import { useProductivityStore } from "../stores/productivity";
import { applyTheme } from "../theme/themes";
import { type FocusStats, focusStats, splitMinutes } from "./stats";

/** Dinleyicileri açar, ilk durumu okur. Dönen fonksiyon dinleyicileri kapatır. */
export async function startFocusWindow(
  setHistory: (h: FocusSession[]) => void,
): Promise<Unlisten> {
  const data = useDataStore.getState();
  const unlisteners = await Promise.all([
    subscribe("settings://changed", (settings) => {
      useDataStore.getState().patch({ settings });
    }),
    subscribe("focus://state", (focus) => {
      useProductivityStore.getState().patch({ focus });
    }),
    subscribe("focus://history", setHistory),
  ]);
  const [settings, focus, history] = await Promise.all([
    commands.getSettings(),
    commands.focusState(),
    commands.focusHistory(),
  ]);
  data.patch({ settings });
  useProductivityStore.getState().patch({ focus });
  setHistory(history);
  return () => {
    for (const u of unlisteners) u();
  };
}

function useDuration() {
  const { t } = useTranslation();
  return (total: number) => {
    const { hours, minutes } = splitMinutes(total);
    return hours > 0
      ? t("focusStudio.hoursMinutes", { hours, minutes })
      : t("focusStudio.minutes", { minutes });
  };
}

function TaskLabelField() {
  const { t } = useTranslation();
  const label = useDataStore((s) => s.settings?.focus.taskLabel ?? "");
  const [error, setError] = useState<unknown>(null);
  const commit = (value: string) => {
    if (value.trim() === label) return;
    commands
      .updateSettings({ focus: { taskLabel: value } })
      .then((settings) => {
        useDataStore.getState().patch({ settings });
        setError(null);
      })
      .catch(setError);
  };
  return (
    <label className="block">
      <span className="text-sm font-medium">{t("focusStudio.task")}</span>
      <input
        key={label}
        type="text"
        defaultValue={label}
        maxLength={80}
        placeholder={t("focusStudio.taskPlaceholder")}
        aria-label={t("focusStudio.task")}
        className="studio-input mt-1.5 w-full rounded-lg px-3 py-2 text-sm"
        onBlur={(e) => {
          commit(e.currentTarget.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
        }}
      />
      {error !== null && (
        <span role="alert" className="mt-1 block text-xs text-[#fda4af]">
          {describeError(error, t)}
        </span>
      )}
    </label>
  );
}

function QuietCard() {
  const { t } = useTranslation();
  const quiet = useDataStore(
    (s) => s.settings?.focus.quietDuringFocus ?? false,
  );
  // Ayar sayfası bağlantısı yalnızca Windows'ta anlamlıdır.
  const windows = useDataStore(
    (s) => s.appInfo?.os.startsWith("windows") ?? false,
  );
  const [error, setError] = useState<unknown>(null);
  return (
    <Card>
      <Row
        label={t("focusStudio.quiet")}
        hint={t("focusStudio.quietHint")}
      >
        <Toggle
          label={t("focusStudio.quiet")}
          checked={quiet}
          onChange={(quietDuringFocus) => {
            commands
              .updateSettings({ focus: { quietDuringFocus } })
              .then((settings) => {
                useDataStore.getState().patch({ settings });
              })
              .catch(setError);
          }}
        />
      </Row>
      <div className="flex flex-wrap items-center gap-3 px-4 py-3 text-xs text-white/60">
        <BellOff size={14} aria-hidden />
        <span className="flex-1">{t("focusStudio.windowsDnd")}</span>
        {windows && (
          <Button
            onClick={() => {
              commands.openDndSettings().catch(setError);
            }}
          >
            <span className="inline-flex items-center gap-1.5">
              {t("focusStudio.openDnd")}
              <ExternalLink size={12} aria-hidden />
            </span>
          </Button>
        )}
      </div>
      {error !== null && (
        <p role="alert" className="px-4 pb-3 text-xs text-[#fda4af]">
          {describeError(error, t)}
        </p>
      )}
    </Card>
  );
}

function StatTile({
  label,
  minutes,
  blocks,
}: {
  label: string;
  minutes: number;
  blocks: number;
}) {
  const { t } = useTranslation();
  const duration = useDuration();
  return (
    <div className="studio-card rounded-xl px-4 py-3">
      <p className="text-xs text-white/55">{label}</p>
      <p className="mt-1 text-2xl font-semibold tabular-nums">
        {duration(minutes)}
      </p>
      <p className="text-xs text-white/55 tabular-nums">
        {t("focusStudio.blocks", { count: blocks })}
      </p>
    </div>
  );
}

/**
 * Son 7 günün odak dakikaları. Tek seri: tek renk, açıklama kutusu yok; her
 * çubuğun üzerine gelince (veya klavyeyle odaklanınca) değeri gösterilir.
 * Ekran okuyucular için aynı veri gizli bir tablodadır.
 */
function WeekBars({ stats }: { stats: FocusStats }) {
  const { t, i18n } = useTranslation();
  const duration = useDuration();
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(25, ...stats.days.map((d) => d.minutes));
  const weekday = new Intl.DateTimeFormat(i18n.language, { weekday: "short" });
  const full = new Intl.DateTimeFormat(i18n.language, {
    weekday: "long",
    day: "numeric",
    month: "long",
  });
  return (
    <figure className="studio-card rounded-xl px-4 pt-3 pb-2">
      <figcaption className="text-xs text-white/55">
        {t("focusStudio.last7")}
      </figcaption>
      <div
        data-testid="focus-week-bars"
        className="relative mt-3 flex h-24 items-end gap-[2px] border-b border-white/10"
        onMouseLeave={() => {
          setHover(null);
        }}
      >
        {stats.days.map((d, i) => {
          const pct = (d.minutes / max) * 100;
          const text = `${full.format(d.start)}: ${duration(d.minutes)}`;
          return (
            <button
              key={d.start.getTime()}
              type="button"
              aria-label={text}
              data-minutes={d.minutes}
              className="group relative flex h-full flex-1 items-end justify-center outline-none"
              onMouseEnter={() => {
                setHover(i);
              }}
              onFocus={() => {
                setHover(i);
              }}
              onBlur={() => {
                setHover(null);
              }}
            >
              <span
                className="block w-3/5 max-w-6 rounded-t-[4px] transition-[height] group-focus-visible:outline group-focus-visible:outline-2 group-focus-visible:outline-[var(--accent)]"
                style={{
                  height: d.minutes > 0 ? `${String(Math.max(pct, 3))}%` : 2,
                  background:
                    d.minutes > 0 ? "var(--accent)" : "rgb(255 255 255 / 0.12)",
                  opacity: hover === null || hover === i ? 1 : 0.55,
                }}
              />
              {hover === i && (
                <span
                  role="tooltip"
                  className="pointer-events-none absolute bottom-full z-10 mb-1 rounded-md bg-black/90 px-2 py-1 text-[11px] whitespace-nowrap text-white shadow"
                >
                  {text}
                </span>
              )}
            </button>
          );
        })}
      </div>
      <div className="mt-1 flex gap-[2px]" aria-hidden>
        {stats.days.map((d) => (
          <span
            key={d.start.getTime()}
            className="flex-1 text-center text-[10px] text-white/45"
          >
            {weekday.format(d.start)}
          </span>
        ))}
      </div>
      <table className="sr-only">
        <caption>{t("focusStudio.last7")}</caption>
        <tbody>
          {stats.days.map((d) => (
            <tr key={d.start.getTime()}>
              <th scope="row">{full.format(d.start)}</th>
              <td>{duration(d.minutes)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

function Stats({ history }: { history: FocusSession[] }) {
  const { t } = useTranslation();
  const duration = useDuration();
  // Saat geçtikçe "bugün" değişir; dakikada bir yeniden hesaplanır.
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => {
      setNow(new Date());
    }, 60_000);
    return () => {
      window.clearInterval(id);
    };
  }, []);
  const stats = focusStats(history, now);
  return (
    <section aria-label={t("focusStudio.stats")} className="space-y-3">
      <h2 className="text-sm font-semibold">{t("focusStudio.stats")}</h2>
      <div className="grid grid-cols-2 gap-3">
        <StatTile
          label={t("focusStudio.today")}
          minutes={stats.today.minutes}
          blocks={stats.today.blocks}
        />
        <StatTile
          label={t("focusStudio.week")}
          minutes={stats.week.minutes}
          blocks={stats.week.blocks}
        />
      </div>
      <WeekBars stats={stats} />
      {stats.topLabels.length > 0 && (
        <ul className="space-y-1 text-xs text-white/70">
          {stats.topLabels.map((l) => (
            <li key={l.label} className="flex justify-between gap-3">
              <span className="truncate">{l.label}</span>
              <span className="tabular-nums">{duration(l.minutes)}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function FocusApp() {
  const { t } = useTranslation();
  const [history, setHistory] = useState<FocusSession[]>([]);
  const [failed, setFailed] = useState<unknown>(null);
  const settings = useDataStore((s) => s.settings);

  useEffect(() => {
    document.documentElement.dataset.window = "focus";
    let stop: Unlisten | undefined;
    let cancelled = false;
    startFocusWindow(setHistory)
      .then((s) => {
        if (cancelled) s();
        else stop = s;
      })
      .catch(setFailed);
    commands
      .appInfo()
      .then((appInfo) => {
        useDataStore.getState().patch({ appInfo });
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  const lang = settings?.general.language;
  const theme = settings?.appearance.theme;
  const reduced = settings?.general.reducedMotion ?? false;
  useEffect(() => {
    if (lang) {
      setLanguage(lang);
      document.documentElement.lang = lang;
      document.title = t("focusStudio.windowTitle");
    }
  }, [lang, t]);
  useEffect(() => {
    if (theme) applyTheme(document.documentElement, theme, null, reduced);
  }, [theme, reduced]);

  if (failed !== null) {
    return (
      <p role="alert" className="p-6 text-sm text-[#fda4af]">
        {t("errors.startup", { message: describeError(failed, t) })}
      </p>
    );
  }
  if (!settings) {
    return <p className="p-6 text-sm text-white/60">{t("studio.loading")}</p>;
  }

  return (
    <main
      data-testid="focus-app"
      className="mx-auto flex max-w-2xl flex-col gap-5 px-6 py-5"
    >
      <header className="flex items-center gap-2.5">
        <CovaLogo size={28} />
        <h1 className="text-lg font-semibold">{t("focusStudio.title")}</h1>
      </header>
      <div className="studio-card rounded-xl p-4">
        <FocusPanel />
      </div>
      <TaskLabelField />
      <QuietCard />
      <Stats history={history} />
    </main>
  );
}
