/**
 * İlk açılış sihirbazı (§10): dil → tema → modüller → kısayollar → köprü → bitti.
 * Her seçim anında kaydedilir; "Atla" ve son adım sihirbazı bitirir, bir daha
 * gösterilmez (`onboarding.completed`). Ayarlar > Hakkında'dan yeniden açılabilir.
 */
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Language } from "../ipc/bindings/Language";
import { commands } from "../ipc/commands";
import { Button, Card, Row, Select, Toggle } from "./controls";
import { toggleDevUnlock } from "./sections/License";
import { ModuleList } from "./sections/Modules";
import { ShortcutField } from "./sections/Productivity";
import { ThemePicker } from "./sections/Appearance";
import { useStudio } from "./store";
import { CovaLogo } from "../components/ui/CovaLogo";

export const STEPS = [
  "welcome",
  "language",
  "theme",
  "modules",
  "shortcuts",
  "bridge",
  "done",
] as const;
export type Step = (typeof STEPS)[number];

function LanguageStep() {
  const { t } = useTranslation();
  const lang = useStudio((s) => s.settings?.general.language);
  const save = useStudio((s) => s.save);
  if (!lang) return null;
  return (
    <Card>
      <Row label={t("studio.general.language")}>
        <Select<Language>
          label={t("studio.general.language")}
          value={lang}
          options={[
            { value: "tr", label: t("language.tr") },
            { value: "en", label: t("language.en") },
          ]}
          onChange={(language) => void save({ general: { language } })}
        />
      </Row>
    </Card>
  );
}

function ModulesStep() {
  const { t } = useTranslation();
  const lic = useStudio((s) => s.license);
  const devUnlock = useStudio((s) => s.settings?.license.devUnlock ?? false);
  return (
    <div className="space-y-3">
      <p className="text-sm text-white/70">{t("onboarding.modules.text")}</p>
      {lic?.devUnlockAvailable === true && (
        <Card>
          <Row label={t("onboarding.modules.devUnlock")}>
            <Toggle
              label={t("onboarding.modules.devUnlock")}
              checked={devUnlock}
              onChange={(on) =>
                void toggleDevUnlock(on, t("license.devUnlockConfirm"))
              }
            />
          </Row>
        </Card>
      )}
      <ModuleList reorder={false} />
    </div>
  );
}

function StepBody({ step }: { step: Step }) {
  const { t } = useTranslation();
  switch (step) {
    case "welcome":
      return <p className="text-sm text-white/70">{t("onboarding.welcome.text")}</p>;
    case "language":
      return <LanguageStep />;
    case "theme":
      return <ThemePicker />;
    case "modules":
      return <ModulesStep />;
    case "shortcuts":
      return (
        <div className="space-y-3">
          <p className="text-sm text-white/70">
            {t("onboarding.shortcuts.text")}
          </p>
          <ShortcutField />
        </div>
      );
    case "bridge":
      return <p className="text-sm text-white/70">{t("onboarding.bridge.text")}</p>;
    case "done":
      return <p className="text-sm text-white/70">{t("onboarding.done.text")}</p>;
  }
}

export function Onboarding() {
  const { t } = useTranslation();
  const [i, setI] = useState(0);
  const attempt = useStudio((s) => s.attempt);
  const step = STEPS[i] ?? "done";
  const last = i === STEPS.length - 1;
  const finish = () => void attempt(commands.onboardingFinish());

  return (
    <div
      data-testid="onboarding"
      className="mx-auto flex h-full max-w-xl flex-col px-8 py-10"
    >
      <div className="flex items-center gap-3">
        <CovaLogo size={step === "welcome" ? 56 : 28} title="Cova" />
        <p className="text-xs text-white/50">
          {t("onboarding.step", { n: i + 1, total: STEPS.length })}
        </p>
      </div>
      <h1 className="mt-1 mb-6 text-2xl font-semibold">
        {t(`onboarding.${step}.title`)}
      </h1>
      <div className="flex-1 overflow-y-auto">
        <StepBody step={step} />
      </div>
      <div className="mt-6 flex items-center justify-between">
        <div>
          {!last && (
            <Button onClick={finish}>{t("onboarding.skip")}</Button>
          )}
        </div>
        <div className="flex gap-2">
          {i > 0 && (
            <Button
              onClick={() => {
                setI(i - 1);
              }}
            >
              {t("onboarding.back")}
            </Button>
          )}
          {last ? (
            <Button primary onClick={finish}>
              {t("onboarding.finish")}
            </Button>
          ) : (
            <Button
              primary
              onClick={() => {
                setI(i + 1);
              }}
            >
              {t("onboarding.next")}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
