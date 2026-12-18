/**
 * Uzantının kullandığı Chrome API'lerinin küçük, elle yazılmış tanımı.
 * (@types/chrome yerine; yalnızca burada kullanılan yüzey.)
 */
/** Derleme anında `build.mjs` gömer; boşsa uzak seçici güncellemesi yoktur. */
declare const __COVA_SELECTORS_URL__: string;
declare const __COVA_SELECTORS_PUBKEY__: string;

declare namespace chrome {
  namespace runtime {
    interface MessageSender {
      tab?: tabs.Tab;
    }
    const id: string;
    function getManifest(): { version: string };
    function sendMessage<T = unknown>(message: unknown): Promise<T>;
    const onMessage: {
      addListener(
        cb: (
          message: unknown,
          sender: MessageSender,
          sendResponse: (response?: unknown) => void,
        ) => boolean | undefined,
      ): void;
    };
    const onInstalled: { addListener(cb: () => void): void };
    const onStartup: { addListener(cb: () => void): void };
  }
  namespace storage {
    const local: {
      get(keys: string[]): Promise<Record<string, unknown>>;
      set(items: Record<string, unknown>): Promise<void>;
      remove(keys: string[]): Promise<void>;
    };
  }
  namespace alarms {
    interface Alarm {
      name: string;
    }
    function create(
      name: string,
      info: { periodInMinutes?: number; delayInMinutes?: number },
    ): Promise<void>;
    const onAlarm: { addListener(cb: (alarm: Alarm) => void): void };
  }
  namespace tabs {
    interface Tab {
      id?: number;
      url?: string;
    }
    function query(info: { url?: string | string[] }): Promise<Tab[]>;
    function sendMessage(tabId: number, message: unknown): Promise<unknown>;
    function create(props: { url: string }): Promise<Tab>;
    const onRemoved: { addListener(cb: (tabId: number) => void): void };
  }
}
