import { useTranslation } from "react-i18next";
import type { PrivacyDot } from "../../ipc/bindings/PrivacyDot";
import { useDataStore } from "../../stores/data";

/** Mikrofon (turuncu) ve kamera (yeşil) kullanım noktaları; her modda görünür. */
export function PrivacyDots({ dot }: { dot: PrivacyDot }) {
  const { t } = useTranslation();
  const privacy = useDataStore((s) => s.privacy);
  if (!dot.mic && !dot.camera) return null;
  return (
    <div className="flex items-center gap-1">
      {dot.camera && (
        <span
          role="status"
          title={t("privacy.camera", { apps: privacy.cameraInUse.join(", ") })}
          aria-label={t("privacy.camera", {
            apps: privacy.cameraInUse.join(", "),
          })}
          className="block h-1.5 w-1.5 rounded-full bg-[#22c55e]"
        />
      )}
      {dot.mic && (
        <span
          role="status"
          title={t("privacy.mic", { apps: privacy.micInUse.join(", ") })}
          aria-label={t("privacy.mic", { apps: privacy.micInUse.join(", ") })}
          className="block h-1.5 w-1.5 rounded-full bg-[#f97316]"
        />
      )}
    </div>
  );
}
