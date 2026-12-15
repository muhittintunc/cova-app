/** Görüntüleme biçimleri. Saf fonksiyonlardır; testleri `format.test.ts` içindedir. */

/** 83_000 → "1:23" */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

/** Geri sayım için yukarı yuvarlar: başlangıçta 25:00 görünür, 24:59 değil. */
export function formatCountdown(ms: number): string {
  return formatClock(Math.ceil(Math.max(0, ms) / 1000) * 1000);
}

/** 1536 → "1,5 KB" (yerel ondalık ayırıcıyla). */
export function formatBytes(bytes: number, locale: string): string {
  const units = ["B", "KB", "MB", "GB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i += 1;
  }
  const digits = i === 0 || v >= 10 ? 0 : 1;
  return `${v.toLocaleString(locale, { maximumFractionDigits: digits })} ${units[i] ?? "B"}`;
}

/** Saniyedeki bayt → "1,2 MB/sn" benzeri kısa metin (yerel ondalık ayırıcıyla). */
export function formatRate(bps: number, locale: string): string {
  const units = ["B", "KB", "MB", "GB"] as const;
  let v = Math.max(0, bps);
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i += 1;
  }
  const digits = v < 10 && i > 0 ? 1 : 0;
  return `${v.toLocaleString(locale, { maximumFractionDigits: digits })} ${units[i] ?? "B"}`;
}

/** Sıfırlamaya kalan süre: { hours, minutes }. Geçmişse sıfır. */
export function untilReset(
  resetsAtMs: number,
  nowMs: number,
): { hours: number; minutes: number } {
  const left = Math.max(0, resetsAtMs - nowMs);
  const minutes = Math.ceil(left / 60_000);
  return { hours: Math.floor(minutes / 60), minutes: minutes % 60 };
}

/** Oynatma sırasında konumu tahmin eder (Rust her saniye göndermez). */
export function livePosition(
  m: {
    status: string;
    positionMs: number;
    positionAtMs: number;
    durationMs: number;
  },
  nowMs: number,
): number {
  const extra =
    m.status === "playing" ? Math.max(0, nowMs - m.positionAtMs) : 0;
  return Math.min(m.durationMs, m.positionMs + extra);
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/**
 * Fare tekerleği/dokunmatik yüzey kaydırmasını adımlara çevirir. Bir tekerlek
 * çentiği genelde 100 piksel gelir; dokunmatik yüzeyin küçük olayları birikir.
 * Yukarı kaydırma (negatif `deltaY`) artış demektir.
 */
export function wheelSteps(
  pending: number,
  deltaY: number,
  unit = 100,
): { steps: number; rest: number } {
  const total = pending + (Number.isFinite(deltaY) ? deltaY : 0);
  const whole = Math.trunc(total / unit);
  return { steps: whole === 0 ? 0 : -whole, rest: total - whole * unit };
}

/** Token sayısını kısa yazar: 950, 12,4 B, 3,1 M (yerel ayara göre). */
export function formatTokens(n: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    notation: "compact",
    maximumFractionDigits: 1,
  }).format(n);
}

/** Mikro dolar tutarını para birimiyle yazar (1 USD = 1 000 000). */
export function formatUsdMicros(micros: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency: "USD",
    maximumFractionDigits: 2,
  }).format(micros / 1_000_000);
}

/** Kullanım yüzdesi metni; tahminse başına `~` gelir (§8.A). */
export function formatUsagePct(pct: number, estimated: boolean): string {
  return `${estimated ? "~" : ""}%${String(Math.round(pct))}`;
}

/** Faturalanan token toplamı (önbellekten okuma hariç; bütçe hesabıyla aynı). */
export function billableTokens(t: {
  input: number;
  output: number;
  cacheCreation: number;
}): number {
  return t.input + t.output + t.cacheCreation;
}
