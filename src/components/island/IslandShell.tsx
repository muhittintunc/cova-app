/**
 * Adanın kendisi: görev çubuğunun çizgisinden bakan simsiyah bir kabartı ("kenardan
 * bakan yaratık", ARCHITECTURE.md §26); mod değişince yay animasyonuyla tabandan
 * yukarı doğru büyür (§9, §25). Odak bloğu sürerken ilerleme, gözlerin çevresindeki
 * ince halkadadır; dosya sürüklenince kenarda patiler belirir. Alt kenarda tabandan yukarı doğru açılır; Rust'ın
 * bildirdiği ağız konumuna (`island://placement`) yatayda hizalanır. Görünen sınırı
 * Rust'a bildirir; tıklama geçişi bu dikdörtgene göre açılıp kapanır.
 *
 * Yatay sürükleme: kemerin tepesindeki ince tutamaç ya da Alt + sürükle. Arayüz
 * yalnızca başlatır ve bitirir; imleci Rust okur, pencereyi taşır, sol/orta/sağda
 * mıknatıslar ve bırakınca konumu kaydeder.
 *
 * Faz 2: genişlik ölçeği (Ayarlar > Genel), fare tekerleğiyle ses (Shift ile
 * parlaklık), 1,5 sn'lik HUD ve tam ekran politikası. Ada gizlendiğinde bile
 * mikrofon/kamera noktaları görünür kalır.
 */
import { AnimatePresence, motion } from "motion/react";
import {
  type PointerEvent as ReactPointerEvent,
  type WheelEvent,
  useEffect,
  useRef,
} from "react";
import { useTranslation } from "react-i18next";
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
  anchoredStyle,
  borderRadiusCss,
  clampScale,
  cornersFor,
  frameSize,
  hitRegion,
  islandCenterX,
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
import { CreaturePaws, PeekEqualizer } from "./Creature";
import { PrivacyDots } from "./PrivacyDots";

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

/**
 * Yatay sürükleme. `pointerdown` Rust'a sürüklemeyi başlatır; pencere imleçle
 * birlikte kaydığı için hareketi Rust izler (`window.rs::pump_drag`). Arayüz
 * hareketleri kare başına bir kez iletir ve bırakınca bitirir. Sürüklemenin
 * ardından gelen tıklama yutulur ki ada açılmasın.
 */
function useHorizontalDrag() {
  const dragging = useRef(false);
  const moved = useRef(false);
  const frame = useRef<number | null>(null);

  const end = () => {
    if (!dragging.current) return;
    dragging.current = false;
    if (frame.current !== null) {
      window.cancelAnimationFrame(frame.current);
      frame.current = null;
    }
    run(commands.dragEnd());
  };

  return {
    /** Sürükleme sonrası gelen tıklamayı yutmak için: true dönerse tıklama sayılmaz. */
    consumeClick: () => {
      const was = moved.current;
      moved.current = false;
      return was;
    },
    start: (e: ReactPointerEvent<HTMLElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      dragging.current = true;
      moved.current = false;
      e.currentTarget.setPointerCapture(e.pointerId);
      run(commands.dragStart());
    },
    move: () => {
      if (!dragging.current) return;
      moved.current = true;
      if (frame.current !== null) return;
      frame.current = window.requestAnimationFrame(() => {
        frame.current = null;
        if (dragging.current) run(commands.dragMove());
      });
    },
    end,
  };
}

export function IslandShell() {
  const mode = useIslandStore((s) => s.machine.mode);
  const layout = useIslandStore((s) => s.layout);
  const send = useIslandStore((s) => s.send);
  const playing = useDataStore((s) => s.media?.status === "playing");
  const alert = useDataStore((s) => s.ai?.alert ?? "none");
  const visibility = useDataStore((s) => s.visibility.state);
  const scale = clampScale(useDataStore((s) => s.settings?.general.widthScale));
  const autoHide = useDataStore((s) => s.settings?.general.autoHide ?? false);
  const placement = useIslandStore((s) => s.placement);
  const hovering = useIslandStore((s) => s.pointer.inside);
  const dragActive = useIslandStore((s) => s.machine.dragActive);
  const focus = useProductivityStore((s) => s.focus);
  const quiet = useDataStore(
    (s) => s.settings?.focus.quietDuringFocus ?? false,
  );
  // "Rahatsız Etmeyin": odak sürerken Cova bildirimleri susar; odağın kendi
  // bitiş bildirimi (ve mola bitişi) yine gösterilir.
  const notification =
    quiet &&
    focus.phase === "focus" &&
    layout.notification?.kind.type !== "focus_finished"
      ? null
      : layout.notification;
  const shape = shapeFor(mode, notification !== null, autoHide);
  const edge = placement.edge;
  const frame = frameSize(scale);
  const anchor = { cx: islandCenterX(shape, placement, scale), edge };
  const isLine = shape.height < 8;
  const drag = useHorizontalDrag();
  const onWheel = useWheelAdjust();
  const hidden = visibility === "hidden";
  const { t } = useTranslation();

  useHoverIntent();

  // Hedef boyutu bildir. Büyürken hedef büyük olduğundan animasyon boyunca
  // kapsülün tamamı tıklanabilir kalır. Tam ekranda Rust pencereyi zaten
  // tıklama geçirir tutar; bölge yine de güncel kalır.
  useEffect(() => {
    run(commands.setHitRegion(hitRegion(shape, scale, placement)));
  }, [shape, scale, placement]);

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
        data-edge={edge}
        className="absolute top-0 left-0"
        style={{
          width: frame.width,
          height: frame.height,
          transform: scale === 1 ? undefined : `scale(${scale})`,
          transformOrigin: "0 0",
          opacity: hidden ? 0 : 1,
          pointerEvents: visibility === "visible" ? undefined : "none",
          transition: "opacity 180ms ease-out",
        }}
      >
        <AmbientGlow
          shape={shape}
          anchor={anchor}
          on={playing && mode !== "idle"}
        />
        <AlertEdge shape={shape} anchor={anchor} level={alert} />
        <motion.div
          data-testid="island"
          data-mode={mode}
          data-quiet={notification !== layout.notification}
          data-edge={edge}
          data-shape={isLine ? "line" : "cave"}
          data-hover={hovering}
          data-dragging={placement.dragging}
          data-mouth={dragActive ? "open" : "closed"}
          className="island-surface cave absolute overflow-hidden"
          style={{
            ...anchoredStyle(anchor),
            x: "-50%",
            // Alt kenarda tabandan yukarı, üst kenarda tepeden aşağı açılır.
            transformOrigin: edge === "bottom" ? "50% 100%" : "50% 0%",
          }}
          initial={false}
          animate={{
            left: anchor.cx,
            width: shape.width,
            height: shape.height,
            borderRadius: borderRadiusCss(cornersFor(shape, edge)),
          }}
          transition={mode === "expanded" ? SPRING_GROW : SPRING_SHRINK}
          onPointerDown={(e) => {
            if (e.altKey) drag.start(e);
          }}
          onPointerMove={drag.move}
          onPointerUp={drag.end}
          onLostPointerCapture={drag.end}
          onClick={() => {
            if (drag.consumeClick()) return;
            if (mode !== "expanded") send("click");
          }}
          onWheel={onWheel}
        >
          <div className="cave-glow" aria-hidden />
          {!isLine && (
            <div
              data-testid="cave-handle"
              className="cave-handle"
              role="separator"
              aria-orientation="vertical"
              aria-label={t("island.move")}
              title={t("island.move")}
              onPointerDown={drag.start}
              onClick={(e) => {
                e.stopPropagation();
              }}
            />
          )}
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.div
              key={contentKey}
              className="relative h-full w-full"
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
              ) : isLine ? null : (
                <IdleView layout={layout} />
              )}
            </motion.div>
          </AnimatePresence>
        </motion.div>
        {dragActive && (
          <CreaturePaws cx={anchor.cx} width={shape.width} edge={edge} />
        )}
        {playing && mode === "idle" && !isLine && notification === null && (
          <PeekEqualizer
            style={{
              left: anchor.cx + shape.width / 2 + 4,
              ...(edge === "bottom" ? { bottom: 2 } : { top: TOP_OFFSET + 2 }),
            }}
          />
        )}
        <HudOverlay
          position={
            edge === "bottom"
              ? { left: anchor.cx, bottom: shape.height + 8 }
              : { left: anchor.cx, top: TOP_OFFSET + shape.height + 8 }
          }
          suppressed={mode === "expanded" || hidden}
        />
      </div>
      {hidden && (
        // Ada gizliyken de mikrofon/kamera kullanımı her zaman gösterilir (§8.D).
        <div
          data-testid="privacy-standalone"
          className="island-surface pointer-events-none absolute rounded-full px-2 py-1.5"
          style={{
            left: anchor.cx * scale,
            transform: "translateX(-50%)",
            ...(edge === "bottom" ? { bottom: 4 } : { top: TOP_OFFSET * scale }),
          }}
          hidden={!layout.privacy.mic && !layout.privacy.camera}
        >
          <PrivacyDots dot={layout.privacy} />
        </div>
      )}
    </div>
  );
}
