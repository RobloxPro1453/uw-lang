# process_music.py — music.txt ve ID_music.py

**Kapsam:** `build_module.bat` 5. adım (0,066 s; `DERLEME_SURESI.md:69`).
**Kaynak:** `Module_system 1.171/process_music.py:1-23`.

## Görev ve amaç
`module_music.tracks` listesini `out/music.txt` (sürüm başlığı **yok**) ve `./ID_music.py` olarak yazar.

## Girdi ve çıktılar
- **Girdi:** `module_music.tracks = [(id, dosya_adi, flags, devam_flags), …]` (kit örneği
  `module_music.py:12,16+`; başlık `header_music.py` `mtf_*` sabitleri). Alan adları kodda açık:**track[1]** dosya adı,
  **track[2]** bayraklar, **track[3]** devam bayrakları (`process_music.py:17-18`).
- **Çıktı 1:** `out/music.txt` (`:14-19`): `len(tracks)\n` (başlık yok), her satır
  `<track[1]> <track[2]> <track[2] | track[3]>\n` (`:18`). ID (`track[0]`) çıktıya **girmez**; ilk alan dosya adıdır.
- **Çıktı 2:** `./ID_music.py`: `track_<track[0]> = <sıra>\n` + `\n\n` (`:7-12`); `track[0]` ham yazılır.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `save_tracks()` (`:21-23`). Dosya girdisi/yan dosya yazımı yoktur. `module_music`
`header_music` sabitlerini kullanır; `header_common` importu (`:2`) bu dosyada kullanılmaz.

## Dönüşümler ve kritik kurallar
- Bayrak birleşimi `track[2] | track[3]` Python tamsayı bitwise OR'dur; her ikisi de ondalık `%d` yazılır
  (`:18`). Çakışan bitler varsa aynı sonucu verir.
- Sıra: liste sırası; `ID_music.py` indeksleri bu sırayla.
- Dosya adı olduğu gibi (boşluk/kaçış yok); track[0] ID'si `convert_to_identifier` çağrılmadan yazılır.
- Hata durumu: try/except yok; eksik alan `IndexError`; dosya başlığı bilerek yok.

## Header/ortak bağımlılık
`header_music` (`mtf_culture_*`, `mtf_looping`, `mtf_start_immediately`, `mtf_sit_*`, `mtf_module_track=0x10000000`,
`header_music.py:8-43`); `module_info`, `process_common` (bu dosyada `replace_spaces` kullanılmıyor).

## Entegrasyon testi
`examples/alex` golden'ı: `crates/uw_cli/tests/kit_identity/alex.txt` `out/music.txt` özeti. Native boyut
`decompile-x5-rapor.md:57` 2.508 bayt. Ayrı fixture yok. Not: `.txt` yolu track adını taşımadığı için decompile
tarafında ad dosya kökünden kestirilir (`decompile-x5-rapor.md:173-176` değer yazımı farkları).

## Rust ile birebir eşleşme tuzakları
- İlk alan ID değil **dosya adıdır** (`track[1]`); `track_*` kimliği yalnız `ID_music.py` içindir.
- OR'lanmış ikinci bayrak sayısı ayrı bayt/word değil tek ondalık sayıdır.
- Sürüm başlığı yok; her kayıt tek satır `\n` ile biter (CRLF metin kipi).
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma tarafında bu tabloyu çözer.

**Tahmini maliyet:** 0,2–0,3 gün (tahmin; iki alanlık basit tablo; kanıtsız).
