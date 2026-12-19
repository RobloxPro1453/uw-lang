# process_tableau_materials.py — tableau_materials.txt ve ID_tableau_materials.py

**Kapsam:** `build_module.bat` 17. adım (1,622 s; `DERLEME_SURESI.md:81`).
**Kaynak:** `Module_system 1.171/process_tableau_materials.py:1-34`.

## Görev ve amaç
`module_tableau_materials.tableaus` listesini `out/tableau_materials.txt` ve `./ID_tableau_materials.py` olarak yazar;
her tableau kaydının sonuna bir operatör bloğu ekler (`:10-23`). `process_operations` importu nedeniyle 1,6 s sürer.

## Girdi ve çıktılar
- **Girdi:** `module_tableau_materials.tableaus` — kayıt düzeni `(id[0], flags[1], örnek_materyal[2], genişlik[3],
  yükseklik[4], mesh_min_x[5], mesh_min_y[6], mesh_max_x[7], mesh_max_y[8], ifade_bloğu[9])`
  (kit yorumu `module_tableau_materials.py:10-21`).
- **Çıktı 1:** `out/tableau_materials.txt` (`:10-17`): ilk satır `len(tableaus)\n` (**sürüm başlığı yok**);
  her kayıt `"tab_%s %d %s %d %d %d %d %d %d"` = ham id, flags, materyal adı, 6 tamsayı (`:14`) + hemen
  `save_statement_block(tableau[9])` (blok başı `" %d "` ve operandlar, satır sonu yok, `:15`) + `"\n"` (`:16`).
- **Çıktı 2:** `./ID_tableau_materials.py`: `tableau_<tableaus[i][0]> = <i>\n` (`:19-23`; dikkat: dosya/ID öneki
  `tableau_`, `.txt` öneki `tab_`; ad ham, ek boş satır yok).
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:27-34`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/tableau_materials.txt`); Native 16.839 bayt
  (`decompile-x5-rapor.md:73`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → üç `load_*` → `save_tableau_materials` → üç `save_*` (`:25-34`).
`header_tableau_materials.py` yalnız `header_common` + `header_operations` import eder; `module_tableau_materials`
`ID_animations`/`header_items`/`module_constants` da import eder (`module_tableau_materials.py:1-6`).

## Dönüşümler ve kritik kurallar
- **Blok yerleşimi:** kayıt başılığı ile blok aynı satırdadır; 9. tamsayıdan sonra boşluk `save_statement_block`'un
  baştaki `" %d "`inden gelir. Blok boşsa satır `... 0 0 1 \n` (argc=0) gibi biter.
- **Biçim:** genişlik/yükseklik/min/max tamsayı `%d`; material adı string; id `tab_` önekiyle ham ad (dönüştürme yok);
  float yok. `save_python_header` `tableau_` önekini ham adla kullanır.
- **Operand çözümü:** `save_statement_block` maliyet/uyarı kuralları (`process_operations.py:416-460`) burada da geçerlidir;
  global değişken sayaçları/quick string eklemeleri sidecar'lara yansır.
- **Eksik/None:** 10 alandan kısa kayıt `IndexError` (try/except yok); ifade bloğu liste/tuple değilse iterasyon/erişim hatası.
- Sürüm başlığı yok; Windows metin kipi CRLF.

## Header/ortak bağımlılık
`module_info`, `module_tableau_materials`, `process_common`, `process_operations.save_statement_block`,
`load_variables/save_variables`, `load_tag_uses/save_tag_uses`, `load_quick_strings/save_quick_strings`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/tableau_materials.txt` (`kit_identity/alex.txt`); Native 16.839 bayt
(`decompile-x5-rapor.md:73`). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Başlık yok** (ilk satır sayı) ve ID öneki `tableau_` iken tablo öneki `tab_`.
- Kayıt başlığı + blok aynı satır; blok başı `" %d "` baştaki boşluğa dikkat; satır sonu bloktan sonra tek `\n`.
- Tüm 9 başlık alanı tamsayı değil: 3. alan materyal adı `%s`; karışık tipli model gerekir.
- Sidecar yazım sırası: önce dosya kapanır, sonra variables/tag_uses/quick_strings yazılır (`:31-34`).
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` bu tabloyu okur.

**Tahmini maliyet:** 0,4–0,6 gün (tahmin; tek bloklu tablo + sidecar; kanıtsız).
