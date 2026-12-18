/**
 * Asistan: adanın ilk sekmesi, günü tek bakışta toplayan mini kişisel panel.
 *
 * - Saate göre selam, tarih ve saat.
 * - Tek tıkla işler: Hızlı Not, Pano, 25 dk odak başlat/duraklat, Odak Stüdyosu,
 *   AI kullanım paneli ve Ayarlar.
 * - Bugünkü odak süresi ve süren odak bloğu.
 * - "Bugün yapılacaklar": kısa liste; bu bilgisayarda (ada penceresinin
 *   yerel deposunda) tutulur, hiçbir yere gönderilmez.
 *
 * Ada normalde odak almadığı için (`WS_EX_NOACTIVATE`) metin kutusu odak alınca
 * `assistant_input_focus` ile klavye adaya gelir, bırakınca önceki pencereye döner.
 */
import {
  Check,
  Clipboard,
  Pause,
  Play,
  Plus,
  Settings,
  Sparkles,
  StickyNote,
  Timer,
  X,
} from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { run } from "../../app/bridge";
import { commands } from "../../ipc/commands";
import { focusProgress, useProductivityStore } from "../../stores/productivity";

export interface Todo {
  id: number;
  text: string;
  done: boolean;
}

export const TODO_STORAGE_KEY = "cova.assistant.todos";
/** Liste kısa kalsın: ada bir yapılacaklar uygulaması değildir. */
export const MAX_TODOS = 12;
const MAX_TODO_CHARS = 120;

export function loadTodos(storage: Pick<Storage, "getItem"> = localStorage): Todo[] {
  try {
    const raw = storage.getItem(TODO_STORAGE_KEY);
    if (raw === null) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (t): t is Todo =>
          typeof t === "object" &&
          t !== null &&
          typeof (t as Todo).id === "number" &&
          typeof (t as Todo).text === "string" &&
          typeof (t as Todo).done === "boolean",
      )
      .slice(0, MAX_TODOS);
  } catch {
    return [];
  }
}

function saveTodos(todos: Todo[]) {
  try {
    localStorage.setItem(TODO_STORAGE_KEY, JSON.stringify(todos));
  } catch {
    // Depo doluysa veya kapalıysa liste yalnızca bu oturumda kalır.
  }
}

type GreetingKey =
  | "assistant.greetNight"
  | "assistant.greetMorning"
  | "assistant.greetAfternoon"
  | "assistant.greetEvening";

/** Saate göre selam anahtarı. */
export function greetingKey(hour: number): GreetingKey {
  if (hour < 5) return "assistant.greetNight";
  if (hour < 12) return "assistant.greetMorning";
  if (hour < 18) return "assistant.greetAfternoon";
  return "assistant.greetEvening";
}

/** Dakika başına bir kez güncellenen saat (saniye saymaz; boşa çizim yapmaz). */
function useClock(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const tick = () => {
      setNow(new Date());
    };
    const id = window.setInterval(tick, 30_000);
    return () => {
      window.clearInterval(id);
    };
  }, []);
  return now;
}

/** Bugün tamamlanan odak dakikaları (yerel gün). */
function useTodayFocusMinutes(): number | null {
  const [minutes, setMinutes] = useState<number | null>(null);
  const completed = useProductivityStore((s) => s.focus.completedFocus);
  useEffect(() => {
    let alive = true;
    commands
      .focusHistory()
      .then((sessions) => {
        if (!alive) return;
        const start = new Date();
        start.setHours(0, 0, 0, 0);
        const since = start.getTime() / 1000;
        setMinutes(
          sessions
            .filter((s) => s.endedUnixS >= since)
            .reduce((sum, s) => sum + s.minutes, 0),
        );
      })
      .catch(() => {
        if (alive) setMinutes(null);
      });
    return () => {
      alive = false;
    };
  }, [completed]);
  return minutes;
}

function Action({
  label,
  onClick,
  children,
  active = false,
}: {
  label: string;
  onClick: () => void;
  children: ReactNode;
  active?: boolean;
}) {
  return (
    <button
      type="button"
      title={label}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      className={`flex min-w-0 flex-col items-center gap-1 rounded-xl px-1 py-2 text-[10px] transition-colors ${
        active
          ? "bg-accent text-black"
          : "bg-faint text-muted hover:text-[var(--island-fg)]"
      }`}
    >
      {children}
      <span className="w-full truncate text-center">{label}</span>
    </button>
  );
}

function formatRemaining(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${String(m)}:${String(s).padStart(2, "0")}`;
}

export function AssistantPanel() {
  const { t, i18n } = useTranslation();
  const now = useClock();
  const focus = useProductivityStore((s) => s.focus);
  const setTab = useProductivityStore((s) => s.setTab);
  const todayMinutes = useTodayFocusMinutes();
  const [todos, setTodos] = useState<Todo[]>(() => loadTodos());
  const [draft, setDraft] = useState("");

  useEffect(() => {
    saveTodos(todos);
  }, [todos]);

  // Panel kapanırken klavye tutuluyorsa bırakılır.
  useEffect(
    () => () => {
      void commands.assistantInputBlur().catch(() => undefined);
    },
    [],
  );

  const add = () => {
    const text = draft.trim().slice(0, MAX_TODO_CHARS);
    if (text.length === 0) return;
    setTodos((list) =>
      [{ id: Date.now(), text, done: false }, ...list].slice(0, MAX_TODOS),
    );
    setDraft("");
  };

  const running = focus.phase !== "idle";
  const locale = i18n.language === "en" ? "en-US" : "tr-TR";
  const open = todos.filter((x) => !x.done).length;

  return (
    <div data-testid="assistant-panel" className="flex h-full gap-4 text-xs">
      <div className="flex w-[46%] min-w-0 flex-col gap-2.5">
        <div>
          <div className="text-sm font-semibold">
            {t(greetingKey(now.getHours()))}
          </div>
          <div className="text-muted text-[11px] tabular-nums">
            {now.toLocaleDateString(locale, {
              weekday: "long",
              day: "numeric",
              month: "long",
            })}{" "}
            ·{" "}
            {now.toLocaleTimeString(locale, {
              hour: "2-digit",
              minute: "2-digit",
            })}
          </div>
        </div>

        <div className="grid grid-cols-3 gap-1.5">
          <Action
            label={t("assistant.note")}
            onClick={() => {
              setTab("notes");
              run(commands.scratchpadOpen());
            }}
          >
            <StickyNote size={15} />
          </Action>
          <Action
            label={t("assistant.clipboard")}
            onClick={() => {
              setTab("clipboard");
            }}
          >
            <Clipboard size={15} />
          </Action>
          <Action
            label={
              running
                ? focus.paused
                  ? t("assistant.focusResume")
                  : t("assistant.focusPause")
                : t("assistant.focusStart")
            }
            active={running && !focus.paused}
            onClick={() => {
              run(
                commands.focus(
                  !running
                    ? { kind: "start", preset: "classic" }
                    : focus.paused
                      ? { kind: "resume" }
                      : { kind: "pause" },
                ),
              );
            }}
          >
            {running && !focus.paused ? <Pause size={15} /> : <Play size={15} />}
          </Action>
          <Action
            label={t("assistant.focusStudio")}
            onClick={() => {
              run(commands.openFocus());
            }}
          >
            <Timer size={15} />
          </Action>
          <Action
            label={t("assistant.aiStats")}
            onClick={() => {
              run(commands.aiOpenStatsWindow());
            }}
          >
            <Sparkles size={15} />
          </Action>
          <Action
            label={t("assistant.settings")}
            onClick={() => {
              run(commands.openSettings());
            }}
          >
            <Settings size={15} />
          </Action>
        </div>

        <div className="text-muted mt-auto flex items-center gap-1.5 text-[11px]">
          <Timer size={12} />
          {running ? (
            <span data-testid="assistant-focus" className="tabular-nums">
              {t(
                focus.phase === "break"
                  ? "assistant.breakLeft"
                  : "assistant.focusLeft",
                { time: formatRemaining(focus.remainingMs) },
              )}{" "}
              ({Math.round(focusProgress(focus) * 100)}%)
            </span>
          ) : (
            <span data-testid="assistant-focus">
              {todayMinutes === null
                ? t("assistant.focusNone")
                : t("assistant.focusToday", { minutes: todayMinutes })}
            </span>
          )}
        </div>
      </div>

      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="font-medium">{t("assistant.todoTitle")}</span>
          <span className="text-muted text-[10px]">
            {t("assistant.todoOpen", { count: open })}
          </span>
        </div>
        <form
          className="bg-faint flex items-center gap-1 rounded-md px-2 py-1"
          onSubmit={(e) => {
            e.preventDefault();
            add();
          }}
        >
          <input
            value={draft}
            maxLength={MAX_TODO_CHARS}
            placeholder={t("assistant.todoPlaceholder")}
            aria-label={t("assistant.todoPlaceholder")}
            className="min-w-0 flex-1 bg-transparent text-[11px] outline-none"
            onClick={(e) => {
              e.stopPropagation();
            }}
            onFocus={() => {
              void commands.assistantInputFocus().catch(() => undefined);
            }}
            onBlur={() => {
              void commands.assistantInputBlur().catch(() => undefined);
            }}
            onChange={(e) => {
              setDraft(e.currentTarget.value);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") e.currentTarget.blur();
            }}
          />
          <button
            type="submit"
            aria-label={t("assistant.todoAdd")}
            title={t("assistant.todoAdd")}
            disabled={draft.trim().length === 0 || todos.length >= MAX_TODOS}
            onClick={(e) => {
              e.stopPropagation();
            }}
            className="text-muted hover:text-[var(--island-fg)] disabled:opacity-35"
          >
            <Plus size={14} />
          </button>
        </form>
        <ul className="min-h-0 flex-1 space-y-0.5 overflow-y-auto pr-1">
          {todos.length === 0 && (
            <li className="text-muted py-2 text-center text-[11px]">
              {t("assistant.todoEmpty")}
            </li>
          )}
          {todos.map((todo) => (
            <li
              key={todo.id}
              className="group flex items-center gap-1.5 rounded-md px-1 py-0.5 hover:bg-[var(--island-faint)]"
            >
              <button
                type="button"
                role="checkbox"
                aria-checked={todo.done}
                aria-label={todo.text}
                onClick={(e) => {
                  e.stopPropagation();
                  setTodos((list) =>
                    list.map((x) =>
                      x.id === todo.id ? { ...x, done: !x.done } : x,
                    ),
                  );
                }}
                className={`grid h-3.5 w-3.5 shrink-0 place-items-center rounded border ${
                  todo.done
                    ? "bg-accent border-transparent text-black"
                    : "border-[var(--island-muted)]"
                }`}
              >
                {todo.done && <Check size={10} />}
              </button>
              <span
                className={`min-w-0 flex-1 truncate text-[11px] ${
                  todo.done ? "text-muted line-through" : ""
                }`}
              >
                {todo.text}
              </span>
              <button
                type="button"
                aria-label={t("assistant.todoRemove")}
                title={t("assistant.todoRemove")}
                onClick={(e) => {
                  e.stopPropagation();
                  setTodos((list) => list.filter((x) => x.id !== todo.id));
                }}
                className="text-muted opacity-0 group-hover:opacity-100 hover:text-[var(--island-fg)]"
              >
                <X size={12} />
              </button>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
