/** Pro özelliği kilitliyken panelin yerine gösterilen kart (Karar K10). */
import { Lock } from "lucide-react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import type { Feature } from "../../ipc/bindings/Feature";
import { commands } from "../../ipc/commands";

/** Ada içindeki küçük "Pro'ya Geç" bağlantısı; Ayarlar > Lisans'ı açar. */
export function UpgradeLink({ testId }: { testId?: string }) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      data-testid={testId ?? "upgrade-link"}
      onClick={(e) => {
        e.stopPropagation();
        run(commands.openSettings("license"));
      }}
      className="text-accent shrink-0 font-semibold hover:underline"
    >
      {t("license.upgrade")}
    </button>
  );
}

export function ProLock({ feature }: { feature: Feature }) {
  const { t } = useTranslation();
  return (
    <div
      data-testid={`pro-lock-${feature}`}
      className="flex h-full flex-col items-center justify-center gap-2 text-center"
    >
      <Lock size={18} className="text-muted" aria-hidden />
      <p className="text-xs">
        {t("license.proRequired", {
          feature: t(`license.features.${feature}`),
        })}
      </p>
      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
          run(commands.openSettings("license"));
        }}
        className="bg-accent rounded-full px-3 py-1 text-[11px] font-semibold text-black"
      >
        {t("license.upgrade")}
      </button>
    </div>
  );
}
