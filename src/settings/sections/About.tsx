/** Hakkında: sürüm, güncelleyici (§12.5), tanılama/geri bildirim ve geliştirici ayarları. */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { locale } from "../../i18n";
import type { MockScenario } from "../../ipc/bindings/MockScenario";
import { commands } from "../../ipc/commands";
import { Button, Card, Row, SectionTitle, Select, Toggle } from "../controls";
import { useStudio } from "../store";

const SCENARIOS: MockScenario[] = [
  "calm",
  "busy",
  "meeting",
  "limit_warning",
  "screenshot_demo",
];

export function AboutSection() {
  const { t } = useTranslation();
  const settings = useStudio((s) => s.settings);
  const info = useStudio((s) => s.appInfo);
  const update = useStudio((s) => s.update);
  const save = useStudio((s) => s.save);
  const attempt = useStudio((s) => s.attempt);
  const supportLink = useStudio((s) => s.license?.supportLink ?? false);
  const set = useStudio((s) => s.set);
  const navigate = useStudio((s) => s.navigate);
  const [checking, setChecking] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [bundlePath, setBundlePath] = useState<string | null>(null);
  if (!settings) return null;
  const lang = settings.general.language;
  const last = update?.lastCheckUnixS ?? settings.updates.lastCheckUnixS;

  return (
    <section>
      <SectionTitle>{t("studio.nav.about")}</SectionTitle>
      <p className="mb-4 text-sm text-white/70">
        Cova · {t("studio.about.version", { version: info?.version ?? "?" })}
      </p>

      <h3 className="mb-2 text-sm font-semibold">
        {t("studio.about.updates")}
      </h3>
      <Card>
        {update?.configured === true ? (
          <>
            <Row label={t("studio.about.autoCheck")}>
              <Toggle
                label={t("studio.about.autoCheck")}
                checked={settings.updates.autoCheck}
                onChange={(autoCheck) => void save({ updates: { autoCheck } })}
              />
            </Row>
            <div className="flex items-center justify-between gap-3 px-4 py-3 text-sm">
              <div>
                {update.available ? (
                  <p>
                    {t("studio.about.available", {
                      version: update.available.version,
                    })}
                  </p>
                ) : (
                  last !== null && <p>{t("studio.about.upToDate")}</p>
                )}
                {last !== null && (
                  <p className="text-xs text-white/55">
                    {t("studio.about.lastCheck", {
                      when: new Date(last * 1000).toLocaleString(locale(lang)),
                    })}
                  </p>
                )}
                {update.error !== null && (
                  <p role="alert" className="text-xs text-[#fda4af]">
                    {update.error}
                  </p>
                )}
              </div>
              <div className="flex gap-2">
                <Button
                  disabled={checking}
                  onClick={() => {
                    setChecking(true);
                    void attempt(commands.updateCheck()).then((u) => {
                      if (u) set({ update: u });
                      setChecking(false);
                    });
                  }}
                >
                  {checking
                    ? t("studio.about.checking")
                    : t("studio.about.check")}
                </Button>
                {update.available && (
                  <Button
                    primary
                    onClick={() => void attempt(commands.updateInstall())}
                  >
                    {t("studio.about.install")}
                  </Button>
                )}
              </div>
            </div>
          </>
        ) : (
          <p className="px-4 py-3 text-sm text-white/60">
            {t("studio.about.notConfigured")}
          </p>
        )}
      </Card>

      <h3 className="mt-6 mb-2 text-sm font-semibold">
        {t("studio.about.diagnostics")}
      </h3>
      <Card>
        <div className="flex items-center justify-between gap-3 px-4 py-3 text-sm">
          <div>
            <p className="text-xs text-white/55">
              {t("studio.about.exportHint")}
            </p>
            {bundlePath !== null && (
              <p role="status" className="mt-1 text-xs break-all">
                {t("studio.about.exported", { path: bundlePath })}
              </p>
            )}
          </div>
          <Button
            disabled={exporting}
            onClick={() => {
              setExporting(true);
              void attempt(commands.diagExportBundle()).then((path) => {
                if (path !== undefined) setBundlePath(path);
                setExporting(false);
              });
            }}
          >
            {exporting
              ? t("studio.about.exporting")
              : t("studio.about.exportBundle")}
          </Button>
        </div>
        <div className="flex items-center justify-between gap-3 px-4 py-3 text-sm">
          <p data-testid="feedback-hint" className="text-xs text-white/55">
            {supportLink
              ? t("studio.about.feedbackHint")
              : t("studio.about.feedbackMissing")}
          </p>
          <Button
            disabled={!supportLink}
            onClick={() => void attempt(commands.diagOpenFeedback())}
          >
            {t("studio.about.feedback")}
          </Button>
        </div>
      </Card>

      <h3 className="mt-6 mb-2 text-sm font-semibold">
        {t("studio.about.developer")}
      </h3>
      <Card>
        {info?.demoData === true && (
          <Row
            label={t("studio.about.scenario")}
            hint={t("studio.about.demoData")}
          >
            <Select<MockScenario>
              label={t("studio.about.scenario")}
              value={settings.developer.mockScenario}
              options={SCENARIOS.map((s) => ({
                value: s,
                label: t(`scenario.${s}`),
              }))}
              onChange={(mockScenario) =>
                void attempt(commands.setScenario(mockScenario)).then((s) => {
                  if (s) set({ settings: s });
                })
              }
            />
          </Row>
        )}
        <div className="px-4 py-3">
          <Button
            onClick={() => {
              navigate("onboarding");
            }}
          >
            {t("studio.about.onboarding")}
          </Button>
        </div>
      </Card>
    </section>
  );
}
