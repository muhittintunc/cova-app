<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" alt="Cova logosu">
</p>

<h1 align="center">Cova</h1>

<p align="center">
  Görev çubuğundan kafasını uzatan, gözleriyle fareni izleyen minik bir masaüstü asistanı.<br>
  Medya, hızlı not, pano, odak sayacı ve açık uygulamalar arasında geçiş tek bir küçük adada.
</p>

<p align="center">
  <a href="https://github.com/muhittintunc/cova-app/releases/latest"><b>⬇ Cova'yı indir (Windows 11)</b></a>
</p>

## Nasıl görünür

<table align="center">
  <tr>
    <td align="center"><img src="docs/ekran/ada-normal.jpg" width="360" alt="Cova: yeşil gözler, Chrome açık, Claude kullanımı yüzde 10"></td>
    <td align="center"><img src="docs/ekran/ada-limit-dolu.jpg" width="360" alt="Cova: kırmızı gözler, Claude kullanımı yüzde 100"></td>
  </tr>
  <tr>
    <td align="center"><sub>Her şey yolunda: yeşil gözler, öndeki uygulama ve Claude kullanımı</sub></td>
    <td align="center"><sub>Limit doldu: gözler kırmızıya döner</sub></td>
  </tr>
</table>

Cova görev çubuğunun hemen üstünde, yarım daire bir mağaradan bakan iki gözdür.
Gözler fareyi izler ve duruma göre renk değiştirir. Üzerine gelince ada açılır:
**Asistan**, **Uygulama**, **Medya**, **AI**, **Raf**, **Pano** ve **Sistem** sekmeleri tek yerde.

## Hızlı kurulum

1. [Son sürüm sayfasından](https://github.com/muhittintunc/cova-app/releases/latest)
   `Cova_..._x64-setup.exe` dosyasını indir ve çalıştır (yönetici izni istemez).
2. Windows **"Windows bilgisayarınızı korudu"** derse: **Ek bilgi > Yine de çalıştır**.
   Uygulama henüz kod imzası taşımadığı için bu uyarı normaldir.
3. Cova görev çubuğunun hemen üstünde belirir. Üzerine gel, açılsın.
4. Tüm özellikler için: **Ayarlar > Lisans > Tüm Pro özellikleri aç**.

---

Windows 11 için görev çubuğunun üst çizgisinden kafasını uzatan minik bir yaratık
(cova: koy, küçük mağara girintisi). Boştayken yalnızca ~64×16 px'lik simsiyah bir
kabartı ve içinden bakan iki gözdür. Medya, Claude kullanım limitleri ve hızlı
araçları (Drop Shelf, akıllı pano, hızlı not) bu küçük, canlı yüzeyde toplar;
Pomodoro kendi penceresinde, **Odak Stüdyosu**'ndadır. Üzerine gelince tabandan
yukarı doğru açılır; görev çubuğu boyunca sola ve sağa kaydırılabilir.

Tauri v2 (Rust) + React 19 + TypeScript + Tailwind v4 + Framer Motion ile yazılmıştır.
Tasarım kararlarının tamamı [`ARCHITECTURE.md`](ARCHITECTURE.md) içindedir.

> **Durum:** v0.1.0, satışa hazırlık sürümü (Adım 3/3). Kod Linux'ta mock
> platformla ve Windows CI'da derlenip test edilmiştir. Gerçek bir Windows
> masaüstünde elle denenmemiştir; kontrol listeleri `docs/` altındadır.
> `PRIVACY.md` ve `EULA.md` **taslaktır**; satıştan önce hukuki olarak gözden
> geçirilmelidir.

---

## İçindekiler

1. [Kurulum (kullanıcı)](#kurulum-kullanıcı)
2. [Tarayıcı uzantısını yükleme](#tarayıcı-uzantısını-yükleme)
3. [İlk açılış ve ayarlar](#ilk-açılış-ve-ayarlar)
4. [Global kısayollar](#global-kısayollar)
5. [Free ve Pro](#free-ve-pro)
6. [Sorun giderme ve geri bildirim](#sorun-giderme-ve-geri-bildirim)
7. [Kaynaktan derleme](#kaynaktan-derleme)
8. [Kalite kapıları](#kalite-kapıları)
9. [Sürüm paketleri, satış ayarları ve güncelleyici](#sürüm-paketleri-satış-ayarları-ve-güncelleyici)
10. [Geliştirici anahtarları](#geliştirici-anahtarları)
11. [Proje yapısı](#proje-yapısı)
12. [Gizlilik ve yasal belgeler](#gizlilik-ve-yasal-belgeler)

---

## Kurulum (kullanıcı)

Gereken: Windows 11 (22H2 veya sonrası) ve Microsoft Edge WebView2 (Windows 11'de
hazır gelir).

1. [Son sürüm sayfasını](https://github.com/muhittintunc/cova-app/releases/latest) aç.
2. Gereken dosyayı indir:
   - `Cova_0.1.0_x64-setup.exe`: NSIS kurulumu (yönetici izni istemez, önerilen)
   - `Cova_0.1.0_x64_tr-TR.msi` / `..._en-US.msi`: WiX kurulumu (kurumsal dağıtım için)
   - `cova-claude-bridge.zip`: tarayıcı uzantısı
3. `.exe` dosyasını çalıştır. Kurulumlar şu an kod imzası taşımadığı için
   Windows SmartScreen "Tanınmayan uygulama" uyarısı gösterebilir:
   **Ek bilgi > Yine de çalıştır**.
4. Cova açılınca ekranın altında, görev çubuğunun hemen üstünde belirir ve ilk
   açılış sihirbazı başlar.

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
`extensions/cova-claude-bridge/selectors.json` güncellenmelidir. Okuma sırayla
ilerleme çubukları, erişilebilirlik etiketleri, metin ve yapısal arama ile
denenir.

İsteğe bağlı olarak uzantı, imzalı bir `selectors.json` güncellemesini günde bir
kez indirebilir. Bu özellik varsayılan kapalıdır: yalnızca uzantı
`COVA_SELECTORS_URL` ve `COVA_SELECTORS_PUBKEY` ile derlenirse açılır pencerede
bir anahtar görünür ve kullanıcı açarsa çalışır. Zarf üretmek için
`extensions/cova-claude-bridge/scripts/sign-selectors.mjs` kullanılır
(ARCHITECTURE.md §27.6).

### Claude planı ve AI Kullanım Paneli

Ayarlar > AI'da planını seç (Claude Pro, Max 5x, Max 20x ya da özel bütçe);
köprü yokken Cova 5 saatlik yüzdeyi bu bütçeye göre `~%` olarak tahmin eder.
Hazır bütçeler Anthropic'in resmî rakamı değil, topluluk tahminidir. Tepsideki
**AI Kullanım Paneli** Claude Code geçmişini gün, hafta ve ay olarak, proje ve
model kırılımıyla ve API liste fiyatlarıyla tahmini maliyetle gösterir. %80,
%95 ve limit yenilenmesinde Windows bildirimi gelir (Ayarlar > AI'dan
kapatılabilir).

## İlk açılış ve ayarlar

İlk açılışta sihirbaz sırayla dil, tema, modüller ve hızlı not kısayolunu sorar,
ardından "İlk dosyanı yuvaya sürükle" adımında bir dosyayı ekranın altındaki
Cova'ya sürüklemeni bekler (Drop Shelf Pro'dur; Free'de adım bunu söyler ve
atlanabilir), son olarak tarayıcı köprüsünü anlatır. **Atla** her an çıkar; sihirbaz **Ayarlar > Hakkında >
İlk açılış sihirbazını yeniden aç** ile tekrar açılır.

Ayarlar Stüdyosu tepsideki Cova simgesinden (**Ayarlar…**) açılır. Bölümler:
Genel, Görünüm, Modüller, AI ve köprü, Raf, Sistem, Tam ekran, Pano, Hızlı not,
Kısayollar, Lisans, Hakkında. Her değişiklik anında kaydedilir. Tepsi simgesine
sol tıklamak adayı açar (ada kaybolursa güvenli kurtarma yolu).

**Ayarlar > Genel > Yedekleme** ayarları JSON olarak dışa aktarır ve şema
doğrulamasıyla geri yükler. Dışa aktarılan dosyada anahtar, belirteç, lisans ve
pano içeriği yoktur.

### Akıllı pano

Son kopyalananlar (Free'de 5, Pro'da sınırsız) ve sabitlenenler. Üstteki arama
kutusu anında süzer. Her öğede tek tıkla: **düz metin olarak kopyala**, **JSON
biçimlendir**, **BÜYÜK/küçük harf**, **fazla boşlukları temizle**.

### Yaratık

- **Boşta:** görev çubuğu çizgisinden yükselen siyah kabartı ve sıcak kırık beyaz
  iki göz. Gözler 6–10 saniyede bir kırpılır, imleç yaklaşınca ona bakar.
- **Müzik çalarken:** gözler albüm kapağının baskın renginde parlar, kabartının
  yanında 3 çubuklu mikro ses dalgası görünür.
- **Claude kullanımı:** %80 üstünde gözler kehribar, %95 üstünde kırmızı ve nefes alır.
- **Mikrofon açıkken:** gözün yanında minik kırmızı nokta (kamera: yeşil).
- **Dosya sürüklenince:** kabartının iki yanında patiler belirir, yuva açılır ve
  dosya rafa alınır.
- **Odak sürerken:** gözlerin çevresinde ince bir ilerleme halkası döner.

### Odak Stüdyosu

Tepsiden (**Odak Stüdyosu…**), açık adadaki zamanlayıcı düğmesinden veya Ayarlar
menüsünden açılan ayrı penceredir: 25/5, 50/10 ve özel süre, "Bu oturum" görev
etiketi, bugünkü ve bu haftaki toplam, son 7 günün grafiği. **Odak sırasında
Rahatsız Etmeyin** açıkken odak bloğu sürerken Cova'nın kendi bildirimleri ve
sesleri susar (odağın bitiş bildirimi yine gelir). Windows'un kendi Rahatsız
Etmeyin modu uygulamalarca belgelenmiş bir yolla açılamadığı için (Windows'un
odak oturumu API'si sınırlı erişimlidir) Stüdyo, Windows bildirim ayarlarını
tek tıkla açan bir bağlantı verir. Tamamlanan bloklar
`%APPDATA%\app.cova.desktop\focus-history.json` dosyasında son 60 gün tutulur.

### Konum

Cova varsayılan olarak ana monitörün alt kenarında, görev çubuğunun üstünde ve
ortada durur (ayar dosyasında `general.dockEdge: "bottom"`). Taşımak için
kabartının tepesindeki ince tutamaçtan tut (ya da
**Alt** basılıyken adanın herhangi bir yerinden) ve sola/sağa sürükle. Sol kenar,
orta ve sağ kenarda hafifçe mıknatıslanır; aradaki her noktaya da bırakılabilir.
Bırakılan konum `settings.json` içinde `general.horizontalOffset` (0 sol, 0,5 orta,
1 sağ) olarak kaydedilir ve bir sonraki açılışta aynı yerde başlar.

**Ayarlar > Genel**'den kenar (Alt / Üst) ve Sol / Orta / Sağ seçilebilir. Üst
kenarda eski "üst boşluk" ayarı geçerlidir. **Boştayken ince ışık çizgisine in**
açıkken boştaki ada kenarda ince bir ışık çizgisine dönüşür.

## Global kısayollar

Cova arka planda çalışırken her uygulamada geçerlidir. Hepsi **Ayarlar >
Kısayollar**'dan değiştirilebilir veya kapatılabilir; başka bir uygulamanın
kullandığı tuş "Kaydedilemedi" diye işaretlenir.

| Kısayol | İş |
|---|---|
| `Alt+Shift+Space` | Adayı aç / kapat |
| `Alt+Shift+V` | Akıllı Pano |
| `Alt+Shift+N` | Hızlı Not |
| `Alt+Shift+F` | Odak Stüdyosu |
| `Alt+Shift+P` | Medya oynat / duraklat |
| `Esc` | Açık paneli kapat (yalnızca ada açıkken) |
| `Alt` + sürükle | Adayı kenar boyunca taşı |

Pano veya not kapanınca klavye odağı önceki pencereye geri döner.

## Free ve Pro

İlk kurulumda **7 günlük Pro denemesi** başlar; kalan gün Ayarlar > Lisans'ta
görünür.

| Free | Pro |
|---|---|
| Medya (SMTC), ses/parlaklık HUD, gizlilik noktaları, batarya ve Bluetooth bildirimleri | Tarayıcı köprüsü (kesin kullanım) |
| Pomodoro (Odak Stüdyosu), Hızlı not | Anthropic Admin API |
| Drop Shelf (3 öğe), Akıllı pano (5 öğe) | Sınırsız raf ve pano (200 öğelik güvenlik tavanı) |
| 2 tema (Obsidian Dark, Pure OLED) | Tüm temalar, monitör seçimi |
| Yerel Claude CLI'dan tahmini kullanım, AI Kullanım Paneli | |

### Lisans (Polar)

Satın alınan anahtar **Ayarlar > Lisans > Lisans anahtarı** alanına girilir ve
[Polar](https://polar.sh)'da bu bilgisayar için etkinleştirilir. Lisans başına
cihaz sınırı Polar ürününde belirlenir (önerilen: 3) ve Lisans ekranında
gösterilir. Polar etkin cihaz sayısını vermediği için ekran "x / 3 kullanımda"
yerine yalnızca sınırı gösterir.

- **Doğrulama:** etkinleştirmede ve sonra günde bir kez sessizce. İnternet yoksa
  Pro, son başarılı doğrulamadan sonra **14 gün** açık kalır (ekranda tarih
  görünür). **Şimdi doğrula** düğmesi hemen dener.
- **Bu bilgisayardan lisansı kaldır:** etkinleştirmeyi Polar'da siler ve cihaz
  hakkını boşaltır; anahtar başka bir bilgisayarda kullanılabilir. İnternet
  yoksa hiçbir şey silinmez ve hata gösterilir.
- Anahtar Windows Credential Manager'da saklanır; ayar dosyasına yalnızca son 4
  karakteri yazılır. Polar'a anahtar, kuruluş kimliği ve "Cova · BİLGİSAYAR-ADI"
  etiketi gönderilir; başka bir şey gönderilmez.

Kilitli her özellik kartındaki **Pro'ya Geç** düğmesi, derlemede satın alma
sayfası verildiyse onu tarayıcıda açar ve Lisans ekranına götürür; verilmediyse
yalnızca Lisans ekranına götürür.

### Geliştirici kilidi (Dev Unlock)

**Ayarlar > Lisans > Tüm Pro özellikleri aç (geliştirici)** tek tıkla tüm Pro
özellikleri açar. Görünürlüğü derlemeye bağlıdır:

| Derleme | Dev Unlock |
|---|---|
| `npm run tauri dev` (hata ayıklama) | Görünür |
| `release-windows.yml` satış paketleri (`cova-windows-installers`) | **Gizli** (varsayılan `hide-dev-unlock`) |
| `ci.yml` kişisel test paketi (`cova-windows-test`) | Görünür (`--features dev-unlock`) |
| Elle `npx tauri build` | Gizli; açmak için `--features dev-unlock` |

Sürüm derlemesinde açıkken lisans ekranında "Owner/Dev" rozeti görünür.

Kilit Rust tarafında uygulanır: kilitli bir özelliğin komutu `pro_required`
hatasıyla reddedilir. Pro kapanınca Pro ayarları kapalı olarak kaydedilir. Pro
yeniden açılınca yalnızca varsayılanı açık olup Free sürüm yüzünden kendiliğinden
kapatılmış olanlar (akıllı pano, Drop Shelf) geri açılır; köprü gibi senin açtığın
ya da kendin kapattığın ayarlar olduğu gibi kalır.

## Sorun giderme ve geri bildirim

- Günlükler `%LOCALAPPDATA%\Cova\logs\` altında günlük döner dosyalardadır.
  API anahtarları, köprü belirteci, lisans anahtarı ve pano içerikleri maskelenir.
- **Ayarlar > Hakkında > Tanılama Paketini Dışa Aktar**: maskelenmiş ayarlar ve
  son 3 günün günlüklerini tek `.zip` yapar (İndirilenler'e).
- **Sorun Bildir / Geri Bildirim**: derlemede verilen destek adresini
  (`COVA_SUPPORT_URL`, web sayfası veya e-posta) açar. Adres verilmediyse düğme
  kapalıdır ve bunu söyler. Cova hiçbir şeyi kendisi göndermez.
- Ada görünmüyorsa tepsi simgesine sol tıkla.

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
npx tauri build --no-bundle       # target/release/cova.exe (Dev Unlock gizli)
npx tauri build --no-bundle --features dev-unlock   # kişisel test: Dev Unlock görünür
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

## Sürüm paketleri, satış ayarları ve güncelleyici

`.github/workflows/release-windows.yml` `.msi` ve `.exe` kurulumlarını üretir.

- **Elle:** Actions > release-windows > Run workflow. "Geliştirici kilidini
  gizle" kutusu varsayılan işaretlidir (satış için öyle bırak).
- **Etiketle:** `git tag v0.1.0 && git push origin v0.1.0`. Paketlerle birlikte
  **taslak** bir GitHub sürümü açılır; yayımlamak elle yapılır.

İsteğe bağlı depo ayarları (Settings > Secrets and variables > Actions):

| Ad | Tür | Ne işe yarar |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY`, `..._PASSWORD` | Secret | Güncelleyici imzası (`.sig`). Üretmek için: `npx tauri signer generate -w cova-updater.key` |
| `COVA_UPDATER_PUBKEY` | Variable | Yukarıdaki anahtarın açık kısmı; uygulamaya gömülür |
| `COVA_UPDATER_ENDPOINT` | Variable | `latest.json` adresi (https). Sunucu seçimi K11 kararına bağlı |
| `COVA_DEV_PUBKEY` | Variable | `COVA-DEV-` anahtarlarını doğrulayan açık anahtar |
| `COVA_POLAR_ORG_ID` | Variable | Polar kuruluş kimliği (UUID). Yoksa satın alınan lisans etkinleştirilemez |
| `COVA_POLAR_BENEFIT_ID` | Variable | İsteğe bağlı: yalnızca bu "License Key" avantajının anahtarları kabul edilir |
| `COVA_POLAR_SANDBOX` | Variable | `1` ise Polar'ın deneme (sandbox) ucu kullanılır |
| `COVA_PURCHASE_URL` | Variable | "Pro'ya Geç" satın alma sayfası (`https://`) |
| `COVA_SUPPORT_URL` | Variable | "Sorun Bildir" adresi (`https://` veya `mailto:`) |

Aynı değişkenler yerel derlemede ortam değişkeni olarak verilebilir
(`$env:COVA_POLAR_ORG_ID="..."`, ardından `npx tauri build`). Uygulama adres
uydurmaz: verilmeyen bağlantı arayüzde "tanımlı değil" olarak görünür.

**Satıştan önce Polar'da:** bir ürün oluştur, ona **License Key** avantajı ekle
(etkinleştirme sınırı 3), kuruluş kimliğini ve isteğe bağlı avantaj kimliğini
yukarıdaki değişkenlere yaz. Polar'ın lisans uçları gizli anahtar istemez;
uygulamaya hiçbir gizli değer gömülmez.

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
                   Ayarlar Stüdyosu (settings/), Odak Stüdyosu (focus/)
extensions/cova-claude-bridge/   Manifest V3 uzantısı
scripts/           measure-windows.ps1, dev-key.mjs, make-icons.py (yaratık logosundan
                   tüm ikonları üretir; Pillow gerekir)
docs/              Faz faz Windows elle kontrol listeleri
PRIVACY.md, EULA.md  Gizlilik politikası ve son kullanıcı lisans sözleşmesi (TASLAK)
```

## Gizlilik ve yasal belgeler

- Cova hiçbir telemetri göndermez. Ağ erişimi yalnızca şu durumlarda vardır:
  satın alınan lisansın Polar'da etkinleştirilmesi ve günlük doğrulaması,
  Anthropic Admin API (kullanıcı anahtar girerse; anahtar kasada) ve güncelleyici
  (yapılandırılmışsa).
- Tarayıcı köprüsü yalnızca `127.0.0.1` üzerinde, yalnızca açıkken dinler;
  oturum belirtecinin yalnızca SHA-256 özeti saklanır.
- Pano geçmişi bellekte tutulur; yalnızca sabitlenen öğeler DPAPI ile şifreli
  diske yazılır. Parola yöneticileri ve Windows'un "geçmişe alma" işaretli
  içerikleri kaydedilmez.
- Ayrıntı: [`PRIVACY.md`](PRIVACY.md). Kullanım koşulları:
  [`EULA.md`](EULA.md). **İkisi de taslaktır**; satıştan önce bir hukukçuya
  gözden geçirtilmelidir.
