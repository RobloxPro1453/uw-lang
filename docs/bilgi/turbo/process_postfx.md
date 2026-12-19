# process_postfx.py — postfx.txt (3×4 shader parametresi) ve ID_postfx_params.py

**Kapsam:** `build_module.bat` 29. adım (0,066 s; `DERLEME_SURESI.md:93` — işlem hattının son adımı).
**Kaynak:** `Module_system 1.171/process_postfx.py:1-28`.

## Görev ve amaç
`module_postfx.postfx_params` listesini `out/postfx.txt` (sürüm 1) ve `./ID_postfx_params.py` olarak yazar
(`:12-28`). Yan dosya okumaz/yazmaz; `process_operations` import etmez.

## Girdi ve çıktılar
- **Girdi:** `module_postfx.postfx_params` — kayıt düzeni `(id[0], flags[1], tonemap[2], params1[3], params2[4], params3[5])`;
  her params bir 4 elemanlı float listesi (kit yorumu `module_postfx.py:3-14`; örnek `("default", 0, 0,
  [125.9922, 1.0588, 1.4510, 9.1765], [0.9608, 1.1373, 1.1373, 0.1961], [1.0, 1.0, 1.0, 1.0000])` `:20-22`).
- **Çıktı 1:** `out/postfx.txt` (`write_postfx_params`, `:12-24`):
  - `postfx_paramsfile version 1\n`, `len(postfx_params_list)\n` (`:14-15`);
  - her kayıt: `"pfx_%s %d %d"` = ham id, flags, tonemap (`:17`); hemen `"  %f %f %f %f"` params1 (iki boşlukla başlar, `:21`);
    `"  %f %f %f %f"` params2 (`:22`); `"  %f %f %f %f\n"` params3 (sonda `\n`, `:23`) → tek satır 14 sayı.
- **Çıktı 2:** `./ID_postfx_params.py`: `pfx_<postfx_params_list[i][0]> = <i>\n` satırları + `\n\n` (`:5-10`; ham ad).
- **Yan dosyalar:** yok.
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/postfx.txt`); Native 1.210 bayt (`decompile-x5-rapor.md:61`).
  Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `write_postfx_params(postfx_params)` → `write_python_header(postfx_params)` (`:26-28`). Dikkat: diğer birçok
adımda ID önce yazılırken burada tablo önce, ID sonra yazılır. Importlar: `header_common` (`fxf_*` sabitleri),
`module_info`, `module_postfx` (`:1-3`).

## Dönüşümler ve kritik kurallar
- **Float biçimi:** 12 parametre de `%f` ile altı ondalıklı yazılır (`1.0` → `1.000000`, `125.9922` → `125.992200`).
  Girdide tam sayı verilse de (`0`) `0.000000` olur.
- **Kaçış:** `pfx_` + ham id; `convert_to_identifier`/`replace_spaces`/küçültme yok. Görünen ad yok, yalnız parametreler.
- **Boşluk:** 2. ve 3. grup öncesi **iki boşluk** (`"  %f"`); ilk gruptan önce tek boşluk (`"%d"` sonrası). Satır sonu yok
  satırda değil, son grup `\n` ile biter.
- **Eksik/None:** 6 alandan kısa kayıt veya params listesi 4'ten kısa `IndexError` (try/except yok).
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`header_postfx` (`fxf_highhdr=1`, `header_postfx.py:8`), `header_common` (kullanılan sabit olmasa da import `:1`),
`module_info`, `module_postfx`. `process_common` import edilmez.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/postfx.txt` (`kit_identity/alex.txt`); Native 1.210 bayt (`decompile-x5-rapor.md:61`).
Kit girdisi `module_postfx.py:18+` (`default`, `map_params`, `indoors`, `sunset`, …). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Tüm 12 parametre `%f` altı ondalık; parametre grupları arasında iki boşluk, ilk gruptan önce tek boşluk; son satırda `\n`.
- `ID_postfx_params.py` dosya/ID öneki `pfx_`; `.txt` de aynı `pfx_` ham id (dönüştürme yok); ID dosya sonu `\n\n`.
- Tablo önce, ID sonra yazılır; son adım olduğu için kendisinden sonra sidecar yazan başka adım yoktur (sidecar'lar
  önceki adımların son hâlini taşır).
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma tarafında bu tabloyu çözer.

**Tahmini maliyet:** 0,2–0,35 gün (tahmin; küçük sabit tablo; kanıtsız).
