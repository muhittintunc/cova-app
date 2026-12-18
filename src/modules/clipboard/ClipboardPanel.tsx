/**
 * Akıllı Pano (§8.E, Karar K9). Geçmiş yalnızca bellekte tutulur; sabitlenenler
 * Windows'ta DPAPI ile şifrelenip saklanır. Hassas içerik iki katmanda elenir
 * (Windows dışlama biçimleri + uygulama kara listesi); atlanan kopyanın içeriği
 * arayüze hiç gelmez, yalnızca nedeni gelir.
 *
 * Adım 2/3: anlık arama kutusu (Alt+Shift+V ile odaklanır) ve metin öğelerinde
 * tek tıkla dönüşümler (düz metin, JSON, büyük/küçük harf, boşluk temizleme).
 * Dönüşümler Rust'ta yapılır; sonuç panoya yeni bir öğe olarak yazılır.
 */
import {
  ClipboardPaste,
  Copy,
  FileStack,
  Pin,
  PinOff,
  Plus,
  Search,
  Trash2,
  Wand2,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import { ProLock, UpgradeLink } from "../../components/ui/ProLock";
import type { ClipItem } from "../../ipc/bindings/ClipItem";
import type { TextTransform } from "../../ipc/bindings/TextTransform";
import { commands } from "../../ipc/commands";
import { describeError } from "../../lib/errors";
import { useDataStore, useHasFeature } from "../../stores/data";
import { useProductivityStore } from "../../stores/productivity";

/** Kara liste girdisini exe adına çevirir: boşlukları atar, küçük harfe çevirir, `.exe` ekler. */
export function normalizeExeName(raw: string): string | null {
  const name = raw.trim().split(/[\\/]/).pop()?.trim().toLowerCase() ?? "";
  if (name.length === 0) return null;
  return name.endsWith(".exe") ? name : `${name}.exe`;
}

/**
 * Arama sorgusuna uyan öğeler. Türkçe büyük/küçük harf kurallarıyla, metinde,
 * önizlemede, dosya yollarında ve kaynak uygulamada arar; boş sorgu hepsini döndürür.
 */
export function filterClips(
  items: readonly ClipItem[],
  query: string,
): ClipItem[] {
  const words = query
    .trim()
    .toLocaleLowerCase("tr")
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 0) return [...items];
  return items.filter((item) => {
    const hay = [
      item.text ?? "",
      item.preview,
      ...item.files,
      item.sourceApp ?? "",
    ]
      .join("\n")
      .toLocaleLowerCase("tr");
    return words.every((w) => hay.includes(w));
  });
}

type TransformKey =
  | "plainCopy"
  | "plainPaste"
  | "json"
  | "upper"
  | "lower"
  | "collapse";

type TransformAction = {
  key: TransformKey;
  transform: TextTransform;
  paste: boolean;
};

/** Bir metin öğesine uygulanabilen dönüşümler, arayüzdeki sırasıyla. */
export const TRANSFORM_ACTIONS: readonly TransformAction[] = [
  { key: "plainCopy", transform: "plain", paste: false },
  { key: "plainPaste", transform: "plain", paste: true },
  { key: "json", transform: "json_pretty", paste: false },
  { key: "upper", transform: "upper", paste: false },
  { key: "lower", transform: "lower", paste: false },
  { key: "collapse", transform: "collapse_whitespace", paste: false },
];

function TransformBar({
  item,
  onResult,
}: {
  item: ClipItem;
  onResult: (msg: { ok: boolean; text: string }) => void;
}) {
  const { t } = useTranslation();
  return (
    <div
      data-testid="clip-transforms"
      className="flex flex-wrap gap-1 pb-1 pl-[21px]"
    >
      {TRANSFORM_ACTIONS.map((a) => (
        <button
          key={a.key}
          type="button"
          data-testid={`clip-transform-${a.key}`}
          className="bg-faint rounded-full px-2 py-0.5 text-[10px] hover:text-[var(--island-fg)]"
          onClick={(e) => {
            e.stopPropagation();
            commands
              .clipboardTransform(item.id, a.transform, a.paste)
              .then(() => {
                onResult({
                  ok: true,
                  text: t(
                    a.paste
                      ? "clipboard.transform.pasted"
                      : "clipboard.transform.copied",
                  ),
                });
              })
              .catch((err: unknown) => {
                onResult({ ok: false, text: describeError(err, t) });
              });
          }}
        >
          {t(`clipboard.transform.${a.key}`)}
        </button>
      ))}
    </div>
  );
}

function ClipRow({
  item,
  canPin,
  onResult,
}: {
  item: ClipItem;
  canPin: boolean;
  onResult: (msg: { ok: boolean; text: string }) => void;
}) {
  const { t } = useTranslation();
  const [showTransforms, setShowTransforms] = useState(false);
  const isText = item.kind === "text";
  return (
    <li
      data-testid="clip-row"
      className="rounded-lg hover:bg-[var(--island-faint)]"
    >
      <div className="group flex items-center gap-2 px-2 py-1">
        {item.kind === "files" ? (
          <FileStack size={13} className="text-muted shrink-0" />
        ) : (
          <span className="w-[13px] shrink-0" />
        )}
        <button
          type="button"
          title={t("clipboard.paste")}
          className="min-w-0 flex-1 truncate text-left text-xs"
          onClick={(e) => {
            e.stopPropagation();
            run(commands.clipboardPaste(item.id));
          }}
        >
          {item.preview}
        </button>
        {item.sourceApp !== null && (
          <span className="text-muted hidden max-w-24 truncate text-[10px] group-hover:inline">
            {item.sourceApp}
          </span>
        )}
        {isText && (
          <IconButton
            size="sm"
            active={showTransforms}
            label={t("clipboard.transform.toggle")}
            onClick={() => {
              setShowTransforms((v) => !v);
            }}
          >
            <Wand2 size={12} />
          </IconButton>
        )}
        <IconButton
          size="sm"
          label={t("clipboard.paste")}
          onClick={() => {
            run(commands.clipboardPaste(item.id));
          }}
        >
          <ClipboardPaste size={12} />
        </IconButton>
        <IconButton
          size="sm"
          label={t("clipboard.copy")}
          onClick={() => {
            run(commands.clipboardCopy(item.id));
          }}
        >
          <Copy size={12} />
        </IconButton>
        <IconButton
          size="sm"
          active={item.pinned}
          disabled={!item.pinned && !canPin}
          label={
            item.pinned
              ? t("clipboard.unpin")
              : canPin
                ? t("clipboard.pin")
                : t("clipboard.pinLocked")
          }
          onClick={() => {
            run(commands.clipboardPin(item.id, !item.pinned));
          }}
        >
          {item.pinned ? <PinOff size={12} /> : <Pin size={12} />}
        </IconButton>
        <IconButton
          size="sm"
          label={t("clipboard.remove")}
          onClick={() => {
            run(commands.clipboardRemove(item.id));
          }}
        >
          <X size={12} />
        </IconButton>
      </div>
      {isText && showTransforms && (
        <TransformBar item={item} onResult={onResult} />
      )}
    </li>
  );
}

function SearchBox({
  query,
  onChange,
}: {
  query: string;
  onChange: (q: string) => void;
}) {
  const { t } = useTranslation();
  const ref = useRef<HTMLInputElement>(null);
  const request = useProductivityStore((s) => s.clipSearchRequest);
  useEffect(() => {
    if (request > 0) ref.current?.focus();
  }, [request]);
  useEffect(
    () => () => {
      void commands.clipboardSearchBlur().catch(() => undefined);
    },
    [],
  );
  const grab = () => {
    void commands.clipboardSearchFocus().catch(() => undefined);
  };
  return (
    <label className="bg-faint flex items-center gap-1.5 rounded-md px-2 py-0.5">
      <Search size={12} className="text-muted shrink-0" />
      <input
        ref={ref}
        data-testid="clip-search"
        value={query}
        placeholder={t("clipboard.searchPlaceholder")}
        aria-label={t("clipboard.search")}
        className="min-w-0 flex-1 bg-transparent text-xs outline-none"
        onPointerDown={(e) => {
          e.stopPropagation();
          grab();
        }}
        onClick={(e) => {
          e.stopPropagation();
        }}
        onFocus={grab}
        onChange={(e) => {
          onChange(e.currentTarget.value);
        }}
        onKeyDown={(e) => {
          if (e.key !== "Escape") return;
          e.stopPropagation();
          if (query.length > 0) {
            onChange("");
          } else {
            e.currentTarget.blur();
            void commands.clipboardSearchBlur().catch(() => undefined);
          }
        }}
      />
      {query.length > 0 && (
        <button
          type="button"
          aria-label={t("clipboard.searchClear")}
          className="text-muted hover:text-[var(--island-fg)]"
          onClick={(e) => {
            e.stopPropagation();
            onChange("");
            ref.current?.focus();
          }}
        >
          <X size={11} />
        </button>
      )}
    </label>
  );
}

function BlacklistEditor({ list }: { list: string[] }) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState("");
  const add = () => {
    const name = normalizeExeName(draft);
    if (name === null || list.includes(name)) {
      setDraft("");
      return;
    }
    run(commands.updateSettings({ clipboard: { blacklist: [...list, name] } }));
    setDraft("");
  };
  return (
    <div className="flex flex-col gap-1.5">
      <p className="text-muted text-[11px]">{t("clipboard.blacklistHint")}</p>
      <ul className="flex flex-wrap gap-1">
        {list.map((name) => (
          <li
            key={name}
            className="bg-faint flex items-center gap-1 rounded-full py-0.5 pr-1 pl-2 text-[11px]"
          >
            {name}
            <button
              type="button"
              aria-label={t("clipboard.blacklistRemove", { name })}
              className="hover:text-[var(--island-fg)]"
              onClick={(e) => {
                e.stopPropagation();
                run(
                  commands.updateSettings({
                    clipboard: { blacklist: list.filter((n) => n !== name) },
                  }),
                );
              }}
            >
              <X size={11} />
            </button>
          </li>
        ))}
      </ul>
      <div className="flex items-center gap-1">
        <input
          value={draft}
          placeholder="KeePassXC.exe"
          aria-label={t("clipboard.blacklistAdd")}
          className="bg-faint w-40 rounded-md px-2 py-0.5 text-xs"
          onClick={(e) => {
            e.stopPropagation();
          }}
          onChange={(e) => {
            setDraft(e.currentTarget.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") add();
          }}
        />
        <IconButton size="sm" label={t("clipboard.blacklistAdd")} onClick={add}>
          <Plus size={12} />
        </IconButton>
      </div>
    </div>
  );
}

function ClipboardPanelBody() {
  const { t } = useTranslation();
  const view = useProductivityStore((s) => s.clipboard);
  const skipped = useProductivityStore((s) => s.clipSkipped);
  const settings = useDataStore((s) => s.settings?.clipboard);
  const [showBlacklist, setShowBlacklist] = useState(false);
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(
    null,
  );
  if (settings === undefined) return null;

  const hasPinned = view.items.some((i) => i.pinned);
  const shown = filterClips(view.items, query);

  return (
    <div data-testid="clipboard-panel" className="flex h-full flex-col gap-2">
      <div className="flex items-center gap-2 text-xs">
        <label className="flex items-center gap-1.5">
          <input
            type="checkbox"
            checked={settings.enabled}
            onClick={(e) => {
              e.stopPropagation();
            }}
            onChange={(e) => {
              run(
                commands.updateSettings({
                  clipboard: { enabled: e.currentTarget.checked },
                }),
              );
            }}
          />
          {t("clipboard.enabled")}
        </label>
        <button
          type="button"
          className="text-muted hover:text-[var(--island-fg)]"
          onClick={(e) => {
            e.stopPropagation();
            setShowBlacklist((v) => !v);
          }}
        >
          {t("clipboard.blacklist", { count: settings.blacklist.length })}
        </button>
        <button
          type="button"
          disabled={view.items.every((i) => i.pinned)}
          className="text-muted ml-auto flex items-center gap-1 hover:text-[var(--island-fg)] disabled:opacity-35"
          onClick={(e) => {
            e.stopPropagation();
            run(commands.clipboardClear());
          }}
        >
          <Trash2 size={12} />
          {t("clipboard.clear")}
        </button>
      </div>

      {!showBlacklist && settings.enabled && view.items.length > 0 && (
        <SearchBox query={query} onChange={setQuery} />
      )}

      {showBlacklist ? (
        <BlacklistEditor list={settings.blacklist} />
      ) : !settings.enabled ? (
        <p className="text-muted m-auto text-xs">{t("clipboard.off")}</p>
      ) : view.items.length === 0 ? (
        <p className="text-muted m-auto text-xs">{t("clipboard.empty")}</p>
      ) : shown.length === 0 ? (
        <p data-testid="clip-no-match" className="text-muted m-auto text-xs">
          {t("clipboard.noMatch")}
        </p>
      ) : (
        <ul className="-mx-2 min-h-0 flex-1 overflow-y-auto">
          {shown.map((item) => (
            <ClipRow
              key={item.id}
              item={item}
              canPin={view.canPin}
              onResult={setResult}
            />
          ))}
        </ul>
      )}

      <div className="text-muted flex gap-3 text-[10px]">
        {result !== null && (
          <span
            role="status"
            data-testid="clip-transform-result"
            className={result.ok ? "" : "text-[#f5a524]"}
          >
            {result.text}
          </span>
        )}
        {skipped !== null && (
          <span data-testid="clip-skipped" key={skipped.seq}>
            {t(`clipboard.skipped.${skipped.reason}`)}
          </span>
        )}
        {view.limit !== null && (
          <span
            data-testid="clip-free-limit"
            className="flex items-center gap-2"
          >
            {t("clipboard.freeLimit", { count: view.limit })}
            <UpgradeLink testId="clip-upgrade" />
          </span>
        )}
        {hasPinned && !view.pinsPersisted && (
          <span role="status">{t("clipboard.pinsNotSaved")}</span>
        )}
      </div>
    </div>
  );
}

export function ClipboardPanel() {
  const allowed = useHasFeature("clipboard_history");
  return allowed ? (
    <ClipboardPanelBody />
  ) : (
    <ProLock feature="clipboard_history" />
  );
}
