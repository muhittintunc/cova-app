# Adım 2/3 — Windows elle test listesi

Kurulum: CI'daki `cova-windows-test` paketindeki `cova.exe` veya yükleyici.

## Global kısayollar
- [ ] Not Defteri öndeyken `Alt+Shift+Space`: ada gizlenir; tekrar basınca geri gelir.
- [ ] `Alt+Shift+V`: ada açılır, Pano sekmesi gelir, arama kutusunda imleç yanıp söner; hemen yazabiliyorum.
- [ ] `Alt+Shift+N`: Hızlı Not açılır, Esc ile kapanınca odak Not Defteri'ne döner.
- [ ] `Alt+Shift+F`: Odak Stüdyosu penceresi açılır.
- [ ] Spotify veya YouTube çalarken `Alt+Shift+P`: oynat/duraklat değişir.
- [ ] Ayarlar > Kısayollar: beşi de "Etkin". Birini `Ctrl+Alt+C` yap, Uygula; yeni tuş çalışır, eskisi çalışmaz.
- [ ] Bir satırda başka işin tuşunu yaz (ör. Odak'a `Alt+Shift+V`): uyarı çıkar, kaydedilmez.
- [ ] "Kapat": durum "Kapalı" olur, tuş artık hiçbir şey yapmaz. "Varsayılan" geri getirir.
- [ ] Başka bir programın tuttuğu bir kısayolu (ör. bir oyun aracının) ver: durum "Kaydedilemedi" görünür, uygulama çökmez.
- [ ] Hızlı Not bölümündeki kısayol alanı da hâlâ çalışıyor ve Kısayollar ekranıyla aynı değeri gösteriyor.

## Akıllı Pano
- [ ] Birkaç şey kopyala, aramaya bir kelime yaz: liste anında süzülür; "istanbul" yazınca "İstanbul" geçen öğe bulunur.
- [ ] Esc bir kez: sorgu temizlenir. Esc ikinci kez: odak önceki pencereye döner.
- [ ] Arama kutusundayken başka bir pencereye tıkla: odak geri çekilmez.
- [ ] Bir metin öğesinde sihirli değnek: altı çip görünür; dosya öğesinde değnek yok.
- [ ] Word'den biçimli metin kopyala, "Düz yapıştır": Not Defteri'ne biçimsiz yapışır.
- [ ] `{"a":1,"b":[1,2]}` kopyala, "JSON biçimlendir": panoda girintili JSON; geçersiz JSON'da satır/sütun söyleyen uyarı.
- [ ] "BÜYÜK HARF" Türkçe arayüzde `istanbul` → `İSTANBUL`; "küçük harf" `IŞIK` → `ışık`.
- [ ] "Boşlukları temizle": fazla boşluklar ve boş satırlar sıkışır.
- [ ] Free sürümde (deneme bittiyse) pano 5 öğeyle sınırlı; arama ve dönüşümler çalışır.

## Ayar yedekleme
- [ ] Ayarlar > Genel > Yedekleme > Dışa aktar: İndirilenler'de `cova-ayarlar-….json` oluşur, Gezgin'de seçili açılır.
- [ ] Dosyayı aç: `license`, anahtar veya belirteç yok.
- [ ] Bir ayarı değiştir, sonra İçe aktar ile dosyayı seç: ayar eski hâline döner, "geri yüklendi" yazar.
- [ ] Rastgele bir JSON dosyası seç: anlaşılır hata, ayarlar değişmez.
- [ ] Pro'da alınmış yedeği Free'de içe aktar: hangi Pro özelliklerinin kapalı kaldığı yazılır.
