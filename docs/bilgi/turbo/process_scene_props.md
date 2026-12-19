# process_scene_props.py — scene_props.txt ve ID_scene_props.py

**Kapsam:** `build_module.bat` 16. adım (1,550 s; `DERLEME_SURESI.md:80`).
**Kaynak:** `Module_system 1.171/process_scene_props.py:1-35`.

## Görev ve amaç
`module_scene_props.scene_props` listesini `out/scene_props.txt` ve `./ID_scene_props.py` olarak yazar; her sahne
nesnesi için bayraklardan çıkarılan hit-point değerini ve simple trigger listesini ekler (`:9-24`).
`process_operations` importu 20+ büyük modülü yükler (1,55 s'nin nedeni).

## Girdi ve çıktılar
- **Girdi:** `module_scene_props.scene_props` — kayıt düzeni `(id[0], flags[1], mesh[2], physics[3], triggers[4])`
  (kit yorumu `module_scene_props.py:12-19`; örnek tetik tanımı `module_scene_props.py:22+`).
- **Çıktı 1:** `out/scene_props.txt` (`:9-17`): `scene_propsfile version 1\n`, `" %d\n"` `len(scene_props)` (baştaki boşluk);
  her prop: `"spr_%s %d %d %s %s "` = ham id, flags, `get_spr_hit_points(flags)`, mesh adı, physics objesi adı (`:14`);
  hemen ardından `process_operations.save_simple_triggers` (`:15`): sayı satırı `%d\n`, tetik başına `%f ` + blok + `\n`,
  helper sonunda ek `\n`; sonra çağıran `"\n"` (`:16`) → kayıtlar arası iki boş satır.
- **Çıktı 2:** `./ID_scene_props.py`: `spr_<scene_props[i][0]> = <i>\n` (`:20-24`; ham ad, ek boş satır yok).
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:28-35`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/scene_props.txt`); Native 99.661 bayt (`decompile-x5-rapor.md:64`).
  Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `load_variables`/`load_tag_uses`/`load_quick_strings` → `save_scene_props` →
üç `save_*` (`:26-35`). `get_spr_hit_points` `header_scene_props.py:42-43`'ten gelir (modül importu üzerinden erişilebilir).

## Dönüşümler ve kritik kurallar
- **Hit point çözümü:** `(flags >> spbf_hit_points_bits=20) & spbf_hit_points_mask=0xff` (`header_scene_props.py:34-43`).
  Bayraklarda `sokf_*` düşük bitler (tip maskesi, add_fire, dinamik, hareketli…); HP 8-bit üst bitlerde taşınır.
  Çıktıda HP, bayraktan ayrı bir tamsayı sütun olarak yazılır; bayrak da tam olur.
- **Tetik biçimi:** `save_simple_triggers` tetik[0] `%f` (ör. `ti_on_scene_prop_use=-44.0`, `header_triggers.py:53`),
  tetik[1] blok. Her tetik kendi satırında; helper'ın sonda yazdığı `\n` + çağıranın `\n`'i kombine edilir.
- **Kaçış:** ID `spr_` + ham ad; mesh/physics adları olduğu gibi; `convert_to_identifier`/`replace_spaces` yoktur.
- **Eksik/None:** `triggers` listesi boş olabilir → `0\n` + helper `\n` + caller `\n`. 5 alandan kısa kayıt `IndexError`.
  Bozuk operand `process_operations` davranışı (`-1` + hata mesajı) ile yazılır.
- **Hata durumu:** try/except yok; `process_operations` içindeki `store_script_param` derinlik/uyarıları normal çalışır.
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`header_scene_props` (`sokf_*`, `spr_hit_points`, `get_spr_hit_points`, `spbf_*`, `spanim_*`), `header_operations`,
`header_triggers`, `header_sounds`, `module_constants` (`module_scene_props.py:2-8`); `module_info`, `process_common`,
`process_operations`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/scene_props.txt` (`kit_identity/alex.txt`); Native 99.661 bayt
(`decompile-x5-rapor.md:64`). Kit girdisi `module_scene_props.py:22+` (`check_item_use_trigger` gibi paylaşılan tetik
demetleri; aynı tetik nesnesinin birden çok prop'ta kullanılması). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- HP ayrıştırması `(flags >> 20) & 0xff`; `spbf_use_time` (`>>28`) bu yazıcıda **kullanılmaz**, yalnız HP açılır.
- Başlık satırı `" %d\n"` baştaki boşluk + prop başlığı `"spr_... "` + helper'ın `%d\n` sayısı aynı satırda. Helper sonu ve
  çağıran sonu iki yeni satır (`process_operations.py:473` + `process_scene_props.py:16`).
- Tetik demetleri modülde paylaşılan nesnelerdir; yazıcı salt okur, mutasyon yapmaz (Rust modeli paylaşımı sorun etmez).
- ID dosyasında `convert_to_identifier` yok; başlıkta da yok.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt` okuma tarafındadır.

**Tahmini maliyet:** 0,5–0,8 gün (tahmin; HP + trigger + sidecar; kanıtsız).
