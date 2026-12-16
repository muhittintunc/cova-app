import { describe, expect, it } from "vitest";
import type { IslandPlacement } from "../ipc/bindings/IslandPlacement";
import {
  DEFAULT_PLACEMENT,
  LINE_HIT_HEIGHT,
  LINE_SHAPE,
  NOTIFICATION_SHAPE,
  SHAPES,
  TOP_OFFSET,
  WINDOW_HEIGHT,
  WINDOW_WIDTH,
  anchoredStyle,
  borderRadiusCss,
  clampScale,
  cornersFor,
  frameSize,
  hitRegion,
  islandCenterX,
  shapeFor,
  windowHeightFor,
  windowWidthFor,
} from "./motion";

const at = (anchorX: number, edge: "bottom" | "top" = "bottom"): IslandPlacement => ({
  edge,
  anchorX,
  dragging: false,
});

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
    expect(windowHeightFor(1.4)).toBeCloseTo(WINDOW_HEIGHT * 1.4);
    // Çerçeve ölçekten bağımsızdır; küçülünce pencereyi doldurmak için büyür.
    expect(frameSize(1.4)).toEqual({ width: WINDOW_WIDTH, height: WINDOW_HEIGHT });
    expect(frameSize(0.8).width).toBeCloseTo(WINDOW_WIDTH / 0.8);
  });

  it("boşta kenardan bakan yaratık: ~64×16 yarım elips, kompakt iki bilgiye yetecek kadar", () => {
    expect(SHAPES.idle.width).toBeGreaterThanOrEqual(56);
    expect(SHAPES.idle.width).toBeLessThanOrEqual(72);
    expect(SHAPES.idle.height).toBeGreaterThanOrEqual(14);
    expect(SHAPES.idle.height).toBeLessThanOrEqual(18);
    // Kemer tam yarım elipstir: yatay yarıçap yarı genişlik, dikey yükseklik.
    expect(SHAPES.idle.arch).toEqual({
      rx: SHAPES.idle.width / 2,
      ry: SHAPES.idle.height,
    });
    // Rust tarafındaki bekleme yarı genişliğiyle aynı (cova-core/dock.rs).
    expect(SHAPES.idle.width / 2).toBe(32);
    expect(SHAPES.compact.width).toBeGreaterThan(SHAPES.idle.width);
    expect(SHAPES.expanded.height).toBeLessThan(WINDOW_HEIGHT);
  });

  it("alt kenarda ada tabana oturur ve ağız konumunda ortalanır", () => {
    const r = hitRegion(SHAPES.compact, 1, at(380));
    expect(r).toEqual({
      x: 380 - SHAPES.compact.width / 2,
      y: WINDOW_HEIGHT - SHAPES.compact.height,
      width: SHAPES.compact.width,
      height: SHAPES.compact.height,
    });
  });

  it("üst kenarda tepeden TOP_OFFSET kadar aşağıda durur", () => {
    const r = hitRegion(SHAPES.idle, 1, at(380, "top"));
    expect(r.y).toBe(TOP_OFFSET);
  });

  it("kenara taşınmış ada açılınca pencereden taşmaz, içeri kayar", () => {
    const left = hitRegion(SHAPES.expanded, 1, at(54));
    expect(left.x).toBeGreaterThanOrEqual(0);
    const right = hitRegion(SHAPES.expanded, 1, at(WINDOW_WIDTH - 54));
    expect(right.x + right.width).toBeLessThanOrEqual(WINDOW_WIDTH);
    // Boşta ise ağzın tam altında kalır.
    expect(islandCenterX(SHAPES.idle, at(70), 1)).toBe(70);
  });

  it("tıklama bölgesi ölçekle birlikte büyür ve pencereye sığar", () => {
    const w = windowWidthFor(1.4);
    const r = hitRegion(SHAPES.expanded, 1.4, at(w / 2));
    expect(r.width).toBeCloseTo(SHAPES.expanded.width * 1.4);
    expect(r.x).toBeCloseTo((w - r.width) / 2);
    expect(r.y + r.height).toBeCloseTo(windowHeightFor(1.4));
  });

  it("ince ışık çizgisi imleçle yakalanabilsin diye kenara doğru büyür", () => {
    const r = hitRegion(LINE_SHAPE, 1, at(380));
    expect(r.height).toBe(LINE_HIT_HEIGHT);
    expect(r.y + r.height).toBe(WINDOW_HEIGHT);
  });

  it("kemer tabanın karşısındadır", () => {
    const bottom = cornersFor(SHAPES.idle, "bottom");
    expect(bottom.tl.rx).toBeGreaterThan(bottom.bl.rx);
    const top = cornersFor(SHAPES.idle, "top");
    expect(top.bl.ry).toBeGreaterThan(top.tl.ry);
    expect(borderRadiusCss(bottom)).toBe("32px 32px 0px 0px / 16px 16px 0px 0px");
  });

  it("bildirim ve otomatik gizleme biçimleri", () => {
    expect(shapeFor("idle", true)).toBe(NOTIFICATION_SHAPE);
    expect(shapeFor("expanded", true)).toBe(SHAPES.expanded);
    expect(shapeFor("idle", false, true)).toBe(LINE_SHAPE);
    expect(shapeFor("compact", false, true)).toBe(SHAPES.compact);
  });

  it("katmanlar adayla aynı kenara oturur", () => {
    expect(anchoredStyle({ cx: 100, edge: "bottom" }, 2)).toEqual({ left: 100, bottom: -2 });
    expect(anchoredStyle({ cx: 100, edge: "top" }, 2)).toEqual({
      left: 100,
      top: TOP_OFFSET - 2,
    });
    expect(DEFAULT_PLACEMENT.edge).toBe("bottom");
  });
});
