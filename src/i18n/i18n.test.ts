import { describe, expect, it } from "vitest";
import en from "./en.json";
import tr from "./tr.json";
import { i18n, setLanguage } from "./index";

function keys(o: object, prefix = ""): string[] {
  return Object.entries(o).flatMap(([k, v]: [string, unknown]) =>
    typeof v === "object" && v !== null
      ? keys(v, `${prefix}${k}.`)
      : [`${prefix}${k}`],
  );
}

describe("çeviriler", () => {
  it("TR ve EN aynı anahtarlara sahip", () => {
    expect(keys(en).sort()).toEqual(keys(tr).sort());
  });

  it("dil değiştirilebilir ve değişkenler yerleşir", () => {
    setLanguage("en");
    expect(i18n.t("notification.batteryLow", { pct: 15 })).toBe(
      "Battery low: 15%",
    );
    setLanguage("tr");
    expect(i18n.t("notification.batteryLow", { pct: 15 })).toBe(
      "Pil azaldı: %15",
    );
  });
});
