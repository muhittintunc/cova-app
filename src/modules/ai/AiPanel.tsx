/**
 * Genişletilmiş adadaki AI sekmesi (§8.A). Her değerin kaynağını ve kesin mi
 * tahmini mi olduğunu gösterir: tahmini yüzdeler `~` ile başlar, 15 dakikadan
 * eski okumalar soluk görünür. Dişli simgesi aynı sekmede AI ayarlarını açar.
 */
import { BarChart3, ExternalLink, RefreshCw, Settings2, Sparkles } from "lucide-react";
import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import { Meter } from "../../components/ui/Meter";
import { Ring } from "../../components/ui/Ring";
import type { AiState } from "../../ipc/bindings/AiState";
import type { AiUsage } from "../../ipc/bindings/AiUsage";
import type { AlertLevel } from "../../ipc/bindings/AlertLevel";
import type { CliSession } from "../../ipc/bindings/CliSession";
import { commands } from "../../ipc/commands";
import {
  billableTokens,
  formatTokens,
  formatUsagePct,
  formatUsdMicros,
  untilReset,
} from "../../lib/format";
import { useNow } from "../../lib/hooks";
import { useDataStore } from "../../stores/data";
import { AiSettings } from "./AiSettings";
import { SelectorMissNotice } from "./SelectorMissNotice";

/** Köprü okuması bu kadar eskiyse bayat sayılır (birleştiriciyle aynı eşik). */
export const STALE_MS = 15 * 60_000;

/**
 * Tarayıcı köprüsünün son okuması 15 dakikadan eskiyse kaç dakika önce olduğu;
 * köprü hiç okumadıysa veya veri tazeyse `null`.
 */
export function staleBridgeMinutes(ai: AiState, now: number): number | null {
  const fromUsages = ai.usages
    .filter((u) => u.source === "browser_bridge")
    .map((u) => u.observedAtMs);
  const fromSource = ai.sources
    .filter((s) => s.source === "browser_bridge" && s.enabled)
    .map((s) => s.lastOkMs)
    .filter((v): v is number => v !== null);
  const all = [...fromUsages, ...fromSource];
  if (all.length === 0) return null;
  const last = Math.max(...all);
  const age = now - last;
  return age > STALE_MS ? Math.floor(age / 60_000) : null;
}

/** Bayat köprü verisi: kullanım sayfasını varsayılan tarayıcıda açar. */
export function StaleBridgeButton({ minutes }: { minutes: number }) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      data-testid="ai-stale-bridge"
      onClick={(e) => {
        e.stopPropagation();
        run(commands.aiOpenUsagePage());
      }}
      className="bg-faint inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] text-[#f5a524]"
    >
      {t("ai.staleBridge", { minutes })}
      <ExternalLink size={10} aria-hidden />
    </button>
  );
}

export const ALERT_COLOR: Record<AlertLevel, string> = {
  none: "var(--accent)",
  amber: "#f5a524",
  red: "#f43f5e",
};

function toneFor(
  pct: number,
  warn: number,
  critical: number,
): "accent" | "amber" | "red" {
  if (pct >= critical) return "red";
  if (pct >= warn) return "amber";
  return "accent";
}

function ResetLine({ resetsAtMs, now }: { resetsAtMs: number; now: number }) {
  const { t } = useTranslation();
  const { hours, minutes } = untilReset(resetsAtMs, now);
  return (
    <p className="text-muted text-xs" data-testid="ai-reset">
      {hours > 0
        ? t("ai.resetsIn", { hours, minutes })
        : t("ai.resetsInMinutes", { minutes })}
    </p>
  );
}

function windowLabel(u: AiUsage, t: TFunction) {
  if (u.window === "weekly_model")
    return t("ai.weeklyModel", { label: u.label ?? "" });
  if (u.window === "weekly") return t("ai.weekly");
  if (u.window === "monthly") return t("ai.monthly");
  return t("ai.session");
}

/** Haftalık/aylık gibi diğer pencereler: yüzde varsa çubuk, yoksa token ve maliyet. */
function UsageRow({
  u,
  warn,
  critical,
}: {
  u: AiUsage;
  warn: number;
  critical: number;
}) {
  const { t, i18n } = useTranslation();
  const label = windowLabel(u, t);
  const estimated = u.confidence === "estimated";
  const detail: string[] = [];
  if (u.tokens)
    detail.push(
      t("ai.tokens", {
        value: formatTokens(billableTokens(u.tokens), i18n.language),
      }),
    );
  if (u.costUsdMicros !== null)
    detail.push(formatUsdMicros(u.costUsdMicros, i18n.language));
  return (
    <div
      className={`space-y-1 ${u.stale ? "opacity-50" : ""}`}
      data-testid={`ai-row-${u.window}`}
      data-stale={u.stale}
    >
      <div className="flex justify-between gap-2 text-xs">
        <span className="text-muted truncate">
          {label}
          {u.stale ? ` · ${t("ai.stale")}` : ""}
        </span>
        <span className="tabular-nums">
          {u.usedPct !== null
            ? formatUsagePct(u.usedPct, estimated)
            : detail.join(" · ")}
        </span>
      </div>
      {u.usedPct !== null && (
        <Meter
          value={u.usedPct}
          tone={toneFor(u.usedPct, warn, critical)}
          label={label}
        />
      )}
    </div>
  );
}

function CliLine({ cli }: { cli: CliSession }) {
  const { t, i18n } = useTranslation();
  return (
    <p className="text-muted truncate text-[11px]" data-testid="ai-cli">
      {t("ai.cliLine", {
        messages: cli.messages,
        tokens: formatTokens(billableTokens(cli.tokens), i18n.language),
      })}
      {cli.model !== null ? ` · ${cli.model}` : ""}
    </p>
  );
}

export function AiPanel() {
  const { t, i18n } = useTranslation();
  const [showSettings, setShowSettings] = useState(false);
  const ai = useDataStore((s) => s.ai);
  const settings = useDataStore((s) => s.settings);
  const now = useNow(30_000);
  const warn = settings?.ai.warnPct ?? 80;
  const critical = settings?.ai.criticalPct ?? 95;

  if (showSettings) {
    return (
      <AiSettings
        onClose={() => {
          setShowSettings(false);
        }}
      />
    );
  }

  const statsButton = (
    <IconButton
      size="sm"
      label={t("ai.openStats")}
      onClick={() => {
        run(commands.aiOpenStatsWindow());
      }}
    >
      <BarChart3 size={13} />
    </IconButton>
  );

  const settingsButton = (
    <IconButton
      size="sm"
      label={t("aiSettings.open")}
      onClick={() => {
        setShowSettings(true);
      }}
    >
      <Settings2 size={14} />
    </IconButton>
  );

  const session = ai?.usages.find((u) => u.window === "session5h");
  const others =
    ai?.usages.filter(
      (u) =>
        u.window !== "session5h" &&
        (u.usedPct !== null || u.tokens !== null || u.costUsdMicros !== null),
    ) ?? [];

  if (!ai || (!session && !ai.cli)) {
    return (
      <div className="flex flex-col items-center gap-2 py-6 text-center">
        <p className="text-muted text-sm">{t("ai.noData")}</p>
        <p className="text-muted max-w-xs text-[11px]">{t("ai.noDataHint")}</p>
        <SelectorMissNotice />
        <div className="flex items-center">
          {statsButton}
          {settingsButton}
        </div>
      </div>
    );
  }

  const staleMinutes = staleBridgeMinutes(ai, now);
  const pct = session?.usedPct ?? null;
  const estimated = session?.confidence === "estimated";
  const resetsAt = session?.resetsAtMs ?? ai.cli?.resetsAtMs ?? null;
  const sessionTokens = session?.tokens ?? ai.cli?.tokens ?? null;

  return (
    <div className="flex items-center gap-5">
      <div className={session?.stale ? "opacity-50" : ""}>
        <Ring
          value={pct ?? 0}
          size={104}
          stroke={8}
          color={ALERT_COLOR[ai.alert]}
          label={t("ai.session")}
        >
          <div className="text-center">
            <p
              className="text-xl font-semibold tabular-nums"
              data-testid="ai-session-pct"
            >
              {pct !== null ? formatUsagePct(pct, estimated) : "—"}
            </p>
            <p className="text-muted text-[10px]">
              {pct === null && sessionTokens
                ? t("ai.tokens", {
                    value: formatTokens(
                      billableTokens(sessionTokens),
                      i18n.language,
                    ),
                  })
                : t("ai.session")}
            </p>
          </div>
        </Ring>
      </div>
      <div className="min-w-0 flex-1 space-y-1.5">
        <div className="flex items-center gap-2">
          <Sparkles
            size={16}
            className={ai.active ? "text-accent pulse" : "text-muted"}
          />
          <p className="text-sm font-semibold">{t("ai.title")}</p>
          {session && (
            <span
              className="bg-faint text-muted rounded-full px-2 py-0.5 text-[10px]"
              data-testid="ai-source"
            >
              {t(`ai.source.${session.source}`)}
              {estimated ? ` · ${t("ai.estimated")}` : ""}
              {session.stale ? ` · ${t("ai.stale")}` : ""}
            </span>
          )}
          {ai.plan !== null && (
            <span className="bg-faint rounded-full px-2 py-0.5 text-[10px]">
              {ai.plan}
            </span>
          )}
          <div className="ml-auto flex items-center">
            <IconButton
              size="sm"
              label={t("ai.refresh")}
              onClick={() => {
                run(commands.aiRefresh());
              }}
            >
              <RefreshCw size={13} />
            </IconButton>
            {statsButton}
            {settingsButton}
          </div>
        </div>
        <p className="text-muted text-xs" data-testid="ai-phase">
          {ai.cliStatus
            ? t(`ai.phase.${ai.cliStatus.phase}`)
            : ai.active
              ? t("ai.active")
              : t("ai.idle")}
          {ai.cliStatus?.project ? ` · ${ai.cliStatus.project}` : ""}
          {pct === null ? ` · ${t("ai.noPctHint")}` : ""}
        </p>
        {staleMinutes !== null && <StaleBridgeButton minutes={staleMinutes} />}
        {ai.alert !== "none" && (
          <p
            className="text-xs font-medium"
            role="status"
            style={{ color: ALERT_COLOR[ai.alert] }}
          >
            {t(`ai.alert.${ai.alert}`)}
          </p>
        )}
        <SelectorMissNotice compact />
        {resetsAt !== null && <ResetLine resetsAtMs={resetsAt} now={now} />}
        {ai.cli && <CliLine cli={ai.cli} />}
        {others.slice(0, 3).map((u) => (
          <UsageRow
            key={`${u.window}-${u.label ?? ""}`}
            u={u}
            warn={warn}
            critical={critical}
          />
        ))}
      </div>
    </div>
  );
}
