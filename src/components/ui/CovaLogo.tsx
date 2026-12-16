/**
 * Cova logosu: gece mavisi bir kayanın içinde kemerli küçük bir mağara, ağzında
 * sıcak bal rengi ışık ve içeriden bakan iki küçük göz. Uygulama ikonları aynı
 * çizimden `scripts/make-icons.py` ile üretilir; biçim değişirse ikisi birlikte
 * güncellenmelidir.
 *
 * `variant="mark"` tam logodur (Ayarlar, karşılama). `variant="eyes"` yalnızca
 * ışık ve gözlerdir: ada zaten mağaranın kendisi olduğu için boşta bu kullanılır.
 */
import { useId } from "react";

export function CovaLogo({
  size = 24,
  variant = "mark",
  title,
  className,
}: {
  size?: number;
  variant?: "mark" | "eyes";
  /** Verilirse logo erişilebilir bir resim olur; yoksa süs sayılır. */
  title?: string;
  className?: string;
}) {
  const id = useId().replace(/:/g, "");
  const rock = `cova-rock-${id}`;
  const glow = `cova-glow-${id}`;
  const eye = `cova-eye-${id}`;
  const a11y =
    title === undefined
      ? { "aria-hidden": true as const }
      : { role: "img" as const, "aria-label": title };

  if (variant === "eyes") {
    return (
      <svg
        width={size * 2}
        height={size}
        viewBox="0 0 48 24"
        className={className}
        data-testid="cova-logo"
        data-variant="eyes"
        {...a11y}
      >
        {title !== undefined && <title>{title}</title>}
        <defs>
          <radialGradient id={glow} cx="50%" cy="100%" r="70%">
            <stop offset="0%" stopColor="var(--cave-glow, #ffb547)" stopOpacity="0.55" />
            <stop offset="100%" stopColor="var(--cave-glow, #ffb547)" stopOpacity="0" />
          </radialGradient>
        </defs>
        <ellipse cx="24" cy="24" rx="22" ry="14" fill={`url(#${glow})`} />
        <ellipse className="cova-eye" cx="19.5" cy="15" rx="2" ry="2.8" fill="#fff4d6" />
        <ellipse className="cova-eye" cx="28.5" cy="15" rx="2" ry="2.8" fill="#fff4d6" />
      </svg>
    );
  }

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      className={className}
      data-testid="cova-logo"
      data-variant="mark"
      {...a11y}
    >
      {title !== undefined && <title>{title}</title>}
      <defs>
        <linearGradient id={rock} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#2b3566" />
          <stop offset="100%" stopColor="#0d1124" />
        </linearGradient>
        <radialGradient id={glow} cx="50%" cy="92%" r="78%">
          <stop offset="0%" stopColor="#ffe3a3" />
          <stop offset="38%" stopColor="#ffb547" />
          <stop offset="78%" stopColor="#b8561c" />
          <stop offset="100%" stopColor="#4a2010" />
        </radialGradient>
        <radialGradient id={eye} cx="50%" cy="40%" r="60%">
          <stop offset="0%" stopColor="#ffffff" />
          <stop offset="100%" stopColor="#ffe9b8" />
        </radialGradient>
      </defs>
      {/* Kaya: yumuşak kemerli tepe, düz taban. */}
      <path d="M5 57 C5 27 17 8 32 8 C47 8 59 27 59 57 Z" fill={`url(#${rock})`} />
      <path
        d="M12 30 C17 18 24 13 32 13"
        stroke="#ffffff"
        strokeOpacity="0.14"
        strokeWidth="2.2"
        strokeLinecap="round"
        fill="none"
      />
      {/* Mağara ağzı ve içindeki sıcak ışık. */}
      <path d="M17.5 57 C17.5 38 23.5 27.5 32 27.5 C40.5 27.5 46.5 38 46.5 57 Z" fill={`url(#${glow})`} />
      {/* Gözler. */}
      <ellipse cx="27.2" cy="44" rx="2.5" ry="3.4" fill={`url(#${eye})`} />
      <ellipse cx="36.8" cy="44" rx="2.5" ry="3.4" fill={`url(#${eye})`} />
      {/* Zemin. */}
      <rect x="3" y="56" width="58" height="3" rx="1.5" fill="#0a0d1c" />
    </svg>
  );
}
