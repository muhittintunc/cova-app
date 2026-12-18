/** Modüller: aç/kapat ve kompakt görünüm önceliği. */
import { ArrowDown, ArrowUp } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Feature } from "../../ipc/bindings/Feature";
import type { ModuleConfig } from "../../ipc/bindings/ModuleConfig";
import type { ModuleId } from "../../ipc/bindings/ModuleId";
import { Card, Row, SectionTitle, Toggle, UpgradeButton } from "../controls";
import { useStudio } from "../store";

/** Pro gerektiren modüller (Karar K10). */
export const MODULE_FEATURE: Partial<Record<ModuleId, Feature>> = {
  shelf: "drop_shelf",
  clipboard: "clipboard_history",
};

export function sortedModules(mods: ModuleConfig[]): ModuleConfig[] {
  return [...mods].sort((a, b) => a.priority - b.priority);
}

/** `index` sıradaki modülü `dir` yönünde bir adım taşır ve öncelikleri yeniden yazar. */
export function moveModule(
  mods: ModuleConfig[],
  index: number,
  dir: -1 | 1,
): ModuleConfig[] {
  const list = sortedModules(mods);
  const j = index + dir;
  if (j < 0 || j >= list.length) return list;
  const a = list[index];
  const b = list[j];
  if (!a || !b) return list;
  list[index] = b;
  list[j] = a;
  return list.map((m, i) => ({ ...m, priority: i }));
}

export function ModuleList({ reorder = true }: { reorder?: boolean }) {
  const { t } = useTranslation();
  const mods = useStudio((s) => s.settings?.modules);
  const features = useStudio((s) => s.license?.entitlements.features);
  const save = useStudio((s) => s.save);
  if (!mods) return null;
  const list = sortedModules(mods);
  return (
    <Card>
      {list.map((m, i) => {
        const feature = MODULE_FEATURE[m.id];
        const locked =
          feature !== undefined && !(features ?? []).includes(feature);
        const name = t(`studio.modules.names.${m.id}`);
        return (
          <Row key={m.id} label={name} pro={locked}>
            {locked && <UpgradeButton testId={`upgrade-module-${m.id}`} />}
            {reorder && (
              <>
                <button
                  type="button"
                  aria-label={`${t("studio.moveUp")}: ${name}`}
                  disabled={i === 0}
                  onClick={() => void save({ modules: moveModule(list, i, -1) })}
                  className="rounded-md p-1 hover:bg-white/10 disabled:opacity-30"
                >
                  <ArrowUp size={14} />
                </button>
                <button
                  type="button"
                  aria-label={`${t("studio.moveDown")}: ${name}`}
                  disabled={i === list.length - 1}
                  onClick={() => void save({ modules: moveModule(list, i, 1) })}
                  className="rounded-md p-1 hover:bg-white/10 disabled:opacity-30"
                >
                  <ArrowDown size={14} />
                </button>
              </>
            )}
            <Toggle
              label={name}
              checked={m.enabled && !locked}
              disabled={locked}
              onChange={(enabled) =>
                void save({
                  modules: list.map((x) =>
                    x.id === m.id ? { ...x, enabled } : x,
                  ),
                })
              }
            />
          </Row>
        );
      })}
    </Card>
  );
}

export function ModulesSection() {
  const { t } = useTranslation();
  return (
    <section>
      <SectionTitle>{t("studio.nav.modules")}</SectionTitle>
      <p className="mb-3 text-xs text-white/55">{t("studio.modules.hint")}</p>
      <ModuleList />
    </section>
  );
}
