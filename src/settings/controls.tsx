/** Ayarlar Stüdyosu'nun ortak denetimleri. Hepsi klavyeyle kullanılabilir. */
import { Lock } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Feature } from "../ipc/bindings/Feature";
import { commands } from "../ipc/commands";
import { useStudio } from "./store";

export function useFeature(feature: Feature): boolean {
  return useStudio(
    (s) => s.license?.entitlements.features.includes(feature) ?? false,
  );
}

export function SectionTitle({ children }: { children: ReactNode }) {
  return <h2 className="mb-4 text-lg font-semibold">{children}</h2>;
}

export function Card({ children }: { children: ReactNode }) {
  return (
    <div className="studio-card divide-y divide-white/5 rounded-xl">
      {children}
    </div>
  );
}

export function ProBadge() {
  const { t } = useTranslation();
  return (
    <span className="bg-accent ml-2 inline-flex items-center gap-1 rounded-full px-1.5 py-px text-[10px] font-semibold text-black">
      <Lock size={9} aria-hidden />
      {t("studio.pro")}
    </span>
  );
}

/**
 * Aşama 2: kilitli kartlardaki "Pro'ya Geç" düğmesi. Satın alma henüz yok;
 * düğme Ayarlar > Lisans'a götürür (deneme, anahtar ve geliştirici kilidi orada).
 */
export function UpgradeButton({ testId }: { testId?: string }) {
  const { t } = useTranslation();
  const navigate = useStudio((s) => s.navigate);
  const attempt = useStudio((s) => s.attempt);
  const purchaseLink = useStudio((s) => s.license?.purchaseLink ?? false);
  return (
    <button
      type="button"
      data-testid={testId ?? "upgrade-pro"}
      onClick={(e) => {
        e.stopPropagation();
        // Satın alma sayfası derlemede verildiyse açılır; anahtar alanı için
        // Lisans ekranına da gidilir.
        if (purchaseLink) void attempt(commands.licenseOpenPurchase());
        navigate("license");
      }}
      className="bg-accent rounded-full px-2.5 py-1 text-[11px] font-semibold text-black"
    >
      {t("license.upgrade")}
    </button>
  );
}

/** Etiket solda, denetim sağda bir satır. */
export function Row({
  label,
  hint,
  pro,
  htmlFor,
  children,
}: {
  label: ReactNode;
  hint?: ReactNode;
  /** Pro özelliği kilitliyse rozet gösterilir. */
  pro?: boolean;
  htmlFor?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 px-4 py-3">
      <div className="min-w-0">
        <label htmlFor={htmlFor} className="text-sm">
          {label}
          {pro === true && <ProBadge />}
        </label>
        {hint !== undefined && (
          <p className="mt-0.5 text-xs text-white/55">{hint}</p>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

export function Toggle({
  checked,
  onChange,
  label,
  disabled,
  id,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  disabled?: boolean;
  id?: string;
}) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => {
        onChange(!checked);
      }}
      className={`relative h-6 w-10 rounded-full transition-colors disabled:opacity-40 ${
        checked ? "bg-accent" : "bg-white/15"
      }`}
    >
      <span
        className={`absolute top-0.5 h-5 w-5 rounded-full bg-white transition-[left] ${
          checked ? "left-[18px]" : "left-0.5"
        }`}
      />
    </button>
  );
}

export function Select<T extends string>({
  value,
  options,
  onChange,
  label,
  id,
}: {
  value: T;
  options: { value: T; label: string; disabled?: boolean }[];
  onChange: (v: T) => void;
  label: string;
  id?: string;
}) {
  return (
    <select
      id={id}
      aria-label={label}
      value={value}
      onChange={(e) => {
        onChange(e.target.value as T);
      }}
      className="studio-input rounded-lg px-2 py-1.5 text-sm"
    >
      {options.map((o) => (
        <option key={o.value} value={o.value} disabled={o.disabled}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

/** Kaydırıcı; değer bırakıldığında (`onCommit`) kaydedilir. */
export function Slider({
  value,
  min,
  max,
  step,
  format,
  onCommit,
  label,
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  format: (v: number) => string;
  onCommit: (v: number) => void;
  label: string;
}) {
  const [draft, setDraft] = useState<number | null>(null);
  const shown = draft ?? value;
  const commit = () => {
    if (draft !== null && draft !== value) onCommit(draft);
    setDraft(null);
  };
  return (
    <>
      <input
        type="range"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={shown}
        onChange={(e) => {
          setDraft(Number(e.target.value));
        }}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
        className="w-40 accent-[var(--accent)]"
      />
      <span className="w-14 text-right text-sm tabular-nums">
        {format(shown)}
      </span>
    </>
  );
}

export function Button({
  children,
  onClick,
  primary,
  danger,
  disabled,
  type = "button",
}: {
  children: ReactNode;
  onClick?: () => void;
  primary?: boolean;
  danger?: boolean;
  disabled?: boolean;
  type?: "button" | "submit";
}) {
  const tone = primary
    ? "bg-accent text-black"
    : danger
      ? "bg-[#f43f5e]/20 text-[#fda4af] hover:bg-[#f43f5e]/30"
      : "bg-white/10 hover:bg-white/15";
  return (
    <button
      type={type}
      disabled={disabled}
      onClick={onClick}
      className={`rounded-lg px-3 py-1.5 text-sm font-medium transition-colors disabled:opacity-40 ${tone}`}
    >
      {children}
    </button>
  );
}

/** `.exe` adlarından oluşan düzenlenebilir liste (kara listeler). */
export function ExeList({
  items,
  onChange,
  label,
  placeholder,
}: {
  items: string[];
  onChange: (next: string[]) => void;
  label: string;
  placeholder: string;
}) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState("");
  const id = useId();
  const add = () => {
    const v = draft.trim().toLowerCase();
    if (v === "" || items.includes(v)) return;
    onChange([...items, v]);
    setDraft("");
  };
  return (
    <div className="space-y-2 px-4 py-3">
      <label htmlFor={id} className="text-sm">
        {label}
      </label>
      <ul className="flex flex-wrap gap-1.5">
        {items.map((exe) => (
          <li
            key={exe}
            className="flex items-center gap-1 rounded-full bg-white/10 py-0.5 pr-1 pl-2.5 text-xs"
          >
            {exe}
            <button
              type="button"
              aria-label={`${t("studio.remove")} ${exe}`}
              onClick={() => {
                onChange(items.filter((x) => x !== exe));
              }}
              className="rounded-full px-1 hover:bg-white/15"
            >
              ×
            </button>
          </li>
        ))}
      </ul>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <input
          id={id}
          value={draft}
          placeholder={placeholder}
          onChange={(e) => {
            setDraft(e.target.value);
          }}
          className="studio-input flex-1 rounded-lg px-2 py-1.5 text-sm"
        />
        <Button type="submit" disabled={draft.trim() === ""}>
          {t("studio.add")}
        </Button>
      </form>
    </div>
  );
}
