import { describe, expect, it } from "vitest";
import raw from "../../selectors.json";
import {
  classify,
  parseResetText,
  readChatBanner,
  readUsagePage,
  type Selectors,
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
