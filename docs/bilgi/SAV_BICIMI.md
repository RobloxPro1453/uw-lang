# Kayıt dosyası (`.sav`) biçimi ve `slots.lock` uyumu

> Görev: **S30 [A] P1 — Kayıt dosyası (sav) okuyucu araştırması** (19 Aralık 2026). Yalnız belge; kod değişmedi.
> Amaç: `slots.lock` (ve `variables.lock` / `flows.lock`) kayıt uyumunu **gerçek bir `.sav` dosyasıyla** otomatik test edebilmenin biçim ve tasarım temeli.
> Kanıt etiketleri (`docs/bilgi/README.md`): **[KOD]** kendi kodumuz/klon kaynağı satırıyla, **[DENEY]** bu ölçümle doğrulandı, **[İDDİA]** rapor/wiki iddiası (bu ölçümde doğrulanmadı).
> Ölçüm: 19 Aralık 2026, `C:\Users\yasink\Documents\Mount&Blade Warband Savegames\` altındaki 14 gerçek `.sav` **salt okunur** açıldı; hiçbir dosyaya yazılmadı, depoya kopyalanmadı. Depoda `.sav` yok (tarama: 0; yalnız OpenTTD klonundaki 4 farklı `test.sav`).

## 1. Kısa hüküm

- **Biçim:** küçük-endian, sıkıştırmasız (zlib **değil**), sihirli ilk 4 bayt `WRDR` (`57 52 44 52` = `0x52445257`). String = `int32 uzunluk + uzunluk kadar bayt` (NUL yok); bool = 1 bayt; dizi = `int32 sayı + elemanlar`. [KOD: `mbw-savegame-editor/savegame/load.go:9-58,60-71`; `mab_sav_file.bt:12,19-24,34-44`] [DENEY: 14/14 dosyada ilk 4 bayt `WRDR`]
- **Doğrulanan tek sürüm profili:** `game_version = 1174`, `module_version = 0`, `num_global_variables = 2048` (14/14 dosyada). Go okuyucusunun alan sırası + `mab_sav_file.bt`'nin sürüm kapılarıyla yazılan bağımsız bir Python çözümleyicisi (yalnız bu ölçüm için, geçici klasörde) **14/14 dosyayı son bayta kadar tam tüketti** (`remaining = 0`) [DENEY].
- **Kayıtla kilit ilişkisi:** `.sav` slot değerlerini **sayıyla** tutar: `Troop.Slots[]`, `Party.Slots[]`, `Faction.Slots[]`, `ItemKind.Slots[]`, `PartyTemplate.Slots[]`, `Quest.Slots[]` (her eleman `int64`). `slots.lock`'taki `[<tür>] alan = N`, o türün kayıttaki `Slots[N]` indeksidir. UW'nin eklediği isimler kayıtta **gizli birlik** adlarında (`uwtext_*` metinleri, `uwstore` liste taşıyıcısı) ve **global dizisinde** (`variables.lock` satır sırası) yaşar. [KOD: `crates/uw_core/src/slots.rs:1-64`; `lower/text_runs.rs:1-27`; `lower/lists.rs:70-87,477-482`] [DENEY: §5]
- **En kritik bulgu:** Bugün repoda `.sav` okuyan tek satır kod ve hiçbir gerçek `.sav` testi yok (`crates/` içinde `WRDR`/`savegame` 0 eşleşme; `.sav` yalnız 2 yorumda `crates/uw_decomp/src/project/sal_b17_mixed.rs:6,122`). Mevcut 16 satırlık kayıt etkisi testi (`save_effect.rs`) yalnız `.lock` metinleri ve derleyici yollarıyla çalışır; gerçek dosyayla uçtan uca doğrulama yoktur. Gerçek 1.174 kayıtlarında `slots.lock` eşlemesi **ölçüldü** (§5) ve otomatik test tasarımı §7'dedir.

## 2. Kaynaklar ve lisans

| Kaynak | Lisans | Rol | Kod kopyalanır mı? |
|---|---|---|---|
| `analyticdan/mbw-savegame-editor` (Go 1.23, `e038ffe`) | **Yok** (`LICENSE`/`COPYING` yok, GitHub API `license=null`) | Bağımsız ikinci format uygulaması; alan sırası ve sürüm kapıları (§4) | **Hayır**; yalnız biçim olgusu. `docs/acikkaynakarastirma/repolar/mbw-savegame-editor.md:24-28` |
| `Swyter/mab-tools` — `mab_sav_file.bt` (564 satır, 2023-07-05) | **Unlicense** (kök `LICENSE`: "free and unencumbered software released into the public domain") | 010 Editor şablonu; `>1011`, `>1136`, `>1143` kapıları ve `dont_load_regular_troop_inventories` dalı | Evet, atıfla (türetilirse `THIRD_PARTY_NOTICES.md`'ye; bu görevde kod alınmadı) |
| `int19h/warbend` (Python 2.7, MIT, 2018) | **MIT** (telif: Pavel Minaev) | 18 kayıt türü, XML dump, `reader.read()==b''` EOF denetimi. `__init__.py:1-2` şemanın MnBSaveGameEditor `.cfg` + wiki'den türetildiğini söyler | Evet, telif+lisans+ köken notuyla; **çalıştırılmadı** (Python 2.7, örnek save yok) |
| `int19h/WarBender` (C#/.NET, MIT çekirdek) | **MIT** (çekirdek); UI'da `GPLv3.rtf` + `ObjectListView` üçüncü taraf | `[GameVersion(...)]` kapıları (`GameData/Records.cs:170-190`), `Leftover unparsed data` (`Game.cs:47`) | Çekirdek model atıfla; UI kopyalanmaz |
| `Kushulain/MnBSaveGameEditor` (2014, C++/Qt) | **Yok** | Yalnız tasarım fikri (veri-güdümlü şema, dönüşüm politikaları) | Hayır |
| [MBW Modding Wiki — Savegame](https://mbmodwiki.github.io/Savegame) | Belirtilmemiş | 1.143 dönemi format tablosu | Yalnız olgu |
| Bu belideki ölçüm (Python çözümleyici, geçici) | — | 14 dosyada EOF, kilit eşlemesi | Depoya kopyalanmadı |

Kaynak raporlar: `docs/acikkaynakarastirma/repolar/mbw-savegame-editor.md`, `warbend.md`, `warbender.md`, `mnbsavegameeditor.md`, `docs/acikkaynakarastirma/notlar/06-save-log.md`, `docs/acikkaynakarastirma/ozet_motor_sim.md:140-148`, `repolar/ENVANTER.md:14,100-111`. Klonlar: `_yerel/acikkaynakarastirma/repolar/<slug>/`.

## 3. Gerçek 1.174 dosyalarıyla ölçüm

Kaynak klasör (salt okunur): `C:\Users\yasink\Documents\Mount&Blade Warband Savegames\<mod>\*.sav`. Oyun klasörü `C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband` salt okunur incelendi; `rgl_log.txt` "Version: 1.174"; kurulu `Modules/Native|merchant|company/module.ini:381` → `dont_load_regular_troop_inventories = 1`; `:375` `#compatible_savegame_module_version = 0` yorum satırı.

| Dosya (mod/sg) | Boyut (bayt) | gv / mv | Troop | Party rec. | Item kind | Okunan = boy | Not |
|---|---:|---:|---:|---:|---:|---|---|
| Native/sg00.sav | 3.052.576 | 1174 / 0 | 1072 | 480 | 620 | ✓ (`kalan 0`) | saf Native |
| Native/last_savegame_backup.sav | 3.050.656 | 1174 / 0 | 1072 | 480 | 620 | ✓ | |
| merchant/sg00.sav | 3.113.559 | 1174 / 0 | 1077 | 448 | 620 | ✓ | `uwstore` **yok** (liste sonradan eklendi) |
| merchant/sg01.sav | 3.028.309 | 1174 / 0 | 1077 | 464 | 620 | ✓ | `[new_troops]` 0..4 var, 5 (`uwstore`) yok |
| company/sg00.sav | 3.556.333 | 1174 / 0 | 1078 | 528 | 620 | ✓ | `uwstore` yok; en yeni metin birliği yok |
| company/sg01.sav | 3.105.758 | 1174 / 0 | 1079 | 464 | 620 | ✓ | `uwstore` = birlik 1076, `NumSlots=512`, 123 dolu slot |
| hikayem/{sg00,sg05,last_savegame_backup} | 3.060.572 / 3.052.576 / 3.060.572 | 1174 / 0 | 1072 | 480 | 620 | ✓ (3/3) | |
| override_menu_probe/{sg00,last_savegame_backup} | 3.033.396 / 3.032.988 | 1174 / 0 | 1072 | 464 | 620 | ✓ (2/2) | |
| praven_start/sg00.sav | 3.020.576 | 1174 / 0 | 1072 | 464 | 620 | ✓ | |
| party_ai/sg00.sav | 3.212.916 | 1174 / 0 | 1073 | 464 | 620 | ✓ | |
| wait_probe/sg00.sav | 3.034.283 | 1174 / 0 | 1072 | 480 | 620 | ✓ | |

Sonuç: **14/14** dosya `WRDR`, `gv=1174`, `mv=0`, `nglobals=2048`, `nitem_kinds=620`, tam tüketim. `merchant/sg01` başlığı: save="Aren", oyuncu="Aren", seviye=1, tarih=6.0 (kişisel adlar bu belgeye yazılmadı; depoya hiç kopyalanmaz). [DENEY]

## 4. Alan alan okuma haritası (1.174 / Warband profili)

Aşağıdaki sıra, `mbw-savegame-editor/savegame/model.go:19-303` + `load.go:60-474` ile `mab_sav_file.bt:34-564`'ün ortak sırasıdır; iki kaynak çeliştiğinde işaretlendi. `gv = header.game_version`. Tipler: `i32`, `u32`, `i64`, `u64`, `f32`, `bool8` (1 bayt), `str` = `i32 n + n bayt`. Hepsi küçük-endian. **Tüm bölümler `Game.read` sırasıyla** [KOD]:

| # | Alan / blok | Tip ve koşul | Not |
|---|---|---|---|
| 1 | `header.magic_number` | `i32` = `0x52445257` | Yanlışsa `mbw` `panic` atar (`load.go:60-69`); bizim okuyucu tanı vermeli |
| 1 | `header.game_version`, `module_version` | `i32`, `i32` | 1.174'te `1174 / 0` [DENEY] |
| 1 | `savegame_name`, `player_name` | `str`, `str` | |
| 1 | `player_level` | `i32` | |
| 1 | `date` | `f32` | |
| 2 | `game_time` | `u64` | |
| 2 | `random_seed`, `save_mode` | `i32`, `i32` | |
| 2 | `combat_difficulty`, `combat_difficulty_friendlies`, `reduce_combat_ai`, `reduce_campaign_ai`, `combat_speed` | `i32 ×5`, **`gv >= 1137`** | Go `load.go:348-354`; `.bt:49-54` (`>1136`) |
| 2 | `date_timer` | `i64` | |
| 2 | `hour, day, week, month, year, unused` | `i32 ×6` | 1.174'te `hour=6` vb. [DENEY] |
| 2 | `global_cloud_amount`, `global_haze_amount`, `average_difficulty`, `average_difficulty_period` | `f32 ×4` | |
| 2 | `unused` (str), `unused` (bool8) | `str`, `bool8` | |
| 2 | `tutorial_flags`, `default_prisoner_price` | `i32`, `i32` | |
| 2 | `encountered_party_1_id`, `encountered_party_2_id`, `current_menu_id`, `current_site_id`, `current_entry_no`, `current_mission_template_id` | `i32 ×6` | |
| 2 | `party_creation_min_random_value`, `party_creation_max_random_value` | `i32 ×2` | |
| 2 | `game_log` | `str` | |
| 2 | `unused_b[6]`, `unused_c` | `i32 ×6`, `i64` | |
| 2 | `rest_period`; `rest_time_speed`, `rest_is_interactive`, `rest_remain_attackable` | `f32`; `i32 ×3` | |
| 2 | `class_names[9]` | `str ×9`, **`gv > 1011`** | `.bt:75-76`; Go koşulsuz okur (1011 öncesi uyumsuz) |
| 3 | `num_global_variables`; `global_variables[n]` | `i32`; `i64 ×n` | **UW global numaraları buraya düşer** (§5.7) |
| 4 | `num_triggers`; `triggers[n]` = `{status i32, check_timer i64, delay_timer i64, rearm_timer i64}` | `i32`; dizi | Tetik zamanlayıcıları da kayda girer |
| 4 | `num_simple_triggers`; `simple_triggers[n]` = `{check_timer i64}` | `i32`; dizi | |
| 5 | `Note` = `{text str, value 4 bayt, tableau_material_id i32, available bool8 (gv>1011)}` | — | `.bt:102-109`: `value` 4 karakter çöpü tutabilir (i32 ham) |
| 5 | `num_quests`; `quests[n]` = `{progression i32, giver_troop_id i32, number i32, start_date f32, title str, text str, giver str, notes[16 (gv>1011) ya da 8], num_slots i32, slots[num_slots] i64}` | `i32`; dizi | `notlar` sayısı sürüm kapılı (`.bt:126`) |
| 5 | `num_info_pages`; `info_pages[n]` = `{notes[16]}` | `i32`; dizi, **`gv > 1011`** | `.bt:156-160` |
| 5 | `num_sites`; `sites[n]` = `{num_slots i32, slots[n] i64}` | `i32`; dizi | 554 site (1.174) [DENEY] |
| 5 | `num_factions`; `factions[n]` = `{num_slots i32, slots[n] i64, relations[num_factions] f32, name str, renamed bool8, color u32, unused i32, notes[16 ya da 8]}` | `i32`; dizi | `relations` dizisi **faction sayısı kadar** (`nf × f32`) |
| 5 | `num_map_tracks`; `map_tracks[n]` = `{position_x,y,z f32, rotation f32, age f32, flags i32}` | `i32`; dizi | |
| 5 | `num_party_templates`; `party_templates[n]` = `{num_parties_created i32, num_parties_destroyed i32, num_parties_destroyed_by_player i32, num_slots i32, slots[n] i64}` | `i32`; dizi | |
| 6 | `num_party_records`, `num_parties_created` | `i32`, `i32` | 1.174 Native tabanı 240 kayıt; oyun içi yaratılanlarla büyür [DENEY: `p_guild_caravan` = 240] |
| 6 | `party_record` = `{valid i32; valid==1 ise: raw_id i32, id i32, party}` | dizi | `valid != 1` ise yalnız `valid` okunur |
| 6 | `Party` = `{id str, name str, flags u64, menu_id, party_template_id, faction_id, personality, default_behavior, current_behavior, default_behavior_object_id, current_behavior_object_id i32×8, initial_position_x/y, target_position_x/y, position_x/y/z f32×7, num_stacks i32, stacks[num] {troop_id, num_troops, num_wounded_troops, flags i32×4}, bearing f32, renamed bool8, extra_text str, morale, hunger, unused, patrol_radius, initiative, helpfulness f32×6, label_visible i32, bandit_attraction f32, [marshall i32: `(gv>=900 && gv<1000) || gv>=1020`], ignore_player_timer i64, banner_map_icon_id i32, [extra_map_icon_id i32 + extra_map_icon_up_down_distance, up_down_frequency, rotate_frequency, fade_frequency f32×4: `gv>=1137`], [unused2 i32: `gv>=1162` (Go) / `>1143` (.bt `_swy_fix_me_unk_pad`)], attached_to_party_id i32, is_attached bool8, num_attached_party_ids i32, attached_party_ids[n] i32, num_particle_system_ids i32, particle_system_ids[n] i32, notes[16 ya da 8], num_slots i32, slots[n] i64}` | — | Go `load.go:168-238`; `.bt:233-299`. **`Party.Slots[]` = `[party]` kilidi**; 1.174'te 512/1024 slot gözlendi [DENEY] |
| 7 | `player_party_stack_additional_info` | `playerParty = records[0].party`; her `stacks[i]` için **kahraman değilse**: `{experience f32, num_upgradeable i32, (i<32 ise) troop_dnas[32] i32}` | Go `hasAdditionalInfo` sabit `troop_id==0 \|\| 194<=id<463` (`common.go:13-18`); `.bt:346-359` `flags & 0x10` kullanır. **Modlarda kırılgan** (§8) |
| 8 | `num_map_event_records`, `num_map_events_created`; `map_event_records[n]` = `{valid i32; valid==1 ise: id i32, map_event}` | `i32`; dizi | `map_event` = `{unused0 str, type i32, position_x/y f32, land_position_x/y f32, unused1/2 f32, attacker_party_id i32, defender_party_id i32, battle_simulation_timer i64, next_battle_simulation f32}` (`load.go:259-280`) |
| 9 | `num_troops`; `troops[n]` | `i32`; dizi | 1.174 Native tabanı **1072**; UW gizli birlikleri sona eklenir [DENEY] |
| 9 | `Troop` = `{num_slots i32, slots[n] i64, attributes[4] i32, proficiencies[7] f32, skills[6] u32, notes[16 (gv>1011)] (Note), flags u64, site_id_and_entry_no i32, skill_points i32, attribute_points i32, proficiency_points i32, level i32 (gv>1011), [koşullu blok: `(flags & 0x10) != 0` YA DA `dont_load_regular_troop_inventories == false` ise: gold u32, experience i32, health f32, faction_id i32, inventory_items[96] {item_kind_id i32, item_flags i32}, equipped_items[10] {i32, i32}, face_keys[4] u64, renamed bool8 (gv>1011), renamed ise name str + name_plural str], class_no i32 (gv>1011)}` | — | Go `load.go:287-333` koşulu **koşulsuz `flags&0x10`** + sabit `loadRegularTroopInventory=false`; `.bt:450-534` modül ayarı + sezgisel kurtarma. `Troop.Slots[]` = `[troop]` kilidi; `uwtext_*` metinleri `name` alanında, `plurals = "{!}uwtext"` [DENEY] |
| 10 | `unused_d[42]` | `i32 ×42` | Go `Unused5` |
| 11 | `num_item_kinds`; `item_kinds[n]` = `{num_slots i32, slots[n] i64}` | `i32`; dizi | `ItemKind.Slots[]` = `[item]` kilidi |
| 12 | `player_face_keys[2]` (`u64 ×2`), `player_kill_count`, `player_wounded_count`, `player_own_troop_kill_count`, `player_own_troop_wounded_count` | `u64 ×2`; `i32 ×4` | Dosya sonu; 14 dosyada burada tam bitti [DENEY] |

**Sürüm/koşul özeti:** `gv > 1011` (Warband): `class_names`, `Note.available`, 16 not, `info_pages`, `Troop.level`/`renamed`/`class_no`, `attached_to_party_id`. `gv >= 1137`: difficulty bloğu + `extra_map_icon_*`. `gv >= 1162` (`>1143`): `Party.unused2`. `gv in [900,1000) ∪ [1020,∞)`: `Party.marshall`. 1.174 bu dalların **hepsinde** "yeni" taraftadır; bu yüzden 1.174'te 1011 öncesi eski kayıt dalları bu ölçümle doğrulanamaz. [İDDİA: eski sürüm dalları yalnız kaynak kodundan]

**Kaynaktan okunan anti-desenler (kopyalanmaz):** `mbw` `Save` hedef dosyayı `os.Create` ile doğrudan keser (`save.go:474-482`), `panic` ile hata verir, `TODO:1` listeye eklemede `Num.*` güncellenmeden dosyanın bozulduğunu yazar; WarBend `save()` doğrudan yazar, yedek/doğrulama yok; .bt `player_party_stack`/`map_event` kısmını sezgisel taramayla atlar (`mab_sav_file.bt:323-341,395-397`).

## 5. `slots.lock` ve UW derleme çıktısı ↔ `.sav` eşlemesi

### 5.1 `slots.lock` biçimi (bugünkü kod)

`crates/uw_core/src/slots.rs:1-64`: biçim 1 (`[<tür>] alan = slot`, `[modules]`) ve biçim 2 (`[schema] format=2 save_schema=N`, `[base]`, tür tabloları, `[scale]`, `[store]`, `[new_<tablo>]`, `[modules]`). Okuma `:208-327`, yazma `:449-564`, tekrar/çakışma/rezerve bölüm reddi `:842-888`, `highest` liste sonu dahil `:808-820`, başlık yorumu `:909-912`. `[base]` "ilk güvenli UW slotu"dur (`kit-meta/slot_bases.toml:5-69`: agent 29, faction 185, item 62, party 535, party_template 6, player 61, quest 28, scene 11, scene_prop 0, team 1, troop 464 — `top+1`). `slots.rs:79-80`: `[store] slots` yazılmazsa varsayılan **1024**.

### 5.2 Tür tabloları → kayıttaki `Slots[]` dizileri

| `slots.lock` türü | `.sav` karşılığı | Doğrulama |
|---|---|---|
| `[troop]` | `Game.troops[i].slots[N]`; gizli `uwstore` birliği `[troop] uwlist_*` listelerini taşır (`lower/lists.rs:70-87,477-482`; `lower/mod.rs:2324-2325`) | [DENEY company/sg01: birlik 1076 `NumSlots=512`; dolu slotlar `[troop]` listeleriyle örtüşür: 173-175, 177-179, 262-283, 295-391; örn. `uwlist_world_wld_factions = 360..392` → 361..391 dolu] |
| `[party]` | `Party.Slots[N]` (`party_records[i].party.slots`) | [DENEY company/sg01: `[party] wld_rumor = 537`; `p_town_13` (kayıt 33) `NumSlots=1024`, `slots[537]=1000`. Dikkat: yalnız 1 partide 1024 var; çoğu parti 512/64/0 slotludur — **her** partide `NumSlots > 538` beklenmez] |
| `[faction]` | `Faction.slots[N]` | Biçim doğrulandı; dolu örnek bu ölçümde ayrıştırılmadı [açık] |
| `[item]` | `ItemKind.slots[N]` | Biçim doğrulandı (`item_kinds`: 620 kayıt; 44'ünde dolu slot) [DENEY: biçim]; kilitli dolu `[item]` örneği yok |
| `[party_template]` | `PartyTemplate.slots[N]` | Biçim doğrulandı; kilitli örnek yok |
| `[quest]` | `Quest.slots[N]` | Biçim doğrulandı; kilitli örnek yok |
| `[agent]`, `[scene]`, `[team]`, `[scene_prop]`, `[player]` | Kampanya `.sav`'ında ayrı dizi yok (görev/oturum durumu; `player` için ayrı dizi görülmedi) | [açık / doğrulanmadı]: bu türlerin kilit sayıları `.sav` ile doğrudan sınanamaz; görev içi durumdur |

**Not (kritik test dersi):** Kayıttaki `NumSlots` her nesnede büyümez; oyun bir nesneye yüksek slot yazılınca büyür (gözlem: company'de 179 parti 512, 1 parti 1024). Bu yüzden "her kayıtlı nesnenin `NumSlots`'u kilitteki en büyük slottan büyük olmalı" **yanlış** bir değişmezdir. Doğru değişmez: (a) kilitteki slot `>= [base]` ve Native tabanının üstünde; (b) dolu bir UW alanıysa `NumSlots > N` ve değer beklenen anlamda; (c) kilit yalnız büyür, eski kayıtta sonradan eklenen kayıt/slot henüz yoksa bu **uyumlu** sayılır (§7).

### 5.3 `[new_troops]` → gizli birlikler (isim ve metin taşıyıcıları)

- Anlam: kitte sona eklenen kaydın sırası; `lower/mod.rs:1765-1777` (`lock_appended_result`: ilk boş yer = en büyük + 1). Birlik indeksi = **Native birlik tabanı + sıra**. 1.174 Native tabanı **1072** (Native/merchant/company kayıtlarıyla uyumlu) [DENEY].
- `uwtext_*`: her metin değeri gizli bir birliğin `Name` alanında durur; `Renamed=1`, `NamePlural="{!}uwtext"`, bayrak `0x30` (`tf_hero 0x10 | 0x20`); boş metinde `Renamed=0`. Adlandırma `trp_uwtext_<modül>_<ad>_<i>` (`lower/text_runs.rs:1-27`; `lower/mod.rs:1726-1763`). [DENEY merchant/sg01: 1073 ve 1075 adlı iki metin birliği; company/sg01: 1077 "Rabble", 1078 " "].
- `uwstore`: `var x: list[N]` ve sınıf sütunlarının taşıyıcısı (`lower/lists.rs:92-95`; `lower/mod.rs:2324-2325`); kayıtta büyük `slots[]` dizisiyle görülür.
- **Eski kayıt testi:** merchant/sg01'de `[new_troops]` sıraları 0..4 mevcut (toplam 1077 = 1072+5), `uwstore=5` kayıtta **yok** (liste sonradan eklenmiş); company/sg01'de 0..6 mevcut (1079 = 1072+7) ve `uwstore=4` → 1076 ✓. Yani "kilitte olup kayıtta olmayan pozisyon" = sonradan eklenmiş kayıt; hata değil, bilgi olmalı. [DENEY]

### 5.4 `[new_parties]`, `[new_items]`, `[new_quests]`, `[new_scene_props]`

- `[new_parties]`: parti kaydı indeksi = Native parti tabanı (1.174'te **240**) + sıra. merchant/sg01: `guild_caravan = 0` → `party_records[240].id == "p_guild_caravan"` ✓ [DENEY]. Sonraki kayıtlar (241+) oyunun ürettiği dinamik partilerdir; `num_party_records` oyuna göre değişir.
- `[new_items]`, `[new_quests]`: kitte sona eklenen kayıt sırası (`new_records`); ilgili `.sav` dizilerinde (`item_kinds[]`, `quests[]`) taban + sıra olması beklenir; company/sg01'de `[new_quests]` ve `[new_scene_props]` var; **kayıttaki indeks eşleşmesi bu ölçümde ayrıştırılıp doğrulanmadı** [açık].
- `[new_scene_props]`: sahne nesneleri kampanya kaydında tablo olarak yok (mission verisi); yalnız kiliddir, `.sav` karşılığı yok [İDDİA/biçim].
- `[list_end_<tür>]`: kilidin kendi büyüme sınırı (`lower/mod.rs:2321-2322,1948-1951`); `.sav`'da karşılığı yok.

### 5.5 `[scale]`, `[base]`, `[store]`, `[modules]`

- `[scale]`: `"raw"` / `"milli"` (`slots.rs:103-115,653-699,736-745`). Kayıtta ham `i64` tutulur; **milli** değerin ×1000 yazıldığı gözlemlendi: company/sg01 global `uw_company_founded = 1000`, `uw_company_renown = 10000`, `uw_company_morale = 70000`, `uw_camp_days_dry = 1000`, `uw_story_veyra_trust = 50000` (başlangıç 50), buna karşılık `uw_hub_b_sheet = 6`, `uw_company_every0 = 14` ham. `[scale]` bugün yalnız alanları kilitler (ör. company: `agent.bat_stamina = "raw"`, `agent.bat_boost_until = "raw"`); global ölçekler `variables.lock`'ta değil, ayrı bir kilit yok gibi görünüyor [açık: global ölçeğin kayıtlı yeri doğrulanmadı]. [DENEY: değerler]
- `[base]`: yeni alanın tabanı; `slots.rs:387-403,603-651`. Kayıtla doğrudan alanı yok; Native taban çizgisini garanti eder (`kit-meta/slot_bases.toml`). Format 2 örneği: `examples/company/slots.lock:5-7` (`[schema] format=2`).
- `[store]`: sınıf/gizli sütunlar `uwstore_<store>` birliklerinin `Slots[base..base+len]` aralığına yazılır (`slots.rs:25-28,79-101,329-385`); varsayılan `slots = 1024`. Repodaki örnek kilitlerde `[store]` **yok** (0/9 `examples/*/slots.lock`); bu yüzden gerçek kayıtta `[store]` eşleşmesi gözlenmedi [açık].
- `[modules]`: dosya → motor ad parçası (`slots.rs:17-19,143-151,773-796`). Kayıtta doğrudan tablo değil; global adlarında (`uw_<parça>_<ad>`) ve gizli metin birliklerinin kimliğinde (`uwtext_<parça>_<ad>`) görünür. `variables.lock` adları bu parçayı taşır (`lower/mod.rs:1919`).

### 5.6 `variables.lock` → `GlobalVariables[]`

- `variables.lock`: satır başına bir global adı; sıra = global numarası (0 tabanlı). Kit tohumu + UW adları **yalnız sona eklenir** (`crates/uw_kitrun/src/lib.rs:103-129` `merge_variables`; test `crates/uw_core/tests/merge_variables_sal_e03.rs` 13 test).
- **Doğrulama [DENEY]:** merchant/sg01 `variables.lock` 1325 satır (≤ `nglobals=2048`); kayıtta sıfır olmayan `uw_*` global'ler: 1210 `uw_main_merchant_entered = 1000`, 1303 `uw_story_veyra_trust = 50000`, 1308 `uw_story_story_prolog_seen = 1000`. company/sg01: 1544 satır; 1210..1520 arası onlarca `uw_*` global (ör. `uw_main_walked_in = 1000`, `uw_company_renown = 10000`, `uw_hud_shown = 1000`, `uw_hub_sub = 2` ham, `uw_contracts_con_due_hour = 78000`, `-1` sentinelleri `uw_camp_drill = -1`) satır numarasıyla **birebir** adlandı. Kit adları (`g_ccoop_*`) UW adlarıyla iç içe geçmiş olabilir (append-only birleştirme yüzünden); satır sırası esastır.
- `$uw_save_schema`: kodda `slots.lock [schema] save_schema > 0` ise `game_start` başına atanır (`lower/mod.rs:1798-1829`); bugünkü `examples/*` kilitlerinde `save_schema = 0` ve kayıtlarda bu global için ayrı kanıt yok (SAL-E02/SAL-E09 belgeleri: oyun deneyi bekliyor).

### 5.7 `quick_strings.lock` ve `flows.lock`

- `quick_strings.lock`: hızlı metinlerin (qstr) statik sırası; `.sav`'da ayrı bölüm **yoktur**. Yalnız global/slot değerlerine gömülen sayılar dolaylı taşır; `.sav` tek başına quick-string sırasını doğrulayamaz (`uw_kitrun/src/lib.rs:131-146` `quick_strings_seed`). [açık/biçim]
- `flows.lock`: akış başına `fid`, `gen`, `fingerprint`, `copies`, `retired` (`crates/uw_core/src/flows_lock.rs:1-22`). Akış durumu **global'lerde** yaşar: `$uw_<modül>_<akış>__state` / `__due` (`crates/uw_sim/src/load.rs:3-23`; `FlowSpec::state_global`). company `variables.lock:1476-1486` (11 flow: `uw_battle___after_291_12985__state` … `uw_world___after_250_8573__state`) ve `:1522-1538` (`__due`) satırları gerçek kayıtta global indeksine oturur. Kayıttan okunabilen: bu global'lerin varlığı/indeksi ve değerin sıfır olup olmadığı (bekleyen akış var mı). `fid/gen`'in kayıtlı değer içindeki bit kodlaması bu ölçümde çözülmedi [açık]; `gen` artışıyla eski kopya iptali `uw_sim` testlerinde modellenir (`crates/uw_sim/tests/flow_load.rs` 5 test).

## 6. Mevcut slot kilidi kodumuz ve bugünkü testler

| Yer | Ne yapar / neyi test eder |
|---|---|
| `crates/uw_core/src/slots.rs` | `SlotLock` biçim 1/2 oku-yaz, `[base]/[scale]/[store]/[new_]/[modules]`, `KAYIT KIRAR` reddi (E7), birim testleri (dosya içi `:950+`) |
| `crates/uw_core/src/lower/text_runs.rs`, `lists.rs`, `mod.rs:1765-1777,1912-1988,2318-2325` | Gizli metin birlikleri, `uwstore` liste taşıyıcısı, `[new_<tablo>]` sıra kilidi, `flows.lock` |
| `crates/uw_core/src/flows_lock.rs`, `crates/uw_sim/src/load.rs` | Akış fid/gen/fingerprint kilidi; kayıt yüklemede eski kuşak akış iptali |
| `crates/uw_kitrun/src/lib.rs:103-146` | `variables.lock` / `quick_strings.lock` tohum birleştirme (append-only) |
| `kit-meta/slot_bases.toml` | Native en yüksek slot + ilk güvenli UW slotu (tür başına kanıt satırıyla) |
| `crates/uw_core/tests/slots_lock.rs` | **4 test**: kit üstü numaralama, yeniden sıralama/eski numara korunması, silinen alanın numarası, Native çakışması |
| `crates/uw_cli/tests/save_effect.rs` | **2 test fonksiyonu, 16 satırlık** kayıt etkisi tablosu (SAL-E01); hepsi `.lock` metni + lowering/check ile; gerçek `.sav` yok |
| `crates/uw_cli/tests/save_break_sal_e04.rs` | 4 test: `--save-break-ok`, kayıt etkisi raporu (gerçek kit varsa uçtan uca; yoksa atlar) |
| `crates/uw_core/tests/lock_v1_to_v2.rs` (8), `slot_bases.rs` (2), `determinism.rs` (1), `crates/uw_cli/tests/migrate_locks.rs` (1) | Biçim yükseltme, taban, belirlenimcilik, eski/yeni ön yüz kilit eşitliği |
| `crates/uw_core/fuzz/fuzz_targets/sal_e07_lock_read_fuzz.rs` | Kilit okuyucu fuzz hedefi |
| `crates/uw_core/tests/merge_variables_sal_e03.rs` (13), `crates/uw_sim/tests/flow_load.rs` (5) | Global sırası; akış kuşağı yükleme simülasyonu |

Sayılar `#[test]` grep'iyle alındı; tam `cargo test --workspace` bu görevde koşulmadı (AGENTS hibrit kuralı). **Eksik:** gerçek `.sav` okuyan/açan hiçbir test ve üretim kodu yok; `studio` "SAVE GUARD" dışarıdan değişen dosyayı ezmeyi önleyen farklı bir korumadır (`docs/acikkaynakarastirma/ozet_ekosistem.md:176`).

## 7. Otomatik uyum testi tasarımı (öneri; yapım ayrı iş)

### Katman A — sentetik `.sav` fixture (depoya girer, CI'da çalışır)

- Gelecekteki okuyucunun yanında küçük bir **test kurucusu** (`sav_bytes(profil) -> Vec<u8>`): sıfır değerli dizilerle `WRDR` başlık + seçilebilir `gv` (1137, 1162, 1174), `module_version`, `dont_load_regular_troop_inventories` 0/1, birkaç birlik (kahraman `0x10` / sıradan / `Renamed`), parti, eşya, 2-3 global. Çıktı birkaç KB; gerçek oyuncu verisi içermez; depoya güvenle konur (altın baytlar + sha256).
- Testler: (1) okuyucu dosyanın **tamamını** tüketir (`kalan=0`, WarBend `binary.py:255` ve WarBender `Game.cs:47` deseni); (2) `gv` kapıları (1137 difficulty, 1162 `unused2`, 1011 öncesi yollar); (3) bozuk/kesik/yanlış magic/aşırı uzun string → `panic` yok, kodlu tanı; (4) yazıcı eklenirse oku→yaz bayt eşitliği; (5) `dont_load` 0/1 iki düzen.
- Depodaki mevcut örnek kilitler (`examples/company/slots.lock` biçim 2, `examples/merchant/slots.lock` biçim 1) sentetik kayıtla birleştirilip "kilit indeksi → sentetik `Slots[N]` değeri" altın testine sokulur.

### Katman B — gerçek kayıtla salt-okunur uyum testi (yerel, isteğe bağlı; depoya veri girmez)

- Tetik: yalnız açık ortam değişkeni/argüman (`UW_REAL_SAVE_DIR` ya da `--sav <yol>`); yoksa test **atlar** (mevcut kit/Python testlerinin deseni). Dosya `File::open` ile **salt okunur** açılır; asla yazılmaz/kopyalanmaz (kopya gerekirse yalnız `%TEMP%`'e ve test sonunda silinir).
- Girdi projesi: o kaydı üreten derlemenin kökü ve o anki `.lock` dosyaları (ör. `examples/company`, `examples/merchant`). Beklenen değerler senaryodan bilinen küçük bir **altın JSON**'da (yalnız `uw_*` değerleri, liste içerikleri); oyuncu/at adları ve tam dosya yolu loglanmaz (en fazla sha256).
- Denetimler:
  1. **Zarf:** magic `WRDR`; `gv == 1174` (desteklenen profil listesi); tüm dosya tüketildi; `module_version`, o derlemenin `module.ini` etkin değeriyle eşit (gözlem: 0).
  2. **Global kapasitesi:** `len(variables.lock) <= NumGlobalVariables`; her `uw_*` satırının indeksi `< ngv`; altın JSON'daki değerler o indeksteki `GlobalVariables[i]` ile birebir (milli ×1000 dahil). `[schema] save_schema > 0` ise `$uw_save_schema` indeksinde beklenen sayı (S1/M2 oyunda kanıtlanınca).
  3. **Kayıt ekleri (`[new_troops]`):** `taban_birlik` (1.174'te 1072; atlas/Native `.sav`'dan türetilir) `+ sıra < ntroops` ise kayıt var demektir: `uwtext_*` için `Renamed == 1` ve `Name` beklenen metin ya da boş; `uwstore` için `NumSlots`, kilitteki en büyük `uwlist_*` değerinden büyük ve dolu slotlar altın JSON'daki liste değerleriyle uyumlu. `taban + sıra >= ntroops` ise **"bu kayıttan sonra eklenmiş"** olarak raporlanır, test kırmızı yanmaz (merchant/sg01 `uwstore=5` örneği). Mevcut bir kayıtta `Renamed` beklenmedik 0 ya da metin boş değilse hata.
  4. **Tür kilitleri:** her `[<tür>]` alanı `slots.lock [base]`/`slot_bases.toml` tabanının `>=` üstünde ve Native çakışması yok (`slot_bases.toml`). Kayıtta o türün bir nesnesinde `N < NumSlots` ve değer doluysa altın JSON ile karşılaştır; `NumSlots <= N` olan nesneler "bu alanı henüz taşımıyor" sayılır (yanlış pozitif üretmez).
  5. **Kayıt ekleri (`[new_parties]`):** `taban_parti (240) + sıra < num_party_records` ve `valid==1`, `id` beklenen `p_<ad>` (merchant `p_guild_caravan` 240 ✓). `[new_items]`/`[new_quests]` için aynı kural ancak indeks formülü önce gerçek kayıtta doğrulanmalı (§5.4).
  6. **Akışlar (`flows.lock`):** her akış için `$uw_<modül>_<akış>__state` ve `__due` adları `variables.lock`'ta ve `< ngv`; değer sıfır değilse "bekleyen kopya" notu; `fid/gen` çözümlemesi okuyucuya eklenene dek iddia edilmez.
  7. **Uyumsuz mod kaydı:** başka modülün `.sav`'ı (farklı Native birlik tabanı/başlık) verilirse test kırmızı değil **"bu projeye ait değil"** tanısı verir (başlık `module_version`/modül adı ya da taban farkı).
- Gizlilik: gerçek `.sav` dosyaları repoya **konmaz** (`.gitignore`'a `*.sav` önerisi ayrı iş); CI gerçek kayıt görmez; test çıktısı yalnız sayılar/uyum bayrakları ve eşleşen kilit adları içerir; oyuncu adı, kayıt adı, tam kullanıcı yolu yazılmaz (AGENTS gizlilik kuralı).

### Katman C — iki derleme arası append-only (gerçek kayıt gerekmez)

- Mevcut `save_effect.rs` 16 satırı + `slots_lock.rs` korunur; ek olarak build1 → alan/liste/metin/asker/parti ekle → build2: eski kilit satırlarının **hiçbiri** değişmemiş, yeni satırlar yalnız sona eklenmiş, `[modules]` parçası korunmuş. Bu, gerçek kaydın "eski derleme" yarısını temsil eder; Katman B ise gerçek dosyanın "yeni derlemeyle açılabilir mi" dış kanıtını verir.

## 8. Riskler ve açık kalanlar

- **Tek doğrulanmış profil 1.174 + `dont_load_regular_troop_inventories = 1`.** Modül ayarı 0 olan bir modda sıradan birlikler de envanter/altın/health bloğu taşır (`.bt:450-534`); okuyucu bunu `module.ini`'den okumalı, sabit varsaymamalı. Ölçülen 14 dosyanın hepsi 1.174; eski sürüm dalları (≤1011, 1137 öncesi vb.) kod okumasıyla sınırlı [İDDİA].
- **Sabit Native aralıkları:** `mbw` `isHero = troop_id==0 || 194<=id<463` (`common.go:17`) ve `loadRegularTroopInventory=false` (`common.go:8-10`) Native 1.174 dışı modlarda `player_party_stack_additional_info` ayrıştırmasını kaydırabilir; `.bt` bayrağa (`0x10`) ve sezgisel kontrole dayanır (`mab_sav_file.bt:346-359,450-494`). UW okuyucusu kahraman kümesini kitten/atlas veya bayraktan türetmeli; bu bölüm için testte sentetik "sıradan asker içeren oyuncu partisi" şartı var.
- **Eski kayıt = eksik kayıt:** merchant/sg00, sg01 `uwstore`'u; company/sg00 son metin birliğini içermiyor. Uyum testi "kilitte var, kayıtta yok" durumunu hata değil "sonradan eklenmiş" saymalı; aksi halde her yeni özellik eski kaydı yanlış kırmızı yakar.
- **`module_version` anlamı:** tüm kayıtlarda 0; kurulu `module.ini`'de `compatible_savegame_module_version` yorumlu (`:375`). Bu alanın `module.ini` ile nasıl doldurulduğu oyun deneyi olmadan kesin değil [İDDİA].
- **Doğrulanmayan eşlemeler:** `[new_items]`/`[new_quests]` gerçek indeks eşleşmesi, `[store]` sütunlarının `uwstore_<n>` birliğinde dolu örneği, `[scale]`'in alanlarda ×1000 kaydı, `[faction]` dolu slot, `site` slotları, akış `fid/gen` bit kodlaması, global ölçeklerin kilitli kaynağı. Satırların sahipleri ilgili yapım işinde gerçek kayıt/oyun deneyiyle kapanır.
- **Lisans/atıf:** `mbw-savegame-editor` lisanssız → tek satır kod/şema kopyalanamaz. `mab_sav_file.bt` Unlicense ve WarBend/WarBender çekirdeği MIT: okuyucu yazılırken bu kaynaklardan kod/şema türetilirse `THIRD_PARTY_NOTICES.md`'ye telif + lisans + köken notu (WarBend için MnBSaveGameEditor `.cfg`/wiki soyu) eklenmeli; bu araştırma görevinde dosya düzenlenmedi. 010 Editor kapalı kaynak; `.bt` yalnız şema referansı, çalışma zamanı bağımlılığı değil.
- **Yazıcı yok:** bu görev salt okunur test içindir; ileride yazıcı açılırsa hedefi asla doğrudan kesme, geçici dosya → zaman damgalı yedek → atomik taşıma, `Num.*` türetilmiş uzunluk doğrulaması, round-trip bayt eşitliği ve oyun içi deney zorunlu (mevcut araçların hiçbirinin yazıcı yolu örnek alınmaz).
- **Oyunda denenecek (bu görev için zorunlu değil):** güncel kilitlerle yeni bir `merchant` kaydı almak (`uwstore` 1024/512 slotlu hâliyle) ve güncel `company` derlemesiyle bir kayıt almak, Katman B'nin `uwstore`/`[store]` kapsamasını tamamlar. Bu bir motor değişikliği değildir; biçim araştırması için oyun içi davranış iddiası yoktur.
