import type { CompactLayout } from "../../ipc/bindings/CompactLayout";
import { useIslandStore } from "../../stores/island";
import { CovaLogo } from "../ui/CovaLogo";
import { ActivityChip } from "./ActivityChip";
import { PrivacyDots } from "./PrivacyDots";

/** Compact: en fazla iki bilgi (sol ve sağ yuva), ortada gizlilik noktaları. */
export function CompactView({ layout }: { layout: CompactLayout }) {
  return (
    <div className="flex h-full w-full items-center justify-between gap-3 px-3">
      <div className="flex min-w-0 items-center">
        {layout.leading && (
          <ActivityChip activity={layout.leading} side="leading" />
        )}
      </div>
      <PrivacyDots dot={layout.privacy} />
      <div className="flex min-w-0 items-center justify-end">
        {layout.trailing && (
          <ActivityChip activity={layout.trailing} side="trailing" />
        )}
      </div>
    </div>
  );
}

/**
 * Boşta: minik mağaranın ağzından bakan iki göz. Mikrofon/kamera açıksa noktalar
 * sağda görünür.
 */
export function IdleView({ layout }: { layout: CompactLayout }) {
  const bottom = useIslandStore((s) => s.placement.edge) === "bottom";
  return (
    <div
      className={`relative flex h-full w-full justify-center px-3 ${
        bottom ? "items-end pb-0.5" : "items-start pt-0.5"
      }`}
    >
      <CovaLogo variant="eyes" size={12} />
      <div className="absolute inset-y-0 right-3 flex items-center">
        <PrivacyDots dot={layout.privacy} />
      </div>
    </div>
  );
}
