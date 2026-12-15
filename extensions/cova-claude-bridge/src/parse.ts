/**
 * claude.ai sayfalarından kullanım okuma. Saf fonksiyonlardır; DOM ve seçiciler
 * dışarıdan verilir, böylece test edilir ve sayfa değişince yalnızca
 * `selectors.json` güncellenir.
 *
 * Stratejiler sırayla denenir:
 * 1. `progress`: `role=progressbar` / `<progress>` öğeleri (aria-valuenow).
 * 2. `text`: bölüm metninde "%42" / "42% used" gibi bir yüzde.
 * Her bulgunun penceresi, aynı bölümdeki etiket metninden çıkarılır.
 */
import type { UsageWindow, WindowKind } from "./protocol";

export interface Selectors {
  version: string;
  usagePage: {
    pathPattern: string;
    sectionSelectors: string[];
    progressSelectors: string[];
    labels: { session: string[]; weekly: string[]; weeklyModel: string[] };
    percentPatterns: string[];
    resetPatterns: string[];
    planPatterns: string[];
  };
  chatBanner: {
    bannerSelectors: string[];
    maxScanChars: number;
    usedPatterns: string[];
    exhaustedPatterns: string[];
  };
}

export interface UsageReading {
  plan?: string;
  windows: UsageWindow[];
  strategy: "progress" | "text" | "none";
  /**
   * Seçicilerin sayfada ne bulduğu. Hiç pencere okunamadığında Cova'ya
   * `selector.miss` ile gönderilir; böylece `selectors.json` güncellemesi
   * gerekip gerekmediği arayüzde görünür.
   */
  diag: { progressFound: number; percentTextFound: boolean };
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const clean = (s: string | null | undefined) =>
  (s ?? "").replace(/\s+/g, " ").trim();

function toNumber(s: string): number | null {
  const n = Number(s.replace(",", "."));
  return Number.isFinite(n) ? n : null;
}

/** Sayfa dilinden bağımsız küçük harf (Türkçe İ/ı dahil). */
const lower = (s: string) => s.toLocaleLowerCase("tr").replace(/i̇/g, "i");

/** Etiket metninden pencere türü ve (model penceresi için) etiket. */
export function classify(
  text: string,
  labels: Selectors["usagePage"]["labels"],
): { kind: WindowKind; label?: string } | null {
  const t = lower(text);
  const model = labels.weeklyModel.find((l) => t.includes(lower(l)));
  // "Opus" gibi bir model adı haftalık bir satırdaysa model penceresidir.
  if (model && !labels.session.some((l) => t.includes(lower(l)))) {
    const original = new RegExp(
      model.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
      "i",
    ).exec(text);
    return { kind: "weekly_model", label: original?.[0] ?? model };
  }
  if (labels.session.some((l) => t.includes(lower(l))))
    return { kind: "session" };
  if (labels.weekly.some((l) => t.includes(lower(l))))
    return { kind: "weekly" };
  return null;
}

/** Saat:dakika ve AM/PM'i 24 saate çevirir. */
function clock(
  h: number,
  m: number,
  ampm: string | undefined,
): [number, number] {
  let hh = h;
  if (ampm) {
    const pm = /p/i.test(ampm);
    if (hh === 12) hh = pm ? 12 : 0;
    else if (pm) hh += 12;
  }
  return [hh, m];
}

const WEEKDAYS: Record<string, number> = {
  sun: 0,
  mon: 1,
  tue: 2,
  wed: 3,
  thu: 4,
  fri: 5,
  sat: 6,
  paz: 0,
  pzt: 1,
  sal: 2,
  çar: 3,
  per: 4,
  cum: 5,
  cmt: 6,
};

/**
 * "in 2 hr 15 min", "3 sa 10 dk", "at 9:00 PM", "Mon 10:00 AM" gibi metni
 * mutlak zamana çevirir (yerel saat). Anlaşılmazsa `undefined`.
 */
export function parseResetText(text: string, now: number): number | undefined {
  const t = lower(clean(text));
  const end = "(?![a-zçğıöşü])";
  // Göreli süre: gün/saat/dakika parçaları.
  const rel = new RegExp(
    `(\\d+)\\s*(?:d|days?|gün)${end}|(\\d+)\\s*(?:h|hrs?|hours?|sa|saat)${end}|(\\d+)\\s*(?:m|mins?|minutes?|dk|dakika)${end}`,
    "g",
  );
  const clockRe =
    /(\d{1,2})[:.](\d{2})\s*(am|pm|a\.m\.|p\.m\.)?|(\d{1,2})\s*(am|pm)(?![a-z])/;
  const c = clockRe.exec(t);
  if (!c) {
    let total = 0;
    let found = false;
    for (const m of t.matchAll(rel)) {
      found = true;
      if (m[1]) total += Number(m[1]) * DAY;
      if (m[2]) total += Number(m[2]) * HOUR;
      if (m[3]) total += Number(m[3]) * MINUTE;
    }
    return found ? now + total : undefined;
  }
  // Ay adı içeren tarihler ("Dec 18") yanlış güne düşmesin diye okunmaz.
  if (
    /(^|[^a-zçğıöşü])(jan|feb|mar|apr|jun|jul|aug|sep|oct|nov|dec|oca|şub|nis|haz|tem|ağu|eyl|eki|kas|ara)[a-zçğıöşü]*\.?\s+\d/.test(
      t,
    )
  )
    return undefined;
  const [hh, mm] = clock(
    Number(c[1] ?? c[4]),
    Number(c[2] ?? "0"),
    c[3] ?? c[5],
  );
  if (hh > 23 || mm > 59) return undefined;
  const base = new Date(now);
  const target = new Date(
    base.getFullYear(),
    base.getMonth(),
    base.getDate(),
    hh,
    mm,
    0,
    0,
  );
  const day = Object.keys(WEEKDAYS).find((d) =>
    new RegExp(`(^|[^a-zçğıöşü])${d}`).test(t),
  );
  if (day !== undefined) {
    const want = WEEKDAYS[day] ?? 0;
    let add = (want - target.getDay() + 7) % 7;
    if (add === 0 && target.getTime() <= now) add = 7;
    return target.getTime() + add * DAY;
  }
  if (/tomorrow|yarın/.test(t) || target.getTime() <= now)
    return target.getTime() + DAY;
  return target.getTime();
}

/** Zamanı dakikaya yuvarlar; ardışık okumalar aynı değeri verir. */
const toIso = (ms: number) =>
  new Date(Math.round(ms / MINUTE) * MINUTE).toISOString();

function firstMatch(patterns: string[], text: string): RegExpExecArray | null {
  for (const p of patterns) {
    const m = new RegExp(p, "i").exec(text);
    if (m) return m;
  }
  return null;
}

function resetFrom(
  text: string,
  sel: Selectors["usagePage"],
  now: number,
): string | undefined {
  const m = firstMatch(sel.resetPatterns, text);
  if (!m?.[1]) return undefined;
  const at = parseResetText(m[1], now);
  return at === undefined ? undefined : toIso(at);
}

/** Bir öğeyi içeren ve etiket içeren en yakın bölüm. */
function sectionOf(
  el: Element,
  sel: Selectors["usagePage"],
): { el: Element; text: string } | null {
  let cur: Element | null = el.parentElement;
  for (let depth = 0; cur && depth < 6; depth += 1) {
    const text = clean(cur.textContent);
    if (text.length > 600) return null;
    if (classify(text, sel.labels)) return { el: cur, text };
    cur = cur.parentElement;
  }
  return null;
}

function push(out: UsageWindow[], w: UsageWindow): void {
  // Aynı pencere iki kez bulunduysa ilki kalır.
  if (out.some((o) => o.kind === w.kind && o.label === w.label)) return;
  out.push(w);
}

function byProgress(
  root: ParentNode,
  sel: Selectors["usagePage"],
  now: number,
) {
  const out: UsageWindow[] = [];
  for (const q of sel.progressSelectors) {
    for (const el of Array.from(root.querySelectorAll(q))) {
      const raw =
        el.getAttribute("aria-valuenow") ?? el.getAttribute("value") ?? "";
      const max = toNumber(
        el.getAttribute("aria-valuemax") ?? el.getAttribute("max") ?? "100",
      );
      const val = toNumber(raw);
      if (val === null || max === null || max <= 0) continue;
      const own = clean(el.getAttribute("aria-label"));
      const section = sectionOf(el, sel);
      const kind =
        (own ? classify(own, sel.labels) : null) ??
        (section ? classify(section.text, sel.labels) : null);
      if (!kind) continue;
      push(out, {
        ...kind,
        used_pct: Math.min(100, Math.max(0, (val / max) * 100)),
        ...(section ? { resets_at: resetFrom(section.text, sel, now) } : {}),
      });
    }
  }
  return out;
}

function byText(root: ParentNode, sel: Selectors["usagePage"], now: number) {
  const out: UsageWindow[] = [];
  for (const q of sel.sectionSelectors) {
    for (const el of Array.from(root.querySelectorAll(q))) {
      const text = clean(el.textContent);
      if (text.length === 0 || text.length > 300) continue;
      const kind = classify(text, sel.labels);
      const pct = firstMatch(sel.percentPatterns, text);
      if (!kind || !pct?.[1]) continue;
      const n = toNumber(pct[1]);
      if (n === null || n > 100) continue;
      push(out, { ...kind, used_pct: n, resets_at: resetFrom(text, sel, now) });
    }
    if (out.length > 0) break;
  }
  return out;
}

function stripUndefined(w: UsageWindow): UsageWindow {
  const r: UsageWindow = {
    kind: w.kind,
    used_pct: Math.round(w.used_pct * 10) / 10,
  };
  if (w.label !== undefined) r.label = w.label;
  if (w.resets_at !== undefined) r.resets_at = w.resets_at;
  return r;
}

/** Kullanım sayfasını okur. Hiçbir strateji sonuç vermezse `windows` boştur. */
export function readUsagePage(
  root: ParentNode,
  sel: Selectors,
  now: number,
): UsageReading {
  const page = sel.usagePage;
  let windows = byProgress(root, page, now);
  let strategy: UsageReading["strategy"] = "progress";
  if (windows.length === 0) {
    windows = byText(root, page, now);
    strategy = windows.length > 0 ? "text" : "none";
  }
  const bodyText = clean(
    (root as ParentNode & { textContent?: string | null }).textContent ?? "",
  ).slice(0, 20_000);
  const plan = firstMatch(page.planPatterns, bodyText)?.[1];
  let progressFound = 0;
  for (const q of page.progressSelectors)
    progressFound += root.querySelectorAll(q).length;
  const percentTextFound = firstMatch(page.percentPatterns, bodyText) !== null;
  return {
    windows: windows.map(stripUndefined),
    strategy,
    diag: { progressFound: Math.min(progressFound, 1000), percentTextFound },
    ...(plan ? { plan: plan.replace(/\s+/g, " ") } : {}),
  };
}

const kindOf = (word: string | undefined): WindowKind =>
  word && /week|haft/i.test(word) ? "weekly" : "session";

/**
 * Sohbet sayfasındaki limit uyarısını okur (yaklaşık; Cova bunu "tahmini"
 * sayar). Yalnızca yüzde içeren ya da limitin dolduğunu söyleyen afişler sayılır.
 */
export function readChatBanner(
  root: ParentNode,
  sel: Selectors,
): UsageWindow[] {
  const cfg = sel.chatBanner;
  const out: UsageWindow[] = [];
  for (const q of cfg.bannerSelectors) {
    for (const el of Array.from(root.querySelectorAll(q))) {
      const text = clean(el.textContent).slice(0, cfg.maxScanChars);
      if (!text) continue;
      const used = firstMatch(cfg.usedPatterns, text);
      if (used) {
        // Desenlerde sayı ve pencere kelimesi farklı sırada olabilir.
        // Eşleşmeyen isteğe bağlı gruplar çalışma anında `undefined` olur.
        const groups: (string | undefined)[] = used.slice(1);
        const num = groups.find((g) => g !== undefined && /^\d+$/.test(g));
        const word = groups.find((g) => g !== undefined && !/^\d+$/.test(g));
        const n = num === undefined ? null : toNumber(num);
        if (n !== null && n <= 100)
          push(out, { kind: kindOf(word), used_pct: n });
        continue;
      }
      const done = firstMatch(cfg.exhaustedPatterns, text);
      if (done) push(out, { kind: kindOf(done[1]), used_pct: 100 });
    }
  }
  return out;
}
