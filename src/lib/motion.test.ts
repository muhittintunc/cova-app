import { describe, expect, it } from "vitest";
import {
  SHAPES,
  TOP_OFFSET,
  WINDOW_WIDTH,
  clampScale,
  hitRegion,
  windowWidthFor,
} from "./motion";

describe("ada geometrisi", () => {
  it("ölçek sınırlanır, bozuk değer 1 olur", () => {
    expect(clampScale(undefined)).toBe(1);
    expect(clampScale(Number.NaN)).toBe(1);
    expect(clampScale(0.2)).toBe(0.8);
    expect(clampScale(3)).toBe(1.4);
  });

  it("pencere yalnızca büyürken genişler (Rust ile aynı kural)", () => {
    expect(windowWidthFor(0.8)).toBe(WINDOW_WIDTH);
    expect(windowWidthFor(1.4)).toBeCloseTo(WINDOW_WIDTH * 1.4);
  });

  it("tıklama bölgesi ölçekle birlikte ortalanır ve pencereye sığar", () => {
    const r = hitRegion(SHAPES.expanded, 1.4);
    expect(r.width).toBeCloseTo(560 * 1.4);
    expect(r.x).toBeGreaterThanOrEqual(0);
    expect(r.x + r.width).toBeLessThanOrEqual(windowWidthFor(1.4) + 0.001);
    expect(r.y).toBeCloseTo(TOP_OFFSET * 1.4);
    const small = hitRegion(SHAPES.idle, 0.8);
    expect(small.x).toBeCloseTo((WINDOW_WIDTH - 176 * 0.8) / 2);
  });
});
