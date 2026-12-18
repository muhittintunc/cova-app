/**
 * AI Kullanım Paneli hesapları (Aşama 2). Rust saatlik kovaları (UTC) gönderir;
 * gün, hafta (pazartesi) ve ay sınırları burada kullanıcının yerel saatine göre
 * çizilir. Maliyet tahminidir: API liste fiyatıyla hesaplanır, abonelik
 * faturasını göstermez. Modeli tanınmayan kovaların maliyeti bilinmez sayılır.
 */
import type { HistoryBucket } from "../ipc/bindings/HistoryBucket";
import { startOfWeek } from "../focus/stats";

export type Period = "day" | "week" | "month";

export interface Totals {
  /** Girdi + çıktı + önbelleğe yazma (önbellekten okuma ayrı). */
  tokens: number;
  cacheRead: number;
  messages: number;
  costUsdMicros: number;
  /** En az bir kovanın maliyeti bilinmiyor. */
  costPartial: boolean;
}

export interface PeriodRow extends Totals {
  start: Date;
}

export interface GroupRow extends Totals {
  name: string;
}

export interface UsageSummary {
  today: Totals;
  week: Totals;
  month: Totals;
  rows: PeriodRow[];
  byProject: GroupRow[];
  byModel: GroupRow[];
}

/** Tablo ve grafikteki satır sayısı. */
export const ROWS: Record<Period, number> = { day: 14, week: 8, month: 6 };

export function emptyTotals(): Totals {
  return {
    tokens: 0,
    cacheRead: 0,
    messages: 0,
    costUsdMicros: 0,
    costPartial: false,
  };
}

function add(t: Totals, b: HistoryBucket): void {
  t.tokens += b.tokens.input + b.tokens.output + b.tokens.cacheCreation;
  t.cacheRead += b.tokens.cacheRead;
  t.messages += b.messages;
  if (b.costUsdMicros === null) t.costPartial = true;
  else t.costUsdMicros += b.costUsdMicros;
}

function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

function startOfMonth(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), 1);
}

/** Dönemin `n` adım önceki başlangıcı (0 = içinde bulunulan dönem). */
export function periodStart(period: Period, now: Date, back: number): Date {
  if (period === "day") {
    const d = startOfDay(now);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() - back);
  }
  if (period === "week") {
    const w = startOfWeek(now);
    return new Date(w.getFullYear(), w.getMonth(), w.getDate() - 7 * back);
  }
  const m = startOfMonth(now);
  return new Date(m.getFullYear(), m.getMonth() - back, 1);
}

function grouped(map: Map<string, Totals>): GroupRow[] {
  return [...map.entries()]
    .map(([name, t]) => ({ name, ...t }))
    .sort((a, b) => b.costUsdMicros - a.costUsdMicros || b.tokens - a.tokens);
}

/**
 * Özet: bugün / bu hafta / bu ay, seçili döneme göre son `ROWS[period]` satır
 * (eskiden yeniye) ve aynı aralıkta proje ile model dökümü.
 */
export function summarize(
  buckets: readonly HistoryBucket[],
  period: Period,
  now: Date,
): UsageSummary {
  const n = ROWS[period];
  const starts = Array.from({ length: n }, (_, i) =>
    periodStart(period, now, n - 1 - i),
  );
  const rows: PeriodRow[] = starts.map((start) => ({
    start,
    ...emptyTotals(),
  }));
  const first = starts[0] ?? now;
  const today = periodStart("day", now, 0);
  const week = periodStart("week", now, 0);
  const month = periodStart("month", now, 0);
  const summary: UsageSummary = {
    today: emptyTotals(),
    week: emptyTotals(),
    month: emptyTotals(),
    rows,
    byProject: [],
    byModel: [],
  };
  const projects = new Map<string, Totals>();
  const models = new Map<string, Totals>();

  for (const b of buckets) {
    const at = new Date(b.hourMs);
    if (at > now) continue;
    if (at >= today) add(summary.today, b);
    if (at >= week) add(summary.week, b);
    if (at >= month) add(summary.month, b);
    if (at < first) continue;
    // Satırlar artan sırada; kovanın düştüğü son başlangıç.
    for (let i = rows.length - 1; i >= 0; i--) {
      const row = rows[i];
      if (row && at >= row.start) {
        add(row, b);
        break;
      }
    }
    const p = projects.get(b.project) ?? emptyTotals();
    add(p, b);
    projects.set(b.project, p);
    const m = models.get(b.model) ?? emptyTotals();
    add(m, b);
    models.set(b.model, m);
  }
  summary.byProject = grouped(projects);
  summary.byModel = grouped(models);
  return summary;
}
