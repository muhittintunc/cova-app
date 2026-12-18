/** Görünüm: tema seçimi. Free sürümde iki tema açıktır (Karar K10). */
import { Check } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { ThemeId } from "../../ipc/bindings/ThemeId";
import { THEMES } from "../../theme/themes";
import { ProBadge, SectionTitle, UpgradeButton, useFeature } from "../controls";
import { useStudio } from "../store";

export const FREE_THEMES: readonly ThemeId[] = ["obsidian_dark", "pure_oled"];

const SWATCH: Record<ThemeId, string> = {
  obsidian_dark: "linear-gradient(135deg,#0c0c10,#23232c)",
  frosted_glass: "linear-gradient(135deg,#3a3e4e,#181a22)",
  pure_oled: "#000",
  dynamic_album_tint: "linear-gradient(135deg,#6d5dfc,#2dd4bf)",
};

export function ThemePicker() {
  const { t } = useTranslation();
  const current = useStudio((s) => s.settings?.appearance.theme);
  const save = useStudio((s) => s.save);
  const all = useFeature("extra_themes");
  return (
    <div
      role="radiogroup"
      aria-label={t("studio.appearance.theme")}
      className="grid grid-cols-2 gap-3"
    >
      {THEMES.map((id) => {
        const locked = !all && !FREE_THEMES.includes(id);
        const selected = current === id;
        return (
          <button
            key={id}
            type="button"
            role="radio"
            aria-checked={selected}
            disabled={locked}
            onClick={() => void save({ appearance: { theme: id } })}
            className={`studio-card flex items-center gap-3 rounded-xl p-3 text-left text-sm disabled:opacity-50 ${
              selected ? "outline-2 outline-[var(--accent)]" : ""
            }`}
          >
            <span
              aria-hidden
              className="h-9 w-14 shrink-0 rounded-lg border border-white/10"
              style={{ background: SWATCH[id] }}
            />
            <span className="flex-1">
              {t(`theme.${id}`)}
              {locked && <ProBadge />}
            </span>
            {selected && <Check size={16} aria-hidden />}
          </button>
        );
      })}
    </div>
  );
}

/** Kilitli tema varsa seçicinin altında tek bir "Pro'ya Geç" satırı. */
function ThemeUpgrade() {
  const { t } = useTranslation();
  const all = useFeature("extra_themes");
  if (all) return null;
  return (
    <div className="mt-3 flex items-center justify-between gap-3 text-xs text-white/60">
      <span>{t("studio.appearance.themesLocked")}</span>
      <UpgradeButton testId="upgrade-themes" />
    </div>
  );
}

export function AppearanceSection() {
  const { t } = useTranslation();
  return (
    <section>
      <SectionTitle>{t("studio.nav.appearance")}</SectionTitle>
      <p className="mb-3 text-xs text-white/55">
        {t("studio.appearance.themeHint")}
      </p>
      <ThemePicker />
      <ThemeUpgrade />
    </section>
  );
}
