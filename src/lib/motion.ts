/**
 * Hareket ve geometri sabitleri (ARCHITECTURE.md §9.2, §25). Boyutlar mantıksal
 * pikseldir ve `src-tauri/src/window.rs` ile `cova-core/src/dock.rs` ile uyumludur.
 *
 * 16 Aralık 2026 tasarım güncellemesi ("kenardan bakan yaratık", §26): ada
 * görev çubuğunun üst çizgisine sıfır oturan, çizginin altından kafasını uzatan
 * minik, simsiyah bir kabartıdır (boşta ~64×16 px). İçindeki karanlıktan iki göz
 * bakar. Açılırken tabandan yukarı doğru büyür. Üst kenar seçilirse geometri
 * aynalanır.
 */
import type { Transition } from "motion/react";
import type { DockEdge } from "../ipc/bindings/DockEdge";
import type { IslandMode } from "../ipc/bindings/IslandMode";
import type { IslandPlacement } from "../ipc/bindings/IslandPlacement";

export const WINDOW_WIDTH = 760;
export const WINDOW_HEIGHT = 420;
/** Üst kenarda kapsülün pencerenin üst kenarına uzaklığı (gölge payı). */
export const TOP_OFFSET = 8;
/** Alt kenarda ada pencerenin (yani çalışma alanının) altına sıfır oturur. */
export const BOTTOM_OFFSET = 0;
/** Ada, kenara yakın konumlarda bile pencerenin içinde bu kadar pay bırakır. */
export const SIDE_PAD = 4;
/** Otomatik gizlemede ince ışık çizgisinin imleçle yakalanabilen yüksekliği. */
export const LINE_HIT_HEIGHT = 12;

/** Bir köşenin eliptik yarıçapı. */
export interface Corner {
  rx: number;
  ry: number;
}

export interface Shape {
  width: number;
  height: number;
  /** Tabana bakmayan iki köşenin kemeri. */
  arch: Corner;
  /** Tabana oturan iki köşenin küçük yarıçapı. */
  base: number;
}

export const SHAPES: Record<IslandMode, Shape> = {
  // Bekleme: 56×28 px'lik tam yarım daire "mağara ağzı"; içinden bakan iki göz.
  // Yarı genişlik `cova-core/src/dock.rs::IDLE_HALF_WIDTH` ile aynıdır.
  idle: { width: 56, height: 28, arch: { rx: 28, ry: 28 }, base: 0 },
  // Compact: dar kubbe; ortada gözler, iki yanda gözlere yaslanan birer kısa bilgi.
  compact: { width: 160, height: 30, arch: { rx: 64, ry: 30 }, base: 2 },
  expanded: { width: 560, height: 268, arch: { rx: 44, ry: 44 }, base: 4 },
};

/** Bildirim kapsülü compact'tan biraz geniştir. */
export const NOTIFICATION_SHAPE: Shape = {
  width: 288,
  height: 34,
  arch: { rx: 44, ry: 32 },
  base: 3,
};

/**
 * Otomatik gizleme: boştayken ada düz bir çizgi yerine kenarda parlayan minik bir
 * yarım ay (mağara ağzı) olarak kalır. Yüksekliği 8 px'in altındadır ("line").
 */
export const LINE_SHAPE: Shape = {
  width: 30,
  height: 7,
  arch: { rx: 15, ry: 7 },
  base: 0,
};
/** Minik ağız küçük olduğundan imleçle yakalanabilen en dar genişlik. */
export const LINE_HIT_WIDTH = 56;

/** Büyürken biraz esnek, küçülürken daha sıkı yay. */
export const SPRING_GROW: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 32,
  mass: 0.9,
};
export const SPRING_SHRINK: Transition = {
  type: "spring",
  stiffness: 520,
  damping: 42,
  mass: 0.9,
};
export const FADE: Transition = { duration: 0.16, ease: [0.2, 0, 0, 1] };

/** İmleç gecikmeleri (ms). */
export const HOVER_IN_MS = 150;
export const HOVER_OUT_MS = 400;

/** Genişlik ölçeği ayarının sınırları (`cova-core` ile aynı). */
export const SCALE_MIN = 0.8;
export const SCALE_MAX = 1.4;

export function clampScale(scale: number | undefined): number {
  if (scale === undefined || !Number.isFinite(scale)) return 1;
  return Math.min(SCALE_MAX, Math.max(SCALE_MIN, scale));
}

/** Pencerenin mantıksal genişliği; `window.rs::window_size` ile aynı kural. */
export function windowWidthFor(scale: number): number {
  return WINDOW_WIDTH * Math.max(1, clampScale(scale));
}

export function windowHeightFor(scale: number): number {
  return WINDOW_HEIGHT * Math.max(1, clampScale(scale));
}

/** Rust yerleşimi henüz bildirmediyse: alt kenar, ortada. */
export const DEFAULT_PLACEMENT: IslandPlacement = {
  edge: "bottom",
  anchorX: WINDOW_WIDTH / 2,
  dragging: false,
};

/**
 * Ölçeklenmemiş "çerçeve" koordinatları. Arayüz bu boyutta bir çerçeve çizer ve
 * onu `scale(s)` ile (sol üstten) büyütür; böylece kenar ve ağız konumu ölçekten
 * bağımsız hesaplanır.
 */
export function frameSize(scale: number) {
  const s = clampScale(scale);
  return { width: windowWidthFor(s) / s, height: windowHeightFor(s) / s };
}

/**
 * Adanın çerçevedeki yatay merkezi. Rust'ın bildirdiği ağız konumu (`anchorX`,
 * pencere px) çerçeveye çevrilir ve adanın o anki genişliği pencereden taşmayacak
 * biçimde kırpılır: sol/sağ kenara taşınmış ada açılınca içeri doğru kayar.
 */
export function islandCenterX(
  shape: Shape,
  placement: IslandPlacement,
  scale: number,
): number {
  const s = clampScale(scale);
  const { width } = frameSize(s);
  const anchor = Number.isFinite(placement.anchorX)
    ? placement.anchorX / s
    : width / 2;
  const lo = shape.width / 2 + SIDE_PAD;
  const hi = width - shape.width / 2 - SIDE_PAD;
  if (hi < lo) return width / 2;
  return Math.min(hi, Math.max(lo, anchor));
}

/** Adanın çerçevedeki dikdörtgeni (ölçeklenmemiş). */
export function islandBox(
  shape: Shape,
  placement: IslandPlacement,
  scale: number,
) {
  const { height: frameH } = frameSize(scale);
  const cx = islandCenterX(shape, placement, scale);
  const y =
    placement.edge === "bottom"
      ? frameH - shape.height - BOTTOM_OFFSET
      : TOP_OFFSET;
  return { x: cx - shape.width / 2, y, width: shape.width, height: shape.height };
}

/**
 * Adanın pencere içindeki dikdörtgeni (tıklama bölgesi, ölçekli). İnce ışık
 * çizgisi imleçle yakalanabilsin diye kenara doğru büyütülür.
 */
export function hitRegion(
  shape: Shape,
  scale: number,
  placement: IslandPlacement = DEFAULT_PLACEMENT,
) {
  const s = clampScale(scale);
  const box = islandBox(shape, placement, s);
  let { x, y, width, height } = box;
  if (height < LINE_HIT_HEIGHT) {
    const grow = LINE_HIT_HEIGHT - height;
    height = LINE_HIT_HEIGHT;
    if (placement.edge === "top") y = Math.max(0, y - grow / 2);
    else y -= grow;
    if (width < LINE_HIT_WIDTH) {
      x -= (LINE_HIT_WIDTH - width) / 2;
      width = LINE_HIT_WIDTH;
    }
  }
  return {
    x: x * s,
    y: y * s,
    width: width * s,
    height: height * s,
  };
}

export interface Corners {
  tl: Corner;
  tr: Corner;
  br: Corner;
  bl: Corner;
}

/** Kenara göre dört köşe: kemer tabanın karşısındadır. `grow` dış çizgiler içindir. */
export function cornersFor(shape: Shape, edge: DockEdge, grow = 0): Corners {
  const rx = Math.min(shape.arch.rx + grow, shape.width / 2 + grow);
  const ry = Math.min(shape.arch.ry + grow, shape.height + grow);
  const arch = { rx, ry };
  const b = shape.base + grow;
  const base = { rx: b, ry: b };
  return edge === "bottom"
    ? { tl: arch, tr: arch, br: base, bl: base }
    : { tl: base, tr: base, br: arch, bl: arch };
}

/** CSS `border-radius` (eliptik köşeler: yatay / dikey). */
export function borderRadiusCss(c: Corners): string {
  const px = (v: number) => `${String(Math.round(v * 100) / 100)}px`;
  return `${px(c.tl.rx)} ${px(c.tr.rx)} ${px(c.br.rx)} ${px(c.bl.rx)} / ${px(c.tl.ry)} ${px(c.tr.ry)} ${px(c.br.ry)} ${px(c.bl.ry)}`;
}

export function shapeFor(
  mode: IslandMode,
  notification: boolean,
  autoHide = false,
): Shape {
  if (notification && mode !== "expanded") return NOTIFICATION_SHAPE;
  if (mode === "idle" && autoHide) return LINE_SHAPE;
  return SHAPES[mode];
}

/** Adanın çerçevedeki ağız noktası: yatay merkez ve yaslandığı kenar. */
export interface Anchor {
  cx: number;
  edge: DockEdge;
}

/**
 * Adayla aynı merkeze ve kenara oturan bir katmanın konum stili. `outset`, katmanın
 * adanın tabanından dışarı taşma payıdır (kenar ışığı, ilerleme çizgisi).
 */
export function anchoredStyle(anchor: Anchor, outset = 0) {
  return anchor.edge === "bottom"
    ? { left: anchor.cx, bottom: BOTTOM_OFFSET - outset }
    : { left: anchor.cx, top: TOP_OFFSET - outset };
}
