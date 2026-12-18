# Aşama 2: Windows ve tarayıcı elle kontrol listesi

ARCHITECTURE.md §27. Masaüstü bildirimleri Başlat kısayolu gerektirdiği için
`cova-windows-installers` içindeki kurulumla dene; bir de eski (v8) ayar
dosyasıyla aç.

## Plan ve bütçe

- [ ] Temiz kurulumda Ayarlar > AI > Claude planı "Claude Pro" seçilidir (yanında ~19 B token / 5 sa); tarayıcı köprüsü kapalıyken AI sekmesinde `~%` görünür.
- [ ] Max 5x / Max 20x seçince yüzde hemen küçülür; "Özel bütçe" seçince token alanı görünür ve girilen değer kullanılır.
- [ ] v8 ayar dosyasında `sessionTokenBudget` doluysa açılışta plan "Özel bütçe" olur ve değer korunur; boşsa "Claude Pro" olur.

## Claude Code oturumu ve geçmiş

- [ ] Claude Code'da bir istek gönder: AI sekmesinde "Claude çalışıyor" görünür.
- [ ] İzin isteyen bir araç çağrısında ~15 sn sonra "Onay bekliyor" görünür; onaylayınca "Claude çalışıyor"a döner.
- [ ] Yanıt bitince ~8 sn sonra "Tamamlandı" görünür; 30 dk sonra satır kaybolur.
- [ ] Tepside "AI Kullanım Paneli" ve AI sekmesindeki "Kullanım paneli" aynı pencereyi açar/öne getirir.
- [ ] Panelde Gün/Hafta/Ay geçişi toplamları değiştirir; proje ve model tabloları dolu, maliyet "tahmini" notuyla gösterilir.
- [ ] `.claude` klasörü olmayan bir kullanıcıda "Henüz Claude Code geçmişi yok" görünür.

## Bildirimler

- [ ] Demo: tepsi > Demo senaryosu > Limit uyarısı. %80 ve %95'te birer kez Windows bildirimi ve ada kapsülü çıkar; aynı pencerede tekrar gelmez.
- [ ] 5 saatlik pencere yenilenince "Claude limiti yenilendi" bildirimi yalnızca o pencerede uyarı görüldüyse gelir.
- [ ] Ayarlar > AI > "Windows bildirimleri" kapalıyken Windows bildirimi gelmez, ada kapsülü yine çıkar.
- [ ] Kurulumsuz `cova.exe` ile bildirim görünmüyorsa not al (AUMID kısayolu gerekir).

## Bayat köprü

- [ ] Köprü bağlıyken claude.ai sekmesini kapat, 15 dk bekle: "Son güncelleme: X dk önce — Yenilemek için tıkla" çıkar.
- [ ] Tıklayınca varsayılan tarayıcıda `https://claude.ai/settings/usage` açılır; okuma gelince düğme kaybolur.

## Uzantı

- [ ] `npm run build:extension` çıktısını yükle; canlı kullanım sayfasında yüzdeler okunur. Okunamazsa açılır penceredeki "seçiciler (v2026.12.2) eşleşmedi" uyarısını ve Cova'daki uyarıyı not al.
- [ ] Adres ve anahtarsız derlemede açılır pencerede "Seçici güncellemelerini otomatik al" seçeneği görünmez.
- [ ] (İsteğe bağlı) `scripts/sign-selectors.mjs keygen` + `sign` ile bir zarf üret, CORS başlığıyla bir https adresine koy, `COVA_SELECTORS_URL` ve `COVA_SELECTORS_PUBKEY` ile derle: anahtar görünür, açınca sürüm yükselir; zarfı bozunca "imza geçersiz, yok sayıldı" yazar; anahtarı kapatınca paketteki sürüme döner.

## Free / Pro ve deneme

- [ ] Temiz kurulumda Ayarlar > Lisans "Pro denemesi: 7 gün kaldı" gösterir; tüm Pro özellikleri açıktır.
- [ ] Sistem saatini 8 gün ileri al ve yeniden başlat: "Pro denemesi bitti" görünür; ayar dosyasını silmek denemeyi yeniden başlatmaz.
- [ ] Free'de rafa 4. dosyayı bırak: en eskisi çıkar, "Free raf dolu (3 öğe)" uyarısı ve "Pro'ya Geç" bağlantısı görünür.
- [ ] Free'de pano en fazla 5 öğe tutar; 4 sabitten sonra sabitleme düğmesi kapanır.
- [ ] Ayarlar > Modüller'deki kilitli satırlarda ve Görünüm'deki tema kilidinde "Pro'ya Geç" Lisans sayfasına götürür; oradaki düğme anahtar alanına odaklanır.
- [ ] Geliştirici kilidi (Tüm Pro özellikleri aç) önceki gibi çalışır.

## Aşama 1 bozulmadı mı

- [ ] Yaratık, gözler, patiler, Odak Stüdyosu ve yatay konum `docs/yaratik-windows-checklist.md`'deki gibi çalışır.
