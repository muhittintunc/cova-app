/** Asistan paneli: selam, tek tıklık işler, bugünkü odak ve yapılacaklar listesi. */
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { i18n } from "../../i18n";
import { setTransport } from "../../ipc/transport";
import { initialData, useDataStore } from "../../stores/data";
import {
  initialProductivity,
  useProductivityStore,
} from "../../stores/productivity";
import { FakeTransport, settingsFixture } from "../../test/fakeTransport";
import {
  AssistantPanel,
  MAX_TODOS,
  TODO_STORAGE_KEY,
  greetingKey,
  loadTodos,
} from "./AssistantPanel";

let fake: FakeTransport;

function mount() {
  return render(
    <I18nextProvider i18n={i18n}>
      <AssistantPanel />
    </I18nextProvider>,
  );
}

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  localStorage.clear();
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState({ ...initialData, settings: settingsFixture });
  useProductivityStore.setState(initialProductivity);
});

describe("AssistantPanel", () => {
  it("ada varsayılan olarak Asistan sekmesiyle açılır", () => {
    expect(initialProductivity.tab).toBe("assistant");
  });

  it("selam günün saatine göre değişir", () => {
    expect(greetingKey(3)).toBe("assistant.greetNight");
    expect(greetingKey(9)).toBe("assistant.greetMorning");
    expect(greetingKey(14)).toBe("assistant.greetAfternoon");
    expect(greetingKey(21)).toBe("assistant.greetEvening");
  });

  it("yapılacak eklenir, işaretlenir, silinir ve yerelde saklanır", () => {
    mount();
    const input = screen.getByRole("textbox", { name: "Yapılacak ekle…" });
    fireEvent.focus(input);
    expect(fake.called("assistant_input_focus")).toHaveLength(1);
    fireEvent.change(input, { target: { value: "  Faturayı öde  " } });
    fireEvent.submit(input);

    const item = screen.getByRole("checkbox", { name: "Faturayı öde" });
    expect(item.getAttribute("aria-checked")).toBe("false");
    expect(loadTodos()).toEqual([
      expect.objectContaining({ text: "Faturayı öde", done: false }),
    ]);

    fireEvent.click(item);
    expect(item.getAttribute("aria-checked")).toBe("true");
    expect(loadTodos()[0]?.done).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Sil" }));
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(loadTodos()).toEqual([]);

    fireEvent.blur(input);
    expect(fake.called("assistant_input_blur").length).toBeGreaterThan(0);
  });

  it("bozuk veya fazla kayıtlar güvenle okunur", () => {
    localStorage.setItem(TODO_STORAGE_KEY, "{bozuk");
    expect(loadTodos()).toEqual([]);
    const many = Array.from({ length: MAX_TODOS + 5 }, (_, i) => ({
      id: i,
      text: `iş ${String(i)}`,
      done: false,
    }));
    localStorage.setItem(
      TODO_STORAGE_KEY,
      JSON.stringify([...many, { id: "x", text: 1 }]),
    );
    expect(loadTodos()).toHaveLength(MAX_TODOS);
  });

  it("tek tıkla odak başlatır ve pencereleri açar", async () => {
    mount();
    fireEvent.click(screen.getByRole("button", { name: "Odak 25 dk" }));
    expect(fake.called("focus_command").at(-1)?.args).toEqual({
      command: { kind: "start", preset: "classic" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Odak Stüdyosu" }));
    expect(fake.called("focus_open_window")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "AI kullanımı" }));
    expect(fake.called("ai_open_stats_window")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Hızlı not" }));
    expect(fake.called("scratchpad_open")).toHaveLength(1);
    expect(useProductivityStore.getState().tab).toBe("notes");
    await waitFor(() => {
      expect(screen.getByTestId("assistant-focus").textContent).toBe(
        "Bugün 0 dk odaklandın",
      );
    });
  });

  it("süren odakta kalan süreyi gösterir ve düğme duraklatır", () => {
    mount();
    act(() => {
      useProductivityStore.setState({
        focus: {
          phase: "focus",
          paused: false,
          preset: "classic",
          totalMs: 25 * 60_000,
          remainingMs: 10 * 60_000 + 5_000,
          completedFocus: 0,
        },
      });
    });
    expect(screen.getByTestId("assistant-focus").textContent).toBe(
      "Odak: 10:05 kaldı (60%)",
    );
    fireEvent.click(screen.getByRole("button", { name: "Duraklat" }));
    expect(fake.called("focus_command").at(-1)?.args).toEqual({
      command: { kind: "pause" },
    });
  });
});
