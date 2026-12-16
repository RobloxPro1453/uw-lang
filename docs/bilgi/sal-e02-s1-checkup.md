# SAL-E02 — S1 eski kayıt deneyi kartı (sahibi oyunu)

Şerit: SAL-E02 (M2), plan §8 (`docs/bilgi/v1-yuzde50-saldiri-plani.md:162`), taban `6db0324`.
Kod tarafı bitti; oyun adımı sahibinde. Bu kart CHECKUP madde 16'nın (derle→kaydet→ekle→derle→eski kayıt yükle) hazır hâlidir.
`migrate` kelimesi hâlâ kapalı — SAL-E09 hükmü (`docs/bilgi/sal-e09-migrate.md`) değişmedi; bu kart onu açmaz, açılma şartı olan S1 kanıtını toplar.

## Ne değişti (kısa)

- Derleyici artık, kilitte kayıt şeması numarası varsa (`slots.lock` `[schema] save_schema`), yeni oyun başında o numarayı `$uw_save_schema` adlı global değişkene yazıyor. Eski kayıt yüklenince sayı kayıtta saklanır; sayı `0` ise "yazılmamış eski kayıt" sayılır.
- Kilitte numara yoksa (`0`) hiçbir şey değişmedi: derleme çıktısı bugünküyle bayt bayt aynı.
- Ekranda görünen bir fark yok; denenen şey kaydın kendisi: **yeni alan + yeni liste eklenmiş derleme, eski kaydı bozmadan açabiliyor mu?**

## S1 adımları (toplam ~10 dk)

Konu mod: `examples/merchant` (Praven'de hesap defteriyle başlanıyor; kayıt üstünde görülecek değerler: karakter adı Aren, artmış özellikler, 140 dinar).

1. **Derle (v1):** proje klasöründe bir kez çalıştır:
   `cargo run -q -p uw_cli --bin uw -- build examples/merchant`
2. **Yeni oyun + kaydet:** launcher'da **merchant** modunu seç, yeni oyun aç. Praven arka sokağında mesajı görmelisin ("bir hesap defteri ve 140 dinar"). Kaydetme ekranında **yeni** kayıt oluştur, adını `S1 v1` yaz. Eski kayıtlarına dokunma.
3. **Oyundan çık, iki satır ekle:** `examples/merchant/main.uw` dosyasının sonuna şunları ekle:
   `var ziyaret = 0`
   `var gunler: list[4]`
   (biri yeni değişken, öbürü yeni liste; sözdizimi `std_list_text/input.uw` altın vakasındaki gibi.)
4. **Derle (v2):** aynı komutu tekrar çalıştır. Hata çıkarsa durma; hata metnini olduğu gibi not et.
5. **Eski kaydı yükle:** launcher'da merchant → `S1 v1` kaydını yükle.
6. **Bak, her birine ayrı cevap ver:**
   - (a) Kayıt çökmeden, hata ekranı olmadan açıldı mı?
   - (b) Aren adı, artmış özellikler ve dinar v1'dekiyle aynı duruyor mu?
   - (c) Yeni eklenenler oyunu bozdu mu? (liste ekranda görünmez; bozma belirtisi yoksa "hayır" de, yeter)
   - (d) `uw log` çıktısında `SCRIPT ERROR` satırı var mı?

**Beklenen:** (a) evet, (b) aynı, (c) hayır, (d) yok. Farklı bir şey görürsen olduğu gibi yaz; bozuk değer, donma, hata metni — hepsi kanıt.

## Sonuç

- **Sonuç:** (boş — görülenleri buraya yaz)

Sonuç gelince `docs/KNOWLEDGE.md`'ye `[DENEY S1]` kaydı yazılır. Olumlu çıkarsa M-D2 kapısı kapanır ve SAL-E09'daki sıranın 3. adımı (`migrate` minimal uygulaması) açılır; olumsuz çıkarsa kayıt göçü yolu kapanır, `KAYIT KIRAR` raporu (SAL-E04) tek başına yürür.
