# Cova

Windows 11 için ekranın altında, görev çubuğunun hemen üstünde oturan minik bir
"mağara" (cova: koy, küçük mağara girintisi). Medya, sistem durumu, Claude kullanım
limitleri ve üretkenlik araçlarını (Drop Shelf, Pomodoro, akıllı pano, hızlı not)
tek bir küçük, canlı yüzeyde toplar. Üzerine gelince tabandan yukarı doğru açılır;
alt kenar boyunca sola ve sağa kaydırılabilir.

Tauri v2 (Rust) + React 19 + TypeScript + Tailwind v4 + Framer Motion ile yazılmıştır.
Tasarım kararlarının tamamı [`ARCHITECTURE.md`](ARCHITECTURE.md) içindedir.

> **Durum:** Faz 5 + alt kenar mağara tasarımı (v0.1.0). Kod Linux'ta mock platformla ve Windows CI'da
> derlenip test edilmiştir. Gerçek bir Windows masaüstünde elle denenmemiştir;
> kontrol listeleri `docs/` altındadır.

---

## İçindekiler

1. [Kurulum (kullanıcı)](#kurulum-kullanıcı)
2. [Tarayıcı uzantısını yükleme](#tarayıcı-uzantısını-yükleme)
3. [İlk açılış ve ayarlar](#ilk-açılış-ve-ayarlar)
4. [Free ve Pro](#free-ve-pro)
5. [Kaynaktan derleme](#kaynaktan-derleme)
6. [Kalite kapıları](#kalite-kapıları)
7. [Sürüm paketleri ve güncelleyici](#sürüm-paketleri-ve-güncelleyici)
8. [Geliştirici anahtarları](#geliştirici-anahtarları)
9. [Proje yapısı](#proje-yapısı)
10. [Gizlilik](#gizlilik)

---

## Kurulum (kullanıcı)

Gereken: Windows 11 (22H2 veya sonrası) ve Microsoft Edge WebView2 (Windows 11'de
hazır gelir).

1. GitHub'da **Actions > release-windows** iş akışının son çalışmasını aç.
2. `cova-windows-installers` artifact'ını indir ve zip'i aç. İçinde:
   - `Cova_0.1.0_x64-setup.exe`: NSIS kurulumu (yönetici izni istemez, önerilen)
   - `Cova_0.1.0_x64_tr-TR.msi` / `..._en-US.msi`: WiX kurulumu (kurumsal dağıtım için)
   - `cova-claude-bridge.zip`: tarayıcı uzantısı
3. `.exe` dosyasını çalıştır. Kurulumlar şu an kod imzası taşımadığı için
   Windows SmartScreen "Tanınmayan uygulama" uyarısı gösterebilir:
   **Ek bilgi > Yine de çalıştır**.
4. Cova açılınca ekranın üstünde ada belirir ve ilk açılış sihirbazı başlar.

Kaldırmak için: **Ayarlar > Uygulamalar > Cova > Kaldır**. Ayarlar
`%APPDATA%\app.cova.desktop\`, önbellek `%LOCALAPPDATA%\Cova\` altında kalır;
temiz kaldırma için bu iki klasörü de silebilirsin.

## Tarayıcı uzantısını yükleme

Uzantı, claude.ai'deki **kesin** kullanım yüzdesini Cova'ya iletir. Uzantı olmadan
Cova yalnızca yerel Claude CLI günlüklerinden **tahmini** bir değer gösterir.
Uzantı yalnızca `claude.ai` sayfasını okur ve veriyi yalnızca bu bilgisayardaki
Cova'ya (`127.0.0.1`, port 47631–47635) gönderir.

Chrome veya Edge (Manifest V3):

1. `cova-claude-bridge.zip` dosyasını bir klasöre aç (ya da kaynaktan derlediysen
   `extensions/cova-claude-bridge/dist/` klasörünü kullan).
2. Tarayıcıda `chrome://extensions` (Edge'de `edge://extensions`) sayfasını aç.
3. Sağ üstte **Geliştirici modu**nu aç.
4. **Paketlenmemiş öğe yükle** ile açtığın klasörü seç.
5. Cova'da **Ayarlar > AI ve köprü > Tarayıcı köprüsü**nü aç. 8 karakterlik bir
   eşleştirme kodu çıkar (5 dakika geçerli).
6. Uzantı simgesine tıkla, kodu gir. Eşleşme bir kez yapılır.
7. claude.ai'de bir sohbet aç. Ada birkaç saniye içinde kesin yüzdeyi gösterir.

Sayfa yapısı değiştiyse uzantı Cova'ya "seçici eşleşmedi" (`selector_miss`)
bildirir ve AI panelinde bir uyarı görünür. O durumda
`extensions/cova-claude-bridge/selectors.json` güncellenmelidir.

## İlk açılış ve ayarlar

İlk açılışta sihirbaz sırayla dil, tema, modüller, hızlı not kısayolu ve tarayıcı
köprüsünü sorar. **Atla** her an çıkar; sihirbaz **Ayarlar > Hakkında >
İlk açılış sihirbazını yeniden aç** ile tekrar açılır.

Ayarlar Stüdyosu tepsideki Cova simgesinden (**Ayarlar…**) açılır. Bölümler:
Genel, Görünüm, Modüller, AI ve köprü, Raf, Sistem, Tam ekran, Odak, Pano, Hızlı
not, Lisans, Hakkında. Her değişiklik anında kaydedilir.

### Konum

Cova varsayılan olarak ana monitörün alt kenarında, görev çubuğunun üstünde ve
ortada durur. Taşımak için kemerin tepesindeki ince tutamaçtan tut (ya da
**Alt** basılıyken adanın herhangi bir yerinden) ve sola/sağa sürükle. Sol kenar,
orta ve sağ kenarda hafifçe mıknatıslanır; aradaki her noktaya da bırakılabilir.
Bırakılan konum kaydedilir ve bir sonraki açılışta aynı yerde başlar.

**Ayarlar > Genel**'den kenar (Alt / Üst) ve Sol / Orta / Sağ seçilebilir. Üst
kenarda eski "üst boşluk" ayarı geçerlidir. **Boştayken ince ışık çizgisine in**
açıkken boştaki ada kenarda ince bir ışık çizgisine dönüşür.

Varsayılan kısayollar:

| Kısayol | İş |
|---|---|
| `Alt+Shift+N` | Hızlı notu aç/kapat (Ayarlar > Hızlı not'tan değişir) |
| `Esc` | Açık paneli kapat |
| `Alt` + sürükle | Adayı kenar boyunca taşı |

## Free ve Pro

| Free | Pro |
|---|---|
| Medya (SMTC), ses/parlaklık HUD, gizlilik noktaları, batarya ve Bluetooth bildirimleri | Tarayıcı köprüsü (kesin kullanım) |
| Pomodoro, Hızlı not | Anthropic Admin API |
| 2 tema (Obsidian Dark, Pure OLED) | Drop Shelf, Akıllı pano |
| Yerel Claude CLI'dan tahmini kullanım | Tüm temalar, monitör seçimi |

Satın alma henüz yok (Lemon Squeezy arayüzü hazır, bağlı değil). Kişisel ve
geliştirme kullanımı için **Ayarlar > Lisans > Tüm Pro özellikleri aç
(geliştirici)** tek tıkla tüm Pro özellikleri açar. Sürüm derlemesinde bu açıkken
lisans ekranında "Owner/Dev" rozeti görünür. Satışa çıkacak derlemede bu düğme
`--features hide-dev-unlock` ile gizlenir.

Kilit Rust tarafında uygulanır: kilitli bir özelliğin komutu `pro_required`
hatasıyla reddedilir. Pro kapanınca Pro ayarları kapalı olarak kaydedilir; kilit
yeniden açılınca kendiliğinden açılmazlar.

## Kaynaktan derleme

### Gerekenler

- Rust stable (rustup; `rust-toolchain.toml` sürümü seçer)
- Node.js 22 ve npm
- Windows'ta: Visual Studio 2022 Build Tools ("Desktop development with C++"), WebView2
- Linux'ta (yalnızca mock ile geliştirme için):
  `libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`

### Komutlar

```powershell
npm ci
npm run tauri dev                 # geliştirme: sıcak yeniden yükleme
npx tauri build --no-bundle       # target/release/cova.exe
npx tauri build --bundles nsis,msi   # kurulum paketleri: target/release/bundle/
npm run build:extension           # extensions/cova-claude-bridge/dist/
```

`COVA_MOCK=1` ortam değişkeni Windows'ta da gerçek API'ler yerine mock platformu
kullanır (senaryo: Ayarlar > Hakkında > Geliştirici senaryosu, demo verisi açıkken).

### Tip üretimi

Rust tipleri `ts-rs` ile `src/ipc/bindings/` altına üretilir:

```bash
cargo test -p cova-core --lib -- export_bindings
# Varsayılan ayar fikstürü (tests/fixtures/default-settings.json):
COVA_UPDATE_FIXTURES=1 cargo test -p cova-core --lib default_settings_fixture
```

## Kalite kapıları

Her değişiklikte ve CI'da (`.github/workflows/ci.yml`) çalışır:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p cova-core -p cova-platform -p cova-bridge --all-targets --target x86_64-pc-windows-msvc
npm run typecheck
npm run lint
npm run test
npm run build
```

CI'da üç iş vardır: arayüz, Linux (Rust + Windows hedefi `check`) ve Windows
(clippy, test, release derleme, boş durum ölçümü). Windows işi `cova-windows-test`
adlı bir artifact yükler: `cova.exe` + derlenmiş uzantı (kurulumsuz deneme için).

## Sürüm paketleri ve güncelleyici

`.github/workflows/release-windows.yml` `.msi` ve `.exe` kurulumlarını üretir.

- **Elle:** Actions > release-windows > Run workflow. İsteğe bağlı olarak
  "geliştirici kilidini gizle" seçilebilir.
- **Etiketle:** `git tag v0.1.0 && git push origin v0.1.0`. Paketlerle birlikte
  **taslak** bir GitHub sürümü açılır; yayımlamak elle yapılır.

İsteğe bağlı depo ayarları (Settings > Secrets and variables > Actions):

| Ad | Tür | Ne işe yarar |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY`, `..._PASSWORD` | Secret | Güncelleyici imzası (`.sig`). Üretmek için: `npx tauri signer generate -w cova-updater.key` |
| `COVA_UPDATER_PUBKEY` | Variable | Yukarıdaki anahtarın açık kısmı; uygulamaya gömülür |
| `COVA_UPDATER_ENDPOINT` | Variable | `latest.json` adresi (https). Sunucu seçimi K11 kararına bağlı |
| `COVA_DEV_PUBKEY` | Variable | `COVA-DEV-` anahtarlarını doğrulayan açık anahtar |

Bunlar yoksa paketler yine üretilir; güncelleyici "yapılandırılmamış" olarak
kalır ve hiçbir ağ çağrısı yapmaz. Yapılandırılınca Cova haftada bir denetler
(Ayarlar > Hakkında'dan kapatılabilir) ve yalnızca kullanıcı onaylayınca kurar.

## Geliştirici anahtarları

`COVA-DEV-` anahtarları Ed25519 ile imzalanır. Araç: `scripts/dev-key.mjs`
(bağımlılık yok).

```bash
# 1) Bir kez: anahtar çifti üret. Tohum dosyası GİZLİDİR, depoya koyma.
node scripts/dev-key.mjs keygen ~/cova-dev-seed.txt
#    Çıktıdaki COVA_DEV_PUBKEY değerini depo değişkeni olarak ekle.

# 2) Anahtar imzala (gün verilmezse süresiz)
node scripts/dev-key.mjs sign ~/cova-dev-seed.txt "Ad Soyad" 365

# Hata ayıklama derlemeleri için gömülü test anahtarı (sürümde çalışmaz)
node scripts/dev-key.mjs sign --test "Test"
```

Anahtar **Ayarlar > Lisans > Lisans anahtarı** alanına girilir ve işletim
sisteminin kasasında (Windows Credential Manager) saklanır; ayar dosyasına
yalnızca son 4 karakteri yazılır.

## Proje yapısı

```
crates/
  cova-core/       Platformdan bağımsız kurallar: ada durum makinesi, ayarlar + göçler,
                   AI birleştirici, lisans, renk motoru, raf/pano/odak mantığı
  cova-platform/   Platform trait'leri; windows/ (SMTC, Core Audio, DPAPI, OLE, ...)
                   ve mock/ (Linux ve testler için senaryo motoru)
  cova-bridge/     127.0.0.1 WebSocket sunucusu (eşleştirme, belirteç, hız sınırı)
src-tauri/         Tauri kabuğu: pencereler, komutlar, tepsi, lisans, güncelleyici
src/               React arayüzü: ada (app/, components/, modules/) ve
                   Ayarlar Stüdyosu (settings/)
extensions/cova-claude-bridge/   Manifest V3 uzantısı
scripts/           measure-windows.ps1, dev-key.mjs, make-icons.py (mağara logosundan
                   tüm ikonları üretir; Pillow gerekir)
docs/              Faz faz Windows elle kontrol listeleri
```

## Gizlilik

- Cova hiçbir telemetri göndermez. Ağ erişimi yalnızca kullanıcı açarsa vardır:
  Anthropic Admin API (anahtar kasada) ve güncelleyici (yapılandırılmışsa).
- Tarayıcı köprüsü yalnızca `127.0.0.1` üzerinde, yalnızca açıkken dinler;
  oturum belirtecinin yalnızca SHA-256 özeti saklanır.
- Pano geçmişi bellekte tutulur; yalnızca sabitlenen öğeler DPAPI ile şifreli
  diske yazılır. Parola yöneticileri ve Windows'un "geçmişe alma" işaretli
  içerikleri kaydedilmez.
