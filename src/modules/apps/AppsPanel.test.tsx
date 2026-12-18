/** Uygulamalar sekmesi: açık pencereleri listeler, tıklanınca o pencereye geçer. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it } from "vitest";
import { i18n } from "../../i18n";
import { setTransport } from "../../ipc/transport";
import { initialMachine, useIslandStore } from "../../stores/island";
import { FakeTransport } from "../../test/fakeTransport";
import { AppsPanel, appName, hueOf } from "./AppsPanel";

let fake: FakeTransport;

function mount() {
  return render(
    <I18nextProvider i18n={i18n}>
      <AppsPanel />
    </I18nextProvider>,
  );
}

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  fake = new FakeTransport();
  setTransport(fake);
  useIslandStore.setState({
    machine: { ...initialMachine, mode: "expanded", pinned: true },
  });
});

describe("AppsPanel", () => {
  it("uygulama adı exe'den gelir; yoksa başlık kullanılır", () => {
    expect(appName({ id: 1, title: "Gmail - Chrome", exe: "chrome.exe" })).toBe(
      "Chrome",
    );
    expect(appName({ id: 2, title: "Belge", exe: "" })).toBe("Belge");
    expect(hueOf("chrome.exe")).toBe(hueOf("CHROME.EXE"));
  });

  it("pencereleri listeler ve tıklanan pencereye geçip adayı kapatır", async () => {
    fake.reply("apps_list", [
      { id: 101, title: "Gelen Kutusu - Outlook", exe: "OUTLOOK.EXE" },
      { id: 202, title: "rapor.xlsx - Excel", exe: "EXCEL.EXE" },
    ]);
    mount();
    const excel = await screen.findByRole("button", {
      name: "rapor.xlsx - Excel penceresine geç",
    });
    expect(
      screen.getByRole("button", {
        name: "Gelen Kutusu - Outlook penceresine geç",
      }),
    ).toBeTruthy();
    fireEvent.click(excel);
    expect(fake.called("apps_activate").at(-1)?.args).toEqual({ id: 202 });
    expect(useIslandStore.getState().machine.mode).not.toBe("expanded");
  });

  it("boş listede ve hatada açıklama gösterir", async () => {
    fake.reply("apps_list", []);
    const { unmount } = mount();
    expect(await screen.findByText("Açık uygulama penceresi yok.")).toBeTruthy();
    unmount();

    fake.reply("apps_list", new Error("x"));
    mount();
    await waitFor(() => {
      expect(screen.getByRole("alert").textContent).toBe(
        "Pencereler okunamadı.",
      );
    });
  });
});
