# diegoami/diplomacy-plus-for-warband

> **Özet:** Diplomacy 4.3 + birkaç OSP scriptini Module System **1.165** kaynak ağacı olarak ve `Module_data 1.165` ile birlikte barındıran mod; derlenmiş çıktı içermez. Lisansı yoktur (README "public domain" dese de doğrulanamaz): kod **kopyalanamaz**, ancak `uw corpus` ve Diplado ile sürüm farkı/karşılaştırma için read-only kaynak korpusudur (P0, ikincil).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/diegoami/diplomacy-plus-for-warband> |
| Son commit | 2019-09-28, `8b7118a` (GitHub API `pushed_at=2019-09-28T16:12:36Z`, `commits` Link son sayfa=25, `archived=false`, `stars=3`, `forks=1`, `default_branch=master`; klon `git log -1`: `2019-09-28 18:12:35 +0200`, Diego Amicabile, "Update README.md"; diğer uçlar: `custom_commander 53118a6` 2019-09-15, `fix_exile fdbbd81` 2017-04-27; erişim 2026-12-18) |
| Lisans | **Belirtilmemiş / yok** — GitHub API `license=null`, `repos/diegoami/diplomacy-plus-for-warband/license` 404; klonda `LICENSE`/`COPYING`/`NOTICE` yok; README yalnız "some public domain scripts" der (`README.md:5`), repo lisansı vermez. SPDX: `NONE` |
| Klon | `_yerel/acikkaynakarastirma/repolar/diplomacy-plus-for-warband/` — SHA `8b7118a10444f11a8808b77f3ddf5097fd1fa656` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | Python 2.7 Module System 1.165 (117 `.py` + 2 `.txt` + `.bat`/`.sh`; `Module_system 1.165/` 121 dosya) + `Module_data 1.165/` 9 dosya; toplam 134 dosya, 9,76 MB |
| Öncelik | **P0** — v0.4.0 için ücretsiz/read-only sürüm farkı ve `uw corpus` kaynak korpusu; derlenmiş çıktısı yok, golden çıktı değeri Diplado'ya göre ikincil |

## Ne yapar (kanıtlı)

- **İçerik ve krediler:** `README.md` başlığı "DIPLOMACY 4.3 PLUS"; "Just the Diplomacy 4.3 Mod with some public domain scripts" (`:5`), Nexus indirme bağlantısı (`:6`), krediler: Diplomacy 4.3 — Waihti, hessuu, fisheye, rubik, jrider, Mjöllnir, Akmar Nibelung, zParsifal; OSP: Customizable Sparring v1.0 (Jinnai, lazeras uyarlaması), Bodyguards/Escorts in Town/Village Scenes v2.0 (Caba`dr), Can sell slaves to manhunters / attack manhunters (Glabrezu), Taunting (Efe Karacar) (`README.md:8-12`). Özellikler: birliklerin savaş başında hücum etmeyip mevzi tutması (kuşatma savunması hariç), F9/F10/F11 ile Anti-Cavalry/Anti-Infantry/Anti-Archers formasyonları, sürgünden lord dönüşü düzeltmesi (Dj_FRedy), NPC import/export menüsü (rubik), sürgünden dönen lord seçimi düzeltmesi (`README.md:13-17`). Yeni sürüm olarak Diplado'ya işaret eder (`README.md:20-22`). `README.txt` aynı metnin düz metnidir.
- **Kaynak ağacı (`Module_system 1.165/`):** 30 `module_*.py` (scripts `module_scripts.py` 63.715 satır/2,97 MB; dialogs `module_dialogs.py` 41.139/1,99 MB; game_menus 18.279; mission_templates 15.524; presentations 14.559; simple_triggers 6.661; strings 4.500; troops 2.250; animations 2.110; scene_props 2.999; items 1.235; constants 2.253 vb.), `header_*.py` (`header_operations.py` 1.736 satır), `ID_*.py` (ör. `ID_scripts.py` 669, `ID_troops.py` 936, `ID_items.py` 604, `ID_menus.py` 257, `ID_quests.py` 184, `ID_presentations.py` 52, `ID_factions.py` 35 satır), `process_*.py` (29 adım), `module_info.py`, `variables.txt`, `Readme.txt` (TaleWorlds kit README'si). `module_items.py` item girişi sayısı 604 (`^\s*\["` deseni) = `ID_items.py` 604 satır. `module_scripts.py` içinde `##diplomacy` işaretleri 1.197 satırdadır. Renk/oyun modülünün derlenmiş `.txt` çıktıları repoda **yoktur** (kök yalnız `README.md`, `README.txt`, `.gitignore`, `desktop.ini`; `Module_system 1.165/` içindeki tek `.txt`'ler `Readme.txt` ve `variables.txt`).
- **Kodlama:** `module_scripts.py:1`, `module_dialogs.py:1`, `module_strings.py:1` `# -*- coding: cp1254 -*-`; `module_scene_props.py:1` `cp1252`. Diplado ile aynı encoding kullanımı.
- **Derleme akışı (eski 1.165 usulü):** `Module_system 1.165/build_module.bat` sırasıyla 29 `process_*.py` adımını (`process_init.py`, `process_global_variables.py`, `process_strings.py`, …, `process_dialogs.py`, `process_global_variables_unused.py`, `process_postfx.py`) `python` ile çağırır, `*.pyc` siler ve `pause>nul` yapar; `build_module.sh` aynı listeyi `python` + `rm *.pyc` ile yapar. `module_info.py:9` `export_dir = "C:/Program Files (x86)/Steam/steamapps/common/MountBlade Warband/Modules/DiploCommander/"` — makineye özgü sabit yol; çalıştıranın düzenlemesi gerekir. W.R.E.C.K. yoktur (native `process_*.py` + `header_*.py` mimarisi; `compiler.py` yok). Kaynakta WSE/WSE2 referansı yoktur (`rg "wse_"` boş).
- **`Module_data 1.165/` (9 dosya):** `Flora_kinds.py`, `Ground_specs.py`, `Skyboxes.py` üretici scriptleri ve çıktıları `flora_kinds.txt` (82 kayıt), `skyboxes.txt` (14 kayıt), `ground_specs.txt`; ayrıca `ground_spec_codes.h`, `readme.txt` ve `STEPS.txt`. `STEPS.txt` "run all py files; copy flora_kinds.txt, skyboxes.txt, ground_specs.txt to Data/; if a new ground_spec is added/deleted engine c++ code should be recompiled" der; yani Data dosyaları oyunun `Modules/<mod>/Data/` klasörüne kopyalanır.
- **Branch/release durumu:** `git ls-remote --heads`: `master 8b7118a`, `custom_commander 53118a6`, `fix_exile fdbbd81`; GitHub API release listesi boştur (0 release). Master'da 25 commit vardır; `desktop.ini` Windows klasör artığıdır (zararsız).
- **Test/CI yoktur**; derlenmiş çıktı olmadığından bu repoda çıktı-kaynak eşleşmesi kanıtı da yoktur (kaynak sayıları `uw corpus` ile ayrıca çıkarılmalıdır).

## Lisans ve kod alınabilir mi

- **Kod kopyalanamaz (lisans belirtilmemiş).** GitHub API `license=null`, `/license` 404, klonda lisans dosyası yoktur. README'deki "some public domain scripts" ifadesi (`README.md:5`) yalnız bir iddiadır; hangi dosyaların public domain olduğunu belirtmez ve repo için lisans vermez. Kredi listesi (`README.md:8-12`) Diplomacy 4.3'ün ve OSP scriptlerinin ayrı yazarlarına ait telif hakkı bulunduğunu gösterir; her bileşen için yeniden kullanım izni ayrıca yazarlardan alınmadan kullanılamaz.
- Ayrıca depo içindeki `Module_system 1.165/` TaleWorlds'in resmî Module System kopyasını içerir; TaleWorlds kit dosyaları için açık OSS lisansı yoktur ve UW deposuna commit edilmemelidir (`notlar/04-corpus.md:39`). `Module_data 1.165/` de kit eklentisidir.
- Bu nedenle yalnız **fikir, davranış, sürüm farkı ve format gözlemi** alınabilir; kaynak dosyalar, kit kopyası, Data script'leri ve türetilmiş fixture'lar UW deposuna alınmaz, yalnız `_yerel/acikkaynakarastirma/repolar/diplomacy-plus-for-warband/` altında yerel read-only kalır. Kaynak bağlantısı raporlarda verilir.

## UW'ye somut kazanç

- **`uw corpus` için ikinci gerçek mod (1.165 tabanı):** `uw corpus "Module_system 1.165"` `uw_cli/src/corpus.rs:1-10` metinsel taramasıyla operasyon/tetik/Native-dışı script profili çıkarır. Diplado (1.174 Steam türevi) ile yan yana konduğunda Diplomacy ailesinin iki sürüm noktası olur: `module_scripts.py` 63.715 → 73.685 satır, `module_dialogs.py` 41.139 → 45.669, `module_game_menus.py` 18.279 → 21.994, `module_mission_templates.py` 15.524 → 17.864, `module_presentations.py` 14.559 → 18.893, `module_strings.py` 4.500 → 5.153, `module_troops.py` 2.250 → 2.750, `module_items.py` 1.235 → 1.288, `module_simple_triggers.py` 6.661 → 6.757; `##diplomacy` işaretli satır 1.197 → 1.209. Bu, sürüm/regresyon farkı ve parser/lexer dayanıklılığı için değerlidir.
- **Eski kit akışı ve `uw_kitrun` referansı:** `build_module.bat` 29 adımlık `process_*.py` listesi, `uw_kitrun`'ın `build_module.bat`'tan adım çıkarma mantığına (`crates/uw_kitrun/src/lib.rs:292-293`) ikinci örnek ve 1.165 dönemi adım adları/eksik-fazla modüller için karşılaştırmadır. `Module_data 1.165` Data üretimi (flora/skybox/ground) `-compile-data`/`Data/` çıktı düzeni için referanstır.
- **Kodlama ve eski sözdizimi testi:** cp1254/cp1252 dosyalar, Python 2.7 modül sözdizimi, `header_operations.py` 1.736 satır (Diplado'daki W.R.E.C.K. kopyasında 1.895; fark hem sürüm hem W.R.E.C.K. eklentilerinden olabilir), 30 modül — `uw corpus`/parser'ın eski kit sürümüyle uyum sınaması.
- **Özellik fikri kataloğu:** OSP scriptlerinin davranışları (sparring, bodyguard/escort, manhunter'a köle satma, taunt, F9-F11 formasyonları, NPC import/export) UW'nin amiral gemisi/yol haritası için oyun-içi davranış referansı olabilir; kod veya metin kopyalanmaz, yalnız fikir düzeyinde değerlendirilir.
- **Golden karşılaştırma için sınır:** Derlenmiş `.txt` çıktısı olmadığı için `uw_decomp` golden korpusu olarak tek başına kullanılamaz; bu ihtiyaç için Diplado (`diegoami/Diplado`) tercih edilmelidir. Bu repo kaynak-tarafı ve sürüm farkı korpusudur.

## Maliyet (gün)

- **`uw corpus` + Diplado ile sürüm farkı betiği: 0,5 gün** — iki kaynak ağacını metinsel tarayıp modül/operasyon farklarını lokal özet rapora dökmek (Diplado işiyle ortak).
- **`build_module.bat` adım listesi ve `Module_data 1.165` incelemesi: 0,5 gün** — `uw_kitrun`/Data çıktı düzeniyle karşılaştırma; kod alınmaz.
- **1.165 çıktısı üretmeye çalışmak: önerilmez (1-2 gün, düşük değer)** — Python 2.7 + eski kit gerekir, çıktı yine lisanssız mod kodu olur; Diplado'nun hazır çıktıları varken golden için gereksizdir.

## Riskler ve tuzaklar

- **Lisans yok / "public domain" iddiası yetersiz:** README'nin ifadesi bileşen bazında doğrulanamaz; OSP kredileri telif sahiplerini gösterir. Kaynak, kit kopyası veya Data dosyaları UW deposuna kopyalanmamalı, fixture yapılmamalıdır.
- **TaleWorlds kit kopyası:** `Module_system 1.165/` resmî kit dosyalarını içerir; bunlar için açık lisans yoktur; UW deposuna asla alınmaz (`notlar/04-corpus.md:39`).
- **Kodlama:** cp1254/cp1252; `uw corpus`/parser okurken encoding fallback şart, aksi hâlde yanlış karakter veya decode hatası.
- **Sabit yol ve eski araçlar:** `module_info.py:9` `C:/Program Files (x86)/Steam/.../DiploCommander/` yolunu gösterir; `build_module.bat` `python` (PATH'te Python 2.7 olmalı) çağırır, `pause` ile bekler; Windows dışı için `build_module.sh` var ama `echo` sonrası çıkış kodu/tırnak farkları olabilir. Derlemek için kitin Python 2.7'si gerekir; bu incelemede çalıştırılmadı.
- **Derlenmiş çıktı yok / branch karışıklığı:** Golden çıktı değeri yoktur; `fix_exile` 2017'den, `custom_commander` 2019-09'dan kalma farklı README/kod içerir; bu rapor `master` SHA'sına sabitlenmiştir. Release yoktur.
- **Eksik/atlama riski:** `ID_*.py` dosyaları önceki üretimden kalma olabilir (ör. `ID_scripts.py` 669 satır; asıl script sayısı `module_scripts.py` taramasıyla doğrulanmalı); ID sayılarını kaynak gerçeği sanmamak gerekir.

## Öneri

**Al/uyarla değil; yalnız yerel read-only korpus (P0, Diplado ile birlikte).** İlk somut adım: `uw corpus "Module_system 1.165"` ile `uw corpus .../diplado/source` çıktılarını yan yana koyup sürüm farkı özetini çıkar; `build_module.bat` 29 adımlık listeyi `uw_kitrun`'ın çıkarımıyla karşılaştırıp gerekiyorsa `docs/CHECKUP.md`'ye not düş. Depoya hiçbir dosya kopyalanmaz; `Module_data 1.165` yalnız format/yerleşim referansı olarak okunur.
