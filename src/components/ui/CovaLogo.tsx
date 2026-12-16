/**
 * Cova logosu (16 Aralık 2026, §26): görev çubuğu çizgisinin üstünde koyu,
 * organik kemerli bir yarık; üst kenarına iki minik pati tutunmuş, içindeki
 * karanlıktan iki parlak, hafif çekik (kurnaz) göz bakar. Uygulama, tepsi ve
 * uzantı ikonları aynı geometriden `scripts/make-icons.py` ile üretilir; biçim
 * değişirse ikisi birlikte güncellenmelidir (64 birimlik tuval).
 */
import { useId } from "react";

/** Kemer: düz taban (y=56), tepe y=12. `make-icons.py` → `ARCH`. */
export const LOGO_ARCH = "M6 56 C6 26 17.96 12 32 12 C46.04 12 58 26 58 56 Z";
/** Çekik gözler (dış köşe yukarıda). `make-icons.py` → `EYES`. */
export const LOGO_EYES = [
  "M20.5 36.5 Q24.5 32.5 29 39.5 Q25.5 43 20.5 36.5 Z",
  "M43.5 36.5 Q39.5 32.5 35 39.5 Q38.5 43 43.5 36.5 Z",
] as const;
/** Patiler: kemerin üst kenarında, eğime göre döndürülmüş. */
export const LOGO_PAWS = [
  { cx: 19, cy: 17.2, angle: -35 },
  { cx: 45, cy: 17.2, angle: 35 },
] as const;

export function CovaLogo({
  size = 24,
  title,
  className,
}: {
  size?: number;
  /** Verilirse logo erişilebilir bir resim olur; yoksa süs sayılır. */
  title?: string;
  className?: string;
}) {
  const id = useId().replace(/:/g, "");
  const body = `cova-body-${id}`;
  const glow = `cova-glow-${id}`;
  const a11y =
    title === undefined
      ? { "aria-hidden": true as const }
      : { role: "img" as const, "aria-label": title };

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      className={className}
      data-testid="cova-logo"
      {...a11y}
    >
      {title !== undefined && <title>{title}</title>}
      <defs>
        <linearGradient id={body} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#1c1d28" />
          <stop offset="100%" stopColor="#030305" />
        </linearGradient>
        <radialGradient id={glow} cx="50%" cy="50%" r="50%">
          <stop offset="0%" stopColor="#ffb547" stopOpacity="0.55" />
          <stop offset="100%" stopColor="#ffb547" stopOpacity="0" />
        </radialGradient>
      </defs>
      {/* Görev çubuğu çizgisi. */}
      <rect x="2" y="55" width="60" height="3" rx="1.5" fill="#9aa0c8" fillOpacity="0.55" />
      {/* Koyu kemer ve ince kenar ışığı. */}
      <path d={LOGO_ARCH} fill={`url(#${body})`} />
      <path
        d={LOGO_ARCH}
        fill="none"
        stroke="#ffffff"
        strokeOpacity="0.16"
        strokeWidth="1.2"
      />
      {/* Gözlerin arkasındaki sıcak ışık. */}
      <ellipse cx="32" cy="38.5" rx="18" ry="10" fill={`url(#${glow})`} />
      {/* Gözler ve dikey göz bebekleri. */}
      {LOGO_EYES.map((d) => (
        <path key={d} d={d} fill="#ffe7b0" />
      ))}
      <ellipse cx="25.2" cy="38.2" rx="0.95" ry="2.3" fill="#120c06" />
      <ellipse cx="38.8" cy="38.2" rx="0.95" ry="2.3" fill="#120c06" />
      {/* Kenara tutunan patiler. */}
      {LOGO_PAWS.map((p) => (
        <g key={p.cx} transform={`rotate(${String(p.angle)} ${String(p.cx)} ${String(p.cy)})`}>
          <ellipse cx={p.cx} cy={p.cy} rx="5" ry="3.3" fill="#2a2b38" />
          {[-2.4, 0, 2.4].map((dx) => (
            <circle
              key={dx}
              cx={p.cx + dx}
              cy={p.cy - (dx === 0 ? 2.3 : 1.6)}
              r="0.85"
              fill="#c8cbe6"
              fillOpacity="0.7"
            />
          ))}
        </g>
      ))}
    </svg>
  );
}
