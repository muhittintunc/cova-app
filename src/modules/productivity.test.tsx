/** Faz 4 arayüz testleri: raf, odak, pano, hızlı not ve olay bağlama. */
import { act, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { expandPinned, startProductivity } from "../app/productivity";
import { NotificationCapsule } from "../components/island/NotificationCapsule";
import { i18n } from "../i18n";
import type { ClipItem } from "../ipc/bindings/ClipItem";
import type { FocusState } from "../ipc/bindings/FocusState";
import type { ShelfItem } from "../ipc/bindings/ShelfItem";
import { setTransport } from "../ipc/transport";
import { initialData, useDataStore } from "../stores/data";
import { emptyLayout, initialMachine, useIslandStore } from "../stores/island";
import {
  focusProgress,
  idleFocus,
  initialProductivity,
  useProductivityStore,
} from "../stores/productivity";
import {
  FakeTransport,
  freeLicense,
  settingsFixture,
} from "../test/fakeTransport";
import {
  ClipboardPanel,
  filterClips,
  normalizeExeName,
  TRANSFORM_ACTIONS,
} from "./clipboard/ClipboardPanel";
import { FocusPanel, presetMinutes } from "./focus/FocusPanel";
import { ScratchpadPanel } from "./notes/ScratchpadPanel";
import { ShelfPanel, textFromDataTransfer } from "./shelf/ShelfPanel";

let fake: FakeTransport;

function mount(node: ReactNode) {
  return render(<I18nextProvider i18n={i18n}>{node}</I18nextProvider>);
}

function dt(data: Record<string, string>): DataTransfer {
  return { getData: (t: string) => data[t] ?? "" } as unknown as DataTransfer;
}

function shelfItem(p: Partial<ShelfItem>): ShelfItem {
  return {
    id: 1,
    kind: "file",
    displayName: "rapor.pdf",
    path: "C:\\Users\\demo\\rapor.pdf",
    owned: false,
    preview: null,
    sizeBytes: 1536,
    addedAtMs: 0,
    ...p,
  };
}

function clip(p: Partial<ClipItem>): ClipItem {
  return {
    id: 1,
    kind: "text",
    text: "merhaba",
    files: [],
    preview: "merhaba",
    pinned: false,
    copiedAtMs: 0,
    sourceApp: "notepad.exe",
    ...p,
  };
}

const running: FocusState = {
  phase: "focus",
  paused: false,
  preset: "classic",
  totalMs: 25 * 60_000,
  remainingMs: 15 * 60_000,
  completedFocus: 2,
};

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  fake = new FakeTransport();
  setTransport(fake);
  useDataStore.setState({ ...initialData, settings: settingsFixture });
  useIslandStore.setState({
    machine: initialMachine,
    layout: emptyLayout,
    pointer: { inside: false, dragHover: false, gaze: null },
  });
  useProductivityStore.setState(initialProductivity);
});

describe("yardımcılar", () => {
  it("focusProgress geçen süreyi 0..1 verir, boştayken 0", () => {
    expect(focusProgress(idleFocus)).toBe(0);
    expect(focusProgress(running)).toBeCloseTo(0.4);
    expect(focusProgress({ ...running, remainingMs: -5 })).toBe(1);
  });

  it("presetMinutes ön ayarları ve sınırlanmış özel süreyi verir", () => {
    const s = { customFocusMin: 500, customBreakMin: 0 };
    expect(presetMinutes("classic", s)).toEqual([25, 5]);
    expect(presetMinutes("long", s)).toEqual([50, 10]);
    expect(presetMinutes("custom", s)).toEqual([180, 1]);
  });

  it("normalizeExeName kara liste girdisini exe adına çevirir", () => {
    expect(normalizeExeName("  KeePassXC ")).toBe("keepassxc.exe");
    expect(normalizeExeName("C:\\Apps\\1Password.EXE")).toBe("1password.exe");
    expect(normalizeExeName("   ")).toBeNull();
  });

  it("textFromDataTransfer önce bağlantıyı, sonra düz metni alır", () => {
    expect(
      textFromDataTransfer(
        dt({
          "text/uri-list": "# yorum\nhttps://ornek.test/a",
          "text/plain": "x",
        }),
      ),
    ).toBe("https://ornek.test/a");
    expect(textFromDataTransfer(dt({ "text/plain": "not" }))).toBe("not");
    expect(textFromDataTransfer(dt({ "text/plain": "  " }))).toBeNull();
  });
});

describe("ShelfPanel", () => {
  it("öğeleri listeler; kopyala ve kaldır komut gönderir", () => {
    useProductivityStore.setState({ shelf: [shelfItem({})] });
    mount(<ShelfPanel />);
    expect(screen.getByText("rapor.pdf")).toBeTruthy();
    expect(screen.getByTestId("shelf-count").textContent).toBe("1");
    fireEvent.click(screen.getByLabelText("Panoya kopyala"));
    fireEvent.click(screen.getByLabelText("Raftan kaldır"));
    expect(fake.called("shelf_copy")[0]?.args).toEqual({ id: 1 });
    expect(fake.called("shelf_remove")[0]?.args).toEqual({ id: 1 });
  });

  it("4 px sürüklemeden sonra yerel dışarı sürüklemeyi başlatır", () => {
    useProductivityStore.setState({ shelf: [shelfItem({ id: 7 })] });
    mount(<ShelfPanel />);
    const row = screen.getByText("rapor.pdf").closest("li");
    if (row === null) throw new Error("satır yok");
    fireEvent.pointerDown(row, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(row, { buttons: 1, clientX: 2, clientY: 0 });
    expect(fake.called("shelf_start_drag_out")).toHaveLength(0);
    fireEvent.pointerMove(row, { buttons: 1, clientX: 10, clientY: 0 });
    expect(fake.called("shelf_start_drag_out")[0]?.args).toEqual({ id: 7 });
  });

  it("HTML5 bırakması metni rafa ekler, ret nedenini gösterir", () => {
    useProductivityStore.setState({ shelfRejected: "too_large" });
    mount(<ShelfPanel />);
    fireEvent.drop(screen.getByTestId("shelf-panel"), {
      dataTransfer: dt({ "text/plain": "kısa not" }),
    });
    expect(fake.called("shelf_add_text")[0]?.args).toEqual({
      text: "kısa not",
    });
    expect(screen.getByRole("alert").textContent).toContain("çok büyük");
  });
});

describe("FocusPanel", () => {
  it("boştayken ön ayar süresini gösterir ve başlatır", () => {
    mount(<FocusPanel />);
    expect(screen.getByTestId("focus-clock").textContent).toBe("25:00");
    fireEvent.click(screen.getByLabelText("Başlat"));
    expect(fake.called("focus_command")[0]?.args).toEqual({
      command: { kind: "start", preset: "classic" },
    });
  });

  it("çalışırken kalan süre, duraklat ve atla", () => {
    useProductivityStore.setState({ focus: running });
    mount(<FocusPanel />);
    expect(screen.getByTestId("focus-clock").textContent).toBe("15:00");
    fireEvent.click(screen.getByLabelText("Duraklat"));
    fireEvent.click(screen.getByLabelText("Atla"));
    expect(fake.called("focus_command").map((c) => c.args)).toEqual([
      { command: { kind: "pause" } },
      { command: { kind: "skip" } },
    ]);
  });
});

describe("ClipboardPanel", () => {
  it("öğeleri gösterir; yapıştır, sabitle ve temizle komut gönderir", () => {
    useProductivityStore.setState({
      clipboard: {
        items: [
          clip({ id: 3 }),
          clip({ id: 4, preview: "sabit", pinned: true }),
        ],
        pinsPersisted: true,
        enabled: true,
        limit: null,
        canPin: true,
      },
    });
    mount(<ClipboardPanel />);
    expect(screen.getAllByTestId("clip-row")).toHaveLength(2);
    const [firstPaste] = screen.getAllByLabelText("Önceki pencereye yapıştır");
    if (firstPaste === undefined) throw new Error("düğme yok");
    fireEvent.click(firstPaste);
    fireEvent.click(screen.getByLabelText("Sabitle"));
    fireEvent.click(screen.getByText("Geçmişi temizle"));
    expect(fake.called("clipboard_paste")[0]?.args).toEqual({ id: 3 });
    expect(fake.called("clipboard_pin")[0]?.args).toEqual({
      id: 3,
      pinned: true,
    });
    expect(fake.called("clipboard_clear")).toHaveLength(1);
  });

  it("atlanan kopyanın yalnızca nedenini ve kaydedilmeyen sabitleri bildirir", () => {
    useProductivityStore.setState({
      clipboard: {
        items: [clip({ pinned: true })],
        pinsPersisted: false,
        enabled: true,
        limit: null,
        canPin: true,
      },
      clipSkipped: { reason: "app_blacklisted", seq: 1 },
    });
    mount(<ClipboardPanel />);
    expect(screen.getByTestId("clip-skipped").textContent).toContain(
      "Kara listedeki",
    );
    expect(screen.getByRole("status").textContent).toContain("kaydedilmiyor");
  });

  it("arama Türkçe harf kurallarıyla metinde, dosyada ve kaynakta arar", () => {
    const items = [
      clip({
        id: 1,
        text: "İstanbul toplantısı",
        preview: "İstanbul toplantısı",
      }),
      clip({
        id: 2,
        text: "fatura",
        preview: "fatura",
        sourceApp: "chrome.exe",
      }),
      clip({
        id: 3,
        kind: "files",
        text: null,
        files: ["C:\\Rapor\\özet.pdf"],
        preview: "özet.pdf",
        sourceApp: null,
      }),
    ];
    expect(filterClips(items, "").map((c) => c.id)).toEqual([1, 2, 3]);
    expect(filterClips(items, "istanbul").map((c) => c.id)).toEqual([1]);
    expect(filterClips(items, "CHROME").map((c) => c.id)).toEqual([2]);
    expect(filterClips(items, "rapor özet").map((c) => c.id)).toEqual([3]);
    expect(filterClips(items, "yok")).toEqual([]);
  });

  it("arama kutusu listeyi süzer, odak ister ve Esc önce sorguyu temizler", () => {
    useProductivityStore.setState({
      clipboard: {
        items: [
          clip({ id: 1, preview: "elma" }),
          clip({ id: 2, text: "armut", preview: "armut" }),
        ],
        pinsPersisted: true,
        enabled: true,
        limit: null,
        canPin: true,
      },
    });
    mount(<ClipboardPanel />);
    const box = screen.getByTestId("clip-search");
    fireEvent.focus(box);
    expect(fake.called("clipboard_search_focus").length).toBeGreaterThan(0);
    fireEvent.change(box, { target: { value: "arm" } });
    expect(screen.getAllByTestId("clip-row")).toHaveLength(1);
    fireEvent.change(box, { target: { value: "kiraz" } });
    expect(screen.getByTestId("clip-no-match")).toBeTruthy();
    fireEvent.keyDown(box, { key: "Escape" });
    expect((box as HTMLInputElement).value).toBe("");
    expect(screen.getAllByTestId("clip-row")).toHaveLength(2);
    fireEvent.keyDown(box, { key: "Escape" });
    expect(fake.called("clipboard_search_blur").length).toBeGreaterThan(0);
  });

  it("Alt+Shift+V isteği arama kutusuna odak verir", () => {
    useProductivityStore.setState({
      clipboard: {
        items: [clip({ id: 1 })],
        pinsPersisted: true,
        enabled: true,
        limit: null,
        canPin: true,
      },
    });
    mount(<ClipboardPanel />);
    act(() => {
      useProductivityStore.getState().requestClipSearch();
    });
    expect(document.activeElement).toBe(screen.getByTestId("clip-search"));
  });

  it("metin öğesinde dönüşüm çiplerini açar ve doğru komutu gönderir", async () => {
    useProductivityStore.setState({
      clipboard: {
        items: [
          clip({ id: 7, text: '{"a":1}', preview: '{"a":1}' }),
          clip({
            id: 8,
            kind: "files",
            text: null,
            files: ["C:\\a.txt"],
            preview: "a.txt",
          }),
        ],
        pinsPersisted: true,
        enabled: true,
        limit: null,
        canPin: true,
      },
    });
    mount(<ClipboardPanel />);
    // Dosya öğesinde dönüşüm düğmesi yok.
    expect(screen.getAllByLabelText("Metin dönüşümleri")).toHaveLength(1);
    fireEvent.click(screen.getByLabelText("Metin dönüşümleri"));
    expect(screen.getByTestId("clip-transforms").children).toHaveLength(
      TRANSFORM_ACTIONS.length,
    );
    fireEvent.click(screen.getByTestId("clip-transform-json"));
    expect(fake.called("clipboard_copy_transformed")[0]?.args).toEqual({
      id: 7,
      transform: "json_pretty",
      paste: false,
    });
    expect(
      (await screen.findByTestId("clip-transform-result")).textContent,
    ).toContain("kopyalandı");
    fireEvent.click(screen.getByTestId("clip-transform-plainPaste"));
    expect(fake.called("clipboard_copy_transformed")[1]?.args).toEqual({
      id: 7,
      transform: "plain",
      paste: true,
    });
  });

  it("geçersiz JSON hatasını gösterir", async () => {
    fake.reply(
      "clipboard_copy_transformed",
      new Error("JSON geçersiz: satır 1, sütun 2"),
    );
    useProductivityStore.setState({
      clipboard: {
        items: [clip({ id: 9, text: "{x", preview: "{x" })],
        pinsPersisted: true,
        enabled: true,
        limit: null,
        canPin: true,
      },
    });
    mount(<ClipboardPanel />);
    fireEvent.click(screen.getByLabelText("Metin dönüşümleri"));
    fireEvent.click(screen.getByTestId("clip-transform-json"));
    expect(
      (await screen.findByTestId("clip-transform-result")).textContent,
    ).toContain("JSON geçersiz");
  });
});

describe("ScratchpadPanel", () => {
  it("notu yükler, yazınca odak açar ve kaydeder, Esc ile kapatır", async () => {
    fake.reply("scratchpad_load", "ilk satır");
    mount(<ScratchpadPanel />);
    const area = await screen.findByDisplayValue("ilk satır");
    fireEvent.pointerDown(area);
    expect(fake.called("scratchpad_open")).toHaveLength(1);
    fireEvent.change(area, { target: { value: "ilk satır\nikinci" } });
    expect(fake.called("scratchpad_save")[0]?.args).toEqual({
      text: "ilk satır\nikinci",
    });
    fireEvent.keyDown(area, { key: "Escape" });
    expect(fake.called("scratchpad_close")).toHaveLength(1);
  });
});

describe("olay bağlama", () => {
  it("Hızlı Not açılınca Not sekmesine geçer ve ada sabitlenip genişler", async () => {
    const stop = await startProductivity();
    act(() => {
      fake.emit("scratchpad://state", { open: true });
    });
    expect(useProductivityStore.getState().tab).toBe("notes");
    expect(useProductivityStore.getState().scratchpadOpen).toBe(true);
    const m = useIslandStore.getState().machine;
    expect(m.mode).toBe("expanded");
    expect(m.pinned).toBe(true);
    stop();
  });

  it("rafa sürükleme Raf sekmesini açar, odak durumu mağazaya yazılır", async () => {
    const stop = await startProductivity();
    act(() => {
      fake.emit("shelf://drag", { active: true });
      fake.emit("focus://state", running);
    });
    const s = useProductivityStore.getState();
    expect(s.tab).toBe("shelf");
    expect(s.shelfDragActive).toBe(true);
    expect(s.focus.remainingMs).toBe(running.remainingMs);
    stop();
  });

  it("expandPinned zaten sabitken bir şey yapmaz", () => {
    useIslandStore.setState({
      machine: { ...initialMachine, mode: "expanded", pinned: true },
    });
    expandPinned();
    expect(useIslandStore.getState().machine.pinned).toBe(true);
  });
});

describe("NotificationCapsule", () => {
  it("odak bitişini gösterir", () => {
    mount(
      <NotificationCapsule
        n={
          {
            id: 1,
            kind: { type: "focus_finished", phase: "focus", next: "break" },
          } as never
        }
      />,
    );
    expect(screen.getByText(/mola zamanı/)).toBeTruthy();
  });

  it("Aşama 2: AI eşiğini tahmini yüzdeyle, yenilenmeyi düz metinle gösterir", () => {
    const { unmount } = mount(
      <NotificationCapsule
        n={{
          id: 2,
          expiresAtMs: 0,
          kind: {
            type: "ai_limit",
            level: "red",
            usedPct: 96,
            estimated: true,
          },
        }}
      />,
    );
    expect(screen.getByText("Claude limiti dolmak üzere")).toBeTruthy();
    expect(screen.getByText("~%96")).toBeTruthy();
    unmount();
    mount(
      <NotificationCapsule
        n={{ id: 3, expiresAtMs: 0, kind: { type: "ai_reset" } }}
      />,
    );
    expect(screen.getByText("Claude limiti yenilendi")).toBeTruthy();
  });
});

describe("Aşama 2: Free sınırları", () => {
  it("Free rafta sayaç 3'e göre yazılır; dolunca uyarı ve Pro'ya Geç görünür", () => {
    useDataStore.setState({ license: freeLicense });
    useProductivityStore.setState({
      shelf: [shelfItem({ id: 1 }), shelfItem({ id: 2 }), shelfItem({ id: 3 })],
    });
    mount(<ShelfPanel />);
    expect(screen.getByTestId("shelf-count").textContent).toBe("3/3");
    expect(screen.getByTestId("shelf-free-limit").textContent).toContain(
      "Free raf dolu",
    );
    fireEvent.click(screen.getByTestId("shelf-upgrade"));
    expect(fake.called("settings_open_window")[0]?.args).toEqual({
      route: "license",
    });
  });

  it("Free rafta yer varken uyarı yoktur", () => {
    useDataStore.setState({ license: freeLicense });
    useProductivityStore.setState({ shelf: [shelfItem({})] });
    mount(<ShelfPanel />);
    expect(screen.getByTestId("shelf-count").textContent).toBe("1/3");
    expect(screen.queryByTestId("shelf-free-limit")).toBeNull();
  });

  it("Free panoda sınır yazılır ve sabitleme hakkı bitince sabitle düğmesi kapanır", () => {
    useDataStore.setState({ license: freeLicense });
    useProductivityStore.setState({
      clipboard: {
        items: [clip({ id: 7 }), clip({ id: 8, pinned: true })],
        pinsPersisted: true,
        enabled: true,
        limit: 5,
        canPin: false,
      },
    });
    mount(<ClipboardPanel />);
    expect(screen.getByTestId("clip-free-limit").textContent).toContain(
      "en fazla 5",
    );
    const locked = screen.getByLabelText<HTMLButtonElement>(
      "Free'de sabitleme sınırına ulaşıldı",
    );
    expect(locked.disabled).toBe(true);
    // Sabitli öğenin sabitini kaldırmak her zaman serbesttir.
    expect(
      screen.getByLabelText<HTMLButtonElement>("Sabitlemeyi kaldır").disabled,
    ).toBe(false);
  });
});
