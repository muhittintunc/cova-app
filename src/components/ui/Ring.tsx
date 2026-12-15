import type { ReactNode } from "react";
import { clamp } from "../../lib/format";

interface Props {
  /** 0–100 */
  value: number;
  size: number;
  stroke?: number;
  color: string;
  label: string;
  children?: ReactNode;
}

/** Dairesel ilerleme halkası (AI kullanımı). */
export function Ring({
  value,
  size,
  stroke = 3,
  color,
  label,
  children,
}: Props) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const offset = c * (1 - clamp(value, 0, 100) / 100);
  return (
    <div
      className="relative grid place-items-center"
      style={{ width: size, height: size }}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value)}
    >
      <svg width={size} height={size} className="-rotate-90">
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke="var(--island-faint)"
          strokeWidth={stroke}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={c}
          strokeDashoffset={offset}
          style={{ transition: "stroke-dashoffset 600ms ease" }}
        />
      </svg>
      {children !== undefined && (
        <div className="absolute inset-0 grid place-items-center">
          {children}
        </div>
      )}
    </div>
  );
}
