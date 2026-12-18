import type { CompactLayout } from "../../ipc/bindings/CompactLayout";
import { useIslandStore } from "../../stores/island";
import { ActivityChip } from "./ActivityChip";
import { CreatureEyes } from "./Creature";

/**
 * Compact (ultra kompakt): ortada yaratığın gözleri, iki yanda en fazla birer kısa
 * bilgi (hakemin seçtiği aktiviteler). Gizlilik noktaları gözlerin yanındadır.
 */
export function CompactView({ layout }: { layout: CompactLayout }) {
  const edge = useIslandStore((s) => s.placement.edge);
  return (
    <div
      className={`grid h-full w-full grid-cols-[1fr_auto_1fr] gap-1.5 px-3 ${
        edge === "bottom" ? "items-end pb-0.5" : "items-start pt-0.5"
      }`}
    >
      {/* Dar kubbede bilgiler gözlere yaslanır; kenardaki kavisle kesilmez. */}
      <div className="flex min-w-0 items-center justify-end self-center">
        {layout.leading && (
          <ActivityChip activity={layout.leading} side="leading" />
        )}
      </div>
      <CreatureEyes edge={edge} privacy={layout.privacy} />
      <div className="flex min-w-0 items-center justify-start self-center">
        {layout.trailing && (
          <ActivityChip activity={layout.trailing} side="trailing" />
        )}
      </div>
    </div>
  );
}

/**
 * Boşta: görev çubuğu çizgisinden bakan iki göz. Mikrofon açıkken gözün yanında
 * minik kırmızı nokta.
 */
export function IdleView({ layout }: { layout: CompactLayout }) {
  const edge = useIslandStore((s) => s.placement.edge);
  return (
    <div
      className={`flex h-full w-full justify-center ${
        edge === "bottom" ? "items-end" : "items-start"
      }`}
    >
      <CreatureEyes edge={edge} privacy={layout.privacy} />
    </div>
  );
}
