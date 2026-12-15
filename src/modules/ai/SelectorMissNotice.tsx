/**
 * Tarayıcı uzantısı claude.ai kullanım sayfasını okuyamadığında (seçiciler
 * eşleşmedi) gösterilen uyarı. Uzantının sessiz kalmasını önler: kullanıcı
 * `selectors.json` güncellemesi gerektiğini burada görür. Uyarı, kullanım
 * sayfasından iyi bir okuma gelince Rust tarafında temizlenir.
 */
import { useTranslation } from "react-i18next";
import { useDataStore } from "../../stores/data";

export function SelectorMissNotice({ compact = false }: { compact?: boolean }) {
  const { t } = useTranslation();
  const miss = useDataStore((s) => s.bridge?.selectorMiss ?? null);
  if (!miss) return null;
  const version = miss.selectorsVersion ?? "?";
  const detail = t("selectorMiss.detail", {
    progress: miss.progressFound,
    percent: miss.percentTextFound
      ? t("selectorMiss.percentYes")
      : t("selectorMiss.percentNo"),
  });
  return (
    <p
      role="status"
      data-testid="selector-miss"
      title={compact ? detail : undefined}
      className={`text-[11px] text-[#f5a524] ${compact ? "truncate" : ""}`}
    >
      {t("selectorMiss.title", { version })}
      {compact ? "" : ` ${detail}`}
    </p>
  );
}
