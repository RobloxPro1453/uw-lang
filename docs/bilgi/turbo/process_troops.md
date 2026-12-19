# process_troops.py — troops.txt (64 envanter, 7 proficiency, 6 skill kelimesi, 2 yüz kodu) ve ID_troops.py

**Kapsam:** `build_module.bat` 14. adım (0,244 s; `DERLEME_SURESI.md:78`).
**Kaynak:** `Module_system 1.171/process_troops.py:1-112`.

## Görev ve amaç
`module_troops.troops` listesini `out/troops.txt` (sürüm 2) ve `./ID_troops.py` olarak yazar (`:12-102`).
Bit-paketli asker öznitelikleri, silah yetkinlikleri, beceri kelimeleri ve 256-bit yüz kodlarını bileşenlerine açar;
envanteri 64 slota -1/0 dolgusuyla tamamlar. `process_operations` import etmez (`:7` yorumda) — bu yüzden hızlıdır.

## Girdi ve çıktılar
- **Girdi:** `module_troops.troops` — kayıt **listesi** olmalıdır çünkü `save_troops` yerinde dilim ataması yapar (`:18-27`).
  Konumlar: `[0] id, [1] ad, [2] çoğul ad, [3] flags, [4] scene, [5] reserved, [6] faction, [7] envanter (item id listesi),
  [8] attributes, [9] proficiencies, [10] skills bit kelimesi, [11] face code 1, [12] face code 2,
  [13] görünen/metin alanı, [14] upgrade1, [15] upgrade2`. Kit örneği `module_troops.py:243-252` (`player` 12 elemanlı,
  `upgrade()` çağrıları `:2631+`).
- **Yan etki (import):** `module_troops` import edilirken `upgrade(troops, a, b)` / `upgrade2` çağrıları hedef kaydın
  uzunluğuna göre `[11:11]`, `[12:12]`, `[13:13]` veya `[14:14]` dilimine sıfırlar + hedef indeksleri ekler
  (`header_troops.py:256-296`). `save_troops` eksik kalan kayıtları aynı şema ile 16 elemana tamamlar
  (`process_troops.py:17-27`: len 11→5, 12→4, 13→3, 14→2, 15→1 sıfır).
- **Çıktı 1:** `out/troops.txt` (`:12-90`):
  - `troopsfile version 2\n`, ardından `"%d "` `len(troops)` (`:15`; **satır sonu yok**, ilk kayıt `"\n"` ile başlar);
  - her asker için (tam blok, boşluklar birebir):
    1. `"\ntrp_%s %s %s %s %d %d %d %d %d %d\n  "` → dönüştürülmüş id, `replace_spaces(ad)`, `replace_spaces(çoğul)`,
       `replace_spaces(str(troop[13]))`, `troop[3]`, `[4]`, `[5]`, `[6]`, `[14]`, `[15]` (`:34`);
    2. envanter: her item için `"%d 0 "` (`item_id`, modifier 0) (`:38-40`);
       64 slotun kalanı `"-1 0 "` (`:41-42`); sonra `"\n "` (`:43`; **envanter 64'ten uzunsa kırpılmaz**, hepsi yazılır ve
       `xrange(64-len)` boş kalır (`:41`);
    3. öznitelikler `troop[8]`: `strength = attrib & 0xff`, `agility = (attrib >> 8) & 0xff`,
       `intelligence = (attrib >> 16) & 0xff`, `charisma = (attrib >> 24) & 0xff`,
       `level = (attrib >> level_bits=32) & level_mask=0xff`; `" %d %d %d %d %d\n"` (`:44-52`);
    4. yetkinlikler `troop[9]`: 7 kez `wp_level = wp_word & 0x3ff` print `" %d"` (sonra boşluksuz satır sonu),
       `wp_word >>= 10` (`:53-58`; `num_weapon_proficiencies=7`, `header_troops.py:226`; ilk değer 1H, son 7. firearm);
    5. beceriler `troop[10]`: `num_skill_words=6` kez `"%d "` `((skill_array >> (i*32)) & 0xffffffff)`, sonra `"\n  "`
       (`:60-63`; düşük 32-bit kelime önce; `header_skills.py` sonu `num_skill_words = 6`);
    6. yüz kodları: `face_keys = [troop[11], troop[12]]`; her biri için 4 adet 64-bit kelime
       `(fckey >> (64*word_no)) & 0xffffffffffffffff` hesaplanır ve **ters sırada** (`word_keys[3]`, `[2]`, `[1]`, `[0]`)
       `"%d "` yazılır (`:65-73`) → toplam 8 ondalık 64-bit sayı (en yüksek kelime önce), satır `"\n"` (`:74`).
- **Çıktı 2:** `./ID_troops.py`: `trp_<convert_to_identifier(troops[i][0])> = <i>\n` (`:98-102`; ek boş satır yok).
- **Yan dosyalar:** yok; tag_uses/variables/quick_strings okunmaz/yazılmaz (`:105,108` yorumlu).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/troops.txt`); Native 569.489 bayt (`decompile-x5-rapor.md:76`).
  Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `save_troops()` (`:104-107`). `save_troops` önce her kaydı 16 elemana tamamlar
(in-place), sonra yazar. `if troop[4] > 0` bloğu (`:28-32`) yalnız `find_object` çağırır ve sonucu kullanmaz (`add_tag_use` yorumlu);
gözlemlenebilir çıktı etkisi yoktur, ancak bu çağrı `troops` listesinin kopyası olmayan in-place türünü gerektirir.

## Kritik kurallar ve bit paketleme
- **`bignum`:** `attrib`, `wp_word`, `skill_array`, `face_keys` `header_common.bignum` (2^126, `header_common.py:355`) ve
  `<<` ile Python keyfi-precision int'tir (`str_*|agi_*|int_*|cha_*|level(v)` `header_troops.py:90-215`;
  `wp_*(x) = ((bignum|x)&0x3ff) << bits` `:227-240`; `knows_*` 128-bit üstü sabitler `header_skills.py`).
  Rust'ta yeterince geniş işaretsiz tür (u128+; yüz kodu için 2×u128 veya 4×u64) gerekir; işaretli `i64` taşma/negatif yazımı doğurur.
- **Yüz kodu kelime sırası:** düşük kelime önce hesaplanıp yüksek kelime önce yazılır (`:69-72`); `mask 0xFFFFFFFFFFFFFFFF`.
- **Seviye maskesi:** `level_mask=0xff`, `level_bits=32` (`header_troops.py:207-208`); `bignum`'un 126. biti `>>32` sonrası
  94. bittedir, `&0xff` ile elenir — Rust'ta aynı maskeler uygulanmalıdır.
- **`troop[13]`:** `replace_spaces(str(troop[13]))`; sayı ise `str(0)` → `"0"`, metin ise boşlukları `_` olur; format `%s`.
- **Kaçış:** ilk satırda id `convert_to_identifier`, ad/çoğul `replace_spaces`; `ID_troops.py` `convert_to_identifier`.
- **Hata durumu:** try/except yok; demet kayıt `troop[11:11]=…` dilim atamasında `TypeError` verir (kit listeler kullanır);
  16'dan kısa olmayan kayıt tamamlanmaz, eksik indeks `IndexError`; 64'ten uzun envanter kırpılmaz.
- Windows metin kipi CRLF; `"\n  "`, `"\n "` gibi girinti parçaları bir sonraki satırın başında aynen kalır.

## Header/ortak bağımlılık
`header_common`, `header_items`, `header_troops`, `header_skills`, `ID_factions`, `ID_items`, `ID_scenes`
(`module_troops.py:3-10`); `module_info`, `process_common`; `find_troop` (`header_troops.py:242-252`).
`header_troops.upgrade/upgrade2`'nin girdi mutasyonu import anında gerçekleşir.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/troops.txt` (`kit_identity/alex.txt`); Native 569.489 bayt (`decompile-x5-rapor.md:76`).
Kit girdisi `module_troops.py:243+` (`player`, `multiplayer_profile_troop_male/female`, `temp_troop` gibi listeler) ve
`upgrade/upgrade2` çağrıları (`:2631+`) tipik bit-paketleme + 64 slot dolgusu + 8 yüz kelimesi örnekleridir. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Envanter dolgusu:** 64 - len kadar `"-1 0 "` (iki token); 64'ten uzun envanter sessizce kırpılmaz (kitte hata yok).
- **Kelime sırası:** skill'de düşük 32-bit önce, yüz kodunda yüksek 64-bit önce; proficiency'de 10-bit parçalar düşükten yükselen.
- **Sayı biçimi:** tümü `%d` ondalık; yüz kodu kelimeleri 2^64-1'e kadar **işaretsiz** ondalık (negatif çıkmamalı).
- **Liste mutasyonu:** her asker 16 elemanlığa padlenir; `ID` sırası liste sırası; `troop[4]` bloğu yalnız yan etkisiz
  arama (Rust'ta ihmal edilebilir).
- **`%s`/girinti:** kayıt `"\n"` ile başlar, envanter satırı iki boşlukla, öznitelik satırı bir boşlukla başlar; beceri
  satırı altı `"%d "` sonunda çift boşluk + satır sonu → yüz satırı iki boşlukla; son askerden sonra ekstra boş satır yoktur.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt` bu tabloyu okurken bit alanlarını geri paketler.

**Tahmini maliyet:** 1–1,5 gün (tahmin; geniş tamsayı + bit paket + 64 slot + test; kanıtsız).
