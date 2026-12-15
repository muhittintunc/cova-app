import type { FocusState } from "../../ipc/bindings/FocusState";
import type { Shape } from "../../lib/motion";
import { TOP_OFFSET } from "../../lib/motion";
import { focusProgress } from "../../stores/productivity";

/** Çizgi kalınlığı ve adanın dışında bırakılan pay (px). */
const STROKE = 2;
const GAP = 3;

/**
 * Yuvarlak köşeli dikdörtgenin üst ortasından başlayıp saat yönünde dönen yolu.
 * İlerleme çizgisi böylece adanın tepesinden başlar.
 */
export function roundedRectPath(w: number, h: number, r: number): string {
  const rr = Math.max(0, Math.min(r, w / 2, h / 2));
  const cx = w / 2;
  return [
    `M ${cx} 0`,
    `H ${w - rr}`,
    `A ${rr} ${rr} 0 0 1 ${w} ${rr}`,
    `V ${h - rr}`,
    `A ${rr} ${rr} 0 0 1 ${w - rr} ${h}`,
    `H ${rr}`,
    `A ${rr} ${rr} 0 0 1 0 ${h - rr}`,
    `V ${rr}`,
    `A ${rr} ${rr} 0 0 1 ${rr} 0`,
    "Z",
  ].join(" ");
}

/**
 * Pomodoro çalışırken adanın çevresinde dönen ince ilerleme çizgisi (§8.C).
 * `stroke-dashoffset` ile çizilir; tıklamayı engellemez.
 */
export function ProgressBorder({
  shape,
  focus,
}: {
  shape: Shape;
  focus: FocusState;
}) {
  if (focus.phase === "idle") return null;
  const progress = focusProgress(focus);
  const w = shape.width + GAP * 2;
  const h = shape.height + GAP * 2;
  const color = focus.paused
    ? "var(--island-muted)"
    : focus.phase === "break"
      ? "#2dd4bf"
      : "var(--accent, #7c5cff)";
  return (
    <svg
      aria-hidden
      data-testid="progress-border"
      data-phase={focus.phase}
      data-progress={progress.toFixed(3)}
      className="pointer-events-none absolute left-1/2 overflow-visible"
      width={w}
      height={h}
      style={{
        top: TOP_OFFSET - GAP,
        transform: "translateX(-50%)",
        transition: "width 320ms ease, height 320ms ease",
      }}
    >
      <path
        d={roundedRectPath(w, h, shape.radius + GAP)}
        fill="none"
        stroke="var(--island-faint)"
        strokeWidth={STROKE}
      />
      <path
        d={roundedRectPath(w, h, shape.radius + GAP)}
        fill="none"
        stroke={color}
        strokeWidth={STROKE}
        strokeLinecap="round"
        pathLength={1}
        strokeDasharray="1"
        strokeDashoffset={1 - progress}
        style={{ transition: "stroke-dashoffset 1s linear, stroke 300ms ease" }}
      />
    </svg>
  );
}
