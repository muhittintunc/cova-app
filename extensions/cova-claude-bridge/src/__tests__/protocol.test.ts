import { describe, expect, it } from "vitest";
import { envelope, normalizeCode, parseServer, samePayload } from "../protocol";

describe("protocol", () => {
  it("builds a v1 envelope with an ISO timestamp", () => {
    const e = JSON.parse(
      envelope("hello", { token: "t" }, Date.UTC(2026, 11, 15)),
    ) as {
      v: number;
      type: string;
      id: string;
      ts: string;
      body: { token: string };
    };
    expect(e.v).toBe(1);
    expect(e.type).toBe("hello");
    expect(e.id).toMatch(/^x\d+$/);
    expect(e.ts).toBe("2026-12-15T00:00:00.000Z");
    expect(e.body.token).toBe("t");
  });

  it("parses known server messages and rejects the rest", () => {
    const wrap = (type: string, body: object, v = 1) =>
      JSON.stringify({ v, type, body });
    expect(parseServer(wrap("pair.ok", { token: "abc" }))).toMatchObject({
      type: "pair.ok",
      token: "abc",
    });
    expect(parseServer(wrap("pair.ok", { token: "" }))).toBeNull();
    expect(parseServer(wrap("hello.ok", {}))).toMatchObject({
      type: "hello.ok",
    });
    expect(parseServer(wrap("error", { code: "pair_wrong" }))).toMatchObject({
      type: "error",
      code: "pair_wrong",
    });
    expect(parseServer(wrap("ping", {}, 2))).toBeNull();
    expect(parseServer(wrap("surprise", {}))).toBeNull();
    expect(parseServer("not json")).toBeNull();
  });

  it("normalizes pairing codes", () => {
    expect(normalizeCode("abcd-2345")).toBe("ABCD2345");
    expect(normalizeCode(" AB CD 23 45 ")).toBe("ABCD2345");
    expect(normalizeCode("ABCD234")).toBeNull();
    expect(normalizeCode("ABCD2340")).toBeNull(); // 0 alfabede yok
    expect(normalizeCode("ABCDI234")).toBeNull(); // I alfabede yok
  });

  it("compares payloads", () => {
    const p = {
      windows: [{ kind: "session" as const, used_pct: 10 }],
      source: "usage_page" as const,
      selectors_version: "t",
    };
    expect(samePayload(null, p)).toBe(false);
    expect(samePayload({ ...p }, p)).toBe(true);
    expect(
      samePayload({ ...p, windows: [{ kind: "session", used_pct: 11 }] }, p),
    ).toBe(false);
  });
});
