# Alt kenar mağara tasarımı: Windows elle kontrol listesi

Bu liste 16 Aralık 2026 tasarım güncellemesi içindir (ARCHITECTURE.md §25). Önceki
faz listeleri (`faz2` … `faz5`) geçerliliğini korur; orada "üst kenar" geçen yerler
artık alt kenar için okunmalı.

## Yerleşim

- [ ] Temiz kurulumdan sonra ada ana monitörün altında, görev çubuğunun hemen üstünde ve ortada; görev çubuğuyla arasında boşluk yok, arkasına da girmiyor.
- [ ] Önceki sürümden yükseltince ada alt kenarın ortasına geliyor; Ayarlar > Genel > Kenar > Üst seçilince eski yerine dönüyor, üst boşluk ayarı yalnızca o zaman görünüyor.
- [ ] Görev çubuğu otomatik gizliyken ada ekranın en altında duruyor; görev çubuğu çıkınca ada üstünde kalıyor mu, altında mı (not al).
- [ ] Görev çubuğu farklı yükseklikteyken (küçük simgeler, ölçek %125/%150) ada yine tam üstüne oturuyor.
- [ ] Boştaki ada küçük (yaklaşık 108×24), çalışma alanını daraltmıyor; ada dışındaki şeffaf alanda tıklamalar arkadaki pencereye gidiyor (özellikle görev çubuğunun hemen üstündeki pencere düğmeleri).

## Mağara biçimi ve açılış

- [ ] Üst köşeler yüksek kemerli, taban düz; içte hafif derinlik gölgesi ve tabanda sıcak amber ışık görünüyor (4 temada da).
- [ ] Müzik çalınca veya Claude limiti etkinken ada yatayda hafifçe genişleyip en fazla iki bilgi gösteriyor.
- [ ] Üzerine gelince ada tabandan yukarı doğru, yay hissiyle açılıyor; sekmeler tabanda kalıyor.
- [ ] Bildirim kapsülü (ör. Bluetooth, Pomodoro bitti) tabana bağlı açılıyor.
- [ ] Ses/parlaklık değişince HUD adanın üstünde 1,5 sn görünüyor.
- [ ] Pomodoro ilerleme çizgisi kemer biçimini izliyor; AI %80/%95 kenar ışığı kemerle aynı biçimde.
- [ ] Ayarlar > Genel > "Boştayken ince ışık çizgisine in" açıkken boştaki ada ince bir amber çizgiye iniyor; üzerine gelince açılıyor.

## Yatay sürükleme

- [ ] Ada üzerine gelince kemerin tepesinde ince tutamaç beliriyor; tutup sola/sağa sürükleyince ada imleci akıcı izliyor.
- [ ] Alt basılıyken adanın herhangi bir yerinden sürüklenebiliyor.
- [ ] Sol kenar, orta ve sağ kenara yaklaşınca hafifçe yapışıyor; arada herhangi bir yere bırakılabiliyor.
- [ ] Sürükleme bitince ada açılmıyor (tıklama sayılmıyor).
- [ ] Bıraktıktan sonra Cova'yı kapatıp açınca aynı yerde başlıyor; `%APPDATA%\app.cova.desktop\settings.json` içinde `horizontalOffset` güncellenmiş.
- [ ] Sol kenara taşınmış ada açılınca ekrandan taşmıyor, içeri doğru kayıyor.
- [ ] Ayarlar > Genel > Yatay konum: Sol / Orta / Sağ seçimi adayı anında taşıyor; sürüklenmiş ara konum "Özel (%NN)" görünüyor.
- [ ] Sürüklerken fare tuşu ekran dışında bırakılırsa sürükleme takılı kalmıyor.

## Drop Shelf (ağız)

- [ ] Gezgin'den dosya sürükleyip adanın ağzının üstünde ~180 ms bekletince ağız ışığı açılıyor, ada Raf sekmesiyle yukarı açılıyor ve dosya rafa giriyor.
- [ ] Bir pencereyi ekranın altına doğru hızla sürüklerken raf yanlışlıkla açılmıyor.
- [ ] Ada sola/sağa taşınmışken bırakma bölgesi de adayla birlikte kayıyor.

## Çoklu monitör ve DPI

- [ ] Ayarlar > Genel > Adanın monitörü değişince ada o monitörün alt kenarına, aynı oransal yatay konuma geçiyor.
- [ ] Ada farklı DPI'lı monitöre geçince boyutu ve konumu doğru (bulanık değil, kenara oturuyor).
- [ ] Genişlik ölçeği %80 ve %140'ta ada hâlâ tabana oturuyor ve sürüklenebiliyor.

## Logo

- [ ] Kurulum sonrası Başlat menüsü, görev çubuğu ve Alt+Tab'da yeni mağara ikonu görünüyor (16 px'te bile mağara ve amber ağız seçiliyor).
- [ ] Tepsi simgesi açık ve koyu görev çubuğunda okunuyor.
- [ ] Ayarlar penceresinin sol üstünde ve karşılama sihirbazında logo görünüyor; boştaki adanın içinde iki küçük göz var.
- [ ] Tarayıcı uzantısının araç çubuğu ve uzantılar sayfasındaki ikonu yeni logo.
