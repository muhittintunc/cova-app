import { Pause, Play, SkipBack, SkipForward } from "lucide-react";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import { commands } from "../../ipc/commands";
import { formatClock, livePosition } from "../../lib/format";
import { useNow } from "../../lib/hooks";
import { useDataStore } from "../../stores/data";
import { Artwork } from "./Artwork";

export function MediaPanel() {
  const { t } = useTranslation();
  const media = useDataStore((s) => s.media);
  const playing = media?.status === "playing";
  const now = useNow(500, playing);

  if (!media) {
    return (
      <p className="text-muted py-10 text-center text-sm">
        {t("media.nothing")}
      </p>
    );
  }

  const pos = livePosition(media, now);
  const pct = media.durationMs > 0 ? (pos / media.durationMs) * 100 : 0;

  return (
    <div className="flex items-center gap-4">
      <Artwork media={media} size={96} radius={16} />
      <div className="min-w-0 flex-1">
        <p className="truncate text-base font-semibold">{media.title}</p>
        <p className="text-muted truncate text-sm">{media.artist}</p>
        <p className="text-muted truncate text-xs">
          {t("media.from", { app: media.sourceApp })}
        </p>

        <div className="mt-3 flex items-center gap-2 text-[11px] tabular-nums">
          <span className="text-muted w-9 text-right">{formatClock(pos)}</span>
          <input
            type="range"
            className="cova-range flex-1"
            aria-label={t("media.seek")}
            min={0}
            max={media.durationMs}
            step={1000}
            value={pos}
            disabled={!media.caps.canSeek}
            style={{ "--fill": `${pct}%` } as CSSProperties}
            onClick={(e) => e.stopPropagation()}
            onChange={(e) => {
              run(
                commands.media({
                  type: "seek_to",
                  position_ms: Number(e.target.value),
                }),
              );
            }}
          />
          <span className="text-muted w-9">
            {formatClock(media.durationMs)}
          </span>
        </div>

        <div className="mt-2 flex items-center justify-center gap-3">
          <IconButton
            label={t("media.previous")}
            disabled={!media.caps.canPrevious}
            onClick={() => run(commands.media({ type: "previous" }))}
          >
            <SkipBack size={18} />
          </IconButton>
          <IconButton
            size="lg"
            label={playing ? t("media.pause") : t("media.play")}
            disabled={!media.caps.canPlayPause}
            onClick={() => run(commands.media({ type: "toggle_play_pause" }))}
          >
            {playing ? <Pause size={22} /> : <Play size={22} />}
          </IconButton>
          <IconButton
            label={t("media.next")}
            disabled={!media.caps.canNext}
            onClick={() => run(commands.media({ type: "next" }))}
          >
            <SkipForward size={18} />
          </IconButton>
        </div>
      </div>
    </div>
  );
}
