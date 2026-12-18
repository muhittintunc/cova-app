import { EyeOff, Pin, Timer } from "lucide-react";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { commands } from "../../ipc/commands";
import { describeError, lockedFeature } from "../../lib/errors";
import { AiPanel } from "../../modules/ai/AiPanel";
import { AppsPanel } from "../../modules/apps/AppsPanel";
import { AssistantPanel } from "../../modules/assistant/AssistantPanel";
import { ClipboardPanel } from "../../modules/clipboard/ClipboardPanel";
import { MediaPanel } from "../../modules/media/MediaPanel";
import { ScratchpadPanel } from "../../modules/notes/ScratchpadPanel";
import { ShelfPanel } from "../../modules/shelf/ShelfPanel";
import { SystemPanel } from "../../modules/system/SystemPanel";
import { useDataStore } from "../../stores/data";
import { useIslandStore } from "../../stores/island";
import { type ExpandedTab, useProductivityStore } from "../../stores/productivity";
import { IconButton } from "../ui/IconButton";
import { Tabs } from "../ui/Tabs";
import { PrivacyDots } from "./PrivacyDots";

/**
 * Kapsül yalnızca hızlı bakış ve anlık işler içindir (§26). Odak/Pomodoro kendi
 * penceresindedir (Odak Stüdyosu); buradan tek tıkla açılır.
 */
const TAB_ORDER: readonly ExpandedTab[] = [
  "assistant",
  "apps",
  "media",
  "ai",
  "shelf",
  "clipboard",
  "notes",
  "system",
];

export function ExpandedView() {
  const { t } = useTranslation();
  const tab = useProductivityStore((s) => s.tab);
  const setTab = useProductivityStore((s) => s.setTab);
  const dragActive = useIslandStore((s) => s.machine.dragActive);
  const layout = useIslandStore((s) => s.layout);
  const pinned = useIslandStore((s) => s.machine.pinned);
  const send = useIslandStore((s) => s.send);
  const demo = useDataStore((s) => s.demoData);
  const scenario = useDataStore((s) => s.scenario);
  const error = useDataStore((s) => s.error);
  // Alt kenarda sekmeler tabanda kalır; ada yukarı doğru açılır (§25).
  const bottom = useIslandStore((s) => s.placement.edge) === "bottom";

  // Üst kenarda sürükleme bekletilince ada rafı gösterir (§7.2, 180 ms eşiği Rust'ta).
  useEffect(() => {
    if (dragActive) setTab("shelf");
  }, [dragActive, setTab]);

  const tabs: readonly { id: ExpandedTab; label: string }[] = TAB_ORDER.map(
    (id) => ({ id, label: t(`tabs.${id}`) }),
  );

  return (
    <div
      data-testid="expanded-view"
      data-edge={bottom ? "bottom" : "top"}
      className={`flex h-full w-full px-5 ${
        bottom ? "flex-col-reverse pt-4 pb-2.5" : "flex-col pt-3 pb-3"
      }`}
    >
      <div data-testid="expanded-tabs" className="flex items-center gap-2">
        <Tabs dense value={tab} options={tabs} onChange={setTab} />
        <PrivacyDots dot={layout.privacy} />
        <div className="ml-auto flex items-center gap-1">
          <IconButton
            size="sm"
            label={t("island.openFocus")}
            onClick={() => {
              run(commands.openFocus());
            }}
          >
            <Timer size={14} />
          </IconButton>
          <IconButton
            size="sm"
            active={pinned}
            label={t("island.pinned")}
            onClick={() => send("click")}
          >
            <Pin size={14} />
          </IconButton>
          <IconButton
            size="sm"
            label={t("island.hide")}
            onClick={() => {
              send("dismiss");
              run(commands.hideIsland());
            }}
          >
            <EyeOff size={14} />
          </IconButton>
        </div>
      </div>

      <div className={`min-h-0 flex-1 ${bottom ? "mb-2.5" : "mt-3"}`}>
        {tab === "assistant" && <AssistantPanel />}
        {tab === "apps" && <AppsPanel />}
        {tab === "media" && <MediaPanel />}
        {tab === "ai" && <AiPanel />}
        {tab === "system" && <SystemPanel />}
        {tab === "shelf" && <ShelfPanel />}
        {tab === "clipboard" && <ClipboardPanel />}
        {tab === "notes" && <ScratchpadPanel />}
      </div>

      <div className="text-muted flex items-center gap-2 text-[10px]">
        {demo && (
          <span className="bg-faint rounded-full px-2 py-0.5">
            {t("island.demo")} ·{" "}
            {t("island.scenario", { name: t(`scenario.${scenario}`) })}
          </span>
        )}
        {error !== null && (
          <span role="alert" className="truncate text-[#f43f5e]">
            {lockedFeature(error)
              ? describeError(error, t)
              : t("errors.command", { message: error })}
          </span>
        )}
      </div>
    </div>
  );
}
