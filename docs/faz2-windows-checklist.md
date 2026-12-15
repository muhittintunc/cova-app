# Faz 2: Windows'ta elle test listesi

Hazırlık: `npm ci`, ardından `npm run tauri dev` (veya `npx tauri build` ve `target\release\cova.exe`).
Günlük için `set RUST_LOG=info`. Her servis açılırken ya "platform hazır" ya da "… kullanılamıyor: neden" satırı yazılır.

## 1. Medya (SMTC) ve renkler
- [ ] Spotify'da (veya tarayıcıda YouTube) şarkı çalınca ada compact olur; başlık, sanatçı ve kaynak uygulama doğru.
- [ ] Kapak adada görünür; `%LOCALAPPDATA%\Cova\cache\artwork\` içinde 256 px PNG oluşur.
- [ ] Ambient ışık ve ekolayzer çubukları kapak renginde; şarkı değişince renk değişir.
- [ ] Oynat/duraklat, ileri, geri çalışır. İlerleme çubuğunda tıklamak `SeekTo` yapar (ileri sarılamayan kaynakta çubuk pasif).
- [ ] Uygulamayı kapatınca medya adadan kalkar.

## 2. Ses ve çıkış cihazı
- [ ] Panelde ses kaydırıcısı ve sessiz düğmesi Windows sesini değiştirir; Windows'tan değişince kaydırıcı anında güncellenir.
- [ ] Ada üzerinde fare tekerleği sesi %2 adımla değiştirir ve 1,5 sn HUD görünür.
- [ ] Windows ses tuşlarıyla değişimde HUD görünmez (varsayılan "Yalnızca Cova'dan"). Tepside "Her değişimde" seçince görünür, "Kapalı"da hiç görünmez.
- [ ] Çıkış cihazı düğmesiyle hoparlör ↔ kulaklık geçişi çalışır; Windows ses ayarlarında varsayılan değişir.
- [ ] USB/Bluetooth kulaklık takıp çıkarınca cihaz listesi kendiliğinden güncellenir.

## 3. Gizlilik ve mikrofon
- [ ] Teams/Zoom/Discord'da mikrofon açılınca turuncu, kamera açılınca yeşil nokta çıkar; kapanınca birkaç saniyede kaybolur.
- [ ] Noktanın ipucunda uygulama adı görünür.
- [ ] Paneldeki ve tepsideki "Mikrofonu sustur" Windows'ta mikrofonu susturur; tepsideki onay işareti gerçek durumu gösterir.

## 4. Parlaklık
- [ ] Dizüstü dahili ekranda Sistem panelinde parlaklık kaydırıcısı görünür ve çalışır.
- [ ] Harici monitörde (DDC/CI açıkken) kaydırıcı çalışır; DDC/CI kapalı monitörde kaydırıcı görünmez.
- [ ] Shift + tekerlek parlaklığı değiştirir ve HUD gösterir.
- [ ] Windows'tan (Fn tuşu veya Hızlı Ayarlar) parlaklık değişince kaydırıcı birkaç saniye içinde güncellenir.

## 5. Güç ve Bluetooth
- [ ] Pil yüzdesi ve şarj durumu doğru.
- [ ] Şarj kablosu çıkarılıp pil %20'nin altına düşünce bir kez uyarı gelir; aynı boşalmada tekrar gelmez, şarja takıp çıkarınca yeniden kurulur.
- [ ] Bluetooth kulaklık bağlanınca "bağlandı", ayrılınca "ayrıldı" kapsülü 4 sn görünür. Cova açılırken zaten bağlı cihazlar kapsül göstermez.

## 6. Tam ekran ve oyun modu
- [ ] Exclusive tam ekran oyunda (ör. eski bir DirectX oyunu) ada görünmez ve tıklama almaz.
- [ ] Borderless tam ekran (YouTube tam ekran, çoğu modern oyun) ada varsayılan olarak gizlenir; `fullscreen.borderlessMode = click_through` ayarında görünür kalır ama tıklamalar alttaki uygulamaya geçer.
- [ ] PowerPoint sunum modunda ada gizlenir.
- [ ] Kara listeye bir exe eklenince (`settings.json` → `fullscreen.blacklist`, ör. `"valorant.exe"`) o uygulama öndeyken ada gizlenir.
- [ ] Ada gizliyken mikrofon kullanılırsa turuncu nokta yine de üstte görünür.
- [ ] Tam ekran başka monitördeyse adanın olduğu monitörde ada görünür kalır.
- [ ] Masaüstüne (Win+D) dönünce ada geri gelir.

## 7. Çoklu monitör, DPI, ölçek
- [ ] `general.monitor` → belirli monitör seçilince ada o monitörün üst ortasına taşınır.
- [ ] Farklı ölçekli (100% / 150%) iki monitörde ada keskin ve ortada; ölçeği Windows ayarlarından değiştirince yeniden yerleşir.
- [ ] Monitör takıp çıkarınca ve çözünürlük değişince ada birkaç saniye içinde yeniden ortalanır.
- [ ] `topMarginPx` ve `widthScale` (0,8 / 1,0 / 1,4) değişince ada hemen güncellenir; 1,4'te genişlemiş ada kesilmez.
- [ ] Ölçekli adada tıklama alanı adanın görünen sınırıyla örtüşür (kenarın dışı tıklamayı alttakine geçirir).

## 8. Kaynak tüketimi
- [ ] `scripts/measure-windows.ps1` ile boşta CPU ve RAM ölçümü; sonucu bana iletirsen rapora eklerim.
