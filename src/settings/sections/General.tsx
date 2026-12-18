/**
 * Genel: dil, otomatik başlatma, monitör, kenar ve yatay konum, hareket;
 * Adım 2/3: ayarları JSON olarak yedekleme ve geri yükleme.
 */
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { DockEdge } from "../../ipc/bindings/DockEdge";
import type { Feature } from "../../ipc/bindings/Feature";
import type { Language } from "../../ipc/bindings/Language";
import type { MonitorPref } from "../../ipc/bindings/MonitorPref";
import { commands, type MonitorInfo } from "../../ipc/commands";
import {
  Button,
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
            onChange={(v) =>
              void save({ general: { monitor: parseMonitor(v) } })
            }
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
              onCommit={(topMarginPx) =>
                void save({ general: { topMarginPx } })
              }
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
      <BackupCard />
    </section>
  );
}

/** Yedek dosyası bu boyuttan büyükse okunmaz (Rust tarafı da 1 MiB'ta keser). */
const MAX_BACKUP_BYTES = 1024 * 1024;

type ImportOutcome =
  | { ok: true; locked: Feature[] }
  | { ok: false; reason: "too_large" };

/**
 * Ayarları dışa / içe aktarma. Dışa aktarılan dosyada lisans ve tarayıcı
 * eşleşmesi yoktur; API anahtarları zaten ayarlarda değil, işletim sisteminin
 * anahtarlığındadır. İçe aktarma şemayı Rust'ta doğrular ve eski sürümleri göç
 * ettirir; Free'de açılamayan Pro seçenekleri Free değerinde kalır.
 */
export function BackupCard() {
  const { t } = useTranslation();
  const attempt = useStudio((s) => s.attempt);
  const set = useStudio((s) => s.set);
  const fileRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  const [imported, setImported] = useState<ImportOutcome | null>(null);

  const onFile = async (file: File) => {
    setImported(null);
    setExported(null);
    if (file.size > MAX_BACKUP_BYTES) {
      setImported({ ok: false, reason: "too_large" });
      return;
    }
    setBusy(true);
    const text = await file.text();
    const r = await attempt(commands.settingsImport(text));
    if (r !== undefined) {
      set({ settings: r.settings });
      setImported({ ok: true, locked: r.lockedFeatures });
    }
    setBusy(false);
  };

  return (
    <>
      <h3 className="mt-6 mb-2 text-sm font-semibold">
        {t("studio.general.backup.title")}
      </h3>
      <Card>
        <div className="flex items-center justify-between gap-3 px-4 py-3 text-sm">
          <div className="min-w-0">
            <p className="text-xs text-white/55">
              {t("studio.general.backup.hint")}
            </p>
            {exported !== null && (
              <p
                role="status"
                data-testid="backup-exported"
                className="mt-1 text-xs break-all"
              >
                {t("studio.general.backup.exported", { path: exported })}
              </p>
            )}
            {imported !== null && (
              <p
                role="status"
                data-testid="backup-imported"
                className={`mt-1 text-xs ${imported.ok ? "" : "text-[#fda4af]"}`}
              >
                {!imported.ok
                  ? t("studio.general.backup.tooLarge")
                  : imported.locked.length === 0
                    ? t("studio.general.backup.imported")
                    : t("studio.general.backup.importedLocked", {
                        features: imported.locked
                          .map((f) => t(`license.features.${f}`))
                          .join(", "),
                      })}
              </p>
            )}
          </div>
          <div className="flex shrink-0 gap-2">
            <Button
              disabled={busy}
              onClick={() => {
                setImported(null);
                setBusy(true);
                void attempt(commands.settingsExport()).then((path) => {
                  if (path !== undefined) setExported(path);
                  setBusy(false);
                });
              }}
            >
              {t("studio.general.backup.export")}
            </Button>
            <Button
              disabled={busy}
              onClick={() => {
                fileRef.current?.click();
              }}
            >
              {t("studio.general.backup.import")}
            </Button>
            <input
              ref={fileRef}
              type="file"
              accept=".json,application/json"
              data-testid="backup-file"
              aria-label={t("studio.general.backup.import")}
              className="hidden"
              onChange={(e) => {
                const file = e.currentTarget.files?.[0];
                e.currentTarget.value = "";
                if (file) void onFile(file);
              }}
            />
          </div>
        </div>
      </Card>
    </>
  );
}
