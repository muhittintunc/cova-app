# Faz 3: Windows ve tarayıcıda elle test listesi

Hazırlık: `npm ci`, `npm run tauri dev` (ya da `npx tauri build`). Günlük için `set RUST_LOG=info`.
Uzantı için: `npm run build:extension`, sonra Chrome'da `chrome://extensions` (Edge'de `edge://extensions`) → Geliştirici modu → "Paketlenmemiş öğe yükle" → `extensions\cova-claude-bridge\dist`.

## 1. Yerel Claude Code (CLI) izleme
- [ ] Claude Code ile bir istek yap. 15–30 sn içinde AI sekmesinde token sayısı ve "CLI" satırı görünür.
- [ ] Sıfırlanma geri sayımı, ilk mesajın saat başından 5 saat sonrasını gösterir.
- [ ] Son istekten 2 dk sonra etkinlik rozeti söner (Claude Desktop kapalıyken).
- [ ] `CLAUDE_CONFIG_DIR` başka bir klasörü gösterirken Cova o klasörü okur.
- [ ] AI ayarları → Claude Code klasörü: geçerli bir `.claude` klasörü seç, "Kullan". Geçersiz klasörde uyarı çıkar, ayar değişmez. "Otomatik algıla" varsayılana döner.

## 2. Claude Desktop
- [ ] `claude.exe` açıkken etkinlik rozeti yanar; kapatınca birkaç saniyede söner.

## 3. Tahmini yüzde ve uyarılar
- [ ] AI ayarları → 5 saatlik token bütçesi gir (örneğin 200000). Halka `~%..` gösterir ve "tahmini" rozeti çıkar.
- [ ] Bütçeyi düşürerek %80'i aştır: adanın kenarında amber ışık. %95'i aştır: kırmızı, nefes alan ışık.
- [ ] Uyarı eşiklerini (ör. 70/90) değiştir; ışıklar yeni eşiklere göre yanar. Hatalı giriş (uyarı ≥ kritik) kaydedilmez.
- [ ] Windows "Hareketi azalt" açıkken kırmızı ışık nefes almaz, sabit kalır.

## 4. Admin API anahtarı
- [ ] `sk-ant-api…` ile başlayan normal anahtar girince, organizasyon uçlarıyla çalışmayacağını söyleyen hata çıkar ve kaydedilmez.
- [ ] `sk-ant-admin…` anahtarı kaydedilince Windows Kimlik Bilgisi Yöneticisi → Genel kimlik bilgileri'nde `Cova/cova.anthropic.admin` kaydı görünür; `%APPDATA%\app.cova.desktop\settings.json` içinde anahtar yoktur.
- [ ] Organizasyon kullanımı AI sekmesinde aylık token ve maliyet olarak görünür (kaynak: Admin API).
- [ ] "Anahtarı sil" kaydı Kimlik Bilgisi Yöneticisi'nden kaldırır.

## 5. Köprü (Cova tarafı)
- [ ] Köprü kapalıyken `netstat -ano | findstr 4763` boş döner.
- [ ] "Köprüyü aç" sonrası yalnızca `127.0.0.1:4763x` dinlenir (`0.0.0.0` yok).
- [ ] "Eşleştir" 8 karakterlik kod ve 5 dakikalık geri sayım gösterir; "İptal" kodu kaldırır.

## 6. Uzantı ve eşleştirme
- [ ] Uzantı simgesine tıkla: "Eşleştirilmedi". Cova'daki kodu gir → "Cova'ya bağlı (port …)".
- [ ] Yanlış kod: "Kod yanlış" ve Cova'da kalan deneme sayısı azalır. 5 yanlıştan sonra kod kilitlenir.
- [ ] 5 dakikadan eski kod: "Kodun süresi doldu".
- [ ] Cova'yı kapatıp aç: uzantı kendiliğinden yeniden bağlanır (en geç ~1 dk).
- [ ] Cova'da "Eşleştirmeyi kaldır": uzantı "Eşleştirilmedi"ye döner, yeniden kod ister.

## 7. claude.ai okuma (seçiciler canlı doğrulanmadı)
- [ ] claude.ai'da oturum açıkken uzantıdan "Kullanım sayfasını aç". Birkaç saniyede Cova'da kaynak "Tarayıcı", kesin yüzde (`~` olmadan) ve sıfırlanma saati görünür.
- [ ] Oturum, haftalık ve model satırları claude.ai'daki değerlerle aynı. Farklıysa `selectors.json`'daki etiket ve desenler güncellenmeli; bana sayfanın görünen metnini ilet.
- [ ] Sohbette limit uyarısı çıktığında Cova'da yüzde güncellenir (kaynak "Tarayıcı", "tahmini" rozetiyle).
- [ ] AI sekmesindeki yenile düğmesi açık claude.ai sekmesinin yeniden okumasını tetikler.
- [ ] Tarayıcıyı kapatıp 15 dk bekle: tarayıcı okuması "bayat" işaretlenir, Admin API ya da CLI verisi öne geçer.
