/** Açılır pencere: eşleştirme kodu, bağlantı durumu, kullanım sayfası (§9.5). */
import type { ExtMessage, StatusReply } from "./messages";
import { normalizeCode } from "./protocol";
import { fill, popupText } from "./popup-text";

const T = popupText(navigator.language);
function $(id: string): HTMLElement {
  const el = document.getElementById(id);
  if (!el) throw new Error(`popup.html: #${id} eksik`);
  return el;
}

const ask = <R>(msg: ExtMessage) => chrome.runtime.sendMessage<R>(msg);

function render(r: StatusReply): void {
  const s = r.status;
  $("state").textContent =
    s.state === "connected"
      ? fill(T.connected, { port: s.port ?? "" })
      : T[s.state];
  $("dot").className = `dot ${
    s.state === "connected" ? "ok" : s.state === "offline" ? "err" : "warn"
  }`;
  const paired = s.state !== "unpaired" && s.state !== "pairing";
  $("pairForm").hidden = paired;
  $("pairHint").hidden = paired;
  $("unpair").hidden = !paired;
  const parts: string[] = [];
  if (r.claudeTabs > 0) parts.push(fill(T.claudeTabs, { n: r.claudeTabs }));
  if (s.lastSentMs !== null)
    parts.push(
      fill(T.lastSent, { time: new Date(s.lastSentMs).toLocaleTimeString() }),
    );
  else if (s.state === "connected") parts.push(T.nothingYet);
  if (r.lastMiss !== null)
    parts.push(fill(T.selectorMiss, { version: r.lastMiss.selectors_version }));
  $("usage").textContent = parts.join(" · ");
  $("error").textContent =
    s.error === null
      ? ""
      : (T.errors[s.error] ?? fill(T.errors.unknown ?? "", { code: s.error }));
}

async function refresh(): Promise<void> {
  render(await ask<StatusReply>({ kind: "status" }));
}

$("pair").textContent = T.pair;
$("pairHint").textContent = T.pairHint;
$("openUsage").textContent = T.openUsage;
$("unpair").textContent = T.unpair;
$("privacy").textContent = T.privacy;

$("pairForm").addEventListener("submit", (e) => {
  e.preventDefault();
  const input = $("code") as HTMLInputElement;
  if (normalizeCode(input.value) === null) {
    $("error").textContent = T.badCode;
    return;
  }
  void ask({ kind: "pair", code: input.value }).then(() => {
    input.value = "";
    return refresh();
  });
});
$("openUsage").addEventListener("click", () => {
  void ask({ kind: "openUsage" });
});
$("unpair").addEventListener("click", () => {
  void ask({ kind: "unpair" }).then(refresh);
});

void refresh();
window.setInterval(() => void refresh(), 1000);
