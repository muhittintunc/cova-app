import { motion } from "motion/react";
import type { Anchor, Shape } from "../../lib/motion";
import { anchoredStyle } from "../../lib/motion";

/** Medya çalarken kapsülün arkasında palet renginde yumuşak ışık (temaya göre şiddet). */
export function AmbientGlow({
  shape,
  anchor,
  on,
}: {
  shape: Shape;
  anchor: Anchor;
  on: boolean;
}) {
  return (
    <motion.div
      aria-hidden
      className="pointer-events-none absolute"
      style={{ ...anchoredStyle(anchor, 4), x: "-50%" }}
      initial={false}
      animate={{
        width: shape.width * 0.92,
        height: shape.height + 14,
        opacity: on ? 1 : 0,
      }}
      transition={{ duration: 0.6 }}
    >
      <div
        className="h-full w-full"
        style={{
          background:
            "radial-gradient(closest-side, var(--tint-a), transparent)",
          filter: "blur(18px)",
          opacity: "var(--glow-opacity)",
        }}
      />
    </motion.div>
  );
}
