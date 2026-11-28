# Özet (sahibi için, sade)

## Şu an
**Temiz ve hazır.** Yarım iş yok, testler yeşil (646 geçti, 0 hata), her şey GitHub'da. Alex modu oyuna kuruldu; denenecekler `docs/CHECKUP.md` en üstte. Devam için **yeni oturum** aç ("merhaba", sonra `/loop başla`): bu oturum çok uzadı.
**İlerleme (doğrulanmış):** yeni dil kitin 1.060 işleminden **1.013'üne (%95,6)** ulaşıyor (`uw coverage`); kit kelimesi 663.

## Bitenler (2026-11-29 gece, tek 5 saatlik pencere)
- **Telefon hatası bulundu ve düzeldi:** boş metin (`""`) kitin hızlı metin listesinde bir satırı düşürüyordu, sonraki bütün yazılar bir kayıyordu. Ayrıca metin ve değişken sırası artık kilit dosyalarında (eski kayıtlar bozulmasın).
- **Dile giren genel yapı taşları:** metin değişkeni, `import` + klasörler, menüler, Native'in genel değişkenleri / slotları / betikleri, konum adları, liste öğesine özellik ataması, diyalog satırları, yeni kayıt (`new troop … like …`), sahne nesnesi olayları.
- **Yeni sınavlar (hepsi derlendi, oyunda denenecek):** not defteri (numpad 2), kamp (harita → Camp), değirmen (köy menüsü), sinematik (numpad 3), yarış (numpad 4/5), VN konuşma ekranı (numpad 6), dost selamı (lordla konuş), yeni asker (yeni oyunda partinde), ağaç kesme (numpad 7).
- **Qwen'in raporu:** iki gerçek mantık hatası (`or` ve `if/else`) düzeltildi ve testlendi; README sayıları ve `--help` örneği düzeldi; kalan üç madde CHECKUP'ta.
- **README** senin logonla ve parşömen afişinle baştan yazıldı.

## Karar verdiklerim
- Metin değişkeni gizli bir birliğin adında saklanıyor (modların bilinen yolu, kayıtla kalıyor). İki metin karşılaştırılamıyor (motorda işlem yok), yalnız `== ""`.
- `main.uw` bir şey import ederse yalnız zincir derleniyor; hiç import yoksa eskisi gibi hepsi.
- Yeni krallık sınavını yazmadım: Native'in krallık aralıklarına bağlı, oyunda denemeden yanlış olur. Araştırma maddesi olarak DEVIR'de.

## Harcama
- 5 saatlik pencere ~%75, haftalık %31 → %40 (senin "pencerenin tamamını kullan" sözünle haftalık tempo kapısı aşıldı).

## Senin bakman gerekenler
- Oyunda `alex` modunu yeni oyunla dene; `docs/CHECKUP.md` üstteki [DENEY] satırları sırasıyla.
- `uwlang_icons/` klasörün olduğu gibi duruyor (logolar `assets/`'e kopyalandı); istersen silebilirsin.

## Bitenler (2026-11-28)
- **Ayar:** API parası bittiği için kodu artık yalnız Claude yazıyor; haftalık kota haftaya yayılıyor (ilk gün tavan ~%13, hafta sonuna doğru %95).
- **Yeni dil olanağı: metnin içine değer.** Artık `"Altın: {gold}"` yazılabiliyor; ekrandaki etiket (ör. `"Stamina: {player.agent.stamina}"`) değeri her an izliyor. 575 test geçti, GitHub'a gitti. **Senin bakman gereken:** `docs/CHECKUP.md` en üstteki "D5 canlı etiket" denemesi (oyunda etiket sayısı çubukla birlikte değişiyor mu).
- **Oyunun metinleri de metne giriyor:** `"{troop.player.name} şehre girdi"`, `"{text.store_date(0)}"`. Metni yanlışlıkla sayı gibi toplamak artık hata veriyor (eskiden sessizce yanlış çalışıyordu). Dilin ulaştığı motor işlemi 901'den 927'ye çıktı (1060'tan, %87,5). 578 test geçti, GitHub'da.
- **Senin bakman gereken:** oturum uzadı, her adım pahalılaştı. Yeni oturum aç, "merhaba" yaz, sonra `/loop başla` yaz.
- **Damıtma:** "Uzun oturum pahalı; test çıktısını yalnız hata satırına süz" dersini kalıcı kurala çevirdim (bütün projeler görür). Diğer 4 ders bu projeye özgü kaldı.

## Bitenler (2026-11-25)
- **Belge ve arşiv hizalaması:** `AGENTS.md`, `ARCHITECTURE.md`, `DEVELOPMENT.md`, `UW_KILAVUZU.md`, `DEVIR.md` ve `HARITA.md` Assembly → Python anayasasına hizalandı; `DIL_TAMAMLAMA_TEFTISI.md` (A+B+C tamamlama planı) ve 24 dosyalık yerel `yardimciolabilir/` Ar-Ge kütüphanesi (`.gitignore`) kuruldu.
- **Derleyici düzeltmeleri (`uw_core` / `uw_easy` / `uw_cli`):** Sabit nokta `*`, `/`, `*=`, `/=` 1000× ölçek hatası düzeltildi; kullanıcı fonksiyonları (`fn`) artık çağrılabiliyor (≤15 parametre); parametreli `get`/`cond`/sabit-nokta kit işlemleri ve `header.rs` `+=` listeleri açıldı; `uw coverage` artık `run` işlemlerini de sayıyor.
- **Klasör temizliği:** Birikmiş eski Rust derleme önbellekleri (`target/` klasörleri) temizlendi; `target/uw-staging/atlas.json` ve bütün kaynak/belge/mod dosyaları korundu.

## Sıradaki öncelikler (`docs/dil/DIL_TAMAMLAMA_TEFTISI.md`)
1. **D5:** Metin birleştirme (`"Altın: {para}"`), koleksiyon döngüleri (`for a in mission.agents` / `game.parties`) ve sabit boyutlu diziler.
2. **B.2:** `kit-meta/core/events.toml` ile 45 `ti_*` tetiği + 49 `game_*` geri-çağrım betiği.
3. **B.3:** 28 tablonun tamamı (`troop`, `item`, `menu`, `dialog`, `quest`, `screen`) ve `base = "empty"` sözleşmesi.
4. **C:** `uw view` `%21,8 → %95+` (atama/aritmetik, döngü, `call_script`, slotlar).
