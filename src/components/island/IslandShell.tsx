/**
 * Adanın kendisi: tek bir yuvarlak yüzey, mod değişince yay animasyonuyla boyut
 * değiştirir (ARCHITECTURE.md §9). Görünen sınırı Rust'a bildirir; tıklama geçişi
 * bu dikdörtgene göre açılıp kapanır.
 *
 * Faz 2: genişlik ölçeği (Ayarlar > Genel), fare tekerleğiyle ses (Shift ile
 * parlaklık), 1,5 sn'lik HUD ve tam ekran politikası. Ada gizlendiğinde bile
 * mikrofon/kamera noktaları görünür kalır.
 */
import { AnimatePresence, motion } from "motion/react";
import { type WheelEvent, useEffect, useRef } from "react";
import { run } from "../../app/bridge";
import { commands } from "../../ipc/commands";
import { wheelSteps } from "../../lib/format";
import {
  FADE,
  HOVER_IN_MS,
  HOVER_OUT_MS,
  SPRING_GROW,
  SPRING_SHRINK,
  TOP_OFFSET,
  clampScale,
  hitRegion,
  shapeFor,
} from "../../lib/motion";
import { useDataStore } from "../../stores/data";
import { useIslandStore } from "../../stores/island";
import { useProductivityStore } from "../../stores/productivity";
import { AlertEdge } from "./AlertEdge";
import { AmbientGlow } from "./AmbientGlow";
import { CompactView, IdleView } from "./CompactView";
import { ExpandedView } from "./ExpandedView";
import { HudOverlay } from "./HudOverlay";
import { NotificationCapsule } from "./NotificationCapsule";
import { PrivacyDots } from "./PrivacyDots";
import { ProgressBorder } from "./ProgressBorder";

/** Bir tekerlek çentiğinin değiştirdiği oran (%2). */
const WHEEL_STEP = 0.02;

/** Tekerlekle ses veya (Shift ile) parlaklık ayarı. */
function useWheelAdjust() {
  const pending = useRef(0);
  return (e: WheelEvent) => {
    const { steps, rest } = wheelSteps(pending.current, e.deltaY);
    pending.current = rest;
    if (steps === 0) return;
    const delta = steps * WHEEL_STEP;
    const hasBrightness = useDataStore.getState().brightness !== null;
    run(
      e.shiftKey && hasBrightness
        ? commands.adjustBrightness(delta)
        : commands.adjustVolume(delta),
    );
  };
}

/** İmleç gecikmeleri: içeride 150 ms kalınca açılır, dışarıda 400 ms kalınca kapanır. */
function useHoverIntent() {
  const inside = useIslandStore((s) => s.pointer.inside);
  const send = useIslandStore((s) => s.send);
  useEffect(() => {
    const id = window.setTimeout(
      () => {
        send(inside ? "pointer_settled_inside" : "pointer_settled_outside");
      },
      inside ? HOVER_IN_MS : HOVER_OUT_MS,
    );
    return () => {
      window.clearTimeout(id);
    };
  }, [inside, send]);
}

export function IslandShell() {
  const mode = useIslandStore((s) => s.machine.mode);
  const layout = useIslandStore((s) => s.layout);
  const send = useIslandStore((s) => s.send);
  const playing = useDataStore((s) => s.media?.status === "playing");
  const alert = useDataStore((s) => s.ai?.alert ?? "none");
  const visibility = useDataStore((s) => s.visibility.state);
  const scale = clampScale(useDataStore((s) => s.settings?.general.widthScale));
  const notification = layout.notification;
  const shape = shapeFor(mode, notification !== null);
  const onWheel = useWheelAdjust();
  const hidden = visibility === "hidden";
  const focus = useProductivityStore((s) => s.focus);

  useHoverIntent();

  // Hedef boyutu bildir. Büyürken hedef büyük olduğundan animasyon boyunca
  // kapsülün tamamı tıklanabilir kalır. Tam ekranda Rust pencereyi zaten
  // tıklama geçirir tutar; bölge yine de güncel kalır.
  useEffect(() => {
    run(commands.setHitRegion(hitRegion(shape, scale)));
  }, [shape, scale]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") send("dismiss");
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [send]);

  const contentKey =
    notification !== null && mode !== "expanded"
      ? `n-${notification.id}`
      : mode;

  return (
    <div className="relative h-full w-full">
      <div
        data-testid="island-frame"
        data-visibility={visibility}
        className="absolute inset-0"
        style={{
          transform: scale === 1 ? undefined : `scale(${scale})`,
          transformOrigin: "50% 0",
          opacity: hidden ? 0 : 1,
          pointerEvents: visibility === "visible" ? undefined : "none",
          transition: "opacity 180ms ease-out",
        }}
      >
        <AmbientGlow shape={shape} on={playing && mode !== "idle"} />
        <AlertEdge shape={shape} level={alert} />
        <ProgressBorder shape={shape} focus={focus} />
        <motion.div
          data-testid="island"
          data-mode={mode}
          className="island-surface absolute left-1/2 overflow-hidden"
          style={{ top: TOP_OFFSET, x: "-50%" }}
          initial={false}
          animate={{
            width: shape.width,
            height: shape.height,
            borderRadius: shape.radius,
          }}
          transition={mode === "expanded" ? SPRING_GROW : SPRING_SHRINK}
          onClick={() => {
            if (mode !== "expanded") send("click");
          }}
          onWheel={onWheel}
        >
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.div
              key={contentKey}
              className="h-full w-full"
              initial={{ opacity: 0, filter: "blur(4px)" }}
              animate={{ opacity: 1, filter: "blur(0px)" }}
              exit={{ opacity: 0, filter: "blur(4px)" }}
              transition={FADE}
            >
              {notification !== null && mode !== "expanded" ? (
                <NotificationCapsule n={notification} />
              ) : mode === "expanded" ? (
                <ExpandedView />
              ) : mode === "compact" ? (
                <CompactView layout={layout} />
              ) : (
                <IdleView layout={layout} />
              )}
            </motion.div>
          </AnimatePresence>
        </motion.div>
        <HudOverlay
          top={TOP_OFFSET + shape.height + 8}
          suppressed={mode === "expanded" || hidden}
        />
      </div>
      {hidden && (
        // Ada gizliyken de mikrofon/kamera kullanımı her zaman gösterilir (§8.D).
        <div
          data-testid="privacy-standalone"
          className="island-surface pointer-events-none absolute left-1/2 rounded-full px-2 py-1.5"
          style={{ top: TOP_OFFSET, transform: "translateX(-50%)" }}
          hidden={!layout.privacy.mic && !layout.privacy.camera}
        >
          <PrivacyDots dot={layout.privacy} />
        </div>
      )}
    </div>
  );
}
