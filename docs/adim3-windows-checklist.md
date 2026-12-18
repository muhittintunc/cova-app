# Adım 3/3 — Windows elle test listesi

İki paket kullanılır:
- **Test paketi:** CI'daki `cova-windows-test` içindeki `cova.exe` (Dev Unlock görünür).
- **Satış paketi:** `release-windows` iş akışının `cova-windows-installers` içindeki `.exe` / `.msi` (Dev Unlock gizli).

## Dev Unlock
- [ ] Test paketi: Ayarlar > Lisans'ta "Tüm Pro özellikleri aç (geliştirici)" görünür, onayla açılır, "Owner/Dev" rozeti çıkar.
- [ ] Satış paketi: aynı ekranda bu anahtar **yok**; ilk açılış sihirbazının modül adımında da Dev Unlock önerilmiyor.
- [ ] Satış paketi: deneme süresi (7 gün) ve kalan gün görünüyor.

## Bağlantılar (depo değişkenleri tanımlı değilken)
- [ ] Ayarlar > Hakkında: "Sorun Bildir / Geri Bildirim" kapalı, altında "destek adresi tanımlı değil" yazıyor; "Tanılama Paketini Dışa Aktar" çalışıyor.
- [ ] Görünüm'deki kilitli tema kartında "Pro'ya Geç": tarayıcı açılmıyor, Lisans ekranına gidiyor.
- [ ] Lisans ekranının altında "Bu derlemede satın alınan lisans etkinleştirilemez" notu var.

## Bağlantılar (değişkenler tanımlıyken)
`COVA_SUPPORT_URL`, `COVA_PURCHASE_URL` depo değişkeni olarak eklenip paket yeniden derlendikten sonra:
- [ ] "Sorun Bildir": web adresi ise tarayıcıda açılır; `mailto:` ise e-posta uygulaması konu ve sürüm bilgisiyle açılır.
- [ ] "Pro'ya Geç": satın alma sayfası tarayıcıda açılır ve Studio Lisans ekranına geçer.

## Polar lisansı (önce Polar sandbox'ta dene)
Polar sandbox'ta bir ürün + License Key avantajı (etkinleştirme sınırı 3) oluştur, `COVA_POLAR_ORG_ID` ve `COVA_POLAR_SANDBOX=1` ile derle.
- [ ] Deneme anahtarını gir, Etkinleştir: Pro açılır, kaynak "Satın alınmış lisans", "Lisans başına en fazla 3 cihaz", son doğrulama bugün, internetsiz çalışma tarihi 14 gün sonrası.
- [ ] Polar panelinde etkinleştirme "Cova · BİLGİSAYAR-ADI" etiketiyle görünüyor.
- [ ] Yanlış anahtar: "Bu anahtar bulunamadı" hatası, Pro açılmaz.
- [ ] Aynı anahtarı 4. bir cihazda (veya 3 etkinleştirme doldurup) dene: "cihaz sınırına ulaştı" hatası.
- [ ] İnterneti kes, "Şimdi doğrula": "Lisans sunucusuna ulaşılamadı", Pro açık kalır.
- [ ] İnternet yokken "Bu bilgisayardan lisansı kaldır": hata çıkar, lisans silinmez.
- [ ] İnternet varken "Bu bilgisayardan lisansı kaldır", onayla: Pro kapanır (deneme bitmişse Free), Polar panelinde etkinleştirme silinmiş.
- [ ] Polar panelinde anahtarı iptal et (revoke), Cova'da "Şimdi doğrula": Pro kapanır, "iptal edilmiş" hatası.
- [ ] Windows Credential Manager'da `license_key` ve `polar_license` girdileri var; `settings.json` içinde yalnızca son 4 karakter.
- [ ] `%LOCALAPPDATA%\Cova\logs\` günlüklerinde anahtar veya etkinleştirme kimliği görünmüyor.

## Belgeler
- [ ] `PRIVACY.md` ve `EULA.md` içindeki köşeli parantezli alanlar dolduruldu ve hukuki gözden geçirme yapıldı (satıştan önce).
