# Adım 1/3: Windows elle test listesi

Kurulumdan sonra, %100, %125 ve %150 ölçekte denenmeli.

## Ada ve hit-test
1. Ada görev çubuğunun hemen üstünde, alt ortada duruyor.
2. Fare adanın üzerine gelince yukarı genişliyor, çıkınca kapanıyor.
3. Adanın dışındaki şeffaf alana tıklamak arkadaki pencereye geçiyor
   (ör. arkadaki bir düğmeye basılabiliyor).
4. %125 ve %150'de hover bölgesi adanın görünen sınırıyla örtüşüyor
   (birkaç piksel kayma yok).
5. Ölçeği ayarlardan değiştirince ada birkaç saniye içinde doğru yere geçiyor.
6. İkinci monitör varsa farklı ölçekte de 2–4 tutuyor.

## Tepsi
7. Tepsi simgesine sol tıklayınca ada gizleniyor, tekrar tıklayınca geri geliyor.
8. Tepsi > Çık: uygulama kapanıyor, `%LOCALAPPDATA%\Cova\shelf\` boşalıyor.

## Günlük
9. `%LOCALAPPDATA%\Cova\logs\cova-YYYY-MM-DD.log` oluşuyor (tarih UTC).
10. Ayarlar > AI'ye bir Admin API anahtarı gir; günlükte anahtarın yalnızca
    `sk-ant-[gizli]` biçimi var, devamı yok.
11. Bir şey kopyala; kopyalanan metin günlükte yok.

## Hakkında
12. "Tanılama Paketini Dışa Aktar": İndirilenler'de `cova-tanilama-….zip`
    oluşuyor ve Gezgin dosyayı seçili açıyor.
13. Zip'i aç: `settings.json` içinde anahtar ipucu `[gizli]`, kullanıcı adı
    `***`; `info.txt` yalnızca lisans düzeyini yazıyor; `logs/` klasörü var.
14. "Sorun Bildir / Geri Bildirim": tarayıcıda geri bildirim sayfası açılıyor
    (gizli depo olduğu için GitHub'a girişli olman gerekir).
