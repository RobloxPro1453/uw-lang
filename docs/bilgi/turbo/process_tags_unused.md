# process_tags_unused.py — kullanılmayan tag uyarıları (çağrılmıyor, tablo yazmaz)

**Kapsam:** `build_module.bat` içinde **yok**; 29 adım dışında. 1.171 kitinde dosya mevcuttur ancak boru hattında koşulmaz
(`docs/acikkaynakarastirma/repolar/mb-warband-module-system.md:17`; `build_module.bat:1-31`).
**Kaynak:** `Module_system 1.171/process_tags_unused.py:1-164`.

## Görev ve amaç
`out/tag_uses.txt` sayaçlarını okuyup kullanılmayan (sayaç 0) kayıtlar için tür tür `WARNING: <Tür> is never used: <ad>`
satırları basar (`:6-164`). **Hiçbir dosya yazmaz.** Bugünkü kit zincirinde `process_operations.add_tag_use` `pass`
olduğundan (`process_operations.py:186-190`) sayaçlar hiç artmaz; `tag_uses.txt` içeriği boş/26 satır kalır ve pratikte
bu betikten beklenen uyarılar zaten çıkmaz. Gelecekte sayaçlar açılırsa tanı aracı olarak kullanılabilir.

## Girdi ve çıktılar
- **Girdi:** `out/tag_uses.txt` (`load_tag_uses`, `process_operations.py:192-212`; her satır `tag obje sayaç;` üçlüleri);
  `process_operations` importu üzerinden tüm `module_*.py` tabloları (adları uyarıda göstermek için).
- **Çıktı:** yalnız stdout.
- **Fixtures:** yok; derleme çıktısı/golden'a katkısı yoktur.

## Çalışma sırası ve kurallar
- Her tür için `length` başta 0; `tag_uses[tür]` listesinde **son sıfırdan büyük** indeks `length` olur (`:10-13` vb.);
  sonra `0..length-1` arasında sayaç 0 olanlar uyarılır. Yani kullanılmış en son kaydın ötesindeki kayıtlar için uyarı
  **verilmez**.
- Türler ve özel istisnalar: `strings` (`i > 3` ise, `:11-18`), `items` (`i > 1`, `:21-28`), `troops` (`i > 3`, `:31-39`),
  `factions` (tümü, `:42-49`), `quests` (tümü, `:52-59`), `party_templates` (`i > 3`, `:62-70`), `parties`
  (adında `"temp_"` geçmeyenler, `:73-81`), `mission_templates` (tümü, `:94-101`), `game_menus` (`i > 0` ve içte `i > 1`,
  `:104-112`), `scripts` (adında `"game_"` geçmeyenler, `:115-123`), `particle_systems` (adında `"game_"` geçmeyenler,
  `:126-134`). `scenes`, `scene_props`, `sounds`, `map_icons` blokları **yorumlanmıştır** (`:83-91,136-164`).
- `strings/items/...` tabloları `process_tags_unused.py`'de isimle kullanılır; bunlar `process_operations` importuyla gelir
  (scriptte doğrudan `from module_troops import *` vb. yoktur; `process_operations`'ın yan etkisine güvenir).
- Hata durumu: `process_operations` importu başarısız olursa çöker; try/except yok. Ad arama `find` ile küçük harfe
  çevrilmiş gibi değil, orijinal adın `.lower()` kopyasında yapılır (`:80,122,133`).
- Bellek/CPU: `process_operations` importu nedeniyle `global_variables_unused` gibi yavaştır; ancak koşulmadığı için
  derleme süresine katkısı yoktur.

## Header/ortak bağımlılık
`module_info`, `process_common`, `process_operations` (`load_tag_uses`, `tag_*` sabitleri `header_common.py:359-384`),
tüm modül tabloları (import yan etkisiyle).

## Rust ile birebir eşleşme tuzakları / mevcut durum
- Boru hattında çağrılmadığı için TurboUW'nin kapsamına **çıktı olarak girmez**; istenirse `uw_check` tanı kuralına
  dönüştürülebilir (`ozet_pack_turbo.md:80` benzeri değerlendirme `global_variables_unused` için yapılmıştır).
- `add_tag_use` kitte no-op olduğundan etkin davranış "her zaman boş uyarı kümesi"dir; sayaçları canlandırmak ayrı bir
  kit-dışı tasarım kararıdır (kit dosyası değiştirilmez).
- Mevcut Rust'ta karşılığı yok; `uw_kitrun` bu adımı da koşturmaz (`build_module.bat` sırası yalnız 29 adımdır).

**Tahmini maliyet:** 0 gün (kapsam dışı; istenirse 0,25–0,5 gün tanı kuralı — tahmin, kanıtsız).
