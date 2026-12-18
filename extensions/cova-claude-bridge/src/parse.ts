/**
 * claude.ai sayfalarından kullanım okuma. Saf fonksiyonlardır; DOM ve seçiciler
 * dışarıdan verilir, böylece test edilir ve sayfa değişince yalnızca
 * `selectors.json` güncellenir.
 *
 * Stratejiler `usagePage.strategies` sırasıyla denenir (yoksa aşağıdaki sıra);
 * ilk sonuç veren kullanılır:
 * 1. `progress`: `role=progressbar` / `<progress>` öğeleri (aria-valuenow).
 * 2. `aria`: yüzdeyi erişilebilirlik metninde taşıyan öğeler
 *    (`aria-label`, `aria-valuetext`, `title`).
 * 3. `text`: bölüm metninde "%42" / "42% used" gibi bir yüzde.
 * 4. `structural`: başlık gibi kısa bir etiket öğesinden başlayıp kardeş ve
 *    üst öğelerde yüzde arar; sayfa sınıf adları değişse de çalışsın diye.
 * Her bulgunun penceresi, aynı bölümdeki etiket metninden çıkarılır.
 */
import type { UsageWindow, WindowKind } from "./protocol";

export type Strategy = "progress" | "aria" | "text" | "structural";

export const DEFAULT_STRATEGIES: readonly Strategy[] = [
  "progress",
  "aria",
  "text",
  "structural",
];

/** Bu uzantının okuyabildiği en yeni `selectors.json` şeması. */
export const SUPPORTED_SCHEMA = 2;

export interface Selectors {
  /** Yoksa 1 sayılır (Faz 3 dosyası). */
  schema?: number;
  version: string;
  usagePage: {
    pathPattern: string;
    /** Denenecek stratejiler ve sırası. */
    strategies?: Strategy[];
    /** `aria` stratejisi: yüzdeyi erişilebilirlik metninde taşıyan öğeler. */
    ariaSelectors?: string[];
    /** `structural` stratejisi: etiket öğeleri ve arama derinliği. */
    structural?: { labelSelectors: string[]; maxDepth: number };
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
  strategy: Strategy | "none";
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

/**
 * Geçersiz bir CSS seçicisi (ör. uzaktan gelen dosyada) tüm okumayı
 * düşürmesin: hatalı seçici boş sonuç sayılır.
 */
function qsa(root: ParentNode, q: string): Element[] {
  try {
    return Array.from(root.querySelectorAll(q));
  } catch {
    return [];
  }
}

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
    for (const el of qsa(root, q)) {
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

/** Bir metindeki ilk geçerli yüzde (0–100). */
function percentIn(text: string, sel: Selectors["usagePage"]): number | null {
  const pct = firstMatch(sel.percentPatterns, text);
  if (!pct?.[1]) return null;
  const n = toNumber(pct[1]);
  return n === null || n > 100 ? null : n;
}

function byAria(root: ParentNode, sel: Selectors["usagePage"], now: number) {
  const out: UsageWindow[] = [];
  for (const q of sel.ariaSelectors ?? []) {
    for (const el of qsa(root, q)) {
      const own = clean(
        [
          el.getAttribute("aria-label"),
          el.getAttribute("aria-valuetext"),
          el.getAttribute("title"),
        ]
          .filter(Boolean)
          .join(" "),
      );
      if (!own || own.length > 300) continue;
      const n = percentIn(own, sel);
      if (n === null) continue;
      const section = sectionOf(el, sel);
      const kind =
        classify(own, sel.labels) ??
        (section ? classify(section.text, sel.labels) : null);
      if (!kind) continue;
      push(out, {
        ...kind,
        used_pct: n,
        resets_at: resetFrom(section?.text ?? own, sel, now),
      });
    }
  }
  return out;
}

/**
 * Kısa bir etiket öğesinden (başlık, `<p>`, `<span>`) başlar; önce kendi
 * kardeşlerinde, sonra her üst düzeyde yüzde arar. Bölüm metni uzun olduğu
 * için `text` stratejisinin atladığı sayfalar içindir.
 */
function byStructure(
  root: ParentNode,
  sel: Selectors["usagePage"],
  now: number,
) {
  const out: UsageWindow[] = [];
  const cfg = sel.structural;
  if (!cfg) return out;
  const depth = Math.max(0, Math.min(cfg.maxDepth, 6));
  for (const q of cfg.labelSelectors) {
    for (const label of qsa(root, q)) {
      const own = clean(label.textContent);
      if (!own || own.length > 80) continue;
      const kind = classify(own, sel.labels);
      if (!kind) continue;
      let scope: Element | null = label;
      for (let d = 0; scope && d <= depth; d += 1) {
        const sibs: Element[] = scope.parentElement
          ? Array.from(scope.parentElement.children)
          : [scope];
        const text = clean(sibs.map((e) => e.textContent).join(" "));
        if (text.length > 600) break;
        const n = percentIn(text, sel);
        if (n !== null) {
          push(out, { ...kind, used_pct: n, resets_at: resetFrom(text, sel, now) });
          break;
        }
        scope = scope.parentElement;
      }
    }
  }
  return out;
}

function byText(root: ParentNode, sel: Selectors["usagePage"], now: number) {
  const out: UsageWindow[] = [];
  for (const q of sel.sectionSelectors) {
    for (const el of qsa(root, q)) {
      const text = clean(el.textContent);
      if (text.length === 0 || text.length > 300) continue;
      const kind = classify(text, sel.labels);
      if (!kind) continue;
      const n = percentIn(text, sel);
      if (n === null) continue;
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
  const runners: Record<
    Strategy,
    (r: ParentNode, s: Selectors["usagePage"], n: number) => UsageWindow[]
  > = {
    progress: byProgress,
    aria: byAria,
    text: byText,
    structural: byStructure,
  };
  let windows: UsageWindow[] = [];
  let strategy: UsageReading["strategy"] = "none";
  for (const name of page.strategies ?? DEFAULT_STRATEGIES) {
    const run = runners[name];
    windows = run(root, page, now);
    if (windows.length > 0) {
      strategy = name;
      break;
    }
  }
  const bodyText = clean(
    (root as ParentNode & { textContent?: string | null }).textContent ?? "",
  ).slice(0, 20_000);
  const plan = firstMatch(page.planPatterns, bodyText)?.[1];
  let progressFound = 0;
  for (const q of page.progressSelectors) progressFound += qsa(root, q).length;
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
    for (const el of qsa(root, q)) {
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

const isStrArr = (v: unknown, min = 0): v is string[] =>
  Array.isArray(v) &&
  v.length >= min &&
  v.length <= 64 &&
  v.every((x) => typeof x === "string" && x.length > 0 && x.length <= 300);

function regexesCompile(list: string[]): boolean {
  try {
    for (const p of list) new RegExp(p, "i");
    return true;
  } catch {
    return false;
  }
}

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/**
 * Bir seçici dosyasının şeklini ve düzenli ifadelerini denetler. Uzaktan
 * gelen ya da bozulmuş bir dosya uzantıyı çökertmesin diye her yükleme bundan
 * geçer; uymayan dosya yerine paketteki dosya kullanılır.
 */
export function validateSelectors(v: unknown): Selectors | null {
  if (!isObj(v)) return null;
  const schema = v.schema === undefined ? 1 : v.schema;
  if (typeof schema !== "number" || schema < 1 || schema > SUPPORTED_SCHEMA)
    return null;
  if (typeof v.version !== "string" || !/^\d+(\.\d+){0,3}$/.test(v.version))
    return null;
  const u = v.usagePage;
  const c = v.chatBanner;
  if (!isObj(u) || !isObj(c)) return null;
  if (typeof u.pathPattern !== "string") return null;
  if (
    !isStrArr(u.sectionSelectors) ||
    !isStrArr(u.progressSelectors) ||
    !isStrArr(u.percentPatterns, 1) ||
    !isStrArr(u.resetPatterns) ||
    !isStrArr(u.planPatterns)
  )
    return null;
  const labels = u.labels;
  if (
    !isObj(labels) ||
    !isStrArr(labels.session, 1) ||
    !isStrArr(labels.weekly, 1) ||
    !isStrArr(labels.weeklyModel)
  )
    return null;
  if (u.strategies !== undefined) {
    if (
      !isStrArr(u.strategies, 1) ||
      !u.strategies.every((s) => (DEFAULT_STRATEGIES as string[]).includes(s))
    )
      return null;
  }
  if (u.ariaSelectors !== undefined && !isStrArr(u.ariaSelectors)) return null;
  if (u.structural !== undefined) {
    const st = u.structural;
    if (
      !isObj(st) ||
      !isStrArr(st.labelSelectors) ||
      typeof st.maxDepth !== "number" ||
      !Number.isInteger(st.maxDepth) ||
      st.maxDepth < 0 ||
      st.maxDepth > 6
    )
      return null;
  }
  if (
    !isStrArr(c.bannerSelectors) ||
    !isStrArr(c.usedPatterns) ||
    !isStrArr(c.exhaustedPatterns) ||
    typeof c.maxScanChars !== "number" ||
    c.maxScanChars < 1 ||
    c.maxScanChars > 5000
  )
    return null;
  if (
    !regexesCompile([
      u.pathPattern,
      ...u.percentPatterns,
      ...u.resetPatterns,
      ...u.planPatterns,
      ...c.usedPatterns,
      ...c.exhaustedPatterns,
    ])
  )
    return null;
  return v as unknown as Selectors;
}

/** "2026.12.2" > "2026.12.1"; sayısal parça karşılaştırması. */
export function compareVersions(a: string, b: string): number {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d > 0 ? 1 : -1;
  }
  return 0;
}
