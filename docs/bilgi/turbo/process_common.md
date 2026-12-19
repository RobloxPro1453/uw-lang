# process_common.py — kimlik dönüştürme ve boşluk kaçışı yardımcıları

**Kapsam:** `build_module.bat` adımı **değil**; 28 `process_*.py` dosyası tarafından import edilen ortak modül.
**Kaynak:** `Module_system 1.171/process_common.py:1-30`.

## Görev ve amaç
Modül verisindeki görünen adları `ID`/`.txt` token'larına çeviren üç saf fonksiyon sağlar. Çıktı dosyası yazmaz,
kendi başına çalıştırılmaz.

## Girdi ve çıktılar
- **Girdi:** Python `str` (bayt) değerleri.
- **Çıktı:** `str`; dosya yok.

## Dönüşümler ve kritik kurallar
1. `convert_to_identifier(s0)` (`:4-15`): sırayla
   - `" "` → `"_"` (`:5`), `"'"` → `"_"` (`:6`), `` "`" `` → `"_"` (`:7`),
     `"("` → `"_"` (`:8`), `")"` → `"_"` (`:9`), `"-"` → `"_"` (`:10`);
   - `","` silinir (`:11`), `"|"` silinir (`:12`), `"\t"` → `"_"` (`:13`);
   - sonunda `string.lower` ile **ASCII/Python 2 bayt küçültme** (`:14`).
   Diğer noktalama (`/`, `:`, `!`, `#`, nokta, Türkçe baytlar) değiştirilmez.
2. `convert_to_identifier_with_no_lowercase(s0)` (`:17-27`): aynı dönüşüm, **küçültme yok**; yalnız
   `process_operations.insert_quick_string_with_auto_id` içinde auto-id gövdesi için kullanılır
   (`process_operations.py:329`).
3. `replace_spaces(s0)` (`:29-30`): önce `"\t"` → `"_"`, sonra `" "` → `"_"`; yalnız bu iki karakter; küçültme yok.

## Bağımlılıklar
Yalnız `string`, `types` (`:1-2`). `header_*` importu yok.

## Nerede kullanılır (özet)
- `ID_*.py` adları ve `.txt` kimlik token'ları için `convert_to_identifier` (`process_strings.py:14,20`,
  `process_scripts.py:18-29`, `process_items.py:14,26`, `process_troops.py:34,101`, `process_scenes.py:9,50`,
  `process_parties.py:22,62`, `process_factions.py:42`, `process_quests.py` değil çoğu tabloda).
- Görünen ad/metin/başlık boşluklarını `_` yapan `replace_spaces` (`process_strings.py:14`, `process_items.py:26`,
  `process_troops.py:34`, `process_factions.py:42,51`, `process_meshes.py:13`, `process_skins.py:81`).
- Bazı adımlar kendi yerel `string.replace(x, " ", "_")` çağrısını kullanır (ör. `process_dialogs.py:175`,
  `process_game_menus.py:13,18,26`, `process_quests.py:14-15`, `process_skills.py:20`, `process_info_pages.py:14`);
  o yerlerde **yalnız boşluk** değişir, sekme değişmez, küçültme/`-`/`'` dönüşümü yoktur. TurboUW'de iki aile ayrı tutulmalıdır.
- `process_skins.py:13-14` kendi daha dar `replace_spaces`'ini tanımlar (yalnız boşluk; tab dönüşmez).
- `process_operations.insert_quick_string_with_auto_id` (`:327-362`) auto-id üretiminde lowercase'siz varyantı kullanır.

## Entegrasyon testi
Saf fonksiyonlar; depoda ayrı birim fixture'ı yok. Dolaylı kanıt: `examples/alex` 32 dosyalık çıktının
`crates/uw_cli/tests/kit_identity/alex.txt` özetleri (ör. `out/strings.txt`, `out/troops.txt`, `out/conversation.txt`).

## Rust ile birebir eşleşme tuzakları
- Python 2 `str.lower()` bayt tabanlıdır; Latin-1 dışı UTF-8 baytları (mod `.uw` dosyaları UTF-8 ise) farklı
  davranabilir. `uw_kitrun` çıktıları Latin-1 bayt olarak okur/yazar (`crates/uw_kitrun/src/lib.rs:368-385`);
  dönüştürme bayt düzeyinde veya Latin-1 kod noktaları üzerinde yapılmalıdır.
- Sıra önemlidir: `|`/`,` silinir, ikiz karakterler (`'` → `_`, `-` → `_`) tek tek `_` olur (ardışık iki karakter iki `_` üretir).
- `replace_spaces` boşluk/sekme dışına dokunmaz; bazı adımların inline `replace(…, " ", "_")` çağrısıyla aynı sanılmamalıdır.

**Tahmini maliyet:** 0,1–0,25 gün (tahmin; 3 saf fonksiyon + özellik testleri; kanıtsız).
