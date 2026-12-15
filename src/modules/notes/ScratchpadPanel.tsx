/**
 * Hızlı Not (§7.6, §8.E). Ada normalde odak almaz (`WS_EX_NOACTIVATE`); yazmaya
 * başlarken `scratchpad_open` ile klavye odağı adaya geçer, kapanınca odak önceki
 * pencereye döner. Kayıt Rust'ta 500 ms gecikmeyle ve atomik yazılır.
 */
import { Keyboard } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { commands } from "../../ipc/commands";
import { useDataStore } from "../../stores/data";
import { useProductivityStore } from "../../stores/productivity";

/** Rust tarafındaki üst sınırla aynı (1 MB). */
export const SCRATCHPAD_MAX_BYTES = 1024 * 1024;

function ShortcutField({ value }: { value: string }) {
  const { t } = useTranslation();
  const status = useProductivityStore((s) => s.shortcut);
  return (
    <label className="text-muted flex items-center gap-1.5 text-[10px]">
      <Keyboard size={11} />
      <input
        key={value}
        defaultValue={value}
        aria-label={t("notes.shortcut")}
        className="bg-faint w-28 rounded-md px-1.5 py-0.5 text-[11px] text-[var(--island-fg)]"
        onClick={(e) => {
          e.stopPropagation();
        }}
        onBlur={(e) => {
          const next = e.currentTarget.value.trim();
          if (next.length > 0 && next !== value)
            run(commands.updateSettings({ scratchpad: { shortcut: next } }));
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
        }}
      />
      {status !== null && !status.registered && (
        <span role="status" className="text-[#f59e0b]">
          {t("notes.shortcutFailed")}
        </span>
      )}
    </label>
  );
}

export function ScratchpadPanel() {
  const { t } = useTranslation();
  const open = useProductivityStore((s) => s.scratchpadOpen);
  const shortcut = useDataStore((s) => s.settings?.scratchpad.shortcut);
  const [text, setText] = useState<string | null>(null);
  const ref = useRef<HTMLTextAreaElement>(null);
  const isOpen = () => useProductivityStore.getState().scratchpadOpen;

  useEffect(() => {
    let alive = true;
    commands
      .scratchpadLoad()
      .then((s) => {
        if (alive) setText(s);
      })
      .catch(() => {
        if (alive) setText("");
      });
    return () => {
      alive = false;
      // Sekmeden çıkınca odak önceki pencereye dönsün.
      if (useProductivityStore.getState().scratchpadOpen)
        run(commands.scratchpadClose());
    };
  }, []);

  useEffect(() => {
    if (open && text !== null) ref.current?.focus();
  }, [open, text]);

  const ensureOpen = () => {
    if (!isOpen()) run(commands.scratchpadOpen());
  };

  return (
    <div data-testid="scratchpad-panel" className="flex h-full flex-col gap-1.5">
      <textarea
        ref={ref}
        aria-label={t("notes.title")}
        placeholder={t("notes.placeholder")}
        disabled={text === null}
        value={text ?? ""}
        spellCheck={false}
        className="bg-faint min-h-0 flex-1 resize-none rounded-lg p-2.5 font-mono text-xs leading-relaxed outline-none"
        onPointerDown={(e) => {
          e.stopPropagation();
          ensureOpen();
        }}
        onClick={(e) => {
          e.stopPropagation();
        }}
        onFocus={ensureOpen}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            run(commands.scratchpadClose());
          }
        }}
        onChange={(e) => {
          const next = e.currentTarget.value;
          if (new TextEncoder().encode(next).length > SCRATCHPAD_MAX_BYTES)
            return;
          setText(next);
          run(commands.scratchpadSave(next));
        }}
      />
      <div className="flex items-center justify-between">
        <span className="text-muted text-[10px]">
          {open ? t("notes.escHint") : t("notes.clickHint")}
        </span>
        {shortcut !== undefined && <ShortcutField value={shortcut} />}
      </div>
    </div>
  );
}
