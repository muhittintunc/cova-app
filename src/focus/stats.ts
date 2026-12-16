/**
 * Odak istatistikleri (Odak Stüdyosu). Rust yalnızca tamamlanan blokları
 * (`FocusSession`, UTC Unix saniye) tutar; gün ve hafta sınırları burada,
 * kullanıcının yerel saatine göre hesaplanır. Hafta pazartesi başlar.
 */
import type { FocusSession } from "../ipc/bindings/FocusSession";

export interface DayTotal {
  /** Günün yerel başlangıcı. */
  start: Date;
  minutes: number;
  blocks: number;
}

export interface FocusStats {
  today: { minutes: number; blocks: number };
  week: { minutes: number; blocks: number };
  /** Bugün dahil son 7 gün, eskiden yeniye. */
  days: DayTotal[];
  /** Bu hafta en çok odaklanılan etiketler (boş etiket hariç), en fazla 3. */
  topLabels: { label: string; minutes: number }[];
}

function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

/** Pazartesi 00:00 (yerel). */
export function startOfWeek(d: Date): Date {
  const day = startOfDay(d);
  const offset = (day.getDay() + 6) % 7; // pazartesi = 0
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() - offset);
}

export function focusStats(sessions: readonly FocusSession[], now: Date): FocusStats {
  const today = startOfDay(now);
  const week = startOfWeek(now);
  const days: DayTotal[] = Array.from({ length: 7 }, (_, i) => ({
    start: new Date(today.getFullYear(), today.getMonth(), today.getDate() - 6 + i),
    minutes: 0,
    blocks: 0,
  }));
  const labels = new Map<string, number>();
  const stats: FocusStats = {
    today: { minutes: 0, blocks: 0 },
    week: { minutes: 0, blocks: 0 },
    days,
    topLabels: [],
  };

  for (const s of sessions) {
    const at = new Date(s.endedUnixS * 1000);
    if (at > now) continue;
    if (at >= today) {
      stats.today.minutes += s.minutes;
      stats.today.blocks += 1;
    }
    if (at >= week) {
      stats.week.minutes += s.minutes;
      stats.week.blocks += 1;
      const label = s.label.trim();
      if (label !== "") labels.set(label, (labels.get(label) ?? 0) + s.minutes);
    }
    const day = startOfDay(at).getTime();
    const slot = days.find((d) => d.start.getTime() === day);
    if (slot) {
      slot.minutes += s.minutes;
      slot.blocks += 1;
    }
  }

  stats.topLabels = [...labels.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, 3)
    .map(([label, minutes]) => ({ label, minutes }));
  return stats;
}

/** "1 sa 25 dk" / "45 dk" biçimi için saat ve dakika. */
export function splitMinutes(total: number): { hours: number; minutes: number } {
  const m = Math.max(0, Math.round(total));
  return { hours: Math.floor(m / 60), minutes: m % 60 };
}
