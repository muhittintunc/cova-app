import {
  act,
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

function mount() {
  return render(
    <I18nextProvider i18n={i18n}>
      <IslandApp requireTauri={false} />
    </I18nextProvider>,
  );
}

beforeEach(() => {
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState(initialData);
  useIslandStore.setState({
    machine: initialMachine,
    layout: emptyLayout,
    pointer: { inside: false, dragHover: false },
    placement: DEFAULT_PLACEMENT,
  });
});

describe("IslandApp", () => {
  it("açılışta durumu alır, içerik gelince compact olur ve hit bölgesini bildirir", async () => {
    mount();
    const island = await screen.findByTestId("island");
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
      // Alt kenar, ortada: 256×30 kompakt mağara tabana oturur.
      expect(last?.args).toEqual({
        rect: { x: 252, y: 390, width: 256, height: 30 },
      });
    });
  });

  it("imleç adada kalınca açılır ve oynat/duraklat Rust'a gider", async () => {
    mount();
    await screen.findByTestId("island");
    act(() => {
      fake.emit("island://pointer", { inside: true, dragHover: false });
    });
    await waitFor(() => {
      expect(screen.getByTestId("island").dataset.mode).toBe("expanded");
    });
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
    await screen.findByTestId("island");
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
    await screen.findByTestId("island");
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
      fake.emit("island://pointer", { inside: true, dragHover: false });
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
    const island = await screen.findByTestId("island");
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
    await screen.findByTestId("island");
    act(() => {
      fake.emit("island://pointer", { inside: true, dragHover: false });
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
    await screen.findByTestId("island");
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
    await screen.findByTestId("island");
    act(() => {
      fake.emit("settings://changed", {
        ...settingsFixture,
        general: { ...settingsFixture.general, widthScale: 1.2 },
      });
      // Rust pencereyi 912×504'e büyütür ve ağzı ortaya koyar.
      fake.emit("island://placement", { edge: "bottom", anchorX: 456, dragging: false });
    });
    await waitFor(() => {
      const last = fake.called("island_set_hit_region").at(-1);
      const r = last?.args?.rect as Record<string, number>;
      expect(r.x).toBeCloseTo((912 - 108 * 1.2) / 2);
      expect(r.y).toBeCloseTo(504 - 24 * 1.2);
      expect(r.width).toBeCloseTo(108 * 1.2);
      expect(r.height).toBeCloseTo(24 * 1.2);
    });
  });
  it("ai://alert gelince kenar ışığı amber, %95 üstünde nefes alan kırmızı olur", async () => {
    mount();
    await screen.findByTestId("island");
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
    const island = await screen.findByTestId("island");
    expect(island.dataset.edge).toBe("bottom");
    act(() => {
      fake.emit("island://placement", { edge: "top", anchorX: 120, dragging: false });
    });
    expect(screen.getByTestId("island").dataset.edge).toBe("top");
    await waitFor(() => {
      const last = fake.called("island_set_hit_region").at(-1);
      expect(last?.args).toEqual({
        rect: { x: 120 - 54, y: 8, width: 108, height: 24 },
      });
    });
  });

  it("tutamaçtan sürükleme Rust'a başlar/biter; ardından gelen tıklama adayı açmaz", async () => {
    mount();
    await screen.findByTestId("island");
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
    const island = await screen.findByTestId("island");
    island.setPointerCapture = () => undefined;
    fireEvent.pointerDown(island, { button: 0, pointerId: 2 });
    expect(fake.called("island_drag_start")).toHaveLength(0);
    fireEvent.pointerDown(island, { button: 0, pointerId: 2, altKey: true });
    expect(fake.called("island_drag_start")).toHaveLength(1);
  });

  it("otomatik gizlemede boştaki ada ince ışık çizgisine iner", async () => {
    mount();
    await screen.findByTestId("island");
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
    await screen.findByTestId("island");
    act(() => {
      fake.emit("island://pointer", { inside: false, dragHover: true });
    });
    expect(screen.getByTestId("island").dataset.mouth).toBe("open");
    expect(screen.getByTestId("expanded-view").dataset.edge).toBe("bottom");
    expect(screen.getByTestId("expanded-view").className).toContain("flex-col-reverse");
  });
});
