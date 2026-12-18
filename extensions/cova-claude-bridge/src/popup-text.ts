/** Açılır pencere metinleri (TR/EN, tarayıcı diline göre). */
const tr = {
  unpaired: "Eşleştirilmedi",
  pairing: "Cova ile eşleştiriliyor…",
  connecting: "Cova'ya bağlanıyor…",
  connected: "Cova'ya bağlı (port {port})",
  offline: "Cova bulunamadı, yeniden deneniyor",
  pair: "Eşleştir",
  pairHint:
    "Cova > AI ayarları > Tarayıcı köprüsü > Eşleştir'deki 8 karakterlik kodu girin.",
  badCode: "Kod 8 karakter olmalı (harf ve rakam).",
  openUsage: "Kullanım sayfasını aç",
  unpair: "Eşleştirmeyi kaldır",
  lastSent: "Son gönderim: {time}",
  nothingYet: "Henüz kullanım okunmadı. Kullanım sayfasını açın.",
  claudeTabs: "{n} claude.ai sekmesi açık",
  selectorMiss:
    "Kullanım sayfası okunamadı: seçiciler (v{version}) eşleşmedi. Cova'ya bildirildi.",
  privacy: "Veriler yalnızca bu bilgisayardaki Cova'ya (127.0.0.1) gider.",
  remoteLabel: "Seçici güncellemelerini otomatik al (imzalı)",
  remoteInfo: "Seçiciler v{version}",
  remoteChecked: "son denetim {time}: {result}",
  remoteResults: {
    updated: "güncellendi",
    not_newer: "güncel",
    unreachable: "sunucuya ulaşılamadı",
    bad_signature: "imza geçersiz, yok sayıldı",
    bad_envelope: "dosya bozuk, yok sayıldı",
    bad_selectors: "dosya bozuk, yok sayıldı",
    unsupported_crypto: "tarayıcı imzayı doğrulayamıyor",
  } as Record<string, string>,
  errors: {
    pair_wrong: "Kod yanlış. Cova'daki kodu kontrol edin.",
    pair_expired: "Kodun süresi doldu. Cova'da yeni kod alın.",
    pair_locked: "Çok fazla yanlış deneme. Cova'da yeni kod alın.",
    not_pairing: "Önce Cova'da Eşleştir'e basın.",
    bad_token: "Cova eşleştirmeyi kaldırmış. Yeniden eşleştirin.",
    cova_not_found: "Cova bulunamadı. Uygulama açık ve köprü açık mı?",
    unknown: "Cova bir hata bildirdi: {code}",
  } as Record<string, string>,
};

const en: typeof tr = {
  unpaired: "Not paired",
  pairing: "Pairing with Cova…",
  connecting: "Connecting to Cova…",
  connected: "Connected to Cova (port {port})",
  offline: "Cova not found, retrying",
  pair: "Pair",
  pairHint:
    "Enter the 8-character code from Cova > AI settings > Browser bridge > Pair.",
  badCode: "The code must be 8 characters (letters and digits).",
  openUsage: "Open usage page",
  unpair: "Unpair",
  lastSent: "Last sent: {time}",
  nothingYet: "No usage read yet. Open the usage page.",
  claudeTabs: "{n} claude.ai tab(s) open",
  selectorMiss:
    "Couldn't read the usage page: selectors (v{version}) didn't match. Cova was told.",
  privacy: "Data only goes to Cova on this computer (127.0.0.1).",
  remoteLabel: "Get selector updates automatically (signed)",
  remoteInfo: "Selectors v{version}",
  remoteChecked: "last check {time}: {result}",
  remoteResults: {
    updated: "updated",
    not_newer: "up to date",
    unreachable: "server unreachable",
    bad_signature: "invalid signature, ignored",
    bad_envelope: "broken file, ignored",
    bad_selectors: "broken file, ignored",
    unsupported_crypto: "browser can't verify the signature",
  },
  errors: {
    pair_wrong: "Wrong code. Check the code in Cova.",
    pair_expired: "The code expired. Get a new one in Cova.",
    pair_locked: "Too many wrong attempts. Get a new code in Cova.",
    not_pairing: "Press Pair in Cova first.",
    bad_token: "Cova removed the pairing. Pair again.",
    cova_not_found: "Cova not found. Is the app running with the bridge on?",
    unknown: "Cova reported an error: {code}",
  },
};

export type PopupText = typeof tr;

export function popupText(lang: string): PopupText {
  return lang.toLowerCase().startsWith("tr") ? tr : en;
}

export function fill(s: string, vars: Record<string, string | number>): string {
  return s.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? ""));
}
