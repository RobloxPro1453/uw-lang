# process_info_pages.py — info_pages.txt ve ID_info_pages.py

**Kapsam:** `build_module.bat` 22. adım (0,065 s; `DERLEME_SURESI.md:86`).
**Kaynak:** `Module_system 1.171/process_info_pages.py:1-28`.

## Görev ve amaç
`module_info_pages.info_pages` listesini `out/info_pages.txt` ve `./ID_info_pages.py` olarak yazar (`:8-27`).
En basit "id + iki uzun metin" tablolarındandır.

## Girdi ve çıktılar
- **Girdi:** `module_info_pages.info_pages = [(id, başlık, gövde), …]`
  (kit yorumu `module_info_pages.py:1-7`; kayıtlar `module_info_pages.py:9+`; `("morale", "Morale", "Morale represents …")`).
- **Çıktı 1:** `out/info_pages.txt` (`:8-16`): `infopagesfile version 1\n`, `len(info_pages)\n`; her kayıt
  `"ip_%s %s %s"` = ham `info_page[0]`, `string.replace(info_page[1], " ", "_")`, `string.replace(info_page[2], " ", "_")`
  + `"\n"` (`:14-15`). Satır sonunda boşluk **yoktur**; alanlar tek boşlukla ayrılır.
- **Çıktı 2:** `./ID_info_pages.py`: `ip_<info_pages[i][0]> = <i>\n` satırları + `\n\n` (`:18-23`; ham ad,
  `convert_to_identifier` yok).
- **Yan dosyalar:** yok; variables/tag_uses/quick_strings okunmaz/yazılmaz.
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/info_pages.txt`); Native 13.780 bayt
  (`decompile-x5-rapor.md:50`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_info_pages()` → `save_python_header()` (`:25-27`). Importlar: `module_info`, `module_info_pages`,
`process_common` (`:3-6`). Dikkat: veri dosyası `module_info_pages.py` (alt çizgili) olarak `process_info_pages.py:4`'te
import edilir; `module_info.py` ile karıştırılmamalıdır. `header_*` sabiti bu dosyada doğrudan kullanılmaz.

## Dönüşümler ve kritik kurallar
- **Yalnız boşluk:** başlık ve gövdede `string.replace(metin, " ", "_")`; sekme değişmez, `convert_to_identifier`/
  `replace_spaces`/küçültme yok. Gövdedeki `^^`, noktalama, kesme işaretleri, büyük harfler aynen korunur.
- **Çok uzun satırlar:** gövde tek satır olabilir (kit kaydı ~binlerce karakter) — satır kırma/yeniden sarma yok,
  tüm metin tek satırda `\n` ile biter. TurboUW'de satır-bazlı varsayımlar (ör. sabit tampon) kullanılmamalıdır.
- **ID eşleşmesi:** `ip_` + ham ad; `ID_info_pages.py` sıra = liste sırası.
- **Hata durumu:** try/except yok; 3 alandan kısa kayıt `IndexError`; None metin `TypeError`.
- Windows metin kipi CRLF; dosya sonu son kaydın `\n`'i (ekstra boş satır yok).

## Header/ortak bağımlılık
`module_info`, `module_info_pages`, `process_common` (bu dosyada yalnız import; inline `string.replace` kullanılır).
`header_*` sabiti doğrudan kullanılmaz (`header_common` importu `module_info_pages`'te değil; `string` modülü import edilir).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/info_pages.txt` (`kit_identity/alex.txt`); Native 13.780 bayt (`decompile-x5-rapor.md:50`).
Kit girdisi `module_info_pages.py:9+` (6 civarı bilgi sayfası; `morale`, `economy`, `courtship`, `politics`,
`character_backgrounds`, `military_campaigns` gibi uzun gövdeliler). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Gövde/başlıkta **yalnız boşluk** `_` olur; sekmeler ve diğer boşluk türleri olduğu gibi kalır.
- Satır sonunda boşluk yok (`"%s %s %s"` + `\n`); `quests.txt`'ten farkı budur.
- Çok uzun gövdede biçimlendirme/yeniden kaçış yok; CP1252/CP1254 baytları Latin-1 eşlemesiyle korunmalıdır.
- `ID_info_pages.py` dosya sonu `\n\n`; ham ID.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma yapar.

**Tahmini maliyet:** 0,2–0,35 gün (tahmin; basit tablo; kanıtsız).
