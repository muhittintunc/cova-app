/** Raf, Odak, Pano ve Hızlı Not ayarları (§8.C, §8.E). */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { FocusPreset } from "../../ipc/bindings/FocusPreset";
import {
  Button,
  Card,
  ExeList,
  Row,
  SectionTitle,
  Select,
  Slider,
  Toggle,
  useFeature,
} from "../controls";
import { useStudio } from "../store";

export function ShelfSection() {
  const { t } = useTranslation();
  const shelf = useStudio((s) => s.settings?.shelf);
  const save = useStudio((s) => s.save);
  const allowed = useFeature("drop_shelf");
  if (!shelf) return null;
  return (
    <section>
      <SectionTitle>{t("studio.nav.shelf")}</SectionTitle>
      <Card>
        <Row
          label={t("studio.shelf.dwell")}
          hint={t("studio.shelf.dwellHint")}
          pro={!allowed}
        >
          <Slider
            label={t("studio.shelf.dwell")}
            value={shelf.dwellMs}
            min={120}
            max={400}
            step={10}
            format={(v) => `${String(v)} ms`}
            onCommit={(dwellMs) => void save({ shelf: { dwellMs } })}
          />
        </Row>
      </Card>
    </section>
  );
}

export function FocusSection() {
  const { t } = useTranslation();
  const f = useStudio((s) => s.settings?.focus);
  const save = useStudio((s) => s.save);
  if (!f) return null;
  const presets: { value: FocusPreset; label: string }[] = [
    { value: "classic", label: t("focus.preset.classic", { focus: 25, rest: 5 }) },
    { value: "long", label: t("focus.preset.long", { focus: 50, rest: 10 }) },
    { value: "custom", label: t("focus.preset.custom") },
  ];
  return (
    <section>
      <SectionTitle>{t("studio.nav.focus")}</SectionTitle>
      <Card>
        <Row label={t("studio.focus.preset")}>
          <Select
            label={t("studio.focus.preset")}
            value={f.preset}
            options={presets}
            onChange={(preset) => void save({ focus: { preset } })}
          />
        </Row>
        {f.preset === "custom" && (
          <>
            <Row label={t("focus.customFocus")}>
              <Slider
                label={t("focus.customFocus")}
                value={f.customFocusMin}
                min={1}
                max={180}
                step={1}
                format={(v) => String(v)}
                onCommit={(customFocusMin) =>
                  void save({ focus: { customFocusMin } })
                }
              />
            </Row>
            <Row label={t("focus.customBreak")}>
              <Slider
                label={t("focus.customBreak")}
                value={f.customBreakMin}
                min={1}
                max={180}
                step={1}
                format={(v) => String(v)}
                onCommit={(customBreakMin) =>
                  void save({ focus: { customBreakMin } })
                }
              />
            </Row>
          </>
        )}
        <Row label={t("studio.focus.sound")}>
          <Toggle
            label={t("studio.focus.sound")}
            checked={f.sound}
            onChange={(sound) => void save({ focus: { sound } })}
          />
        </Row>
      </Card>
    </section>
  );
}

export function ClipboardSection() {
  const { t } = useTranslation();
  const c = useStudio((s) => s.settings?.clipboard);
  const save = useStudio((s) => s.save);
  const allowed = useFeature("clipboard_history");
  if (!c) return null;
  return (
    <section>
      <SectionTitle>{t("studio.nav.clipboard")}</SectionTitle>
      <p className="mb-3 text-xs text-white/55">{t("studio.clipboard.hint")}</p>
      <Card>
        <Row label={t("studio.clipboard.enabled")} pro={!allowed}>
          <Toggle
            label={t("studio.clipboard.enabled")}
            checked={c.enabled && allowed}
            disabled={!allowed}
            onChange={(enabled) => void save({ clipboard: { enabled } })}
          />
        </Row>
        <ExeList
          label={t("studio.clipboard.blacklist")}
          placeholder={t("studio.fullscreen.placeholder")}
          items={c.blacklist}
          onChange={(blacklist) => void save({ clipboard: { blacklist } })}
        />
      </Card>
    </section>
  );
}

/** "alt + shift + n" ile "Alt+Shift+N" aynı kabul edilir. */
export function sameShortcut(a: string, b: string): boolean {
  const norm = (s: string) => s.replace(/\s+/g, "").toLowerCase();
  return norm(a) === norm(b);
}

export function ShortcutField() {
  const { t } = useTranslation();
  const current = useStudio((s) => s.settings?.scratchpad.shortcut);
  const save = useStudio((s) => s.save);
  const [draft, setDraft] = useState<string | null>(null);
  const [invalid, setInvalid] = useState(false);
  if (current === undefined) return null;
  const value = draft ?? current;
  return (
    <form
      className="flex items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        const wanted = value.trim();
        void save({ scratchpad: { shortcut: wanted } }).then((ok) => {
          const saved = useStudio.getState().settings?.scratchpad.shortcut;
          // Rust geçersiz kısayolu varsayılana çevirir; bunu kullanıcıya söyleriz.
          setInvalid(ok && saved !== undefined && !sameShortcut(saved, wanted));
          setDraft(null);
        });
      }}
    >
      <input
        aria-label={t("studio.notes.shortcut")}
        value={value}
        onChange={(e) => {
          setDraft(e.target.value);
          setInvalid(false);
        }}
        className="studio-input w-40 rounded-lg px-2 py-1.5 text-sm"
      />
      <Button type="submit" disabled={draft === null || draft.trim() === ""}>
        {t("studio.notes.apply")}
      </Button>
      {invalid && (
        <span role="alert" className="text-xs text-[#fda4af]">
          {t("studio.notes.invalid")}
        </span>
      )}
    </form>
  );
}

export function NotesSection() {
  const { t } = useTranslation();
  return (
    <section>
      <SectionTitle>{t("studio.nav.notes")}</SectionTitle>
      <Card>
        <Row
          label={t("studio.notes.shortcut")}
          hint={t("studio.notes.shortcutHint")}
        >
          <ShortcutField />
        </Row>
      </Card>
    </section>
  );
}
