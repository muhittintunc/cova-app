/**
 * Lisans (§12.4, Karar K10, §30.3). Satın alınan anahtar Polar'da bu bilgisayar
 * için etkinleştirilir; geliştirici kilidi onay penceresiyle açılır. Anahtar
 * yalnızca Rust'a gider ve kasada saklanır, arayüz yalnızca son 4 karakterini görür.
 */
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { locale } from "../../i18n";
import type { Feature } from "../../ipc/bindings/Feature";
import { commands } from "../../ipc/commands";
import { Button, Card, Row, SectionTitle, Toggle } from "../controls";
import { useStudio } from "../store";

const ALL_FEATURES: readonly Feature[] = [
  "ai_bridge",
  "ai_admin_api",
  "drop_shelf",
  "clipboard_history",
  "extra_themes",
  "multi_monitor_pick",
  "unlimited_shelf",
  "unlimited_clipboard",
];

/** Onay penceresi; testlerde değiştirilebilir. */
export const confirmDialog = {
  ask: (message: string): boolean => window.confirm(message),
};

/** Lisansı bu bilgisayardan onayla kaldırır. Başarılıysa `true`. */
export async function deactivateDevice(message: string) {
  if (!confirmDialog.ask(message)) return false;
  const st = useStudio.getState();
  const view = await st.attempt(commands.licenseDeactivateDevice());
  if (view) st.set({ license: view });
  return view !== undefined;
}

/** Geliştirici kilidini onayla açar, onaysız kapatır. Başarılıysa `true`. */
export async function toggleDevUnlock(on: boolean, message: string) {
  if (on && !confirmDialog.ask(message)) return false;
  const st = useStudio.getState();
  const view = await st.attempt(commands.licenseSetDevUnlock(on));
  if (view) st.set({ license: view });
  return view !== undefined;
}

export function LicenseSection() {
  const { t } = useTranslation();
  const lic = useStudio((s) => s.license);
  const lang = useStudio((s) => s.settings?.general.language ?? "tr");
  const devUnlock = useStudio((s) => s.settings?.license.devUnlock ?? false);
  const attempt = useStudio((s) => s.attempt);
  const set = useStudio((s) => s.set);
  const [key, setKey] = useState("");
  const keyInput = useRef<HTMLInputElement>(null);
  if (!lic) return null;
  const e = lic.entitlements;
  const day = (s: number) =>
    new Date(s * 1000).toLocaleDateString(locale(lang));
  const purchase = lic.purchase;
  const canEnterKey = lic.devKeySupported || lic.purchaseConfigured;

  const activate = async () => {
    const view = await attempt(commands.licenseActivate(key.trim()));
    if (view) {
      set({ license: view });
      setKey("");
    }
  };

  return (
    <section>
      <SectionTitle>{t("license.title")}</SectionTitle>
      <div className="studio-card mb-4 rounded-xl p-4">
        <p className="flex items-center gap-2 text-2xl font-semibold">
          {t(`license.tier.${e.tier}`)}
          {lic.ownerBadge && (
            <span
              data-testid="owner-badge"
              className="rounded-full bg-[#f5a524] px-2 py-0.5 text-xs font-semibold text-black"
            >
              {t("license.ownerBadge")}
            </span>
          )}
        </p>
        <p className="mt-1 text-sm text-white/70">
          {t(`license.source.${e.source}`)}
        </p>
        {e.holder !== null && (
          <p className="text-sm text-white/70">
            {t("license.holder", { holder: e.holder })}
          </p>
        )}
        {e.validUntil !== null && (
          <p className="text-sm text-white/70">
            {t("license.validUntil", {
              date: new Date(e.validUntil * 1000).toLocaleDateString(
                locale(lang),
              ),
            })}
          </p>
        )}
        {lic.trialDaysLeft !== null && (
          <p
            data-testid="trial-status"
            className={`mt-2 text-sm ${
              lic.trialDaysLeft > 0 ? "text-[var(--accent)]" : "text-white/55"
            }`}
          >
            {lic.trialDaysLeft > 0
              ? t("license.trialLeft", { count: lic.trialDaysLeft })
              : t("license.trialEnded")}
          </p>
        )}
        {e.tier === "free" && (
          <div className="mt-3 flex items-center gap-3">
            <button
              type="button"
              data-testid="upgrade-license"
              onClick={() => {
                if (lic.purchaseLink)
                  void attempt(commands.licenseOpenPurchase());
                keyInput.current?.focus();
              }}
              className="bg-accent rounded-full px-3 py-1 text-xs font-semibold text-black"
            >
              {t("license.upgrade")}
            </button>
            <span className="text-xs text-white/55">
              {t("license.freeLimits", {
                shelf: lic.freeShelfLimit,
                clipboard: lic.freeClipboardLimit,
              })}
            </span>
          </div>
        )}
        <ul className="mt-3 grid grid-cols-2 gap-1 text-sm">
          {ALL_FEATURES.map((f) => {
            const on = e.features.includes(f);
            return (
              <li key={f} className={on ? "" : "text-white/40"}>
                {on ? "✓" : "–"} {t(`license.features.${f}`)}
              </li>
            );
          })}
        </ul>
      </div>

      {purchase !== null && (
        <div
          data-testid="purchase-device"
          className="studio-card mb-4 rounded-xl p-4"
        >
          <p className="text-sm font-semibold">{t("license.device.title")}</p>
          <ul className="mt-2 space-y-0.5 text-sm text-white/70">
            <li data-testid="device-limit">
              {purchase.deviceLimit !== null
                ? t("license.device.limit", { count: purchase.deviceLimit })
                : t("license.device.limitUnknown")}
            </li>
            <li>
              {t("license.device.checked", { date: day(purchase.validatedAt) })}
            </li>
            <li>
              {t("license.device.offlineUntil", {
                date: day(purchase.offlineUntil),
              })}
            </li>
          </ul>
          <p className="mt-2 text-xs text-white/55">
            {t("license.device.deactivateHint")}
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            <Button
              onClick={() => {
                void attempt(commands.licenseRevalidate()).then((v) => {
                  if (v) set({ license: v });
                });
              }}
            >
              {t("license.device.revalidate")}
            </Button>
            <Button
              danger
              onClick={() =>
                void deactivateDevice(t("license.device.deactivateConfirm"))
              }
            >
              {t("license.device.deactivate")}
            </Button>
          </div>
        </div>
      )}

      <Card>
        {lic.devUnlockAvailable && (
          <Row label={t("license.devUnlock")} hint={t("license.devUnlockHint")}>
            <Toggle
              label={t("license.devUnlock")}
              checked={devUnlock}
              onChange={(on) =>
                void toggleDevUnlock(on, t("license.devUnlockConfirm"))
              }
            />
          </Row>
        )}
        <div className="space-y-2 px-4 py-3">
          <label htmlFor="license-key" className="text-sm">
            {t("license.key")}
          </label>
          {lic.keyHint !== null && purchase === null && (
            <div className="flex items-center justify-between gap-2 text-sm">
              <span>{t("license.keyStored", { hint: lic.keyHint })}</span>
              <Button
                danger
                onClick={() => {
                  void attempt(commands.licenseClearKey()).then((v) => {
                    if (v) set({ license: v });
                  });
                }}
              >
                {t("license.clearKey")}
              </Button>
            </div>
          )}
          {lic.keyError !== null && (
            <p role="alert" className="text-xs text-[#fda4af]">
              {t(`license.error.${lic.keyError as "malformed"}`, {
                defaultValue: t("license.error.unknown"),
              })}
            </p>
          )}
          {canEnterKey ? (
            <form
              className="flex gap-2"
              onSubmit={(ev) => {
                ev.preventDefault();
                void activate();
              }}
            >
              <input
                ref={keyInput}
                id="license-key"
                type="password"
                autoComplete="off"
                spellCheck={false}
                value={key}
                placeholder={t("license.keyPlaceholder")}
                onChange={(ev) => {
                  setKey(ev.target.value);
                }}
                className="studio-input flex-1 rounded-lg px-2 py-1.5 font-mono text-sm"
              />
              <Button type="submit" primary disabled={key.trim() === ""}>
                {t("license.activate")}
              </Button>
            </form>
          ) : (
            <p className="text-xs text-white/55">
              {t("license.noKeyVerifier")}
            </p>
          )}
        </div>
      </Card>
      {!lic.purchaseConfigured && (
        <p
          data-testid="purchase-not-configured"
          className="mt-3 text-xs text-white/45"
        >
          {t("license.purchaseNotConfigured")}
        </p>
      )}
    </section>
  );
}
