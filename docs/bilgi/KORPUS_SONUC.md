# Korpus sonuçları (K02) — `uw corpus` ve `uw roundtrip` ölçümleri

> Görev: **K02 [Y] P1 — `uw roundtrip` ve `uw corpus`'u yeni korpusta koş** (19 Aralık 2026). Bütün sayılar `target/debug/uw.exe` (uw v0.3.1, mevcut ikili) çıktı ve JSON özetlerinden alındı; süreler duvar saati (`Stopwatch`).
> Sınırlar: `Module_system 1.171/` ve `kit-meta/` salt okunur kaldı; `kit-meta/corpus` üzerine yazılmadı (`uw corpus --out` gitignored alana verildi). Bütün çıktılar gitignored `warband-opensource-mods/_yerel/` altında; depoya mod kodu, derlenmiş çıktı ya da izlenen yeni dosya eklenmedi. `examples/merchant/main.uw` dokunulmadı. Commit/push yok.
> Yöntem/kanıt: `uw corpus --help`, `uw roundtrip --help`, `crates/uw_cli/src/corpus.rs:41-222`, `crates/uw_cli/src/roundtrip.rs:66-92,660-780`; belge değişikliği sonrası `cargo test --test docs_map -p uw_cli -q`.

## 1. Kaynak doğrulama ve yerleşim

- **ACAN — `buttersnew/aut_caesar_aut_nihil` (tek eklenen aday, MIT):**
  - `git ls-remote https://github.com/buttersnew/aut_caesar_aut_nihil.git refs/heads/main` → `3ed34f35c94c974f9d2a9102750dbb4866e38f6d`; yerel klon `_yerel/acikkaynakarastirma/repolar/aut-caesar-aut-nihil` clean, `HEAD` aynı SHA (`2026-07-25 14:38:04 +0200`), `origin` bu depo.
  - `LICENSE` tam MIT (Copyright (c) 2025 Butters; 17 satır); `module_system/compile.py` W.R.E.C.K MIT başlığını korur (Alexander Lomski 2015; `docs/acikkaynakarastirma/repolar/aut-caesar-aut-nihil.md:9,26`).
  - Yerel korpus alanı (gitignored): `warband-opensource-mods/_yerel/acan/18-aut-caesar-aut-nihil/{module_system/, LICENSE, SOURCE.md}`. Yalnız `module_system/` + `LICENSE` kopyalandı: **150 `.py` / 23.302.098 bayt** (kaynak ile bayt sayısı ve dosya sayısı eşit); `Aut_Caesar_Aut_Nihil/`, `website/`, `lib/`, `aux_functions/`, varlıklar alınmadı. `SOURCE.md` repo/dal/SHA/lisans/kapsam kaydını taşır.
  - Atıf notu: kod depoya (izlenen ağaca) girmediği için `THIRD_PARTY_NOTICES.md`, `manifest.json` ve `MOD-INDEX.md` değiştirilmedi; K01'in manifest kaydı önerisi bu görevin dosya sınırı dışında kaldı (izlenen dosya eklenmedi). Lisans kopyası yerel kaynak klasörünün yanındadır.
- **Eklenmeyen adaylar (lisans gerçekten temiz değil; yalnız `_yerel` read-only):** PW (`LICENSE_explanation.txt`: BSD-3 yalnız PW'nin Native tabanına değişikliklerine, Native lisansı bilinmiyor, isim yasağı), PK (aynı + PK adı), `tainted-paths`/`medieval-conquests`/`money-and-honour`/`BeggarsDiplomacy`/`Gekokujo` (kapsam/upstream türevi karışık; Gekokujo kök `LICENSE` MIT © 2020 Roman Yeremenko klonda doğrulandı ama içerik Gekokujo+Diplomacy+Freelancer+ModMerger türevi), Diplomacy Plus (`LICENSE` yok), TLD (özel koşullar), Diplado/Catplomacy (lisans yok), NMC (lisans yok), Project-Overhaul (lisans yok), template (lisans yok), kcolcy (TaleWorlds türevi), WarbandTogether (NOASSERTION). Hiçbiri `warband-opensource-mods/mods/` veya manifeste yazılmadı.
- **Erişilemeyen/indirilemeyen aday yok:** Üç aday (ACAN, Diplomacy Plus, Gekokujo) ve diğer 13 adayın klonları `_yerel/acikkaynakarastirma/repolar/` altında zaten mevcuttu; ACAN uzak `main` SHA'sı ağdan doğrulandı, kopya yerel pinned klondan yapıldı.

## 2. `uw corpus` sonuçları

### 2.1 Yöntem

- Mevcut 17 mod: `target/debug/uw.exe corpus warband-opensource-mods/mods --out warband-opensource-mods/_yerel/corpus-run/out/base17` (50,39 s, exit 0).
- 18 mod birleşik: `warband-opensource-mods/_yerel/corpus-run/mods/` altında 17 mevcut moda + ACAN'a dizin bağlantısı (junction) kondu; `uw corpus <bu klasör> --out .../out/corpus18` (78,09 s, exit 0). Mevcut `mods/` klasörüne dokunulmadı. Mevcut 17 modun `summary.json` kayıtları base17 ile birebir aynı (`existing17_changed=0`), base17 `summary.json` ise `kit-meta/corpus/summary.json` ile bayt-eşit.
- Tarama metinseldir (`(ad,` / `(neg|ad,`, yorumlar atılır; `header_*`, `process_*`, `ID_*`, `compile*` adlı dosyalar sayılmaz; yalnız atlasta bilinen op/`ti_*` adları sayılır; `corpus.rs:9-11,208-221`).

### 2.2 Mevcut 17 + ACAN = 18 mod

| Koşu | Mod | Taranan `.py` | Satır | İşlem kullanımı | En az 1 kez kullanılan op | Modların yarısından çoğunda | Hiç kullanılmayan op | Kullanılan `ti_*` türü | Süre |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| base17 | 17 | 1.040 | 3.454.682 | 1.891.463 | 937 | 764 | 123 | 45 | 50,39 s |
| corpus18 | 18 | 1.102 | 3.871.937 | 2.119.199 | 970 | 769 | 90 | 46 | 78,09 s |
| **ACAN (fark)** | +1 | **+62** | **+417.255** | **+227.736** | +33 | +5 | −33 | +1 | — |

- **ACAN (`18-aut-caesar-aut-nihil`) profili:** 62 taranan `.py` (toplam 150 dosyadan `uw corpus` kuralıyla 88'i atlandı: 29 `header_*`, 24 `ID_*`, 33 `process_*`, `compile.py`, `compiler.py`; 62 = 34 `module_*` + 6 colorama + 19 `strings_*` yardımcı + 2 `__init__` + 1 `systems`), 417.255 satır, 227.736 işlem kullanımı, **742 farklı op**, **32 `ti_*` türü**, 49 motor kancası (hook) betiği, 1.074 betik (631'i Native'de yok), 104 sunum (85'i Native'de yok). En büyük dosyalar: `module_dialogs.py` 92.055 satır, `module_scripts.py` 88.070, `module_game_menus.py` 59.456, `module_presentations.py` 39.018, `module_mission_templates.py` 31.747.
- **ACAN'ın eklediği 33 op (hepsi yalnız ACAN'da):** `face_keys_get_face_texture`, `item_has_faction`, `options_set_combat_speed`, `str_store_info_page_name_link`, `options_set_campaign_ai`, `options_set_combat_ai`, `options_set_damage_to_friends`, `options_set_damage_to_player`, `overlay_set_additional_render_height`, `troop_join_as_prisoner`, `get_startup_ambient_light`, `get_startup_sun_light`, `options_get_combat_speed`, `face_keys_get_hair`, `mission_get_time_speed`, `scene_slot_ge`, `face_keys_get_age`, `face_keys_get_beard`, `face_keys_get_hair_color`, `face_keys_get_morph_key`, `face_keys_set_age`, `face_keys_set_hair`, `item_has_modifier`, `add_info_page_note_tableau_mesh`, `allow_ironman`, `face_keys_set_beard`, `face_keys_set_face_texture`, `face_keys_set_hair_color`, `face_keys_set_morph_key`, `game_key_get_mapped_key_name`, `get_startup_ground_ambient_light`, `mission_cam_get_aperture`, `mission_cam_set_aperture`. En sık: `face_keys_get_face_texture` 26, `item_has_faction` 17, `options_set_combat_speed` 11, `str_store_info_page_name_link` 7. Yeni `ti_*`: `ti_on_switch_to_map` (1 kullanım, 1 mod). ACAN'da 32 `ti_*` türü kullanılıyor (en çok `ti_on_init_item` 577, `ti_once` 476, `ti_before_mission_start` 158, `ti_tab_pressed` 150).
- **Sınır (K03 için önemli):** `uw corpus` yalnız atlasta bilinen adları sayar; ACAN kaynağındaki W.R.E.C.K'e özgü makro/özel op/`CUSTOM_OPERATION` adları atlas dışıysa bu sayılara hiç girmez. Bu bölüm bir Python ayrıştırma/derleme sonucu değil, kullanım profili istatistiğidir.
- **Hiç kullanılmayan 90 op:** 18 modun tamamında görülmeyen kit op'ları `corpus18/ops.json` içinde `uses=0` olarak durur (90 = 123 − 33).

### 2.3 Yerel read-only adaylar (depoya/korpusa eklenmedi)

Aşağıdaki profiller yalnız `uw corpus <staging junction klasörü> --out warband-opensource-mods/_yerel/local-ro/...` ile salt-okur ölçüldü; kaynak `_yerel/acikkaynakarastirma/repolar/` klonlarından okundu, kopyalanmadı. `uw corpus` çıktısı depoda izlenmez.

| Aday (klon SHA kısa) | Lisans hükmü | Taranan `.py` | Satır | İşlem kullanımı | Farklı op | `ti_*` | Betik (Native dışı) | Sunum (Native dışı) | Süre |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Diplomacy Plus 4.3 (`8b7118a`) | Lisans yok (`LICENSE` yok) — read-only | 30 | 182.792 | 100.039 | 740 | 31 | 652 (97) | 52 (8) | 3,78 s |
| Gekokujo Vanilla Enhanced (`84d8cc1`) | Kök MIT © 2020 ama türev/kapsam karışık — read-only | 50 | 202.696 | 108.228 | 744 | 32 | 685 (130) | 56 (12) | 4,36 s |
| pw-module-system (`a35fd5d`) | BSD-3 yalnız PW değişiklikleri; Native belirsiz | 39 | 30.654 | 16.924 | 374 | 31 | 303 (251) | 36 (31) | — |
| persistent-kingdoms (`7725744`) | BSD-3 türevi + isim koşulu; Native belirsiz | 40 | 36.194 | 19.658 | 396 | 33 | 348 (296) | 39 (34) | — |
| medieval-conquests (`113e13e`) | Sınırlı MIT (upstream/WSE karışık) | 42 | 350.920 | 202.104 | 778 | 27 | 939 (371) | 80 (36) | — |
| money-and-honour (`bd706ca`) | MIT kök, 3. taraf dosya karışık | 131 | 212.413 | 121.208 | 788 | 36 | 875 (280) | 82 (33) | — |
| beggarsdiplomacy (`4f30c37`) | MIT kök, upstream belirsiz | 38 | 215.260 | 118.757 | 803 | 35 | 781 (189) | 64 (15) | — |
| catplomacy (`b12ae7c`) | Lisans yok | 45 | 217.912 | 119.706 | 812 | 35 | 807 (211) | 64 (15) | — |
| diplado (`d560bd4`) | Lisans yok | 38 | 210.317 | 115.001 | 803 | 35 | 765 (169) | 63 (14) | — |
| tldmod (`f93bb5a`) | Özel TLD koşulları (SPDX yok) | 48 | 152.852 | 88.390 | 708 | 35 | 758 (492) | 41 (27) | — |
| nmc-enhanced-module-system (`4a1ad83`) | Lisans yok | 98 | 234.953 | 133.084 | 765 | 35 | 938 (383) | 90 (47) | — |
| project-overhaul | Lisans yok | 44 | 132.476 | 75.173 | 732 | 31 | 593 (82) | 37 (0) | — |
| template | Lisans yok | 30 | 148.219 | 80.896 | 749 | 34 | 596 (0) | 49 (0) | — |
| kcolcy-py3-port | TaleWorlds türevi, MIT belirsiz | 30 | 148.213 | 80.896 | 749 | 34 | 596 (0) | 49 (0) | — |
| warbandtogether-coop | NOASSERTION (WSE2/Lua ayrı) | 34 | 184.290 | 100.844 | 769 | 35 | 899 (303) | 63 (14) | — |

- 13 adaylık toplu read-only koşu (`local-ro/diger`, 33,54 s, exit 0): 926 op en az bir kez kullanıldı, 46 `ti_*` türü kullanıldı. `template` ve `kcolcy-py3-port` profilleri birebir aynıdır (beklenen: aynı Native tabanı).

## 3. `uw roundtrip` sonuçları

### 3.1 Yöntem ve kapsam

- **Native varsayılan:** `target/debug/uw.exe roundtrip --out target/uw-roundtrip-native --failures 30` (atlaktaki tüm Native blokları + `kit-meta/records` şemaları; 1.822,37 s, exit 0).
- **Derlenmiş `.txt` klasörleri:** `target/debug/uw.exe roundtrip --txt <klasör> --out warband-opensource-mods/_yerel/roundtrip-out/<ad> --failures 200` (şemalar `kit-meta/records`, 27 `.toml`). K01'in saydığı 6 moda ek olarak `10-persistent-kingdoms/Persistent Kingdoms` klasöründe de 32 `.txt` (ve `scripts.txt`) bulundu; toplam **7 mevcut mod** + yerel read-only **Gekokujo** = 8 klasör koşuldu. Çıktılar gitignored `warband-opensource-mods/_yerel/roundtrip-out/` altında; mod metni bu belgeye alınmadı.
- **ACAN:** kaynakta kendi derlenmiş `.txt` çıktısı yok; W.R.E.C.K/Python3 `compile.py`/`process_*.py` çalıştırılmadı (K01 kuralı 5: mod betikleri çalıştırılmaz, sabit yollara yazabilir/silebilir). `uw roundtrip` Python kaynağı almaz; bu yüzden **ACAN için `roundtrip --txt` koşulamadı** (`uw corpus` dışında derleyici ölçümü yok; açık madde §5).

### 3.2 Blok ve kayıt özeti

| Mod / klasör | Ölçülen blok tablosu | Blok | Structured | Raw | Failed | Round-trip | Satır (Native-shaped) | Core-compiled | Kayıt (ölçülen tablo/27) | Kayıt exact / failed | Atlanan kök neden | Exit | Süre |
|---|---|---:|---:|---:|---:|---:|---|---:|---|---|---:|---|
| 06-the-last-days (`_wb`) | 6/7 (dialogs yok) | 15.581 | 15.581 (%100,0) | 0 | 0 | %100,0 | 217.940 (297; %0,1) | 5.534 | 5.031 (12/27) | 5.031 / 0 | 4 | 0 | 2.983,90 s |
| 08-money-and-honour (`dist`) | 7/7 | 7.793 | 7.793 (%100,0) | 0 | 0 | %100,0 | 113.879 (405; %0,4) | 1.766 | 12.009 (23/27) | 12.009 / 0 | 1 | 0 | 1.837,73 s |
| 09-between-empires | 6/7 (menus yok) | 9.266 | 9.266 (%100,0) | 0 | 0 | %100,0 | 199.185 (630; %0,3) | 3.213 | 23.005 (26/27) | 23.005 / 0 | 1 | 0 | 1.589,57 s |
| 10-persistent-kingdoms (`Persistent Kingdoms`) | 3 (menus/conversation yalnız başlık) | 1.162 | 1.162 (%100,0) | 0 | 0 | %100,0 | 24.758 (89; %0,4) | 360 | 6.560 (27/27) | 6.560 / 0 | 0 | 0 | 206,98 s |
| 11-diplado | 7/7 | 7.748 | 7.748 (%100,0) | 0 | 0 | %100,0 | 103.599 (126; %0,1) | 3.078 | 14.630 (27/27) | 14.630 / 0 | 0 | 0 | 2.528,57 s |
| 12-beggars-diplomacy | 7/7 | 7.845 | 7.845 (%100,0) | 0 | 0 | %100,0 | 107.199 (131; %0,1) | 3.113 | 14.688 (27/27) | 14.688 / 0 | 0 | 0 | 2.566,71 s |
| 15-economy-mod (1.134) | 7/7 | 5.447 | 5.447 (%100,0) | 0 | 0 | %100,0 | 66.110 (105; %0,2) | 1.413 | 12.340 (27/27) | 12.340 / 0 | 0 | 0 | 1.593,17 s |
| Gekokujo (yerel read-only) | 7/7 | 7.112 | 7.112 (%100,0) | 0 | 0 | %100,0 | 102.625 (390; %0,4) | 1.790 | 15.462 (27/27) | 15.462 / 0 | 0 | 0 | 1.846,29 s |
| **Toplam (8 klasör)** | — | **61.954** | **61.954 (%100,0)** | **0** | **0** | **%100,0** | **935.295 (2.173; %0,2)** | **20.267** | **103.725 / 27 şema** | **103.725 / 0** | **6** | — | — |
| Native varsayılan (`uw roundtrip`) | 10 tablo | 9.113 | 9.113 (%100,0) | 0 | 0 | %100,0 | 72.303 (53; %0,1) | 4.827 | 12.815 (27/27) | 12.815 / 0 | 0 | 0 | 1.822,37 s |

- **Blok düzeyinde başarısız kalıp 0:** ölçülen 61.954 blokta `failed=0`, `raw=0`; hepsi yapılandırılmış metinden geri derlendi. Kayıtlarda da ölçülen 103.725 kaydın tamamı exact. 06 ve 09'un blok yüzdeleri yalnız ölçülebilen tablolar içindir (eksik tablolar §3.3'te).
- "Native-shaped" satırlar hata değildir; yapılandırılmış metinde kalan `try_begin`/`neg|`/`this_or_next|` görünümlü satırlardır (ör. 09'da 630 satırın 626'sı "other", 3'ü `this_or_next|`, 1'i compute-then-test).
- `10-persistent-kingdoms` klasöründeki `menus.txt` (23 bayt) ve `conversation.txt` (24 bayt) yalnız başlık dosyasıdır; 0 blok üretir, atlama hatası değildir.

### 3.3 Başarısız kalıplar (atlanan/ölçülemeyen dosya ve kayıtlar)

Blok `failed=0` olduğundan aşağıdaki 6 kök neden ölçümü kısıtlayan başarısızlıklardır. **Hiçbiri UW dil eksiği değildir**; hepsi `uw_decomp::txt` metin ayrıştırıcısının eski/özel biçim veya sınır davranışıdır. `skipped`/`records skipped` satırları `--failures` sayısından bağımsız basılır ve exit kodunu 0 bırakır (sessiz kapsam kaybı riski).

| # | Mod | Dosya:satır | Kalıp ve hata mesajı (kısa) | Sınıflandırma | Önem / tekrar ve etki |
|---|---|---|---|---|---|
| P1 | 06-the-last-days | `sounds.txt:1` (başlık) | Eski dosya sürümü: `id scan failed: sounds: unsupported file version '2', expected '3'`; kayıtta aynı kök: `sounds (...sounds.txt): unsupported file version '2', expected '3'` | Eski dönem/biçim farkı (TLD `_wb` 1.153 çıktısı) + txt ayrıştırıcı yalnız version 3 kabul ediyor; dil eksiği değil | Orta; 1 dosya (tek kök, id taraması + kayıt). `sounds` kayıtları ölçülmedi. |
| P2 | 06-the-last-days | `item_kinds1.txt:6` (kayıt #1 `itm_no_item`) | `items: record #1 (itm_no_item) at line 6: 'itm_horse_meat' is not an integer` | Eski dönem/biçim + txt ayrıştırıcı (1.153 item kaydı; sıradaki metin alanını tamsayı sanıyor); dil eksiği değil | Orta; 1 dosya/kayıt. `items` ID listesi çekilmedi; `items` kayıtları ayrıca P4 grubunda düştü. |
| P3 | 06-the-last-days | `conversation.txt:1` | `expected 'dialogsfile version 2', got 'dialogsfile version 1'` (hem `skipped` hem `records skipped`) | Eski dönem/biçim farkı (TLD `_wb` `dialogsfile version 1`); ayrıştırıcı yalnız version 2 destekliyor; dil eksiği değil | **Yüksek kapsam kaybı**; 1 dosya (2 mesaj, aynı kök). 06'nın tüm diyalog blokları ve `dialogs` kayıtları ölçüm dışı; 06 blok sonucu 6/7 tablo. |
| P4 | 06-the-last-days | `troops.txt:3` (kayıt #1) | `records skipped: troops: record #1 at line 3: expected 10 tokens (id name plural image flags scene reserved faction upgrade1 upgrade2), found 9` | Eski dönem/biçim farkı (1.153 9 alanlı troop kaydı) + grup düzeyinde toptan atlama; dil eksiği değil | Orta-yüksek; 1 kayıt/kök, **4 tablo** (`troops`, `items`, `parties`, `party_templates`) hiç ölçülmedi; 06 kayıtları 12/27 tablo. |
| P5 | 08-money-and-honour | `troops.txt:7801` (kayıt #1115 `trp_looter_bully_handless`) | `records skipped: troops: record #1115 (trp_looter_bully_handless) at line 7801: '…' is not an integer` — 69 haneli tamsayı, i64 sınırı dışında | Derleyici/araç sınırı (tamsayı ayrıştırma i64 taşması) + mod verisinde anormal/bozuk değer; dil eksiği değil | Düşük-orta; 1 kayıt/kök, **4 tablo** (`troops`, `items`, `parties`, `party_templates`) ölçülmedi (08 kayıtları 23/27). Bloklar (%100) etkilenmedi. |
| P6 | 09-between-empires | `menus.txt:439-440` (`menu_start_game_choose_date`, seçenek #0 `mno_start_game_choose_date_1860`, consequence block satır 440) | `expected an integer (operand), got '.'` (hem `skipped` hem `records skipped`) — satır 440'ta çok sayıda `.` yer tutucu token var | Derleyici/araç metin ayrıştırıcı biçim farkı (`.` operandını kabul etmiyor; 1.170/1.174 veya moda özgü menü yer tutucusu); dil eksiği değil | **Yüksek kapsam kaybı**; 1 dosya/kök (2 mesaj). Tüm `menus.txt` blokları ve `menus` kayıtları ölçüm dışı; 09'un 9.266 blokluk sonucu 6/7 tablo (menüler yok), kayıtlar 26/27. |

- Tekrarlar: her kök neden 1 dosya/1 kayıt düzeyinde; P1 ve P3 çift mesaj (id/kayıt), P3 ve P6 tüm tabloyu blok+kayıt düzeyinde düşürür. Toplam **6 kök neden / 3 mod**; diğer 5 klasörde (10, 11, 12, 15, Gekokujo) ve Native koşusunda hiç atlama/başarısızlık yoktur.

## 4. K03 için kısa hüküm

- **Dil eksiği adayı:** `uw roundtrip` ölçülen 61.954 blokta hiç başarısız blok üretmedi; mevcut derlenmiş `.txt` korpusunda UW dilinin ifade edemediği bir kalıp görülmedi. Bunun nedeni kısmen eski/özel `.txt` tablolarının ölçüm dışı kalmasıdır (P3, P6).
- **Asıl eksikler araç/ayrıştırıcı dayanıklılığıdır (dil değil):** `dialogsfile version 1` desteği (P3), eski `sounds` version 2 / `troops` 9 alanlı biçim (P1, P4, P2), menü consequence bloklarında `.` kabulü (P6), i64 dışı tamsayıda grupsuz kayıt atlama (P5), ve `skipped` varken exit 0 dönme davranışı. K03 bunları ROADMAP'te "eski dönem/txt ayrıştırıcı" kovasına koyabilir; dil tasarımı maddesi değildir.
- **ACAN'ın dil uyumu bu koşuda ölçülemedi:** yalnız kullanım profili vardır (33 yeni op, 1 yeni `ti_*`, 742 farklı op; atlas dışı W.R.E.C.K yapıları profilde görünmez). Python kaynağının ayrıştırıcı/derleyici sınavı (W.R.E.C.K derleyicisi çalıştırılmadan, örneğin statik kaynak taraması ya da güvenli/izole bir derlenmiş çıktı) K03 veya ayrı bir iş maddesidir.

## 5. Açık kalanlar

- ACAN için derlenmiş `.txt` yok; `uw roundtrip --txt` koşulmadı (mod derleyicisi çalıştırma yasağı). `develop` dalı (`6fe0e90`) ayrı sürüm olarak sabitlenmedi, yalnız `main` `3ed34f3…` alındı.
- ACAN'ın `manifest.json`/`MOD-INDEX.md` kaydı ve `THIRD_PARTY_NOTICES.md` atfı bu görevin dosya sınırı dışında bırakıldı; kod yalnız gitignored yerel alanda, `LICENSE` kopyası ve `SOURCE.md` yanında. İstenirse izlenen manifeste yalnız meta veri satırı eklenebilir (kod eklenmeden).
- `kit-meta/corpus/{summary,ops,ti}.json` güncellenmedi (kit-meta salt okunur); 18 modluk çıktı `warband-opensource-mods/_yerel/corpus-run/out/corpus18/` altında hazır. İstenirse K02 sonrası ayrı bir onayla kit-meta/corpus'a kopyalanabilir.
- Erişilemeyen aday yok; lisanssız/koşullu adaylar yalnız `_yerel` read-only profillendi. Yerel staging bağlantıları `warband-opensource-mods/_yerel/` altındadır (gitignored).
- Sahibinin oyunda denemesi gereken bir şey yoktur (ölçüm/belge görevi; oyun/derleyici davranışı değiştirilmedi).
