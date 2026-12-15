/**
 * Rust ile konuşan katman. Uygulamada Tauri kullanılır; testlerde sahte bir taşıyıcı
 * enjekte edilir. Böylece bileşenler doğrudan `@tauri-apps/api` görmez.
 */
import {
  convertFileSrc,
  invoke as tauriInvoke,
  isTauri,
} from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";

export type Unlisten = () => void;

export interface Transport {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  // Yük tipi olay adına bağlıdır; çağıran (`events.ts`) tipi bilir.
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-type-parameters
  listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten>;
}

export const tauriTransport: Transport = {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) =>
    tauriInvoke<T>(cmd, args),
  // Yük tipi olay adına bağlıdır; çağıran (`events.ts`) tipi bilir.
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-type-parameters
  listen: <T>(event: string, handler: (payload: T) => void) =>
    tauriListen<T>(event, (e) => {
      handler(e.payload);
    }),
};

let current: Transport = tauriTransport;

export function transport(): Transport {
  return current;
}

/** Testler ve önizleme için taşıyıcıyı değiştirir. */
export function setTransport(t: Transport): void {
  current = t;
}

/** Tauri penceresinde mi çalışıyoruz (düz tarayıcıda değil). */
export function insideTauri(): boolean {
  return isTauri();
}

/**
 * Rust'un önbelleğe yazdığı yerel dosya yolunu (`%LOCALAPPDATA%\\Cova\\cache\\artwork\\…`)
 * web görünümünün açabileceği `asset:` adresine çevirir. Tauri dışında (testler,
 * düz tarayıcı) değer olduğu gibi döner.
 */
export function assetUrl(path: string): string {
  return insideTauri() ? convertFileSrc(path) : path;
}
