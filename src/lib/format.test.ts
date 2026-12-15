import { describe, expect, it } from "vitest";
import {
  clamp,
  formatBytes,
  formatClock,
  formatCountdown,
  formatRate,
  livePosition,
  untilReset,
  wheelSteps,
} from "./format";

describe("biçimler", () => {
  it("saat", () => {
    expect(formatClock(83_000)).toBe("1:23");
    expect(formatClock(-5)).toBe("0:00");
  });

  it("hız", () => {
    expect(formatRate(512, "en")).toBe("512 B");
    expect(formatRate(1536, "en")).toBe("1.5 KB");
    expect(formatRate(1536, "tr")).toBe("1,5 KB");
    expect(formatRate(5 * 1024 * 1024, "en")).toBe("5 MB");
  });

  it("sıfırlamaya kalan", () => {
    expect(untilReset(2 * 3_600_000 + 17 * 60_000, 0)).toEqual({
      hours: 2,
      minutes: 17,
    });
    expect(untilReset(0, 10)).toEqual({ hours: 0, minutes: 0 });
  });

  it("canlı konum", () => {
    const m = {
      status: "playing",
      positionMs: 1000,
      positionAtMs: 0,
      durationMs: 5000,
    };
    expect(livePosition(m, 2000)).toBe(3000);
    expect(livePosition(m, 99_000)).toBe(5000);
    expect(livePosition({ ...m, status: "paused" }, 2000)).toBe(1000);
  });

  it("sınırla", () => {
    expect(clamp(5, 0, 1)).toBe(1);
  });

  it("tekerlek adımları", () => {
    expect(wheelSteps(0, -100)).toEqual({ steps: 1, rest: 0 });
    expect(wheelSteps(0, 200)).toEqual({ steps: -2, rest: 0 });
    const a = wheelSteps(0, -40);
    expect(a.steps).toBe(0);
    const b = wheelSteps(a.rest, -70);
    expect(b.steps).toBe(1);
    expect(b.rest).toBeCloseTo(-10);
    expect(wheelSteps(0, Number.NaN)).toEqual({ steps: 0, rest: 0 });
  });
});

describe("Faz 4 biçimleri", () => {
  it("formatCountdown yukarı yuvarlar", () => {
    expect(formatCountdown(25 * 60_000)).toBe("25:00");
    expect(formatCountdown(25 * 60_000 - 1)).toBe("25:00");
    expect(formatCountdown(59_001)).toBe("1:00");
    expect(formatCountdown(-10)).toBe("0:00");
  });
  it("formatBytes birimleri ve yerel ayırıcıyı kullanır", () => {
    expect(formatBytes(512, "tr")).toBe("512 B");
    expect(formatBytes(1536, "tr")).toBe("1,5 KB");
    expect(formatBytes(1536, "en")).toBe("1.5 KB");
    expect(formatBytes(20 * 1024 * 1024, "en")).toBe("20 MB");
  });
});
