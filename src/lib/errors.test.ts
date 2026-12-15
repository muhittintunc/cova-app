import { describe, expect, it } from "vitest";
import { i18n, setLanguage } from "../i18n";
import { describeError, licenseErrorKey, lockedFeature } from "./errors";

describe("komut hataları", () => {
  it("Pro kilidini tanır", () => {
    expect(lockedFeature("pro_required:drop_shelf")).toBe("drop_shelf");
    expect(lockedFeature("pro_required:yok")).toBeNull();
    expect(lockedFeature("başka bir hata")).toBeNull();
  });

  it("lisans hatasını tanır, bilinmeyeni genel metne düşürür", () => {
    expect(licenseErrorKey("license_error:expired")).toBe("expired");
    expect(licenseErrorKey("license_error:tuhaf")).toBe("unknown");
    expect(licenseErrorKey("expired")).toBeNull();
  });

  it("okunur metin üretir", () => {
    setLanguage("tr");
    const t = i18n.t.bind(i18n);
    expect(describeError("pro_required:clipboard_history", t)).toBe(
      "Akıllı pano Pro sürümde açılır.",
    );
    expect(describeError("license_error:bad_signature", t)).toBe(
      "Anahtar imzası doğrulanamadı.",
    );
    expect(describeError(new Error("disk dolu"), t)).toBe("disk dolu");
  });
});
