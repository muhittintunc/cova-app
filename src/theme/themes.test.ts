import { describe, expect, it } from "vitest";
import { applyTheme, tintFrom } from "./themes";

describe("tema motoru", () => {
  it("bozuk paletlerde yedek renk kullanır", () => {
    expect(tintFrom(null).primary).toBe("#6D5DFC");
  });

  it("kök öğeye tema ve renkleri yazar", () => {
    const el = document.createElement("div");
    applyTheme(el, "pure_oled", null, true);
    expect(el.dataset.theme).toBe("pure_oled");
    expect(el.dataset.reducedMotion).toBe("true");
    expect(el.style.getPropertyValue("--tint-a")).toBe("#6D5DFC");
  });
});
