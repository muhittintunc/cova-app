# Cova — Mimari Tasarım (Faz 0)

> **Durum:** Onaylandı (15 Aralık 2026, K1–K16 ve 3 ek; bkz. §15.1) · **Kapsam:** Mimari referans; Faz 1'den itibaren kodla birlikte güncellenir
>
> Ürün: **Cova** · Repo: `cova-app` · Bundle ID: `app.cova.desktop` · Hedef: Windows 11 (Windows 10 22H2 "en iyi çaba")

Bu belge Cova'nın klasör yapısını, Rust trait sınırlarını, frontend bileşen hiyerarşisini, IPC sözleşmesini, veri akışlarını ve fazlara bölünmüş iş planını tanımlar. Kod tanımlayıcıları, dosya yolları ve tip adları İngilizcedir; açıklamalar Türkçedir.

Belgenin en önemli kısmı **§14 Riskler ve §15 Onay Bekleyen Kararlar** bölümleridir. Orada, spesifikasyondaki bazı hedeflerin Windows'un gerçekleri karşısında nasıl karşılanacağını dürüstçe yazdım. Faz 1'e geçmeden önce bu kararların onaylanması gerekiyor.

---

## İçindekiler

1. Mimari ilkeler
2. Teknoloji yığını ve sürüm politikası
3. Repo ve klasör yapısı
4. Rust katmanları ve crate sınırları
5. `platform/` katmanı: trait'ler, Windows ve mock uygulamaları
6. Çekirdek (core): olay merkezi, modül kayıt defteri, aktivite hakemi
7. Pencere ve etkileşim modeli (Idle / Compact / Expanded)
8. Modül tasarımları (A–E)
9. Tarayıcı köprüsü: WebSocket protokolü ve uzantı
10. Frontend mimarisi: bileşenler, Zustand store'ları, animasyon
11. IPC sözleşmesi: komutlar ve olaylar
12. Ayarlar, gizli anahtarlar, i18n, lisans/feature-flag, güncelleyici
13. Veri akış şemaları
14. Riskler ve Windows gerçekleri
15. Kararlar (onaylandı)
16. Performans bütçesi
17. Test stratejisi ve kalite kapıları
18. CI/CD planı
19. Faz planı
20. Uygulama notları: Faz 1

---

## 1. Mimari ilkeler

1. **İnce Rust çekirdeği, ince arayüz.** İş mantığı (öncelik hakemliği, AI kullanım birleştirme, Pomodoro zamanlayıcı, pano filtresi) Tauri'den bağımsız, saf Rust crate'inde (`cova-core`) yaşar. Böylece Linux'ta WebKitGTK kurulmadan bile `cargo test` çalışır.
2. **Platform izolasyonu.** Windows'a özgü her çağrı `cova-platform` crate'indeki `windows/` alt modülünde, `#[cfg(target_os = "windows")]` arkasındadır. Geri kalan her şey yalnızca trait'leri görür.
3. **Mock birinci sınıf vatandaştır.** `platform/mock.rs` aynı trait'leri uygular ve canlı, gerçekçi veri üretir. Linux'ta varsayılan budur; Windows'ta da `COVA_MOCK=1` veya Ayarlar > Geliştirici > "Demo modu" ile açılabilir (mağaza ekran görüntüleri ve satış demoları için faydalı).
4. **Olay güdümlü, yoklama (polling) en aza indirilmiş.** Windows olay kaynakları (SMTC olayları, `IAudioEndpointVolumeCallback`, `SetWinEventHook`, `AddClipboardFormatListener`, WMI olayları) tercih edilir. Yoklama yalnızca kaçınılmaz yerlerde ve uyarlanabilir hızla yapılır.
5. **Yerel öncelikli (local-first).** Hiçbir kullanıcı verisi üçüncü taraf sunucuya gitmez. İstisnalar açıkça isteğe bağlıdır ve kullanıcı açar: Anthropic Admin API çağrısı (kullanıcının kendi anahtarıyla), lisans doğrulaması, güncelleme kontrolü. Bu üçü §12'de ayrıca işaretlendi.
6. **Görünen her öğe çalışır.** Spesifikasyondaki "TODO yok, boş buton yok" kuralı mimariye şöyle yansır: bir modül bir yeteneği o platformda sağlayamıyorsa (`Capability::Unsupported`), arayüz o kontrolü **göstermez**; yarım çalışan buton yerine yokluk tercih edilir.
7. **Hata yönetimi.** Rust'ta `thiserror` ile crate başına hata tipleri, uygulama sınırında `anyhow`. `unwrap()` / `expect()` workspace lint'iyle yasak (`clippy::unwrap_used = "deny"`, `clippy::expect_used = "deny"`). TypeScript'te `strict: true`, `noUncheckedIndexedAccess: true`, ESLint `no-explicit-any: error`.

---

## 2. Teknoloji yığını ve sürüm politikası

| Katman | Seçim | Not |
|---|---|---|
| Masaüstü kabuk | Tauri v2 (stable) | Windows'ta WebView2, Linux'ta WebKitGTK 4.1 |
| Backend | Rust (stable, MSRV Faz 1'de sabitlenir) | `tokio`, `serde`, `thiserror`, `anyhow`, `tracing` |
| Windows API | `windows` crate | SMTC, Core Audio, Win32, WinRT |
| Telemetri | `sysinfo` | Çapraz platform, mock gerekmez ama test için mock'lanır |
| Gizli anahtar | `keyring` | Windows Credential Manager |
| WebSocket | `tokio-tungstenite` | Yalnızca `127.0.0.1` |
| Görüntü | `image` (yalnızca gereken codec'ler) | Albüm kapağı küçültme + baskın renk |
| Native sürükle-bırak dışarı | `drag` crate (CrabNebula, Tauri ile uyumlu) | OLE `DoDragDrop` sarmalayıcısı |
| Tauri eklentileri | `global-shortcut`, `autostart`, `updater`, `single-instance`, `window-state` (yalnızca ayarlar penceresi için) | Hepsi resmi `tauri-plugin-*` |
| Frontend | React 19 + TypeScript (strict) + Vite | |
| Stil | Tailwind CSS v4 | Tema token'ları CSS değişkenleriyle |
| Animasyon | Framer Motion (`motion` paketi) | Yay fiziği, `layout` animasyonları |
| Durum | Zustand | Modül başına bir store |
| İkonlar | Lucide React | Ağaç sallama (tree-shaking) ile yalnızca kullanılanlar |
| i18n | `i18next` + `react-i18next` | TR varsayılan, EN |
| Tip üretimi | `ts-rs` (öneri, bkz. Karar K8) | Rust tiplerinden TS tipleri, `any` yok |
| Test | `cargo test`, `vitest`, `@testing-library/react` | |

Bağımlılık politikası: sürümler `Cargo.lock` ve `package-lock.json` ile kilitlenir; Faz 1'de `cargo deny` (lisans ve güvenlik denetimi) CI'ya eklenir.

---

## 3. Repo ve klasör yapısı

```text
cova-app/
├─ ARCHITECTURE.md
├─ README.md                         # Faz 5
├─ Cargo.toml                        # workspace kökü
├─ package.json / vite.config.ts / tsconfig.json / eslint.config.js
├─ .github/
│  └─ workflows/
│     ├─ ci.yml                      # her push/PR: Linux + Windows kontrolleri
│     └─ release-windows.yml         # etiket (v*) ile .msi + .exe (NSIS)
├─ crates/
│  ├─ cova-core/                     # saf mantık, Tauri'ye bağımlı değil
│  │  └─ src/
│  │     ├─ lib.rs
│  │     ├─ error.rs
│  │     ├─ hub.rs                   # olay merkezi (tokio broadcast)
│  │     ├─ registry.rs              # modül kayıt defteri + öncelik
│  │     ├─ arbiter.rs               # Compact'te ne gösterilecek
│  │     ├─ island.rs                # IslandMode durum makinesi kuralları
│  │     ├─ ai/                      # AiProvider trait'i, birleştirici, CLI ayrıştırıcı
│  │     ├─ media.rs                 # MediaSnapshot normalizasyonu, renk motoru
│  │     ├─ shelf.rs                 # raf modeli (max 10)
│  │     ├─ pomodoro.rs
│  │     ├─ clipboard.rs             # geçmiş (max 15), pin, hassas içerik filtresi
│  │     ├─ scratchpad.rs
│  │     ├─ fullscreen.rs            # gizleme/geçirgenlik politikası + kara liste
│  │     ├─ settings/                # şema, sürüm, göçler (migrations)
│  │     ├─ license/                 # Entitlements, Feature, LicenseVerifier trait'i
│  │     └─ bridge/                  # protokol tipleri + doğrulama (ağ kodu yok)
│  ├─ cova-platform/                  # trait'ler + Windows + mock
│  │  └─ src/
│  │     ├─ lib.rs                   # PlatformServices fabrikası
│  │     ├─ traits.rs                # tüm platform trait'leri
│  │     ├─ types.rs
│  │     ├─ error.rs
│  │     ├─ mock.rs                  # MockPlatform (kök dosya)
│  │     ├─ mock/                    # mock.rs'nin alt modülleri (senaryolar)
│  │     │  ├─ media.rs  audio.rs  system.rs  ai.rs  devices.rs  scenario.rs
│  │     └─ windows/                 # #[cfg(target_os = "windows")]
│  │        ├─ mod.rs
│  │        ├─ smtc.rs               # Windows.Media.Control
│  │        ├─ audio.rs              # Core Audio: ses, cihazlar, mikrofon
│  │        ├─ policy_config.rs      # belgelenmemiş IPolicyConfig (varsayılan cihaz)
│  │        ├─ privacy.rs            # mikrofon/kamera kullanımda mı (CapabilityAccessManager)
│  │        ├─ display.rs            # parlaklık (WMI / DDC-CI), monitörler
│  │        ├─ power.rs              # batarya
│  │        ├─ bluetooth.rs          # DeviceWatcher
│  │        ├─ foreground.rs         # SetWinEventHook + tam ekran algılama
│  │        ├─ window_shell.rs       # WS_EX_*, click-through, backdrop, imleç
│  │        ├─ clipboard.rs          # AddClipboardFormatListener, SendInput
│  │        └─ process.rs            # süreç tarama (Claude Desktop vb.)
│  └─ cova-bridge/                    # WebSocket sunucusu (tokio), cova-core/bridge tiplerini kullanır
├─ src-tauri/                         # Tauri uygulaması (ince yapıştırıcı katman)
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  ├─ capabilities/
│  │  ├─ island.json                 # ada penceresinin izinleri (dar)
│  │  └─ settings.json
│  ├─ icons/
│  └─ src/
│     ├─ main.rs  lib.rs
│     ├─ state.rs                    # AppState (Arc'lar)
│     ├─ windows_mgr.rs              # pencere oluşturma, konumlandırma, hit-test döngüsü
│     ├─ tray.rs
│     ├─ shortcuts.rs
│     ├─ emit.rs                     # hub → Tauri olayları köprüsü
│     └─ commands/
│        ├─ island.rs  media.rs  ai.rs  shelf.rs  system.rs
│        ├─ productivity.rs  settings.rs  license.rs  bridge.rs
├─ src/                               # React uygulaması
│  ├─ main.tsx
│  ├─ app/                           # pencere bazlı giriş noktaları
│  │  ├─ island/IslandApp.tsx
│  │  └─ settings/SettingsApp.tsx    # onboarding da burada bir rota
│  ├─ components/
│  │  ├─ island/                     # IslandShell, IslandSurface, durum bileşenleri
│  │  ├─ ui/                         # Button, Slider, Tabs, Marquee, Toggle...
│  │  └─ settings/
│  ├─ modules/                       # her modül kendi widget manifestosuyla
│  │  ├─ ai/  media/  shelf/  system/  productivity/
│  ├─ stores/                        # Zustand
│  ├─ ipc/                           # tipli komut sarmalayıcıları + olay abonelikleri
│  │  └─ bindings/                   # ts-rs ile üretilen tipler (elle düzenlenmez)
│  ├─ i18n/  (tr.json, en.json, index.ts)
│  ├─ theme/ (tokens.css, themes.ts)
│  └─ lib/
├─ extensions/
│  └─ cova-claude-bridge/            # Manifest V3 (Chrome/Edge)
│     ├─ manifest.json
│     ├─ src/ background.ts  content-usage.ts  content-chat.ts  popup.ts  protocol.ts
│     ├─ selectors.json              # sürümlü DOM seçicileri
│     └─ popup.html
└─ tests/
   └─ fixtures/                      # örnek ~/.claude JSONL dosyaları, protokol mesajları
```

**Neden workspace (birden çok crate)?** Spesifikasyon `platform/` katmanı istiyor; bunu `cova-platform` crate'i olarak ayırmak üç şey kazandırır: (1) Linux'ta Tauri/WebKitGTK olmadan çekirdek ve mock testleri koşar, (2) `cargo check --target x86_64-pc-windows-msvc -p cova-platform` ile Windows kodu Linux'ta en azından tip kontrolünden geçer, (3) derleme süreleri kısalır. İstenen `platform/mock.rs` yolu `crates/cova-platform/src/mock.rs` olarak korunur. Tek crate tercih edilirse aynı yapı `src-tauri/src/platform/` altına taşınabilir (Karar K1).

---

## 4. Rust katmanları ve bağımlılık yönü

```text
src-tauri (cova-app) ──► cova-bridge ──► cova-core
        │                                    ▲
        └──────────► cova-platform ──────────┘ (yalnızca ortak tipler için)
```

- `cova-core` hiçbir şeye bağımlı değildir (Tauri, `windows`, ağ yok). Saf fonksiyonlar ve trait'ler içerir.
- `cova-platform` trait'leri tanımlar ve iki uygulama sağlar: `windows` ve `mock`. `cova-core`'daki veri tiplerini kullanır.
- `cova-bridge` ağ sunucusudur; protokol doğrulaması `cova-core/bridge` içinde olduğu için test edilebilir.
- `src-tauri` yalnızca yapıştırıcıdır: pencereler, tepsi, kısayollar, komutlar ve olay yayını.

**Çalışma zamanı seçimi:**

```rust
pub struct PlatformServices {
    pub media: Arc<dyn MediaSource>,
    pub audio: Arc<dyn AudioEndpoints>,
    pub mic: Arc<dyn MicrophoneControl>,
    pub privacy: Arc<dyn PrivacyMonitor>,
    pub display: Arc<dyn DisplayControl>,
    pub power: Arc<dyn PowerMonitor>,
    pub bluetooth: Arc<dyn BluetoothMonitor>,
    pub telemetry: Arc<dyn SystemTelemetry>,
    pub foreground: Arc<dyn ForegroundMonitor>,
    pub shell: Arc<dyn WindowShell>,
    pub clipboard: Arc<dyn ClipboardService>,
    pub drag_out: Arc<dyn DragOut>,
    pub processes: Arc<dyn ProcessScanner>,
    pub secrets: Arc<dyn SecretStore>,
}

pub enum PlatformMode { Native, Mock(MockScenario) }

pub fn build(mode: PlatformMode) -> Result<PlatformServices, PlatformError>;
// Windows'ta varsayılan Native; COVA_MOCK=1 veya demo modu → Mock.
// Windows dışında Native istenirse PlatformError::Unsupported döner → Mock'a düşülür.
```

---

## 5. `platform/` katmanı

### 5.1 Ortak kurallar

- Tüm trait'ler `Send + Sync + 'static`.
- Asenkron metotlar için `async-trait` yerine, Rust'ın yerleşik `async fn in trait` özelliği kullanılır; `dyn` uyumluluğu gereken yerlerde dönüş tipi `BoxFuture` olur (Faz 1'de tek bir yaklaşım sabitlenir).
- Olay akışları `tokio::sync::broadcast::Receiver<T>` ile verilir. Abone yoksa kaynak dinlemeyi durdurur (tembel başlatma) → boşta CPU tasarrufu.
- Her trait bir `capabilities()` metodu sunar. Arayüz, desteklenmeyen kontrolleri buradan bilip gizler.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Support { Full, Partial, Unsupported }
```

### 5.2 Trait listesi

```rust
// ── Medya (Modül B)
pub trait MediaSource {
    fn capabilities(&self) -> MediaCaps;                 // seek, shuffle, artwork...
    fn subscribe(&self) -> broadcast::Receiver<MediaEvent>;
    async fn snapshot(&self) -> Result<Option<MediaSnapshot>, PlatformError>;
    async fn control(&self, session: &SessionId, cmd: MediaCommand) -> Result<(), PlatformError>;
    async fn artwork(&self, session: &SessionId) -> Result<Option<ArtworkBytes>, PlatformError>;
}
pub enum MediaCommand { Play, Pause, TogglePlayPause, Next, Previous, SeekTo(Duration) }
pub enum MediaEvent { SessionsChanged, PlaybackChanged(SessionId), TrackChanged(SessionId), TimelineChanged(SessionId) }

// ── Ses uç noktaları (Modül D)
pub trait AudioEndpoints {
    fn capabilities(&self) -> AudioCaps;                 // set_default: Partial (IPolicyConfig)
    fn subscribe(&self) -> broadcast::Receiver<AudioEvent>; // VolumeChanged, DefaultChanged, DevicesChanged
    async fn outputs(&self) -> Result<Vec<AudioDevice>, PlatformError>;
    async fn set_default_output(&self, id: &DeviceId) -> Result<(), PlatformError>;
    async fn master_volume(&self) -> Result<VolumeState, PlatformError>;
    async fn set_master_volume(&self, level: f32) -> Result<(), PlatformError>; // 0.0..=1.0
}

// ── Mikrofon
pub trait MicrophoneControl {
    fn subscribe(&self) -> broadcast::Receiver<MicEvent>;
    async fn state(&self) -> Result<MicState, PlatformError>;          // muted, default device
    async fn set_muted(&self, muted: bool, scope: MuteScope) -> Result<(), PlatformError>;
}
pub enum MuteScope { DefaultDevice, AllCaptureDevices }

// ── Gizlilik: mikrofon/kamera şu an kullanılıyor mu?
pub trait PrivacyMonitor {
    fn subscribe(&self) -> broadcast::Receiver<PrivacyState>;          // { mic_in_use: Vec<AppRef>, camera_in_use: Vec<AppRef> }
}

// ── Ekran: parlaklık + monitörler
pub trait DisplayControl {
    fn capabilities(&self) -> DisplayCaps;
    fn subscribe(&self) -> broadcast::Receiver<DisplayEvent>;          // BrightnessChanged, MonitorsChanged
    async fn monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError>;
    async fn brightness(&self, m: &MonitorId) -> Result<Option<f32>, PlatformError>;
    async fn set_brightness(&self, m: &MonitorId, level: f32) -> Result<(), PlatformError>;
}

// ── Güç / batarya
pub trait PowerMonitor { fn subscribe(&self) -> broadcast::Receiver<PowerState>; }

// ── Bluetooth
pub trait BluetoothMonitor { fn subscribe(&self) -> broadcast::Receiver<BluetoothEvent>; } // Connected/Disconnected{name, kind, battery: Option<u8>}

// ── Telemetri
pub trait SystemTelemetry { fn sample(&self) -> TelemetrySample; } // cpu %, ram, net rx/tx B/s

// ── Ön plan penceresi ve tam ekran
pub trait ForegroundMonitor {
    fn subscribe(&self) -> broadcast::Receiver<ForegroundInfo>;       // { app: AppRef, exe, fullscreen: FullscreenKind, monitor }
}
pub enum FullscreenKind { None, Borderless, ExclusiveD3D, Presentation }

// ── Ada penceresinin native davranışı
pub trait WindowShell {
    fn set_click_through(&self, hwnd: RawWindow, on: bool) -> Result<(), PlatformError>;
    fn set_no_activate(&self, hwnd: RawWindow, on: bool) -> Result<(), PlatformError>;
    fn cursor_position(&self) -> Result<PhysicalPoint, PlatformError>;
    fn primary_button_down(&self) -> bool;                            // sürükleme başlangıcı tespiti
    fn apply_backdrop(&self, hwnd: RawWindow, kind: BackdropKind) -> Result<Support, PlatformError>;
    fn foreground_window(&self) -> Option<RawWindow>;
    fn restore_foreground(&self, w: RawWindow) -> Result<(), PlatformError>;
}

// ── Pano
pub trait ClipboardService {
    fn subscribe(&self) -> broadcast::Receiver<ClipboardEntry>;       // hassas olanlar kaynakta elenir
    async fn write(&self, content: &ClipContent) -> Result<(), PlatformError>;
    async fn paste_into(&self, target: RawWindow) -> Result<(), PlatformError>; // SendInput Ctrl+V
}

// ── Dışarı sürükleme
pub trait DragOut { fn start(&self, hwnd: RawWindow, items: &[DragItem]) -> Result<DragOutcome, PlatformError>; }

// ── Süreç tarama (Claude Desktop / CLI aktiflik algısı)
pub trait ProcessScanner { fn running(&self, matchers: &[ProcessMatcher]) -> Vec<ProcessHit>; }

// ── Gizli anahtar kasası
pub trait SecretStore {
    fn get(&self, key: SecretKey) -> Result<Option<SecretString>, PlatformError>;
    fn set(&self, key: SecretKey, value: SecretString) -> Result<(), PlatformError>;
    fn delete(&self, key: SecretKey) -> Result<(), PlatformError>;
}
```

### 5.3 Windows uygulamaları — hangi API, ne kadar güvenilir

| Trait | Windows API | Güvenilirlik / not |
|---|---|---|
| `MediaSource` | `Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager` | İyi. Başlık, sanatçı, kapak (thumbnail stream), zaman çizelgesi, oynat/duraklat/ileri/geri. **Seek** (`TryChangePlaybackPositionAsync`) her uygulamada çalışmaz; desteklemeyenlerde ilerleme çubuğu salt okunur olur. Tarayıcılarda zaman çizelgesi bazen boş gelir. |
| `AudioEndpoints` | Core Audio: `IMMDeviceEnumerator`, `IAudioEndpointVolume` + `IAudioEndpointVolumeCallback`, `IMMNotificationClient` | Ses seviyesi ve olaylar resmi API ile güvenilir. **Varsayılan cihazı değiştirmek** için resmi API yok; yaygın kullanılan belgelenmemiş `IPolicyConfig` COM arayüzü gerekir (EarTrumpet/SoundSwitch gibi araçlar da bunu kullanır). Bir Windows güncellemesi bozabilir → `Support::Partial`. |
| `MicrophoneControl` | `IAudioEndpointVolume::SetMute` (eCapture) | Resmi ve güvenilir. "Global" susturma = tüm kayıt cihazları (seçenek). Uygulama içi susturma (Teams/Zoom'un kendi düğmesi) ile senkron değildir; bu belirtilmeli. |
| `PrivacyMonitor` | Kayıt defteri `HKCU\...\CapabilityAccessManager\ConsentStore\{microphone,webcam}` (`LastUsedTimeStop == 0` → kullanımda) + `RegNotifyChangeKeyValue` | Windows'un kendi gizlilik simgesinin kullandığı kaynakla aynı; belgelenmemiş ama yıllardır kararlı. |
| `DisplayControl` | Dahili ekran: WMI `WmiMonitorBrightness` / `WmiMonitorBrightnessMethods` + `WmiMonitorBrightnessEvent`. Harici: DDC/CI (`dxva2` `SetMonitorBrightness`) | Laptop ekranında iyi. Harici monitörlerde DDC/CI yavaş (yüzlerce ms) ve her monitörde yok → `Partial`. |
| `PowerMonitor` | `GetSystemPowerStatus` + `RegisterPowerSettingNotification` | Güvenilir. |
| `BluetoothMonitor` | `Windows.Devices.Enumeration.DeviceWatcher` (Bluetooth AQS) | Bağlanma/ayrılma güvenilir. **Cihaz pil yüzdesi** her cihazda okunamaz (yalnızca bazı cihazlar `DEVPKEY` pil özelliğini sağlar) → `Option<u8>`. |
| `SystemTelemetry` | `sysinfo` | Güvenilir. Yalnızca panel açıkken veya eşik izlemesi için düşük hızda (2–5 sn) örneklenir. |
| `ForegroundMonitor` | `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_LOCATIONCHANGE)` + `SHQueryUserNotificationState` + pencere/monitör sınırı karşılaştırması | Olay güdümlü. Kenarlıksız tam ekran oyunlar `QUNS_BUSY` döndürmeyebilir; bu yüzden ikinci kontrol olarak pencere sınırı = monitör sınırı kontrolü yapılır. Masaüstü (`Progman`/`WorkerW`) ve kilit ekranı hariç tutulur. |
| `WindowShell` | `SetWindowLongPtrW` (`WS_EX_TRANSPARENT`, `WS_EX_LAYERED`, `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`), `GetCursorPos`, `GetAsyncKeyState`, `DwmSetWindowAttribute` | Tauri'nin `set_ignore_cursor_events` özelliği de kullanılabilir; ince ayar için doğrudan Win32. |
| `ClipboardService` | `AddClipboardFormatListener` (`WM_CLIPBOARDUPDATE`), `SendInput` | Hassas içerik: Windows'un kendi standardı olan `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0` ve `Clipboard Viewer Ignore` biçimleri varsa öğe **hiç kaydedilmez**. Çoğu şifre yöneticisi bunları ayarlar. |
| `DragOut` | OLE `DoDragDrop` (`drag` crate üzerinden) | WebView'in HTML5 sürüklemesi dosyayı başka uygulamaya bırakamaz; native gerekir. |
| `ProcessScanner` | `CreateToolhelp32Snapshot` | Exe adı eşleştirme ucuz. Komut satırı okuma (Claude Code CLI'yi `node.exe` içinde bulmak) pahalı ve yetki gerektirebilir → bunun yerine `~/.claude` dosya etkinliği kullanılır (§8.A). |
| `SecretStore` | `keyring` → Windows Credential Manager | Güvenilir. |

### 5.4 `mock.rs` — geliştirici modu

`MockPlatform` tüm trait'leri uygular ve bir **senaryo motoru** ile canlı veri üretir:

- **Medya:** 6 parçalık sahte çalma listesi, gerçek zamanlı ilerleyen zaman çizelgesi, `tests/fixtures/artwork/` içinden kapak görselleri (lisanssız, projede üretilmiş renk gradyanları), oynat/duraklat/seek komutlarına gerçekten tepki verir.
- **Ses/parlaklık:** komutlarla değişen durum; ara sıra "kullanıcı klavyeden ses açtı" olayı üretir (HUD testi için).
- **Mikrofon/kamera:** 90 sn'de bir "toplantı başladı" senaryosu.
- **Bluetooth / batarya:** kulaklık bağlanma olayı; batarya %21'den %19'a iner (uyarı testi).
- **Telemetri:** sinüs + gürültü CPU eğrisi, ara sıra %90 tepe.
- **Ön plan:** "tam ekran video" senaryosu tetiklenebilir.
- **AI:** `MockAiProvider` 5 saatlik pencerede ilerleyen kullanım yüzdesi üretir; %80 ve %95 eşiklerini geçer.
- **Pano:** gerçek pano yerine iç kuyruk; geliştirici panelinden öğe eklenebilir.

Senaryolar `MockScenario` ile seçilir: `Calm`, `Busy`, `Meeting`, `LimitWarning`, `Fullscreen`, `ScreenshotDemo`. Senaryo motoru deterministik bir tohumla (seed) çalışabildiği için testlerde de kullanılır.

---

## 6. Çekirdek: olay merkezi, kayıt defteri, aktivite hakemi

### 6.1 Hub

`Hub`, platform olaylarını ve modül durumlarını tek bir yerde toplar. Her modül kendi durumunu (`ModuleState`) yayınlar; `Hub` bunları `IslandSnapshot` içinde birleştirir ve değişiklik olduğunda frontend'e **fark (diff) değil, modül bazlı tam durum** gönderir (küçük JSON; karmaşık diff mantığına gerek yok).

### 6.2 Modül kayıt defteri

```rust
pub enum ModuleId { Ai, Media, Shelf, System, Focus, Clipboard, Scratchpad }

pub struct ModuleConfig { pub id: ModuleId, pub enabled: bool, pub priority: u8 } // kullanıcı sıralar
```

Kapalı modülün platform aboneliği iptal edilir (ör. Medya kapalıysa SMTC dinlenmez).

### 6.3 Aktivite hakemi (Compact'te ne görünür?)

Her modül, Compact moda aday olan `Activity` kayıtları üretir:

```rust
pub struct Activity {
    pub module: ModuleId,
    pub kind: ActivityKind,        // MediaPlaying, AiUsage, FocusRunning, MicActive, CpuHigh, Notification...
    pub urgency: Urgency,          // Ambient < Normal < Elevated < Critical
    pub slot_pref: SlotPref,       // Leading (sol), Trailing (sağ), Full (tam bildirim kapsülü)
    pub expires_at: Option<Instant>,
}
```

Kural seti (`arbiter.rs`, saf fonksiyon, birim testli):

1. Geçici bildirimler (`Full`, ör. Bluetooth bağlandı, batarya düşük) 4 sn boyunca kapsülü tamamen alır, sonra sıradaki duruma döner.
2. Kalıcı aktivitelerden en fazla **iki** tanesi gösterilir: bir sol (leading), bir sağ (trailing) yuva. Seçim önce `urgency`, sonra kullanıcının modül önceliği ile yapılır.
3. Mikrofon kullanımdaysa küçük kırmızı/turuncu nokta, seçimden bağımsız olarak her zaman görünür (gizlilik göstergesi bastırılamaz).
4. Hiç aktivite yoksa → `Idle`.
5. Tam ekran politikası her şeyin üstündedir (§7.4).

---

## 7. Pencere ve etkileşim modeli

### 7.1 Pencereler

| Pencere | Özellikler |
|---|---|
| `island` | Uygulama boyunca açık. `decorations: false`, `transparent: true`, `alwaysOnTop: true`, `skipTaskbar: true`, `shadow: false` (gölgeyi CSS çizer), `resizable: false`, `focus: false`. Ek stiller: `WS_EX_TOOLWINDOW` (Alt+Tab'da görünmez), `WS_EX_NOACTIVATE` (tıklayınca odağı çalmaz). |
| `settings` | İstek üzerine oluşturulur, kapanınca **yok edilir** (bellek için). Onboarding bu pencerede bir rotadır. |

### 7.2 Boyut stratejisi (önemli karar)

Şeffaf bir WebView2 penceresini animasyon sırasında her karede yeniden boyutlandırmak titreme ve takılmaya yol açar. Bu yüzden öneri:

- `island` penceresi Expanded durumun alabileceği **en büyük boyutta sabit** açılır (ör. 760×460 mantıksal piksel + gölge payı, ölçek ayarıyla çarpılır).
- Kapsülün şekil/boyut değişimi tamamen CSS + Framer Motion ile pencere **içinde** yapılır → 60/120 FPS mümkün.
- Kapsülün dışındaki şeffaf alan tıklamaları alttaki uygulamaya geçirmelidir. Bunun için **hit-test döngüsü** kullanılır:
  - Frontend, kapsülün güncel dikdörtgenini (`ResizeObserver` + animasyon sonu) `island_set_hit_region` komutuyla Rust'a bildirir.
  - Rust, imleç konumunu yoklar: imleç bölgenin içindeyse click-through kapanır, dışındaysa açılır.
  - Yoklama hızı uyarlanabilir: imleç ekranın üst 120 pikseli dışındaysa 4 Hz, yakınsa 60 Hz. Böylece boştayken CPU maliyeti ihmal edilebilir.
  - Düşük seviyeli fare kancası (`WH_MOUSE_LL`) **kullanılmaz**: bazı oyunların anti-cheat sistemleri ve antivirüsler bunu şüpheli bulur.
- Pencere click-through iken WebView `mouseenter` olayı almaz; bu yüzden hover tespiti de Rust'taki döngüden `island://pointer` olayıyla gelir.
- **Sürükleme bekleme eşiği (dwell, onaylı ek):** Sol tuş basılıyken imleç üst bölgeye girdiğinde bırakma bölgesi hemen açılmaz; imleç **~180 ms** (`SHELF_DWELL_MS`, ayarlanabilir 120–400 ms) bu bölgede kalırsa açılır. Böylece kullanıcı başlık çubuğundan normal bir pencereyi üst kenara doğru sürüklerken raf yanlışlıkla açılmaz. Bekleme mantığı `cova-core::island::DragDwell` içinde saf ve birim testlidir.

Alternatif (pencereyi her durumda yeniden boyutlandırmak) Karar K2'de.

### 7.3 Durum makinesi

```text
          aktivite yok                         aktivite var
  ┌────────────────────────┐          ┌────────────────────────────┐
  │         IDLE           │ ───────► │          COMPACT           │
  │ (ince şerit / gizli)   │ ◄─────── │ (en fazla 2 yuva + nokta)  │
  └────────────────────────┘          └────────────────────────────┘
        │  hover/tık                         │  hover (150 ms) / tık
        ▼                                    ▼
  ┌──────────────────────────────────────────────────────────┐
  │                        EXPANDED                           │
  │  sekmeler: Medya · AI · Raf · Sistem · Odak · Pano · Not  │
  └──────────────────────────────────────────────────────────┘
        imleç çıkışı (400 ms gecikme, sürükleme sırasında yok) → önceki duruma

  Üst katmanlar (her durumun üstüne biner): HUD (ses/parlaklık, 1.5 sn),
  Bildirim kapsülü (4 sn), Bırakma hedefi (sürükleme sırasında).
```

- Durum makinesi frontend'de (`useIslandStore`) yaşar çünkü hover ve animasyon UI'ya yereldir; ama **geçiş kuralları** (`island.rs`) Rust'ta tanımlanır ve aynı kurallar TS'de test edilir (ortak test tabloları `tests/fixtures/island-transitions.json`).
- **Auto-Hide:** Idle'da kapsül tamamen saydamlaşır; imleç üst kenarın 4 piksel yakınına gelince belirir.

### 7.4 Tam ekran ve oyun modu

`ForegroundMonitor` olayına göre `fullscreen.rs` politikası:

| Durum | Davranış (varsayılan) |
|---|---|
| `ExclusiveD3D` veya `Presentation` | Ada gizlenir (`hide`), bildirimler kuyruğa alınır |
| `Borderless` (video, kenarlıksız oyun) | Kullanıcı ayarına göre `hide` veya `click_through` (yarı saydam) |
| Kara listedeki exe ön planda | `hide` |
| Kara listedeki exe değil ama tam ekran değil | Normal |

Kara liste exe adı ile tutulur (ör. `valorant.exe`). Ayarlar'da "şu anki ön plan uygulamasını ekle" kısayolu bulunur.

### 7.5 Çoklu monitör

- Ayarlarda monitör seçimi: `Birincil`, `İmlecin bulunduğu`, veya belirli monitör (kalıcı kimlik: cihaz yolu; bulunamazsa birincile düşülür).
- Üst boşluk (0–40 px) ve genişlik ölçeği (%80–%140).
- DPI değişimi (`WM_DPICHANGED`) ve monitör takma/çıkarma olaylarında yeniden konumlandırma.

### 7.6 Odak (focus) politikası

Ada normalde odak almaz (`WS_EX_NOACTIVATE`); böylece medya düğmesine tıklamak, yazdığınız belgeden odağı çalmaz ve Akıllı Pano'dan "yapıştır" doğru pencereye gider. **İstisna:** Hızlı Not ve arama alanları klavye girişi gerektirir. Bunlar açılırken:

1. Önceki ön plan penceresi kaydedilir.
2. `WS_EX_NOACTIVATE` kaldırılır, ada odağı alır.
3. Kapanınca stil geri konur ve önceki pencereye odak iade edilir.

---

## 8. Modül tasarımları

### Modül A — Claude & AI Kullanım / Limit Merkezi

**Dürüst başlangıç notu:** claude.ai Pro/Max planlarının limit yüzdesini veren, belgelenmiş, herkese açık bir API yok. Bu yüzden Cova üç kaynağı birleştirir ve her değerin **nereden geldiğini ve kesin mi tahmini mi olduğunu** arayüzde gösterir.

#### Veri kaynakları

| Katman | Kaynak | Ne verir | Ne veremez / risk |
|---|---|---|---|
| 1. Yerel CLI | `%USERPROFILE%\.claude\projects\*\*.jsonl` (veya `CLAUDE_CONFIG_DIR`, veya Ayarlar > AI'da seçilen özel dizin) | Claude Code oturumlarının mesaj zaman damgaları ve her yanıtın `usage` alanı (girdi/çıktı/önbellek token'ları, model). Buradan aktif oturum süresi, token toplamları ve **tahmini** 5 saatlik blok başlangıcı/bitişi hesaplanır (açık kaynak `ccusage` aracının yaptığı gibi). | Planın gerçek limit yüzdesini vermez (limit sunucu tarafında, plana göre değişir). Dosya biçimi belgelenmemiştir ve Claude Code sürümleriyle değişebilir. Claude Desktop ve claude.ai sohbetleri burada görünmez. |
| 2. Anthropic Admin API | `GET /v1/organizations/usage_report/messages`, `GET /v1/organizations/cost_report` (Admin anahtarı `sk-ant-admin...`) | API (Console) organizasyonunun token kullanımı ve maliyeti, model bazında. | Yalnızca **API organizasyonları** içindir; kişisel Pro/Max aboneliğinin limitini göstermez. Veriler birkaç dakika gecikmeli olabilir. Ağ çağrısı yapar (kullanıcı açarsa). Normal API anahtarı (`sk-ant-api...`) bu uçlara erişemez; arayüz bunu açıkça söyler. |
| 3. Tarayıcı köprüsü | `extensions/cova-claude-bridge` (claude.ai sayfası) | claude.ai'nin Ayarlar > Kullanım sayfasında görünen oturum ve haftalık limit yüzdeleri ile sıfırlanma zamanları; sohbet içinde çıkan "limite yaklaşıyorsunuz" uyarıları. **Gerçek yüzde için tek kaynak budur.** | Sayfa yapısı değişirse seçiciler bozulur (seçiciler sürümlü ayrı dosyada, hızlı güncellenebilir). Sayfa açılmadan veri gelmez (Karar K6). Faz 3 başında sayfanın o günkü içeriği yeniden doğrulanacak. |

**`.claude` dizininin bulunması (onaylı ek):** Öncelik sırası: (1) Ayarlar > AI > "Claude veri dizini"nde kullanıcının seçtiği özel yol (`ai.claude_dir_override`), (2) `CLAUDE_CONFIG_DIR` ortam değişkeni, (3) `%USERPROFILE%\.claude`. Seçilen yol doğrulanır (klasör var mı, içinde `projects/` var mı); geçersizse arayüz uyarı gösterir ve otomatik algılamaya döner. "Otomatik algılamaya dön" düğmesi özel yolu temizler. Çözümleme `cova-core::ai::claude_dir::resolve` içinde saf fonksiyondur.

**Aktiflik algısı:**
- Claude Desktop: `ProcessScanner` ile `claude.exe` (Faz 2'de gerçek exe adı doğrulanır).
- Claude Code CLI: son 2 dakika içinde değişmiş bir `.jsonl` dosyası varsa "aktif oturum".
- Tarayıcı sekmesi: köprü `tab.state` mesajı gönderir.

#### `AiProvider` arayüzü (genişletilebilir AI Radar)

```rust
pub trait AiProvider: Send + Sync {
    fn id(&self) -> ProviderId;                       // "claude", ileride "openai", "gemini", "openrouter"
    fn sources(&self) -> &[DataSource];
    async fn poll(&self) -> Result<Vec<UsageReading>, ProviderError>;
    fn subscribe(&self) -> Option<broadcast::Receiver<UsageReading>>; // köprü gibi itme kaynakları için
}

pub struct UsageReading {
    pub provider: ProviderId,
    pub source: DataSource,                 // LocalCli | AdminApi | BrowserBridge | Mock
    pub window: UsageWindow,                // Session5h | Weekly | WeeklyModel(String) | Monthly | Custom
    pub used_pct: Option<f32>,              // 0..=100, yalnızca kaynak gerçekten verdiyse
    pub tokens: Option<TokenCounts>,
    pub cost_usd_micros: Option<u64>,       // kayan nokta para yok
    pub resets_at: Option<DateTime<Utc>>,
    pub confidence: Confidence,             // Exact | Estimated
    pub observed_at: DateTime<Utc>,
}
```

**Birleştirici (`ai/aggregator.rs`):** Aynı pencere için birden çok okuma varsa öncelik `BrowserBridge (taze) > AdminApi > LocalCli (tahmini)`. Bir okuma 15 dakikadan eskiyse "bayat" sayılır ve arayüz soluk gösterir. Yüzde hiçbir kaynaktan gelmiyorsa, kullanıcı ayarlardan "5 saatlik token bütçesi" girdiyse yerel token'lardan **tahmini** yüzde hesaplanır ve "~" işaretiyle gösterilir.

**Uyarılar:** `used_pct ≥ 80` → amber kenar ışığı; `≥ 95` → kırmızı "nefes alan" ışık (CSS animasyonu, yalnızca o durumda çalışır); `resets_at` varsa geri sayım. Eşikler ayarlanabilir.

### Modül B — Evrensel Medya

- `MediaSource` → `media.rs` normalizasyonu → `MediaSnapshot { title, artist, album, source_app: AppRef, status, position, duration, can_seek, can_next, can_prev, artwork_hash }`.
- **Kapak ve renk motoru (Rust tarafında):** Kapak byte'ları alınır, 256 px'e küçültülür, WebP/PNG olarak önbelleğe yazılır (`%LOCALAPPDATA%\Cova\cache\artwork\<hash>`), basit medyan-kesim (median cut) ile baskın + vurgu rengi çıkarılır, okunabilirlik için kontrast düzeltilir. Frontend'e yalnızca yerel dosya yolu (Tauri `asset:` protokolü, kapsam sınırlı) ve renkler gider. Büyük görselleri JS'e base64 göndermemek bellek ve IPC tasarrufu sağlar.
- **Kaynak uygulama ikonu:** SMTC'nin `SourceAppUserModelId` değerinden çözülür; çözülemezse genel ikon.
- **Ses seviyesi kaydırıcısı:** Varsayılan olarak sistem ana ses seviyesi. Uygulama bazlı ses (`ISimpleAudioVolume`) için SMTC oturumunu ses oturumuyla eşleştirmek her uygulamada güvenilir değil → Faz 2'de "en iyi çaba" seçeneği olarak değerlendirilir.
- **Mini ekolayzır:** Gerçek ses spektrumu değildir (bunun için loopback ses yakalama gerekir, CPU maliyeti var); oynatma durumuna bağlı, albüm renginde CSS animasyonu. Gerçek spektrum ileride isteğe bağlı Pro özelliği olabilir (Karar K16).

### Modül C — Drop Shelf

- **İçeri bırakma:** Tauri'nin native sürükle-bırak olayları (`onDragDropEvent`) dosya yollarını verir. Ancak bu özellik açıkken WebView'in HTML5 bırakma olayları Windows'ta devre dışı kalır; tarayıcıdan sürüklenen **metin/bağlantı** HTML5 ile gelir. Çözüm önerisi: ada penceresinde Tauri native bırakma kapalı, HTML5 `drop` olayı hem dosyaları (WebView2 dosya yolunu `File` nesnesiyle verir, yol için Rust'tan yardımcı komut gerekir) hem metni alır. Faz 4 başında küçük bir deneyle doğrulanacak (Karar K14).
- **Sürükleme başladığında kapsülün genişlemesi:** Ada click-through iken sürükleme olaylarını alamaz. Hit-test döngüsü, `primary_button_down()` doğru ve imleç üst bölgede **~180 ms bekledikten sonra** (§7.2 dwell eşiği) bırakma bölgesini tıklanabilir yapar ve `island://drag-hover` yayar → "Bırakmak için buraya gel" animasyonu.
- **Model:** En fazla 10 öğe, FIFO; `ShelfItem { id, kind: File|Image|Text|Url, display_name, path: Option<PathBuf>, preview: Option<PathBuf>, size, added_at }`.
- **Saklama:** Dosyalar için yalnızca **yol referansı** tutulur (kopya yok). Metin/görsel parçaları `%LOCALAPPDATA%\Cova\shelf\` altına yazılır; raf temizlenince veya uygulama kapanınca silinir.
- **Dışarı sürükleme:** `DragOut` (OLE `DoDragDrop`, `CF_HDROP`). Metin için `CF_UNICODETEXT`.
- **Tek tık kopyala:** dosyalar `CF_HDROP` ile, metin düz metin olarak panoya.

### Modül D — Donanım, Ses ve Sistem Nabzı

- **Mikrofon/kamera göstergesi:** `PrivacyMonitor` → Compact'te bastırılamayan nokta. Tıklayınca `MicrophoneControl::set_muted`.
- **Ses çıkışı değiştirici:** `AudioEndpoints::outputs` + `set_default_output` (IPolicyConfig, `Partial`).
- **Ses/parlaklık HUD'u:** `VolumeChanged` / `BrightnessChanged` olayları → 1.5 sn'lik HUD katmanı. **Not:** Windows 11'in kendi ses/parlaklık açılır penceresi resmi yoldan gizlenemez; Cova'nın HUD'u onunla **birlikte** görünecektir (Karar K4).
- **Bluetooth/batarya:** `BluetoothMonitor`, `PowerMonitor` → 4 sn'lik bildirim kapsülü. Batarya eşiği %20 (ayarlanabilir), her deşarj döngüsünde bir kez.
- **Telemetri:** Expanded'da canlı; Compact'te yalnızca eşik aşılınca (CPU %85 üstü 10 sn sürerse). Panel kapalıyken örnekleme 5 sn'ye iner.

### Modül E — Üretkenlik

- **Odak/Pomodoro:** Zamanlayıcı Rust'ta (`pomodoro.rs`, `tokio::time`), frontend yalnızca gösterir → pencere gizlense de doğru sayar. Kenarda dönen ilerleme çizgisi SVG `stroke-dashoffset` ile, saniyede bir güncellenir (60 FPS gerekmiyor). Ön ayarlar 25/5, 50/10, özel. Bitişte bildirim kapsülü + isteğe bağlı ses.
- **Akıllı Pano:** `ClipboardService` olayları → `clipboard.rs` (son 15, tekrarları birleştirir, sabitlenenler sınırdan sayılmaz). Hassas içerik iki katmanda elenir: (1) Windows standart biçimleri (§5.3), (2) kullanıcı ayarlı uygulama kara listesi (ör. `1Password.exe`, `KeePassXC.exe` ön plandayken kopyalanan hiçbir şey kaydedilmez). Varsayılan olarak **yalnızca bellekte** tutulur; sabitlenenlerin diske (şifreli) yazılması Karar K9. Tek tıkla yapıştır: panoya yaz → önceki ön plan penceresine `SendInput` ile Ctrl+V.
- **Hızlı Not:** Global kısayol (`Alt+Shift+N`, `tauri-plugin-global-shortcut`). Markdown düz metin alanı (ağır editör yok; hafif sözdizimi vurgulaması). 500 ms gecikmeli otomatik kayıt: `%APPDATA%\app.cova.desktop\scratchpad.md`, atomik yazma (geçici dosya + yeniden adlandırma).

---

## 9. Tarayıcı köprüsü

### 9.1 Neden WebSocket, alternatif ne?

Spesifikasyon yerel WebSocket istiyor; tasarım buna göre. Alternatif olarak Chrome **Native Messaging** açık port gerektirmez (daha güvenli) ama tarayıcı her bağlantıda ayrı bir yardımcı exe başlatır ve bu exe'nin çalışan Cova'ya named pipe ile bağlanması gerekir; kurulumda kayıt defterine host manifestosu yazılması gerekir. Öneri: WebSocket ile başla, Native Messaging'i ileride değerlendir (Karar K7).

### 9.2 Sunucu (Cova tarafı)

- Yalnızca `127.0.0.1` (IPv4 loopback) üzerinde dinler; `0.0.0.0` asla.
- Port: `47631`; doluysa `47632–47635` denenir. Uzantı aynı aralığı sırayla dener.
- Köprü kapalıyken (ayarlarda varsayılan: kapalı, kullanıcı eşleştirmede açar) hiç port açılmaz.

### 9.3 Eşleştirme ve kimlik doğrulama

1. Kullanıcı Cova > Ayarlar > Tarayıcı Köprüsü'nde "Eşleştir"e basar → 8 karakterlik, 5 dakika geçerli, tek kullanımlık **eşleştirme kodu** gösterilir.
2. Uzantı açılır penceresine kod girilir → uzantı `pair` mesajı gönderir.
3. Cova 32 baytlık rastgele **oturum belirteci (token)** üretir, uzantıya döner. Cova tarafında belirtecin yalnızca SHA-256 özeti saklanır (Credential Manager). Uzantı belirteci `chrome.storage.local`'da tutar.
4. Sonraki her bağlantıda ilk mesaj `hello { token }` olmalı; 3 sn içinde gelmezse veya yanlışsa bağlantı kapanır. Belirteç URL sorgu parametresinde **gönderilmez** (loglara düşmemesi için).
5. `Origin` başlığı `chrome-extension://<id>` olmalı ve eşleştirmede kaydedilen uzantı kimliğiyle eşleşmeli. Bu, sıradan web sayfalarının `ws://127.0.0.1` adresine bağlanmasını engeller.
6. Hatalı eşleştirme denemesi sınırı: 5; sonra kod geçersizleşir.
7. Ayarlar'dan "Eşleştirmeyi kaldır" belirteci iptal eder.

### 9.4 Mesaj şeması (v1)

Tüm mesajlar JSON: `{ "v": 1, "type": "...", "id": "<uuid>", "ts": "<RFC3339>", "body": { ... } }`

| Yön | `type` | `body` |
|---|---|---|
| Uzantı → Cova | `pair` | `{ code, ext_version, browser: "chrome"|"edge" }` |
| Cova → Uzantı | `pair.ok` | `{ token, server_version }` |
| Uzantı → Cova | `hello` | `{ token, ext_version }` |
| Cova → Uzantı | `hello.ok` | `{ server_version, wants: ["usage"] }` |
| Uzantı → Cova | `usage.update` | `{ plan?: string, windows: [{ kind: "session"|"weekly"|"weekly_model", label?: string, used_pct: number, resets_at?: string }], source: "usage_page"|"chat_banner", selectors_version }` |
| Uzantı → Cova | `tab.state` | `{ claude_tab_open: boolean, focused: boolean }` |
| Cova → Uzantı | `refresh.request` | `{}` |
| İki yön | `ping` / `pong` | `{}` |
| Cova → Uzantı | `error` | `{ code, message }` |

**Doğrulama ve sınırlar (`cova-core/bridge`):** çerçeve en fazla 16 KB; saniyede en fazla 10 mesaj; `used_pct` 0–100 aralığına kısıtlanır; bilinmeyen alanlar yok sayılır (ileriye dönük uyumluluk); şemaya uymayan mesaj kaydedilir ve atılır, bağlantı kopmaz.

### 9.5 Uzantı yapısı (Manifest V3)

- `permissions: ["storage", "alarms"]`, `host_permissions: ["https://claude.ai/*"]`. Başka site izni yok.
- `content-usage.ts`: yalnızca Ayarlar > Kullanım sayfasında çalışır, DOM'dan yüzdeleri ve sıfırlanma metnini okur (`selectors.json`).
- `content-chat.ts`: sohbet sayfalarında limit uyarısı afişlerini algılar.
- `background.ts` (service worker): WebSocket'i tutar. MV3 service worker'ları boşta kapanır; Chrome 116+ aktif WebSocket trafiği olduğunda worker'ı canlı tutar, bu yüzden 20 sn'de bir `ping` gönderilir. Bağlantı koparsa üstel geri çekilmeyle yeniden dener.
- `popup.html`: eşleştirme kodu girişi, bağlantı durumu, "kullanım sayfasını aç" düğmesi.
- Dağıtım: Faz 3'te "paketlenmemiş yükleme" (geliştirici modu) talimatı; Chrome Web Store / Edge Add-ons yayını ayrı bir karar (hesap ve ücret gerektirir).

---

## 10. Frontend mimarisi

### 10.1 Bileşen hiyerarşisi

```text
IslandApp
└─ IslandShell                     # hit-region raporlama, tema sınıfları, pointer olayları
   └─ IslandSurface (motion.div)   # tek morph eden kapsül: layout + yay animasyonu
      ├─ AmbientGlow               # albüm rengi / AI uyarı ışığı (kenar)
      ├─ ProgressBorder            # Pomodoro ilerleme çizgisi (SVG)
      ├─ IdleView
      ├─ CompactView
      │  ├─ LeadingSlot   → modules/*/Compact (manifestten)
      │  ├─ PrivacyDot
      │  └─ TrailingSlot  → modules/*/Compact
      ├─ ExpandedView
      │  ├─ TabBar (etkin modüllerden, kullanıcı sırasıyla)
      │  └─ TabPanel     → modules/*/Expanded
      └─ Overlays
         ├─ HudOverlay (ses/parlaklık)
         ├─ NotificationCapsule (Bluetooth, batarya, Pomodoro bitti)
         └─ DropTargetOverlay

SettingsApp
├─ OnboardingWizard (ilk açılış: dil → tema → modüller → kısayollar → köprü → bitti)
└─ SettingsLayout
   ├─ GeneralPage (dil, başlangıçta çalıştır, monitör, üst boşluk, ölçek, auto-hide)
   ├─ AppearancePage (Obsidian Dark, Frosted Glass, Pure OLED, Dynamic Album Tint)
   ├─ ModulesPage (aç/kapa + sürükle-sırala)
   ├─ ShortcutsPage
   ├─ AiPage (eşikler, bütçe, Admin anahtarı, köprü eşleştirme)
   ├─ FullscreenPage (politika + kara liste)
   ├─ PrivacyPage (pano kara listesi, verileri sil)
   ├─ LicensePage
   └─ AboutPage (sürüm, güncelleme kontrolü, lisanslar)
```

### 10.2 Modül manifestosu

```ts
export interface IslandModule<Id extends ModuleId = ModuleId> {
  id: Id;
  titleKey: TranslationKey;
  icon: LucideIcon;
  Compact?: React.ComponentType<{ slot: "leading" | "trailing" }>;
  Expanded: React.ComponentType;
  requiredFeature?: Feature;      // lisans kapısı
}
```

Yeni modül eklemek = `modules/<ad>/index.ts` + kayıt satırı. Hangi modülün Compact'te görüneceğine **frontend karar vermez**; Rust hakeminin `island://activities` olayını uygular.

### 10.3 Zustand store'ları

| Store | Durum | Besleyen |
|---|---|---|
| `useIslandStore` | `mode`, `activities`, `hover`, `dragHover`, `overlays`, `visibility` (fullscreen politikası) | `island://*` olayları + yerel hover |
| `useMediaStore` | `snapshot`, `artworkUrl`, `palette`, `caps` | `media://*` |
| `useAiStore` | `readings`, `aggregate` (pencere bazında), `alertLevel`, `activity` | `ai://*` |
| `useSystemStore` | `volume`, `outputs`, `mic`, `privacy`, `brightness`, `power`, `telemetry` | `system://*` |
| `useShelfStore` | `items` | `shelf://*` |
| `useFocusStore` | `session`, `remaining`, `phase` | `focus://*` |
| `useClipboardStore` | `entries`, `pinned` | `clipboard://*` |
| `useScratchpadStore` | `content`, `saving` | yerel + komut |
| `useSettingsStore` | `Settings` (tipli) | `settings://changed` |
| `useLicenseStore` | `entitlements` | `license://changed` |

Kural: store'lar yalnızca IPC'den gelen veriyi tutar ve komut sarmalayıcılarını çağırır; iş mantığı Rust'tadır. Her store kendi aboneliğini bir kez kurar (`ipc/subscribe.ts`) ve pencere gizlenince yüksek frekanslı abonelikler (telemetri) durdurulur.

### 10.4 Animasyon ilkeleri

- Tek bir `IslandSurface` öğesi `layout` animasyonu ile boyut ve köşe yarıçapı değiştirir; içerik `AnimatePresence` ile çapraz geçer.
- Yay parametreleri tek yerde: `theme/motion.ts` (ör. `stiffness: 420, damping: 34, mass: 0.9`; Faz 1'de ince ayar).
- Yalnızca `transform` ve `opacity` canlandırılır; `width/height` değişimi `layout` (FLIP) ile transform'a çevrilir → GPU'da kalır.
- `prefers-reduced-motion` ve Ayarlar'daki "azaltılmış hareket" desteklenir.
- Boştayken sıfır `requestAnimationFrame` döngüsü hedefi: sürekli animasyonlar (ekolayzır, nefes alan ışık) saf CSS'tir ve yalnızca ilgili durumda DOM'dadır.

### 10.5 Cam efekti (dürüst not)

CSS `backdrop-filter`, şeffaf bir WebView'de **masaüstünü değil, yalnızca sayfanın kendi içeriğini** bulanıklaştırır. Gerçek masaüstü bulanıklığı için Windows'un Acrylic/Mica arka planı gerekir; ancak bu tüm dikdörtgen pencereye uygulanır ve kapsülün dışındaki şeffaf alan da bulanık görünür. Pencere bölgesini (`SetWindowRgn`) her animasyon karesinde kapsül şekline göre güncellemek mümkün ama karmaşık ve takılmaya açık. Öneri: Faz 1'de yarı opak, gradyan + ince gürültü dokulu + hairline kenarlıklı "cam" görünümü (gerçek bulanıklık yok, tutarlı ve hızlı); gerçek Acrylic deneysel seçenek olarak sonra (Karar K3).

---

## 11. IPC sözleşmesi

Tüm tipler Rust'ta tanımlanır ve `ts-rs` ile `src/ipc/bindings/` altına üretilir. Komutlar `Result<T, CommandError>` döner:

```rust
#[derive(Serialize, TS)]
pub struct CommandError { pub code: ErrorCode, pub message_key: String, pub detail: Option<String> }
```

`message_key` bir i18n anahtarıdır; arayüz hatayı kullanıcının dilinde gösterir.

### 11.1 Komutlar (frontend → Rust)

| Alan | Komut | Parametreler → Dönüş |
|---|---|---|
| Ada | `island_set_hit_region` | `{ rect: LogicalRect }` → `()` |
| | `island_get_snapshot` | → `IslandSnapshot` (açılışta ilk durum) |
| | `island_set_interactive` | `{ reason: "scratchpad"|"search", on: bool }` → `()` (odak politikası) |
| Medya | `media_get_snapshot` | → `Option<MediaSnapshot>` |
| | `media_control` | `{ session, cmd: MediaCommand }` → `()` |
| AI | `ai_get_state` | → `AiState` |
| | `ai_set_admin_key` / `ai_clear_admin_key` | `{ key }` → `()` (yalnızca kasaya yazar, geri okunmaz) |
| | `ai_test_admin_key` | → `AdminKeyStatus` |
| | `ai_refresh` | → `()` |
| Köprü | `bridge_start_pairing` | → `PairingCode` |
| | `bridge_status` | → `BridgeStatus` |
| | `bridge_unpair` | → `()` |
| Raf | `shelf_list` | → `Vec<ShelfItem>` |
| | `shelf_add_paths` / `shelf_add_text` | → `Vec<ShelfItem>` |
| | `shelf_remove` / `shelf_clear` | → `()` |
| | `shelf_copy` | `{ id }` → `()` |
| | `shelf_start_drag_out` | `{ ids }` → `DragOutcome` |
| Sistem | `system_get_state` | → `SystemState` |
| | `audio_set_volume` | `{ level }` → `()` |
| | `audio_set_default_output` | `{ device_id }` → `()` |
| | `mic_set_muted` | `{ muted, scope }` → `()` |
| | `display_set_brightness` | `{ monitor, level }` → `()` |
| | `telemetry_set_rate` | `{ mode: "panel"|"background" }` → `()` |
| Odak | `focus_start` / `focus_pause` / `focus_resume` / `focus_stop` / `focus_skip` | → `FocusState` |
| Pano | `clipboard_list` | → `Vec<ClipEntry>` |
| | `clipboard_pin` / `clipboard_unpin` / `clipboard_delete` / `clipboard_clear` | → `()` |
| | `clipboard_paste` | `{ id }` → `()` |
| Not | `scratchpad_load` / `scratchpad_save` | → `String` / `()` |
| Ayarlar | `settings_get` / `settings_update` | `SettingsPatch` → `Settings` |
| | `settings_open_window` | `{ page? }` → `()` |
| | `settings_reset` | → `Settings` |
| | `fullscreen_add_current_to_blacklist` | → `String` (exe adı) |
| Lisans | `license_get` / `license_activate` / `license_deactivate` | → `Entitlements` |
| Uygulama | `app_set_autostart` | `{ on }` → `()` |
| | `app_check_update` | → `UpdateInfo` (kullanıcı tetikler) |
| | `app_quit` | → `()` |
| Geliştirici | `dev_set_mock_scenario` | `{ scenario }` → `()` (yalnızca mock modda) |

### 11.2 Olaylar (Rust → frontend)

| Olay | Yük |
|---|---|
| `island://activities` | `Vec<Activity>` (hakem çıktısı) |
| `island://pointer` | `{ inside: bool }` |
| `island://drag-hover` | `{ active: bool }` |
| `island://visibility` | `{ state: "visible"|"hidden"|"click_through", reason }` |
| `media://snapshot` | `Option<MediaSnapshot>` |
| `media://artwork` | `{ url, palette }` |
| `ai://state` | `AiState` |
| `ai://alert` | `{ level: "none"|"amber"|"red", window }` |
| `system://volume` | `VolumeState` (HUD tetikler) |
| `system://brightness` | `{ monitor, level }` (HUD tetikler) |
| `system://audio-devices` | `Vec<AudioDevice>` |
| `system://mic` | `MicState` |
| `system://privacy` | `PrivacyState` |
| `system://power` | `PowerState` |
| `system://bluetooth` | `BluetoothEvent` |
| `system://telemetry` | `TelemetrySample` |
| `shelf://items` | `Vec<ShelfItem>` |
| `focus://tick` | `FocusState` (saniyede 1) |
| `focus://finished` | `{ phase }` |
| `clipboard://entries` | `Vec<ClipEntry>` |
| `settings://changed` | `Settings` |
| `license://changed` | `Entitlements` |
| `bridge://status` | `BridgeStatus` |

Olay adlarının hepsi `src/ipc/events.ts`'te tek bir tip haritasında tutulur; `listen<"media://snapshot">` çağrısı yükün tipini otomatik bilir.

### 11.3 Tauri izinleri (capabilities)

- `island` penceresi: yalnızca yukarıdaki Cova komutları + `core:event` dinleme. `fs`, `shell`, `http` eklentileri **dahil edilmez**.
- `settings` penceresi: ayar, lisans, köprü komutları.
- CSP: `default-src 'self'; img-src 'self' asset: data:; connect-src ipc: http://ipc.localhost`. Uzak URL yüklenmez.

---

## 12. Ayarlar, gizli anahtarlar, i18n, lisans, güncelleyici

### 12.1 Ayarlar

- Dosya: `%APPDATA%\app.cova.desktop\settings.json`, `schema_version` alanıyla. Göçler (`migrations`) `cova-core/settings` içinde, her sürüm için birim testli. Bozuk dosya → yedeklenir (`settings.broken-<tarih>.json`) ve varsayılanlarla devam edilir.
- Yazma: atomik (geçici dosya + yeniden adlandırma), 300 ms birleştirme (debounce).

```text
Settings
├─ general: language (tr|en), autostart, monitor, top_margin_px, width_scale, auto_hide, reduced_motion
├─ appearance: theme (obsidian_dark|frosted_glass|pure_oled|dynamic_album_tint), accent
├─ modules: [{ id, enabled, priority }]
├─ shortcuts: { scratchpad: "Alt+Shift+N", toggle_island, focus_start, ... }
├─ fullscreen: { borderless_mode: hide|click_through, blacklist: [exe] }
├─ ai: { warn_pct: 80, critical_pct: 95, session_token_budget?: u64, admin_api_enabled, claude_dir_override?: path }
├─ shelf: { dwell_ms: 180 }
├─ license: { dev_unlock: bool }   # yalnızca yerel; bkz. §12.4
├─ bridge: { enabled, port, paired_extension_id? }
├─ media: { show_equalizer, per_app_volume }
├─ system: { battery_warn_pct: 20, cpu_warn_pct: 85, telemetry_in_compact }
├─ clipboard: { enabled, max_items: 15, persist_pins, app_blacklist: [exe] }
├─ focus: { presets: [...], sound }
└─ developer: { mock_mode, mock_scenario, log_level }
```

### 12.2 Gizli anahtarlar

Anthropic Admin anahtarı ve köprü belirteci özeti yalnızca `SecretStore` (Credential Manager) içinde; ayar dosyasında, loglarda, hata mesajlarında, çökme raporlarında **asla** yer almaz. `tracing` için alan maskelemesi (`SecretString` tipinin `Debug`'ı `***` yazar).

### 12.3 i18n

- `src/i18n/tr.json` (varsayılan) ve `en.json`; anahtarlar TS'de tiplenir (eksik anahtar derleme hatası).
- Rust tarafında görünen metinler (tepsi menüsü, Windows bildirimleri) aynı JSON'lardan `include_str!` ile okunur; tek doğruluk kaynağı.
- Dil değişimi anında uygulanır (yeniden başlatma yok); tepsi menüsü yeniden kurulur.
- Tarih/saat/sayı biçimi `Intl` ile, dile göre.

### 12.4 Lisans ve özellik bayrakları

```rust
pub enum Feature { AiBridge, AiAdminApi, DropShelf, ClipboardHistory, ExtraThemes, MultiMonitorPick, PerAppVolume }
pub enum Tier { Free, Pro }
pub struct Entitlements { pub tier: Tier, pub features: BTreeSet<Feature>, pub valid_until: Option<DateTime<Utc>>, pub offline_grace_until: Option<DateTime<Utc>> }

pub trait LicenseVerifier: Send + Sync {
    async fn activate(&self, key: &str) -> Result<Entitlements, LicenseError>;
    async fn validate(&self, cached: &CachedLicense) -> Result<Entitlements, LicenseError>;
    async fn deactivate(&self, cached: &CachedLicense) -> Result<(), LicenseError>;
}
```

- Faz 5'te: `DevVerifier` (yerel, geliştirme için) ve `LemonSqueezyVerifier` arayüzü. Lisans doğrulaması bir ağ çağrısıdır; local-first ilkesine istisna olarak açıkça belgelenir, yalnızca anahtar girildiğinde ve haftada bir yapılır, 14 gün çevrimdışı tolerans.
- Kapı iki yerde uygulanır: Rust komutu `Feature` kontrol eder (asıl güvenlik), arayüz kilitli özelliği "Pro" rozetiyle gösterir.
- **Dev/Owner Unlock (onaylı ek):** Yerel geliştirme ve kişisel kullanım için tüm Pro özelliklerin kilidi iki yoldan açılır:
  1. **Ayarlar > Lisans > "Geliştirici kilidini aç"** düğmesi: tek tık, onay iletişim kutusuyla. `license.dev_unlock = true` yazılır; `Entitlements.tier = Pro`, `source = DevUnlock`. Aynı ekrandan tek tıkla geri alınır.
  2. **Yerel geliştirici anahtarı:** Lisans alanına `COVA-DEV-` önekli bir anahtar girilir. Anahtar ağa gönderilmez; `DevVerifier` tarafından yerel olarak doğrulanır (sabit bir genel anahtarla Ed25519 imzası; derleme sırasında `COVA_DEV_PUBKEY` verilmezse geliştirme derlemelerinde gömülü test anahtarı kullanılır).
  - Hata ayıklama derlemelerinde (`debug_assertions`) ve mock modda düğme her zaman görünür. Sürüm derlemelerinde de görünür ama "Owner/Dev" rozetiyle işaretlenir; bu bilinçli bir tercihtir (kişisel kullanım). İleride satışta gizlemek istenirse derleme bayrağı `--features hide-dev-unlock` ile kaldırılır. *(Adım 3/3'te değişti: sürüm derlemesinde varsayılan gizli, bkz. §30.1.)*
  - `Entitlements` içinde `source: LicenseSource { Free, DevUnlock, DevKey, Purchased }` alanı tutulur; arayüz kaynağı gösterir.
- Hangi özelliğin Free/Pro olacağı iş kararıdır (Karar K10). "Görünen her öğe çalışır" kuralı nedeniyle LemonSqueezy entegrasyonu bağlanana kadar arayüzde satın alma düğmesi gösterilmez. *(Adım 3/3'te değişti: lisans hizmeti Polar oldu, bkz. §30.3.)*

### 12.5 Güncelleyici

`tauri-plugin-updater` şablonu: imza anahtarı (`TAURI_SIGNING_PRIVATE_KEY`) CI secret'ında, `latest.json` GitHub Releases'ta. Güncelleme kontrolü bir ağ çağrısıdır; varsayılan "haftada bir, kullanıcı kapatabilir" önerilir. Güncelleme sunucusu (repo herkese açık olmalı veya ayrı bir sunucu) Karar K11.

---

## 13. Veri akış şemaları

### 13.1 Genel akış

```mermaid
flowchart LR
  subgraph OS[Windows / Mock]
    SMTC[SMTC] --- CA[Core Audio] --- PRIV[CapabilityAccessManager] --- WEH[WinEventHook] --- CLIP[Clipboard listener] --- BT[DeviceWatcher]
  end
  subgraph Platform[cova-platform]
    T[Trait uygulamaları]
  end
  subgraph Core[cova-core]
    HUB[Hub] --> ARB[Aktivite hakemi]
    AIAGG[AI birleştirici] --> HUB
    POL[Tam ekran politikası] --> HUB
  end
  subgraph App[src-tauri]
    CMD[Komutlar] --> HUB
    EMIT[emit.rs] 
    HIT[Hit-test döngüsü]
  end
  subgraph UI[React]
    ST[Zustand store'ları] --> COMP[Bileşenler]
    COMP -->|invoke| CMD
  end
  OS --> T --> HUB
  HUB --> EMIT -->|Tauri olayları| ST
  COMP -->|island_set_hit_region| HIT --> T
  BR[cova-bridge WS] --> AIAGG
  EXT[Tarayıcı uzantısı] -->|ws://127.0.0.1| BR
  CLI[~/.claude JSONL] --> AIAGG
  ADM[Admin API - isteğe bağlı] --> AIAGG
```

### 13.2 Claude kullanım verisi

```mermaid
sequenceDiagram
  participant Page as claude.ai sekmesi
  participant CS as content-usage.ts
  participant SW as background.ts
  participant BR as cova-bridge
  participant AG as AI birleştirici
  participant UI as useAiStore / AiBadge
  Page->>CS: Ayarlar > Kullanım açıldı
  CS->>SW: { windows[], resets_at }
  SW->>BR: usage.update (token doğrulanmış bağlantı)
  BR->>BR: şema + sınır doğrulaması
  BR->>AG: UsageReading(source=BrowserBridge, Exact)
  Note over AG: ~/.claude JSONL izleyici → LocalCli (Estimated)
  AG->>AG: öncelik + tazelik → AiState
  AG-->>UI: ai://state, ai://alert (≥80 amber, ≥95 kırmızı)
```

### 13.3 Medya

```mermaid
sequenceDiagram
  participant S as SMTC
  participant M as MediaSource (windows/smtc.rs)
  participant C as media.rs
  participant E as emit
  participant U as useMediaStore
  S->>M: MediaPropertiesChanged
  M->>C: MediaEvent::TrackChanged
  C->>M: artwork(session)
  C->>C: küçült + önbellek + median-cut palet
  C->>E: MediaSnapshot + {url, palette}
  E->>U: media://snapshot, media://artwork
  U->>U: AmbientGlow rengini güncelle
```

### 13.4 Hit-test ve click-through

```mermaid
flowchart TD
  A[Frontend: kapsül dikdörtgeni değişti] -->|island_set_hit_region| B[Rust: bölgeyi sakla]
  C[Zamanlayıcı: 4 Hz uzakta / 60 Hz yakında] --> D{İmleç bölgede mi?}
  D -- Evet --> E[click-through KAPAT] --> F[island://pointer inside=true]
  D -- Hayır --> G{Sol tuş basılı ve üst bölgede mi?}
  G -- Evet --> W{Üst bölgede ≥180 ms kaldı mı?}
  W -- Evet --> H[Bırakma bölgesini aç] --> I[island://drag-hover]
  W -- Hayır --> J
  G -- Hayır --> J[click-through AÇ] --> K[island://pointer inside=false]
```

---

## 14. Riskler ve Windows gerçekleri

| # | Risk | Etki | Önlem |
|---|---|---|---|
| R1 | **Claude limit yüzdesi için resmi API yok.** | Spesifikasyonun "anlık limit yüzdesi" hedefi yalnızca tarayıcı köprüsüyle ve sayfa açıkken kesin karşılanır. | Üç kaynak + "kesin/tahmini" etiketi; seçiciler ayrı ve sürümlü. Kullanıcıya dürüst gösterim. |
| R2 | `~/.claude` JSONL biçimi belgelenmemiş. | Claude Code güncellemesi ayrıştırıcıyı bozabilir. | Toleranslı ayrıştırıcı (bilinmeyen alanları atla, satır bazlı hata), fixture testleri, ayrıştırma hatasında modül "veri yok" der ama çökmez. |
| R3 | claude.ai sayfa yapısı değişebilir. | Köprü veri göndermeyi bırakır. | `selectors.json` sürümlü; uzantı "seçici bulunamadı" durumunu Cova'ya bildirir, arayüz "köprü verisi güncel değil" gösterir. |
| R4 | **RAM hedefi (<50 MB).** WebView2 kendi süreçlerini (tarayıcı, GPU, renderer) açar; bunların toplamı tipik olarak 80–150 MB'tır. | "Toplam 50 MB altı" hedefi büyük olasılıkla tutmaz; Rust süreci ise rahatça 20–30 MB altında kalır. | Ölçüm tanımı netleştirilmeli (Karar K12). Tek WebView, ayarlar penceresi kapanınca yok edilir, ağır kütüphane yok, görseller Rust'ta küçültülür. Faz 1 sonunda gerçek ölçüm raporlanır. |
| R5 | Varsayılan ses cihazı değiştirme belgelenmemiş `IPolicyConfig` ile. | Windows güncellemesi bozabilir. | `Support::Partial`, hata olursa düğme gizlenir ve "Windows ses ayarlarını aç" bağlantısı gösterilir. |
| R6 | Windows'un kendi ses/parlaklık açılır penceresi gizlenemez. | İki HUD aynı anda görünür. | HUD varsayılan kapalı veya "yalnızca Cova üzerinden yapılan değişikliklerde" seçeneği (Karar K4). |
| R7 | Gerçek masaüstü bulanıklığı kapsül şekline uymaz. | "Buzlu cam" hissi CSS ile taklit edilir. | §10.5 ve Karar K3. |
| R8 | SMTC seek ve zaman çizelgesi her uygulamada yok. | İlerleme çubuğu bazen salt okunur. | `can_seek` yeteneğine göre arayüz. |
| R9 | Click-through + hover için imleç yoklaması gerekir. | Küçük ama sıfır olmayan CPU. | Uyarlanabilir hız, düşük seviyeli kanca yok. Faz 1'de ölçülür. |
| R10 | Drop Shelf'te Tauri native bırakma ile HTML5 bırakmanın çakışması. | Tarayıcıdan metin bırakma veya dosya yolu alma sorunlu olabilir. | Faz 4 başında prototip (Karar K14). |
| R11 | Kod imzalama yoksa SmartScreen "bilinmeyen yayımcı" uyarısı verir. | Ticari satışta güven ve indirme oranı düşer. | OV/EV sertifika veya Azure Trusted Signing (ücretli) — Karar K11. |
| R12 | MSI sürüm numarası kısıtı: WiX yalnızca sayısal `major.minor.patch` kabul eder, `-beta` gibi etiketler MSI'da çalışmaz. | Ön sürümlerde derleme hatası. | Sürüm politikası: etiketler `v0.1.0` biçiminde; beta kanalı yalnızca NSIS ile. |
| R13 | Linux geliştirme ortamında Windows kodu gerçekten derlenemez/çalıştırılamaz. | Windows hataları geç fark edilir. | `cova-platform` için Linux'ta `cargo check --target x86_64-pc-windows-msvc`; tam derleme ve smoke test CI'da `windows-latest` üzerinde her PR'da. Görsel doğrulama gerçek Windows makinesinde senin tarafından (Faz sonu kontrol listesi). |
| R14 | Linux'ta Tauri derlemesi için sistem paketleri gerekir (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev` vb.). | İlk kurulum adımı. | Faz 1'de bulut ortamına kurulacak paketler listelenip onayına sunulacak. |
| R15 | "Dynamic Island" Apple'ın ürün adı. | Mağaza metinlerinde kullanmak marka sorunu doğurabilir. | Ürün metinlerinde "dinamik kontrol kapsülü" gibi kendi terimlerimiz; Apple görsellerine benzeyen öğe yok. |
| R16 | Anti-cheat ve tam ekran oyunlar. | Üstte kalan pencere bazı oyunlarda sorun yaratabilir. | Exclusive tam ekranda ada tamamen gizlenir; kanca kullanılmaz. |
| R17 | Pano geçmişi hassas veri tutabilir. | Gizlilik. | Windows standart hariç tutma biçimleri + uygulama kara listesi + varsayılan yalnızca bellek + "geçmişi temizle". |
| R18 | MV3 service worker yaşam döngüsü. | Köprü bağlantısı kopabilir. | 20 sn ping, yeniden bağlanma, son değerin Cova'da önbelleği. |

---

## 15. Kararlar (onaylandı)

Her biri için önerim kalın. Onayladığın veya değiştirdiğin her madde Faz 1 öncesi bu belgeye işlenecek.

| Kod | Karar | Seçenekler | Önerim |
|---|---|---|---|
| **K1** | Rust yapısı | (a) workspace: `cova-core`, `cova-platform`, `cova-bridge`, `src-tauri` · (b) tek crate, `src-tauri/src/platform/` | **(a)** — Linux'ta test ve Windows tip kontrolü kolaylaşır |
| **K2** | Pencere boyutu | (a) sabit en büyük boyut + hit-test click-through · (b) her durumda pencereyi yeniden boyutlandır | **(a)** — akıcı animasyon için |
| **K3** | Cam efekti | (a) CSS ile taklit cam (Faz 1) · (b) gerçek Acrylic + `SetWindowRgn` | **(a)**, (b) sonra deneysel |
| **K4** | Ses/parlaklık HUD'u | (a) her değişimde göster (Windows'unki de görünür) · (b) yalnızca Cova'dan yapılan değişimde · (c) varsayılan kapalı, ayarla açılır | **(b)** varsayılan, (a) seçenek |
| **K5** | Claude yüzdesinin gösterimi | Yalnızca kesin veriyle mi, yoksa token bütçesine göre "~tahmini" yüzde de mi? | **İkisi de**, tahmini olan "~" ve soluk renkle |
| **K6** | Köprünün veri toplama biçimi | (a) yalnızca kullanım sayfası/sohbet açıkken DOM'dan okur · (b) arka planda claude.ai'nin iç (belgelenmemiş) uç noktasını periyodik sorgular | **(a)** — (b) kırılgan ve claude.ai kullanım koşullarıyla çelişebilir |
| **K7** | Köprü taşıması | WebSocket (spesifikasyon) · Native Messaging | **WebSocket** + §9.3 güvenlik önlemleri |
| **K8** | TS tip üretimi | `ts-rs` (kararlı, yalnızca tipler) · `tauri-specta` (komut bağlamalarını da üretir, v2 sürümü RC aşamasında) | **`ts-rs`** |
| **K9** | Sabitlenmiş pano öğeleri | Yalnızca bellek · diske şifreli (DPAPI) | **Diske DPAPI ile şifreli**, geri kalan geçmiş yalnızca bellekte |
| **K10** | Free/Pro ayrımı | — | Öneri: **Free** = Medya, Sistem nabzı, Pomodoro, Hızlı Not, 2 tema, AI (yerel CLI). **Pro** = AI köprüsü + Admin API, Drop Shelf, Akıllı Pano, tüm temalar, monitör seçimi. Karar senin. |
| **K11** | İmzalama ve güncelleme sunucusu | Kod imzalama sertifikası ve herkese açık bir güncelleme kaynağı para/hesap gerektirir | Faz 5'e kadar imzasız derleme; satın alma kararı sende |
| **K12** | RAM hedefinin tanımı | Yalnızca `Cova.exe` · Cova + WebView2 süreçleri toplamı | **Cova.exe < 50 MB**, toplam için ölçüp raporlama (hedef < 120 MB) |
| **K13** | Varsayılan çıkış cihazı değiştirme | Belgelenmemiş `IPolicyConfig` kullan · özelliği çıkar | **Kullan**, bozulursa düğme gizlensin |
| **K14** | Drop Shelf bırakma yöntemi | HTML5 bırakma · Tauri native bırakma · ikisi birden (pencere bazında) | Faz 4 başında prototiple karar |
| **K15** | Windows 10 desteği | Yalnızca Windows 11 · Windows 10 22H2 "en iyi çaba" | **"En iyi çaba"** (Mica yok, Acrylic var) |
| **K16** | Mini ekolayzır | Durum tabanlı animasyon · gerçek ses spektrumu (loopback, CPU maliyeti) | **Durum tabanlı**; gerçek spektrum sonra isteğe bağlı |

### 15.1 Onay kaydı (15 Aralık 2026, Muhittin)

- **K1–K9, K11–K16:** önerilen seçeneklerin tamamı onaylandı (K1-a, K2-a, K3-a, K4-b, K5 ikisi de, K6-a, K7 WebSocket, K8 `ts-rs`, K9 DPAPI, K11, K12, K13, K14, K15, K16).
- **K10:** önerilen Free/Pro ayrımı ve lisans altyapısı onaylandı; **ek koşul:** Ayarlar > Lisans'tan tek tıkla veya yerel geliştirici anahtarıyla tüm Pro özelliklerin kilidini açan Dev/Owner Unlock (§12.4).
- **Ek 1:** Drop Shelf için ~180 ms sürükleme bekleme eşiği (§7.2, §8.C, §13.4).
- **Ek 2:** Ayarlar > AI'da özel `.claude` dizini seçimi (§8.A, §12.1).

---

## 16. Performans bütçesi

| Ölçüt | Hedef | Nasıl ölçülür |
|---|---|---|
| `Cova.exe` özel bellek (boşta) | < 50 MB | Görev Yöneticisi / `GetProcessMemoryInfo`, Faz 1 sonu |
| Cova + WebView2 toplam (boşta) | < 120 MB (K12) | Süreç ağacı toplamı |
| CPU (boşta, Idle mod) | < %1 (tek çekirdek ortalaması, 60 sn) | `perfmon` / `sysinfo` ile CI dışı manuel ölçüm |
| CPU (müzik çalarken Compact) | < %2 | aynı |
| Durum geçişi | 60 FPS'de kare kaybı yok; 120 Hz ekranda 120 FPS | WebView2 DevTools Performans |
| Kurulum boyutu | NSIS < 10 MB, MSI < 12 MB | CI çıktısı |
| Soğuk açılış → kapsül görünür | < 800 ms | log zaman damgaları |
| Frontend paket boyutu (gzip) | < 250 KB JS | `vite build` raporu |

---

## 17. Test stratejisi ve kalite kapıları

**Birim testleri (Rust, `cova-core`):** aktivite hakemi tabloları, ada durum geçişleri, tam ekran politikası, AI birleştirici (öncelik/tazelik), `~/.claude` JSONL ayrıştırıcı (fixture'larla), 5 saatlik blok hesabı, köprü protokol doğrulaması (geçerli/geçersiz/aşırı büyük mesaj), eşleştirme kodu ömrü ve deneme sınırı, ayar göçleri, pano hassas içerik filtresi, raf FIFO sınırı, Pomodoro zamanlayıcı (sanal zamanla).

**Platform testleri:** `MockPlatform` senaryolarının deterministik çıktısı; Windows uygulamaları için CI'da `windows-latest` üzerinde yalnızca güvenle çalıştırılabilenler (ör. `sysinfo`, süreç tarama, ayar dosyası yolu). Gerçek SMTC/ses testleri CI'da mümkün değil (ses cihazı yok) → manuel kontrol listesi.

**Entegrasyon:** `cova-bridge` için gerçek WebSocket istemcisiyle uçtan uca test (eşleştir → hello → usage.update → birleştirici).

**Frontend:** `vitest` + Testing Library — store'lar (sahte IPC ile), modül bileşenleri, hakem çıktısına göre CompactView yuvaları, i18n anahtar tamlığı, `any` yasağı (ESLint).

**Her faz sonunda sıfır hatayla geçmesi gerekenler (spesifikasyondaki kapılar + ekler):**

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace
cargo test --workspace
cargo check -p cova-platform --target x86_64-pc-windows-msvc     # Linux'ta Windows tip kontrolü
npm run typecheck
npm run lint
npm run test
npm run build
CI: windows-latest üzerinde tam derleme yeşil
```

Ek olarak her faz sonunda sana bir "Windows'ta elle kontrol listesi" verilir (ör. "Spotify'da şarkı değiştir, kapsül rengi değişiyor mu?").

---

## 18. CI/CD planı

### `ci.yml` (her push ve PR)

- **linux-checks** (`ubuntu-latest`): sistem paketleri → Rust + Node önbelleği → fmt, clippy, test → npm typecheck/lint/test/build → `cargo check` Windows hedefiyle (`cova-platform`).
- **windows-checks** (`windows-latest`): `cargo check --workspace`, `cargo test -p cova-core -p cova-platform`, `npm run build`, `tauri build --no-bundle` (hızlı derleme doğrulaması).
- **extension** (`ubuntu-latest`): uzantı için `tsc` + paketleme (`.zip` artifact).

### `release-windows.yml` (etiket `v*` veya elle tetikleme)

- `windows-latest`, `tauri-apps/tauri-action` ile `--bundles msi,nsis`.
- Çıktılar: `Cova_<sürüm>_x64_en-US.msi`, `Cova_<sürüm>_x64-setup.exe`, güncelleyici imzaları, uzantı `.zip`.
- Artifact olarak yüklenir; GitHub Release taslağı oluşturma isteğe bağlı (herkese açık yayın senin onayınla).
- Secret'lar (yoksa adım atlanır, derleme yine yeşil): `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, ileride kod imzalama bilgileri.
- WebView2: NSIS/MSI kurulumunda `webviewInstallMode: downloadBootstrapper` (Windows 11'de zaten yüklü; Windows 10 için gerekli).

---

## 19. Faz planı

| Faz | İçerik | Çıktı / kabul ölçütü |
|---|---|---|
| **0** | Bu belge | Onayın |
| **1** | Workspace iskeleti, `cova-core` temel tipler, `cova-platform` trait'leri + **tam mock**, Tauri v2 + React 19 + Tailwind v4 + Framer Motion kurulumu, ada penceresi (şeffaf, çerçevesiz, üstte, görev çubuğunda yok), hit-test döngüsü, Idle/Compact/Expanded yay animasyonları, tema motoru (4 tema), tepsi menüsü, ayar dosyası + göç altyapısı, i18n iskeleti (TR/EN), `ci.yml` | Linux'ta mock ile çalışan ada; Windows CI derlemesi yeşil; bellek/CPU ilk ölçüm raporu |
| **2** | Windows SMTC + medya modülü, kapak/renk motoru, ses/parlaklık HUD, çıkış cihazı değiştirici, mikrofon susturma ve gizlilik noktası, Bluetooth/batarya bildirimleri, telemetri, tam ekran/oyun modu + kara liste, çoklu monitör | Windows elle kontrol listesi geçer |
| **3** | `~/.claude` izleyici ve ayrıştırıcı, AI birleştirici, `AiProvider` + Claude sağlayıcısı, Admin API seçeneği (kasa ile), `cova-bridge` WebSocket sunucusu + eşleştirme, `extensions/cova-claude-bridge` | Uçtan uca köprü testi; claude.ai sayfası o günkü haliyle doğrulanmış |
| **4** | Drop Shelf (içeri/dışarı sürükleme), Pomodoro + ilerleme kenarı, Akıllı Pano (hassas içerik filtreleriyle), Hızlı Not + global kısayol | Elle kontrol listesi; pano filtre testleri |
| **5** | Ayarlar Stüdyosu tamamı, onboarding sihirbazı, lisans/feature-flag katmanı, autostart, güncelleyici şablonu, `release-windows.yml`, kapsamlı `README.md` (kurulum, uzantı yükleme, derleme) | `.msi` ve `.exe` CI artifact'ı; tüm kapılar yeşil |

Her fazın sonunda: kapılar çalıştırılır, sonuç ve bilinen sınırlar raporlanır, bir sonraki faz senin onayınla başlar.

---

## 20. Uygulama notları: Faz 1

Faz 1 kodu bu belgeye göre yazıldı. Belgeden ayrılan ya da belgenin netleştirmediği noktalar aşağıdadır; ilgili bölümler bunlara göre okunmalıdır.

### 20.1 Plandan farklar

| Konu | Belgede | Faz 1'de | Neden |
|---|---|---|---|
| Crate sayısı | `cova-core`, `cova-platform`, `cova-bridge`, uygulama | `cova-bridge` henüz yok | Tarayıcı köprüsü Faz 3 işi; boş crate açılmadı. |
| `AiProvider` trait'i | `cova-core` | `cova-platform/src/traits.rs` | Diğer kaynak trait'leriyle aynı yerde olsun, mock'u tek dosyada uygulanabilsin diye. Hesaplama (`ai.rs`: eşik, birleştirme) `cova-core`'da kaldı. |
| Mock yapısı | tek `mock.rs` | `mock.rs` (trait uygulamaları + 250 ms saat) ve `mock/{rng,catalog,world}.rs` (saf senaryo motoru) | Senaryo motoru zamanı dışarıdan alır; testlerde saat beklemeden deterministik çalışır. |
| Olay hattı | §6 olay merkezi | `cova-platform/src/runtime.rs`: kanalları dinler, `IslandModel` (hakem) üzerinden düzeni hesaplar, `EventSink` ile UI'ya yollar | Tauri'den bağımsız; Linux'ta test edilebilir. |
| Sürükleme bekleme süresi | §7.2 ayrı bileşen | `PointerTracker` içinde (`island.rs`), 180 ms varsayılan, ayarlardan değişir | İmleç döngüsü ve raf tetiklemesi aynı örneği kullanır. |
| Şekil animasyonu | FLIP/`layout` | Genişlik, yükseklik ve köşe yarıçapı yay (spring) ile doğrudan anime edilir | 4 sabit şekil var; doğrudan animasyon daha az kare işi yapar ve içerik kayması olmaz. |
| Dev/Owner Unlock | §12 Lisans ekranı | Ayar alanı (`license.devUnlock`), `hide-dev-unlock` derleme özelliği ve `AppInfo.devUnlockAvailable` hazır. Lisans ekranı ayarlar penceresiyle (Faz 5) gelir. | Faz 1'de ayarlar penceresi yok. |
| Özel `.claude` dizini | §8.A | Ayar alanı (`ai.claudeDirOverride`) hazır; dizin çözümleme ve Ayarlar > AI seçicisi Faz 3'te | Claude okuma katmanı Faz 3 işi. |
| Linux'ta tıklama geçişi | — | İlk `set_ignore_cursor_events(true)` çağrısı pencere gösterildikten sonra yapılır | tao/GTK'de yerel pencere `show()` öncesinde oluşmadığı için gizli pencerede bu çağrı uygulamayı çökertiyordu (Linux sanal ekran denemesinde bulundu). Windows'ta sıra fark etmez. |

### 20.2 Faz 1 ölçümleri (15 Aralık 2026, bulut Linux makinesi)

| Ölçüt | Sonuç | Not |
|---|---|---|
| Çekirdek + mock motoru (pencere yok, `headless_bench`, 20 sn, busy) | RSS 2,8 MB · CPU tek çekirdeğin %0,05'i · 38 olay / 5,3 KB JSON | Rust tarafının kendi maliyeti |
| Tam uygulama, Linux, Xvfb, mock busy, 60 sn | CPU (süreç ağacı) tek çekirdeğin %0,36'sı · RSS: `cova` 141 MB + WebKit süreçleri 187 MB = 328 MB | WebKitGTK'nin arayüz tarafı `cova` sürecinin içinde çalışır ve yazılımla çizim yapılır; Windows/WebView2 rakamları için temsil edici değildir |
| Release ikili boyutu (Linux, paketlemesiz) | 6,2 MB | Frontend gömülü |
| Frontend paket boyutu | JS 151 KB gzip (ham 470 KB) · CSS 21 KB | Bütçe < 250 KB gzip |
| Windows ölçümü | Bekliyor | `scripts/measure-windows.ps1` ile Windows makinede veya CI'daki `rust-windows` işinde alınır; §16 bütçesi (Cova.exe özel bellek < 50 MB, toplam < 120 MB, CPU < %1) bu ölçümle doğrulanır. |

---

*Faz 0 bu belgeyle tamamlandı; Faz 1 kodu ve kalite kapıları tamamlandı (§20). Repo oluşturulmadı, hiçbir yere gönderilmedi.*

## 21. Uygulama notları: Faz 2

Faz 2 (evrensel medya ve donanım/sistem modülleri) bu belgeye göre yazıldı. Netleşen ve ayrılan noktalar:

### 21.1 Modüller ve destek düzeyleri

| Modül | Dosya | API | Destek | Not |
|---|---|---|---|---|
| Medya | `windows/smtc.rs` | `Windows.Media.Control` | Full | Oturum değişimi + oturum olayları, 80 ms birleştirme, 5 sn güvenlik yenilemesi. `SeekTo` yalnızca `can_seek` ise. |
| Kapak ve renk | `artwork.rs`, `cova-core/palette.rs` | `image` | Full | 256 px, `%LOCALAPPDATA%\Cova\cache\artwork\`, en fazla 200 dosya. Median-cut → baskın + vurgu, kontrast düzeltmesi. Arayüz `asset:` protokolüyle okur (kapsam yalnızca bu klasör). |
| Ses | `windows/audio.rs` | Core Audio | Full | Ses/sessiz ve cihaz değişimleri olayla gelir (yoklama yok). |
| Çıkış cihazı | `windows/policy_config.rs` | `IPolicyConfig` (belgelenmemiş) | Partial | Arayüz bulunamazsa `Unsupported`; arayüz cihaz düğmelerini kilitler (`AppInfo.outputSwitching`). |
| Gizlilik | `windows/privacy.rs` | `CapabilityAccessManager` kayıt defteri | Full | `RegNotifyChangeKeyValue` + 3 sn güvenlik yoklaması. Paketli ve paketsiz uygulamalar. |
| Mikrofon susturma | `windows/audio.rs` | `IAudioEndpointVolume` (eCapture) | Full | Varsayılan cihaz veya tüm kayıt cihazları. Tepside de var. |
| Parlaklık | `windows/display.rs` | DDC/CI (`dxva2`) + WMI | Partial | Değişim bildirimi olmadığı için yoklama: WMI 2 sn, DDC/CI 10 sn. WMI paneli DDC'si olmayan ilk (tercihen birincil) monitöre atanır. |
| Güç | `windows/power.rs` | `GetSystemPowerStatus` | Full | 3 sn yoklama; %20 ve döngü başına bir uyarı `cova-core` hakeminde. |
| Bluetooth | `windows/bluetooth.rs` | `DeviceWatcher` (AEP, klasik + BLE) | Full | Filtrede `IsConnected` olduğu için bağlanma `Added`, ayrılma `Removed`. Uç noktalar ad bazında sayılır. Pil `None` (genel API güvenilir değil). Kapsül 4 sn. |
| Ön plan / tam ekran | `windows/foreground.rs` | `SetWinEventHook` + `SHQueryUserNotificationState` | Full | Ön plan + ön plan penceresinin konum değişimi; 2 sn zamanlayıcı exclusive D3D'yi yakalar. |

Açılamayan yerel servis demo verisi göstermez: `unavailable.rs` boş durum bildirir ve komutları `Unsupported` ile reddeder.

### 21.2 HUD

`cova-core/hud.rs` içindeki `HudGate` kararı verir; arayüz yalnızca gösterir (1,5 sn, ada genişken gösterilmez).

- **Yalnızca Cova'dan** (varsayılan): Cova'nın komutu (tekerlek, kaydırıcı) son 600 ms içinde aynı türü işaretlediyse gösterilir. Windows kendi ses katmanını zaten gösterdiği için çift katman olmaz.
- **Her değişimde**: dış değişimler de gösterilir.
- **Kapalı**.

İlk okuma ve monitör değişimi katman açmaz; 0,004'ten küçük oynamalar yok sayılır. Ada üzerinde tekerlek sesi, Shift+tekerlek parlaklığı %2 adımla değiştirir.

### 21.3 Tam ekran politikası

`cova-core/fullscreen.rs::decide`: kara listedeki uygulama veya exclusive D3D/sunum modu → gizli; borderless tam ekran → ayara göre gizli ya da tıklama geçirir; diğerleri görünür. Yalnızca adanın bulunduğu monitördeki tam ekran sayılır. Gizliyken Rust pencereyi her zaman tıklama geçirir tutar (`TauriSink` → imleç döngüsü) ve mikrofon/kamera noktaları ayrı bir küçük kapsülde görünmeye devam eder.

### 21.4 Çoklu monitör ve ölçek

- Pencere `general.monitor` ayarındaki monitörün üst ortasına `topMarginPx` boşlukla yerleşir. Monitör adı (`\\.\DISPLAYn`) platform döngüsüne bildirilir; parlaklık hedefi ve tam ekran kontrolü bunu kullanır.
- `WM_DPICHANGED` (`ScaleFactorChanged`) sonrasında 60 ms gecikmeyle yeniden yerleşir (tao önerilen dikdörtgeni olaydan sonra uygular).
- Monitör takma/çıkarma ve çözünürlük değişimi 3 sn'lik liste karşılaştırmasıyla yakalanır.
- `widthScale` (0,8–1,4): ada CSS ölçeğiyle büyür; pencere ölçek 1'in üstündeyse aynı oranda büyür, tıklama bölgesi ölçekli bildirilir.

### 21.5 Ayar şeması v3

`system.hudMode` (`cova_only` | `always` | `off`) ve `fullscreen { borderlessMode: hide | click_through, blacklist: [exe] }` eklendi; v2 → v3 göçü varsayılanları yazar. Kara liste en fazla 64 exe, küçük harfe ve dosya adına normalize edilir.

### 21.6 Windows'ta doğrulanması gerekenler

Bulut makinesinde Windows yok; bu modüller Windows hedefine derlenip clippy'den geçti ama çalıştırılmadı. Elle test listesi teslim raporundadır ve `docs/faz2-windows-checklist.md` dosyasında tutulur.

## 22. Uygulama notları: Faz 3

Faz 3, §8.A ve §9'daki Claude kullanım motorunu ve tarayıcı köprüsünü ekler. Bu bölüm plandan sapmaları ve Windows ya da tarayıcıda henüz doğrulanmamış noktaları kaydeder.

### 22.1 Yapı

- `cova-core/ai/`: `jsonl` (toleranslı satır ayrıştırıcı, `message.id:requestId` ile tekilleştirme, `<synthetic>` ve sıfır kullanım elenir), `blocks` (saat başına yuvarlanan 5 saatlik bloklar, `resets_at` = blok sonu), `claude_dir` (özel yol > `CLAUDE_CONFIG_DIR` > `%USERPROFILE%\.claude`), `admin` (Admin API yanıtı ve anahtar biçimi), `aggregator` (BrowserBridge > AdminApi > LocalCli, 15 dk bayatlık, `~` tahmini, 80/95 eşikleri), `time` (RFC 3339).
- `cova-core/bridge/`: `pairing` (8 karakter, 5 dk, 5 hatalı deneme, tek kullanım), `rate` (saniyede 10 mesaj), `protocol` (v1 zarfı).
- `cova-bridge` crate'i: yalnızca `127.0.0.1:47631–47635`, köprü kapalıyken port açılmaz; 3 sn içinde `hello`/`pair`, `Origin: chrome-extension://<id>`, 16 KB çerçeve, belirtecin yalnızca SHA-256 özeti saklanır.
- `cova-platform/ai/`: `cli_watcher` (artımlı okuma, yarım satır bekletilir, 24 saatten eski dosyalar atlanır), `admin_api`, `claude` (`AiProvider` uygulaması). `processes.rs` `claude.exe`'yi arar. Etkinlik rozeti: `claude.exe` çalışıyorsa ya da bir CLI günlüğü son 2 dakikada yazıldıysa.
- `AiProvider` arayüzü `refresh`, `configure`, `ingest(ExternalReading)` ve `claude_dir` ile sağlayıcıdan bağımsızdır; Gemini, ChatGPT, OpenRouter aynı arayüzle eklenecek.
- `extensions/cova-claude-bridge/`: Manifest V3 uzantısı. `npm run build:extension` çıktıyı `dist/` altına yazar.

### 22.2 Plandan sapmalar

1. **SecretStore:** Windows'ta `keyring` crate'i yerine `windows` crate'iyle doğrudan Credential Manager (`CredReadW`/`CredWriteW`/`CredDeleteW`) kullanılır. Davranış aynı, bağımlılık daha az. Anahtar ayarlara, günlüğe ya da hata metnine hiç yazılmaz.
2. **Uzantı türleri:** `@types/chrome` yerine kullanılan API'leri kapsayan küçük bir `src/chrome.d.ts` yazıldı (yeni npm paketi eklenmedi).
3. **Zaman ayrıştırma:** `chrono` yerine elle yazılmış RFC 3339 okuyucu.
4. **Bütçe yüzdesi:** `~` tahmini girdi + çıktı + önbellek yazımı tokenlarından hesaplanır; önbellek okuması sayılmaz (sınırları neredeyse etkilemez, sayılırsa yüzde şişer).
5. **Köprü portu:** ayar yoktur; Cova ilk boş portu açar, uzantı 47631–47635'i sırayla tarar.
6. **Bağlantı:** `ClaudeProvider` yalnızca Windows'ta (Native) bağlanır. Linux geliştirmede köprü okumaları mock motorun AI verisine eklenir.
7. **Ayar penceresi:** Faz 5'e kadar ayrı pencere yok; AI ayarları geniş adanın AI sekmesinde dişli düğmesiyle açılır.
8. **Pro kilidi:** K10'a göre köprü ve Admin API Pro'dadır, ama lisans ekranı Faz 5'te geleceği için şimdilik kilitlenmez.
9. **Seçiciler:** `selectors.json` derlemede içerik betiklerine gömülür (web erişimli kaynak olarak açılmaz). Değişince uzantı yeniden derlenir.
10. **İçerik betikleri:** tek sayfalı uygulamada sayfa değişimi yeniden yükleme yapmadığı için her iki betik de `https://claude.ai/*` ile eşleşir ve yolu kendisi denetler.
11. **Ek alanlar:** uzantı `browser` alanı ve ISO `ts` gönderir; Rust ikisini de yok sayar.

### 22.3 Ayar şeması v4

`bridge { enabled, extensionId }` eklendi. Ek kurallar: `warnPct` 1–99, `criticalPct` `warnPct`–100 aralığına çekilir; boş `claudeDirOverride` `null` olur; `sessionTokenBudget` 0 ise `null` olur.

### 22.4 Doğrulanmamış noktalar

- Windows'ta çalıştırılmadı (Credential Manager, `claude.exe` taraması, gerçek `%USERPROFILE%\.claude`).
- claude.ai sayfası canlı olarak açılmadı. `selectors.json` ve banner desenleri kamuya açık sayfa düzenine göre tahmindir; ilk gerçek denemede güncellenmesi beklenir. Okuyucu bulamazsa hiçbir şey göndermez, yanlış veri üretmez.
- Uzantı gerçek Chrome/Edge'e yüklenmedi; TypeScript istemcisi sahte soketle, Rust sunucusu gerçek WebSocket istemcisiyle ayrı ayrı test edildi. Alan adları iki tarafta karşılaştırıldı.

Elle test listesi: `docs/faz3-checklist.md`.

## 23. Uygulama notları: Faz 4

Faz 4, §8.C ve §8.E'deki üretkenlik modüllerini (Drop Shelf, Pomodoro, Akıllı Pano, Hızlı Not) ve köprüye `selector_miss` durumunu ekler. Bu bölüm plandan sapmaları ve Windows'ta henüz doğrulanmamış noktaları kaydeder.

### 23.1 Yapı

- `cova-core/shelf.rs`: 10 öğelik FIFO (`SHELF_CAPACITY`), `plan_drop` (dosya, klasör, görsel, metin, URL; boş ve çok büyük içerik reddedilir), geçici dosya adı `cova-shelf-{id}.{ext}`, `.url` gövdesi `[InternetShortcut]`. Sınırlar: metin 1 MB, görsel 20 MB.
- `cova-core/focus.rs`: saf `FocusTimer` durum makinesi (Klasik 25/5, Uzun 50/10, Özel 1–180 dk), `FocusCommand` (start/pause/resume/stop/skip), `FocusState`, `FocusFinished`.
- `cova-core/clipboard.rs`: `decide` (kapalı, dışlama biçimi, kara liste, boş, çok büyük), `ClipHistory` (sabitlenmemiş son 15, tekrarlar birleşir, sabitlenenler sınırsız), sabitlenenlerin sürümlü dosya biçimi. Metin sınırı 256 KB, dosya sınırı 64 yol.
- `cova-core/shortcut.rs` (kısayol normalleştirme, varsayılan `Alt+Shift+N`), `cova-core/fsutil.rs` (`write_atomic`: geçici dosya + yeniden adlandırma).
- `cova-platform`: `FocusEngine` (tokio, ada gizliyken de çalışır), `ClipboardService` (`AddClipboardFormatListener` + `WM_CLIPBOARDUPDATE`, `CF_HDROP`/`CF_UNICODETEXT` yazma, `SendInput` Ctrl+V), `ProtectedData` (DPAPI `CryptProtectData`), `ShelfDropTarget` (kendi `IDropTarget`), `WindowShell` için `foreground_window` ve `activate`.
- `src-tauri/productivity.rs`: komutlar, olaylar, geçici dosya temizliği ve Hızlı Not odak yönetimi. `src-tauri/shortcuts.rs`: `tauri-plugin-global-shortcut` bağlantısı.
- Arayüz: geniş adada 7 sekme (Medya, AI, Sistem, Raf, Odak, Pano, Not), `ProgressBorder` (SVG `pathLength=1` + `stroke-dashoffset`), Pomodoro bitişi için `NotificationCapsule` türü, `playChime` (WebAudio).
- Dosyalar: raf geçicileri `%LOCALAPPDATA%\Cova\shelf\`, sabitlenen pano öğeleri `%APPDATA%\app.cova.desktop\clipboard-pins.bin`, not `%APPDATA%\app.cova.desktop\scratchpad.md`.

### 23.2 Plandan sapmalar

1. **Bırakma (K14):** Tauri'nin yerleşik bırakması yalnızca dosya yolu verdiği için ada penceresinde `dragDropEnabled: false` yapıldı ve WebView2 alt pencerelerine kendi `IDropTarget`'ımız bağlandı. Bu hedef dosya, metin, URL ve PNG alır. WebView2 alt pencereleri geç oluşabildiği için 1,5 sn sonra bir kez daha bağlanır.
2. **180 ms eşiği:** Raf, basılı fareyle üst bölgede 180 ms bekleyen sürüklemede açılır (`DEFAULT_SHELF_DWELL_MS`, Faz 1'deki `PointerTracker`). Bir pencereyi üstten geçirmek rafı açmaz. Pencere 180 ms'den uzun orada tutulursa ada genişleyebilir, ama pencere sürüklemesi OLE bırakması olmadığı için rafa hiçbir şey eklenmez ve bırakınca ada kapanır.
3. **Dışarı sürükleme:** `drag` crate'i yalnızca dosya sürüklediği için metin ve URL öğeleri geçici `.txt` / `.url` dosyası olarak dışarı sürüklenir. Panoya kopyalamada ise metin olarak (`CF_UNICODETEXT`) yazılır.
4. **DragOut arayüzü kaldırıldı:** Dışarı sürükleme ana iş parçacığında `drag::start_drag` ile yapıldığı için platform katmanındaki ayrı `DragOut` arayüzüne gerek kalmadı.
5. **Pano duraklatma:** `ClipboardService::set_paused` eklendi. Pano geçmişi kapalıyken pencere yordamı panoyu hiç açmaz; yalnızca kayıt dışı bırakmak yerine okuma da yapılmaz.
6. **Pomodoro bildirimi:** Bitiş kapsülü arayüzde değil, Rust hakemi üzerinden (`NotificationKind::FocusFinished`, `RuntimeHandle::notify`) gösterilir; böylece 4 sn süresi ve tıklama bölgesi diğer bildirimlerle aynı kurallara uyar.
7. **Sabitlenenler Windows dışında saklanmaz:** DPAPI yalnızca Windows'ta vardır; Linux geliştirmede sabitlenenler bellekte kalır ve arayüz bunu bildirir.
8. **Pano kara listesi varsayılanı:** `1password.exe`, `keepassxc.exe`, `keepass.exe`, `bitwarden.exe`, `dashlane.exe`, `enpass.exe`. Eşleşme exe dosya adına göredir, büyük/küçük harf duyarsızdır.
9. **Yapıştırma:** Ada `WS_EX_NOACTIVATE` olduğu için tıklamada ön plan kullanıcı uygulamasında kalır; yapıştırma panoya yazıp 60 ms sonra `SendInput` Ctrl+V gönderir. Hızlı Not açıksa önce kapanır ve odak önceki pencereye döner.
10. **selector_miss:** Uzantı beklenen seçicileri 8 sn boyunca bulamazsa Cova'ya `status { selectorMiss }` gönderir; AI panelinde ve AI ayarlarında `selectors.json` güncellemesi gerektiğini söyleyen uyarı çıkar. Seçiciler bulununca uyarı kalkar.

### 23.3 Ayar şeması v5

`focus { preset, customFocusMin, customBreakMin, sound }`, `clipboard { enabled, blacklist }`, `scratchpad { shortcut }` eklendi. Göç var olan değerleri korur, eksik alanları varsayılanla doldurur. Geçersiz kısayol varsayılana döner; özel süreler 1–180 dakikaya çekilir.

### 23.4 Doğrulanmamış noktalar

- Hiçbir şey Windows'ta çalıştırılmadı: OLE bırakma hedefi, `drag` ile dışarı sürükleme, pano dinleyici, DPAPI, `SendInput`, global kısayol ve odak iadesi yalnızca Windows hedefinde derlendi.
- WebView2 alt pencerelerine bırakma hedefinin bağlanması gerçek WebView2'de denenmedi; risk 23.2/1'de anlatıldı.
- claude.ai sayfası hâlâ canlı açılmadı; `selector_miss` uyarısı tam olarak bunu Windows'ta görünür kılmak için eklendi.

Elle test listesi: `docs/faz4-windows-checklist.md`.

---

## 24. Uygulama notları: Faz 5

Faz 5, Ayarlar Stüdyosu'nu, ilk açılış sihirbazını, lisans/özellik katmanını (§12.4, K10), autostart'ı, güncelleyici şablonunu (§12.5), `release-windows.yml`'i ve `README.md`'yi ekler.

### 24.1 Yapı

- `cova-core/license.rs`: `Feature` (ai_bridge, ai_admin_api, drop_shelf, clipboard_history, extra_themes, multi_monitor_pick), `Tier`, `LicenseSource`, `Entitlements`, `LicenseView`; `FREE_THEMES` (obsidian_dark, pure_oled), `theme_allowed`; `COVA-DEV-` anahtar biçimi (`hex("v1|sahip|bitiş")` + `.` + Ed25519 imzası), `verify_dev_key`, `resolve`, `enforce`.
- `cova-core/update.rs`: `UpdateStatus`, `UpdateInfo`, haftalık `due()`.
- `src-tauri/license.rs`: `DevVerifier` (gerçek), `LemonSqueezyVerifier` (yalnızca arayüz, `Unsupported` döner). Anahtar kasada (`SecretStore`), ayar dosyasında yalnızca son 4 karakter (`license.keyHint`).
- `src-tauri/settings_window.rs`: "settings" etiketli pencere `index.html#/<bölüm>` ile istek üzerine açılır, kapanınca yok edilir; konum/boyut `tauri-plugin-window-state` ile hatırlanır (ada penceresi hariç). Zaten açıksa `settings://navigate` ile bölüm değişir.
- `src-tauri/autostart.rs` (`tauri-plugin-autostart`, `--autostart` argümanıyla), `src-tauri/updater.rs` (`tauri-plugin-updater`).
- Komutlar: `settings_open_window`, `onboarding_finish`, `app_set_autostart`, `app_autostart_state`, `app_monitors`, `license_state`, `license_set_dev_unlock`, `license_activate`, `license_clear_key`, `update_status`, `update_check`, `update_install`.
- Arayüz: `src/settings/` (mağaza, ortak denetimler, 12 bölüm, `Onboarding`), `ProLock` kartı (Raf ve Pano panellerinde), `describeError` (`pro_required:<özellik>`, `license_error:<neden>` hatalarını okunur metne çevirir).
- Tepsi: "Ayarlar…" öğesi; Pro temalar kilitliyken soluk ve "(Pro)" ekli.
- Araç: `scripts/dev-key.mjs` (bağımlılıksız; `keygen`, `sign`, `sign --test`). Rust testi betiğin ürettiği test anahtarını doğrular.
- CI: `.github/workflows/release-windows.yml` (elle veya `v*` etiketiyle; `.msi` + `.exe` + uzantı zip'i; etikette taslak sürüm).

### 24.2 Plandan sapmalar ve kararlar

1. **Gerçek kilit Rust'ta:** Her ayar yaması `license::enforce` ile denetlenir; kilitli bir özelliği açmaya çalışan yama `pro_required:<özellik>` ile reddedilir. Raf, pano, köprü ve Admin API komutları da ayrıca denetlenir. Arayüzdeki kilit yalnızca görünümdür.
2. **Kilit kapanınca:** Pro düşünce (Dev Unlock kapatma, anahtar silme/süre dolması) Pro ayarları kapalı olarak kaydedilir ve köprü kapatılır. Kilit yeniden açılınca bu ayarlar kendiliğinden açılmaz; kullanıcı açar. Sihirbazın modül adımı Dev Unlock'u orada sunar ki Pro modüller ilk açılışta açılabilsin.
3. **Owner/Dev rozeti:** Sürüm derlemesinde Dev Unlock açıksa lisans ekranında görünür. `--features hide-dev-unlock` tek tık kilidi hem arayüzden hem komuttan kaldırır. *(Adım 3/3: artık varsayılan, bkz. §30.1.)*
4. **Açık anahtarlar derlemede gömülür:** `COVA_DEV_PUBKEY`, `COVA_UPDATER_PUBKEY` ve `COVA_UPDATER_ENDPOINT` (https zorunlu) `option_env!` ile okunur. Hata ayıklama derlemeleri ayrıca gömülü test tohumunu kabul eder; sürüm derlemesine girmez.
5. **Güncelleyici yapılandırması:** `tauri.conf.json` içinde değil, kodda (`updater_builder`) kurulur. Yapılandırılmamış derlemede eklenti hiç yüklenmez ve hiçbir ağ çağrısı yapılmaz; Ayarlar > Hakkında bunu söyler. Denetim haftalıktır, kapatılabilir; kurulum yalnızca kullanıcı onayıyla olur. Sunucu seçimi (K11) hâlâ açık.
6. **Sihirbaz ayrı pencere değil, Ayarlar penceresinde bir bölümdür** (`#/onboarding`). Mevcut kullanıcılar için v6 göçü sihirbazı tamamlanmış sayar.
7. **Satın alma yok:** Lisans ekranında satın alma düğmesi bulunmaz; yalnızca "satın alma yakında" notu var.
8. **MSI dilleri:** WiX iki MSI üretir (tr-TR, en-US). NSIS tek bir kurulum üretir.
9. **Ayarlar penceresi opak:** Ada şeffaftır; Ayarlar penceresi `:root[data-window="settings"]` ile opak arka plan alır (Pure OLED'de siyah).

### 24.3 Ayar şeması v6

`license.keyHint`, `updates { autoCheck, lastCheckUnixS }`, `onboarding { completed }` eklendi. Göç yeni kurulumda sihirbazı açık bırakır, eski kurulumda tamamlanmış sayar.

### 24.4 Yeni bağımlılıklar

`ed25519-dalek` 3 (varsayılan özellikler kapalı, `fast`), `tauri-plugin-autostart` 2, `tauri-plugin-updater` 2 (`native-tls`, `zip`), `tauri-plugin-window-state` 2. Hepsi §2 ve §12'deki plana dahildir.

### 24.5 Doğrulanmamış noktalar

- Hiçbir şey gerçek bir Windows masaüstünde çalıştırılmadı. Ayarlar penceresinin açılıp kapanması, autostart kaydı, MSI/NSIS kurulumu ve SmartScreen davranışı elle denenmeli.
- Güncelleyici uçtan uca denenmedi (sunucu ve imza anahtarı yok).
- Kurulumlar kod imzası taşımaz.

Elle test listesi: `docs/faz5-windows-checklist.md`.

---

## 25. Tasarım güncellemesi: alt kenarda minik mağara (16 Aralık 2026)

Bu güncelleme modüllere dokunmadan yerleşimi, kabuk geometrisini, taşınabilirliği ve logoyu değiştirir. §7.1–§7.3'teki "üst kenar" tarifinin yerini, aksi belirtilmedikçe bu bölüm alır.

### 25.1 Yerleşim

- `cova-core/dock.rs` (saf geometri, 8 test): `layout(DockInput) -> DockLayout`.
  - Alt kenar: pencere `work_area.bottom`'a sıfır oturur (`y = wa.y + wa.height − pencere yüksekliği`); görev çubuğunun arkasına girmez. Çalışma alanı boş dönerse (bazı sürücüler) monitörün tamamı kullanılır.
  - Üst kenar: eski davranış, `top_margin_px` ile.
  - Yatay: `horizontal_offset` (0..1) adanın boştaki merkezinin çalışma alanındaki oranıdır; 0 ve 1, boştaki adanın kenara 12 px kalacağı noktalardır. Pencere çalışma alanı içinde kırpılır; ağzın pencere içindeki x'i (`anchor_x`) arayüze bildirilir.
  - Mıknatıs: sürüklerken 0, 0,5 ve 1'e çalışma alanı genişliğinin %3,5'i kadar yaklaşınca yapışır; arada serbesttir.
- `src-tauri/window.rs`: `place_at` boyutu ve konumu ayarlar, bırakma bölgesini günceller ve `island://placement { edge, anchorX, dragging }` yayar.
- Ayarlar şeması **v7**: `general.dockEdge` (`bottom` varsayılan, `top`) ve `general.horizontalOffset` (0,5). Göç `v6_to_v7` yalnızca eksik alanları ekler. **Mevcut kullanıcılar da alt kenarın ortasına taşınır** (`topMarginPx` korunur, Üst seçilince yine geçerli olur). Değer 0..1 dışına çıkarsa `sanitized()` kırpar, NaN ortaya döner.

### 25.2 Yatay sürükleme

- Tutamaç kemerin tepesindedir (26×10 px, üzerine gelince görünür); **Alt + sürükle** yüzeyin her yerinden çalışır.
- Arayüz yalnızca `island_drag_start` ve `island_drag_end` gönderir (hareket kare başına bir `island_drag_move`). İmleci Rust okur: pencere imleçle birlikte kaydığı için web görünümünün işaretçi olayları güvenilir değildir. İmleç döngüsü sürükleme sırasında 16 ms'de bir çalışır, tıklama geçişini kapalı tutar ve sol tuş bırakılınca sürüklemeyi kendisi bitirir (`pump_drag`), böylece `pointerup` kaybolsa da sürükleme takılı kalmaz.
- Bırakınca konum yalnızca değiştiyse `settings_update` ile atomik yazılır. Sürüklemeden sonra gelen tıklama yutulur; ada açılmaz.

### 25.3 Mağara kabuğu

- Biçimler (`src/lib/motion.ts`): boşta 108×24, kompakt 256×30 (en fazla iki bilgi), açık 560×268, bildirim 320×40, ince çizgi 64×4. Her biçimin eliptik kemer yarıçapı (`arch.rx/ry`) ve küçük taban yarıçapı (`base`) vardır; kemer tabanın karşısındadır (`cornersFor`).
- Çizim: `border-radius` eliptik köşelerle motion'da yay animasyonuyla değişir. Alt kenarda `transform-origin: 50% 100%`; ada tabana bağlı kalarak yukarı büyür. Açık görünümde sekmeler tabanda, durum satırı kemerin altındadır.
- Işık: `.island-surface.cave` içinde derinlik gölgesi (inset), tabanda tema başına `--cave-glow` sıcak ışık. Dosya sürüklenip ağza gelince (`dragActive`) ışık açılır ve ada raf sekmesiyle açılır: "ağız açılıp dosyayı içeri alır".
- Otomatik gizleme (`general.autoHide`, daha önce hiç uygulanmamıştı): boştaki ada 64×4 ışık çizgisine iner; tıklama bölgesi imleçle yakalanabilsin diye kenara doğru 12 px'e büyütülür. Tutamaç çizgide yoktur; içerik gelince mağara geri açılır.
- Kenar ışığı, ilerleme çizgisi (`cavePath`), ortam ışığı ve HUD adayla aynı ağız noktasına (`Anchor`) oturur. HUD alt kenarda adanın üstünde çıkar. Tam ekranda kalan gizlilik noktaları da aynı noktadadır.
- Tıklama bölgesi `hitRegion(shape, scale, placement)`; Rust'taki bırakma bölgesi alt kenarda ağzın üstünde 360×64 px'tir (180 ms bekleme kuralı aynen geçerli, §7.2).

### 25.4 Logo

- `src/components/ui/CovaLogo.tsx`: gece mavisi kemerli kaya, bal rengi ağız ışığı, iki göz. `variant="mark"` Ayarlar menüsünde ve karşılama sihirbazında; `variant="eyes"` (yalnızca ışık ve gözler) boştaki adanın içinde, çünkü ada zaten mağaranın kendisidir.
- `scripts/make-icons.py` (Pillow, bağımsız araç; proje bağımlılığı değil): aynı geometriyi 16× süper örneklemeyle çizer ve `src-tauri/icons/` altındaki tüm PNG'leri, çok boyutlu `icon.ico`'yu (16–256), yüksek kontrastlı `tray.png`'yi (açık gövde, koyu kontur; açık ve koyu görev çubuğunda okunur) ve uzantının 16/32/48/128 ikonlarını yeniden üretir.

### 25.5 Plandan sapmalar ve notlar

1. Mevcut kurulumlar da alt kenara taşınır (yeni varsayılan herkes için geçerli); eski görünüm Ayarlar > Genel > Kenar > Üst ile geri gelir.
2. Kenar seçimi şimdilik Alt ve Üst'tür; yan kenarlar yoktur.
3. `IslandShell` çerçevesi ölçeklenmemiş koordinatlarda çizilip sol üstten ölçeklenir; böylece ağız konumu genişlik ölçeğinden bağımsız hesaplanır.
4. Rust `image` crate'i eklenmedi; ikonlar Python betiğiyle üretilip depoya konur.

### 25.6 Doğrulanmamış noktalar

- Gerçek Windows'ta denenmedi: görev çubuğu otomatik gizliyken ve görev çubuğu üstte/yanda iken çalışma alanı, sürüklemenin akıcılığı, çoklu monitörde DPI değişimi, yeni ikonların tepside ve Başlat'ta görünüşü.

Elle test listesi: `docs/magara-windows-checklist.md`.

---

## 26. Tasarım güncellemesi: kenardan bakan yaratık ve Odak Stüdyosu (16 Aralık 2026)

Bu bölüm §25'in kabuk biçimlerini ve logosunu değiştirir; yerleşim, yatay sürükleme ve mıknatıslar (§25.1–25.2) aynen geçerlidir.

### 26.1 Kabuk ve gözler

- Biçimler (`src/lib/motion.ts`): boşta **64×16** tam yarım elips (`arch = {rx: 32, ry: 16}`, taban 0), kompakt **200×26** (ortada gözler, iki yanda birer bilgi), açık 560×268 (değişmedi), bildirim 288×34. `cova-core/dock.rs::IDLE_HALF_WIDTH` 32'ye indi; kenarlardaki 12 px pay yeni genişliğe göre hesaplanır.
- Boştaki kabartı temadan bağımsız simsiyahtır (`#040406`); kompakt ve açık görünüm temanın yüzeyini kullanır.
- `src/components/island/Creature.tsx`:
  - `CreatureEyes`: 44×16 birimlik SVG. Ton önceliği: Claude kırmızı (≥%95, `breathe`) > kehribar (≥%80) > müzik (`--tint-a`, albümün baskın rengi) > sakin (`#fff1d6`). Gözler 6–10 sn arası rastgele aralıkla 130 ms kırpılır; azaltılmış harekette kırpılmaz.
  - Bakış: Rust'taki imleç döngüsü `PointerState.gaze` (`Gaze {x, y}`, her eksen −2..2) bildirir. `island.rs::gaze_toward` ağzın merkezinden 260 px içindeki imleci yatayda 70, dikeyde 45 px'lik adımlara çevirir; dışarıda `None`. Olay yalnızca yön adımı değişince gider. Yoklama hızı değişmedi (uzakta 250 ms).
  - Gizlilik: mikrofon kırmızı (`#ef4444`), kamera yeşil nokta gözlerin yanındadır. `PrivacyDots`'un mikrofon rengi de kırmızıya çekildi.
  - Odak: `ProgressBorder` (tüm kabuğun çevresindeki çizgi) kaldırıldı; ilerleme gözlerin çevresindeki ince yuvarlak köşeli halkadadır (`focus-ring`).
  - `PeekEqualizer`: boşta müzik çalarken kabartının sağında 3 çubuklu mikro ses dalgası. Kompakt görünümde medya yuvası zaten ekolayzer gösterir.
  - `CreaturePaws`: Rust `dragHover` bildirip ada raf sekmesiyle açılınca kabuğun iki yanında tabana oturan iki pati belirir (260 ms yaylı giriş).
- Açık görünümde Odak sekmesi yoktur; sekmeler Medya, AI, Raf, Pano, Not, Sistem. Başlıktaki zamanlayıcı düğmesi Odak Stüdyosu'nu açar.

### 26.2 Odak Stüdyosu

- Ayrı pencere: `src-tauri/focus_window.rs`, etiket `focus`, adres `index.html#/focus` (`src/app/route.ts::windowFor`). İzinler `capabilities/focus.json`. Ayarlar penceresi gibi istek üzerine açılır, konumu `window-state` ile hatırlanır. Tepside "Odak Stüdyosu…" öğesi vardır; Ayarlar'daki `focus` rotası bu pencereye yönlendirilir (Ayarlar'da Odak bölümü kaldırıldı).
- İçerik (`src/focus/FocusApp.tsx`): zamanlayıcı kartı (`FocusPanel`; 25/5, 50/10, özel), "Bu oturum" görev etiketi, "Odak sırasında Rahatsız Etmeyin" ve istatistik (bugün, bu hafta; son 7 günün tek renkli çubuk grafiği, çubuk başına ipucu ve ekran okuyucu tablosu; bu haftanın en çok çalışılan 3 etiketi).
- Geçmiş: `cova-core/focus_log.rs` (saf; okuma bozuk kayıtları atlar, 60 günden eskileri ve 2000'i aşanları budar). `FocusFinished.durationMs` eklendi; odak bloğu bitince `productivity.rs::record_focus` bloğu etiketiyle `focus-history.json`'a atomik yazar ve `focus://history` yayar. Komut: `focus_history`. Gün/hafta sınırları arayüzde yerel saate göre hesaplanır (`src/focus/stats.ts`, hafta pazartesi başlar).
- **Rahatsız Etmeyin, plandan sapma:** Windows'un Rahatsız Etmeyin modunu açıp kapatan belgelenmiş bir API yoktur. `Windows.UI.Shell.FocusSessionManager` yalnızca Insider derlemelerinde (10.0.23504+) vardır ve `TryStartFocusSession`/`DeactivateFocus` "Limited Access Feature"dır; belgelenmemiş WNF çağrıları kullanılmadı. Bu yüzden `focus.quietDuringFocus` açıkken odak bloğu sürerken Cova'nın kendi bildirim kapsülleri susar (odak/mola bitişi hariç), Stüdyo da `focus_open_dnd_settings` ile `ms-settings:notifications` sayfasını açar.

### 26.3 Ayar şeması v8

- `focus.taskLabel` (tek satır, en çok 80 karakter; `sanitized` kırpar), `focus.quietDuringFocus` (`false`), `license.autoLocked` (`Feature[]`).
- **Tutarsızlık düzeltmesi (pano/raf):** Free sürüm ilk açılışta `enforce` ile panoyu ve rafı kapatıp diske `false` yazıyordu; Pro açılınca da kapalı kalıyorlardı, yani `clipboard.enabled` varsayılanı fiilen `false` oluyordu. Artık `license::remember_auto_locked` yetki yüzünden kapatılan ve varsayılanı açık olan özellikleri (`RESTORABLE` = Drop Shelf, Akıllı Pano) `autoLocked` listesine yazar; `restore_auto_locked` yetki geri gelince (açılışta veya `license::refresh`) yalnızca bunları açar. Köprü ve Admin API asla kendiliğinden açılmaz; kullanıcının Pro'dayken kendi kapattığı pano kapalı kalır.
- Göç `v7_to_v8`: eksik alanları ekler; Pro izi taşımayan (`devUnlock` kapalı, `keyHint` yok) bir dosyada kapalı duran pano/raf otomatik kilitlenmiş sayılır (Free kullanıcı bunları hiç açamazdı). `general.dockEdge` hiç yazılmamışsa `bottom` olur.
- Varsayılanlar testle sabitlendi (`schema.rs::documented_defaults`): `dockEdge = bottom`, `horizontalOffset = 0.5`, `clipboard.enabled = true`, Hızlı Not `Alt+Shift+N`.
- Sihirbaz: "İlk dosyanı yuvaya sürükle" adımı (kısayollardan sonra). Adım açıkken rafa yeni gelen ilk öğeyi `shelf://items` ile yakalar; Pro'da "Örnek bir not bırak" düğmesi de vardır, Free'de Drop Shelf'in Pro olduğunu söyler.

### 26.4 Logo

- `CovaLogo` (tek varyant): görev çubuğu çizgisi üzerinde koyu kemer (`LOGO_ARCH`), üst kenarında eğime göre döndürülmüş iki pati (`LOGO_PAWS`), arkasında kehribar ışık olan iki çekik göz ve dikey göz bebekleri (`LOGO_EYES`). `variant="eyes"` kaldırıldı (adanın gözleri artık `CreatureEyes`).
- `scripts/make-icons.py` aynı geometriyi çizer: uygulama ikonu gece karosu üzerinde; tepsi ikonu koyu gövde, açık kontur ve parlak gözlerle açık/koyu görev çubuğunda okunur. Tüm `src-tauri/icons/` dosyaları ve uzantı ikonları yeniden üretildi.

### 26.5 Doğrulanmamış noktalar

- Gerçek Windows'ta denenmedi: 64×16 kabartının görev çubuğu çizgisiyle hizası (özellikle %125/%150 ölçekte yarım piksel), göz bebeği takibinin akıcılığı (uzakta 4 Hz yoklama), patilerin OLE sürüklemesi sırasında görünmesi, Odak Stüdyosu penceresinin konum hatırlaması, `ms-settings:notifications` bağlantısı, yeni ikonların tepside ve Başlat'ta görünüşü.

Elle test listesi: `docs/yaratik-windows-checklist.md`.

---

## 27. Aşama 2: Claude limit zekâsı, plan bütçeleri ve Free/Pro dengesi (18 Aralık 2026)

Aşama 1'in (§26) peeking yaratığı, logosu, Odak Stüdyosu penceresi ve şema v8
yapısı olduğu gibi kaldı; bu aşama onların üzerine eklendi.

### 27.1 Plan seçimi ve otomatik bütçe

- `cova-core/ai/plan.rs`: `ClaudePlan` = `pro` (varsayılan), `max5x`, `max20x`,
  `custom`. Ayarlar > AI'da "Claude planı" seçicisi; `custom` seçilince eski
  `sessionTokenBudget` alanı görünür.
- **Hazır bütçeler tahmindir.** Anthropic aboneliklerin 5 saatlik sınırını token
  olarak yayımlamıyor; yardım merkezi yalnızca mesaj sayısı veriyor (Max 5x "en
  az 225", Max 20x "en az 900" mesaj / 5 saat) ve sınırların değişebileceğini
  söylüyor. Kullanılan değerler topluluk aracı Claude-Code-Usage-Monitor'ün
  README'sindeki değerlerdir: Pro 19 000, Max 5x 88 000, Max 20x 220 000 token /
  5 saat. O araç önbellek tokenlarını saymadığı için hazır planlarda yalnızca
  girdi + çıktı sayılır (`BudgetBasis::InputOutput`). Özel bütçe eski davranışı
  korur: girdi + çıktı + önbellek yazımı (`Billable`).
- Tarayıcı köprüsü yokken CLI kullanıcısı ilk açılışta `~%` görür; köprü bağlıysa
  kesin yüzde her zaman önce gelir (§22 önceliği değişmedi).

### 27.2 CLI geçmişi, maliyet ve AI Kullanım Paneli

- `cova-core/ai/history.rs`: her JSONL kaydı saat (UTC) + proje + model kovasına
  eklenir; 92 günle sınırlı. Gün/hafta/ay sınırları arayüzde yerel saate göre
  hesaplanır (`src/aistats/stats.ts`, hafta pazartesi başlar).
- `cova-core/ai/pricing.rs`: **tahmini** maliyet, API liste fiyatlarıyla (önbellek
  yazımı ×1,25, okuması ×0,1). Abonelik ücretini göstermez; tanınmayan model varsa
  toplam "≥" ile gösterilir.
- Ayrı pencere `ai-stats` (`src-tauri/ai_stats_window.rs`, rota `#/ai-stats`,
  izinler `capabilities/ai-stats.json`). Tepside "AI Kullanım Paneli", AI
  sekmesinde "Kullanım paneli" düğmesi açar. İçerik: dönem seçici (gün/hafta/ay),
  günlük çubuk grafik, proje ve model tabloları. Komut: `ai_usage_history`.

### 27.3 Oturum durumu

- `cova-core/ai/status.rs`, son JSONL olayının türü ve yaşından **tahmin**:
  kullanıcı mesajı/araç sonucu → "Claude çalışıyor"; sonucu 15 sn'de gelmeyen araç
  çağrısı → "Onay bekliyor"; 8 sn sessiz kalan metin yanıtı → "Tamamlandı";
  30 dk'dan eski oturum gösterilmez.
- Bilinen sınır: uzun süren bir kabuk komutu da "Onay bekliyor" görünür, çünkü
  JSONL'de izin isteği ayrı bir olay olarak yazılmıyor.

### 27.4 Bildirimler

- `cova-core/ai/notify.rs`: uyarı (varsayılan %80) ve kritik (%95) eşiği her 5
  saatlik pencerede bir kez; pencere kimliği yenilenme zamanının 30 dakikalık
  dilimidir (tarayıcıdan okunan "x sa y dk sonra" her okumada oynadığı için).
- Yenilenme bildirimi yalnızca o pencerede uyarı eşiğine ulaşıldıysa gider; her
  5 saatte bir anlamsız bildirim olmasın diye.
- Masaüstü: `cova-platform/windows/toast.rs`, `ToastNotificationManager` +
  `CreateToastNotifierWithId("app.cova.desktop")`. Yeni bağımlılık yok
  (`windows` crate'ine `UI_Notifications`, `Data_Xml_Dom` özellikleri eklendi).
  Ayarlar > AI > "Windows bildirimleri" (açık). Adadaki kapsül her durumda çıkar.
- Bilinen sınır: bildirim durumu bellekte tutulur; uygulama yeniden başlarsa
  aynı pencere için bir kez daha bildirim gelebilir.

### 27.5 Bayat köprü

- Köprü okuması 15 dakikadan eskiyse AI panelinde "Son güncelleme: X dk önce —
  Yenilemek için tıkla" düğmesi çıkar. `ai_open_usage_page` yalnızca sabit
  `https://claude.ai/settings/usage` adresini varsayılan tarayıcıda açar
  (Windows'ta `explorer.exe <adres>`; yeni eklenti yok). Adres hiçbir girdiden
  alınmaz.

### 27.6 Uzantı dayanıklılığı

- `selectors.json` şema 2, sürüm `2026.12.2`. `usagePage.strategies` sırası:
  `progress` → `aria` (`aria-label`, `aria-valuetext`, `title` içinde yüzde) →
  `text` → `structural` (kısa etiket öğesinden kardeş/üst öğelerde yüzde arar,
  `maxDepth` 3). Şema 1 dosyalar hâlâ okunur.
- Geçersiz CSS seçicisi artık okumayı düşürmez (`qsa` boş döner).
  `validateSelectors` dosyanın şeklini, sürüm biçimini, şemayı ve tüm düzenli
  ifadelerin derlendiğini denetler.
- **İmzalı uzak güncelleme, varsayılan kapalı:** yalnızca uzantı
  `COVA_SELECTORS_URL` (https) ve `COVA_SELECTORS_PUBKEY` (ham Ed25519 açık
  anahtarı, base64) ile derlenirse açılır pencerede "Seçici güncellemelerini
  otomatik al (imzalı)" anahtarı görünür; ikisi de verilmezse özellik yoktur.
  Kullanıcı açarsa service worker günde bir kez zarfı indirir
  (`{payload, signature}`), WebCrypto Ed25519 ile doğrular, şekli denetler ve
  yalnızca daha yeni sürümü `chrome.storage.local`'a yazar. İçerik betikleri
  kayıtlı dosyayı yalnızca anahtar açıkken ve sürüm paketteki dosyadan yeniyse
  kullanır. Kapatınca kayıt silinir. Ed25519 desteklemeyen tarayıcıda paketteki
  dosya kalır. Yeni manifest izni yok; sunucunun CORS başlığı vermesi gerekir.
  İmzalama: `extensions/cova-claude-bridge/scripts/sign-selectors.mjs`
  (`keygen`, `sign`; yalnızca Node `crypto`). Bu depoda adres ve anahtar
  tanımlı değil; CI derlemesinde özellik kapalıdır.

### 27.7 Free / Pro ve 7 günlük deneme

- Free: Drop Shelf 3 öğe (dolunca en eskisinin yerine geçer), Akıllı Pano toplam
  5 öğe (sabitlenenler dahil, en çok 4 sabit). Pro: raf 200, pano geçmişi 200 +
  sınırsız sabit, kesin tarayıcı limiti, Admin API, tüm temalar, monitör seçimi.
- Yeni özellikler `unlimited_shelf`, `unlimited_clipboard`. Kilit Rust'ta kalır
  (`pro_required`).
- Deneme: `license.trialStartedAt` ilk açılışta yazılır, ayrıca anahtar
  zincirine kopyalanır; ikisinden erken olan geçerlidir (ayar dosyasını silmek
  denemeyi yeniden başlatmaz). Süre 7 gün; Ayarlar > Lisans kalan günü gösterir.
  Lisans kaynağı `trial` olarak görünür.
- "Pro'ya Geç" düğmeleri: Ayarlar > Modüller'deki kilitli satırlar, Görünüm'deki
  tema kilidi, raf ve pano sınır uyarıları. Hepsi Ayarlar > Lisans'a götürür;
  orada düğme anahtar alanına odaklanır (satın alma akışı yok).

### 27.8 Ayar şeması v9

- Eklenen: `ai.plan`, `ai.desktopNotifications`, `license.trialStartedAt`.
- Göç `v8_to_v9`: elle bütçe girilmişse `plan = custom` (değer korunur), yoksa
  `pro`; bildirimler açık; deneme boş (ilk açılışta başlar). Free artık raf ve
  panoyu sınırlı kullanabildiği için `autoLocked` içindeki raf ve pano yeniden
  açılır.

### 27.9 Plandan sapmalar

1. "Sınırsız" raf ve pano geçmişi 200 öğelik bir güvenlik tavanıdır (disk ve
   bellek için); sabitlenen pano öğeleri sınırsızdır.
2. Free pano sınırı sabitlenenleri de sayar; deneme biterken fazla sabitler
   silinmez, yalnızca yenisi eklenemez. Raf ise en yeni 3 öğeye indirilir.
3. Mevcut (v8) kullanıcılar da güncellemeden sonraki ilk açılışta 7 günlük
   deneme alır.
4. Free artık rafı ve panoyu sınırlı kullandığı için bu ikisinin Pro kilit
   kartı Free'de görünmez; yerine sınır uyarısı ve "Pro'ya Geç" bağlantısı çıkar.
5. Hazır plan bütçeleri resmî değil, topluluk tahminidir (27.1).

### 27.10 Doğrulanmamış noktalar

- Gerçek Windows'ta denenmedi: masaüstü bildiriminin görünmesi (kurulumla gelen
  Başlat kısayolu ve AUMID gerekir; kurulumsuz `cova.exe` ile görünmeyebilir),
  AI Kullanım Paneli penceresi, `explorer.exe` ile kullanım sayfasının açılması,
  oturum durumunun gerçek Claude Code oturumuyla uyumu.
- `selectors.json` canlı claude.ai sayfasında denenmedi; yeni `aria` ve
  `structural` stratejileri tahminî sayfa yapılarıyla test edildi.
- Uzak güncelleme gerçek bir sunucu ve tarayıcıyla denenmedi (doğrulama Node
  WebCrypto ile test edildi).

Elle test listesi: `docs/asama2-windows-checklist.md`.

---

## 28. Adım 1/3: çalışma kontrolü ve hata günlüğü (18 Aralık 2026)

### 28.1 Kontrol sonucu

- **Mock çalıştırma (Linux, Xvfb 1920×1080):** açılış, alt kenardaki kompakt
  şerit, hover ile alt-ortadan yukarı genişleme ve imleç çıkınca geri kapanma
  sorunsuz. Günlükte hata yok.
- **Kapanış:** Linux'ta SIGTERM süreci zorla bitirir (Tauri sinyal yakalamaz).
  Windows'taki tepsi "Çık" yolu `app.exit(0)` → `RunEvent::Exit` ile raf geçici
  dosyalarını siler, notu diske yazar ve ayarları kaydeder; kod incelendi.
- **Hit-test ve DPI:** imleç fiziksel `GetCursorPos`/`cursor_position`, pencere
  fiziksel `outer_position`, ikisinin farkı `scale_factor` ile mantıksal birime
  bölünüyor; bölge `island_set_hit_region` ile mantıksal geliyor. Yerleşim
  `work_area` (fiziksel) üzerinden `dock::layout` ile hesaplanıyor ve 1,5 ölçek
  testi var. %125/%150'de çarpım hatası bulunmadı; değişiklik yapılmadı.
- **Kilitlenme riski:** ana iş parçacığı çağrıları sırasında tutulan kilit yok.
- **Tepsi sol tık:** zaten adayı aç/kapa yapıyordu (`tray.rs`); değişiklik yok.

### 28.2 Dönen günlük

- `cova_core::diag`: maskeleme (`redact`, `redact_json`), elle yazılmış ZIP
  (stored, CRC32), dosya adı ve saklama kuralları. Yeni bağımlılık yok.
- `src-tauri/src/diagnostics.rs`: `RollingLog` + `LogSink` (`MakeWriter`).
  - Klasör: `%LOCALAPPDATA%\Cova\logs\` (geliştirmede XDG durum klasörü).
  - Ad: `cova-YYYY-MM-DD.log`, sonra `.1.log` … ; gün **UTC**'dir.
  - Parça 5 MB, günde en çok 4 parça (sonrası o gün düşürülür), 7 gün saklanır;
    eski dosyalar açılışta silinir.
  - Her olay diske inmeden `redact` edilir: `sk-ant-…`, `COVA-…`, token/secret/
    password değerleri, 32+ karakterlik belirteçler, kullanıcı klasörü adı.
  - Panik kancası çökme mesajını da günlüğe yazar.
  - Pano, raf ve not içerikleri hiçbir `tracing` çağrısında yer almıyor
    (tarandı); maskeleme ikinci emniyet.

### 28.3 Tanılama paketi ve geri bildirim

- `diag_export_bundle`: İndirilenler'e (yoksa Masaüstü, yoksa geçici klasör)
  `cova-tanilama-YYYYMMDD-HHMMSS.zip` yazar ve Gezgin'de seçili gösterir.
  İçerik: maskelenmiş `settings.json`, `info.txt` (sürüm, işletim sistemi,
  şema, yalnızca lisans düzeyi, monitör boyut/ölçek), son 3 günün günlükleri
  (toplam 8 MB, yeniden maskelenmiş).
- `diag_open_feedback`: tarayıcıda `FEEDBACK_URL` açılır; adrese yalnızca sürüm
  ve işletim sistemi eklenir. **Adres şimdilik gizli deponun issue sayfası;**
  satıştan önce herkese açık bir adresle değiştirilmeli. *(Adım 3/3'te değişti:
  sabit adres kaldırıldı, `COVA_SUPPORT_URL`, bkz. §30.2.)*
- Hakkında'da "Tanılama ve geri bildirim" kartı.

### 28.4 Doğrulanmayanlar

- Gerçek Windows'ta günlük klasörü, Gezgin'de seçili gösterme ve tarayıcı açma
  denenmedi; Linux mock çalıştırmada günlük dosyası yazıldı ve 17 günlük eski
  dosya silindi.

Elle test listesi: `docs/adim1-windows-checklist.md`.

## 29. Adım 2/3: global kısayollar, akıllı pano ve ayar yedekleme (18 Aralık 2026)

### 29.1 Global kısayollar

- `cova-core::shortcut`: `ShortcutAction` (ada aç/kapat, pano, hızlı not, odak,
  medya oynat/duraklat), varsayılanlar `Alt+Shift+Space / V / N / F / P`.
- Şema **v10**: yeni `shortcuts { toggleIsland, clipboard, focus,
  mediaPlayPause }` bölümü (`v9_to_v10` göçü). Hızlı Not kısayolu geriye uyum
  için `scratchpad.shortcut`'ta kaldı.
- Kurallar (`Settings::sanitized`): boş değer = kapalı; geçersiz yazım o işin
  varsayılanına döner; aynı tuş iki işe verilirse öncelik sırasında
  (not > ada > pano > odak > medya) ilki tutulur, sonrakiler kapanır.
- `src-tauri/src/shortcuts.rs`: hepsi tek tutucudan kaydedilir; ayar değişince
  yeniden kaydedilir; her kısayolun kayıt durumu `shortcuts_status` komutu ve
  `shortcuts://status` olayıyla arayüze gider (başka bir uygulama tuşu tutuyorsa
  "kaydedilemedi").
- Ayarlar > **Kısayollar**: düzenle, Kapat, Varsayılan, kayıt durumu; çakışma
  arayüzde engellenir. Hızlı Not bölümündeki eski alan da çalışmaya devam eder.
- **Sapma:** kullanıcı medya için tuş vermedi; `Alt+Shift+P` seçildi.

### 29.2 Akıllı Pano: arama ve dönüşümler

- Arama kutusu (anlık, Türkçe büyük/küçük harf kurallarıyla; metin, önizleme,
  dosya yolu ve kaynak uygulamada arar). `Alt+Shift+V` panoyu açıp kutuya odak
  verir. Klavye odağı Hızlı Not ile aynı tutucudan alınır (`grab_keyboard` /
  `release_keyboard`, iki kullanıcı sayılır); Esc önce sorguyu temizler, ikinci
  Esc odağı önceki pencereye iade eder.
- `release_keyboard` artık odağı yalnızca ada hâlâ öndeyse önceki pencereye
  geri verir; kullanıcı bu arada başka bir uygulamaya tıkladıysa odak çekilmez.
- `cova-core::text_transform`: düz metin (görünmez karakterleri, NBSP'yi, CRLF'yi
  ve satır sonu boşluklarını temizler), JSON biçimlendir, BÜYÜK / küçük harf
  (arayüz dili Türkçe ise i/İ, ı/I kuralıyla), boşluk temizleme.
- `clipboard_copy_transformed`: sonuç panoya yazılır (geçmişe yeni öğe olarak
  düşer), istenirse önceki pencereye yapıştırılır. Yalnızca metin öğelerinde;
  JSON hatası içerik değil satır/sütun söyler.

### 29.3 Ayar yedekleme

- `cova-core::settings::backup`: `{format:"cova-settings", formatVersion:1,
  appVersion, exportedAtUnix, settings}`. Dışa aktarımda `license` ve
  `bridge.extensionId` yoktur; API anahtarları ve köprü belirteci zaten
  ayarlarda değil, işletim sisteminin anahtarlığındadır.
- İçe aktarma sırası: ≤ 1 MiB, JSON, biçim işareti, biçim sürümü, şema sürümü,
  `migrate()` (eski yedekler göç eder, yenisi reddedilir), tipli doğrulama,
  normalleştirme. Lisans ve eşleşme mevcut kurulumdan korunur.
- Free sürümde Pro seçenekleri içeren yedek reddedilmez: o seçenekler Free
  değerinde kalır ve arayüz hangilerinin kapalı kaldığını söyler.
- Ayarlar > Genel > **Yedekleme** kartı: Dışa aktar (İndirilenler, yoksa
  Masaüstü; Gezgin'de seçili gösterir) ve İçe aktar (dosya seçici).

### 29.4 Doğrulama

- Linux mock: v9 ayar dosyası v10'a göç etti; beş kısayol hatasız kaydedildi;
  gerçek tuş basışıyla `Alt+Shift+V` panoyu açıp arama kutusuna odak verdi,
  `Alt+Shift+Space` adayı gizleyip geri açtı.
- Gerçek Windows'ta tuş çakışmaları, `SendInput` ile düz yapıştırma, odak iadesi
  ve dosya seçici denenmedi. Elle test listesi: `docs/adim2-windows-checklist.md`.

## 30. Adım 3/3: satışa hazırlık, release kilidi ve final paketleme (18 Aralık 2026)

### 30.1 Geliştirici kilidi (Dev Unlock) derlemeye göre

- `src-tauri/Cargo.toml`: `default = ["hide-dev-unlock"]`, ayrıca `dev-unlock` özelliği.
- `DEV_UNLOCK_AVAILABLE = debug_assertions || feature "dev-unlock" || !feature "hide-dev-unlock"`.
  Kilit gizliyken hem Lisans ekranındaki anahtar hem `license_set_dev_unlock` komutu kapalıdır.
- `release-windows.yml`: varsayılan gizli. Elle çalıştırmada "Dev Unlock'u gizle"
  kutusu kaldırılırsa `--features dev-unlock` eklenir ve uyarı yazılır; etiketle
  (`v*`) çalışan sürümde kilit hep gizlidir.
- `ci.yml` (`cova-windows-test`): `npx tauri build --no-bundle --features dev-unlock`,
  yani kişisel test paketinde kilit görünür.

### 30.2 Bağlantıların tek yapılandırma noktası

- `src-tauri/src/links.rs`: `COVA_SUPPORT_URL`, `COVA_PURCHASE_URL`,
  `COVA_POLAR_ORG_ID`, `COVA_POLAR_BENEFIT_ID`, `COVA_POLAR_SANDBOX` derleme
  zamanında `option_env!` ile okunur. CI'da depo değişkenlerinden gelir.
- `cova-core/src/links.rs`: yalnızca `https://` (noktalı ana makine, `@` yok) veya
  `mailto:` kabul edilir; boşluk/denetim karakteri ve 512 karakterden uzun adres
  reddedilir. `mailto:` adresine konu ve gövde olarak yalnızca sürüm ve işletim
  sistemi eklenir.
- Gizli deponun issue adresi (`FEEDBACK_URL`) koddan kaldırıldı. **Varsayılan
  adres yoktur:** uygulama adres uydurmaz. Destek adresi verilmediyse "Sorun
  Bildir" düğmesi kapalıdır ve nedenini söyler (tanılama paketi yine çalışır);
  satın alma sayfası verilmediyse "Pro'ya Geç" yalnızca Lisans ekranına gider.
- Yeni komutlar: `license_open_purchase`; `diag_open_feedback` artık
  `COVA_SUPPORT_URL` kullanır. Hata anahtarları `support_link_missing`,
  `purchase_link_missing`.

### 30.3 Lisans: Lemon Squeezy yerine Polar

- **Neden:** Lemon Squeezy'nin kendi API sayfası yeni kayıt almadığını ve
  31 Mart 2027'de kapanacağını yazıyor. Kullanıcı 18 Aralık'ta Polar'ı seçti.
- Polar'ın müşteri portalı lisans uçları (`/v1/customer-portal/license-keys/activate`,
  `/validate`, `/deactivate`) gizli anahtar istemez; uygulamaya gizli değer gömülmez.
- `cova-core/src/polar.rs` (saf mantık): istek gövdeleri, yanıt ayrıştırma,
  kuruluş/avantaj/durum denetimi (`granted`), hata eşleme (403 + "limit" →
  `activation_limit`), `PolarRecord` (etkinleştirme kimliği, cihaz sınırı,
  bitiş, son doğrulama; `Debug` kimliği maskeler), 14 günlük çevrimdışı tolerans,
  24 saatte bir yeniden doğrulama.
- `cova-platform/src/polar.rs`: `reqwest` istemcisi (20 sn zaman aşımı). Ağ
  hatası metni anahtarı içermez (testli).
- `src-tauri/src/license.rs`:
  - Geliştirici anahtarı (`COVA-DEV-`) eskisi gibi yerelde doğrulanır.
  - Diğer anahtarlar Polar'da "Cova · BİLGİSAYAR-ADI" etiketiyle etkinleştirilir;
    anahtar ve kayıt (`polar_license`) Windows Credential Manager'a yazılır.
    Bu bilgisayarda başka bir anahtarın etkinleştirmesi varsa önce o kaldırılır.
  - Öncelik: Dev Unlock > satın alınmış > geliştirici anahtarı > deneme > Free.
  - Yeniden doğrulama mevcut 10 dakikalık deneme döngüsünde, zamanı gelince.
    Polar lisansın geçersiz olduğunu söylerse kayıt silinir; ağ hatası kaydı
    bozmaz. "Şimdi doğrula" (`license_revalidate`) hemen dener.
  - "Bu bilgisayardan lisansı kaldır" (`license_deactivate_device`): Polar'da
    siler, sonra anahtar ve kaydı kasadan siler. İnternet yoksa hiçbir şey silinmez.
- `LicenseView`'a `purchaseConfigured`, `purchase` (cihaz sınırı, son doğrulama,
  çevrimdışı bitiş, bitiş), `purchaseLink`, `supportLink` eklendi.

### 30.4 Kırılgan test

Sorun tek bir testte değil, `IslandApp.test.tsx` dosyasının tamamındaydı; işlemci
yükü altında (paralel çalıştırma veya meşgul makine) 12 çalıştırmadan ~3'ünde
farklı testler düşüyordu. Bulunan nedenler:

1. **Asıl neden (test):** Ada DOM'a girdiği an testler olay gönderiyordu. React,
   mağaza aboneliklerini (`useSyncExternalStore`) aynı commit'in pasif
   efektlerinde kurar; yük altında bu efektler gecikince olay mağazayı değiştiriyor
   ama ekran yenilenmiyordu (mağaza `compact`, DOM `idle`). Testler artık
   `ready()` ile ilk `island_set_hit_region` çağrısını (aynı commit'in pasif
   efekti) bekledikten sonra olay gönderiyor.
2. **Uygulama, `IslandApp.tsx`:** Açılış efekti `t`'ye bağlıydı; dil değişince
   köprü kapanıp yeniden kuruluyor, arada gelen olaylar kayboluyor ve eski anlık
   görüntü yenisinin üzerine yazılıyordu. Bağımlılıktan çıkarıldı (hata metni
   `i18n.t` ile).
3. **Uygulama, `bridge.ts`:** Açılıştaki `getPlacement` ve `licenseState`
   yanıtları, o arada gelen daha yeni `island://placement` / `license://changed`
   olayının üzerine yazabiliyordu. Olaylar sayılıyor; araya olay girmişse yanıt
   atılıyor.
4. **Test yalıtımı:** Dili İngilizceye alan testten sonra her test Türkçe başlar;
   gözler testi ara anlara değil durulmuş son hâle bakar; bekleme üst sınırı 5 sn.

Doğrulama: 10 meşgul döngü altında dosya 20 kez üst üste, tüm paket 3'ü paralel
4 tur çalıştırıldı; hiç düşmedi.

### 30.5 Yasal belgeler

`PRIVACY.md` ve `EULA.md` kökte **taslak** olarak eklendi; köşeli parantezli
alanlar (satıcı, iletişim, iade, uygulanacak hukuk) doldurulmalı ve satıştan
önce hukuki gözden geçirme yapılmalı.

### 30.6 Sapmalar

1. Lemon Squeezy yerine Polar (kullanıcı onaylı).
2. Polar etkin cihaz sayısını döndürmez; ekran "x / 3 kullanımda" yerine
   "Lisans başına en fazla 3 cihaz" gösterir. Sınır Polar ürününde ayarlanır.
3. Varsayılan destek/satın alma adresi uydurulmadı; adres verilmezse ilgili
   düğme bunu açıkça söyler.
4. Etkinleştirme etiketi bilgisayar adını içerir (cihazları Polar panelinde
   ayırt etmek için); PRIVACY.md'de belirtildi.
5. 14 günlük çevrimdışı tolerans §12.4'teki plandan alındı; doğrulama haftalık
   değil günlük (ağ yükü önemsiz, iptaller daha çabuk yansır).

