# Kenardan bakan yaratık ve Odak Stüdyosu: Windows elle kontrol listesi

ARCHITECTURE.md §26. `npx tauri build --no-bundle` ile derlenmiş `cova.exe` ile, temiz
bir `%APPDATA%\app.cova.desktop\` klasöründe ve bir de eski (v7) ayar dosyasıyla dene.

## Yaratık

- [ ] Boşta ada ~64×16 px'lik siyah bir kabartıdır; tabanı görev çubuğunun üst kenarına sıfır oturur (100 %, 125 %, 150 % ölçekte).
- [ ] Gözler 6–10 sn'de bir kırpılır; Ayarlar > Genel > Hareketi azalt açıkken kırpılmaz.
- [ ] İmleci kabartının çevresinde (≈250 px) gezdir: göz bebekleri imlece döner; uzaklaşınca ortaya döner.
- [ ] Spotify/YouTube çalarken gözler kapak rengini alır; boşta kabartının sağında 3 çubuklu ses dalgası oynar.
- [ ] Claude kullanımı %80'i geçince gözler kehribar, %95'i geçince kırmızı ve nefes alır (Demo: tepsi > Demo senaryosu > Limit uyarısı).
- [ ] Mikrofon kullanılırken gözün yanında kırmızı nokta görünür.
- [ ] Gezgin'den bir dosyayı kabartıya sürükleyip bekle: iki yanda patiler belirir, ada raf sekmesiyle açılır, bırakınca dosya rafa düşer.
- [ ] Ada kompakt hâlde (medya/AI bilgisi) 200×26 px'tir; gözler ortada, bilgiler iki yanda.
- [ ] Sürükleyerek sola/ortaya/sağa taşı; bırakılan yer yeniden başlatınca korunur (`general.horizontalOffset`).

## Odak Stüdyosu

- [ ] Tepsi > Odak Stüdyosu…, açık adadaki zamanlayıcı düğmesi ve Ayarlar menüsündeki bağlantı aynı pencereyi açar/öne getirir.
- [ ] 25/5 başlat: adada gözlerin çevresinde ince ilerleme halkası döner; pencere kapansa da sayım sürer.
- [ ] "Bu oturum" etiketini yaz, bir odak bloğunu bitir (özel 1 dk): bugün/bu hafta toplamı ve son 7 gün grafiği güncellenir, etiket en çok çalışılanlarda görünür.
- [ ] Uygulamayı yeniden başlat: geçmiş korunur (`focus-history.json`).
- [ ] "Odak sırasında Rahatsız Etmeyin" açıkken odak sürerken Bluetooth/pil bildirimleri adada görünmez; odak bitişi görünür.
- [ ] "Windows bildirim ayarlarını aç" düğmesi Ayarlar > Sistem > Bildirimler sayfasını açar.

## Ayarlar ve sihirbaz

- [ ] Temiz kurulumda (Free) pano kapalı görünür; Ayarlar > Lisans'tan geliştirici kilidini açınca pano ve raf kendiliğinden açılır.
- [ ] Pro'dayken panoyu kapat, kilidi kapat-aç: pano kapalı kalır.
- [ ] Eski v7 dosyasıyla açılış: `schemaVersion` 8 olur, konum ve diğer ayarlar korunur.
- [ ] Sihirbazın "İlk dosyanı yuvaya sürükle" adımında gerçek bir dosya sürükle: "Yakaladı!" yazar.
- [ ] Hızlı Not `Alt+Shift+N` ile açılır.

## Logo

- [ ] Tepsi ikonu açık ve koyu görev çubuğunda okunur; Başlat menüsü ve kurulum ikonları yeni logoyu gösterir.
- [ ] Tarayıcı uzantısının ikonu ve açılır penceresindeki logo yenidir.
