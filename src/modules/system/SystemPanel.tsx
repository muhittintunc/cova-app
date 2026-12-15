import {
  BatteryCharging,
  BatteryMedium,
  Cpu,
  MemoryStick,
  Mic,
  MicOff,
  Sun,
  Volume2,
  VolumeX,
  Wifi,
} from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import { Meter } from "../../components/ui/Meter";
import { locale } from "../../i18n";
import { commands } from "../../ipc/commands";
import { formatRate } from "../../lib/format";
import { useDataStore } from "../../stores/data";

function Stat({
  icon,
  label,
  value,
  meter,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  meter?: number;
}) {
  return (
    <div className="bg-faint space-y-1.5 rounded-xl p-2.5">
      <div className="text-muted flex items-center gap-1.5 text-[11px]">
        {icon}
        <span>{label}</span>
      </div>
      <p className="text-sm font-semibold tabular-nums">{value}</p>
      {meter !== undefined && (
        <Meter
          value={meter}
          label={label}
          tone={meter >= 85 ? "amber" : "accent"}
        />
      )}
    </div>
  );
}

export function SystemPanel() {
  const { t } = useTranslation();
  const tel = useDataStore((s) => s.telemetry);
  const volume = useDataStore((s) => s.volume);
  const outputs = useDataStore((s) => s.outputs);
  const mic = useDataStore((s) => s.mic);
  const power = useDataStore((s) => s.power);
  const brightness = useDataStore((s) => s.brightness);
  const canSwitchOutput = useDataStore(
    (s) => s.appInfo?.outputSwitching ?? true,
  );
  const lang = useDataStore((s) => s.settings?.general.language ?? "tr");
  const native = useDataStore((s) => s.appInfo?.nativeTelemetry ?? false);
  const loc = locale(lang);

  const ramPct =
    tel && tel.ramTotalMb > 0 ? (tel.ramUsedMb / tel.ramTotalMb) * 100 : 0;
  const level = Math.round((volume?.level ?? 0) * 100);
  const bright =
    brightness === null ? null : Math.round(brightness.level * 100);

  return (
    <div className="space-y-3">
      <div className="grid grid-cols-4 gap-2">
        <Stat
          icon={<Cpu size={12} />}
          label={t("system.cpu")}
          value={t("system.pct", { pct: Math.round(tel?.cpuPct ?? 0) })}
          meter={tel?.cpuPct ?? 0}
        />
        <Stat
          icon={<MemoryStick size={12} />}
          label={t("system.ram")}
          value={`${((tel?.ramUsedMb ?? 0) / 1024).toLocaleString(loc, { maximumFractionDigits: 1 })} / ${Math.round((tel?.ramTotalMb ?? 0) / 1024)} GB`}
          meter={ramPct}
        />
        <Stat
          icon={<Wifi size={12} />}
          label={t("system.network")}
          value={`↓ ${formatRate(tel?.netRxBps ?? 0, loc)}`}
        />
        <Stat
          icon={
            power?.charging ? (
              <BatteryCharging size={12} />
            ) : (
              <BatteryMedium size={12} />
            )
          }
          label={power?.charging ? t("system.charging") : t("system.battery")}
          value={
            power?.hasBattery && power.percent !== null
              ? t("system.pct", { pct: power.percent })
              : t("system.noBattery")
          }
          {...(power?.hasBattery && power.percent !== null
            ? { meter: power.percent }
            : {})}
        />
      </div>

      <div className="flex items-center gap-2">
        <IconButton
          size="sm"
          label={volume?.muted ? t("system.unmute") : t("system.mute")}
          onClick={() =>
            run(commands.setVolumeMuted(!(volume?.muted ?? false)))
          }
        >
          {volume?.muted ? <VolumeX size={15} /> : <Volume2 size={15} />}
        </IconButton>
        <input
          type="range"
          className="cova-range flex-1"
          aria-label={t("system.volume")}
          min={0}
          max={100}
          value={level}
          style={{ "--fill": `${level}%` } as CSSProperties}
          onClick={(e) => e.stopPropagation()}
          onChange={(e) =>
            run(commands.setVolume(Number(e.target.value) / 100))
          }
        />
        <span className="text-muted w-8 text-right text-[11px] tabular-nums">
          {level}
        </span>
        <IconButton
          size="sm"
          active={mic?.muted ?? false}
          label={mic?.muted ? t("system.micUnmute") : t("system.micMute")}
          onClick={() => run(commands.setMicMuted(!(mic?.muted ?? false)))}
        >
          {mic?.muted ? <MicOff size={15} /> : <Mic size={15} />}
        </IconButton>
      </div>

      {bright !== null && (
        <div className="flex items-center gap-2">
          <span
            className="text-muted flex h-7 w-7 items-center justify-center"
            aria-hidden
          >
            <Sun size={15} />
          </span>
          <input
            type="range"
            className="cova-range flex-1"
            aria-label={t("system.brightness")}
            min={0}
            max={100}
            value={bright}
            style={{ "--fill": `${bright}%` } as CSSProperties}
            onClick={(e) => e.stopPropagation()}
            onChange={(e) =>
              run(commands.setBrightness(Number(e.target.value) / 100))
            }
          />
          <span className="text-muted w-8 text-right text-[11px] tabular-nums">
            {bright}
          </span>
          <span className="w-7" aria-hidden />
        </div>
      )}

      <div className="flex items-center gap-1.5 text-[11px]">
        <span className="text-muted mr-1">{t("system.output")}</span>
        {outputs.map((d) => (
          <button
            key={d.id}
            type="button"
            aria-pressed={d.isDefault}
            disabled={!canSwitchOutput && !d.isDefault}
            title={canSwitchOutput ? undefined : t("system.outputLocked")}
            onClick={(e) => {
              e.stopPropagation();
              run(commands.setOutput(d.id));
            }}
            className={`truncate rounded-full px-2.5 py-1 transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
              d.isDefault
                ? "bg-[var(--island-fg)] text-black"
                : "bg-faint hover:text-[var(--island-fg)]"
            }`}
          >
            {d.name}
          </button>
        ))}
        <span className="text-muted ml-auto">
          {native ? t("system.realTelemetry") : t("system.demoTelemetry")}
        </span>
      </div>
    </div>
  );
}
