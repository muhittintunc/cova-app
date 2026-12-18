import {
  act,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { i18n } from "../i18n";
import { setTransport } from "../ipc/transport";
import { initialData, useDataStore } from "../stores/data";
import { DEFAULT_PLACEMENT } from "../lib/motion";
import { emptyLayout, initialMachine, useIslandStore } from "../stores/island";
import { FakeTransport, settingsFixture } from "../test/fakeTransport";
import { IslandApp } from "./IslandApp";

let fake: FakeTransport;

// Yük altında ilk açılış 1 sn'lik varsayılan bekleme süresini aşabiliyor.
// Süre yalnızca üst sınırdır; geçen testler yine ilk uygun anda biter.
configure({ asyncUtilTimeout: 5000 });

/**
 * Ada DOM'a girdiği an henüz hazır değildir: React mağaza aboneliklerini
 * (useSyncExternalStore) ve bölge bildirimini aynı commit'in pasif
 * efektlerinde kurar ve işlemci yükü altında bu efektler gecikebilir. O arada
 * gönderilen olay mağazayı değiştirir ama ekranı yenilemez (Adım 3/3'te bulunan
 * kırılganlığın asıl nedeni). İlk `island_set_hit_region` çağrısı bu efektlerin
 * koştuğunu gösterir; testler olay göndermeden önce bunu bekler.
 */
async function ready(): Promise<HTMLElement> {
  const island = await screen.findByTestId("island");
  await waitFor(() => {
    expect(fake.called("island_set_hit_region").length).toBeGreaterThan(0);
  });
  return island;
}

function mount() {
  return render(
    <I18nextProvider i18n={i18n}>
      <IslandApp requireTauri={false} />
    </I18nextProvider>,
  );
}

beforeEach(async () => {
  // Bir test dili İngilizceye alıyor; sonraki test Türkçe başlasın.
  await i18n.changeLanguage("tr");
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState(initialData);
  useIslandStore.setState({
    machine: initialMachine,
    layout: emptyLayout,
    pointer: { inside: false, dragHover: false, gaze: null },
    placement: DEFAULT_PLACEMENT,
  });
});

describe("IslandApp", () => {
  it("açılışta durumu alır, içerik gelince compact olur ve hit bölgesini bildirir", async () => {
    mount();
    const island = await ready();
    expect(island.dataset.mode).toBe("idle");

    act(() => {
      fake.emit("island://layout", {
        ...emptyLayout,
        leading: { module: "media", kind: "media_playing", urgency: "normal" },
      });
    });
    expect(screen.getByTestId("island").dataset.mode).toBe("compact");
    await waitFor(() => {
      const last = fake.called("island_set_hit_region").at(-1);
      // Alt kenar, ortada: 160×30 dar kompakt kubbe tabana oturur.
      expect(last?.args).toEqual({
        rect: { x: 300, y: 390, width: 160, height: 30 },
      });
    });
  });

  it("imleç adada kalınca açılır ve oynat/duraklat Rust'a gider", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("island://pointer", {
        inside: true,
        dragHover: false,
        gaze: null,
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId("island").dataset.mode).toBe("expanded");
    });
    // Ada önce Asistan sekmesiyle açılır.
    expect(screen.getByTestId("assistant-panel")).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: "Medya" }));
    expect(screen.getByText("Gece Yarısı Kodu")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Duraklat" }));
    expect(fake.called("media_control").at(-1)?.args).toEqual({
      cmd: { type: "toggle_play_pause" },
    });

    fireEvent.click(screen.getByRole("tab", { name: "Sistem" }));
    fireEvent.click(screen.getByRole("button", { name: "Mikrofonu kapat" }));
    expect(fake.called("mic_set_muted").at(-1)?.args).toEqual({ muted: true });
  });

  it("ayar değişince tema ve dil uygulanır", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("settings://changed", {
        ...settingsFixture,
        appearance: { theme: "pure_oled" },
        general: { ...settingsFixture.general, language: "en" },
      });
    });
    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("pure_oled");
      expect(document.documentElement.lang).toBe("en");
    });
    act(() => {
      fake.emit("settings://changed", settingsFixture);
    });
  });

  it("HUD olayı 1,5 sn gösterilir, genişken gösterilmez", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("system://hud", { kind: "volume", level: 0.42, muted: false });
    });
    const hud = await screen.findByTestId("hud");
    expect(hud.getAttribute("aria-label")).toBe("Ses: 42");
    await waitFor(
      () => {
        expect(screen.queryByTestId("hud")).toBeNull();
      },
      { timeout: 2500 },
    );

    act(() => {
      fake.emit("island://pointer", {
        inside: true,
        dragHover: false,
        gaze: null,
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId("island").dataset.mode).toBe("expanded");
    });
    act(() => {
      fake.emit("system://hud", {
        kind: "brightness",
        level: 0.7,
        muted: false,
      });
    });
    expect(screen.queryByTestId("hud")).toBeNull();
  });

  it("tekerlek sesi, Shift+tekerlek parlaklığı değiştirir", async () => {
    mount();
    const island = await ready();
    fireEvent.wheel(island, { deltaY: -100 });
    expect(fake.called("audio_adjust_volume").at(-1)?.args).toEqual({
      delta: 0.02,
    });
    fireEvent.wheel(island, { deltaY: 100, shiftKey: true });
    expect(fake.called("brightness_adjust").at(-1)?.args).toEqual({
      delta: -0.02,
    });
    // Küçük dokunmatik yüzey olayları birikir.
    fireEvent.wheel(island, { deltaY: -40 });
    expect(fake.called("audio_adjust_volume")).toHaveLength(1);
  });

  it("parlaklık kaydırıcısı sistem panelinde çalışır", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("island://pointer", {
        inside: true,
        dragHover: false,
        gaze: null,
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId("island").dataset.mode).toBe("expanded");
    });
    fireEvent.click(screen.getByRole("tab", { name: "Sistem" }));
    const slider = screen.getByRole("slider", { name: "Parlaklık" });
    expect((slider as HTMLInputElement).value).toBe("60");
    fireEvent.change(slider, { target: { value: "35" } });
    expect(fake.called("brightness_set").at(-1)?.args).toEqual({ level: 0.35 });
  });

  it("tam ekranda ada gizlenir ama gizlilik noktaları kalır", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("island://layout", {
        ...emptyLayout,
        privacy: { mic: true, camera: false },
      });
      fake.emit("island://visibility", {
        state: "hidden",
        reason: "fullscreen",
      });
    });
    expect(screen.getByTestId("island-frame").dataset.visibility).toBe(
      "hidden",
    );
    const dots = screen.getByTestId("privacy-standalone");
    expect(dots.hidden).toBe(false);
    expect(dots.querySelectorAll('[role="status"]')).toHaveLength(1);

    act(() => {
      fake.emit("island://visibility", { state: "visible", reason: "normal" });
    });
    expect(screen.queryByTestId("privacy-standalone")).toBeNull();
  });

  it("genişlik ölçeği hit bölgesine yansır", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("settings://changed", {
        ...settingsFixture,
        general: { ...settingsFixture.general, widthScale: 1.2 },
      });
      // Rust pencereyi 912×504'e büyütür ve ağzı ortaya koyar.
      fake.emit("island://placement", {
        edge: "bottom",
        anchorX: 456,
        dragging: false,
      });
    });
    await waitFor(() => {
      const last = fake.called("island_set_hit_region").at(-1);
      const r = last?.args?.rect as Record<string, number>;
      expect(r.x).toBeCloseTo((912 - 56 * 1.2) / 2);
      expect(r.y).toBeCloseTo(504 - 28 * 1.2);
      expect(r.width).toBeCloseTo(56 * 1.2);
      expect(r.height).toBeCloseTo(28 * 1.2);
    });
  });
  it("ai://alert gelince kenar ışığı amber, %95 üstünde nefes alan kırmızı olur", async () => {
    mount();
    await ready();
    await waitFor(() => {
      expect(fake.called("bridge_status")).toHaveLength(1);
    });
    act(() => {
      fake.emit("ai://state", {
        active: false,
        usages: [],
        alert: "none",
        cli: null,
        plan: null,
        budget: null,
        cliStatus: null,
        sources: [],
      });
    });
    expect(screen.queryByTestId("alert-edge")).toBeNull();

    act(() => {
      fake.emit("ai://alert", {
        level: "amber",
        window: "session5h",
        usedPct: 82,
        estimated: false,
        resetsAtMs: null,
      });
    });
    const amber = screen.getByTestId("alert-edge");
    expect(amber.dataset.level).toBe("amber");
    expect(amber.className).not.toContain("breathe");

    act(() => {
      fake.emit("ai://alert", {
        level: "red",
        window: "session5h",
        usedPct: 96,
        estimated: true,
        resetsAtMs: null,
      });
    });
    const red = screen.getByTestId("alert-edge");
    expect(red.dataset.level).toBe("red");
    expect(red.className).toContain("breathe");
    expect(useDataStore.getState().aiAlert?.usedPct).toBe(96);
  });
  it("yerleşim olayı adayı yatayda taşır ve üst kenara alır", async () => {
    mount();
    const island = await ready();
    expect(island.dataset.edge).toBe("bottom");
    act(() => {
      fake.emit("island://placement", {
        edge: "top",
        anchorX: 120,
        dragging: false,
      });
    });
    expect(screen.getByTestId("island").dataset.edge).toBe("top");
    await waitFor(() => {
      const last = fake.called("island_set_hit_region").at(-1);
      expect(last?.args).toEqual({
        rect: { x: 120 - 28, y: 8, width: 56, height: 28 },
      });
    });
  });

  it("tutamaçtan sürükleme Rust'a başlar/biter; ardından gelen tıklama adayı açmaz", async () => {
    mount();
    await ready();
    const handle = screen.getByTestId("cave-handle");
    // jsdom'da işaretçi yakalama yok; sürükleme yine de başlamalı.
    handle.setPointerCapture = () => undefined;
    fireEvent.pointerDown(handle, { button: 0, pointerId: 1 });
    expect(fake.called("island_drag_start")).toHaveLength(1);
    fireEvent.pointerMove(screen.getByTestId("island"), { pointerId: 1 });
    fireEvent.pointerUp(screen.getByTestId("island"), { pointerId: 1 });
    expect(fake.called("island_drag_end")).toHaveLength(1);
    fireEvent.click(screen.getByTestId("island"));
    expect(screen.getByTestId("island").dataset.mode).toBe("idle");
    // Sonraki gerçek tıklama yine açar.
    fireEvent.click(screen.getByTestId("island"));
    expect(screen.getByTestId("island").dataset.mode).toBe("expanded");
  });

  it("Alt + sürükle yüzeyin her yerinden taşır", async () => {
    mount();
    const island = await ready();
    island.setPointerCapture = () => undefined;
    fireEvent.pointerDown(island, { button: 0, pointerId: 2 });
    expect(fake.called("island_drag_start")).toHaveLength(0);
    fireEvent.pointerDown(island, { button: 0, pointerId: 2, altKey: true });
    expect(fake.called("island_drag_start")).toHaveLength(1);
  });

  it("otomatik gizlemede boştaki ada ince ışık çizgisine iner", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("settings://changed", {
        ...settingsFixture,
        general: { ...settingsFixture.general, autoHide: true },
      });
    });
    const island = screen.getByTestId("island");
    expect(island.dataset.shape).toBe("line");
    expect(screen.queryByTestId("cave-handle")).toBeNull();
  });

  it("alt kenarda açılınca sekmeler tabanda kalır; dosya sürüklenince ağız açılır", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("island://pointer", {
        inside: false,
        dragHover: true,
        gaze: null,
      });
    });
    expect(screen.getByTestId("island").dataset.mouth).toBe("open");
    expect(screen.getByTestId("expanded-view").dataset.edge).toBe("bottom");
    expect(screen.getByTestId("expanded-view").className).toContain(
      "flex-col-reverse",
    );
  });

  it("boşta: siyah kabartıdan bakan gözler; müzik çalarken yanında mikro ses dalgası", async () => {
    mount();
    const island = await ready();
    expect(island.dataset.mode).toBe("idle");
    const eyes = await screen.findByTestId("creature-eyes");
    // Demo medyası çalıyor: gözler albüm rengini alır.
    expect(eyes.dataset.tone).toBe("music");
    expect(screen.getByTestId("peek-equalizer")).toBeTruthy();
    act(() => {
      fake.emit("media://snapshot", null);
    });
    expect(screen.queryByTestId("peek-equalizer")).toBeNull();
    expect(screen.getByTestId("creature-eyes").dataset.tone).toBe("calm");
  });

  it("imleç yaklaşınca gözler ona bakar; mikrofon açıkken kırmızı nokta", async () => {
    // Adım 3/3: kip değişince eski yaratık bir süre çıkış animasyonunda kalır ve
    // açılıştaki 400 ms'lik imleç zamanlayıcısı yük altında geç tetiklenip bir
    // kip değişimi daha başlatabilir. Bu yüzden ara anlara değil, ekranın
    // durulduğu son hâle bakılır: tek yaratık, doğru bakış ve kırmızı nokta.
    mount();
    await ready();
    act(() => {
      fake.emit("island://layout", {
        ...emptyLayout,
        privacy: { mic: true, camera: false },
      });
    });
    await waitFor(() => {
      const eyes = screen.getAllByTestId("creature-eyes");
      expect(eyes).toHaveLength(1);
      expect(eyes[0]?.dataset.gaze).toBe("center");
    });
    act(() => {
      fake.emit("island://pointer", {
        inside: false,
        dragHover: false,
        gaze: { x: -1, y: -2 },
      });
    });
    await waitFor(() => {
      const eyes = screen.getAllByTestId("creature-eyes");
      expect(eyes).toHaveLength(1);
      expect(eyes[0]?.dataset.gaze).toBe("-1,-2");
      expect(screen.getByTestId("creature-mic")).toBeTruthy();
    });
  });

  it("dosya sürüklenince patiler belirir; açık görünümde Odak sekmesi yok, Stüdyo düğmesi var", async () => {
    mount();
    await ready();
    expect(screen.queryByTestId("creature-paws")).toBeNull();
    act(() => {
      fake.emit("island://pointer", {
        inside: false,
        dragHover: true,
        gaze: null,
      });
    });
    expect(screen.getByTestId("creature-paws")).toBeTruthy();
    expect(screen.queryByRole("tab", { name: "Odak" })).toBeNull();
    for (const name of ["Medya", "AI", "Raf", "Pano", "Not"]) {
      expect(screen.getByRole("tab", { name })).toBeTruthy();
    }
    fireEvent.click(
      screen.getByRole("button", { name: "Odak Stüdyosu'nu aç" }),
    );
    expect(fake.called("focus_open_window")).toHaveLength(1);
    act(() => {
      fake.emit("island://pointer", {
        inside: false,
        dragHover: false,
        gaze: null,
      });
    });
    expect(screen.queryByTestId("creature-paws")).toBeNull();
  });

  it("Rahatsız Etmeyin: odak sürerken bildirimler susar, odak bitişi yine gelir", async () => {
    mount();
    await ready();
    act(() => {
      fake.emit("settings://changed", {
        ...settingsFixture,
        focus: { ...settingsFixture.focus, quietDuringFocus: true },
      });
      fake.emit("focus://state", {
        phase: "focus",
        paused: false,
        preset: "classic",
        totalMs: 1_500_000,
        remainingMs: 1_000_000,
        completedFocus: 0,
      });
      fake.emit("island://layout", {
        ...emptyLayout,
        notification: {
          id: 1,
          kind: { type: "battery_low", percent: 15 },
          expiresAtMs: Date.now() + 4000,
        },
      });
    });
    expect(screen.queryByText("Pil azaldı: %15")).toBeNull();
    expect(screen.getByTestId("island").dataset.quiet).toBe("true");
    act(() => {
      fake.emit("island://layout", {
        ...emptyLayout,
        notification: {
          id: 2,
          kind: { type: "focus_finished", phase: "focus", next: "break" },
          expiresAtMs: Date.now() + 4000,
        },
      });
    });
    expect(
      await screen.findByText("Odak süresi bitti, mola zamanı"),
    ).toBeTruthy();
  });
});
