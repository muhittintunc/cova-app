/**
 * Ses ve parlaklık katmanı (ARCHITECTURE.md §8.E). Rust `system://hud` gönderdiğinde
 * adanın yanında 1,5 sn görünür: alt kenarda adanın üstünde, üst kenarda altında. Hangi değişimlerin katman açacağı (yalnızca
 * Cova'dan / her değişimde / kapalı) Rust'taki `HudGate` tarafından belirlenir;
 * ada genişlemişken panelde zaten kaydırıcı olduğu için katman gösterilmez.
 */
import { Sun, Volume2, VolumeX } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { HudEvent } from "../../ipc/bindings/HudEvent";
import { FADE } from "../../lib/motion";
import { useDataStore } from "../../stores/data";

export const HUD_MS = 1500;

export function HudOverlay({
  position,
  suppressed,
}: {
  /** Katmanın çerçevedeki konumu: yatay merkez ve `top` ya da `bottom`. */
  position: { left: number; top?: number; bottom?: number };
  suppressed: boolean;
}) {
  const { t } = useTranslation();
  const hud = useDataStore((s) => s.hud);
  // Süresi dolan olayın sıra numarası; zamanlayıcı geri çağırmasında yazılır.
  const [expired, setExpired] = useState(0);

  useEffect(() => {
    if (hud === null) return;
    const id = window.setTimeout(() => {
      setExpired(hud.seq);
    }, HUD_MS);
    return () => {
      window.clearTimeout(id);
    };
  }, [hud]);

  const shown: HudEvent | null =
    hud !== null && hud.seq !== expired ? hud.event : null;
  const visible = shown !== null && !suppressed;
  // Katman adanın içinden çıkıyormuş gibi gelir.
  const from = position.bottom === undefined ? -6 : 6;
  const pct = shown
    ? Math.round(Math.min(1, Math.max(0, shown.level)) * 100)
    : 0;
  const isVolume = shown?.kind === "volume";
  const label = isVolume ? t("hud.volume") : t("hud.brightness");

  return (
    <AnimatePresence>
      {visible && (
        <motion.div
          key="hud"
          role="status"
          aria-label={
            shown.muted ? `${label}: ${t("hud.muted")}` : `${label}: ${pct}`
          }
          data-testid="hud"
          className="island-surface pointer-events-none absolute flex items-center gap-2.5 rounded-full px-3.5 py-2"
          style={{ ...position, x: "-50%", width: 220 }}
          initial={{ opacity: 0, y: from, scale: 0.96 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: from, scale: 0.96 }}
          transition={FADE}
        >
          {isVolume ? (
            shown.muted ? (
              <VolumeX size={15} />
            ) : (
              <Volume2 size={15} />
            )
          ) : (
            <Sun size={15} />
          )}
          <div className="bg-faint h-1.5 flex-1 overflow-hidden rounded-full">
            <div
              className="h-full rounded-full"
              style={{
                width: shown.muted ? 0 : `${pct}%`,
                background:
                  "linear-gradient(90deg, var(--tint-a), var(--tint-b))",
                transition: "width 120ms ease-out",
              }}
            />
          </div>
          <span className="w-7 text-right text-[11px] tabular-nums">
            {shown.muted ? "–" : pct}
          </span>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
