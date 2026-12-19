# Yerel korpus profili — Diplomacy Plus 4.3 ve Gekokujo Vanilla Enhanced (K06)

> Görev: **K06 [A] P1 — Diplomacy Plus ve Gekokujo yerel korpus profili** (19 Aralık 2026). Yalnız bu belge yazıldı; kod, `Module_system 1.171/`, `kit-meta/`, `docs/HARITA.md` ve `examples/merchant/main.uw` değiştirilmedi; commit/push yok, oyun denemesi yok. Mod kaynağı, derlenmiş `.txt` veya türetilmiş fixture repoya girmedi: klonlar `_yerel/` altında, yeni `uw corpus` çıktıları `warband-opensource-mods/_yerel/` altında (ikisi de gitignored: `.gitignore:41,45`).
> Kanıt: **[ÖLÇÜM]** bu görevde salt-okur komut/çıktı (`git log`, Python/PowerShell sayaçları, `target/debug/uw.exe` = uw 0.3.1 `uw corpus` log/JSON); **[K02]** K02'nin `warband-opensource-mods/_yerel/roundtrip-out/gekokujo/{run.log,summary.txt,failures.txt}` çıktıları (K06'da yeniden koşulmadı) ve `docs/bilgi/KORPUS_SONUC.md`; **[RAPOR]** `docs/acikkaynakarastirma/repolar/<slug>.md` veya K01; **[KOD]** `crates/uw_cli/src/<dosya>:satır`.
> Lisans kuralı: UW PolyForm-Noncommercial-1.0.0; lisanssız/belirsiz veya kapsamı güvenilmez modun kodu, çıktısı, varlığı, test fixture'ı repoya ve dağıtıma girmez. Bu belgede mod kaynağından tek satır kod veya metin alıntısı yoktur; yalnız dosya adı, sayaç, işlem/tetik adı ve kısa sınıflandırma vardır.

## 1. Kısa hüküm

- **İki klon da yerelde hazırdı, indirme yapılmadı.** Diplomacy Plus 4.3 = `_yerel/acikkaynakarastirma/repolar/diplomacy-plus-for-warband/` (`8b7118a`); Gekokujo Vanilla Enhanced (GVE) = `_yerel/acikkaynakarastirma/repolar/gekokujo-vanilla-enhanced/` (`84d8cc1`). İkisi de **yalnız yerel read-only** kaldı; `warband-opensource-mods/mods/`, `manifest.json`, `kit-meta/` ve `THIRD_PARTY_NOTICES.md` değiştirilmedi [ÖLÇÜM].
- **Lisans:** Diplomacy Plus'ta `LICENSE`/`COPYING`/`NOTICE` yoktur; README'deki "public domain" ifadesi repo lisansı değildir → **lisanssız/belirsiz**. GVE kökünde MIT lisansı vardır (© 2020 Roman Yeremenko) ama içerik Gekokujo 3.0 + Diplomacy + Freelancer + ModMerger + TaleWorlds kit türevi olduğundan **kapsam güvenilmez**. İkisi için de kod/alıntı/çıktı/fixture depoya alınmaz [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:9,24-28`, `gekokujo-vanilla-enhanced.md:9,26-30`].
- **Kaynak var:** İkisi de tam Python 2.7 Module System kaynağıdır. Diplomacy Plus `Module_system 1.165/`: **117 `.py` / 200.185 satır / 10.157.335 bayt**; GVE `Modules/Gekokujo_vanilla_enhanced/Code/Module_system/`: **136 `.py` / 222.383 satır / 11.613.462 bayt**. GVE'de ayrıca kök klasörde 34 derlenmiş `.txt` (27 şema tablosu) vardır; Diplomacy Plus'ta derlenmiş oyun tablosu çıktısı yoktur [ÖLÇÜM].
- **Taze `uw corpus` (exit 0; 2,33 s / 2,51 s):** Diplomacy Plus **30 dosya / 182.792 satır / 100.039 işlem kullanımı / 740 farklı op / 31 `ti_*`**; GVE **50 dosya / 202.696 satır / 108.228 kullanım / 744 op / 32 `ti_*`**. Çıktılar K02'deki profille bayt-eşittir [ÖLÇÜM]. Kullanılan bütün op ve tetikler mevcut 17 modun birleşimindeki 937 op ve 45 `ti_*` içindedir; iki mod 739 op paylaşır; WSE izi yoktur.
- **`uw roundtrip --txt`:** Yalnız GVE için anlamlıdır (derlenmiş `.txt` var); K02 koşusu yeniden kullanıldı: **7 tablo / 7.112 blok %100 structured ve %100 round-trip, 0 raw, 0 failed; 15.462 kayıt / 15.462 exact, 0 failed, 27/27 şema; 0 atlama** [K02]. Diplomacy Plus'ın derlenmiş çıktısı olmadığından `roundtrip --txt` koşulamaz; yalnız kullanım profili vardır.
- **K02/K03 karşılaştırması:** K02'nin 6 kök nedeni (P1–P6) 06/08/09 modlarına aittir; bu iki modda atlama yoktur. GVE'nin `.txt` başlıkları güncel biçimlerdir (`dialogsfile version 2`, `itemsfile version 3`, `troopsfile version 2`, `soundsfile version 3`). K03'ün "dil eksiği 0" hükmü GVE için tutarlıdır; Diplomacy Plus derleyici düzeyinde ölçülmemiştir. K06'dan yeni dil eksiği veya ROADMAP adayı çıkmadı.

## 2. Kaynak, lisans ve yerleşim

| Mod | Yerel klon (gitignored) | HEAD / tarih | Kök lisans kanıtı | Klon toplamı | Hüküm |
|---|---|---|---|---|---|
| Diplomacy Plus 4.3 (`diegoami/diplomacy-plus-for-warband`) | `_yerel/acikkaynakarastirma/repolar/diplomacy-plus-for-warband/` | `8b7118a10444f11a8808b77f3ddf5097fd1fa656`, `master`, 2019-09-28 | Kökte 7 girdi; `LICENSE`/`COPYING`/`NOTICE` yok. README 22 satır, yalnız "public domain" ifadesi var; MIT geçmez | 134 dosya / 10.234.528 bayt (~9,76 MiB); 120 `.py`, 8 `.txt` | **Lisanssız/belirsiz** — read-only; depoya alınmaz [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:9,26-28`] |
| Gekokujo Vanilla Enhanced (`roalyr/gekokujo_vanilla_enhanced`) | `_yerel/acikkaynakarastirma/repolar/gekokujo-vanilla-enhanced/` | `84d8cc1033be98357ac139fafbc1c10851274019`, `master`, 2021-09-27 | Kök `LICENSE` 21 satır / 1.093 bayt: "MIT License, Copyright (c) 2020 Roman Yeremenko" (`SHA256` ilk 16: `f35c9cea172e4938`) | 297 dosya / 124.906.168 bayt (~119,12 MiB); 139 `.py`, 51 `.txt`, 36 `.dds`, 21 `.brf`, 13 `.xcf`, 10 `.sco`, 9 `.blend`, 8 `.jpg` vb. | **Kök MIT ama türev kapsamı güvenilmez** (Gekokujo 3.0 + Diplomacy + Freelancer + ModMerger + TaleWorlds kit) — read-only; kod/varlık alınmaz [ÖLÇÜM; RAPOR `gekokujo-vanilla-enhanced.md:9,26-30`] |

- **İndirme ve kopyalama yok:** İki klon da K01/K02'den beri yerelde mevcuttu; `git log -1`, `remote -v`, `branch --show-current` ile kimlik ve dal doğrulandı. Klonların `Module_system` dizinleri K02'de `warband-opensource-mods/_yerel/local-ro/<ad>/mods/` altına NTFS junction olarak bağlanmış (`cmd /c dir /AL` ile doğrulandı); K06 yalnız bu bağlantılar üzerinden okudu, kaynağı kopyalamadı [ÖLÇÜM].
- **Repoya sıfır satır:** `git check-ignore -v` hem `_yerel/...` hem `warband-opensource-mods/_yerel/...` yollarını gitignored doğruladı. `build_module.bat`, `process_*.py` ve `module_info.py` çalıştırılmadı; `module_info.py` sabit `export_dir` ataması taşır (değeri burada yazılmadı) [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:19`, `gekokujo-vanilla-enhanced.md:20`].

## 3. Kaynak ağacı: dosya, boyut ve satır sayıları

### 3.1 Module System dizinleri

Satır = dosyadaki satır sonu sayısı (son satır sonla bitmiyorsa +1; tüm `.py` dosyaları, boş satırlar dahil). Bayt = dosya boyutudur [ÖLÇÜM].

| Kategori (ad öneki) | Diplomacy Plus: dosya | Diplomacy Plus: satır | Diplomacy Plus: bayt | GVE: dosya | GVE: satır | GVE: bayt |
|---|---:|---:|---:|---:|---:|---:|
| `module_*` | 30 | 182.792 | 9.462.088 | 30 | 197.722 | 10.624.717 |
| `header_*` | 29 | 4.741 | 248.208 | 29 | 4.745 | 248.560 |
| `ID_*` | 25 | 10.200 | 361.334 | 24 | 12.565 | 449.649 |
| `process_*` | 33 | 2.452 | 85.705 | 33 | 2.377 | 83.425 |
| `freelancer_*` | 0 | 0 | 0 | 11 | 2.964 | 130.091 |
| `modmerger*` | 0 | 0 | 0 | 4 | 986 | 36.157 |
| `util_*` | 0 | 0 | 0 | 5 | 1.024 | 40.863 |
| **Toplam `.py`** | **117** | **200.185** | **10.157.335** | **136** | **222.383** | **11.613.462** |
| `.py` dışı (dizin içi) | 4 dosya (`Readme.txt`, `variables.txt`, `build_module.bat`, `build_module.sh`) / 38.730 bayt | — | — | 5 dosya (`Readme.txt`, `variables.txt`, `modmerger_readme.txt`, `build_module.bat`, `install_modmerger.bat`) / 47.144 bayt | — | — |

- **`uw corpus` kapsamı ile fark:** `collect_py`, adı `header_`, `process_`, `id_`, `compile` önekleriyle başlayan dosyaları saymaz; `.py` dosyalarını özyinelemeli toplar [KOD: `crates/uw_cli/src/corpus.rs:206-222`]. Buna göre Diplomacy Plus'ta **30 dosya** sayılır (117 − 87 atlanan: 29 header + 33 process + 25 ID), GVE'de **50 dosya** sayılır (136 − 86 atlanan: 29 header + 33 process + 24 ID; 50 = 30 `module_*` + 11 `freelancer_*` + 4 `modmerger*` + 5 `util_*`). `module_info.py` `module_*` sayımındadır (Diplomacy Plus 9, GVE 6 satır) ve op içermez [ÖLÇÜM].
- **Derleme betiği:** Her iki modda da 33 `process_*.py` dosyası vardır; `build_module.bat` 29 benzersiz `process_*.py` adına atıf yapar (29 adım). Hiçbir betik çalıştırılmadı [ÖLÇÜM].
- **Yardımcı veri:** Diplomacy Plus `Module_data 1.165/` = 9 dosya / 36.435 bayt (3 `.py`: `Flora_kinds.py`, `Ground_specs.py`, `Skyboxes.py` + 5 `.txt` + `ground_spec_codes.h`); GVE `Code/Module_data/` = 3 `.py` / 341 satır / 27.648 bayt (`Flora_kinds.py` 199, `Ground_specs.py` 63, `Skyboxes.py` 79 satır) + üretilmiş veri dosyaları [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:20`, `gekokujo-vanilla-enhanced.md:20`].
- **Derlenmiş çıktı durumu:** Diplomacy Plus'ta oyun tablosu çıktısı yoktur; `Module_system 1.165/` içindeki tek `.txt` dosyaları `Readme.txt` ve `variables.txt`'tir (diğer `.txt`'ler `Module_data 1.165` üretimleridir). GVE'nin `Modules/Gekokujo_vanilla_enhanced/` kök klasöründe **34 `.txt`** vardır ve `uw roundtrip --txt` bunları ölçer; tüm ağaçta 51 `.txt` bulunur (kök 34 + `Code/Files` 8 kopya + `Code/Module_data` 3 + `Code/Module_system` 3 + `Data` 3; toplam 51) [ÖLÇÜM]. `Code/Files/` içindeki 8 kopyanın 5'i kökle bayt-eşit, 3'ü farklıdır (`item_kinds1.txt`, `scripts.txt`, `variable_uses.txt`); ölçüm kök klasörü kullanır [ÖLÇÜM].
- **Not — K01 satır sayısı farkı:** K01 raporunda GVE `Module_system` için 206.942 satır yazılmıştır [RAPOR `gekokujo-vanilla-enhanced.md:11`]. Bu belgede tüm 136 `.py` için satır sonu sayımı 222.383, `uw corpus` kapsamındaki 50 dosya için 202.696'dır; K02'nin 50 dosyalık profil sayısıyla (202.696) birebir uyuşur. K01'deki sayı farklı bir sayım yönteminden kaynaklanır ve burada düzeltilmiş sayılar kullanılır [ÖLÇÜM].

### 3.2 En büyük kaynak dosyalar (ilk 5, satır)

| Mod | Dosya | Satır | Bayt |
|---|---|---:|---:|
| Diplomacy Plus | `module_scripts.py` | 63.715 | 2.970.762 |
| Diplomacy Plus | `module_dialogs.py` | 41.139 | 1.994.961 |
| Diplomacy Plus | `module_game_menus.py` | 18.279 | 792.123 |
| Diplomacy Plus | `module_mission_templates.py` | 15.524 | 778.167 |
| Diplomacy Plus | `module_presentations.py` | 14.559 | 713.332 |
| GVE | `module_scripts.py` | 68.901 | 3.225.659 |
| GVE | `module_dialogs.py` | 41.759 | 2.028.096 |
| GVE | `module_game_menus.py` | 19.663 | 852.670 |
| GVE | `module_presentations.py` | 17.568 | 865.436 |
| GVE | `module_mission_templates.py` | 17.475 | 868.746 |

## 4. `uw corpus` profili

### 4.1 Yöntem

- Taze koşular (uw 0.3.1, `target/debug/uw.exe`; `--atlas` verilmedi, varsayılan atlas bulundu):
  - `target\debug\uw.exe corpus warband-opensource-mods\_yerel\local-ro\diplomacy-plus\mods --out warband-opensource-mods\_yerel\local-ro\diplomacy-plus\out-k06` → exit 0, **2,33 s**.
  - `target\debug\uw.exe corpus warband-opensource-mods\_yerel\local-ro\gekokujo\mods --out warband-opensource-mods\_yerel\local-ro\gekokujo\out-k06` → exit 0, **2,51 s**.
- Çıktılar `out-k06/{summary,ops,ti}.json`, loglar `local-ro/<ad>/run-k06.log` altındadır (gitignored). Üç JSON dosyası da K02'nin `local-ro/<ad>/out/` çıktısıyla **bayt-eşittir** [ÖLÇÜM].
- `uw corpus` metinsel tarar: yorumları atar, `(ad,` / `(neg|ad,` kalıplarını sayar; yalnız atlasta bilinen op/`ti_*` adlarını tanır; Python çalıştırmaz, çıktı yalnız istatistiktir [KOD: `crates/uw_cli/src/corpus.rs:1-11,80-198,252-276`]. Klasörde tek mod olduğundan "modların en az yarısı" ölçütü 1/1'dir; `ops.json`/`ti.json` içindeki `mods` alanı bu koşuda yaygınlık değil, kullanım sayısıdır [KOD: `corpus.rs:186-196`].
- Sınır: `String::from_utf8_lossy` kaynağı okur (cp1254/cp1252 baytları değişir), yalnız literal tuple kalıpları sayılır; Python düzeyinde üretilen/dinamik eklenen op'lar ve atlas dışı adlar profilde görünmez. Profil derleme doğruluğu değil, kullanım istatistiğidir [KOD: `corpus.rs:3-11,121-154`].

### 4.2 Profil özeti

| Ölçü | Diplomacy Plus 4.3 | Gekokujo Vanilla Enhanced |
|---|---:|---:|
| Taranan `.py` | 30 | 50 |
| Satır (taranan dosyalar) | 182.792 | 202.696 |
| İşlem kullanımı | 100.039 | 108.228 |
| En az 1 kez kullanılan farklı op | 740 / 1.060 | 744 / 1.060 |
| Hiç kullanılmayan kit op | 320 | 316 |
| Kullanılan farklı `ti_*` türü (46 içinden) | 31 | 32 |
| Motor kancası (hook) betiği tanımlı | 49 | 49 |
| Tanımlı betik | 652 | 685 |
| Native'de olmayan betik | 97 | 130 |
| Tanımlı sunum (presentation) | 52 | 56 |
| Native'de olmayan sunum | 8 | 12 |
| `uw corpus` süresi / exit | 2,33 s / 0 | 2,51 s / 0 |

- Kullanım yoğunluğu: 1.000+ kez kullanılan op sayısı 18 / 18; 100+ kez 94 / 104; 10+ kez 357 / 375. İlk 10 op, toplam kullanımın Diplomacy Plus'ta **55.759 / 100.039 (%55,7)**, GVE'de **59.619 / 108.228 (%55,1)** kadarıdır [ÖLÇÜM].
- Diplomacy Plus'ta 49 hook betiği, GVE'de de 49 hook betiği tanımlıdır; `summary.json` listeleri aynı 49 `game_*` adını içerir [ÖLÇÜM].

### 4.3 Kullanılan işlemler ve tetikler

**En sık 10 işlem (kullanım sayısı):**

| Op | Diplomacy Plus | GVE |
|---|---:|---:|
| `assign` | 12.346 | 13.149 |
| `eq` | 8.612 | 9.791 |
| `try_end` | 8.034 | 8.659 |
| `try_begin` | 6.280 | 6.824 |
| `else_try` | 5.877 | 6.589 |
| `call_script` | 5.338 | 4.916 |
| `str_store_string` | 2.703 | 2.869 |
| `val_add` | 2.588 | 2.764 |
| `ge` | 2.197 | 2.283 |
| `troop_slot_eq` | 1.784 | 1.775 |

**En sık 10 tetik türü (kullanım sayısı; mod başına kendi sırası):**

| Sıra | Diplomacy Plus | GVE |
|---:|---|---|
| 1 | `ti_once` (92) | `ti_once` (101) |
| 2 | `ti_on_presentation_load` (52) | `ti_on_presentation_load` (56) |
| 3 | `ti_tab_pressed` (40) | `ti_tab_pressed` (39) |
| 4 | `ti_before_mission_start` (38) | `ti_before_mission_start` (38) |
| 5 | `ti_on_presentation_run` (36) | `ti_on_presentation_run` (38) |
| 6 | `ti_on_presentation_event_state_change` (34) | `ti_on_presentation_event_state_change` (37) |
| 7 | `ti_on_init_item` (30) | `ti_on_agent_spawn` (25) |
| 8 | `ti_question_answered` (23) | `ti_question_answered` (22) |
| 9 | `ti_on_agent_spawn` (22) | `ti_on_scene_prop_init` (21) |
| 10 | `ti_on_scene_prop_init` (21) | `ti_on_init_scene_prop` (20) |

- **Kümeler:** İki modun kullandığı 740 ve 744 op'un **739'u ortaktır**. Diplomacy Plus'a özgü 1 op `add_point_light`; GVE'ye özgü 5 op `agent_equip_item`, `agent_get_item_slot`, `options_get_campaign_ai`, `particle_system_burst_no_sync`, `position_copy_origin`'dur. İki modun da kullandığı bütün op'lar base17'nin 937 op'luk birleşiminin içindedir; base17'de hiç görülmeyen yeni bir kit op'u yoktur. Tetik kümeleri: Diplomacy Plus 31, GVE 32 (fark yalnız `ti_on_missile_hit`); ikisi de base17'nin kullandığı 45 `ti_*` içindedir ve `ti_on_switch_to_map`'ı kullanmaz [ÖLÇÜM].
- **Desteklenen op/tetik açısından eksik:** Bu iki modun `uw corpus` profili kit 1.171 atlasındaki adları kullanır; kullanılmayan kit op'ları (320 / 316) modun eksiği değil, 17 modluk korpusta da görülmeyen işlemlerdir. `uw corpus` atlas dışı bilinmeyen bir adı sayamaz; Diplomacy Plus için bilinmeyen op varlığı derleme/roundtrip ölçülmeden kesinleştirilemez [KOD: `corpus.rs:82-94,131-137`].

## 5. `uw roundtrip` ölçümü

### 5.1 Kapsam ve yöntem

- Varsayılan `uw roundtrip` mod kaynağı almaz (Native bloğu ölçer); mod kaynağı için tek yol `uw roundtrip --txt <derlenmiş .txt klasörü>` komutudur [KOD: `crates/uw_cli/src/roundtrip.rs:660-754`; K01 §2.3].
- **Diplomacy Plus:** Derlenmiş oyun tablosu `.txt` klasörü yoktur (kaynak ağacında yalnız `Readme.txt`, `variables.txt`, `Module_data` çıktıları var). Bu yüzden `uw roundtrip --txt` **koşulamadı**; kaynak mod betikleri de çalıştırılmadı. Diplomacy Plus için yalnız §4'teki kullanım profili vardır; derleyici/roundtrip düzeyinde kapsam iddiası yoktur [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:17,22`].
- **GVE:** Kök klasör `Modules/Gekokujo_vanilla_enhanced/` 34 `.txt` içerir (27 şema tablosu dahil). K02'de `target/debug/uw.exe roundtrip --txt _yerel/acikkaynakarastirma/repolar/gekokujo-vanilla-enhanced/Modules/Gekokujo_vanilla_enhanced --out warband-opensource-mods/_yerel/roundtrip-out/gekokujo --failures 200` koşulmuştur (1.846,29 s, exit 0) [K02]. K06'da bu ağır koşu yeniden çalıştırılmadı (yerel PC ısı kuralı; mevcut çıktı tam ve kapalı); `run.log` 77 satır, `summary.txt` ve boş `failures.txt` salt okundu [K02; ÖLÇÜM].

### 5.2 GVE blok ve kayıt sonuçları (K02 çıktısı)

| Tablo | Blok | Structured | Raw | Failed | Round-trip |
|---|---:|---:|---:|---:|---:|
| dialogs | 2.959 | 2.959 (%100,0) | 0 | 0 | %100,0 |
| menus | 1.804 | 1.804 (%100,0) | 0 | 0 | %100,0 |
| mission_templates | 1.312 | 1.312 (%100,0) | 0 | 0 | %100,0 |
| presentations | 139 | 139 (%100,0) | 0 | 0 | %100,0 |
| scripts | 700 | 700 (%100,0) | 0 | 0 | %100,0 |
| simple_triggers | 126 | 126 (%100,0) | 0 | 0 | %100,0 |
| triggers | 72 | 72 (%100,0) | 0 | 0 | %100,0 |
| **TOTAL** | **7.112** | **7.112 (%100,0)** | **0** | **0** | **%100,0** |

- **Blok ayrıntısı:** 102.625 satır; "Native-shaped" kalan 390 satır (%0,4): 360 other (%92,3), 22 `this_or_next|` zinciri if başlığı dışında (%5,6), 5 `neg|` blok ortası koruma koşulu (%1,3), 2 compute-then-test (%0,5), 1 döngü gövdesinde `else_try` (%0,3). Core-compiled denemesi 1.790 blok; kalanı legacy fallback ile yine %100 structured/round-trip [K02; ÖLÇÜM: `summary.txt`, `run.log`].
- **Kayıtlar:** `TOTAL 15462 records, exact 15462, failed 0`; 27/27 şema dosyası ölçüldü, `records skipped` yoktur, `skipped` yoktur, `failures.txt` boştur [K02; ÖLÇÜM: `run.log`, `ls records/` 27 dosya].
- **Biçim başlıkları (kök `.txt`):** `scriptsfile version 1`, `dialogsfile version 2`, `menusfile version 1`, `missionsfile version 1`, `presentationsfile version 1`, `triggersfile version 1`, `simple_triggers_file version 1`, `itemsfile version 3`, `troopsfile version 2`, `soundsfile version 3` [ÖLÇÜM]. K02'nin P1–P4 eski-biçim sorunları (`soundsfile version 2`, `itemsfile version 2`, `dialogsfile version 1`, `troopsfile version 1` 9 token) bu modda yoktur.
- **Çıktı klasörü notu:** `Code/Files/` altındaki 8 `.txt` kopyasının 3'ü kökten farklıdır (`item_kinds1.txt`, `scripts.txt`, `variable_uses.txt`); ölçüm kök klasörü esas alır. Gelecekteki karşılaştırmalarda hangi klasörün/hash'in ölçüldüğü sabitlenmelidir [ÖLÇÜM].

## 6. Dikkat çeken dil kalıpları

Aşağıdaki sayılar `Module_system` içindeki tüm `.py` dosyalarında **ham metin** aramasıdır (yorumlar ve metin içindekiler dahil; derleme değildir) [ÖLÇÜM].

| Kalıp | Diplomacy Plus: olay / dosya | GVE: olay / dosya | Yorum |
|---|---:|---:|---|
| `cp1254` kodlama bildirimi | 3 / 3 | 4 / 4 | İlk 2 satırdaki coding bildirimi; Türkçe cp1254 mirası |
| `cp1252` kodlama bildirimi | 1 / 1 | 1 / 1 | Tek dosya cp1252 |
| `xrange(` | 105 / 31 | 105 / 31 | Python 2.7 aralık kalıbı |
| `print "` | 114 / 34 | 159 / 41 | Python 2 print deyimi |
| `.iteritems(` | 0 / 0 | 2 / 1 | Python 2 sözlük kalıbı |
| `from module_` | 106 / 45 | 119 / 55 | Modüller arası içe aktarma yoğunluğu |
| `try_for_range` metni | 1.744 / 10 | 1.878 / 16 | Döngü işlemi; ham geçiş sayısı |
| `dplmc_` izi | 4.530 / 24 | 4.545 / 24 | Diplomacy ailesi sabit/script/slot öneki |
| `freelancer_` izi | 0 / 0 | 216 / 17 | 11 ayrı `freelancer_*.py` dosyası + diğer modüllerde izler |
| `modmerge(` | 0 / 0 | 48 / 40 | ModMerger dinamik birleştirme çağrısı |
| `modmerger_start` | 0 / 0 | 41 / 31 | ModMerger bileşen başlangıç işareti |
| `wse_` | 0 / 0 | 0 / 0 | WSE/WSE2 opcode izi yok; stok kit op tabanı |

- **İki mod da 1.165 dönemi natif Module System akışıdır:** W.R.E.C.K/`compile.py` yok; 33 `process_*.py` dosyası ve 29 adımlı `build_module.bat` var. `header_operations.py` 1.736 (Diplomacy Plus) / 1.738 (GVE) satır; `header_triggers.py` ikisinde de 326 satır. K01'de yerel kit 1.171'in `header_operations.py` 1.661 satırı olarak raporlanmıştır [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:17,19`, `gekokujo-vanilla-enhanced.md:21`, K01 §4].
- **Diplomacy hattı:** Her iki modda da `dplmc_` izi 24 dosyada ~4.530 kez geçer; Diplomacy Plus 4.3 tabanının bu adlandırmayı koruduğunu gösterir. GVE ayrıca Freelancer (11 dosya, 2.964 satır) ve ModMerger (4 `modmerger*` + 5 `util_*` dosyası; 48 çağrı, 31 işaret) taşır [ÖLÇÜM].
- **ModMerger riski:** GVE'nin 40 dosyasında `modmerge(` çağrısı ve 31 dosyasında `modmerger_start` işareti vardır; bu, modül listelerinin çalışma zamanında birleştirildiği dinamik bir kalıptır. Düz metin taraması bunu "op kullanımı" olarak ayrıca göstermez; statik bir `.uw` kaynak dönüştürücüsü bu birleştirmeyi açıkça modellemek zorundadır [ÖLÇÜM; RAPOR `gekokujo-vanilla-enhanced.md:36,40`].
- **Kodlama ve araç sınırı:** cp1254/cp1252 dosyalar `uw corpus` içinde `from_utf8_lossy` ile okunur; op/`ti_*` adları ASCII olduğundan profil sayıları etkilenmez, ancak metin/çeviri içeriği kaybolur. Gelecekteki bir kaynak okuyucu/Studio içe aktarıcısı için kodlama geri dönüşü (cp1254/cp1252) gerekir [KOD: `corpus.rs:121-123`; RAPOR `gekokujo-vanilla-enhanced.md:39`].
- **Ölçek:** Tek dosya 3,23 MB / 68.901 satır (`module_scripts.py`); iki modun bütün `.py` toplamı 422.568 satırdır. GVE'nin derlenmiş çıktı roundtrip'i K02'de 1.846,29 s sürmüştür; bu tür ağır kapılar buluta aittir [ÖLÇÜM; K02].

## 7. K02/K03 ve mevcut korpusla karşılaştırma

| Mod (kaynak) | Profillenen `.py` | Satır | İşlem kullanımı | Farklı op | `ti_*` | Betik (Native dışı) | Sunum (Native dışı) |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Diplomacy Plus 4.3** (yerel read-only, 1.165) | 30 | 182.792 | 100.039 | 740 | 31 | 652 (97) | 52 (8) |
| **Gekokujo VE** (yerel read-only) | 50 | 202.696 | 108.228 | 744 | 32 | 685 (130) | 56 (12) |
| Diplado (`11-diplado`, 1.174 W.R.E.C.K, lisanssız) | 38 | 210.317 | 115.001 | 803 | 35 | 765 (169) | 63 (14) |
| BeggarsDiplomacy (`12-beggars-diplomacy`, lisanssız/şüpheli) | 38 | 215.260 | 118.757 | 803 | 35 | 781 (189) | 64 (15) |
| catplomacy (`13-catplomacy`, lisanssız) | 45 | 217.912 | 119.706 | 812 | 35 | 807 (211) | 64 (15) |
| ACAN (`18-aut-caesar-aut-nihil`, MIT) | 62 | 417.255 | 227.736 | 742 | 32 | 1.074 (631) | 104 (85) |

- Tablodaki Diplomacy Plus/GVE satırları K06 `out-k06` JSON'ları, diğer satırlar `kit-meta/corpus/summary.json` ve `warband-opensource-mods/_yerel/corpus-run/out/corpus18/summary.json` değerleridir [ÖLÇÜM; K02 §2.2]. Base17 aralığı: 11–189 `.py`, 30.654–350.920 satır, 16.924–202.104 kullanım, 374–812 op, 24–37 `ti_*`, Native dışı 1–523 betik ve 0–50 sunum [RAPOR K01 §3].
- **Diplomacy Plus ↔ Diplado (1.165 → 1.174):** Diplomacy Plus her metrikte Diplado'dan küçüktür (30↔38 dosya, 182.792↔210.317 satır, 100.039↔115.001 kullanım, 652↔765 betik, 52↔63 sunum), ancak op/`ti_*` zenginliği yakındır (740↔803, 31↔35). Diplomacy Plus'un 740 op'unun **739'u** Diplado ve BeggarsDiplomacy ile ortaktır; 31 `ti_*` türünün tamamı her ikisinde de vardır. Bu, aynı Diplomasi ailesinin iki sürüm noktası olduğunu destekler [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:32`].
- **GVE ↔ Diplomasi ailesi/ACAN:** GVE'nin 744 op'unun **742'si** Diplado ile ortaktır; 32 `ti_*` türünden 31'i Diplomacy Plus/Diplado/Beggars'ta vardır, tek fark `ti_on_missile_hit`'tir. ACAN'a göre daha az satır/kullanım/betik/sunum üretir (202.696↔417.255 satır; 685↔1.074 betik) ama daha çok farklı op kullanır (744↔742) ve aynı sayıda `ti_*` türüne sahiptir (32). ACAN'ın kullandığı 33 "yeni" op ve `ti_on_switch_to_map` bu iki modda yoktur; GVE'deki 5 op farkı da base17 birleşiminin içindedir [ÖLÇÜM; K02 §2.2; K03 §4].
- **K02 başarısız kalıpları:** P1–P6 (06 TLD `soundsfile v2`/`dialogsfile v1`/`troopsfile v1`, 06 `itemsfile v2`, 08 69 haneli tamsayı, 09 menü sayısal seçenek metni) yalnız 06, 08 ve 09 modlarındadır [K02 §3.3; K03 §2]. GVE koşusunda `skipped`/`records skipped` yoktur ve `failures.txt` boştur; P1–P6'nın hiçbiri bu modda görülmez. Diplomacy Plus derlenmiş çıktı üretmediği için bu sınıflandırmaya derleyici verisiyle girmez; K02/K03'te yalnız read-only profil satırı vardı [K02 §2.3; K03 §6].
- **K03 hükmü:** K02'de 61.954 blokta dil eksiği çıkmamış, 6 kök neden araç/biçim ayrıştırıcı sınırına sınıflanmıştı [K03 §1]. K06 bu iki modda yeni bir dil eksiği, bilinmeyen op veya ayrıştırıcı hatası göstermedi; GVE'nin temiz roundtrip'i bu hükmü destekler, Diplomacy Plus ise yalnız kullanım profiliyle sınırlıdır.

## 8. UW için çıkarımlar, riskler ve öneriler

- **Dil yüzeyi yeterli:** İki modda görülen bütün op/`ti_*` adları kit 1.171 atlasındadır; standart Module System işlem/tetikleri kullanılmıştır. GVE roundtrip'i 7.112 blok ve 15.462 kayıtta %100 başarılıdır. Bu iki moddan yeni bir dil yapısı veya mekanik kelimesi çıkmaz; Diplomacy/Freelancer/ModMerger davranışları modcunun saf UW kodu olarak yazacağı şeylerdir (Perspektif Anayasası) [ÖLÇÜM; K02; K03].
- **Kanıt sınırı (en önemli açık):** GVE roundtrip'i yalnız derlenmiş `.txt` çıktısının UW metnine çevrilip geri derlenmesini kanıtlar; 136 `.py` kaynağının UW ile yeniden derlenmesi veya ModMerger sonrası çıktının birebir üretilmesi ölçülmemiştir. Diplomacy Plus için bu tür bir kanıt hiç yoktur (derlenmiş çıktı yok). Bu nedenle "bu iki modun kaynağı saf UW ile birebir derlenir" sonucu çıkarılmamalıdır [ÖLÇÜM; K02 §3.1].
- **ModMerger / dinamik Python kalıpları:** GVE'de ModMerger'ın 40 dosyadaki dinamik birleştirmesi ve `modmerger*`/`util_*` yardımcıları, statik `.uw` kaynak dönüştürücüsünde açık bir bileşen-birleştirme modeli gerektirir. Bu, derleyiciye mekanik kelime eklemeyi değil, mod düzenleme/araç tarafında açık bir sözleşmeyi gerektirir [ÖLÇÜM; RAPOR `gekokujo-vanilla-enhanced.md:36,40`].
- **Kodlama riski:** Kaynaklar cp1254/cp1252'dir; `uw corpus` lossy UTF-8 okur. Gelecekte bir Python kaynak içe aktarıcısı/Studio dönüştürücüsü yazılırsa kodlama geri dönüşü (cp1254/cp1252) ve UTF-8'e dönüşüm testleri şarttır; aksi halde Türkçe/özel karakterli metinler bozulur [KOD: `corpus.rs:121-123`; RAPOR `gekokujo-vanilla-enhanced.md:39`].
- **Ölçek ve yerel donanım:** GVE `module_scripts.py` 68.901 satır / 3,23 MB; derlenmiş çıktı roundtrip'i K02'de 1.846,29 s sürmüştür. Tekrarlı ağır roundtrip/release koşuları yerelde çalıştırılmamalı, bulut CI'ya bırakılmalıdır; K06'da yalnız ~2,4 s'lik `uw corpus` taze koşuldu. K06'da GVE roundtrip'i K02 çıktısından okundu, yeniden koşulmadı [K02; AGENTS.md "Hibrit 3 Katmanlı Test Düzeni"].
- **Lisans hijyeni:** Diplomacy Plus lisanssız/belirsiz, GVE kök MIT'inin türev bileşenleri kapsamadığı belirsizdir. İki moddan da kod, derlenmiş `.txt`, test fixture'ı, varlık veya türetilmiş tablo repoya/dağıtıma konmaz; ileride yalnız davranış fikri ve ölçüm kullanılabilir. GVE'nin 124,9 MB'lık klonunun ~102,7 MB'ı (~%82) varlık/medya dosyalarıdır (XCF/DDS/BRF/JPG/Blend/SCO/BMP); bunlar da alınmaz [RAPOR `gekokujo-vanilla-enhanced.md:28-30,54`; ÖLÇÜM].
- **Yeniden kullanım:** K04 parite modu için Diplomacy Plus/GVE yalnız davranış referansıdır; K04 zaten saf UW yazılmış ve kod kopyası içermemiştir [K04 `bitti/K04.md`; K03 §6]. Gelecekte bu profilleri yinelemek isteyen ajan `uw corpus` komutunu `out-k06` düzeninde gitignored alana yöneltmeli, `kit-meta/corpus` üzerine yazmamalıdır.

## 9. Açık kalanlar / doğrulanamayanlar

- Diplomacy Plus için derlenmiş oyun tablosu çıktısı yok; `uw roundtrip --txt` ve derleyici düzeyi dil uyumu **ölçülmedi**. 1.165 kit/mod betiklerini çalıştırıp çıktı üretmek lisans, sabit `export_dir` ve yerel donanım gerekçeleriyle yapılmadı (K01 önerisi de bunu önermiyordu) [ÖLÇÜM; RAPOR `diplomacy-plus-for-warband.md:42`].
- GVE roundtrip sonuçları K02'nin tamamlanmış koşusundan okundu; K06'da yeniden koşulmadı. `run.log`/`summary.txt`/`failures.txt` ve 27 `records/*.uw` dosyasının varlığı doğrulandı; üretilen `.uw` metinlerinin içeriği satır satır incelenmedi, sayılar komut çıktısından aktarıldı [K02; ÖLÇÜM].
- K01 raporundaki GVE "206.942 satır" sayısı bu belgedeki satır sonu sayımı (222.383) ile aynı yöntemi kullanmıyor; burada yöntem açıkça yazıldı ve `uw corpus` kapsamındaki 50 dosya için 202.696 K02 ile doğrulandı. K01 raporu bu görevde değiştirilmedi [ÖLÇÜM].
- `uw corpus` atlas dışı bilinmeyen op/`ti_*` adlarını sayamaz; iki kaynakta `wse_` izi 0 olsa da Diplomacy Plus'ın bilinmeyen/özel ad içerip içermediği ancak statik ayrıştırma veya derlenmiş çıktıyla doğrulanabilir. GVE'nin derlenmiş çıktısında bilinmeyen op olsaydı roundtrip bunu gösterirdi; temiz çıkmıştır [KOD: `corpus.rs:82-94`; K02].
- `docs/HARITA.md` bu görevde düzenlenmedi (satır ekleme yöneticide); yeni belge HARITA'ya eklenmeden `cargo test --test docs_map -p uw_cli -q` koşulmadı — HARITA satırı eklendikten sonra bu testin koşulması gerekir. Sahibinin oyunda denemesi gereken bir şey yoktur (belge/ölçüm görevi; oyun veya derleyici davranışı değişmedi).
