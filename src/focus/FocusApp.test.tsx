/** Odak Stüdyosu penceresi (§26). */
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { windowFor } from "../app/route";
import { i18n } from "../i18n";
import type { FocusSession } from "../ipc/bindings/FocusSession";
import { setTransport } from "../ipc/transport";
import { initialData, useDataStore } from "../stores/data";
import {
  initialProductivity,
  useProductivityStore,
} from "../stores/productivity";
import { FakeTransport, settingsFixture } from "../test/fakeTransport";
import { FocusApp } from "./FocusApp";

let fake: FakeTransport;

const nowS = () => Math.floor(Date.now() / 1000);

function session(minutes: number, label = ""): FocusSession {
  return { endedUnixS: nowS() - 60, minutes, label };
}

async function mount() {
  render(
    <I18nextProvider i18n={i18n}>
      <FocusApp />
    </I18nextProvider>,
  );
  return screen.findByTestId("focus-app");
}

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState(initialData);
  useProductivityStore.setState(initialProductivity);
});

describe("pencere yönlendirmesi", () => {
  it("#/focus Odak Stüdyosu, diğer #/ rotaları Ayarlar, boş hash ada", () => {
    expect(windowFor("#/focus")).toBe("focus");
    expect(windowFor("#/general")).toBe("settings");
    expect(windowFor("#/onboarding")).toBe("settings");
    expect(windowFor("")).toBe("island");
    expect(windowFor("#/focusx")).toBe("settings");
  });
});

describe("Odak Stüdyosu", () => {
  it("zamanlayıcı, ön ayarlar ve geçmişten istatistik gösterir", async () => {
    fake.reply("focus_history", [session(25, "Rapor yazımı"), session(50)]);
    await mount();
    expect(document.documentElement.dataset.window).toBe("focus");
    expect(screen.getByTestId("focus-panel")).toBeTruthy();
    expect(screen.getByRole("radio", { name: "25/5" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "50/10" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "Özel" })).toBeTruthy();
    await waitFor(() => {
      expect(screen.getAllByText("1 sa 15 dk").length).toBeGreaterThan(0);
    });
    expect(screen.getAllByText("2 odak bloğu").length).toBeGreaterThan(0);
    const bars = screen.getByTestId("focus-week-bars");
    expect(bars.querySelectorAll("button")).toHaveLength(7);
    expect(bars.querySelectorAll("button")[6]?.dataset.minutes).toBe("75");
    expect(screen.getByText("Rapor yazımı")).toBeTruthy();
  });

  it("yeni biten blok geçmişe eklenince istatistik güncellenir", async () => {
    await mount();
    await waitFor(() => {
      expect(fake.called("focus_history")).toHaveLength(1);
    });
    act(() => {
      fake.emit("focus://history", [session(25)]);
    });
    expect(screen.getAllByText("25 dk").length).toBeGreaterThan(0);
  });

  it("görev etiketi Enter ile kaydedilir ve zamanlayıcıda görünür", async () => {
    fake.reply("settings_update", (args: { patch: { focus: { taskLabel: string } } }) => ({
      ...settingsFixture,
      focus: { ...settingsFixture.focus, taskLabel: args.patch.focus.taskLabel },
    }));
    await mount();
    const input = screen.getByLabelText("Bu oturum");
    fireEvent.change(input, { target: { value: "Rapor yazımı" } });
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.blur(input);
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { focus: { taskLabel: "Rapor yazımı" } },
      });
    });
    expect(await screen.findByTestId("focus-task")).toBeTruthy();
    expect(screen.getByTestId("focus-task").textContent).toBe(
      "Bu oturum: Rapor yazımı",
    );
  });

  it("Rahatsız Etmeyin seçeneği kaydedilir; Windows dışında ayar bağlantısı yok", async () => {
    await mount();
    await waitFor(() => {
      expect(useDataStore.getState().appInfo?.os).toBe("test");
    });
    expect(
      screen.queryByRole("button", { name: /Windows bildirim ayarlarını aç/ }),
    ).toBeNull();
    fireEvent.click(
      screen.getByRole("switch", { name: "Odak sırasında Rahatsız Etmeyin" }),
    );
    await waitFor(() => {
      expect(fake.called("settings_update").at(-1)?.args).toEqual({
        patch: { focus: { quietDuringFocus: true } },
      });
    });
  });

  it("Windows'ta Rahatsız Etmeyin ayar sayfası tek tıkla açılır", async () => {
    fake.reply("app_info", {
      version: "0.1.0",
      demoData: false,
      nativeTelemetry: true,
      outputSwitching: true,
      devUnlockAvailable: true,
      os: "windows (native)",
    });
    await mount();
    fireEvent.click(
      await screen.findByRole("button", { name: /Windows bildirim ayarlarını aç/ }),
    );
    expect(fake.called("focus_open_dnd_settings")).toHaveLength(1);
  });

  it("başlat düğmesi Rust'a odak komutu gönderir", async () => {
    await mount();
    fireEvent.click(screen.getByRole("button", { name: "Başlat" }));
    expect(fake.called("focus_command").at(-1)?.args).toEqual({
      command: { kind: "start", preset: "classic" },
    });
  });
});
