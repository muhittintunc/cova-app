import { describe, expect, it } from "vitest";
import type { FocusSession } from "../ipc/bindings/FocusSession";
import { focusStats, splitMinutes, startOfWeek } from "./stats";

/** Yerel saatle bir an (testler saat dilimine bağlı kalmasın diye). */
function local(y: number, m: number, d: number, h = 12, min = 0): Date {
  return new Date(y, m - 1, d, h, min);
}

function at(date: Date, minutes: number, label = ""): FocusSession {
  return { endedUnixS: Math.floor(date.getTime() / 1000), minutes, label };
}

describe("odak istatistikleri", () => {
  // 16 Aralık 2026 çarşamba; hafta 14 Aralık pazartesi başlar.
  const now = local(2026, 12, 16, 15, 0);

  it("hafta pazartesi başlar", () => {
    expect(startOfWeek(now).getDate()).toBe(14);
    expect(startOfWeek(local(2026, 12, 14, 0, 0)).getDate()).toBe(14);
    expect(startOfWeek(local(2026, 12, 20, 23, 59)).getDate()).toBe(14);
  });

  it("bugün, bu hafta ve son 7 gün yerel saate göre toplanır", () => {
    const s = focusStats(
      [
        at(local(2026, 12, 16, 9), 25, "Rapor yazımı"),
        at(local(2026, 12, 16, 0, 5), 50, "Rapor yazımı"),
        at(local(2026, 12, 15, 23, 55), 25, "Kod"),
        at(local(2026, 12, 13, 18), 25, "Geçen hafta"),
        at(local(2026, 12, 1, 18), 25, "Çok eski"),
        at(local(2026, 12, 16, 16), 25, "Gelecek"),
      ],
      now,
    );
    expect(s.today).toEqual({ minutes: 75, blocks: 2 });
    expect(s.week).toEqual({ minutes: 100, blocks: 3 });
    expect(s.days).toHaveLength(7);
    expect(s.days[6]?.minutes).toBe(75);
    expect(s.days[5]?.minutes).toBe(25);
    expect(s.days[3]?.minutes).toBe(25); // 13 Aralık son 7 günde
    expect(s.days[0]?.start.getDate()).toBe(10);
    expect(s.topLabels).toEqual([
      { label: "Rapor yazımı", minutes: 75 },
      { label: "Kod", minutes: 25 },
    ]);
  });

  it("boş geçmiş sıfır verir", () => {
    const s = focusStats([], now);
    expect(s.today).toEqual({ minutes: 0, blocks: 0 });
    expect(s.days.every((d) => d.minutes === 0)).toBe(true);
    expect(s.topLabels).toEqual([]);
  });

  it("dakikayı saat ve dakikaya böler", () => {
    expect(splitMinutes(85)).toEqual({ hours: 1, minutes: 25 });
    expect(splitMinutes(45)).toEqual({ hours: 0, minutes: 45 });
    expect(splitMinutes(-3)).toEqual({ hours: 0, minutes: 0 });
  });
});
