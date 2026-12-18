/** Aşama 2: AI Kullanım Paneli penceresi. */
import { fireEvent, render, screen } from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { windowFor } from "../app/route";
import { i18n } from "../i18n";
import type { UsageHistoryView } from "../ipc/bindings/UsageHistoryView";
import { setTransport } from "../ipc/transport";
import { initialData, useDataStore } from "../stores/data";
import { FakeTransport } from "../test/fakeTransport";
import { AiStatsApp } from "./AiStatsApp";

let fake: FakeTransport;

function history(): UsageHistoryView {
  const hour = 3_600_000;
  const now = Date.now() - (Date.now() % hour);
  return {
    buckets: [
      {
        hourMs: now - hour,
        project: "cova-app",
        model: "claude-opus-5-5",
        tokens: { input: 1200, output: 800, cacheCreation: 0, cacheRead: 5000 },
        messages: 3,
        costUsdMicros: 20_800,
      },
      {
        hourMs: now - hour,
        project: "staj",
        model: "claude-sonnet-5-5",
        tokens: { input: 100, output: 100, cacheCreation: 0, cacheRead: 0 },
        messages: 1,
        costUsdMicros: 1_200,
      },
    ],
    sinceMs: now - 30 * 24 * hour,
    generatedAtMs: now,
    files: 4,
  };
}

async function mount() {
  render(
    <I18nextProvider i18n={i18n}>
      <AiStatsApp />
    </I18nextProvider>,
  );
  return screen.findByTestId("ai-stats-app");
}

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState(initialData);
});

describe("AI Kullanım Paneli", () => {
  it("#/ai-stats kendi penceresine yönlenir", () => {
    expect(windowFor("#/ai-stats")).toBe("ai-stats");
    expect(windowFor("#/ai")).toBe("settings");
  });

  it("geçmişi tablo, grafik, proje ve model dökümüyle gösterir; dönem seçilebilir", async () => {
    fake.reply("ai_usage_history", history());
    await mount();
    expect(screen.getByTestId("ai-stats-bars")).toBeTruthy();
    expect(screen.getByTestId("ai-stats-table")).toBeTruthy();
    expect(screen.getByTestId("ai-stats-projects").textContent).toContain("cova-app");
    expect(screen.getByTestId("ai-stats-models").textContent).toContain("claude-sonnet-5-5");
    fireEvent.click(screen.getByTestId("ai-stats-period-month"));
    expect(
      screen.getByTestId("ai-stats-period-month").getAttribute("aria-checked"),
    ).toBe("true");
    expect(fake.called("ai_usage_history").length).toBeGreaterThan(0);
  });

  it("geçmiş yoksa boş durumu anlatır", async () => {
    fake.reply("ai_usage_history", { ...history(), buckets: [] });
    await mount();
    expect(screen.getByText("Henüz Claude Code geçmişi yok")).toBeTruthy();
  });
});
