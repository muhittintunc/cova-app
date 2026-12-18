/**
 * "Kenardan bakan yaratık" (16 Aralık 2026, ARCHITECTURE.md §26). Ada görev
 * çubuğunun çizgisinden kafasını uzatan simsiyah bir kabartıdır; burası onun
 * içindeki karanlıktan bakan iki gözü ve çevresindeki küçük işaretleri çizer.
 *
 * Gözler duruma tepki verir:
 * - Beklemede sıcak kırık beyaz; 6–10 sn'de bir kırpılır, imleç yaklaşınca göz
 *   bebekleri ona döner (yön Rust'tan `PointerState.gaze` ile gelir).
 * - Müzik çalarken albüm kapağının baskın renginde (`--tint-a`) parlar.
 * - Claude kullanımı %80 üstünde kehribar, %95 üstünde nefes alan kırmızı.
 * - Mikrofon açıkken gözün yanında minik kırmızı nokta (kamera: yeşil).
 * - Odak bloğu sürerken gözlerin çevresinde ince ilerleme halkası.
 */
import { type CSSProperties, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AlertLevel } from "../../ipc/bindings/AlertLevel";
import type { DockEdge } from "../../ipc/bindings/DockEdge";
import type { FocusState } from "../../ipc/bindings/FocusState";
import type { Gaze } from "../../ipc/bindings/Gaze";
import type { PrivacyDot } from "../../ipc/bindings/PrivacyDot";
import { useDataStore } from "../../stores/data";
import { useIslandStore } from "../../stores/island";
import { focusProgress, useProductivityStore } from "../../stores/productivity";

export type EyeTone = "calm" | "music" | "warn" | "critical";

/** Gözlerin rengi; Claude uyarısı müzikten önce gelir. */
export function eyeTone(alert: AlertLevel, playing: boolean): EyeTone {
  if (alert === "red") return "critical";
  if (alert === "amber") return "warn";
  return playing ? "music" : "calm";
}

export const EYE_COLOR: Record<EyeTone, string> = {
  calm: "#fff1d6",
  music: "var(--tint-a, #7c5cff)",
  warn: "#ffb547",
  critical: "#ff4d4d",
};

/** Bir sonraki göz kırpmasına kadar beklenen süre: 6–10 sn arası, rastgele. */
export function nextBlinkMs(random: () => number = Math.random): number {
  return 6000 + Math.floor(random() * 4000);
}

const BLINK_MS = 130;

/** Gözler doğal aralıklarla kırpılır; azaltılmış harekette kırpılmaz. */
export function useBlink(enabled: boolean): boolean {
  const [closed, setClosed] = useState(false);
  useEffect(() => {
    if (!enabled) return;
    let open: number | undefined;
    let next: number | undefined;
    const schedule = () => {
      next = window.setTimeout(() => {
        setClosed(true);
        open = window.setTimeout(() => {
          setClosed(false);
          schedule();
        }, BLINK_MS);
      }, nextBlinkMs());
    };
    schedule();
    return () => {
      window.clearTimeout(next);
      window.clearTimeout(open);
      setClosed(false);
    };
  }, [enabled]);
  return closed;
}

// Çizim alanı: 36×20 birim. 18 Aralık 2026: gözler ~%35 büyütüldü ve yarım daire
// mağara ağzının ortasına oturacak biçimde yerleştirildi.
const VIEW_W = 36;
const VIEW_H = 20;
const EYE_DX = 7.5;
const EYE_RX = 4;
const EYE_RY = 4.9;
const PUPIL_R = 1.85;
/** Göz bebeğindeki parlak ışık noktası: gözü canlı ve belirgin gösterir. */
const GLINT_R = 0.65;
// En uç bakışta (±2 adım) bebek gözün içinde kalır: 2 × 1.05 + 1.85 ≤ 4.
const PUPIL_SHIFT_X = 1.05;
const PUPIL_SHIFT_Y = 0.8;

/** Odak halkası: gözlerin çevresinde yuvarlak köşeli ince bir çizgi. */
function FocusRing({ focus, eyeY }: { focus: FocusState; eyeY: number }) {
  if (focus.phase === "idle") return null;
  const progress = focusProgress(focus);
  const color = focus.paused
    ? "var(--island-muted)"
    : focus.phase === "break"
      ? "#2dd4bf"
      : "var(--accent, #8b7bff)";
  const box = { x: 3, y: eyeY - 6.5, width: 30, height: 13, rx: 6.5 };
  return (
    <g
      data-testid="focus-ring"
      data-phase={focus.phase}
      data-progress={progress.toFixed(3)}
    >
      <rect
        {...box}
        fill="none"
        stroke="var(--island-faint)"
        strokeWidth={1.1}
      />
      <rect
        {...box}
        fill="none"
        stroke={color}
        strokeWidth={1.1}
        strokeLinecap="round"
        pathLength={1}
        strokeDasharray="1"
        strokeDashoffset={1 - progress}
        style={{ transition: "stroke-dashoffset 1s linear, stroke 300ms ease" }}
      />
    </g>
  );
}

export function CreatureEyes({
  edge,
  privacy,
  size = 1,
}: {
  edge: DockEdge;
  privacy: PrivacyDot;
  /** Çizim ölçeği (kompakt ve boşta aynı göz boyutu: 1). */
  size?: number;
}) {
  const { t } = useTranslation();
  const playing = useDataStore((s) => s.media?.status === "playing");
  const alert = useDataStore((s) => s.ai?.alert ?? "none");
  const reduced = useDataStore(
    (s) => s.settings?.general.reducedMotion ?? false,
  );
  const gaze: Gaze | null = useIslandStore((s) => s.pointer.gaze ?? null);
  const focus = useProductivityStore((s) => s.focus);
  const blink = useBlink(!reduced);
  const tone = eyeTone(alert, playing);
  const color = EYE_COLOR[tone];
  const bottom = edge === "bottom";
  const eyeY = bottom ? 11 : 9;
  const gx = (gaze?.x ?? 0) * PUPIL_SHIFT_X;
  const gy = (gaze?.y ?? 0) * PUPIL_SHIFT_Y;
  const cx = VIEW_W / 2;

  return (
    <svg
      data-testid="creature-eyes"
      data-tone={tone}
      data-blink={blink ? "closed" : "open"}
      data-gaze={gaze === null ? "center" : `${String(gaze.x)},${String(gaze.y)}`}
      width={VIEW_W * size}
      height={VIEW_H * size}
      viewBox={`0 0 ${String(VIEW_W)} ${String(VIEW_H)}`}
      className={`creature-eyes block shrink-0 overflow-visible ${
        tone === "critical" ? "breathe" : ""
      }`}
      style={{ ["--eye" as string]: color }}
      role="img"
      aria-label={t(`creature.${tone}`)}
    >
      <FocusRing focus={focus} eyeY={eyeY} />
      {[-EYE_DX, EYE_DX].map((dx) => (
        <g
          key={dx}
          className="creature-eye"
          style={{
            transformOrigin: `${String(cx + dx)}px ${String(eyeY)}px`,
            transform: blink ? "scaleY(0.12)" : undefined,
          }}
        >
          <ellipse cx={cx + dx} cy={eyeY} rx={EYE_RX} ry={EYE_RY} fill={color} />
          <circle
            className="creature-pupil"
            cx={cx + dx}
            cy={eyeY}
            r={PUPIL_R}
            fill="#0b0b10"
            style={{ transform: `translate(${String(gx)}px, ${String(gy)}px)` }}
          />
          <circle
            className="creature-pupil creature-glint"
            cx={cx + dx + 0.7}
            cy={eyeY - 0.8}
            r={GLINT_R}
            fill="#ffffff"
            style={{ transform: `translate(${String(gx)}px, ${String(gy)}px)` }}
          />
        </g>
      ))}
      {privacy.mic && (
        <circle
          data-testid="creature-mic"
          cx={cx + EYE_DX + 6.5}
          cy={eyeY - 4.5}
          r={1.4}
          fill="#ef4444"
        >
          <title>{t("creature.mic")}</title>
        </circle>
      )}
      {privacy.camera && (
        <circle
          data-testid="creature-camera"
          cx={cx - EYE_DX - 6.5}
          cy={eyeY - 4.5}
          r={1.4}
          fill="#22c55e"
        >
          <title>{t("creature.camera")}</title>
        </circle>
      )}
    </svg>
  );
}

/** Kabartının hemen yanında 3 çubuklu mikro ses dalgası (boşta müzik çalarken). */
export function PeekEqualizer({ style }: { style: CSSProperties }) {
  return (
    <div
      aria-hidden
      data-testid="peek-equalizer"
      className="pointer-events-none absolute flex h-2.5 items-end gap-[1.5px]"
      style={style}
    >
      {[0, 1, 2].map((i) => (
        <span
          key={i}
          className="eq-bar block w-[2px] rounded-full"
          style={{
            height: "100%",
            background: "var(--tint-a)",
            boxShadow: "0 0 4px var(--tint-a)",
            animationDelay: `${String(i * 0.16)}s`,
          }}
        />
      ))}
    </div>
  );
}

/**
 * Dosya sürüklenirken kabartının iki yanında beliren çizgi film patileri: yaratık
 * görev çubuğunun kenarına tutunup yuvayı açar.
 */
export function CreaturePaws({
  cx,
  width,
  edge,
}: {
  cx: number;
  width: number;
  edge: DockEdge;
}) {
  const paw = (side: -1 | 1) => (
    <svg
      key={side}
      width={14}
      height={8}
      viewBox="0 0 14 8"
      className="creature-paw pointer-events-none absolute"
      data-side={side < 0 ? "left" : "right"}
      style={{
        left: cx + side * (width / 2 + 3) - 7,
        ...(edge === "bottom"
          ? { bottom: 0 }
          : { top: 0, transform: "scaleY(-1)" }),
      }}
    >
      <path
        d="M1 8 C1 3.5 3.5 1.2 7 1.2 C10.5 1.2 13 3.5 13 8 Z"
        fill="#050507"
        stroke="rgb(255 255 255 / 0.14)"
        strokeWidth={0.8}
      />
      {[4, 7, 10].map((x) => (
        <circle key={x} cx={x} cy={3.4} r={0.9} fill="rgb(255 255 255 / 0.22)" />
      ))}
    </svg>
  );
  return (
    <div data-testid="creature-paws" aria-hidden>
      {paw(-1)}
      {paw(1)}
    </div>
  );
}
