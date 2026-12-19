# process_strings.py — strings.txt ve ID_strings.py

**Kapsam:** `build_module.bat` 3. adım (0,144 s; `DERLEME_SURESI.md:67`).
**Kaynak:** `Module_system 1.171/process_strings.py:1-27`.

## Görev ve amaç
`module_strings.strings` listesindeki `(id, metin)` çiftlerini `out/strings.txt` tablosuna ve
`./ID_strings.py` başlığına yazar (`:8-26`). ADIM 1–2'nin yan dosyalarını okumaz/yazmaz.

## Girdi ve çıktılar
- **Girdi:** `Module_system 1.171/module_strings.py` `strings = [(id, text), …]` (`module_strings.py:2+`;
  dosya başı `# -*- coding: cp1254 -*-`, `:1`). `module_info.export_dir` (`process_strings.py:3`).
- **Çıktı 1:** `out/strings.txt` (`process_strings.py:8-15`):
  `stringsfile version 1\n`, `len(strings)\n`, sonra her satır
  `str_<convert_to_identifier(id)> <replace_spaces(metin)>\n` (`:14`).
- **Çıktı 2:** `./ID_strings.py` (staging çalışma dizini): her kayıt `str_<convert_to_identifier(id)> = <sıra>\n`
  ve sonunda ek boş satır (`\n\n`, `:17-22`).
- **Bağımlılık:** önceki adımlardan dosya girdisi yok; `module_strings` importu kendi başına değerleri verir.

## Çalışma sırası ve dönüşümler
`print` → `save_python_header()` → `save_strings()` (`:24-26`). Sıra liste sırasıdır; indeks = satır sırası.
- `id`: `convert_to_identifier` (boşluk, `'`, `` ` ``, `(`, `)`, `-`, sekme → `_`; `,` ve `|` silinir; ASCII lower;
  `process_common.py:4-15`). Örnek kit kayıtları: `("no_string", "NO STRING!")`, `("empty_string", " ")`
  (`module_strings.py:3-4`).
- `metin`: `replace_spaces` yalnız boşluk ve sekmeyi `_` yapar (`process_common.py:29-30`); `{!}`, `{s0}` gibi
  işaretler, noktalama ve büyük/küçük harf **korunur**. Boşluk içeren metinlerde `" "` → `"_"` (ör. `"No one"` → `"No_one"`).
- Metin gerçekten tek bir `" "` ise (`empty_string`) çıktı `empty_string _` olur; bu birebir korunmalıdır.
- Lokalizasyon/kaçış: bu adımda dil dosyası veya `str()` dönüşümü yoktur; baytlar `module_strings.py` kodlamasından
  (cp1254 baytları, Python 2 `str`) olduğu gibi gelir.
- Hata durumu: try/except yoktur; kayıt 2'li demet değilse import/çalışma zamanı hatası süreci durdurur. Dosya yazımı
  kapanıştan sonra tamamlanır (yarıda kalırsa kısmi dosya riski kit davranışıdır).

## Header/ortak yardımcı bağımlılığı
`header_common` (import edilir ama kullanılan ad yok, `:2`), `module_info`, `process_common`
(`convert_to_identifier`, `replace_spaces`). `header_common`'daki `opmask_*` vb. burada kullanılmaz.

## Entegrasyon testi
Kanonik girdi `examples/alex` build'idir; beklenen özet `crates/uw_cli/tests/kit_identity/alex.txt` içindeki
`out/strings.txt` satırıdır. Native bayt hedefi `decompile-x5-rapor.md:72` (477.373 bayt; Steam Native; kit `.py`
yolu baseline'ı 477.268 bayt olduğu için strings farkı `:80-84`'te açıklanır). Ayrı küçük fixture yoktur.

## Rust ile birebir eşleşme tuzakları
- `convert_to_identifier` (dönüştürülmüş ID) ile `replace_spaces` (görünen metin) farkı karıştırılmamalı: ID küçültülür
  ve `-`/`'`/parantez dönüştürülür, metin yalnız `_` olur.
- CP1254 kodlamalı baytlar: Unicode-normalize etmeden Latin-1 bayt eşlemesi korunmalıdır (`uw_kitrun::to_latin1` ile uyum).
- `ID_strings.py` dosya sonundaki `\n\n` ve satır sonu LF/CRLF: kit Python 2 Windows metin kipi CRLF yazar; staging'de
  ID dosyaları `open(..., "w")` ile yazılır. ID dosyaları `.txt` çıktı kapısında değildir ama sonraki adımların importu içindir.
- `strings.txt` yazımında `_` geri çevrilemez (boşluk/alt çizgi ayrımı kayıp) — yalnız yazma yönünde birebir eşleşme hedeflenir.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuyucu tarafında `strings.txt` biçimini çözer; tersi yön yoktur.

**Tahmini maliyet:** 0,25–0,5 gün (tahmin; basit tablo + ID + test; kanıtsız).
