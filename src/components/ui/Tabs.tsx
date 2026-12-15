interface Props<T extends string> {
  value: T;
  options: readonly { id: T; label: string }[];
  onChange: (id: T) => void;
  /** Çok sekmede daha dar aralık. */
  dense?: boolean;
}

export function Tabs<T extends string>({
  value,
  options,
  onChange,
  dense = false,
}: Props<T>) {
  return (
    <div
      role="tablist"
      className="bg-faint flex gap-0.5 rounded-full p-0.5 text-xs"
    >
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          role="tab"
          aria-selected={o.id === value}
          onClick={(e) => {
            e.stopPropagation();
            onChange(o.id);
          }}
          className={`rounded-full ${dense ? "px-2" : "px-3"} py-1 transition-colors ${
            o.id === value
              ? "bg-[var(--island-fg)] text-black"
              : "text-muted hover:text-[var(--island-fg)]"
          }`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
