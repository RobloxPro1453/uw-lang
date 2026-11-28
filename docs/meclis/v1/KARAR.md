# Büyük Meclis: v1'e kadar yol (2026-11-29)

> Sahibinin isteği (DEVIR "ÖNCE: BÜYÜK MECLİS", NOTLAR 2026-11-29): v1'e kadar uzun, durak durak, alt adımlı yol haritası;
> her durak sonunda ayrıntılı tarama; biçimi de meclis belirler. KOD TURUNCU (kota sınırı yok). Dış motorlar bu gece
> yoktu (`cv council`: yerel CLI yok, DeepSeek bakiyesi yok); dört koltuk Claude tarafından ayrı ayrı, kör sırayla yazıldı,
> sonra çatıştırıldı. Sonuç: `docs/ROADMAP.md` (duraklar A–O) + kararname "Yol haritası biçimi".

## Girdiler (ölçülmüş, 2026-11-29)

- `uw coverage`: kit kelimesi 663, ulaşılabilir işlem **1013/1060 (%95,6)**, indirilen 663/663.
- `uw view`: Native'in 85.308 işleminin **9.035'i (%10,6)** çekirdek dilde okunuyor (blok sayımıyla; eski %21,8 işlem başına
  eski ölçüydü). En çok kalan: `assign` 9.880, `eq` 8.568, `try_*` ~16.700, `call_script` 3.642.
- Sınav listesi: 11 maddeden 1'i oyunda geçti (savaş sayacı); 9'u derlendi, oyunda bekliyor.
- Sahibinin ilk oyun sonuçları (CHECKUP, 5 madde): başlangıç atlanmıyor, bayrak yerde değil, değirmen seçeneği yok,
  gizlilik her yerde, C ekranında ad değişiyor.

## Koltuklar

**Mimar.** Dilin çekirdeği büyük ölçüde var (tür, for, liste, metin, ekran, olay, menü, diyalog, import, yeni kayıt). Eksik
olan üç büyük genel yapı: (1) **zaman içinde akan kod** (sinematik, VN, görev adımları bugün `after` zinciriyle elle
yazılıyor; Python'daki üreteç/`await` karşılığı `wait` derleyicinin durum makinesi olarak kurulabilir), (2) **koşullu
sistem** (sahibinin gizlilik örneği: aynı kütüphane bir yerde açık, bir yerde kapalı), (3) **Native'i adla ezme/sarma**
(`override`/`wrap`/`disable`, D8). Bunlar bitmeden "%100" denemez. Sıra: önce sahadaki hatalar, sonra değerler, sonra
modül/sistem, sonra akış, sonra Native.

**Sahibi koltuğu (kullanıcı).** Sahibinin acısı "yazdım, oyunda çalışmadı, neden bilmiyorum". 9 sınav oyunda bekliyor;
yeni yapı eklemeden önce bunların hepsi oyunda kapanmalı, yoksa kum üstüne kat çıkılır. İkinci acı: başlangıç akışı
(VISION'ın ilk "oh be" ölçüsü) hâlâ tam değil. Üçüncüsü: oyundaki hatayı görecek araç yok (`rgl_log`, kimlik gösteren
derleme). İlk durak bunlar olmalı, araçtan bir dilim (log okuma) en başa çekilmeli.

**Şeytanın avukatı (risk).** (a) Uzun yol haritaları eskir; 15 durağın ayrıntısı yazıldığı gün yanlış olur. Önlem: yalnız
**etkin durak ve bir sonraki** tam ayrıntılı ve bağlayıcı; uzak duraklar yön ve bitti ölçüsüyle durur, kendi sırası gelince
açılış taramasında alt adımlarına bölünür. (b) "Bitti" oyuna bağlıysa sahibinin deney hızı darboğaz olur. Önlem: her durak
sonunda tek bir **deney turu sayfası** (sırayla, tek oturumda yapılacak), otomatik kontrol (kit build + üretilen dosya
testleri) her zaman ilk kapı. (c) `wait`/koşullu sistem gibi yapılar mekanik kılığında içeri sızabilir. Önlem: her yeni yapı
P0 sorusundan (kapsatma ilkesi) ve turnusoldan geçer; meclis notu ROADMAP adımında yazılı olur. (d) Kayıt uyumu: Native'i
ezmek ve `wait` durumunu kaydetmek `.sav` bozabilir; her durakta ayrı "kayıt uyumu" adımı zorunlu.

**Motor/Native uzmanı.** Başlangıç sorunu (1) ile ad değişimi (5) aynı kökten gelebilir: motor karakter yaratmayı
"bitmemiş" sayıyor ([DENEY 2026-11-22]: C ekranı yaratma kipinde). Kitte bunu bitiren işlem yok sanılıyor; önce 17 modun
derleminde (`start_game_0`, `start_phase_2`, karakter yaratmasız başlayan modlar) kanıt aranmalı, sonra deney. Değirmen (3)
için ilk şüpheli derleyici: menü koşulunda `and` + kullanıcı `fn` çağrısı (bu hafta `or` hatası bulundu, aynı aile).
Krallık sınavı için Native aralıkları (`kingdoms_begin..end`) sona eklemeyi zorlaştırır; E durağında araştırma ayrı adım.

## Çatışma ve çözüm

| Konu | Çatışma | Karar |
|---|---|---|
| Ayrıntı düzeyi | Sahibi "çok ayrıntılı, sonuna kadar" ↔ risk "uzak ayrıntı eskir" | Bütün duraklar ayrıntılı yazılır (sahibinin isteği); **A ve B bağlayıcı**, C–O "taslak ayrıntı": durak açılırken açılış taramasıyla doğrulanır, değişiklik nedeniyle yazılır |
| İlk durak | Mimar "dil önce" ↔ sahibi koltuğu "saha önce" | **A = Saha gerçeği** (5 sonuç + bütün deney kuyruğu + log aracı + Qwen kalanları); yeni dil yapısı yok |
| Araçlar | VISION "araçlar sona" ↔ hata görememe | Hata görme araçları (log, `--debug` kimlik) A'ya; editör/LSP L'de |
| Maden | Ayrı hat mı, durağa mı | Ayrı hat kalır, ama her durağın bitti ölçüsünde bir derlem kanıtı/çeviri adımı var |
| Ölçü | Yüzdeler mi, sınav mı | Üç sayı her durak sonunda komuttan: `uw coverage`, `uw view`, sınav x/N (oyunda); v1 = üçü de hedefte + O kapısı |

## Kararlar

1. ROADMAP duraklar A–O'dur; v1 = O durağının kapısı geçince. Duraklar ve bitti ölçüleri `docs/ROADMAP.md`'de.
2. Yol haritasının biçimi, güncelleme zamanı ve yeni işin yerleşimi kararnamede ("Yol haritası biçimi", 2026-11-29).
3. Her durak sonunda **durak sonu taraması** (oyun + kod + belge, sabit kontrol listesi, ROADMAP başında) yapılır; tarama
   bulgusu düzeltilmeden durak kapanmaz, büyük bulgu sonraki durağa adım olur.
4. Sınav listesi duraklara dağıtılır: her durak kendi sınavlarını getirir; eski 11 madde yerlerine taşındı.
5. Yeni dil yapıları (`wait`, koşullu sistem, `override`/`wrap`) tasarım adımında küçük meclisle (mimar + risk) kilitlenir;
   karar o durağın ROADMAP adımına bir satır olarak yazılır, ayrı belge açılmaz.
