import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { i18n } from "../../i18n";
import type { AiState } from "../../ipc/bindings/AiState";
import type { AiUsage } from "../../ipc/bindings/AiUsage";
import { setTransport } from "../../ipc/transport";
import { initialData, useDataStore } from "../../stores/data";
import {
  FakeTransport,
  bridgeFixture,
  settingsFixture,
} from "../../test/fakeTransport";
import { AiPanel, staleBridgeMinutes } from "./AiPanel";
import { parseBudget, PlanSection } from "./AiSettings";

const NOW = Date.now();

function usage(p: Partial<AiUsage>): AiUsage {
  return {
    provider: "claude",
    window: "session5h",
    label: null,
    usedPct: 42,
    tokens: null,
    costUsdMicros: null,
    resetsAtMs: NOW + 90 * 60_000,
    source: "browser_bridge",
    confidence: "exact",
    observedAtMs: NOW,
    stale: false,
    ...p,
  };
}

function state(p: Partial<AiState>): AiState {
  return {
    active: false,
    usages: [usage({})],
    alert: "none",
    cli: null,
    plan: null,
    sources: [],
    budget: null,
    cliStatus: null,
    ...p,
  };
}

let fake: FakeTransport;

function mount() {
  return render(
    <I18nextProvider i18n={i18n}>
      <AiPanel />
    </I18nextProvider>,
  );
}

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState({
    ...initialData,
    settings: settingsFixture,
    bridge: bridgeFixture,
  });
});

describe("AiPanel", () => {
  it("kesin yüzdeyi ~ olmadan, kaynağı ve sıfırlanma süresini gösterir", () => {
    useDataStore.setState({ ai: state({ plan: "Max" }) });
    mount();
    expect(screen.getByTestId("ai-session-pct").textContent).toBe("%42");
    expect(screen.getByTestId("ai-source").textContent).toContain("Tarayıcı");
    expect(screen.getByText("Max")).toBeTruthy();
    expect(screen.getByTestId("ai-reset").textContent).toMatch(/1 sa 30 dk/);
  });

  it("tahmini yüzdeyi ~ ile, bayat okumayı soluk gösterir", () => {
    useDataStore.setState({
      ai: state({
        usages: [
          usage({
            usedPct: 61.4,
            source: "local_cli",
            confidence: "estimated",
          }),
          usage({
            window: "weekly",
            usedPct: 30,
            stale: true,
            observedAtMs: NOW - 20 * 60_000,
          }),
          usage({
            window: "monthly",
            usedPct: null,
            source: "admin_api",
            tokens: {
              input: 1000,
              output: 500,
              cacheCreation: 0,
              cacheRead: 9000,
            },
            costUsdMicros: 12_340_000,
          }),
        ],
      }),
    });
    mount();
    expect(screen.getByTestId("ai-session-pct").textContent).toBe("~%61");
    expect(screen.getByTestId("ai-source").textContent).toContain("tahmini");
    const weekly = screen.getByTestId("ai-row-weekly");
    expect(weekly.dataset.stale).toBe("true");
    expect(weekly.className).toContain("opacity-50");
    // Yüzdesi olmayan aylık okuma token ve maliyetle gösterilir (önbellek okuması hariç).
    const monthly = screen.getByTestId("ai-row-monthly").textContent;
    expect(monthly).toContain("1,5");
    expect(monthly).toContain("12,34");
  });

  it("yalnızca CLI verisi varsa token sayısı ve bütçe ipucu görünür", () => {
    useDataStore.setState({
      ai: state({
        usages: [],
        active: true,
        cli: {
          blockStartedAtMs: NOW - 3_600_000,
          resetsAtMs: NOW + 4 * 3_600_000,
          lastActivityMs: NOW - 30_000,
          tokens: {
            input: 1200,
            output: 800,
            cacheCreation: 0,
            cacheRead: 50_000,
          },
          messages: 7,
          model: "claude-demo-model",
        },
      }),
    });
    mount();
    expect(screen.getByTestId("ai-session-pct").textContent).toBe("—");
    expect(screen.getByTestId("ai-cli").textContent).toContain("7 mesaj");
    expect(screen.getByText(/planını seç/)).toBeTruthy();
    expect(screen.getByText(/Claude çalışıyor/)).toBeTruthy();
  });

  it("veri yokken ayarlara yine ulaşılır", () => {
    mount();
    expect(screen.getByText("Kullanım verisi yok")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "AI ayarları" }));
    expect(screen.getByTestId("ai-settings")).toBeTruthy();
  });
});

describe("AiSettings", () => {
  function openSettings() {
    useDataStore.setState({ ai: state({}) });
    mount();
    fireEvent.click(screen.getByRole("button", { name: "AI ayarları" }));
  }

  it("normal API anahtarı girilince Rust'un uyarısını gösterir", async () => {
    fake.reply("ai_admin_key_stored", false);
    fake.reply(
      "ai_set_admin_key",
      new Error("Bu normal bir API anahtarı; organizasyon uçlarıyla çalışmaz."),
    );
    openSettings();
    const input = await screen.findByLabelText("Admin anahtarı");
    fireEvent.change(input, { target: { value: "sk-ant-api03-xyz" } });
    fireEvent.click(screen.getByRole("button", { name: "Anahtarı kaydet" }));
    const alert = await screen.findByText(/organizasyon uçlarıyla çalışmaz/);
    expect(alert.getAttribute("role")).toBe("alert");
    expect(fake.called("ai_set_admin_key")[0]?.args).toEqual({
      key: "sk-ant-api03-xyz",
    });
  });

  it("geçerli anahtar kaydedilince giriş kutusu kaybolur", async () => {
    fake.reply("ai_admin_key_stored", false);
    openSettings();
    const input = await screen.findByLabelText("Admin anahtarı");
    fireEvent.change(input, { target: { value: "  sk-ant-admin01-abc  " } });
    fireEvent.click(screen.getByRole("button", { name: "Anahtarı kaydet" }));
    expect(await screen.findByTestId("admin-stored")).toBeTruthy();
    expect(fake.called("ai_set_admin_key")[0]?.args).toEqual({
      key: "sk-ant-admin01-abc",
    });
  });

  it("geçersiz .claude klasörünü kaydetmez, notu gösterir", async () => {
    fake.reply("ai_validate_claude_dir", {
      path: null,
      origin: null,
      note: "Klasör bulunamadı.",
    });
    openSettings();
    fireEvent.change(screen.getByLabelText("Claude Code klasörü"), {
      target: { value: "D:\\yok" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Kullan" }));
    expect(await screen.findByText("Klasör bulunamadı.")).toBeTruthy();
    expect(fake.called("settings_update")).toHaveLength(0);
  });

  it("geçerli klasörü ayara yazar ve yeniden okutur", async () => {
    fake.reply("ai_validate_claude_dir", {
      path: "D:\\cc\\.claude",
      origin: "custom",
      note: null,
    });
    openSettings();
    fireEvent.change(screen.getByLabelText("Claude Code klasörü"), {
      target: { value: "D:\\cc\\.claude" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Kullan" }));
    await waitFor(() => {
      expect(fake.called("ai_refresh")).toHaveLength(1);
    });
    expect(fake.called("settings_update")[0]?.args).toEqual({
      patch: { ai: { claudeDirOverride: "D:\\cc\\.claude" } },
    });
  });

  it("köprüyü açar, eşleştirme kodunu ve kalan hakkı gösterir", async () => {
    fake.reply("bridge_set_enabled", {
      ...bridgeFixture,
      enabled: true,
      listeningPort: 47631,
    });
    fake.reply("bridge_start_pairing", {
      code: "K7M2Q9XR",
      expiresAtMs: Date.now() + 5 * 60_000,
      attemptsLeft: 5,
    });
    openSettings();
    expect(screen.getByTestId("bridge-state").textContent).toBe("Kapalı");
    fireEvent.click(screen.getByRole("switch", { name: "Köprüyü aç" }));
    await waitFor(() => {
      expect(screen.getByTestId("bridge-state").textContent).toContain(
        "127.0.0.1:47631",
      );
    });
    expect(fake.called("bridge_set_enabled")[0]?.args).toEqual({
      enabled: true,
    });
    fireEvent.click(screen.getByRole("button", { name: "Eşleştir" }));
    expect((await screen.findByTestId("pairing-code")).textContent).toBe(
      "K7M2Q9XR",
    );
    expect(screen.getByText(/5 deneme hakkı/)).toBeTruthy();
    expect(screen.getByText(/5:00 içinde/)).toBeTruthy();

    // Rust'tan gelen `bridge://status` olayı mağazaya yazılınca (bkz. app/bridge.ts).
    act(() => {
      useDataStore.getState().patch({
        bridge: {
          ...bridgeFixture,
          enabled: true,
          listeningPort: 47631,
          paired: true,
          connected: true,
          claudeTabOpen: true,
        },
      });
    });
    expect(screen.getByTestId("bridge-state").textContent).toContain(
      "claude.ai açık",
    );
    expect(screen.queryByTestId("pairing-code")).toBeNull();
  });

  it("uzantı seçicileri eşleşmediğinde uyarı gösterir ve iyi okumada kaldırır", () => {
    useDataStore.setState({
      ai: state({}),
      bridge: {
        ...bridgeFixture,
        enabled: true,
        paired: true,
        connected: true,
        selectorMiss: {
          page: "usage_page",
          selectorsVersion: "2026.12.1",
          progressFound: 0,
          percentTextFound: true,
          atMs: 0,
        },
      },
    });
    mount();
    const notice = screen.getByTestId("selector-miss");
    expect(notice.textContent).toContain("v2026.12.1");
    expect(notice.getAttribute("title")).toContain("yüzde metni var");
    act(() => {
      const b = useDataStore.getState().bridge;
      if (b) useDataStore.getState().patch({ bridge: { ...b, selectorMiss: null } });
    });
    expect(screen.queryByTestId("selector-miss")).toBeNull();
  });

  it("bütçe metnini ayrıştırır", () => {
    expect(parseBudget("")).toBeNull();
    expect(parseBudget("1.000.000")).toBe(1_000_000);
    expect(parseBudget("0")).toBe("invalid");
    expect(parseBudget("abc")).toBe("invalid");
  });
});

describe("Aşama 2: oturum durumu ve bayat köprü", () => {
  it("Claude Code oturum durumunu ve projeyi gösterir", () => {
    useDataStore.setState({
      ai: state({
        cliStatus: { phase: "awaiting_approval", project: "cova-app", sinceMs: NOW },
      }),
    });
    mount();
    expect(screen.getByTestId("ai-phase").textContent).toContain(
      "Onay bekliyor · cova-app",
    );
  });

  it("köprü okuması 15 dakikadan eskiyse yenileme düğmesi kullanım sayfasını açtırır", () => {
    useDataStore.setState({
      ai: state({ usages: [usage({ observedAtMs: NOW - 22 * 60_000, stale: true })] }),
    });
    mount();
    const button = screen.getByTestId("ai-stale-bridge");
    expect(button.textContent).toContain("Son güncelleme: 22 dk önce");
    fireEvent.click(button);
    expect(fake.called("ai_open_usage_page")).toHaveLength(1);
  });

  it("taze köprü okumasında veya köprüsüz durumda düğme yoktur", () => {
    expect(staleBridgeMinutes(state({}), NOW)).toBeNull();
    expect(
      staleBridgeMinutes(
        state({ usages: [usage({ source: "local_cli", observedAtMs: NOW - 3_600_000 })] }),
        NOW,
      ),
    ).toBeNull();
    expect(
      staleBridgeMinutes(state({ usages: [usage({ observedAtMs: NOW - 16 * 60_000 })] }), NOW),
    ).toBe(16);
  });

  it("kullanım paneli düğmesi ayrı pencereyi açar", () => {
    useDataStore.setState({ ai: state({}) });
    mount();
    fireEvent.click(screen.getByLabelText("Kullanım paneli"));
    expect(fake.called("ai_open_stats_window")).toHaveLength(1);
  });
});

describe("Aşama 2: plan seçici", () => {
  it("hazır planları tahmini bütçeyle listeler ve seçimi ayara yazar", () => {
    render(
      <I18nextProvider i18n={i18n}>
        <PlanSection />
      </I18nextProvider>,
    );
    const select = screen.getByTestId<HTMLSelectElement>("ai-plan");
    const labels = [...select.options].map((o) =>
      o.textContent.replace(/\s/g, " "),
    );
    expect(labels).toEqual([
      "Claude Pro (~19 B token / 5 sa)",
      "Claude Max 5x (~88 B token / 5 sa)",
      "Claude Max 20x (~220 B token / 5 sa)",
      "Özel bütçe",
    ]);
    fireEvent.change(select, { target: { value: "max20x" } });
    expect(fake.called("settings_update")[0]?.args).toEqual({
      patch: { ai: { plan: "max20x" } },
    });
  });
});

