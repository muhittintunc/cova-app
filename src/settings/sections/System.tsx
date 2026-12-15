/** Sistem uyarıları ve tam ekran politikası (§7.7, §8.D). */
import { useTranslation } from "react-i18next";
import type { BorderlessMode } from "../../ipc/bindings/BorderlessMode";
import type { HudMode } from "../../ipc/bindings/HudMode";
import { Card, ExeList, Row, SectionTitle, Select, Slider } from "../controls";
import { useStudio } from "../store";

export function SystemSection() {
  const { t } = useTranslation();
  const sys = useStudio((s) => s.settings?.system);
  const save = useStudio((s) => s.save);
  if (!sys) return null;
  const modes: HudMode[] = ["cova_only", "always", "off"];
  return (
    <section>
      <SectionTitle>{t("studio.nav.system")}</SectionTitle>
      <Card>
        <Row label={t("studio.system.batteryWarn")}>
          <Slider
            label={t("studio.system.batteryWarn")}
            value={sys.batteryWarnPct}
            min={5}
            max={50}
            step={1}
            format={(v) => `%${String(v)}`}
            onCommit={(batteryWarnPct) =>
              void save({ system: { batteryWarnPct } })
            }
          />
        </Row>
        <Row label={t("studio.system.cpuWarn")}>
          <Slider
            label={t("studio.system.cpuWarn")}
            value={sys.cpuWarnPct}
            min={50}
            max={100}
            step={1}
            format={(v) => `%${String(v)}`}
            onCommit={(cpuWarnPct) => void save({ system: { cpuWarnPct } })}
          />
        </Row>
        <Row label={t("studio.system.hudMode")}>
          <Select<HudMode>
            label={t("studio.system.hudMode")}
            value={sys.hudMode}
            options={modes.map((m) => ({ value: m, label: t(`hudMode.${m}`) }))}
            onChange={(hudMode) => void save({ system: { hudMode } })}
          />
        </Row>
      </Card>
    </section>
  );
}

export function FullscreenSection() {
  const { t } = useTranslation();
  const fs = useStudio((s) => s.settings?.fullscreen);
  const save = useStudio((s) => s.save);
  if (!fs) return null;
  const modes: BorderlessMode[] = ["hide", "click_through"];
  return (
    <section>
      <SectionTitle>{t("studio.nav.fullscreen")}</SectionTitle>
      <Card>
        <Row label={t("studio.fullscreen.borderless")}>
          <Select<BorderlessMode>
            label={t("studio.fullscreen.borderless")}
            value={fs.borderlessMode}
            options={modes.map((m) => ({
              value: m,
              label: t(`studio.fullscreen.${m}`),
            }))}
            onChange={(borderlessMode) =>
              void save({ fullscreen: { borderlessMode } })
            }
          />
        </Row>
        <ExeList
          label={t("studio.fullscreen.blacklist")}
          placeholder={t("studio.fullscreen.placeholder")}
          items={fs.blacklist}
          onChange={(blacklist) => void save({ fullscreen: { blacklist } })}
        />
      </Card>
    </section>
  );
}
