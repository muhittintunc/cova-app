/**
 * AI Kullanım Paneli (Aşama 2, `index.html#/ai-stats`). Claude Code CLI'nin
 * `.claude/projects` altındaki oturum dosyalarından günlük, haftalık ve aylık token
 * tüketimini, proje ve model bazlı tahmini maliyeti gösterir. Ada kabartısını
 * şişirmemek için ayrı penceredir. Maliyet API liste fiyatıyla tahmindir.
 */
import { RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CovaLogo } from "../components/ui/CovaLogo";
import { setLanguage } from "../i18n";
import type { UsageHistoryView } from "../ipc/bindings/UsageHistoryView";
import { commands } from "../ipc/commands";
import { subscribe } from "../ipc/events";
import type { Unlisten } from "../ipc/transport";
import { describeError } from "../lib/errors";
import { formatTokens, formatUsdMicros } from "../lib/format";
import { Button } from "../settings/controls";
import { useDataStore } from "../stores/data";
import { applyTheme } from "../theme/themes";
import {
  type GroupRow,
  type Period,
  type PeriodRow,
  type Totals,
  summarize,
} from "./stats";

/** Geçmiş dakikada bir yeniden okunur; CLI dosyaları zaten artımlı taranır. */
const REFRESH_MS = 60_000;

function useFormat() {
  const { i18n } = useTranslation();
  return {
    tokens: (n: number) => formatTokens(n, i18n.language),
    cost: (t: Totals) =>
      `${t.costPartial ? "≥ " : ""}${formatUsdMicros(t.costUsdMicros, i18n.language)}`,
  };
}

function Tile({ label, totals }: { label: string; totals: Totals }) {
  const { t } = useTranslation();
  const f = useFormat();
  return (
    <div className="studio-card rounded-xl px-4 py-3">
      <p className="text-xs text-white/55">{label}</p>
      <p className="mt-1 text-2xl font-semibold tabular-nums">
        {f.tokens(totals.tokens)}
      </p>
      <p className="text-xs text-white/55 tabular-nums">
        {t("aiStats.tileDetail", {
          cost: f.cost(totals),
          messages: totals.messages,
        })}
      </p>
    </div>
  );
}

function rowLabel(period: Period, start: Date, locale: string): string {
  if (period === "month")
    return new Intl.DateTimeFormat(locale, {
      month: "long",
      year: "numeric",
    }).format(start);
  return new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "short",
  }).format(start);
}

/**
 * Seçili dönemin token çubukları. Tek seri, tek renk; değer üzerine gelince
 * veya klavyeyle odaklanınca görünür. Ekran okuyucular için tablo aşağıdadır.
 */
function Bars({ rows, period }: { rows: PeriodRow[]; period: Period }) {
  const { t, i18n } = useTranslation();
  const f = useFormat();
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(1, ...rows.map((r) => r.tokens));
  return (
    <figure className="studio-card rounded-xl px-4 pt-3 pb-2">
      <figcaption className="text-xs text-white/55">
        {t(`aiStats.chart.${period}`)}
      </figcaption>
      <div
        data-testid="ai-stats-bars"
        className="relative mt-3 flex h-24 items-end gap-[2px] border-b border-white/10"
        onMouseLeave={() => {
          setHover(null);
        }}
      >
        {rows.map((r, i) => {
          const pct = (r.tokens / max) * 100;
          const text = `${rowLabel(period, r.start, i18n.language)}: ${f.tokens(r.tokens)}`;
          return (
            <button
              key={r.start.getTime()}
              type="button"
              aria-label={text}
              data-tokens={r.tokens}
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
                className="block w-3/5 max-w-6 rounded-t-[4px] group-focus-visible:outline group-focus-visible:outline-2 group-focus-visible:outline-[var(--accent)]"
                style={{
                  height: r.tokens > 0 ? `${String(Math.max(pct, 3))}%` : 2,
                  background:
                    r.tokens > 0 ? "var(--accent)" : "rgb(255 255 255 / 0.12)",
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
        {rows.map((r, i) => (
          <span
            key={r.start.getTime()}
            className="flex-1 truncate text-center text-[10px] text-white/45"
          >
            {/* Günlük görünümde her ikinci etiket; sığmaz. */}
            {period === "day" && i % 2 === 1
              ? ""
              : rowLabel(period, r.start, i18n.language)}
          </span>
        ))}
      </div>
    </figure>
  );
}

function PeriodTable({ rows, period }: { rows: PeriodRow[]; period: Period }) {
  const { t, i18n } = useTranslation();
  const f = useFormat();
  return (
    <table className="w-full text-xs" data-testid="ai-stats-table">
      <caption className="sr-only">{t(`aiStats.chart.${period}`)}</caption>
      <thead className="text-white/55">
        <tr>
          <th scope="col" className="py-1 text-left font-normal">
            {t("aiStats.col.period")}
          </th>
          <th scope="col" className="py-1 text-right font-normal">
            {t("aiStats.col.tokens")}
          </th>
          <th scope="col" className="py-1 text-right font-normal">
            {t("aiStats.col.messages")}
          </th>
          <th scope="col" className="py-1 text-right font-normal">
            {t("aiStats.col.cost")}
          </th>
        </tr>
      </thead>
      <tbody className="tabular-nums">
        {[...rows].reverse().map((r) => (
          <tr key={r.start.getTime()} className="border-t border-white/5">
            <th scope="row" className="py-1 text-left font-normal">
              {rowLabel(period, r.start, i18n.language)}
            </th>
            <td className="py-1 text-right">{f.tokens(r.tokens)}</td>
            <td className="py-1 text-right">{r.messages}</td>
            <td className="py-1 text-right">{f.cost(r)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function GroupTable({
  title,
  rows,
  testId,
}: {
  title: string;
  rows: GroupRow[];
  testId: string;
}) {
  const { t } = useTranslation();
  const f = useFormat();
  if (rows.length === 0) return null;
  return (
    <section className="studio-card rounded-xl px-4 py-3">
      <h2 className="mb-1 text-sm font-semibold">{title}</h2>
      <table className="w-full text-xs" data-testid={testId}>
        <thead className="text-white/55">
          <tr>
            <th scope="col" className="py-1 text-left font-normal">
              {t("aiStats.col.name")}
            </th>
            <th scope="col" className="py-1 text-right font-normal">
              {t("aiStats.col.tokens")}
            </th>
            <th scope="col" className="py-1 text-right font-normal">
              {t("aiStats.col.cost")}
            </th>
          </tr>
        </thead>
        <tbody className="tabular-nums">
          {rows.slice(0, 8).map((r) => (
            <tr key={r.name} className="border-t border-white/5">
              <th
                scope="row"
                className="max-w-0 truncate py-1 text-left font-normal"
                title={r.name}
              >
                {r.name}
              </th>
              <td className="py-1 text-right">{f.tokens(r.tokens)}</td>
              <td className="py-1 text-right">{f.cost(r)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

const PERIODS: readonly Period[] = ["day", "week", "month"];

export function AiStatsApp() {
  const { t, i18n } = useTranslation();
  const settings = useDataStore((s) => s.settings);
  const [history, setHistory] = useState<UsageHistoryView | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [period, setPeriod] = useState<Period>("day");
  const [failed, setFailed] = useState<unknown>(null);

  const load = useCallback(() => {
    commands
      .aiUsageHistory()
      .then((h) => {
        setHistory(h);
        setLoaded(true);
      })
      .catch(setFailed);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.window = "ai-stats";
    let stop: Unlisten | undefined;
    let cancelled = false;
    subscribe("settings://changed", (s) => {
      useDataStore.getState().patch({ settings: s });
    })
      .then((u) => {
        if (cancelled) u();
        else stop = u;
      })
      .catch(setFailed);
    commands
      .getSettings()
      .then((s) => {
        useDataStore.getState().patch({ settings: s });
      })
      .catch(setFailed);
    load();
    const id = window.setInterval(load, REFRESH_MS);
    return () => {
      cancelled = true;
      stop?.();
      window.clearInterval(id);
    };
  }, [load]);

  const lang = settings?.general.language;
  const theme = settings?.appearance.theme;
  const reduced = settings?.general.reducedMotion ?? false;
  useEffect(() => {
    if (lang) {
      setLanguage(lang);
      document.documentElement.lang = lang;
      document.title = t("aiStats.windowTitle");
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
  if (!settings || !loaded) {
    return <p className="p-6 text-sm text-white/60">{t("studio.loading")}</p>;
  }

  const header = (
    <header className="flex items-center gap-2.5">
      <CovaLogo size={28} />
      <h1 className="text-lg font-semibold">{t("aiStats.title")}</h1>
      <div className="ml-auto">
        <Button onClick={load}>
          <span className="inline-flex items-center gap-1.5">
            <RefreshCw size={12} aria-hidden />
            {t("ai.refresh")}
          </span>
        </Button>
      </div>
    </header>
  );

  if (history === null || history.buckets.length === 0) {
    return (
      <main
        data-testid="ai-stats-app"
        className="mx-auto flex max-w-3xl flex-col gap-5 px-6 py-5"
      >
        {header}
        <div className="studio-card rounded-xl p-6 text-center text-sm">
          <p>{t("aiStats.empty")}</p>
          <p className="mt-1 text-xs text-white/55">{t("aiStats.emptyHint")}</p>
        </div>
      </main>
    );
  }

  const now = new Date();
  const s = summarize(history.buckets, period, now);
  const since = new Intl.DateTimeFormat(i18n.language, {
    day: "numeric",
    month: "long",
  }).format(new Date(history.sinceMs));

  return (
    <main
      data-testid="ai-stats-app"
      className="mx-auto flex max-w-3xl flex-col gap-5 px-6 py-5"
    >
      {header}
      <div className="grid grid-cols-3 gap-3">
        <Tile label={t("aiStats.today")} totals={s.today} />
        <Tile label={t("aiStats.week")} totals={s.week} />
        <Tile label={t("aiStats.month")} totals={s.month} />
      </div>
      <div
        role="radiogroup"
        aria-label={t("aiStats.period")}
        className="flex gap-1.5"
      >
        {PERIODS.map((p) => (
          <button
            key={p}
            type="button"
            role="radio"
            aria-checked={period === p}
            data-testid={`ai-stats-period-${p}`}
            onClick={() => {
              setPeriod(p);
            }}
            className={`rounded-full px-3 py-1 text-xs font-medium ${
              period === p ? "bg-[var(--accent)] text-black" : "bg-white/10"
            }`}
          >
            {t(`aiStats.periods.${p}`)}
          </button>
        ))}
      </div>
      <Bars rows={s.rows} period={period} />
      <section className="studio-card rounded-xl px-4 py-3">
        <PeriodTable rows={s.rows} period={period} />
      </section>
      <div className="grid gap-3 md:grid-cols-2">
        <GroupTable
          title={t("aiStats.byProject")}
          rows={s.byProject}
          testId="ai-stats-projects"
        />
        <GroupTable
          title={t("aiStats.byModel")}
          rows={s.byModel}
          testId="ai-stats-models"
        />
      </div>
      <p className="text-[11px] text-white/45">
        {t("aiStats.footnote", { since, files: history.files })}
      </p>
    </main>
  );
}
