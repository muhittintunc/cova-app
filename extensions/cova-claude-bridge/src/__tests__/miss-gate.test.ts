import { describe, expect, it } from "vitest";
import { MISS_GRACE_MS, MissGate } from "../miss-gate";

describe("MissGate", () => {
  it("waits for the page to settle before reporting a miss", () => {
    const g = new MissGate();
    expect(g.observe(false, 0)).toEqual({
      kind: "wait",
      afterMs: MISS_GRACE_MS,
    });
    expect(g.observe(false, 3_000)).toEqual({
      kind: "wait",
      afterMs: MISS_GRACE_MS - 3_000,
    });
    expect(g.observe(false, MISS_GRACE_MS)).toEqual({ kind: "report" });
    expect(g.observe(false, MISS_GRACE_MS + 60_000)).toEqual({
      kind: "report",
    });
  });

  it("resets on a good read or when the page is left", () => {
    const g = new MissGate();
    g.observe(false, 0);
    expect(g.observe(true, 5_000)).toEqual({ kind: "ok" });
    expect(g.observe(false, 9_000)).toMatchObject({ kind: "wait" });
    g.leftPage();
    expect(g.observe(false, 20_000)).toEqual({
      kind: "wait",
      afterMs: MISS_GRACE_MS,
    });
  });
});
