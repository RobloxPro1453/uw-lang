# Günaydın — Büyük Meclis 2 bitti (sade özet, 1 sayfa)

**Bir cümleyle:** UW'nin dili artık kâğıt üstünde tamam ("donmuş"); yol haritası her adımı "hangi dosyaya ne yazılacak,
hangi testle, hangi oyun sınavıyla" diye anlatan bir **yapım kitabı** oldu; geriye kod yazmak ve oyunda denemek kaldı.

## Ne yapıldı (gece + sabah, iki pencere)
- 8 uzman koltuk (dil, derleyici, motor, sıfırdan modcu, sen, risk, kırmızı takım, sınav) birbirini görmeden önerdi,
  sonra birbirini sorguladı; 3 masa en zor üç soruyu kapattı (`wait`, Native'i ezmek, türler/bellek); 5 grup bütün
  durakları ayrıntılandırdı; bir sınav yazarı 6 gerçek programı yeni dille baştan sona yazdı; bir denetçi iddiaları
  dosyadan doğruladı; 8 koltuk oy verdi.

## Önce kötü haber (ama iyi ki bulundu)
**Bugünkü derleyici kayıt dosyanı (save) sessizce bozabiliyor**, üç yerden:
1. UW'nin listeleri, Native'in "hangi asker hangi askeri ne kadar seviyor" tablosunun içine yazılıyor. Bir yoldaşla
   konuşunca listen bozulur, listene yazınca yoldaş ilişkisi bozulur.
2. UW'nin geçici metin kutuları, Native'in "Lordum / Efendim" hitap kutularıyla aynı.
3. Değirmen bilgisi, köyün ilk ticaret malının fiyatının yerine yazılıyor.
Testler yeşildi, çünkü "numara aynı kalıyor mu" diye bakıyorlardı, "Native'le çakışıyor mu" diye değil. **Yol haritasının
ilk durağı (A0) bunları düzeltir** ve bir daha olmasın diye her durakta çalışacak bir test kurar.

## Dil v1'de neler var (hepsi genel yapı, hiçbiri mekanik kelime değil)
- Tek sayı türü (`number`; ×1000 işini derleyici yapar), `bool`, metin, konum, liste, demet, kendi türün (`class Camp max 16`).
- Dosya = kütüphane; bir sistem yalnız `import` ettiğin yerde ve `when` dediğin koşulda çalışır.
- Zamanda akan kod: `wait 3 seconds`, `wait until …`, `start veda()` — sinematik ve VN düz kod gibi.
- Native'i ezmek tek kelime: `override menu.start_game_0 { … }`; kapatmak `override … when false`; sarmak `native()`.
  Native değişirse derleme durur (parmak izi).
- 27 tablonun hepsinde yeni kayıt: `new troop.x { … }` (`like` artık şart değil → sıfırdan dünya mümkün).
- Dosya düzeyinde `for` ile toplu kayıt (asker ağacını 3 satırda üretmek).
- Hata mesajları dosya:satır:sütun + öneri; `uw build --debug` "bu seçenek neden görünmüyor"u oyunda söyler.

## Eski şeylerden yanlış çıkanlar (tam liste `ESKI_DENETIM.md`)
- "28 tablo" aslında **27**. "Kapsam %95,6" aslında dört ayrı rakam: 1013 adlandırılmış / 663 derleniyor / 7 testle
  kanıtlı / 0 oyunda kanıtlı.
- Değirmen seçeneği görünmüyordu: büyük olasılıkla derleyici hatası değil — Alex 400 altınla başlıyor, değirmen 500 istiyor
  (Warband koşulu tutmayan seçeneği gizler).
- `uw view` yüzdeleri yanlış hesaplanmıştı; eski ön yüz (`uw_syntax`) sanıldığından çok yerde kullanılıyor.

## Yol haritası (yeni sıra)
**A0** Native belleği (acil) → **A** saha gerçeği (önce araç: `--debug`, `uw log`; sonra tek deney turu) → **B** değerler
(ilk iş derleyicinin iskeleti) → **C** modüller, `when`, `class`, kayıtlar → **E** Native'i ezmek → **D** `wait` →
F okumak → G Native'i proje olarak almak → H motorun %100'ü → I sıfırdan dünya → J varlıklar → K std → L editör →
M sağlamlık → N pilot mod → O v1. (E artık D'den önce: başlangıcı ezmek senin için daha sık lazım.)

## Senden istenen 3 küçük karar (acele yok)
1. **Değirmen sınavı:** başlangıç altını mı artsın, değirmen fiyatı mı düşsün? (`examples/alex` senin dosyan; dokunmadım.)
2. **Kısa yazımlar:** `menu camp { … }` ve `talk start -> close "…"` yerine `new menu.camp { … }` ve
   `new dialog.start -> dialog.close { text = "…" }` yazılacak (meclis "aynı iş için tek yazım" dedi). Uzun gelirse
   kısa yazım geri gelebilir; öneri: önce 3 sınavı yeni yazımla dene, sonra karar ver.
3. **Koşma tuşu `alt`:** sol Alt mı, sağ Alt mı?

## Oyunda denemen gerekecekler
A durağında tek bir "deney turu" sayfası olacak (~20 kısa deney, her biri ≤5 dakika, "şu tuşa bas, şunu gör, şunu yaz").
Sonuçları derleyicinin önceden yazılmış seçeneklerinden birini seçer; yeni tasarım tartışması gerekmez.

## İlk kod turu ne olacak
A0.1: kitten "Native hangi slotları kullanıyor" taramasını üretmek (`kit-meta/slot_bases.toml`) ve "UW hiçbir zaman
Native'in alanına yazmaz" testini kırmızı yapmak; sonra UW verisini kendi gizli deposuna taşıyıp testi yeşile çevirmek.

Okuma sırası: bu sayfa → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` → `SINAVLAR.md` → `ESKI_DENETIM.md`.
