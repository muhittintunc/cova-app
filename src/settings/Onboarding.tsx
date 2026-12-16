/**
 * İlk açılış sihirbazı (§10): dil → tema → modüller → kısayollar → ilk dosya →
 * köprü → bitti. "İlk dosya" adımı kullanıcıdan gerçek bir dosyayı ekranın
 * altındaki Cova'ya sürüklemesini ister ve raf olayını (`shelf://items`) bekler.
 * Her seçim anında kaydedilir; "Atla" ve son adım sihirbazı bitirir, bir daha
 * gösterilmez (`onboarding.completed`). Ayarlar > Hakkında'dan yeniden açılabilir.
 */
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Language } from "../ipc/bindings/Language";
import { commands } from "../ipc/commands";
import { subscribe } from "../ipc/events";
import type { ShelfItem } from "../ipc/bindings/ShelfItem";
import { Button, Card, Row, Select, Toggle, useFeature } from "./controls";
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
  "drop",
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

/**
 * Mini etkileşim: rafa ilk öğe gelene kadar bekler. Açılıştaki raf içeriği
 * sayılmaz; yalnızca bu adım açıkken gelen yeni öğe "yakalandı" sayılır.
 */
export function DropStep() {
  const { t } = useTranslation();
  const allowed = useFeature("drop_shelf");
  const attempt = useStudio((s) => s.attempt);
  const [caught, setCaught] = useState<ShelfItem | null>(null);

  useEffect(() => {
    let known: Set<number> | null = null;
    let stop: (() => void) | undefined;
    let cancelled = false;
    commands
      .shelfList()
      .then((items) => {
        known = new Set(items.map((i) => i.id));
      })
      .catch(() => {
        known = new Set();
      });
    subscribe("shelf://items", (items) => {
      const fresh = items.find((i) => !(known?.has(i.id) ?? false));
      if (fresh) setCaught(fresh);
    })
      .then((u) => {
        if (cancelled) u();
        else stop = u;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  return (
    <div data-testid="onboarding-drop" className="space-y-4">
      <p className="text-sm text-white/70">{t("onboarding.drop.text")}</p>
      <div
        className={`studio-card flex items-center gap-4 rounded-xl px-4 py-4 ${
          caught ? "border-[#86efac]/40" : ""
        }`}
      >
        <svg width="64" height="28" viewBox="0 0 64 28" aria-hidden>
          <path d="M0 28 C0 10 14 2 32 2 C50 2 64 10 64 28 Z" fill="#050507" />
          <ellipse cx="26" cy="18" rx="2.6" ry={caught ? 1 : 3.2} fill="#fff1d6" />
          <ellipse cx="38" cy="18" rx="2.6" ry={caught ? 1 : 3.2} fill="#fff1d6" />
          <rect x="0" y="27" width="64" height="1" fill="rgb(255 255 255 / 0.2)" />
        </svg>
        <p role="status" aria-live="polite" className="flex-1 text-sm">
          {caught
            ? t("onboarding.drop.success", { name: caught.displayName })
            : allowed
              ? t("onboarding.drop.waiting")
              : t("onboarding.drop.locked")}
        </p>
        {allowed && !caught && (
          <Button
            onClick={() => {
              void attempt(commands.shelfAddText("Cova 👋"));
            }}
          >
            {t("onboarding.drop.try")}
          </Button>
        )}
      </div>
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
    case "drop":
      return <DropStep />;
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
