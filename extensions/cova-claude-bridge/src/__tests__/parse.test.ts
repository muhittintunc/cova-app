import { describe, expect, it } from "vitest";
import raw from "../../selectors.json";
import {
  classify,
  compareVersions,
  parseResetText,
  readChatBanner,
  readUsagePage,
  type Selectors,
  validateSelectors,
} from "../parse";

const sel = raw as Selectors;
// 15 Aralık 2026 Salı, 10:00 yerel saat.
const NOW = new Date(2026, 11, 15, 10, 0, 0).getTime();
const HOUR = 3_600_000;

function dom(html: string): HTMLElement {
  const root = document.createElement("div");
  root.innerHTML = html;
  return root;
}

describe("classify", () => {
  const labels = sel.usagePage.labels;
  it("maps labels to windows", () => {
    expect(classify("Current session", labels)).toEqual({ kind: "session" });
    expect(classify("Weekly limit · All models", labels)).toEqual({
      kind: "weekly",
    });
    expect(classify("Opus only", labels)).toEqual({
      kind: "weekly_model",
      label: "Opus",
    });
    expect(classify("Haftalık · tüm modeller", labels)).toEqual({
      kind: "weekly",
    });
    expect(classify("nothing here", labels)).toBeNull();
  });
});

describe("parseResetText", () => {
  it("reads relative times in English and Turkish", () => {
    expect(parseResetText("in 2 hr 30 min", NOW)).toBe(NOW + 2.5 * HOUR);
    expect(parseResetText("3 saat 15 dakika sonra", NOW)).toBe(
      NOW + 3.25 * HOUR,
    );
    expect(parseResetText("in 2 days", NOW)).toBe(NOW + 48 * HOUR);
    expect(parseResetText("2 gün sonra", NOW)).toBe(NOW + 48 * HOUR);
  });

  it("reads a clock time today or tomorrow", () => {
    expect(parseResetText("at 3:00 PM", NOW)).toBe(
      new Date(2026, 11, 15, 15, 0).getTime(),
    );
    expect(parseResetText("at 9:00 AM", NOW)).toBe(
      new Date(2026, 11, 16, 9, 0).getTime(),
    );
    expect(parseResetText("yarın 08:30", NOW)).toBe(
      new Date(2026, 11, 16, 8, 30).getTime(),
    );
  });

  it("reads a weekday", () => {
    // Salı'dan Cuma'ya.
    expect(parseResetText("Fri 9:00 AM", NOW)).toBe(
      new Date(2026, 11, 18, 9, 0).getTime(),
    );
  });

  it("gives up on month dates and nonsense instead of guessing", () => {
    expect(parseResetText("Dec 18, 9:00", NOW)).toBeUndefined();
    expect(parseResetText("soon", NOW)).toBeUndefined();
  });
});

describe("readUsagePage", () => {
  it("prefers progress bars and their section labels", () => {
    const root = dom(`
      <p>Max 5x plan</p>
      <section><h3>Current session</h3><p>Resets in 2 hr</p>
        <div role="progressbar" aria-valuenow="42" aria-valuemax="100"></div></section>
      <section><h3>Weekly limit · All models</h3><p>Resets Fri 9:00 AM</p>
        <div role="progressbar" aria-valuenow="0.615" aria-valuemax="1"></div></section>
      <section><h3>Opus</h3><progress value="12" max="100"></progress></section>`);
    const r = readUsagePage(root, sel, NOW);
    expect(r.strategy).toBe("progress");
    expect(r.plan).toBe("Max 5x");
    expect(r.windows).toHaveLength(3);
    const [s, w, m] = r.windows;
    expect(s).toMatchObject({ kind: "session", used_pct: 42 });
    expect(s?.resets_at).toBe(new Date(NOW + 2 * HOUR).toISOString());
    expect(w).toMatchObject({ kind: "weekly", used_pct: 61.5 });
    expect(w?.resets_at).toBe(new Date(2026, 11, 18, 9, 0).toISOString());
    expect(m).toMatchObject({ kind: "weekly_model", used_pct: 12 });
  });

  it("falls back to text when there are no progress bars", () => {
    const root = dom(`
      <section><h3>Mevcut oturum</h3><p>%73 kullanıldı</p></section>
      <section><h3>Haftalık</h3><p>18% used</p></section>`);
    const r = readUsagePage(root, sel, NOW);
    expect(r.strategy).toBe("text");
    expect(r.windows.map((w) => [w.kind, w.used_pct])).toEqual([
      ["session", 73],
      ["weekly", 18],
    ]);
  });

  it("reports nothing on an unrelated page", () => {
    expect(readUsagePage(dom("<p>Hello</p>"), sel, NOW)).toMatchObject({
      strategy: "none",
      windows: [],
      diag: { progressFound: 0, percentTextFound: false },
    });
  });

  it("says what it saw when the selectors miss", () => {
    // Yüzde var ama hiçbir etiket eşleşmiyor: Cova'ya "metin var, eşleşme yok" gider.
    const r = readUsagePage(
      dom("<main><p>Something 55% else</p></main>"),
      sel,
      NOW,
    );
    expect(r.windows).toEqual([]);
    expect(r.diag.percentTextFound).toBe(true);
  });
});

describe("readUsagePage fallbacks", () => {
  it("reads percentages from aria labels", () => {
    const root = dom(`
      <div><span>Current session</span>
        <div aria-label="Current session: 64% used"></div></div>
      <div><span>Weekly</span><div aria-valuetext="30 percent" title="30% used"></div></div>`);
    const r = readUsagePage(root, sel, NOW);
    expect(r.strategy).toBe("aria");
    expect(r.windows.map((w) => [w.kind, w.used_pct])).toEqual([
      ["session", 64],
      ["weekly", 30],
    ]);
  });

  it("walks from a label to a nearby percentage when sections are long", () => {
    // Bölüm metni 300 karakteri aştığı için `text` stratejisi atlar.
    const filler = "x ".repeat(200);
    const root = dom(`
      <main><div><h4>Current session</h4><div><b>71%</b></div></div>
      <p>${filler}</p></main>`);
    const page = { ...sel.usagePage, sectionSelectors: ["main"] };
    const r = readUsagePage(root, { ...sel, usagePage: page }, NOW);
    expect(r.strategy).toBe("structural");
    expect(r.windows).toEqual([{ kind: "session", used_pct: 71 }]);
  });

  it("follows the configured strategy order", () => {
    const root = dom(`
      <section><h3>Current session</h3><p>10% used</p>
        <div role="progressbar" aria-valuenow="42"></div></section>`);
    const page = {
      ...sel.usagePage,
      strategies: ["text" as const, "progress" as const],
    };
    const r = readUsagePage(root, { ...sel, usagePage: page }, NOW);
    expect(r.strategy).toBe("text");
    expect(r.windows[0]?.used_pct).toBe(10);
  });

  it("skips a broken CSS selector instead of failing", () => {
    const page = {
      ...sel.usagePage,
      progressSelectors: ["[[broken", ...sel.usagePage.progressSelectors],
    };
    const root = dom(
      `<section><h3>Current session</h3><div role="progressbar" aria-valuenow="5"></div></section>`,
    );
    expect(
      readUsagePage(root, { ...sel, usagePage: page }, NOW).windows,
    ).toHaveLength(1);
  });
});

describe("validateSelectors", () => {
  it("accepts the bundled file", () => {
    expect(validateSelectors(raw)).not.toBeNull();
    expect(sel.schema).toBe(2);
  });

  it("accepts an older schema-1 file without the new fields", () => {
    const old = JSON.parse(JSON.stringify(raw)) as Record<string, unknown>;
    delete old.schema;
    const u = old.usagePage as Record<string, unknown>;
    delete u.strategies;
    delete u.ariaSelectors;
    delete u.structural;
    expect(validateSelectors(old)).not.toBeNull();
  });

  it("rejects files it can't use", () => {
    const clone = () => JSON.parse(JSON.stringify(raw)) as Selectors;
    const future = { ...clone(), schema: 3 };
    const badRegex = clone();
    badRegex.usagePage.percentPatterns = ["(unclosed"];
    const badStrategy = clone();
    (badStrategy.usagePage.strategies as string[]) = ["magic"];
    const badVersion = { ...clone(), version: "latest" };
    const noLabels = clone();
    noLabels.usagePage.labels.session = [];
    for (const bad of [
      null,
      "x",
      future,
      badRegex,
      badStrategy,
      badVersion,
      noLabels,
    ])
      expect(validateSelectors(bad)).toBeNull();
  });
});

describe("compareVersions", () => {
  it("compares numerically, part by part", () => {
    expect(compareVersions("2026.12.10", "2026.12.9")).toBe(1);
    expect(compareVersions("2026.12.2", "2026.12.2")).toBe(0);
    expect(compareVersions("2026.12", "2026.12.1")).toBe(-1);
  });
});

describe("readChatBanner", () => {
  it("reads a usage warning banner", () => {
    const root = dom(
      `<div role="alert">You've used 85% of your session limit.</div>`,
    );
    expect(readChatBanner(root, sel)).toEqual([
      { kind: "session", used_pct: 85 },
    ]);
  });

  it("treats a reached limit as 100%", () => {
    const root = dom(
      `<div role="status">You've reached your weekly limit</div>`,
    );
    expect(readChatBanner(root, sel)).toEqual([
      { kind: "weekly", used_pct: 100 },
    ]);
  });

  it("ignores unrelated alerts", () => {
    expect(readChatBanner(dom(`<div role="alert">Saved</div>`), sel)).toEqual(
      [],
    );
  });
});
