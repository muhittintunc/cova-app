# Faz 5: Windows'ta elle test listesi

Hazırlık: Actions > release-windows > son çalışma > `cova-windows-installers` artifact'ını indir.
Kaynaktan denemek için: `npm ci`, `npm run tauri dev`.

## 1. Kurulum
- [ ] `Cova_0.1.0_x64-setup.exe` ile kur. SmartScreen uyarısı çıkarsa "Ek bilgi > Yine de çalıştır". Kurulum yönetici izni istemez.
- [ ] Başlat menüsünde "Cova" görünür; açınca ada ekranın üstüne gelir.
- [ ] Ayarlar > Uygulamalar'dan kaldır. Sonra MSI'ı (tr-TR) kur ve aynı şekilde dene.

## 2. İlk açılış sihirbazı
- [ ] İlk açılışta "Cova'ya hoş geldin" penceresi açılır (Adım 1/7).
- [ ] Dil adımında English seçince metinler anında İngilizceye döner.
- [ ] Tema adımında yalnızca Obsidian Dark ve Pure OLED seçilebilir; diğerleri kilitli.
- [ ] Modüller adımında "Tüm Pro özellikleri aç" onay sorar; onaylayınca Pro modüller açılabilir.
- [ ] Kısayol adımında Alt+Shift+N'yi değiştir; yeni kısayol Hızlı Not'u açar.
- [ ] Son adımda bitir. Pencere kapanır, uygulamayı yeniden açınca sihirbaz bir daha çıkmaz.
- [ ] Ayarlar > Hakkında > "İlk açılış sihirbazını yeniden aç" sihirbazı tekrar açar. "Atla" her adımda sihirbazı bitirir.

## 3. Ayarlar Stüdyosu
- [ ] Tepsi > Ayarlar… pencereyi açar. Pencere zaten açıkken tekrar tıklayınca öne gelir, ikinci pencere açılmaz.
- [ ] 12 bölümün hepsi açılır; her değişiklikte sağ üstte kısa süre "Kaydedildi" görünür.
- [ ] Pencereyi taşı, boyutunu değiştir, kapat, yeniden aç: konum ve boyut hatırlanır.
- [ ] Genel > Adanın monitörü: Free'de yalnızca "Ana monitör" seçilebilir; Pro'da "İmlecin olduğu monitör" ve gerçek ekranların listelenir.
- [ ] Genel > Üst boşluk ve genişlik kaydırıcıları adayı anında taşır.

## 4. Lisans
- [ ] Free'de Raf ve Pano sekmelerinde "Pro gerekli" kartı ve "Lisansa git" düğmesi çıkar; düğme Ayarlar > Lisans'ı açar.
- [ ] Tepside Pro temalar soluk ve "(Pro)" ekli.
- [ ] Ayarlar > Lisans > "Tüm Pro özellikleri aç": onay sorar; vazgeçince değişmez, onaylayınca Pro olur ve tepsi temaları açılır.
- [ ] Sürüm derlemesinde Dev Unlock açıkken "Owner/Dev" rozeti görünür.
- [ ] Kilidi kapat: Raf ve Pano kapanır, köprü kapanır. Yeniden açınca kendiliğinden açılmazlar (bilinçli).
- [ ] Rastgele bir `COVA-DEV-abc.def` girip etkinleştir: "Anahtar biçimi bozuk." ya da "Anahtar imzası doğrulanamadı." hatası görünür.
- [ ] `COVA_DEV_PUBKEY` ile derlenmiş bir sürümde `node scripts/dev-key.mjs sign <tohum> "Ad" 30` ile üretilen anahtar Pro'yu açar, sahibi ve bitiş tarihini gösterir. Alan yalnızca son 4 karakteri gösterir.
- [ ] Windows Kimlik Bilgisi Yöneticisi'nde anahtar "Cova/" ile başlayan bir kayıt olarak görünür; `%APPDATA%\app.cova.desktop\settings.json` içinde anahtarın tamamı yoktur.

## 5. Autostart
- [ ] Genel > "Windows açılışında başlat" aç. Görev Yöneticisi > Başlangıç uygulamaları'nda Cova görünür.
- [ ] Oturumu kapatıp aç: Cova kendiliğinden başlar.
- [ ] Ayarı kapat: Başlangıç listesinden kalkar.

## 6. Güncelleyici
- [ ] Yapılandırılmamış derlemede Ayarlar > Hakkında "güncelleme kaynağı tanımlı değil" der ve ağ çağrısı yapmaz (isteğe bağlı: Kaynak İzleyicisi'nde Cova'nın bağlantısı olmamalı).
