# Cova Gizlilik Politikası

> **TASLAK — HUKUKİ GÖZDEN GEÇİRME GEREKİR.** Bu metin uygulamanın bugünkü
> davranışına göre yazılmış bir başlangıç taslağıdır; hukuki tavsiye değildir.
> Satışa çıkmadan önce bir hukukçuya (KVKK ve satış yapılacak ülkelerin
> kuralları, örneğin GDPR) gözden geçirtilmeli ve köşeli parantezli alanlar
> doldurulmalıdır.

Son güncelleme: [DOLDURULACAK: tarih]
Satıcı / veri sorumlusu: [DOLDURULACAK: ad veya şirket unvanı, adres]
İletişim: [DOLDURULACAK: destek e-postası]

## 1. Özet

Cova yerel öncelikli (local-first) bir Windows uygulamasıdır. Kullanım verisi,
telemetri, reklam veya analitik toplamaz. Verilerin neredeyse tamamı yalnızca
senin bilgisayarında kalır. Bilgisayardan çıkan veriler yalnızca aşağıda
listelenen ve senin başlattığın ya da açtığın işlemlerle sınırlıdır.

## 2. Bilgisayarında kalan veriler

| Veri | Nerede | Not |
|---|---|---|
| Ayarlar | `%APPDATA%\app.cova.desktop\settings.json` | Anahtar ve belirteç içermez |
| Hızlı not | `%APPDATA%\app.cova.desktop\scratchpad.md` | Düz metin |
| Odak geçmişi | `%APPDATA%\app.cova.desktop\focus-history.json` | Son 60 gün |
| Pano geçmişi | Yalnızca bellekte | Uygulama kapanınca silinir |
| Sabitlenen pano öğeleri | `%APPDATA%\app.cova.desktop\clipboard-pins.bin` | Windows DPAPI ile şifreli |
| Raf (Drop Shelf) geçici dosyaları | `%LOCALAPPDATA%\Cova\shelf\` | Raf temizlenince veya uygulama kapanınca silinir |
| Albüm kapağı önbelleği | `%LOCALAPPDATA%\Cova\cache\artwork\` | En fazla 200 küçük görsel |
| Günlükler | `%LOCALAPPDATA%\Cova\logs\` | Günlük döner; anahtarlar, belirteçler ve pano içerikleri maskelenir |
| Lisans anahtarı, Admin API anahtarı, köprü belirteci özeti | Windows Credential Manager | Ayar dosyasına yazılmaz |

Cova ayrıca yalnızca okuyarak şunlara bakar: Windows medya oturumu (şarkı adı ve
kapak), ses ve parlaklık düzeyi, mikrofon/kamera kullanım durumu, batarya ve
Bluetooth bildirimleri, Claude Code'un yerel günlükleri
(`%USERPROFILE%\.claude\projects\`). Bunlar bilgisayardan çıkmaz.

Parola yöneticileri ön plandayken kopyalananlar ve Windows'un "geçmişe alma"
olarak işaretlediği pano içerikleri hiç kaydedilmez.

## 3. Bilgisayardan çıkan veriler

### 3.1 Lisans (Polar)

Satın alınan bir lisans anahtarını girdiğinde Cova, ödeme ve lisans hizmeti
sağlayıcısı Polar'a (Polar Software, Inc., polar.sh) bağlanır:

- **Etkinleştirme:** lisans anahtarı, satıcının Polar kuruluş kimliği ve
  "Cova · BİLGİSAYAR-ADI" biçiminde bir cihaz etiketi gönderilir.
- **Doğrulama:** günde bir kez ve "Şimdi doğrula"ya bastığında; anahtar,
  kuruluş kimliği ve etkinleştirme kimliği gönderilir.
- **Kaldırma:** "Bu bilgisayardan lisansı kaldır" seçildiğinde aynı bilgiler
  gönderilir ve etkinleştirme silinir.

Bu isteklerde IP adresin Polar'a görünür. Satın alma sırasında verdiğin ad,
e-posta ve ödeme bilgileri Polar tarafından işlenir; Cova bunları görmez ve
saklamaz. Polar'ın kendi gizlilik politikası geçerlidir.
[DOLDURULACAK: Polar'ın gizlilik politikası bağlantısı]

Deneme sürümü ve Free sürüm hiçbir ağ çağrısı yapmaz.

### 3.2 Anthropic Admin API (isteğe bağlı)

Yalnızca bir Anthropic Admin API anahtarı girersen Cova, kuruluşunun kullanım
verilerini Anthropic'ten okur. Anahtar yalnızca Anthropic'e gönderilir.

### 3.3 Tarayıcı uzantısı (isteğe bağlı)

Cova Claude Bridge uzantısı yalnızca claude.ai sayfalarındaki kullanım
göstergesini ve limit uyarısı afişlerini okur ve bunu yalnızca bu bilgisayardaki Cova'ya
(`127.0.0.1`) iletir. Sohbet içeriği okunmaz ve hiçbir sunucuya gönderilmez.
İsteğe bağlı imzalı seçici güncellemesi varsayılan kapalıdır; açılırsa yalnızca
bir yapılandırma dosyası indirilir.

### 3.4 Güncelleyici (yapılandırılmışsa)

Güncelleme denetimi açıksa Cova haftada bir güncelleme sunucusuna sürüm ve
platform bilgisiyle istek yapar. Kurulum yalnızca senin onayınla olur.
[DOLDURULACAK: güncelleme sunucusu]

### 3.5 Destek ve geri bildirim

"Sorun Bildir / Geri Bildirim" düğmesi destek sayfasını veya e-posta
uygulamanı açar; Cova hiçbir şeyi kendisi göndermez. Tanılama paketi
(maskelenmiş ayarlar ve günlükler) yalnızca senin bilgisayarına yazılır; onu
paylaşıp paylaşmamak senin kararındır.

## 4. Saklama süreleri

Yerel veriler sen silene veya uygulamayı kaldırıp yukarıdaki klasörleri silene
kadar kalır. Polar'daki lisans kayıtları satıcının ve Polar'ın saklama
kurallarına tabidir. [DOLDURULACAK: satıcının saklama süresi]

## 5. Hakların

KVKK ve uygulanabilir diğer mevzuat kapsamında kişisel verilerine erişme,
düzeltme, silme ve itiraz hakların vardır. Lisans kayıtlarıyla ilgili talepler
için: [DOLDURULACAK: iletişim adresi]. Yerel verileri istediğin an kendin
silebilirsin.

## 6. Çocuklar

Cova 13 yaşın altındaki çocuklara yönelik değildir ve bilerek onlardan veri
toplamaz. [DOLDURULACAK: hedef pazara göre yaş sınırı]

## 7. Değişiklikler

Bu politika değişirse yeni sürüm uygulamanın sitesinde ve sürüm notlarında
yayımlanır.
