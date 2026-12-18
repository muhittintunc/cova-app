/**
 * Ayarlar > AI (§8.A, §9). Ayrı ayarlar penceresi Faz 5'te geleceği için bu
 * ekran şimdilik genişletilmiş adanın AI sekmesinde açılır.
 *
 * Bölümler: abonelik planı ve masaüstü bildirimi (Aşama 2), özel `.claude` klasörü, uyarı eşikleri ve 5 saatlik bütçe, Admin
 * API anahtarı (yalnızca Credential Manager'da durur, arayüze geri dönmez) ve
 * tarayıcı köprüsü (aç/kapat, eşleştirme kodu, eşleştirmeyi kaldırma).
 */
import { ChevronLeft } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { reportError, run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import type { ClaudeDirInfo } from "../../ipc/bindings/ClaudeDirInfo";
import type { ClaudePlan } from "../../ipc/bindings/ClaudePlan";
import { commands } from "../../ipc/commands";
import { formatTokens } from "../../lib/format";
import { useNow } from "../../lib/hooks";
import { useDataStore } from "../../stores/data";
import { SelectorMissNotice } from "./SelectorMissNotice";

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="space-y-1.5">
      <h3 className="text-muted text-[10px] font-semibold tracking-wide uppercase">
        {title}
      </h3>
      {children}
    </section>
  );
}

function Button({
  children,
  onClick,
  disabled,
  primary,
}: {
  children: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  primary?: boolean;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      className={`shrink-0 rounded-full px-3 py-1 text-[11px] font-medium transition-colors disabled:opacity-40 ${
        primary
          ? "bg-accent text-black"
          : "bg-faint hover:bg-[var(--island-faint)]"
      }`}
    >
      {children}
    </button>
  );
}

const inputClass =
  "bg-faint min-w-0 flex-1 rounded-lg px-2 py-1 text-[11px] outline-none focus:ring-1 focus:ring-[var(--accent)]";

function Switch({
  checked,
  label,
  onChange,
}: {
  checked: boolean;
  label: string;
  onChange: (v: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={(e) => {
        e.stopPropagation();
        onChange(!checked);
      }}
      className={`relative h-4 w-7 shrink-0 rounded-full transition-colors ${
        checked ? "bg-accent" : "bg-faint"
      }`}
    >
      <span
        className="absolute top-0.5 h-3 w-3 rounded-full bg-white transition-[left]"
        style={{ left: checked ? 14 : 2 }}
      />
    </button>
  );
}

export function ClaudeDirSection() {
  const { t } = useTranslation();
  const override = useDataStore(
    (s) => s.settings?.ai.claudeDirOverride ?? null,
  );
  const [info, setInfo] = useState<ClaudeDirInfo | null>(null);
  const [path, setPath] = useState(override ?? "");
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    commands.claudeDirInfo().then(setInfo).catch(reportError);
  }, [override]);

  const apply = async () => {
    const trimmed = path.trim();
    if (trimmed === "") return;
    const checked = await commands.validateClaudeDir(trimmed);
    if (checked.path === null) {
      setNote(checked.note ?? t("aiSettings.dir.invalid"));
      return;
    }
    setNote(null);
    await commands.updateSettings({ ai: { claudeDirOverride: checked.path } });
    await commands.aiRefresh();
  };

  const reset = async () => {
    setPath("");
    setNote(null);
    await commands.updateSettings({ ai: { claudeDirOverride: null } });
    await commands.aiRefresh();
  };

  return (
    <Section title={t("aiSettings.dir.title")}>
      <p className="text-muted truncate text-[11px]" data-testid="claude-dir">
        {info?.path
          ? `${info.path} · ${t(`aiSettings.dir.origin.${info.origin ?? "default"}`)}`
          : (info?.note ?? t("aiSettings.dir.none"))}
      </p>
      <div className="flex items-center gap-1.5">
        <input
          className={inputClass}
          value={path}
          placeholder={t("aiSettings.dir.placeholder")}
          aria-label={t("aiSettings.dir.title")}
          onChange={(e) => {
            setPath(e.target.value);
          }}
        />
        <Button
          primary
          disabled={path.trim() === ""}
          onClick={() => run(apply())}
        >
          {t("aiSettings.dir.use")}
        </Button>
        {override !== null && (
          <Button onClick={() => run(reset())}>
            {t("aiSettings.dir.auto")}
          </Button>
        )}
      </div>
      {note !== null && (
        <p role="alert" className="text-[11px] text-[#f5a524]">
          {note}
        </p>
      )}
    </Section>
  );
}

/** Hazır planların 5 saatlik tahmini bütçesi (Rust `ai/plan.rs` ile aynı). */
export const PLAN_TOKENS: Record<Exclude<ClaudePlan, "custom">, number> = {
  pro: 19_000,
  max5x: 88_000,
  max20x: 220_000,
};

export const PLANS: readonly ClaudePlan[] = ["pro", "max5x", "max20x", "custom"];

/**
 * Aşama 2: abonelik planı seçici. Hazır plan bütçeyi kendisi verir, böylece
 * tarayıcı köprüsü olmadan da yerel CLI tokenlarından `~%` hesaplanır.
 */
export function PlanSection() {
  const { t, i18n } = useTranslation();
  const plan = useDataStore((s) => s.settings?.ai.plan ?? "pro");
  const notify = useDataStore(
    (s) => s.settings?.ai.desktopNotifications ?? true,
  );
  const label = (p: ClaudePlan) =>
    p === "custom"
      ? t("aiSettings.plan.custom")
      : t("aiSettings.plan.preset", {
          name: t(`aiSettings.plan.${p}`),
          tokens: formatTokens(PLAN_TOKENS[p], i18n.language),
        });
  return (
    <Section title={t("aiSettings.plan.title")}>
      <select
        className={`${inputClass} w-full`}
        value={plan}
        aria-label={t("aiSettings.plan.title")}
        data-testid="ai-plan"
        onChange={(e) => {
          run(
            commands.updateSettings({
              ai: { plan: e.target.value as ClaudePlan },
            }),
          );
        }}
      >
        {PLANS.map((p) => (
          <option key={p} value={p}>
            {label(p)}
          </option>
        ))}
      </select>
      <p className="text-muted text-[10px]">
        {plan === "custom"
          ? t("aiSettings.plan.customHint")
          : t("aiSettings.plan.hint")}
      </p>
      <div className="flex items-center justify-between gap-2 text-[11px]">
        <span>{t("aiSettings.plan.desktopNotifications")}</span>
        <Switch
          checked={notify}
          label={t("aiSettings.plan.desktopNotifications")}
          onChange={(desktopNotifications) => {
            run(commands.updateSettings({ ai: { desktopNotifications } }));
          }}
        />
      </div>
    </Section>
  );
}

/** Boş metin `null` (bütçe yok) demektir; aksi halde pozitif tam sayı. */
export function parseBudget(text: string): number | null | "invalid" {
  const v = text.replace(/[\s.,_]/g, "");
  if (v === "") return null;
  if (!/^\d+$/.test(v)) return "invalid";
  const n = Number(v);
  return n > 0 && Number.isSafeInteger(n) ? n : "invalid";
}

export function LimitsSection() {
  const { t } = useTranslation();
  const ai = useDataStore((s) => s.settings?.ai);
  const custom = ai?.plan === "custom";
  const [budget, setBudget] = useState(
    ai?.sessionTokenBudget != null ? String(ai.sessionTokenBudget) : "",
  );
  const [warn, setWarn] = useState(String(ai?.warnPct ?? 80));
  const [critical, setCritical] = useState(String(ai?.criticalPct ?? 95));
  const [error, setError] = useState<string | null>(null);

  const save = async () => {
    const b = parseBudget(budget);
    const w = Number(warn);
    const c = Number(critical);
    if (b === "invalid") {
      setError(t("aiSettings.limits.badBudget"));
      return;
    }
    if (!(w >= 1 && w < c && c <= 100)) {
      setError(t("aiSettings.limits.badPct"));
      return;
    }
    setError(null);
    await commands.updateSettings({
      ai: custom
        ? { sessionTokenBudget: b, warnPct: w, criticalPct: c }
        : { warnPct: w, criticalPct: c },
    });
  };

  return (
    <Section title={t("aiSettings.limits.title")}>
      <div className="flex items-center gap-1.5 text-[11px]">
        {custom && (
          <input
            className={inputClass}
            inputMode="numeric"
            value={budget}
            placeholder={t("aiSettings.limits.budgetPlaceholder")}
            aria-label={t("aiSettings.limits.budget")}
            onChange={(e) => {
              setBudget(e.target.value);
            }}
          />
        )}
        <label className="text-muted flex items-center gap-1">
          {t("aiSettings.limits.warn")}
          <input
            className={`${inputClass} w-10 flex-none`}
            inputMode="numeric"
            value={warn}
            aria-label={t("aiSettings.limits.warn")}
            onChange={(e) => {
              setWarn(e.target.value);
            }}
          />
        </label>
        <label className="text-muted flex items-center gap-1">
          {t("aiSettings.limits.critical")}
          <input
            className={`${inputClass} w-10 flex-none`}
            inputMode="numeric"
            value={critical}
            aria-label={t("aiSettings.limits.critical")}
            onChange={(e) => {
              setCritical(e.target.value);
            }}
          />
        </label>
        <Button primary onClick={() => run(save())}>
          {t("aiSettings.save")}
        </Button>
      </div>
      <p className="text-muted text-[10px]">{t("aiSettings.limits.hint")}</p>
      {error !== null && (
        <p role="alert" className="text-[11px] text-[#f5a524]">
          {error}
        </p>
      )}
    </Section>
  );
}

export function AdminKeySection() {
  const { t } = useTranslation();
  const enabled = useDataStore((s) => s.settings?.ai.adminApiEnabled ?? false);
  const [stored, setStored] = useState<boolean | null>(null);
  const [key, setKey] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    commands.adminKeyStored().then(setStored).catch(reportError);
  }, []);

  const save = async () => {
    try {
      await commands.setAdminKey(key.trim());
      setKey("");
      setError(null);
      setStored(true);
    } catch (e) {
      // Rust'un doğrulama mesajı (ör. normal API anahtarı uyarısı) olduğu gibi gösterilir.
      setError(errorText(e));
    }
  };

  const clear = async () => {
    await commands.clearAdminKey();
    setStored(false);
  };

  return (
    <Section title={t("aiSettings.admin.title")}>
      {stored ? (
        <div className="flex items-center gap-2 text-[11px]">
          <span className="flex-1" data-testid="admin-stored">
            {t("aiSettings.admin.stored")}
          </span>
          <Switch
            checked={enabled}
            label={t("aiSettings.admin.enabled")}
            onChange={(v) =>
              run(commands.updateSettings({ ai: { adminApiEnabled: v } }))
            }
          />
          <Button onClick={() => run(clear())}>
            {t("aiSettings.admin.clear")}
          </Button>
        </div>
      ) : (
        <div className="flex items-center gap-1.5">
          <input
            className={inputClass}
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={key}
            placeholder="sk-ant-admin…"
            aria-label={t("aiSettings.admin.key")}
            onChange={(e) => {
              setKey(e.target.value);
            }}
          />
          <Button
            primary
            disabled={key.trim() === ""}
            onClick={() => {
              void save();
            }}
          >
            {t("aiSettings.admin.save")}
          </Button>
        </div>
      )}
      <p className="text-muted text-[10px]">{t("aiSettings.admin.hint")}</p>
      {error !== null && (
        <p role="alert" className="text-[11px] text-[#f5a524]">
          {error}
        </p>
      )}
    </Section>
  );
}

function PairingCode({
  code,
  expiresAtMs,
  attemptsLeft,
}: {
  code: string;
  expiresAtMs: number;
  attemptsLeft: number;
}) {
  const { t } = useTranslation();
  const now = useNow(1000);
  const total = Math.max(0, Math.ceil((expiresAtMs - now) / 1000));
  return (
    <div className="flex items-center gap-3">
      <span
        className="font-mono text-lg font-semibold tracking-[0.3em]"
        data-testid="pairing-code"
      >
        {code}
      </span>
      <span className="text-muted text-[10px]">
        {t("aiSettings.bridge.codeExpires", {
          time: `${String(Math.floor(total / 60))}:${String(total % 60).padStart(2, "0")}`,
        })}
        {" · "}
        {t("aiSettings.bridge.attemptsLeft", { count: attemptsLeft })}
      </span>
    </div>
  );
}

export function BridgeSection() {
  const { t } = useTranslation();
  const bridge = useDataStore((s) => s.bridge);
  const patch = useDataStore((s) => s.patch);
  const enabled = bridge?.enabled ?? false;

  const setEnabled = async (v: boolean) => {
    patch({ bridge: await commands.bridgeSetEnabled(v) });
  };
  const startPairing = async () => {
    const pairing = await commands.bridgeStartPairing();
    const current = useDataStore.getState().bridge;
    if (current) patch({ bridge: { ...current, pairing } });
  };
  const cancelPairing = async () => {
    await commands.bridgeCancelPairing();
    const current = useDataStore.getState().bridge;
    if (current) patch({ bridge: { ...current, pairing: null } });
  };
  const unpair = async () => {
    patch({ bridge: await commands.bridgeUnpair() });
  };

  let state: string;
  if (!enabled) state = t("aiSettings.bridge.off");
  else if (bridge?.connected)
    state = bridge.claudeTabOpen
      ? t("aiSettings.bridge.connectedTab")
      : t("aiSettings.bridge.connected");
  else if (bridge?.paired) state = t("aiSettings.bridge.waiting");
  else state = t("aiSettings.bridge.notPaired");

  return (
    <Section title={t("aiSettings.bridge.title")}>
      <div className="flex items-center gap-2 text-[11px]">
        <Switch
          checked={enabled}
          label={t("aiSettings.bridge.enable")}
          onChange={(v) => run(setEnabled(v))}
        />
        <span className="flex-1 truncate" data-testid="bridge-state">
          {state}
          {enabled && bridge?.listeningPort != null
            ? ` · 127.0.0.1:${String(bridge.listeningPort)}`
            : ""}
        </span>
        {enabled && bridge?.paired && !bridge.pairing && (
          <Button onClick={() => run(unpair())}>
            {t("aiSettings.bridge.unpair")}
          </Button>
        )}
        {enabled && !bridge?.paired && !bridge?.pairing && (
          <Button primary onClick={() => run(startPairing())}>
            {t("aiSettings.bridge.pair")}
          </Button>
        )}
      </div>
      {enabled && bridge?.pairing && (
        <div className="flex items-center gap-2">
          <PairingCode {...bridge.pairing} />
          <Button onClick={() => run(cancelPairing())}>
            {t("aiSettings.bridge.cancel")}
          </Button>
        </div>
      )}
      {enabled && bridge?.pairing && (
        <p className="text-muted text-[10px]">
          {t("aiSettings.bridge.pairHint")}
        </p>
      )}
      {!enabled && (
        <p className="text-muted text-[10px]">
          {t("aiSettings.bridge.offHint")}
        </p>
      )}
      {enabled && <SelectorMissNotice />}
      {bridge?.error != null && (
        <p role="alert" className="text-[11px] text-[#f5a524]">
          {bridge.error}
        </p>
      )}
    </Section>
  );
}

export function AiSettings({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="flex h-[196px] flex-col" data-testid="ai-settings">
      <div className="mb-1 flex items-center gap-1">
        <IconButton size="sm" label={t("aiSettings.back")} onClick={onClose}>
          <ChevronLeft size={14} />
        </IconButton>
        <p className="text-sm font-semibold">{t("aiSettings.title")}</p>
      </div>
      <div className="flex-1 space-y-3 overflow-y-auto pr-1">
        <PlanSection />
        <ClaudeDirSection />
        <LimitsSection />
        <AdminKeySection />
        <BridgeSection />
      </div>
    </div>
  );
}
