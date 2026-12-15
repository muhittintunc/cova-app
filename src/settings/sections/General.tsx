/** Genel: dil, otomatik başlatma, monitör, konum, hareket. */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Language } from "../../ipc/bindings/Language";
import type { MonitorPref } from "../../ipc/bindings/MonitorPref";
import { commands, type MonitorInfo } from "../../ipc/commands";
import {
  Card,
  Row,
  SectionTitle,
  Select,
  Slider,
  Toggle,
  useFeature,
} from "../controls";
import { useStudio } from "../store";

function monitorValue(m: MonitorPref): string {
  return m.type === "specific" ? `specific:${m.name}` : m.type;
}

function parseMonitor(v: string): MonitorPref {
  if (v.startsWith("specific:")) {
    return { type: "specific", name: v.slice("specific:".length) };
  }
  return v === "under_cursor" ? { type: "under_cursor" } : { type: "primary" };
}

export function GeneralSection() {
  const { t } = useTranslation();
  const g = useStudio((s) => s.settings?.general);
  const save = useStudio((s) => s.save);
  const attempt = useStudio((s) => s.attempt);
  const canPick = useFeature("multi_monitor_pick");
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [osAutostart, setOsAutostart] = useState<boolean | null>(null);

  useEffect(() => {
    let alive = true;
    commands
      .monitors()
      .then((m) => {
        if (alive) setMonitors(m);
      })
      .catch(() => undefined);
    commands
      .autostartState()
      .then((v) => {
        if (alive) setOsAutostart(v);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);

  if (!g) return null;

  const monitorOptions = [
    { value: "primary", label: t("studio.general.monitorPrimary") },
    {
      value: "under_cursor",
      label: t("studio.general.monitorCursor"),
      disabled: !canPick,
    },
    ...monitors.map((m) => ({
      value: `specific:${m.name}`,
      label: `${m.name} (${String(m.width)}×${String(m.height)}${
        m.primary ? `, ${t("studio.general.monitorPrimaryTag")}` : ""
      })`,
      disabled: !canPick,
    })),
  ];

  return (
    <section>
      <SectionTitle>{t("studio.nav.general")}</SectionTitle>
      <Card>
        <Row label={t("studio.general.language")}>
          <Select<Language>
            label={t("studio.general.language")}
            value={g.language}
            options={[
              { value: "tr", label: t("language.tr") },
              { value: "en", label: t("language.en") },
            ]}
            onChange={(language) => void save({ general: { language } })}
          />
        </Row>
        <Row
          label={t("studio.general.autostart")}
          hint={
            osAutostart !== null && osAutostart !== g.autostart
              ? t("studio.general.autostartMismatch")
              : undefined
          }
        >
          <Toggle
            label={t("studio.general.autostart")}
            checked={g.autostart}
            onChange={(on) => {
              void attempt(commands.setAutostart(on)).then((v) => {
                if (v !== undefined) setOsAutostart(v);
              });
            }}
          />
        </Row>
        <Row label={t("studio.general.monitor")} pro={!canPick}>
          <Select
            label={t("studio.general.monitor")}
            value={monitorValue(g.monitor)}
            options={monitorOptions}
            onChange={(v) => void save({ general: { monitor: parseMonitor(v) } })}
          />
        </Row>
        <Row label={t("studio.general.topMargin")}>
          <Slider
            label={t("studio.general.topMargin")}
            value={g.topMarginPx}
            min={0}
            max={40}
            step={1}
            format={(v) => `${String(v)} px`}
            onCommit={(topMarginPx) => void save({ general: { topMarginPx } })}
          />
        </Row>
        <Row label={t("studio.general.widthScale")}>
          <Slider
            label={t("studio.general.widthScale")}
            value={g.widthScale}
            min={0.8}
            max={1.4}
            step={0.05}
            format={(v) => `${String(Math.round(v * 100))}%`}
            onCommit={(widthScale) => void save({ general: { widthScale } })}
          />
        </Row>
        <Row label={t("studio.general.autoHide")}>
          <Toggle
            label={t("studio.general.autoHide")}
            checked={g.autoHide}
            onChange={(autoHide) => void save({ general: { autoHide } })}
          />
        </Row>
        <Row label={t("studio.general.reducedMotion")}>
          <Toggle
            label={t("studio.general.reducedMotion")}
            checked={g.reducedMotion}
            onChange={(reducedMotion) =>
              void save({ general: { reducedMotion } })
            }
          />
        </Row>
      </Card>
    </section>
  );
}
