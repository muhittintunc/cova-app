/** Genel: dil, otomatik başlatma, monitör, kenar ve yatay konum, hareket. */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { DockEdge } from "../../ipc/bindings/DockEdge";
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

/** Sol / orta / sağ ön ayarları; aradaki değerler "özel" görünür. */
const POSITIONS = [
  { value: "0", offset: 0, key: "posLeft" },
  { value: "0.5", offset: 0.5, key: "posCenter" },
  { value: "1", offset: 1, key: "posRight" },
] as const;

export function positionValue(offset: number): string {
  const hit = POSITIONS.find((p) => Math.abs(p.offset - offset) < 0.005);
  return hit ? hit.value : "custom";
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
        <Row label={t("studio.general.dockEdge")}>
          <Select<DockEdge>
            label={t("studio.general.dockEdge")}
            value={g.dockEdge}
            options={[
              { value: "bottom", label: t("studio.general.dockBottom") },
              { value: "top", label: t("studio.general.dockTop") },
            ]}
            onChange={(dockEdge) => void save({ general: { dockEdge } })}
          />
        </Row>
        <Row
          label={t("studio.general.position")}
          hint={t("studio.general.positionHint")}
        >
          <Select
            label={t("studio.general.position")}
            value={positionValue(g.horizontalOffset)}
            options={[
              ...POSITIONS.map((p) => ({
                value: p.value,
                label: t(`studio.general.${p.key}`),
              })),
              ...(positionValue(g.horizontalOffset) === "custom"
                ? [
                    {
                      value: "custom",
                      label: t("studio.general.posCustom", {
                        pct: Math.round(g.horizontalOffset * 100),
                      }),
                    },
                  ]
                : []),
            ]}
            onChange={(v) => {
              const p = POSITIONS.find((x) => x.value === v);
              if (p) void save({ general: { horizontalOffset: p.offset } });
            }}
          />
        </Row>
        {g.dockEdge === "top" && (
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
        )}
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
