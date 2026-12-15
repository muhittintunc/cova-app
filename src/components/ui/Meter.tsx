import { clamp } from "../../lib/format";

interface Props {
  /** 0–100 */
  value: number;
  tone?: "accent" | "amber" | "red";
  label: string;
}

const TONES = {
  accent: "var(--accent)",
  amber: "#f5a524",
  red: "#f43f5e",
} as const;

export function Meter({ value, tone = "accent", label }: Props) {
  const v = clamp(value, 0, 100);
  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(v)}
      className="bg-faint h-1.5 w-full overflow-hidden rounded-full"
    >
      <div
        className="h-full rounded-full transition-[width] duration-500"
        style={{ width: `${v}%`, background: TONES[tone] }}
      />
    </div>
  );
}
