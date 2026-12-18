/**
 * Ayarlar > Kısayollar (Adım 2/3). Beş global kısayolun hepsi buradan
 * düzenlenir. Boş değer kısayolu kapatır; geçersiz yazımı Rust varsayılana
 * çevirir; aynı tuş iki işe verilemez. Kayıt durumu Rust'tan gelir: bir tuşu
 * başka bir uygulama tutuyorsa "kaydedilemedi" görünür.
 */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Settings } from "../../ipc/bindings/Settings";
import type { ShortcutAction } from "../../ipc/bindings/ShortcutAction";
import type { ShortcutStatus } from "../../ipc/bindings/ShortcutStatus";
import { commands } from "../../ipc/commands";
import { subscribe } from "../../ipc/events";
import { Button, Card, SectionTitle } from "../controls";
import { useStudio } from "../store";
import { sameShortcut } from "./Productivity";

/** Arayüzdeki sıra; Rust'taki `ShortcutAction::ALL` ile aynı. */
export const SHORTCUT_ACTIONS: readonly ShortcutAction[] = [
  "toggle_island",
  "clipboard",
  "scratchpad",
  "focus",
  "media_play_pause",
];

/** Rust'taki `DEFAULT_*_SHORTCUT` sabitlerinin aynısı (fixture testiyle denetlenir). */
export const DEFAULT_SHORTCUTS: Record<ShortcutAction, string> = {
  toggle_island: "Alt+Shift+Space",
  clipboard: "Alt+Shift+V",
  scratchpad: "Alt+Shift+N",
  focus: "Alt+Shift+F",
  media_play_pause: "Alt+Shift+P",
};

export function shortcutValue(
  settings: Settings,
  action: ShortcutAction,
): string {
  switch (action) {
    case "scratchpad":
      return settings.scratchpad.shortcut;
    case "toggle_island":
      return settings.shortcuts.toggleIsland;
    case "clipboard":
      return settings.shortcuts.clipboard;
    case "focus":
      return settings.shortcuts.focus;
    case "media_play_pause":
      return settings.shortcuts.mediaPlayPause;
  }
}

/** Bir kısayolu değiştiren ayar yaması. */
export function shortcutPatch(action: ShortcutAction, value: string) {
  switch (action) {
    case "scratchpad":
      return { scratchpad: { shortcut: value } };
    case "toggle_island":
      return { shortcuts: { toggleIsland: value } };
    case "clipboard":
      return { shortcuts: { clipboard: value } };
    case "focus":
      return { shortcuts: { focus: value } };
    case "media_play_pause":
      return { shortcuts: { mediaPlayPause: value } };
  }
}

/** Aynı tuşu kullanan başka bir işlem varsa onu döndürür. */
export function conflictingAction(
  settings: Settings,
  action: ShortcutAction,
  wanted: string,
): ShortcutAction | null {
  if (wanted.trim() === "") return null;
  for (const other of SHORTCUT_ACTIONS) {
    if (other === action) continue;
    const v = shortcutValue(settings, other);
    if (v !== "" && sameShortcut(v, wanted)) return other;
  }
  return null;
}

type Problem = { kind: "invalid" } | { kind: "conflict"; with: ShortcutAction };

function ShortcutRow({
  action,
  settings,
  status,
}: {
  action: ShortcutAction;
  settings: Settings;
  status: ShortcutStatus | undefined;
}) {
  const { t } = useTranslation();
  const save = useStudio((s) => s.save);
  const current = shortcutValue(settings, action);
  const [draft, setDraft] = useState<string | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const value = draft ?? current;

  const commit = (wanted: string) => {
    const clash = conflictingAction(settings, action, wanted);
    if (clash !== null) {
      setProblem({ kind: "conflict", with: clash });
      return;
    }
    void save(shortcutPatch(action, wanted)).then((ok) => {
      const now = useStudio.getState().settings;
      const saved = now ? shortcutValue(now, action) : undefined;
      // Rust geçersiz yazımı varsayılana çevirir; bunu kullanıcıya söyleriz.
      const invalid =
        ok &&
        wanted !== "" &&
        saved !== undefined &&
        !sameShortcut(saved, wanted);
      setProblem(invalid ? { kind: "invalid" } : null);
      setDraft(null);
    });
  };

  const state =
    current === ""
      ? "off"
      : status === undefined
        ? "unknown"
        : status.registered && sameShortcut(status.shortcut, current)
          ? "on"
          : "failed";

  return (
    <div
      data-testid={`shortcut-row-${action}`}
      className="flex flex-col gap-1 px-4 py-3"
    >
      <div className="flex items-center justify-between gap-4">
        <div className="min-w-0">
          <p className="text-sm">{t(`studio.shortcuts.action.${action}`)}</p>
          <p
            data-testid={`shortcut-state-${action}`}
            className={`mt-0.5 text-xs ${state === "failed" ? "text-[#fda4af]" : "text-white/55"}`}
          >
            {t(`studio.shortcuts.state.${state}`)}
          </p>
        </div>
        <form
          className="flex shrink-0 items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            commit(value.trim());
          }}
        >
          <input
            aria-label={t(`studio.shortcuts.action.${action}`)}
            value={value}
            placeholder={t("studio.shortcuts.offPlaceholder")}
            onChange={(e) => {
              setDraft(e.target.value);
              setProblem(null);
            }}
            className="studio-input w-40 rounded-lg px-2 py-1.5 text-sm"
          />
          <Button
            type="submit"
            disabled={draft === null || sameShortcut(draft, current)}
          >
            {t("studio.notes.apply")}
          </Button>
          <Button
            disabled={current === ""}
            onClick={() => {
              setDraft(null);
              commit("");
            }}
          >
            {t("studio.shortcuts.disable")}
          </Button>
          <Button
            disabled={sameShortcut(current, DEFAULT_SHORTCUTS[action])}
            onClick={() => {
              setDraft(null);
              commit(DEFAULT_SHORTCUTS[action]);
            }}
          >
            {t("studio.shortcuts.reset")}
          </Button>
        </form>
      </div>
      {problem !== null && (
        <p role="alert" className="text-right text-xs text-[#fda4af]">
          {problem.kind === "invalid"
            ? t("studio.shortcuts.invalid", {
                value: DEFAULT_SHORTCUTS[action],
              })
            : t("studio.shortcuts.conflict", {
                action: t(`studio.shortcuts.action.${problem.with}`),
              })}
        </p>
      )}
    </div>
  );
}

export function ShortcutsSection() {
  const { t } = useTranslation();
  const settings = useStudio((s) => s.settings);
  const [statuses, setStatuses] = useState<ShortcutStatus[]>([]);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | null = null;
    commands
      .shortcutsStatus()
      .then((list) => {
        if (alive) setStatuses(list);
      })
      .catch(() => undefined);
    void subscribe("shortcuts://status", (list) => {
      setStatuses(list);
    }).then((u) => {
      if (alive) unlisten = u;
      else u();
    });
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  if (!settings) return null;
  return (
    <section>
      <SectionTitle>{t("studio.nav.shortcuts")}</SectionTitle>
      <p className="mb-3 text-xs text-white/55">{t("studio.shortcuts.hint")}</p>
      <Card>
        {SHORTCUT_ACTIONS.map((action) => (
          <ShortcutRow
            key={action}
            action={action}
            settings={settings}
            status={statuses.find((s) => s.action === action)}
          />
        ))}
      </Card>
    </section>
  );
}
