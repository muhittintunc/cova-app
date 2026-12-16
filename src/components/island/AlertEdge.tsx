import type { AlertLevel } from "../../ipc/bindings/AlertLevel";
import type { Anchor, Shape } from "../../lib/motion";
import { anchoredStyle, borderRadiusCss, cornersFor } from "../../lib/motion";

/** Uyarı seviyesine göre kenar ışığının rengi. */
export const EDGE_COLOR: Record<Exclude<AlertLevel, "none">, string> = {
  amber: "#f5a524",
  red: "#f43f5e",
};

/**
 * Claude kullanımı uyarı eşiğini geçince adanın çevresinde ince ışık (§8.A):
 * %80 üstü sabit amber, %95 üstü nefes alan kırmızı. Tıklamayı engellemez.
 * Mağara kemerinin biçimini izler.
 */
export function AlertEdge({
  shape,
  anchor,
  level,
}: {
  shape: Shape;
  anchor: Anchor;
  level: AlertLevel;
}) {
  if (level === "none") return null;
  const color = EDGE_COLOR[level];
  return (
    <div
      aria-hidden
      data-testid="alert-edge"
      data-level={level}
      className={`pointer-events-none absolute ${level === "red" ? "breathe" : ""}`}
      style={{
        ...anchoredStyle(anchor, 2),
        width: shape.width + 4,
        height: shape.height + 4,
        borderRadius: borderRadiusCss(cornersFor(shape, anchor.edge, 2)),
        transform: "translateX(-50%)",
        boxShadow: `0 0 0 1.5px ${color}, 0 0 14px 2px ${color}`,
        transition:
          "width 320ms ease, height 320ms ease, border-radius 320ms ease, box-shadow 400ms ease",
      }}
    />
  );
}
