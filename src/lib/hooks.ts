import { useEffect, useState } from "react";

/** Belirli aralıkla yenilenen "şimdi" (ms). `enabled` kapalıyken zamanlayıcı çalışmaz. */
export function useNow(intervalMs: number, enabled = true): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!enabled) return;
    const id = window.setInterval(() => {
      setNow(Date.now());
    }, intervalMs);
    return () => {
      window.clearInterval(id);
    };
  }, [intervalMs, enabled]);
  return now;
}
