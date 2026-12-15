import type { CompactLayout } from "../../ipc/bindings/CompactLayout";
import { ActivityChip } from "./ActivityChip";
import { PrivacyDots } from "./PrivacyDots";

/** Compact: sol ve sağ yuva, ortada gizlilik noktaları. */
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

/** Idle: boş kapsül; yalnızca gizlilik noktaları görünebilir. */
export function IdleView({ layout }: { layout: CompactLayout }) {
  return (
    <div className="flex h-full w-full items-center justify-end px-3">
      <PrivacyDots dot={layout.privacy} />
    </div>
  );
}
