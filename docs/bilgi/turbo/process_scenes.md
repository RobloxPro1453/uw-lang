# process_scenes.py — scenes.txt (geçitler + sandık birlikleri + dış arazi) ve ID_scenes.py

**Kapsam:** `build_module.bat` 13. adım (1,494 s; `DERLEME_SURESI.md:77`).
**Kaynak:** `Module_system 1.171/process_scenes.py:1-80`.

## Görev ve amaç
`module_scenes.scenes` listesini `out/scenes.txt` ve `./ID_scenes.py` olarak yazar; her sahnenin geçit adlarını
sahne indekslerine çözer, sandık birlik adlarını `troops` içinde arar, dış arazi kodunu ekler (`:26-71`).

## Girdi ve çıktılar
- **Girdi:** `module_scenes.scenes` — `process_scenes.py:18-20` konum sabitleri: `scene[0]` ad,
  `scene[8]` passages (ad listesi), `scene[10]` outer terrain (isteğe bağlı). Kit yorumu `module_scenes.py:5-25`
  alan düzeni: `(id, flags, mesh, body, (minx,miny), (maxx,maxy), water, terrain_code, passages, chest_troops, [outer_terrain])`.
  `troops` listesi `module_troops`'tan gelir (`:16`); `find_troop` `header_troops.py:242-252` içindedir.
- **Çıktı 1:** `out/scenes.txt` (`:45-71`): `scenesfile version 1\n`, `" %d\n"` `len(scenes)` (baştaki boşluk, `:48`);
  her sahne:
  - `"scn_<convert_to_identifier(scene[0])> <replace_spaces(scene[0])> <scene[1]> <scene[2]> <scene[3]>
    <scene[4][0]:%f> <scene[4][1]:%f> <scene[5][0]:%f> <scene[5][1]:%f> <scene[6]:%f> <scene[7]>"` + `" "` (`:50`; 11 yer tutucu:
    `%s %s %d %s %s %f %f %f %f %f %s `);
  - `"\n  %d "` `len(passages)` (`:52`), her geçit için `write_passage` ile `" %d "` (baştaki/sondaki boşluklarla; `:42`);
  - `"\n  %d "` `len(chest_troops)` (`:56`), her birlik için `" %d "` (`:64`);
  - `"\n"` (`:65`); outer terrain varsa `" %s "` (`scene[10]`), yoksa `" 0 "` (`:66-69`); sonra `"\n"` (`:70`).
- **Çıktı 2:** `./ID_scenes.py` (`:6-10`): `scn_<convert_to_identifier(scenes[i][0])> = <i>\n`; ek boş satır yok.
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:73-80`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/scenes.txt`); Native 98.571 bayt (`decompile-x5-rapor.md:66`).
  Kit örneği `module_scenes.py:47-58`: `("random_scene", sf_generate|sf_randomize|sf_auto_entry_points, "none", "none",
  (0,0),(240,240),-0.5, "0x3000…", [], [], "outer_terrain_plain")`. Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
1. `print` ve **hemen** `save_python_header()` (`:12-13`) — `ID_scenes.py`, `process_operations` import edilmeden
   önce yazılır (dosya 15-16. satırlarda import edilir; Python'da importlar modül yüklenirken bu çağrılardan sonra çalışır).
2. `from process_operations import *` + `from module_troops import *` (`:15-16`); bu, tüm `module_*` tablolarını yükler
   (sürenin nedeni: `process_operations.py:8-29`).
3. `write_passage` (`:26-42`): `passage == "exit"` → **100000**; `passage == ""` → **0**; aksi hâlde `scenes` içinde
   `scenes[n][0] == passage` **tam eşitlikle** aranır (`break` yok, bulunursa ilk eşleşme sabit kalır çünkü `found=1`).
   Bulunamazsa hata basılır ve `do_error()` çağrılır (`:38-41`; tanımlı olmadığından bu dal `NameError` ile crash eder — kit davranışı).
   Dikkat: `"exit"`/`""` özel denetimleri arama döngüsünden **sonra** gelir; sahnede gerçekten `"exit"` adlı sahne
   olsa bile sonuç 100000'dir.
4. Sandık birlikleri: `find_troop(troops, chest_troop)` büyük/küçük harf duyarlı tam eşitliktir (`header_troops.py:242-252`);
   bulunamazsa hata basılır ve `troop_no = 0` yazılır (`:58-64`); bulunursa `add_tag_use` (no-op) çağrılır.
5. `write_vec` tanımlıdır (`:23-24`) ama kullanılmaz.

## Dönüşümler ve kritik kurallar
- **Sayı biçimi:** min/max koordinatları ve `water-level` `%f` (6 ondalık); `scene[4]`/`scene[5]` 2'li demet/liste
  (indeks erişimi); flags `%d`; terrain code `%s` (onaltılık metin `"0x…"` olduğu gibi); outer terrain `%s` veya `0`.
- **Kaçış:** ID `convert_to_identifier`; ilk satırdaki görünen ad yalnız `replace_spaces`; mesh/body/terrain olduğu gibi.
- **Boşluk deseni:** her kayıt çok satırlıdır: başlık satırı, iki boşluk girintili geçit satırı (`"\n  %d "` + `" %d "`),
  iki boşluk girintili sandık satırı, yeni satırda `" <outer> "` + `"\n"`. Sayılar arasında iç içe boşluklar (`" %d "`) korunur.
- **Eksik/None:** `chest_troops`/`passages` zorunlu (`scene[9]`, `scene[8]`); `len(scene) > 10` değilse outer terrain `" 0 "`.
  `scene[7]` tercihen hex metin; sayı verilirse `%s` ondalık basar (kit verisi metin verir).
- **Hata durumu:** try/except yok; eksik alan `IndexError`; bilinmeyen geçit `NameError` ile süreci bitirir; bilinmeyen
  sandık birliği sessizce 0'a düşer (uyarı stdout).
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`header_scenes` (`scene_name_pos`, `passages_pos=8`, `sf_*`), `header_triggers`, `header_operations`, `module_constants`
(`module_scenes.py:1-5`); `module_info`, `process_common`, `process_operations`, `module_troops` (`find_troop`).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/scenes.txt` (`kit_identity/alex.txt`); Native 98.571 bayt (`decompile-x5-rapor.md:66`).
`ID_scenes.py` `header_mission_templates.py:11` tarafından da import edildiği için staging'de erken üretilmesi önemlidir.
Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Geçit çözümü **tam eşitlik** (`scenes[n][0] == passage`) ve özel `"exit"`/`""` değerleri; `find_object` (lowercase) kullanılmaz.
- Sandık birliği `find_troop` **case-sensitive**; bulunamayınca `0` (hata sonrası devam), geçitte bulunamayınca crash — farklı hata felsefesi.
- `" %d\n"` sayı satırındaki baştaki boşluk (`:48`) ve geçit/sandık satırlarında iç boşluklar (`" %d "` iki yanda da boşluk);
  `write_passage` `:42` formatı baştan/sondan boşluklu olduğu için `"  %d  %d  %d "` gibi çift boşluklar oluşur.
- `%f` 6 basamak; `-0.5` → `-0.500000`; büyük koordinatlar `240.000000`.
- `ID_scenes.py`'de `convert_to_identifier` uygulanır; çıktı ilk satırında hem dönüştürülmüş ID hem `replace_spaces(ad)` vardır.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt` okuma tarafında sahne tablosunu çözer.

**Tahmini maliyet:** 0,6–1 gün (tahmin; indeks çözümü + çok satırlı biçim + hata politikası; kanıtsız).
