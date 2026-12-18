/**
 * Drop Shelf (§8.C). Dosyalar Gezgin'den, metin ve bağlantılar tarayıcıdan bırakılır;
 * Windows'ta bırakmayı kendi OLE hedefimiz alır (Karar K14), burada yalnızca liste,
 * kopyalama, silme ve dışarı sürükleme vardır. Geliştirme modunda (Linux/tarayıcı)
 * HTML5 bırakması metni `shelf_add_text` ile ekler.
 */
import {
  Copy,
  File,
  FileText,
  Folder,
  Image,
  Inbox,
  Link,
  Trash2,
  X,
} from "lucide-react";
import { type DragEvent, type PointerEvent, useRef } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { IconButton } from "../../components/ui/IconButton";
import { ProLock, UpgradeLink } from "../../components/ui/ProLock";
import { locale } from "../../i18n";
import type { ShelfItem } from "../../ipc/bindings/ShelfItem";
import type { ShelfKind } from "../../ipc/bindings/ShelfKind";
import { commands } from "../../ipc/commands";
import { formatBytes } from "../../lib/format";
import { useDataStore, useHasFeature } from "../../stores/data";
import { useIslandStore } from "../../stores/island";
import { useProductivityStore } from "../../stores/productivity";

/** Dışarı sürüklemenin başlaması için gereken en az hareket (px). */
const DRAG_THRESHOLD = 4;

const ICONS: Record<ShelfKind, typeof File> = {
  file: File,
  folder: Folder,
  image: Image,
  text: FileText,
  url: Link,
};

/** HTML5 bırakmasından metin/bağlantı çıkarır (yalnızca geliştirme modu). */
export function textFromDataTransfer(dt: DataTransfer): string | null {
  const uri = dt
    .getData("text/uri-list")
    .split(/\r?\n/)
    .find((l) => l.trim() !== "" && !l.startsWith("#"));
  if (uri !== undefined) return uri.trim();
  const text = dt.getData("text/plain");
  return text.trim() === "" ? null : text;
}

function ShelfRow({ item }: { item: ShelfItem }) {
  const { t } = useTranslation();
  const Icon = ICONS[item.kind];
  const lang = useDataStore((s) => s.settings?.general.language ?? "tr");
  const start = useRef<{ x: number; y: number; started: boolean } | null>(
    null,
  );

  // Basılı tutup sürükleyince yerel OLE sürüklemesi Rust'ta başlar.
  const onPointerDown = (e: PointerEvent) => {
    if (e.button !== 0) return;
    start.current = { x: e.clientX, y: e.clientY, started: false };
  };
  const onPointerMove = (e: PointerEvent) => {
    const s = start.current;
    if (s === null || s.started || (e.buttons & 1) === 0) return;
    if (Math.hypot(e.clientX - s.x, e.clientY - s.y) < DRAG_THRESHOLD) return;
    s.started = true;
    e.preventDefault();
    run(commands.shelfStartDragOut(item.id));
  };
  const onPointerUp = () => {
    start.current = null;
  };

  const detail =
    item.preview ??
    (item.sizeBytes === null ? null : formatBytes(item.sizeBytes, locale(lang)));

  return (
    <li
      data-testid="shelf-item"
      title={t("shelf.dragHint")}
      className="bg-faint group flex cursor-grab items-center gap-2 rounded-xl px-2.5 py-1.5 select-none active:cursor-grabbing"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
    >
      <Icon size={15} className="text-muted shrink-0" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-xs font-medium">{item.displayName}</p>
        {detail !== null && (
          <p className="text-muted truncate text-[10px]">{detail}</p>
        )}
      </div>
      <IconButton
        size="sm"
        label={t("shelf.copy")}
        onClick={() => {
          run(commands.shelfCopy(item.id));
        }}
      >
        <Copy size={13} />
      </IconButton>
      <IconButton
        size="sm"
        label={t("shelf.remove")}
        onClick={() => {
          run(commands.shelfRemove(item.id));
        }}
      >
        <X size={13} />
      </IconButton>
    </li>
  );
}

function ShelfPanelBody() {
  const { t } = useTranslation();
  const items = useProductivityStore((s) => s.shelf);
  const oleActive = useProductivityStore((s) => s.shelfDragActive);
  const rejected = useProductivityStore((s) => s.shelfRejected);
  const dragHover = useIslandStore((s) => s.machine.dragActive);
  const highlight = oleActive || dragHover;
  const unlimited = useHasFeature("unlimited_shelf");
  const freeLimit = useDataStore((s) => s.license?.freeShelfLimit ?? 3);
  const full = !unlimited && items.length >= freeLimit;

  const onDragOver = (e: DragEvent) => {
    e.preventDefault();
  };
  const onDrop = (e: DragEvent) => {
    e.preventDefault();
    const text = textFromDataTransfer(e.dataTransfer);
    if (text !== null) run(commands.shelfAddText(text));
  };

  return (
    <div
      data-testid="shelf-panel"
      data-highlight={highlight}
      className={`flex h-full flex-col gap-2 rounded-2xl transition-colors ${
        highlight ? "outline-accent outline-2 outline-dashed" : ""
      }`}
      onDragOver={onDragOver}
      onDrop={onDrop}
    >
      <div className="flex items-center gap-2 text-xs">
        <span className="font-semibold">{t("shelf.title")}</span>
        <span data-testid="shelf-count" className="text-muted tabular-nums">
          {unlimited ? items.length : `${items.length}/${freeLimit}`}
        </span>
        {rejected !== null && (
          <span role="alert" className="truncate text-[11px] text-[#f5a524]">
            {t(`shelf.rejected.${rejected}`, {
              defaultValue: t("shelf.rejected.other"),
            })}
          </span>
        )}
        <div className="ml-auto">
          <IconButton
            size="sm"
            label={t("shelf.clear")}
            disabled={items.length === 0}
            onClick={() => {
              run(commands.shelfClear());
            }}
          >
            <Trash2 size={13} />
          </IconButton>
        </div>
      </div>

      {full && (
        <p
          data-testid="shelf-free-limit"
          className="text-muted flex items-center gap-2 text-[10px]"
        >
          <span className="truncate">
            {t("shelf.freeLimit", { count: freeLimit })}
          </span>
          <UpgradeLink testId="shelf-upgrade" />
        </p>
      )}

      {items.length === 0 ? (
        <div
          className={`text-muted grid flex-1 place-items-center rounded-2xl border border-dashed text-center text-xs ${
            highlight ? "border-accent text-accent" : "border-[var(--island-border)]"
          }`}
        >
          <div className="space-y-1.5">
            <Inbox size={20} className="mx-auto" />
            <p>{highlight ? t("shelf.dropNow") : t("shelf.empty")}</p>
          </div>
        </div>
      ) : (
        <ul className="grid max-h-[176px] grid-cols-2 gap-1.5 overflow-y-auto pr-0.5">
          {items.map((i) => (
            <ShelfRow key={i.id} item={i} />
          ))}
        </ul>
      )}
    </div>
  );
}

export function ShelfPanel() {
  const allowed = useHasFeature("drop_shelf");
  return allowed ? <ShelfPanelBody /> : <ProLock feature="drop_shelf" />;
}
