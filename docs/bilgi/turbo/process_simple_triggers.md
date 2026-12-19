# process_simple_triggers.py — simple_triggers.txt

**Kapsam:** `build_module.bat` 26. adım (1,555 s; `DERLEME_SURESI.md:90`).
**Kaynak:** `Module_system 1.171/process_simple_triggers.py:1-28`.

## Görev ve amaç
`module_simple_triggers.simple_triggers` listesini `out/simple_triggers.txt` dosyasına yazar (`:7-16`).
ID dosyası üretmez; yalnız variables/tag_uses/quick_strings sidecar'larını okur/yazar (`:20-27`).

## Girdi ve çıktılar
- **Girdi:** `module_simple_triggers.simple_triggers` — `[(check_interval, ifade_bloğu), …]`
  (kit yorumu `module_simple_triggers.py:17-21`; örnek `(ti_on_party_encounter, [ … ])` `:28+`;
  `ti_on_party_encounter=-6.0` `header_triggers.py:11`).
- **Çıktı:** `out/simple_triggers.txt` (`:7-16`):
  - `simple_triggers_file version 1\n`, `"%d\n"` `len(simple_triggers)` (başlıkta boşluk yok, `:9-10`);
  - her tetik: `"%f "` `simple_trigger[0]` (6 ondalık, ör. `-6.000000 `), hemen `save_statement_block(simple_trigger[1])`
    (`" %d "` + ifadeler), sonra `"\n"` (`:13-15`). Yani satır: `-6.000000  <ifade_sayısı> <opcode> <argc> <operand>… \n`.
- **Yan dosyalar:** üçü de okunur ve yazılır (`:20-27`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/simple_triggers.txt`); Native 85.129 bayt
  (`decompile-x5-rapor.md:68`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → üç `load_*` → `save_simple_triggers(variables, variable_uses, simple_triggers, tag_uses, quick_strings)` →
üç `save_*` (`:19-27`). **Önemli:** bu dosyadaki `save_simple_triggers` `process_operations.save_simple_triggers`'tan
farklıdır: imzasında `ofile` ve `triggers` yoktur, dosyayı kendi açar ve 3. parametreyi (`triggers`) kullanmayıp
modül düzeyindeki `simple_triggers` globalini yazar (`:7-10`; ilk parametre `variable_list` dosyada `triggers` adıyla
yazılmış, kafa karıştırıcıdır). Fonksiyon `process_operations` importundan sonra tanımlandığı için onu gölgeler
(ancak dosya içinde kendisi çağrılır, `:24`).
- `print` metni `"exporting simple triggers..."` (küçük `e`, `:19`).
- `process_operations` importu diğer büyük modülleri yükler (1,55 s nedeni).

## Dönüşümler ve kritik kurallar
- **Interval:** ilk alan `%f` ile 6 ondalık yazılır (`ti_once=100000000.0` → `100000000.000000`; tam sayı `0` → `0.000000`).
- **Blok:** `save_statement_block(..., statement_name=0, can_fail=1, ...)`; başta tek boşluk + ifade sayısı + boşluk;
  her ifade `opcode argc operandlar ` (operandlardan sonra tek boşluk, satır sonu yok).
- **Sidecar etkisi:** `@` quick string'leri bu adımda eklenebilir; yeni `$` global ilk okumada/uyarıyla eklenebilir;
  `save_variables/save_tag_uses/save_quick_strings` sırasıyla (`:25-27`) yazılır.
- **Eksik/None:** 2 alandan kısa tetik `IndexError`; bozuk operand `process_operations` davranışı; try/except yok.
- Windows metin kipi CRLF; dosya sonu son tetiğin `\n`'i (ekstra boş satır yok; her tetik kendi satırında).

## Header/ortak bağımlılık
`module_simple_triggers` `header_common`, `header_operations`, `header_parties`, `header_items`, `header_skills`,
`header_triggers`, `header_troops`, `header_music`, `module_constants` import eder (`module_simple_triggers.py:1-11`).
`process_simple_triggers`: `module_info`, `module_simple_triggers`, `process_common`, `process_operations`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/simple_triggers.txt` (`kit_identity/alex.txt`); Native 85.129 bayt
(`decompile-x5-rapor.md:68`). X5 kayıt alanı `[aralık, blok]` (`decompile-x5-rapor.md:114`). Kit girdisi
`module_simple_triggers.py:28+` (`ti_on_party_encounter` vb. her tetiği kendi satırda `%f` + blok). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **İki `save_simple_triggers` farkı:** bu dosya kendi gövdesini kullanır; `simple_triggers_file version 1` başlığı
  ve tetik başına tek satır. `process_operations` sürümü başlık yazmaz, sayıyı `%d\n` yazar ve sonda ek `\n` bırakır
  (presentations/items/map_icons/scene_props kullanır). Karıştırılmamalıdır.
- `"%f "` + `save_statement_block` (`" %d "`) birleşimi satır başında `-6.000000  1 ` gibi **çift boşluk** üretir
  (interval sonrası boşluk + blok başındaki boşluk).
- `statement_name=0` uyarı bağlamı farklıdır (script adı yok); `can_fail=1` cf_ uyarısını kapatır.
- Sidecar güncelleme sırası ve her tetikte quick string auto-id üretimi.
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` Python'da koşturur, `uw_decomp/src/txt/triggers.rs` okuma yapar.

**Tahmini maliyet:** 0,4–0,6 gün (tahmin; tek tablo + blok + sidecar; kanıtsız).
