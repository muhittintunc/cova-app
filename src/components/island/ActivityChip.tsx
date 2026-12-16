import { Cpu, Sparkles } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Activity } from "../../ipc/bindings/Activity";
import { ALERT_COLOR } from "../../modules/ai/AiPanel";
import { Artwork, Equalizer } from "../../modules/media/Artwork";
import { useDataStore } from "../../stores/data";
import { Ring } from "../ui/Ring";

/** Ultra kompakt moddaki bir yuvanın içeriği (hakemin seçtiği aktivite). */
export function ActivityChip({
  activity,
  side,
}: {
  activity: Activity;
  side: "leading" | "trailing";
}) {
  const { t } = useTranslation();
  const media = useDataStore((s) => s.media);
  const ai = useDataStore((s) => s.ai);
  const cpu = useDataStore((s) => s.telemetry?.cpuPct ?? 0);

  switch (activity.kind) {
    case "media_playing":
      return side === "leading" ? (
        <Artwork media={media} size={18} radius={5} />
      ) : (
        <Equalizer playing={media?.status === "playing"} />
      );
    case "ai_usage": {
      const pct =
        ai?.usages.find((u) => u.window === "session5h")?.usedPct ?? 0;
      return (
        <div className="flex items-center gap-1 text-[11px] font-medium tabular-nums">
          <Ring
            value={pct}
            size={16}
            stroke={2.5}
            color={ALERT_COLOR[ai?.alert ?? "none"]}
            label={t("ai.session")}
          />
          <span style={{ color: ALERT_COLOR[ai?.alert ?? "none"] }}>
            {t("ai.pct", { pct: Math.round(pct) })}
          </span>
        </div>
      );
    }
    case "ai_active":
      return (
        <div className="flex items-center gap-1 text-[11px]">
          <Sparkles size={13} className="text-accent pulse" />
          <span className="text-muted">{t("compact.aiActive")}</span>
        </div>
      );
    case "cpu_high":
      return (
        <div className="flex items-center gap-1 text-[11px] font-medium text-[#f5a524] tabular-nums">
          <Cpu size={12} />
          <span>{t("compact.cpuHigh", { pct: Math.round(cpu) })}</span>
        </div>
      );
  }
}
