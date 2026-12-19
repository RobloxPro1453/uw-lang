# process_presentations.py — presentations.txt ve ID_presentations.py

**Kapsam:** `build_module.bat` 18. adım (2,370 s; `DERLEME_SURESI.md:82`).
**Kaynak:** `Module_system 1.171/process_presentations.py:1-36`.

## Görev ve amaç
`module_presentations.presentations` listesini `out/presentations.txt` ve `./ID_presentations.py` olarak yazar
(`:10-25`); her sunum bir tetik listesiyle `process_operations.save_simple_triggers` yardımcısı üzerinden serileşir.
`process_operations` importu nedeniyle 2,37 s sürer.

## Girdi ve çıktılar
- **Girdi:** `module_presentations.presentations` — kayıt düzeni `(id[0], flags[1], arkaplan_mesh[2], triggers[3])`
  (kit yorumu `module_presentations.py:12-18`; örnek `("game_credits", prsntf_read_only, mesh_load_window, [...])`
  `:20-22`). `triggers` öğeleri `(interval_float, [ifadeler])` demetleridir (ör. `ti_on_presentation_load`, `-60.0`).
- **Çıktı 1:** `out/presentations.txt` (`:10-18`):
  - `presentationsfile version 1\n` (`:12`), `" %d\n"` `len(presentations)` (baştaki boşluk, `:13`);
  - her sunum: `"prsnt_%s %d %d "` = ham id, flags, mesh indeksi (`:15`), hemen yardımcı `save_simple_triggers`
    (sayı `%d\n`, tetik başına `%f ` interval + blok + `\n`, helper sonunda ek `\n`; `process_operations.py:467-473`),
    sonra çağıran `"\n"` (`:17`) → her sunumdan sonra iki boş satır.
- **Çıktı 2:** `./ID_presentations.py`: `prsnt_<presentations[i][0]> = <i>\n` (`:21-25`; ham ad, ek boş satır yok).
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:29-36`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/presentations.txt`); Native 316.262 bayt
  (`decompile-x5-rapor.md:62`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → üç `load_*` → `save_presentations` → üç `save_*` (`:27-36`).
`module_presentations` `ID_meshes` ve `header_*` dosyalarını import eder; dosya ayrıca `ID_meshes`'i kendisi de açar (`:5`),
`mesh_load_window` gibi mesh sabitleri sayıya bu import sırasında çözülür.

## Dönüşümler ve kritik kurallar
- **Mesh alanı:** `presentation[2]` `%d` tamsayı hedefi (mesh indeksi); kitte `ID_meshes.py` sabitinin değeridir.
- **Tetik biçimi:** ilk alan `%f` (ör. `-60.000000`), sonra `save_statement_block` (blok başı `" %d "`); her tetik satırı
  `%f ` + opcode/operand dizisi + `\n`. Helper sonu ek `\n`, çağıran sonu ek `\n` → son tetikten sonra iki yeni satır.
- **Kaçış:** ID `prsnt_` + ham ad; `convert_to_identifier`/`replace_spaces` yoktur; operand çözümü `process_operations`'a aittir.
- **Eksik/None:** 4 alandan kısa kayıt `IndexError`; boş tetik listesi `0\n` + iki `\n`; operatör operand hataları
  `-1` + stdout mesajı davranışındadır.
- **Hata durumu:** try/except yok; `save_statement_block` uyarıları (cf_ öneki, çift `store_script_param`, 128+ yerel) basılır, akış durmaz.
- Windows metin kipi CRLF; dosya sonu son sunumun iki `\n`'i (CRLF) ile biter.

## Header/ortak bağımlılık
`module_presentations` üzerinden `header_common`, `header_presentations`, `header_mission_templates`, `header_operations`,
`header_triggers`, `module_constants`, `ID_meshes`; doğrudan `module_info`, `process_common`, `process_operations`
(`save_simple_triggers`, `save_statement_block`, sidecar okuma/yazma).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/presentations.txt` (`kit_identity/alex.txt`); Native 316.262 bayt
(`decompile-x5-rapor.md:62`). Kit girdisi `module_presentations.py:20+` (`game_credits` çok sayıda tetikli, uzun bloklu
sunum örneği). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Başlık satırı `" %d\n"` baştaki boşluk; kayıt başlığı `"prsnt_%s %d %d "` sonda boşluk → helper'ın `%d\n`'i aynı satır.
- Helper'ın son `\n`'i **ve** çağıranın `\n`'i; bu ikili boş satır sunum başına korunmalıdır.
- Tetik intervali `%f`; blok operatörleri `process_operations` biçimiyle.
- `ID_presentations.py`'de ham ad (`convert_to_identifier` yok), `prsnt_` öneki.
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` Python adımını koşturur.

**Tahmini maliyet:** 0,5–0,8 gün (tahmin; trigger + blok + biçim; kanıtsız).
