import type { ReactNode } from "react";

interface Props {
  label: string;
  onClick: () => void;
  children: ReactNode;
  active?: boolean;
  disabled?: boolean;
  size?: "sm" | "md" | "lg";
}

const SIZES = { sm: "h-7 w-7", md: "h-9 w-9", lg: "h-11 w-11" } as const;

/** Simgeli düğme. `label` hem ipucu hem ekran okuyucu metnidir. */
export function IconButton({
  label,
  onClick,
  children,
  active,
  disabled,
  size = "md",
}: Props) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      aria-pressed={active}
      disabled={disabled}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      className={`${SIZES[size]} grid place-items-center rounded-full transition-colors duration-150 disabled:opacity-35 ${
        active ? "bg-accent text-black" : "hover:bg-[var(--island-faint)]"
      }`}
    >
      {children}
    </button>
  );
}
