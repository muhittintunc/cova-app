/** "Kenardan bakan yaratık" (§26): gözlerin tepkileri ve çevresindeki işaretler. */
import { act, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { I18nextProvider } from "react-i18next";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { i18n } from "../../i18n";
import type { AiState } from "../../ipc/bindings/AiState";
import { DEFAULT_PLACEMENT } from "../../lib/motion";
import { initialData, useDataStore } from "../../stores/data";
import { emptyLayout, initialMachine, useIslandStore } from "../../stores/island";
import {
  initialProductivity,
  useProductivityStore,
} from "../../stores/productivity";
import { settingsFixture, snapshotFixture } from "../../test/fakeTransport";
import {
  CreatureEyes,
  CreaturePaws,
  EYE_COLOR,
  eyeTone,
  nextBlinkMs,
} from "./Creature";

function mount(node: ReactNode) {
  return render(<I18nextProvider i18n={i18n}>{node}</I18nextProvider>);
}

const noPrivacy = { mic: false, camera: false };

function ai(alert: AiState["alert"]): AiState {
  return {
    active: false,
    usages: [],
    alert,
    cli: null,
    plan: null,
    sources: [],
    budget: null,
    cliStatus: null,
  };
}

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  useDataStore.setState({ ...initialData, settings: settingsFixture });
  useIslandStore.setState({
    machine: initialMachine,
    layout: emptyLayout,
    pointer: { inside: false, dragHover: false, gaze: null },
    placement: DEFAULT_PLACEMENT,
  });
  useProductivityStore.setState(initialProductivity);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("göz tonu", () => {
  it("Claude uyarısı müzikten önce gelir", () => {
    expect(eyeTone("none", false)).toBe("calm");
    expect(eyeTone("none", true)).toBe("music");
    expect(eyeTone("amber", true)).toBe("warn");
    expect(eyeTone("red", true)).toBe("critical");
    expect(EYE_COLOR.music).toContain("--tint-a");
  });

  it("müzik çalarken gözler albüm rengini alır; %95 üstünde kırmızı nefes alır", () => {
    useDataStore.setState({ media: snapshotFixture.media });
    const { rerender } = mount(<CreatureEyes edge="bottom" privacy={noPrivacy} />);
    expect(screen.getByTestId("creature-eyes").dataset.tone).toBe("music");
    act(() => {
      useDataStore.setState({ ai: ai("amber") });
    });
    expect(screen.getByTestId("creature-eyes").dataset.tone).toBe("warn");
    act(() => {
      useDataStore.setState({ ai: ai("red") });
    });
    rerender(
      <I18nextProvider i18n={i18n}>
        <CreatureEyes edge="bottom" privacy={noPrivacy} />
      </I18nextProvider>,
    );
    const eyes = screen.getByTestId("creature-eyes");
    expect(eyes.dataset.tone).toBe("critical");
    expect(eyes.getAttribute("class")).toContain("breathe");
    expect(eyes.getAttribute("aria-label")).toBe(
      "Cova: Claude kullanımı %95'in üstünde",
    );
  });
});

describe("göz kırpma ve bakış", () => {
  it("göz kırpma aralığı 6–10 sn", () => {
    expect(nextBlinkMs(() => 0)).toBe(6000);
    expect(nextBlinkMs(() => 0.999)).toBeLessThan(10_000);
  });

  it("gözler kendiliğinden kırpılıp yeniden açılır", () => {
    vi.useFakeTimers();
    vi.spyOn(Math, "random").mockReturnValue(0);
    mount(<CreatureEyes edge="bottom" privacy={noPrivacy} />);
    const eyes = () => screen.getByTestId("creature-eyes");
    expect(eyes().dataset.blink).toBe("open");
    act(() => {
      vi.advanceTimersByTime(6000);
    });
    expect(eyes().dataset.blink).toBe("closed");
    act(() => {
      vi.advanceTimersByTime(200);
    });
    expect(eyes().dataset.blink).toBe("open");
  });

  it("azaltılmış harekette kırpılmaz", () => {
    vi.useFakeTimers();
    useDataStore.setState({
      settings: {
        ...settingsFixture,
        general: { ...settingsFixture.general, reducedMotion: true },
      },
    });
    mount(<CreatureEyes edge="bottom" privacy={noPrivacy} />);
    act(() => {
      vi.advanceTimersByTime(20_000);
    });
    expect(screen.getByTestId("creature-eyes").dataset.blink).toBe("open");
  });

  it("göz bebekleri Rust'ın bildirdiği bakış yönüne kayar", () => {
    mount(<CreatureEyes edge="bottom" privacy={noPrivacy} />);
    expect(screen.getByTestId("creature-eyes").dataset.gaze).toBe("center");
    act(() => {
      useIslandStore.setState({
        pointer: { inside: false, dragHover: false, gaze: { x: 2, y: -1 } },
      });
    });
    const eyes = screen.getByTestId("creature-eyes");
    expect(eyes.dataset.gaze).toBe("2,-1");
    const pupil = eyes.querySelector(".creature-pupil") as SVGElement;
    expect(pupil.style.transform).toBe("translate(1.6px, -0.55px)");
  });
});

describe("işaretler", () => {
  it("mikrofon açıkken gözün yanında kırmızı nokta, kamera yeşil", () => {
    mount(<CreatureEyes edge="bottom" privacy={{ mic: true, camera: false }} />);
    expect(screen.getByTestId("creature-mic").getAttribute("fill")).toBe("#ef4444");
    expect(screen.queryByTestId("creature-camera")).toBeNull();
  });

  it("odak sürerken gözlerin çevresinde ilerleme halkası döner", () => {
    mount(<CreatureEyes edge="bottom" privacy={noPrivacy} />);
    expect(screen.queryByTestId("focus-ring")).toBeNull();
    act(() => {
      useProductivityStore.setState({
        focus: {
          phase: "focus",
          paused: false,
          preset: "classic",
          totalMs: 25 * 60_000,
          remainingMs: 15 * 60_000,
          completedFocus: 0,
        },
      });
    });
    const ring = screen.getByTestId("focus-ring");
    expect(ring.dataset.phase).toBe("focus");
    expect(Number(ring.dataset.progress)).toBeCloseTo(0.4);
  });

  it("patiler kabartının iki yanında, tabanda durur", () => {
    const { container } = mount(<CreaturePaws cx={380} width={64} edge="bottom" />);
    const paws = container.querySelectorAll<SVGElement>(".creature-paw");
    expect(paws).toHaveLength(2);
    expect(paws[0]?.style.left).toBe(`${String(380 - 35 - 7)}px`);
    expect(paws[1]?.style.left).toBe(`${String(380 + 35 - 7)}px`);
    expect(paws[0]?.style.bottom).toBe("0px");
  });
});
