/** Aşama 2: AI Kullanım Paneli özet hesapları. */
import { describe, expect, it } from "vitest";
import type { HistoryBucket } from "../ipc/bindings/HistoryBucket";
import { periodStart, ROWS, summarize } from "./stats";

const NOW = new Date(2026, 11, 18, 15, 30); // 18 Aralık 2026 Cuma

function bucket(p: Partial<HistoryBucket> & { at: Date }): HistoryBucket {
  const { at, ...rest } = p;
  return {
    hourMs: at.getTime(),
    project: "cova-app",
    model: "claude-opus-5-5",
    tokens: { input: 100, output: 50, cacheCreation: 10, cacheRead: 1000 },
    messages: 2,
    costUsdMicros: 3000,
    ...rest,
  };
}

describe("summarize", () => {
  it("bugün, hafta ve ay toplamlarını ayırır; önbellekten okuma token sayısına girmez", () => {
    const s = summarize(
      [
        bucket({ at: new Date(2026, 11, 18, 9) }),
        bucket({ at: new Date(2026, 11, 15, 9) }), // bu hafta (pazartesi 14)
        bucket({ at: new Date(2026, 11, 2, 9) }), // bu ay, önceki hafta
        bucket({ at: new Date(2026, 10, 20, 9) }), // geçen ay
      ],
      "day",
      NOW,
    );
    expect(s.today.tokens).toBe(160);
    expect(s.today.cacheRead).toBe(1000);
    expect(s.week.messages).toBe(4);
    expect(s.month.messages).toBe(6);
    expect(s.month.costUsdMicros).toBe(9000);
  });

  it("satırlar eskiden yeniye ROWS kadardır ve kova doğru güne düşer", () => {
    const s = summarize([bucket({ at: new Date(2026, 11, 17, 23) })], "day", NOW);
    expect(s.rows).toHaveLength(ROWS.day);
    expect(s.rows.at(-1)?.start.getDate()).toBe(18);
    expect(s.rows.at(-2)?.tokens).toBe(160);
    expect(s.rows.at(-1)?.tokens).toBe(0);
  });

  it("proje ve model dökümü maliyete göre sıralanır; fiyatı bilinmeyen model kısmi işaretlenir", () => {
    const s = summarize(
      [
        bucket({ at: new Date(2026, 11, 18, 8), project: "a", costUsdMicros: 100 }),
        bucket({ at: new Date(2026, 11, 18, 8), project: "b", costUsdMicros: 900 }),
        bucket({
          at: new Date(2026, 11, 18, 8),
          project: "b",
          model: "bilinmeyen",
          costUsdMicros: null,
        }),
      ],
      "week",
      NOW,
    );
    expect(s.byProject.map((r) => r.name)).toEqual(["b", "a"]);
    expect(s.byProject[0]?.costPartial).toBe(true);
    expect(s.byModel.find((r) => r.name === "bilinmeyen")?.costPartial).toBe(true);
    expect(s.today.costPartial).toBe(true);
  });

  it("gelecekteki ve pencere dışındaki kovaları satırlara katmaz", () => {
    const s = summarize(
      [
        bucket({ at: new Date(2026, 11, 19, 9) }),
        bucket({ at: new Date(2025, 0, 1, 9) }),
      ],
      "month",
      NOW,
    );
    expect(s.rows.every((r) => r.tokens === 0)).toBe(true);
    expect(s.byProject).toHaveLength(0);
  });

  it("dönem başlangıçları gün, hafta (pazartesi) ve ay sınırına oturur", () => {
    expect(periodStart("day", NOW, 1).getDate()).toBe(17);
    const w = periodStart("week", NOW, 0);
    expect(w.getDay()).toBe(1);
    expect(w.getDate()).toBe(14);
    expect(periodStart("month", NOW, 1).getMonth()).toBe(10);
  });
});
