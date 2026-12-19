# process_scripts.py — scripts.txt (zamansız/zamanlı bloklar) ve ID_scripts.py

**Kapsam:** `build_module.bat` 23. adım (4,483 s; `DERLEME_SURESI.md:87` — en yavaş adım).
**Kaynak:** `Module_system 1.171/process_scripts.py:1-43`.

## Görev ve amaç
`module_scripts.scripts` listesini `out/scripts.txt` ve `./ID_scripts.py` olarak yazar (`:9-31`). Her script ya zamansız
`(ad, ifade_bloğu)` ya da zamanlı `(ad, süre_float, ifade_bloğu)` kaydıdır. `module_scripts.py` 2,4 MB'lık Native veri
taşıdığı için importu ve tüm `process_operations` importu pahalıdır (4,48 s).

## Girdi ve çıktılar
- **Girdi:** `module_scripts.scripts`; kit yorumu `module_scripts.py:21-24` (script id + operation block; zamanlı
  biçim aynı listeye `(ad, time, block)` olarak yazılır, `process_scripts.py:17-22`). Kit örneği `("game_start", [ … ])`
  `module_scripts.py:31+`.
- **Çıktı 1:** `out/scripts.txt` (`:9-24`):
  - `scriptsfile version 1\n`, `"%d\n"` `len(scripts)` (`:11-12`);
  - her script için ilk satır: zamansızsa `"%s -1\n"` `convert_to_identifier(func[0])` (`:18`); zamanlıysa
    `"%s %f\n"` aynı ad + `func[1]` (6 ondalık float) (`:21`);
  - hemen ardından `save_statement_block` (`process_operations.py:416-460`): `" %d "` ifade sayısı + her ifade
    `"<opcode> <argc> <operand>… "` (satır sonu yok, `:19,22`); sonra `"\n"` (`:23`).
- **Çıktı 2:** `./ID_scripts.py` (`:26-31`): `script_<convert_to_identifier(scripts[i][0])> = <i>\n` satırları + `\n\n`.
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:36-43`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/scripts.txt`); Native 1.163.507 bayt
  (`decompile-x5-rapor.md:67`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → üç `load_*` → `save_scripts(...)` → üç `save_*` (`:34-43`).
Zamanlı/zamansız ayrımı `type(func[1]) == list_type` (`type([])`) ile yapılır (`:13-17`); `func[1]` tuple ise
zamanlı dala girer ve `%f` biçimlendirmesinde TypeError verir. Kit zamanlı veriyi `(ad, float, [ … ])` olarak tutar.

## Dönüşümler ve kritik kurallar
- **Adlar:** `.txt` adı ve `ID_scripts.py` adı `convert_to_identifier` (küçük harf, boşluk/`-`/`'`/parantez → `_`, `,`/`|` silinir).
- **Zamansız işaret:** ikinci alan `-1` metin/sayı olarak yazılır (`"%s -1\n"`). Zamanlıda `func[1]` `%f` altı ondalık
  (ör. `0.500000`); böylece başlık satırı 2 veya 3 alanlıdır.
- **Blok biçimi:** ilk satırın tam sonu `\n`; ikinci satır `" <ifade_sayısı> "` ile başlar; her ifade opcode+argc+operandlar
  (her operanddan sonra tek boşluk); blok sonunda operand boşluğu kalır ve `save_scripts` `\n` ekler (`:23`).
- **Operand çözümü:** `process_operations` (21 tag, `$global`, `:local`, `@quick_string`, `-1` hata davranışı);
  bu adım tüm sidecar güncellemelerini yapar (yeni global değişken, quick string auto-id eklenmesi vb.).
- **Uyarılar:** `save_statement_block` `statement_name` = script adı (dönüştürülmüş) parametresiyle çağrılır; `cf_` öneki
  uyarısı ve çift `store_script_param`, 128+ yerel, kullanılmayan yerel uyarıları basılabilir (`process_operations.py:444-460`).
- **Hata durumu:** try/except yok; bozuk script kaydı tüm adımı durdurur. Boş script listesi → yalnız `0\n`.
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`module_scripts` `header_common`, `header_operations`, `module_constants`, `header_parties`, `header_skills`,
`header_mission_templates`, `header_items`, `header_triggers`, `header_terrain_types`, `header_music`,
`header_map_icons`, `header_presentations`, `ID_animations` import eder (`module_scripts.py:2-15`).
`process_scripts`: `module_info`, `module_scripts`, `process_common`, `process_operations` (`save_statement_block`,
sidecar fonksiyonları).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/scripts.txt` (`kit_identity/alex.txt`); Native 1.163.507 bayt (`decompile-x5-rapor.md:67`).
Kit girdisi `module_scripts.py:31+` (`game_start` gibi uzun bloklar; `try_begin`/`try_for_range` iç içe yapılar).
X5'te scripts.txt bayt eşitliği sağlanmıştır; operatör çözümü için en zengin tablodur. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Zamansız/zamanlı ayrımı `type(...) is list`; tuple blok sessizce yanlış dala düşebilir — Rust modelinde açık `timed`
  alanı (None/Some(float)) tutulmalıdır.
- Zamanlı başlık `%f` altı ondalık; zamansız `-1` sabit metni.
- Blok satırı başında bir boşluk + sayı + boşluk; `save_statement_block` operandlar arası ve sonunda tek boşluk bırakır,
  `\n` çağırandan gelir. `" %d "` + ops + `"\n"`.
- Uyarıların `statement_name`'e bağlı olması (script adınin `cf_` ile başlaması) ve 128 yerel sınırı kit davranışıdır.
- `ID_scripts.py` `convert_to_identifier` + `\n\n`; sidecar güncelleme sırası (variables, tag_uses, quick_strings).
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` bu adımı Python'da koşturur (en büyük süre kalemi).

**Tahmini maliyet:** 0,6–1 gün (tahmin; operatör çekirdeği hazır sayılırsa yalnız başlık/blok sarmalayıcı + test; kanıtsız).
