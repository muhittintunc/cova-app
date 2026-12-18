/** Faz 5 arayüz testleri: Ayarlar Stüdyosu, Pro kilidi, lisans ve ilk açılış. */
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { i18n } from "../i18n";
import { setTransport } from "../ipc/transport";
import { initialData, useDataStore } from "../stores/data";
import {
  FakeTransport,
  freeLicense,
  proLicense,
  settingsFixture,
} from "../test/fakeTransport";
import { STEPS } from "./Onboarding";
import { confirmDialog } from "./sections/License";
import { DEFAULT_SHORTCUTS, SHORTCUT_ACTIONS } from "./sections/Shortcuts";
import { SettingsApp } from "./SettingsApp";
import { parseRoute, useStudio } from "./store";

let fake: FakeTransport;
const realAsk = confirmDialog.ask;

function resetStudio() {
  useStudio.setState({
    route: "general",
    settings: null,
    license: null,
    appInfo: null,
    update: null,
    error: null,
    savedAt: null,
  });
}

async function mount(hash = "#/general") {
  window.history.replaceState(null, "", hash);
  render(
    <I18nextProvider i18n={i18n}>
      <SettingsApp />
    </I18nextProvider>,
  );
  await screen.findByRole(hash === "#/onboarding" ? "heading" : "navigation");
}

beforeEach(async () => {
  fake = new FakeTransport();
  setTransport(fake);
  resetStudio();
  useDataStore.setState(initialData);
  await i18n.changeLanguage("tr");
});

afterEach(() => {
  confirmDialog.ask = realAsk;
  window.history.replaceState(null, "", "#/");
});

describe("parseRoute", () => {
  it("bilinen bölümleri ve ilk açılışı tanır", () => {
    expect(parseRoute("#/license")).toBe("license");
    expect(parseRoute("#/onboarding")).toBe("onboarding");
    expect(parseRoute("#/ai?x=1")).toBe("ai");
  });
  it("bilinmeyeni Genel'e düşürür", () => {
    expect(parseRoute("")).toBe("general");
    expect(parseRoute("#/yok")).toBe("general");
  });
});

describe("Ayarlar Stüdyosu", () => {
  it("pencereyi işaretler, adresteki bölümü açar ve gezinir", async () => {
    await mount("#/license");
    expect(document.documentElement.dataset.window).toBe("settings");
    expect(
      screen.getByRole("button", { name: /Lisans/, current: "page" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Görünüm/ }));
    expect(useStudio.getState().route).toBe("appearance");
    expect(window.location.hash).toBe("#/appearance");
  });

  it("Rust'tan gelen gezinme olayıyla bölüm değiştirir", async () => {
    await mount();
    act(() => {
      fake.emit("settings://navigate", "about");
    });
    expect(useStudio.getState().route).toBe("about");
  });

  it("ücretsiz sürümde Pro temaları kilitler", async () => {
    await mount("#/appearance");
    const radios = screen.getAllByRole("radio");
    const locked = radios.filter((r) => (r as HTMLButtonElement).disabled);
    const open = radios.filter((r) => !(r as HTMLButtonElement).disabled);
    expect(open).toHaveLength(2);
    expect(locked.length).toBeGreaterThan(0);
  });

  it("Pro kilidi açılınca tüm temalar seçilebilir", async () => {
    fake.reply("license_state", proLicense);
    await mount("#/appearance");
    for (const r of screen.getAllByRole("radio")) {
      expect((r as HTMLButtonElement).disabled).toBe(false);
    }
  });

  it("kilitli ayara dokununca Rust'ın hatasını anlaşılır gösterir", async () => {
    fake.reply("settings_update", new Error("pro_required:drop_shelf"));
    await mount();
    await act(async () => {
      await useStudio.getState().save({ general: { autoHide: true } });
    });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Drop Shelf");
    // Reddedilen yamadan sonra gerçek durum yeniden okunur.
    expect(fake.called("settings_get").length).toBeGreaterThan(1);
  });

  it("kayıttan sonra Kaydedildi yazar", async () => {
    fake.reply("settings_update", settingsFixture);
    await mount();
    await act(async () => {
      await useStudio.getState().save({ general: { autoHide: true } });
    });
    expect(await screen.findByText("Kaydedildi")).toBeTruthy();
  });
});

describe("Genel: kenar ve yatay konum", () => {
  it("Sol/Orta/Sağ ve kenar seçimi kaydedilir; üst boşluk yalnızca üstte görünür", async () => {
    fake.reply("settings_update", settingsFixture);
    await mount();
    expect(screen.queryByLabelText("Üst boşluk")).toBeNull();
    const pos = screen.getByLabelText<HTMLSelectElement>("Yatay konum");
    expect(pos.value).toBe("0.5");
    fireEvent.change(pos, { target: { value: "1" } });
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { general: { horizontalOffset: 1 } },
      });
    });
    fireEvent.change(screen.getByLabelText("Kenar"), {
      target: { value: "top" },
    });
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { general: { dockEdge: "top" } },
      });
    });
  });

  it("sürüklenmiş ara konum özel olarak görünür", async () => {
    fake.reply("settings_get", {
      ...settingsFixture,
      general: {
        ...settingsFixture.general,
        horizontalOffset: 0.27,
        dockEdge: "top",
      },
    });
    await mount();
    const pos = screen.getByLabelText<HTMLSelectElement>("Yatay konum");
    expect(pos.value).toBe("custom");
    expect(screen.getByText("Özel (%27)")).toBeTruthy();
    expect(screen.getByLabelText("Üst boşluk")).toBeTruthy();
  });

  it("menüde Cova logosu görünür", async () => {
    await mount();
    expect(screen.getAllByTestId("cova-logo").length).toBeGreaterThan(0);
  });
});

describe("Lisans", () => {
  it("geliştirici kilidi onay ister; vazgeçilirse komut gitmez", async () => {
    confirmDialog.ask = () => false;
    await mount("#/license");
    fireEvent.click(
      screen.getByRole("switch", { name: /Tüm Pro özellikleri aç/ }),
    );
    await act(async () => {
      await Promise.resolve();
    });
    expect(fake.called("license_set_dev_unlock")).toHaveLength(0);
  });

  it("onaylanınca kilidi açar ve görünümü günceller", async () => {
    confirmDialog.ask = () => true;
    fake.reply("license_set_dev_unlock", proLicense);
    await mount("#/license");
    fireEvent.click(
      screen.getByRole("switch", { name: /Tüm Pro özellikleri aç/ }),
    );
    await waitFor(() => {
      expect(useStudio.getState().license?.entitlements.tier).toBe("pro");
    });
    expect(fake.called("license_set_dev_unlock")[0]?.args).toEqual({
      on: true,
    });
  });

  it("geçersiz anahtarın nedenini gösterir", async () => {
    fake.reply("license_activate", new Error("license_error:bad_signature"));
    await mount("#/license");
    const input = screen.getByLabelText("Lisans anahtarı");
    expect((input as HTMLInputElement).type).toBe("password");
    fireEvent.change(input, { target: { value: "COVA-DEV-xyz" } });
    fireEvent.submit(input.closest("form") as HTMLFormElement);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent.length).toBeGreaterThan(0);
    expect(fake.called("license_activate")[0]?.args).toEqual({
      key: "COVA-DEV-xyz",
    });
  });

  it("Aşama 2: denemeden kalan günleri ve Free'de Pro'ya Geç düğmesini gösterir", async () => {
    fake.reply("license_state", {
      ...proLicense,
      entitlements: { ...proLicense.entitlements, source: "trial" },
      trialEndsAt: Math.floor(Date.now() / 1000) + 5 * 86_400,
      trialDaysLeft: 5,
    });
    await mount("#/license");
    expect(screen.getByTestId("trial-status").textContent).toBe(
      "Pro denemesi: 5 gün kaldı",
    );
    expect(screen.getByText("Pro denemesi")).toBeTruthy();
    expect(screen.queryByTestId("upgrade-license")).toBeNull();
  });

  it("deneme bitince bunu söyler; Pro'ya Geç anahtar kutusuna odaklar", async () => {
    fake.reply("license_state", { ...freeLicense, trialDaysLeft: 0 });
    await mount("#/license");
    expect(screen.getByTestId("trial-status").textContent).toBe(
      "Pro denemesi bitti",
    );
    fireEvent.click(screen.getByTestId("upgrade-license"));
    expect(document.activeElement).toBe(
      screen.getByLabelText("Lisans anahtarı"),
    );
  });

  it("kilitli tema ve modül satırlarındaki Pro'ya Geç Lisans sayfasına götürür", async () => {
    await mount("#/appearance");
    fireEvent.click(screen.getByTestId("upgrade-themes"));
    expect(useStudio.getState().route).toBe("license");
  });

  it("Adım 3/3: satın alma sayfası varsa Pro'ya Geç onu açar ve Lisans'a götürür", async () => {
    fake.reply("license_state", { ...freeLicense, purchaseLink: true });
    await mount("#/appearance");
    fireEvent.click(screen.getByTestId("upgrade-themes"));
    expect(useStudio.getState().route).toBe("license");
    await waitFor(() => {
      expect(fake.called("license_open_purchase")).toHaveLength(1);
    });
  });

  it("Adım 3/3: Polar yapılandırılmamışsa bunu açıkça söyler", async () => {
    await mount("#/license");
    expect(screen.getByTestId("purchase-not-configured")).toBeTruthy();
  });

  it("Adım 3/3: Polar yapılandırılmışsa uyarı görünmez", async () => {
    fake.reply("license_state", { ...freeLicense, purchaseConfigured: true });
    await mount("#/license");
    expect(screen.queryByTestId("purchase-not-configured")).toBeNull();
  });

  it("Adım 3/3: cihaz sınırına ulaşan anahtarda anlaşılır hata verir", async () => {
    fake.reply("license_state", { ...freeLicense, purchaseConfigured: true });
    fake.reply("license_activate", new Error("license_error:activation_limit"));
    await mount("#/license");
    const input = screen.getByLabelText("Lisans anahtarı");
    fireEvent.change(input, { target: { value: "ABCD-1234-EFGH" } });
    fireEvent.submit(input.closest("form") as HTMLFormElement);
    expect(await screen.findByText(/cihaz sınırına ulaştı/)).toBeTruthy();
  });

  it("Adım 3/3: satın alınan lisansta cihaz bilgisini ve onaylı kaldırmayı gösterir", async () => {
    const now = Math.floor(Date.now() / 1000);
    const purchased = {
      ...proLicense,
      entitlements: {
        ...proLicense.entitlements,
        source: "purchased" as const,
      },
      purchaseConfigured: true,
      keyHint: "WXYZ",
      purchase: {
        deviceLimit: 3,
        validatedAt: now,
        offlineUntil: now + 14 * 86_400,
        expiresAt: null,
      },
    };
    fake.reply("license_state", purchased);
    fake.reply("license_deactivate_device", freeLicense);
    await mount("#/license");
    expect(screen.getByTestId("device-limit").textContent).toBe(
      "Lisans başına en fazla 3 cihaz",
    );
    // Satın alınan anahtar "Anahtarı kaldır" ile değil, cihazdan kaldırılarak silinir.
    expect(
      screen.queryByRole("button", { name: "Anahtarı kaldır" }),
    ).toBeNull();
    const remove = screen.getByRole("button", {
      name: "Bu bilgisayardan lisansı kaldır",
    });
    confirmDialog.ask = () => false;
    fireEvent.click(remove);
    expect(fake.called("license_deactivate_device")).toHaveLength(0);
    confirmDialog.ask = () => true;
    fireEvent.click(remove);
    await waitFor(() => {
      expect(useStudio.getState().license?.entitlements.tier).toBe("free");
    });
    expect(fake.called("license_deactivate_device")).toHaveLength(1);
  });

  it("saklı anahtarın yalnızca son karakterlerini gösterir", async () => {
    fake.reply("license_state", { ...freeLicense, keyHint: "AB12" });
    await mount("#/license");
    expect(screen.getByText(/AB12/)).toBeTruthy();
  });
});

describe("İlk açılış sihirbazı", () => {
  it("tüm adımları gezip bitirir", async () => {
    fake.reply("onboarding_finish", settingsFixture);
    await mount("#/onboarding");
    expect(screen.getByTestId("onboarding")).toBeTruthy();
    for (let i = 0; i < STEPS.length - 1; i++) {
      fireEvent.click(screen.getByRole("button", { name: "İleri" }));
    }
    expect(screen.queryByRole("button", { name: "Atla" })).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: "Cova'yı kullanmaya başla" }),
    );
    await waitFor(() => {
      expect(fake.called("onboarding_finish")).toHaveLength(1);
    });
  });

  it("Atla ile hemen biter, Geri ile önceki adıma döner", async () => {
    await mount("#/onboarding");
    fireEvent.click(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getByText("Adım 2/8")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Geri" }));
    expect(screen.getByText("Adım 1/8")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Atla" }));
    await waitFor(() => {
      expect(fake.called("onboarding_finish")).toHaveLength(1);
    });
  });
});

describe("Odak Stüdyosu ve ilk dosya adımı (§26)", () => {
  it("Ayarlar'da Odak bölümü yok; menüdeki bağlantı Odak Stüdyosu'nu açar", async () => {
    expect(parseRoute("#/focus")).toBe("general");
    await mount("#/general");
    const link = screen.getByRole("button", { name: "Odak Stüdyosu" });
    fireEvent.click(link);
    await waitFor(() => {
      expect(fake.called("focus_open_window")).toHaveLength(1);
    });
  });

  it("ilk dosya adımı rafa yeni gelen öğeyi bekler ve yakaladığını söyler", async () => {
    fake.reply("license_state", proLicense);
    await mount("#/onboarding");
    const drop = STEPS.indexOf("drop");
    expect(drop).toBeGreaterThan(STEPS.indexOf("shortcuts"));
    for (let i = 0; i < drop; i++) {
      fireEvent.click(screen.getByRole("button", { name: "İleri" }));
    }
    expect(screen.getByRole("heading").textContent).toBe(
      "İlk dosyanı yuvaya sürükle",
    );
    expect(await screen.findByText("Dosyanı bekliyorum…")).toBeTruthy();
    await waitFor(() => {
      expect(fake.called("shelf_list").length).toBeGreaterThan(0);
    });
    act(() => {
      fake.emit("shelf://items", [
        {
          id: 7,
          kind: "file",
          displayName: "rapor.pdf",
          path: "C:\\rapor.pdf",
          owned: false,
          preview: null,
          sizeBytes: 10,
          addedAtMs: 0,
        },
      ]);
    });
    expect(screen.getByRole("status").textContent).toBe(
      'Yakaladı! "rapor.pdf" rafta.',
    );
  });

  it("Aşama 2: Free sürümde de ilk dosya adımı açıktır (raf 3 öğeyle sınırlı)", async () => {
    await mount("#/onboarding");
    for (let i = 0; i < STEPS.indexOf("drop"); i++) {
      fireEvent.click(screen.getByRole("button", { name: "İleri" }));
    }
    expect(screen.getByRole("status").textContent).not.toContain("Pro");
    expect(
      screen.getByRole("button", { name: "Örnek bir not bırak" }),
    ).toBeTruthy();
  });
});

describe("Hakkında: tanılama ve geri bildirim (Adım 1/3)", () => {
  it("tanılama paketini dışa aktarır ve kaydedilen yolu gösterir", async () => {
    await mount("#/about");
    fireEvent.click(
      screen.getByRole("button", { name: "Tanılama Paketini Dışa Aktar" }),
    );
    await waitFor(() => {
      expect(screen.getByText(/Paket kaydedildi:/).textContent).toContain(
        "cova-tanilama-20261218-081000.zip",
      );
    });
    expect(fake.calls.some((c) => c.cmd === "diag_export_bundle")).toBe(true);
  });

  it("paket yazılamazsa hatayı gösterir ve yol göstermez", async () => {
    fake.reply(
      "diag_export_bundle",
      new Error("paket yazılamadı: PermissionDenied"),
    );
    await mount("#/about");
    fireEvent.click(
      screen.getByRole("button", { name: "Tanılama Paketini Dışa Aktar" }),
    );
    await waitFor(() => {
      expect(useStudio.getState().error).not.toBeNull();
    });
    expect(screen.queryByText(/Paket kaydedildi:/)).toBeNull();
    expect(
      screen.getByRole("button", { name: "Tanılama Paketini Dışa Aktar" }),
    ).not.toHaveProperty("disabled", true);
  });

  it("destek adresi yoksa geri bildirim düğmesi kapalıdır ve nedenini söyler", async () => {
    await mount("#/about");
    const btn = screen.getByRole("button", {
      name: "Sorun Bildir / Geri Bildirim",
    });
    expect(btn).toHaveProperty("disabled", true);
    expect(screen.getByTestId("feedback-hint").textContent).toMatch(
      /destek adresi tanımlı değil/,
    );
    fireEvent.click(btn);
    expect(fake.called("diag_open_feedback")).toHaveLength(0);
  });

  it("geri bildirim düğmesi tarayıcı komutunu çağırır", async () => {
    fake.reply("license_state", { ...freeLicense, supportLink: true });
    await mount("#/about");
    fireEvent.click(
      screen.getByRole("button", { name: "Sorun Bildir / Geri Bildirim" }),
    );
    await waitFor(() => {
      expect(fake.calls.some((c) => c.cmd === "diag_open_feedback")).toBe(true);
    });
  });
});

describe("Kısayollar (Adım 2/3)", () => {
  it("varsayılanlar Rust fixture'ıyla aynı ve beş kısayol durumuyla listelenir", async () => {
    expect(DEFAULT_SHORTCUTS.scratchpad).toBe(
      settingsFixture.scratchpad.shortcut,
    );
    expect(DEFAULT_SHORTCUTS.toggle_island).toBe(
      settingsFixture.shortcuts.toggleIsland,
    );
    expect(DEFAULT_SHORTCUTS.clipboard).toBe(
      settingsFixture.shortcuts.clipboard,
    );
    expect(DEFAULT_SHORTCUTS.focus).toBe(settingsFixture.shortcuts.focus);
    expect(DEFAULT_SHORTCUTS.media_play_pause).toBe(
      settingsFixture.shortcuts.mediaPlayPause,
    );
    await mount("#/shortcuts");
    for (const action of SHORTCUT_ACTIONS) {
      expect(screen.getByTestId(`shortcut-row-${action}`)).toBeTruthy();
    }
    await waitFor(() => {
      expect(screen.getByTestId("shortcut-state-clipboard").textContent).toBe(
        "Etkin",
      );
    });
    expect(screen.getByTestId("shortcut-state-focus").textContent).toContain(
      "Kaydedilemedi",
    );
    act(() => {
      fake.emit("shortcuts://status", [
        { action: "focus", shortcut: "Alt+Shift+F", registered: true },
      ]);
    });
    expect(screen.getByTestId("shortcut-state-focus").textContent).toBe(
      "Etkin",
    );
  });

  it("yeni kısayolu doğru alana kaydeder; Kapat boş değer gönderir", async () => {
    fake.reply("settings_update", settingsFixture);
    await mount("#/shortcuts");
    const row = screen.getByTestId("shortcut-row-clipboard");
    fireEvent.change(within(row).getByLabelText("Akıllı Pano"), {
      target: { value: "Ctrl+Alt+C" },
    });
    fireEvent.click(within(row).getByRole("button", { name: "Uygula" }));
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { shortcuts: { clipboard: "Ctrl+Alt+C" } },
      });
    });
    const media = screen.getByTestId("shortcut-row-media_play_pause");
    fireEvent.click(within(media).getByRole("button", { name: "Kapat" }));
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { shortcuts: { mediaPlayPause: "" } },
      });
    });
    const notes = screen.getByTestId("shortcut-row-scratchpad");
    fireEvent.change(within(notes).getByLabelText("Hızlı Not"), {
      target: { value: "Alt+Shift+K" },
    });
    fireEvent.click(within(notes).getByRole("button", { name: "Uygula" }));
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { scratchpad: { shortcut: "Alt+Shift+K" } },
      });
    });
  });

  it("başka işin tuşunu vermez ve uyarır", async () => {
    await mount("#/shortcuts");
    const row = screen.getByTestId("shortcut-row-focus");
    fireEvent.change(within(row).getByLabelText("Odak Stüdyosu"), {
      target: { value: "alt + shift + v" },
    });
    fireEvent.click(within(row).getByRole("button", { name: "Uygula" }));
    expect(within(row).getByRole("alert").textContent).toContain("Akıllı Pano");
    expect(fake.called("settings_update")).toHaveLength(0);
  });

  it("Rust geçersiz tuşu varsayılana çevirirse bunu söyler", async () => {
    fake.reply("settings_update", settingsFixture);
    await mount("#/shortcuts");
    const row = screen.getByTestId("shortcut-row-toggle_island");
    fireEvent.change(within(row).getByLabelText("Adayı aç / kapat"), {
      target: { value: "Alt+Shift+Muz" },
    });
    fireEvent.click(within(row).getByRole("button", { name: "Uygula" }));
    expect((await within(row).findByRole("alert")).textContent).toContain(
      "Alt+Shift+Space",
    );
  });
});

describe("Genel: ayar yedekleme (Adım 2/3)", () => {
  it("dışa aktarır ve kaydedilen yolu gösterir", async () => {
    await mount();
    fireEvent.click(screen.getByRole("button", { name: "Dışa aktar" }));
    expect(
      (await screen.findByTestId("backup-exported")).textContent,
    ).toContain("cova-ayarlar-20261218-090000.json");
  });

  it("içe aktarılan dosyayı Rust'a gönderir ve Free'de kapalı kalanları söyler", async () => {
    fake.reply("settings_import", {
      settings: settingsFixture,
      lockedFeatures: ["extra_themes"],
    });
    await mount();
    const text = JSON.stringify({ format: "cova-settings", formatVersion: 1 });
    const file = new File([text], "yedek.json", { type: "application/json" });
    fireEvent.change(screen.getByTestId("backup-file"), {
      target: { files: [file] },
    });
    expect(
      (await screen.findByTestId("backup-imported")).textContent,
    ).toContain("Tüm temalar");
    expect(fake.called("settings_import")[0]?.args).toEqual({ text });
  });

  it("geçersiz yedekte Rust'ın hatasını gösterir", async () => {
    fake.reply(
      "settings_import",
      new Error("bu dosya bir Cova ayar yedeği değil"),
    );
    await mount();
    const file = new File(["{}"], "x.json", { type: "application/json" });
    fireEvent.change(screen.getByTestId("backup-file"), {
      target: { files: [file] },
    });
    await waitFor(() => {
      expect(useStudio.getState().error).not.toBeNull();
    });
    expect(screen.queryByTestId("backup-imported")).toBeNull();
  });
});
