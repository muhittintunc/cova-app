/**
 * Kullanım sayfasında seçici eşleşmemesini ne zaman bildireceğimize karar verir.
 *
 * claude.ai tek sayfalık bir uygulama; sayfa açılınca içerik birkaç saniye
 * sonra gelir. Bu yüzden boş okuma hemen bildirilmez: sayfa en az
 * `MISS_GRACE_MS` boyunca açık kalıp hâlâ hiçbir pencere okunamıyorsa bildirilir.
 * Saf bir sınıftır; zaman dışarıdan verilir, böylece test edilir.
 */
export const MISS_GRACE_MS = 8_000;

export type MissDecision =
  /** Okuma başarılı ya da kullanım sayfasında değiliz: bildirilecek bir şey yok. */
  | { kind: "ok" }
  /** Boş okuma, ama bekleme süresi dolmadı: `afterMs` sonra yeniden okuyun. */
  | { kind: "wait"; afterMs: number }
  /** Bekleme süresi doldu ve hâlâ boş: Cova'ya bildirin. */
  | { kind: "report" };

export class MissGate {
  private emptySince: number | null = null;

  /** Kullanım sayfasından çıkıldı: sayaç sıfırlanır. */
  leftPage(): void {
    this.emptySince = null;
  }

  /** Bir okumanın sonucunu verin (`found`: en az bir pencere okundu mu). */
  observe(found: boolean, now: number): MissDecision {
    if (found) {
      this.emptySince = null;
      return { kind: "ok" };
    }
    this.emptySince ??= now;
    const elapsed = now - this.emptySince;
    if (elapsed >= MISS_GRACE_MS) return { kind: "report" };
    return { kind: "wait", afterMs: MISS_GRACE_MS - elapsed };
  }
}
