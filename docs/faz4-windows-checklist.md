# Faz 4: Windows'ta elle test listesi

Hazırlık: `npm ci`, `npm run tauri dev` (ya da `npx tauri build`). Günlük için `set RUST_LOG=info`.
Uzantı için: `npm run build:extension`, sonra `chrome://extensions` (Edge'de `edge://extensions`) → "Paketlenmemiş öğe yükle" → `extensions\cova-claude-bridge\dist`.

## 0. Köprü: selector_miss
- [ ] Uzantı eşleşmişken claude.ai'yi aç. Kullanım sayfası okunamıyorsa ~8 sn sonra AI panelinde "seçiciler güncellenmeli" uyarısı çıkar.
- [ ] Okuma başarılıysa uyarı çıkmaz ya da kaybolur. Bu sonucu bana ilet: `selectors.json` güncellemesi gerekip gerekmediğini buradan anlayacağız.

## 1. Drop Shelf
- [ ] Gezgin'den bir dosyayı adanın üstüne sürükle. ~180 ms bekleyince ada genişler ve Raf sekmesi açılır; bırakınca öğe listede görünür.
- [ ] Bir uygulama penceresini başlık çubuğundan ekranın üstünden hızla geçir. Raf açılmamalı. Pencereyi orada 180 ms'den uzun tutarsan ada genişleyebilir, ama rafa bir şey eklenmez ve bırakınca kapanır.
- [ ] Edge/Chrome'dan seçili metni ve bir bağlantıyı sürükleyip bırak. Metin ve URL öğesi olarak eklenir.
- [ ] Tarayıcıdan bir resmi sürükle. Görsel öğesi olarak eklenir; `%LOCALAPPDATA%\Cova\shelf\` altında `cova-shelf-*.png` oluşur.
- [ ] 11. öğeyi ekle. En eski öğe düşer (10/10 kalır); düşen öğe Cova'nın geçici dosyasıysa diskten de silinir.
- [ ] Bir dosya öğesinde "Panoya kopyala" → Gezgin'de Ctrl+V dosyayı kopyalar. Metin öğesinde kopyala → Not Defteri'nde Ctrl+V metni yapıştırır.
- [ ] Bir öğeyi raftan Gezgin'e ve masaüstüne sürükle (dışarı sürükleme). Dosya kopyalanır; metin öğesi `.txt`, URL öğesi `.url` dosyası olarak gelir.
- [ ] Rafı temizle ve uygulamadan çık. `%LOCALAPPDATA%\Cova\shelf\` boş kalır. Kendi dosyaların (Gezgin'den eklenenler) silinmez.

## 2. Pomodoro
- [ ] Odak sekmesinde 25/5 ile başlat. Adanın etrafında ince ilerleme çizgisi döner.
- [ ] Adayı gizle (tepsiden), 1–2 dk bekle, geri aç. Kalan süre doğru akmış olmalı.
- [ ] Duraklat / devam et / atla / durdur düğmelerini dene. Duraklatınca çizgi soluklaşır ve durur.
- [ ] Özel süreyi 1 dk yap ve başlat. Süre dolunca 4 sn bildirim kapsülü çıkar ve (ses açıksa) kısa bir ses çalar. Ses kapalıyken çalmaz.
- [ ] Molaya geçişte çizginin rengi değişir.

## 3. Akıllı Pano
- [ ] Not Defteri'nden birkaç metin kopyala. Pano sekmesinde en yenisi üstte görünür; aynı metni tekrar kopyalayınca çoğalmaz, üste çıkar.
- [ ] 16. öğeyi kopyala. Sabitlenmemiş öğe sayısı 15'te kalır.
- [ ] KeePassXC (ya da 1Password) öndeyken bir şey kopyala. Geçmişe eklenmez; "kara listedeki uygulamadan kopyalanan kaydedilmedi" notu çıkar.
- [ ] Windows'un hassas olarak işaretlediği bir kopya (ör. bir parola yöneticisinin "kopyala" düğmesi) geçmişe girmez.
- [ ] Bir öğeyi sabitle, Cova'yı kapatıp aç. Sabitlenen öğe geri gelir; `%APPDATA%\app.cova.desktop\clipboard-pins.bin` dosyası okunabilir metin içermez.
- [ ] Not Defteri'ne tıkla, sonra adada bir öğenin "Önceki pencereye yapıştır" düğmesine bas. Metin Not Defteri'ne yapıştırılır.
- [ ] "Geçmişi temizle" sabitlenmemişleri siler, sabitlenenler kalır.
- [ ] Pano geçmişini kapat. Kopyalananlar hiç görünmez (pano okunmaz).
- [ ] Kara listeye bir uygulama ekle ve kaldır; ayar kalıcıdır.

## 4. Hızlı Not
- [ ] Başka bir uygulamada yazı yazarken Alt+Shift+N'ye bas. Ada genişler, Not sekmesi açılır ve klavye odağı not alanına geçer.
- [ ] Bir şeyler yaz, Esc'ye bas. Odak önceki uygulamaya döner ve imleç kaldığı yerdedir.
- [ ] Yazdıktan ~0,5 sn sonra `%APPDATA%\app.cova.desktop\scratchpad.md` güncellenir. Cova'yı kapatıp açınca not yerindedir.
- [ ] Kısayolu (ör. `Ctrl+Alt+K`) değiştir. Yeni kısayol çalışır, eskisi çalışmaz. Başka bir uygulamanın kullandığı kısayolda "kaydedilemedi" uyarısı çıkar.
- [ ] Not açıkken başka sekmeye geçince odak önceki pencereye döner.

## 5. Genel
- [ ] Tam ekran oyun/video sırasında Pomodoro bitişi ve pano olayları adayı öne çıkarmaz (Faz 2 politikası).
- [ ] Görev Yöneticisi'nde boşta bellek ve CPU'yu Faz 1 ölçümüyle karşılaştır; Faz 4 sonrası belirgin artış olmamalı.
