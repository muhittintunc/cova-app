/**
 * AI ve köprü: adadaki AI ayar bölümlerinin aynısı (§8.A, §9). Admin API ve
 * tarayıcı köprüsü Pro'dur; kilitliyken bölüm yerine kısa bir not görünür.
 */
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Feature } from "../../ipc/bindings/Feature";
import {
  AdminKeySection,
  BridgeSection,
  ClaudeDirSection,
  LimitsSection,
  PlanSection,
} from "../../modules/ai/AiSettings";
import { Button, ProBadge, SectionTitle, useFeature } from "../controls";
import { useStudio } from "../store";

function ProGate({
  feature,
  children,
}: {
  feature: Feature;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const allowed = useFeature(feature);
  const navigate = useStudio((s) => s.navigate);
  if (allowed) return <>{children}</>;
  return (
    <div
      data-testid={`studio-lock-${feature}`}
      className="studio-card flex items-center justify-between gap-3 rounded-xl px-4 py-3"
    >
      <p className="text-sm">
        {t(`license.features.${feature}`)}
        <ProBadge />
      </p>
      <Button
        onClick={() => {
          navigate("license");
        }}
      >
        {t("license.upgrade")}
      </Button>
    </div>
  );
}

export function AiSection() {
  const { t } = useTranslation();
  return (
    <section>
      <SectionTitle>{t("studio.nav.ai")}</SectionTitle>
      <div className="studio-card space-y-5 rounded-xl p-4 text-sm">
        <PlanSection />
        <ClaudeDirSection />
        <LimitsSection />
      </div>
      <div className="mt-4 space-y-4">
        <ProGate feature="ai_admin_api">
          <div className="studio-card rounded-xl p-4 text-sm">
            <AdminKeySection />
          </div>
        </ProGate>
        <ProGate feature="ai_bridge">
          <div className="studio-card rounded-xl p-4 text-sm">
            <BridgeSection />
          </div>
        </ProGate>
      </div>
    </section>
  );
}
