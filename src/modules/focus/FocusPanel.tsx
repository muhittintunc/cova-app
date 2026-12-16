/**
 * Odak/Pomodoro (§8.C) zamanlayıcı kartı; Odak Stüdyosu penceresinde durur (§26).
 * Zamanlayıcı Rust'ta döner (ada gizliyken de doğru kalır); burası yalnızca
 * durumu gösterir ve komut gönderir.
 */
import { Pause, Play, SkipForward, Square, Volume2, VolumeX } from "lucide-react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import type { FocusPreset } from "../../ipc/bindings/FocusPreset";
import type { FocusSettings } from "../../ipc/bindings/FocusSettings";
import { commands } from "../../ipc/commands";
import { clamp, formatCountdown } from "../../lib/format";
import { useDataStore } from "../../stores/data";
import { focusProgress, useProductivityStore } from "../../stores/productivity";

const MIN_MINUTES = 1;
const MAX_MINUTES = 180;

/** Ön ayarın odak ve mola süreleri (dakika). `cova-core/src/focus.rs` ile aynı. */
export function presetMinutes(
  preset: FocusPreset,
  s: Pick<FocusSettings, "customFocusMin" | "customBreakMin">,
): [number, number] {
  switch (preset) {
    case "classic":
      return [25, 5];
    case "long":
      return [50, 10];
    case "custom":
      return [
        clamp(s.customFocusMin, MIN_MINUTES, MAX_MINUTES),
        clamp(s.customBreakMin, MIN_MINUTES, MAX_MINUTES),
      ];
  }
}

const PRESETS: readonly FocusPreset[] = ["classic", "long", "custom"];

function MinutesInput({
  label,
  value,
  onCommit,
}: {
  label: string;
  value: number;
  onCommit: (v: number) => void;
}) {
  return (
    <label className="text-muted flex items-center gap-1 text-[11px]">
      {label}
      <input
        type="number"
        min={MIN_MINUTES}
        max={MAX_MINUTES}
        defaultValue={value}
        key={value}
        aria-label={label}
        className="bg-faint w-12 rounded-md px-1.5 py-0.5 text-right text-xs text-[var(--island-fg)] tabular-nums"
        onClick={(e) => {
          e.stopPropagation();
        }}
        onBlur={(e) => {
          const n = Number.parseInt(e.currentTarget.value, 10);
          if (Number.isFinite(n) && n !== value)
            onCommit(clamp(n, MIN_MINUTES, MAX_MINUTES));
        }}
      />
    </label>
  );
}

export function FocusPanel() {
  const { t } = useTranslation();
  const focus = useProductivityStore((s) => s.focus);
  const settings = useDataStore((s) => s.settings?.focus);
  if (settings === undefined) return null;

  const idle = focus.phase === "idle";
  const selected = idle ? settings.preset : focus.preset;
  const [focusMin, breakMin] = presetMinutes(selected, settings);
  const shownMs = idle ? focusMin * 60_000 : focus.remainingMs;
  const pct = Math.round(focusProgress(focus) * 100);

  return (
    <div data-testid="focus-panel" className="flex h-full gap-5">
      <div className="flex w-40 shrink-0 flex-col items-center justify-center gap-1">
        <p className="text-muted text-[11px] tracking-wide uppercase">
          {focus.paused ? t("focus.paused") : t(`focus.phase.${focus.phase}`)}
        </p>
        <p
          data-testid="focus-clock"
          className="text-4xl font-semibold tabular-nums"
        >
          {formatCountdown(shownMs)}
        </p>
        {settings.taskLabel !== "" && (
          <p
            data-testid="focus-task"
            className="max-w-full truncate text-[11px]"
            title={settings.taskLabel}
          >
            {t("focus.session", { label: settings.taskLabel })}
          </p>
        )}
        <p className="text-muted text-[11px] tabular-nums">
          {idle
            ? t("focus.plan", { focus: focusMin, rest: breakMin })
            : t("focus.progress", { pct })}
        </p>
        <div className="mt-2 flex items-center gap-1">
          {idle ? (
            <IconButton
              label={t("focus.start")}
              onClick={() => {
                run(commands.focus({ kind: "start", preset: selected }));
              }}
            >
              <Play size={16} />
            </IconButton>
          ) : (
            <>
              <IconButton
                label={focus.paused ? t("focus.resume") : t("focus.pause")}
                onClick={() => {
                  run(
                    commands.focus({ kind: focus.paused ? "resume" : "pause" }),
                  );
                }}
              >
                {focus.paused ? <Play size={16} /> : <Pause size={16} />}
              </IconButton>
              <IconButton
                label={t("focus.skip")}
                onClick={() => {
                  run(commands.focus({ kind: "skip" }));
                }}
              >
                <SkipForward size={16} />
              </IconButton>
              <IconButton
                label={t("focus.stop")}
                onClick={() => {
                  run(commands.focus({ kind: "stop" }));
                }}
              >
                <Square size={14} />
              </IconButton>
            </>
          )}
        </div>
      </div>

      <div className="flex min-w-0 flex-1 flex-col gap-2 text-xs">
        <p className="font-semibold">{t("focus.presets")}</p>
        <div role="radiogroup" className="flex flex-wrap gap-1.5">
          {PRESETS.map((p) => {
            const [f, b] = presetMinutes(p, settings);
            return (
              <button
                key={p}
                type="button"
                role="radio"
                aria-checked={selected === p}
                disabled={!idle}
                onClick={(e) => {
                  e.stopPropagation();
                  run(commands.updateSettings({ focus: { preset: p } }));
                }}
                className={`rounded-full px-3 py-1 tabular-nums transition-colors disabled:opacity-50 ${
                  selected === p
                    ? "bg-accent text-black"
                    : "bg-faint hover:text-[var(--island-fg)]"
                }`}
              >
                {t(`focus.preset.${p}`, { focus: f, rest: b })}
              </button>
            );
          })}
        </div>
        {selected === "custom" && (
          <div className="flex gap-3">
            <MinutesInput
              label={t("focus.customFocus")}
              value={settings.customFocusMin}
              onCommit={(v) => {
                run(commands.updateSettings({ focus: { customFocusMin: v } }));
              }}
            />
            <MinutesInput
              label={t("focus.customBreak")}
              value={settings.customBreakMin}
              onCommit={(v) => {
                run(commands.updateSettings({ focus: { customBreakMin: v } }));
              }}
            />
          </div>
        )}
        <div className="mt-auto flex items-center gap-2">
          <IconButton
            size="sm"
            active={settings.sound}
            label={settings.sound ? t("focus.soundOn") : t("focus.soundOff")}
            onClick={() => {
              run(commands.updateSettings({ focus: { sound: !settings.sound } }));
            }}
          >
            {settings.sound ? <Volume2 size={13} /> : <VolumeX size={13} />}
          </IconButton>
          <span className="text-muted text-[11px]">
            {t("focus.completed", { count: focus.completedFocus })}
          </span>
        </div>
      </div>
    </div>
  );
}
