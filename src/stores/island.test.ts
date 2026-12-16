import { describe, expect, it } from "vitest";
import fixtures from "../../tests/fixtures/island-transitions.json";
import type { IslandEvent } from "../ipc/bindings/IslandEvent";
import type { IslandMachine } from "../ipc/bindings/IslandMachine";
import { applyIslandEvent, emptyLayout, useIslandStore } from "./island";

interface Case {
  name: string;
  start: IslandMachine;
  events: IslandEvent[];
  expect: IslandMachine;
}

describe("ada durum makinesi (Rust ile ortak tablo)", () => {
  for (const c of fixtures as Case[]) {
    it(c.name, () => {
      const end = c.events.reduce(applyIslandEvent, c.start);
      expect(end).toEqual(c.expect);
    });
  }
});

describe("useIslandStore", () => {
  it("içerik gelince compact, gidince idle olur", () => {
    const s = useIslandStore.getState();
    s.setLayout({ ...emptyLayout, privacy: { mic: true, camera: false } });
    expect(useIslandStore.getState().machine.mode).toBe("compact");
    useIslandStore.getState().setLayout(emptyLayout);
    expect(useIslandStore.getState().machine.mode).toBe("idle");
  });

  it("sürükleme bayrağı drag olaylarına çevrilir", () => {
    useIslandStore.getState().setPointer({ inside: true, dragHover: true, gaze: null });
    expect(useIslandStore.getState().machine.dragActive).toBe(true);
    useIslandStore.getState().setPointer({ inside: false, dragHover: false, gaze: null });
    expect(useIslandStore.getState().machine.dragActive).toBe(false);
  });
});
