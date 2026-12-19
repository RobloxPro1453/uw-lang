# process_quests.py — quests.txt ve ID_quests.py (qst_ + qsttag_ sabitleri)

**Kapsam:** `build_module.bat` 21. adım (0,066 s; `DERLEME_SURESI.md:85`).
**Kaynak:** `Module_system 1.171/process_quests.py:1-32`.

## Görev ve amaç
`module_quests.quests` listesini `out/quests.txt` ve `./ID_quests.py` (iki blok: `qst_` indeks + `qsttag_` masked tag)
olarak yazar (`:8-26`). Yan dosya okumaz/yazmaz; `process_operations` import etmez.

## Girdi ve çıktılar
- **Girdi:** `module_quests.quests` — kayıt düzeni `(id[0], ad[1], flags[2], açıklama[3])`
  (kit yorumu `module_quests.py:4-11`; örnek `("deliver_message", "Deliver Message to {s13}", qf_random_quest, "{!}…")`
  `module_quests.py:15+`).
- **Çıktı 1:** `out/quests.txt` (`:8-17`): `questsfile version 1\n`, `len(quests)\n`; her kayıt
  `"qst_%s %s %d "` = ham `quest[0]`, `string.replace(quest[1], " ", "_")`, `quest[2]`, ardından
  `"%s "` `string.replace(quest[3], " ", "_")` ve `"\n"` (`:14-16`). Yani satırda ikinci alandan sonra ve açıklama
  sonunda boşluk var; açıklama sonu `... <desc> \n` (sonda tek boşluk).
- **Çıktı 2:** `./ID_quests.py` (`:19-26`):
  1. her kayıt için `qst_<quest[0]> = <i>\n` (`:21-22`);
  2. aynı sırayla her kayıt için `qsttag_<quest[0]> = <opmask_quest_index | i>\n` (`:23-24`);
  3. dosya sonu `\n\n` (`:25`).
  `opmask_quest_index = tag_quest(7) << 56` (`header_common.py:359,393`); değerler ondalık çok büyük tamsayı
  (`i | (7<<56)`, çünkü düşük 56 bit serbest).
- **Yan dosyalar:** yok.
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/quests.txt`); Native 8.887 bayt (`decompile-x5-rapor.md:63`).
  Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_quests()` → `save_python_header()` (`:29-32`). Dikkat: diğer çoğu adımda ID önce yazılırken burada
tablo (`quests.txt`) **önce** yazılır, `ID_quests.py` sonra. `module_quests` `header_quests` → `header_common` import eder
(`module_quests.py:1`); `opmask_quest_index` `header_common` üzerinden `module_quests`'in star import'uyla gelir.

## Dönüşümler ve kritik kurallar
- **Boşluk→alt çizgi:** ad ve açıklamada yalnız `" "` değişir (`string.replace(..., " ", "_")`); sekme değişmez,
  `convert_to_identifier`/`replace_spaces` kullanılmaz, küçültme yok. `{s13}`, `{!}`, `%` gibi işaretler korunur.
- **ID'ler:** `qst_` + ham `quest[0]` (kit değerleri alt çizgili küçük harf); `.txt` ve ID aynı ham adı kullanır.
- **qsttag değerleri:** `opmask_quest_index | i`; Python int keyfi hassasiyetle 7×2^56 + i olarak ondalık yazılır.
  `i` 56-bit sınırını aşarsa OR bit çakışması olur (fiilen imkânsız); Rust'ta u64 yeterlidir.
- **Sıra:** iki ID bloğu da liste sırasıdır; ilk blok `qst_`, ikinci blok `qsttag_`.
- **Hata durumu:** try/except yok; 4'ten kısa kayıt `IndexError`; None metin `replace` hatası.
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`header_quests` (`qf_show_progression=1`, `qf_random_quest=2`, `header_quests.py:9-11`), `header_common.opmask_quest_index`;
`module_info`, `module_quests`, `process_common` (bu adımda çoğu fonksiyon doğrudan kullanılmaz; inline `string.replace` var).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/quests.txt` (`kit_identity/alex.txt`); Native 8.887 bayt (`decompile-x5-rapor.md:63`).
Kit girdisi `module_quests.py:15+` (`deliver_message`, `deliver_message_to_enemy_lord`, `raise_troops`, …).
Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Açıklama sonunda **sonda boşluk** (`"%s "` + `"\n"`) ve `%d ` sonrası tek boşluk; `satır = id ad flags desc ` biçimi.
- Ad/açıklamada yalnız ASCII boşluk→`_`; sekme ve diğer karakterlere dokunulmaz (`replace_spaces` değil inline `replace`).
- `ID_quests.py` iki geçişli: önce tüm `qst_`, sonra tüm `qsttag_` (alternatif `qst_`/`qsttag_` sıralı değil), son `\n\n`.
- `qsttag_` değeri `(7 << 56) | i` büyük ondalık; `i`'yi bu maske ile karıştırmamak.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma tarafında bu tabloyu çözer.

**Tahmini maliyet:** 0,25–0,45 gün (tahmin; basit tablo + iki bloklu ID; kanıtsız).
