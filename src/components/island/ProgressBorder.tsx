import type { FocusState } from "../../ipc/bindings/FocusState";
import type { Anchor, Corners, Shape } from "../../lib/motion";
import { anchoredStyle, cornersFor } from "../../lib/motion";
import { focusProgress } from "../../stores/productivity";

/** Çizgi kalınlığı ve adanın dışında bırakılan pay (px). */
const STROKE = 2;
const GAP = 3;

/**
 * Eliptik köşeli dikdörtgen (mağara kemeri) için aynı yol: üst ortadan başlar,
 * saat yönünde döner. Köşe yarıçapları kenarlara sığacak biçimde kırpılır.
 */
export function cavePath(w: number, h: number, c: Corners): string {
  const fit = (r: { rx: number; ry: number }) => ({
    rx: Math.max(0, Math.min(r.rx, w / 2)),
    ry: Math.max(0, Math.min(r.ry, h)),
  });
  const tl = fit(c.tl);
  const tr = fit(c.tr);
  const br = fit(c.br);
  const bl = fit(c.bl);
  // Bir kenardaki iki köşenin dikey yarıçapları toplamı yüksekliği aşmamalı.
  const kLeft = Math.min(1, h / Math.max(1e-6, tl.ry + bl.ry));
  const kRight = Math.min(1, h / Math.max(1e-6, tr.ry + br.ry));
  tl.ry *= kLeft;
  bl.ry *= kLeft;
  tr.ry *= kRight;
  br.ry *= kRight;
  const cx = w / 2;
  const a = (r: { rx: number; ry: number }, x: number, y: number) =>
    `A ${String(r.rx)} ${String(r.ry)} 0 0 1 ${String(x)} ${String(y)}`;
  return [
    `M ${String(cx)} 0`,
    `H ${String(w - tr.rx)}`,
    a(tr, w, tr.ry),
    `V ${String(h - br.ry)}`,
    a(br, w - br.rx, h),
    `H ${String(bl.rx)}`,
    a(bl, 0, h - bl.ry),
    `V ${String(tl.ry)}`,
    a(tl, tl.rx, 0),
    "Z",
  ].join(" ");
}

/**
 * Pomodoro çalışırken adanın çevresinde dönen ince ilerleme çizgisi (§8.C).
 * `stroke-dashoffset` ile çizilir; tıklamayı engellemez.
 */
export function ProgressBorder({
  shape,
  anchor,
  focus,
}: {
  shape: Shape;
  anchor: Anchor;
  focus: FocusState;
}) {
  if (focus.phase === "idle") return null;
  const progress = focusProgress(focus);
  const w = shape.width + GAP * 2;
  const h = shape.height + GAP * 2;
  const path = cavePath(w, h, cornersFor(shape, anchor.edge, GAP));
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
      className="pointer-events-none absolute overflow-visible"
      width={w}
      height={h}
      style={{
        ...anchoredStyle(anchor, GAP),
        transform: "translateX(-50%)",
        transition: "width 320ms ease, height 320ms ease",
      }}
    >
      <path
        d={path}
        fill="none"
        stroke="var(--island-faint)"
        strokeWidth={STROKE}
      />
      <path
        d={path}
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
