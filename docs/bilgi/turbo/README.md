# TurboUW hazırlık dizini — `process_*.py` birebir spesifikasyonları (B02)

> **Durum:** araştırma / belge (2026-12-19, B02). Kod yazılmadı; kit klasörüne dokunulmadı; hiçbir Python 2.7 süreci
> çalıştırılmadı. Kaynak tek doğruluk: `Module_system 1.171/process_*.py`, `header_*.py`, `module_*.py` ve yerel kit;
> ölçümler `docs/bilgi/DERLEME_SURESI.md`, araştırma `docs/acikkaynakarastirma/ozet_pack_turbo.md` ve
> `notlar/13-py27-txt.md`. **Lisans:** kit kodu verbatim kopyalanmaz; davranış kendi kelimelerimizle ve dosya:satır
> atıflarıyla anlatılır. 1.171 yerel kit ile hedef 1.174 arasındaki fark bu incelemede doğrulanamadı
> (`notlar/13-py27-txt.md:46,58`).

## 1. Kapsam sayıları (komut çıktısından)
- `Module_system 1.171/` içinde **33** `process_*.py` vardır:
  - **29**'u `build_module.bat` ile sırayla koşar (aşağıdaki ölçülü tablo; `build_module.bat:2-30`);
  - **2**'si adım değil ortak modüldür: `process_common.py` (28 adımın importu), `process_operations.py`
    (29 adımın 15'i + çağrılmayan `process_tags_unused.py` tarafından import edilir);
  - **2**'si boru hattında **çağrılmaz**: `process_line_correction.py` (asla çalıştırılmaz — yıkıcı, yasak),
    `process_tags_unused.py` (tanı, tablo yazmaz).
- **29** `header_*.py` dosyası vardır (`header_ortak.md`).
- 29 adım toplamı **32** çıktı dosyası üretir (`DERLEME_SURESI.md` ve X5 tablosu; listesi §5'te); `examples/alex`
  golden'ı `crates/uw_cli/tests/kit_identity/alex.txt` içinde 32 `out/` + overlay + 3 kilit özetidir.

## 2. Kapsam tablosu (dosya → md → durum)
Durum hepsinde "araştırma hazır; Rust yazıcısı yok" anlamındadır; ölçülen süre parantez içinde.
| # | Process dosyası | Belge | Durum / not |
|---:|---|---|---|
| 1 | `process_init.py` | [process_init.md](process_init.md) | hazır (1,596 s) |
| 2 | `process_global_variables.py` | [process_global_variables.md](process_global_variables.md) | hazır (2,018 s) |
| 3 | `process_strings.py` | [process_strings.md](process_strings.md) | hazır (0,144 s) |
| 4 | `process_skills.py` | [process_skills.md](process_skills.md) | hazır (0,073 s) |
| 5 | `process_music.py` | [process_music.md](process_music.md) | hazır (0,066 s) |
| 6 | `process_animations.py` | [process_animations.md](process_animations.md) | hazır (0,106 s) |
| 7 | `process_meshes.py` | [process_meshes.md](process_meshes.md) | hazır (0,074 s) |
| 8 | `process_sounds.py` | [process_sounds.md](process_sounds.md) | hazır (0,089 s) |
| 9 | `process_skins.py` | [process_skins.md](process_skins.md) | hazır (0,084 s) |
| 10 | `process_map_icons.py` | [process_map_icons.md](process_map_icons.md) | hazır (1,638 s) |
| 11 | `process_factions.py` | [process_factions.md](process_factions.md) | hazır (0,064 s) |
| 12 | `process_items.py` | [process_items.md](process_items.md) | hazır (1,467 s) |
| 13 | `process_scenes.py` | [process_scenes.md](process_scenes.md) | hazır (1,494 s) |
| 14 | `process_troops.py` | [process_troops.md](process_troops.md) | hazır (0,244 s) |
| 15 | `process_particle_sys.py` | [process_particle_sys.md](process_particle_sys.md) | hazır (0,067 s) |
| 16 | `process_scene_props.py` | [process_scene_props.md](process_scene_props.md) | hazır (1,550 s) |
| 17 | `process_tableau_materials.py` | [process_tableau_materials.md](process_tableau_materials.md) | hazır (1,622 s) |
| 18 | `process_presentations.py` | [process_presentations.md](process_presentations.md) | hazır (2,370 s) |
| 19 | `process_party_tmps.py` | [process_party_tmps.md](process_party_tmps.md) | hazır (0,083 s) |
| 20 | `process_parties.py` | [process_parties.md](process_parties.md) | hazır (1,529 s) |
| 21 | `process_quests.py` | [process_quests.md](process_quests.md) | hazır (0,066 s) |
| 22 | `process_info_pages.py` | [process_info_pages.md](process_info_pages.md) | hazır (0,065 s) |
| 23 | `process_scripts.py` | [process_scripts.md](process_scripts.md) | hazır (4,483 s — en yavaş) |
| 24 | `process_mission_tmps.py` | [process_mission_tmps.md](process_mission_tmps.md) | hazır (2,103 s) |
| 25 | `process_game_menus.py` | [process_game_menus.md](process_game_menus.md) | hazır (1,888 s) |
| 26 | `process_simple_triggers.py` | [process_simple_triggers.md](process_simple_triggers.md) | hazır (1,555 s) |
| 27 | `process_dialogs.py` | [process_dialogs.md](process_dialogs.md) | hazır (2,881 s) |
| 28 | `process_global_variables_unused.py` | [process_global_variables_unused.md](process_global_variables_unused.md) | hazır (1,355 s; çıktı yok) |
| 29 | `process_postfx.py` | [process_postfx.md](process_postfx.md) | hazır (0,066 s) |
| — | `process_common.py` | [process_common.md](process_common.md) | hazır (ortak modül, adım değil) |
| — | `process_operations.py` | [process_operations.md](process_operations.md) | hazır (ortak çekirdek, adım değil) |
| — | `process_tags_unused.py` | [process_tags_unused.md](process_tags_unused.md) | hazır (çağrılmıyor, çıktı yok) |
| — | `process_line_correction.py` | [process_line_correction.md](process_line_correction.md) | hazır (çağrılmıyor, **yasak**) |
| — | `header_*.py` (29 dosya) | [header_ortak.md](header_ortak.md) | hazır (ortak altyapı özeti) |

Süreler `DERLEME_SURESI.md:63-93` ikinci ölçümünden (debug `uw.exe`, `examples/alex`; toplam 30,840 s) alınmıştır.

## 3. Öncelik sırası (TurboUW için en değerli ilk)
1. **Golden kapısı + ortak altyapı:** `header_ortak.md`, `process_common.md`, `process_operations.md`; aynı UW
   projesinin Classic (kit/Python 2.7) ve TurboUW çıktısını 32 dosyada SHA-256 + ilk-fark raporuyla kıyaslayan harness
   (mevcut `kit_identity/alex.txt` FNV-1a özetleri başlangıç noktasıdır; `kit_identity.rs:1-17`).
2. **Yan dosya + değişken/quick-string çekirdeği:** `process_init`, `process_global_variables`,
   `process_global_variables_unused` — kayıt numaralarını (global, quick string) ve sıra sözleşmesini kurar.
3. **Bit-paketli ve yüksek değerli tablolar:** `process_items`, `process_troops`, `process_scenes` — en karmaşık
   dönüşümler, en çok kayıt uyumu riski olanlar (64 slot, 256-bit yüz kodu, 128-bit statlar, ad çözümü).
4. **Op tabloları (operatör çekirdeği üstünde ince sarmalayıcılar):** `process_scripts` → `process_dialogs` →
   `process_mission_tmps` → `process_game_menus` → `process_presentations` → `process_parties` → `process_simple_triggers`
   → `process_scene_props` → `process_tableau_materials` → `process_map_icons`.
5. **Basit kayıt tabloları:** `process_skins` (çok bloklu), `process_animations`, `process_factions`, `process_sounds`,
   `process_strings`, `process_skills`, `process_music`, `process_meshes`, `process_particle_sys`, `process_party_tmps`,
   `process_quests`, `process_info_pages`, `process_postfx`.
6. **Atlanabilir/çağrılmayanlar:** `process_global_variables_unused` (yalnız uyarı, istenirse tanı), `process_tags_unused`
   (çağrılmıyor), `process_line_correction` (asla çalıştırılmaz).

İş yığınına göre ilk dikey dilim: **`process_init` + `process_strings` + `process_skills` + `process_quests` +
`process_info_pages` + `process_music` + `process_meshes` + `process_postfx`** gibi operand'sız küçük tablolarla
uçtan uca `out/` üretmek, sonra `process_operations` operand çekirdeğiyle `process_scripts`/`process_dialogs`'a
genişletmek en düşük risktir (öneri).

## 4. Ortak davranışlar (tüm dosyalar için geçerli kısa kurallar)
- **Yan dosya yaşam döngüsü:** `process_init` `tag_uses/quick_strings/variables/variable_uses.txt`'i siler ve değişken
  tohumunu yazar. Sonra her adım `out/variables.txt`, `out/variable_uses.txt`, `out/tag_uses.txt`, `out/quick_strings.txt`
  dosyalarını **yükler → değiştirir → geri yazar** (yalnız kendi kullandığı alt kümeyi). `tag_uses` sayaçları kitte
  `add_tag_use=pass` olduğundan artmaz; dosya 26 boş satır (52 bayt CRLF) kalır. Saklanan sıra `variables.lock` /
  `quick_strings.lock` ilk kullanım sırasını dondurur (`uw_kitrun::merge_variables`, `quick_strings_seed`).
- **ID dosyaları:** Çoğu adım `./ID_<tablo>.py` yazar (staging kökü = `process_*.py`'nin çalışma dizini); `dialogs`,
  `simple_triggers`, `triggers`, `skins` için ID dosyası yoktur. Çoğu `ID`, `convert_to_identifier` kullanır; istisnalar:
  `skills`, `music`, `meshes`, `sounds`, `map_icons`, `factions`, `scenes` (kendi), `parties` (kendi), `quests`,
  `info_pages`, `particle_sys`, `scene_props`, `tableau_materials`, `presentations`, `mission_templates`, `game_menus`
  gibi dosyalarda ham `x[0]` kullanılır (her md'de belirtildi). `header_mission_templates.py:11-13` `ID_scenes/ID_items/ID_strings`
  import eder; `module_skins.py:2` `ID_particle_systems` import eder; `module_parties`, `module_scene_props` ve diğer
  `module_*` dosyaları kendi ID modüllerini import eder (`module_*.py` başlarındaki `from ID_* import *` satırları).
- **Metin kipi ve baytlar:** Python 2.7 Windows'ta yazılan tüm dosyalar CRLF üretir; `module_strings.py` cp1254,
  `module_scene_props.py` cp1252 başlık yorumları taşır fakat Python 2 `str` baytları olduğu gibi yazılır. Bayt eşitliği
  için Latin-1 bayt eşlemesi ve `\r\n` zorunludur (`uw_kitrun::to_latin1` ile aynı sözleşme).
- **Sayı biçimleri:** Tüm float alanları `%f` = sabit 6 ondalık; tamsayılar `%d` ondalık; 56-bit tag kaydırmaları,
  `bignum` (2^126) ve 256-bit yüz kodları 64-bit sınırını aşar (Rust'ta u128/geniş tür veya 64-bit kelime dizisi).
- **Hata felsefesi:** Kit çoğu adımda `try/except` kullanmaz; operand çözülemezse hata basıp `-1` yazmaya devam eder.
  Bazı adımlar (`save_sentences`, `global_variables` bölümleri, `party_tmps` 6+ üye, `budget` uyarıları) hata sonrası devam eder;
  `process_line_correction` ise yıkıcıdır ve yasaktır. TurboUW "sessiz bozulma yok" ilkesiyle bu davranışları açıkça
  modellemeli, uyarı üretmek ile çıktıyı değiştirmek arasındaki farkı belgelemelidir.
- **Import yan etkileri:** `module_troops` importunda `upgrade()/upgrade2()` asker listelerini büyütür; `module_sounds`
  örnek listelerini in-place çiftlere çevirir; `module_animations` `action[0]`'ı indekse çevirir; `module_skins` ve
  `module_mission_templates` import anında `ID_*` dosyalarına ihtiyaç duyar. `process_operations` importu 20+ modülü
  yüklediği için 15 adım 1,3–4,5 s sürer; TurboUW bunların tamamını tek süreçte bellek-içi modele indirmeyi hedefler.

## 5. 32 çıktı dosyası (X5 tablosu ve yazar dağılımı)
`actions` (animations), `conversation`/`dialog_states`/`triggers` (dialogs), `factions`, `info_pages`, `item_kinds1`
(items), `map_icons`, `menus`, `meshes`, `mission_templates`, `music`, `parties`, `party_templates`, `particle_systems`,
`postfx`, `presentations`, `quests`, `quick_strings`, `scene_props`, `scenes`, `scripts`, `simple_triggers`, `skins`,
`skills`, `sounds`, `strings`, `tableau_materials`, `tag_uses`, `troops`, `variable_uses`, `variables`.
Ham bayt boyutları Native için `decompile-x5-rapor.md:43-78` tablosunda; `map.txt` ve `game_variables.txt` kit çıktısı değildir.

## 6. Mevcut Rust koduyla çakışan / eksik noktalar
- **Yazıcı yok (ana boşluk):** `crates/uw_emit/src/lib.rs:1-7,18-31` yalnız Python overlay parçaları (`module_X.py`
  sarmalayıcıları, `uw_runtime.py`) üretir; hiçbir `.txt` tablosu Rust tarafından yazılmaz. TurboUW'nin tüm `process_*`
  yazıcıları yeni iştir; bu dizin onların spesifikasyonudur.
- **Kit sürücüsü mevcut ve yeniden kullanılmalı:** `crates/uw_kitrun/src/lib.rs` staging kopyası, `export_dir` yazımı,
  29 adımın `<python> -B -E -s` sırası (`steps_from_bat`), Latin-1 oku/yaz, `merge_variables`/`quick_strings_seed` (saklanan
  sıra sözleşmesi), `outputs` SHA-256 raporu ve önbellek bu belgelerin davranış sözleşmesini tanımlar. TurboUW yolu
  Python'suz çalışacağı için bu sözleşmeleri (sıra, sidecar, ID, çıktı hash'i) Rust içinde yeniden üretmelidir.
- **Ters yön okuyucu var, yazıcı değil:** `crates/uw_decomp/src/txt/` (`records_a/b/c`, `scripts`, `menus`, `triggers`,
  `presentations`, `decode`) Native `.txt` dosyalarını okuyup UW kayıtlarına çevirir; X5 kapısında 31/32 bayt eşitliği
  elde edilmiştir (`decompile-x5-rapor.md:8-10`). Bu okuma tarafı biçim doğrulaması/test oracle'ı için kullanılabilir;
  fakat yazma yönü, farklı biçimlendirme/kaçış kuralları ve kit ile bayt eşitliği için ayrıca kurulmalıdır.
- **ID dosyaları:** Rust şu an kitin `ID_*.py` dosyalarını staging'e kopyalar (`build.rs:553-558` `no_ids: false`);
  bunları adım adım Python süreçleri staging'de yeniden yazar. Saf TurboUW'de (Python yokken) ID dosyalarına ihtiyaç
  kalmazsa da "çıktı 32 dosyaya ek ID/yan dosya mı üretilmeli" sözleşmesi netleştirilmelidir; not: `uw_kitrun::stage`
  `no_ids` alanı ve `uw_emit`'teki `native_module_*` kopyaları kitin bu bağımlılığını taşır.
- **Keyfi Python ifadeleri:** Modül verileri (`module_items.py` içindeki `weight(...)`, `swing_damage(...)`, `upgrade()`,
  `wp(...)` gibi) import sırasında Python çalıştırılarak çözülür. UW'nin ürettiği overlay `module_*.py` sarmalayıcıları
  da `uw_runtime` ile veri üretir. TurboUW Python'u hiç çalıştırmayacaksa derleyicinin IR/plan modelinden `.txt`'ye
  doğrudan gitmesi, ya da overlay'deki veriyi Python'suz ayrıştırılabilir biçime taşıması gerekir — bu bir tasarım
  kararıdır ve bu belgelerin kapsamı dışındadır (raporda açık soru olarak bırakılmıştır).
- **`kit-meta/easy` ile ilişki:** `kit-meta/easy/ops.json` (1060 işlem), `constants.json`, `manual.toml` atlas türevi
  kolay ad katmanıdır; TurboUW operand yazıcısı kitin `header_operations.py`/`header_common.py` tablolarıyla birebir
  hizalanmalı ve her sürümde çapraz test edilmelidir. 1.171 ↔ 1.174 farkı doğrulanmamıştır.

## 7. TurboUW yol haritası önerisi (tahmin; kanıtsız süreler)
0. **Golden harness ve sınıflandırıcı (1–2 gün):** `uw build examples/alex` çıktısını 32 dosyada SHA-256 + ilk-fark
   raporuyla kıyasla; `kit_identity/alex.txt` özetlerini regresyon olarak bağla; kit çıktısını referans "oracle" al.
1. **Rust modeli + sabit/opcode tabloları (2–3 gün):** `header_common/operations/items/troops/triggers` tablolarını
   kitten türet/kopyalamadan üret (atıf + lisans kontrolü); operatör operand çözücüyü (`process_operations`) yaz.
2. **Yan dosya çekirdeği (1–1,5 gün):** değişken/quick-string/tag_uses durum makinesi, auto-id, saklanan sıra.
3. **Dikey dilim — operand'sız küçük tablolar (1,5–2,5 gün):** `strings, skills, music, meshes, particle_sys, quests,
   info_pages, postfx` + kendi golden testleri; 32 dosya kapısının ilk sekizini yeşile çevir.
4. **Kayıt tabloları (3–5 gün):** `items, troops, scenes, skins, animations, sounds, factions, map_icons, party_tmps,
   parties, scene_props, tableau_materials`; bit-paketleme testleri ve sınır durumları.
5. **Op tabloları (3–5 gün):** `scripts, dialogs, mission_tmps, game_menus, presentations, simple_triggers`; menü/dialog
   biçim incelikleri, `try` derinliği, `cf_`/yerel uyarıları.
6. **Entegrasyon (2–3 gün):** `uw_cli` build yolunda `--turbo`/otomatik seçim, `report.json` uyumu, `variables.lock`/
   `quick_strings.lock` sıra koruma testi, Classic ile bayt eşitliği kapısı, `build_module.bat` sırası ve `out/*.txt`
   zincirinin tamamen kaldırılması; Python ifadesi çözümü için tasarım kararı.
Dosya başına maliyetlerin kaba toplamı ≈18–30 gün (tahmin; ortak harness hariç, üst üste işler var).

## 8. Açık kalanlar / doğrulanamayanlar
- 1.174 resmî kit ile yerel 1.171 klasörü arasındaki opcode/header farkı bu incelemede doğrulanamadı; sayılar yerel
  1.171 dosyalarından okundu (`notlar/13-py27-txt.md:46,58`).
- Bu görevde hiçbir derleme/kit koşusu yapılmadı; süreler `DERLEME_SURESI.md`'den alıntıdır, alex'in ham `.txt` çıktıları
  depoda yoktur (yalnız özet dosyaları ve lock fixture'ları vardır).
- `process_line_correction.py` ve `process_tags_unused.py` boru hattı dışıdır; davranışları yalnız kaynak satırlarından
  okunmuştur, çalıştırılmadı (ilki zaten proje kuralıyla yasaktır).
- `header_parties.carries_gold` içindeki tanımsız `big_num` yazımı kitte çağrılmadığından etkisizdir; ileride kullanılırsa
  hata üretir (kit dosyası değiştirilmez).
