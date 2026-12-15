/** Pro özelliği kilitliyken panelin yerine gösterilen kart (Karar K10). */
import { Lock } from "lucide-react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import type { Feature } from "../../ipc/bindings/Feature";
import { commands } from "../../ipc/commands";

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
        className="bg-faint rounded-full px-3 py-1 text-[11px] font-medium"
      >
        {t("studio.goLicense")}
      </button>
    </div>
  );
}
