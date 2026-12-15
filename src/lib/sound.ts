/**
 * Pomodoro bitince çalan kısa, yumuşak iki notalı uyarı (Web Audio). Ses dosyası
 * yoktur; ortamda Web Audio yoksa (testler) sessizce geçer.
 */
export function playChime(): void {
  const Ctx = (
    globalThis as { AudioContext?: new () => AudioContext }
  ).AudioContext;
  if (Ctx === undefined) return;
  try {
    const ctx = new Ctx();
    const notes = [880, 1318.5];
    notes.forEach((freq, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      const start = ctx.currentTime + i * 0.18;
      osc.type = "sine";
      osc.frequency.value = freq;
      gain.gain.setValueAtTime(0.0001, start);
      gain.gain.exponentialRampToValueAtTime(0.18, start + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.45);
      osc.connect(gain).connect(ctx.destination);
      osc.start(start);
      osc.stop(start + 0.5);
    });
    window.setTimeout(() => void ctx.close(), 1200);
  } catch {
    // Ses çalınamazsa bildirim kapsülü yine görünür.
  }
}
