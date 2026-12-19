# header_*.py ortak altyapısı — sabitler, bit paketleme ve ortak yardımcılar

**Kaynak:** `Module_system 1.171/header_*.py` — 29 dosya (toplam satırlar aşağıda; `Get-ChildItem`/satır sayımı komut çıktısı).
**Rol:** `module_*.py` ve `process_*.py` dosyalarının import ettiği sabitler, makrolar, paketleme/unpacking fonksiyonları.
Hiçbiri tek başına `.txt` üretmez; TurboUW'de bu bilgilerin çoğu Rust tür/şablon/sabit tablolarına taşınmalıdır.
Lisans: kit içeriği verbatim kopyalanmaz; bu belge davranışı kendi kelimelerimizle, dosya:satır atıflarıyla anlatır.

## Dosya envanteri (29)
| Dosya | Satır | Ana içerik / kritik noktalar |
|---|---:|---|
| `header_common.py` | 642 | multiplayer event/sabitler; `bignum=0x4000…` (:355), `op_num_value_bits=24+32=56` (:357), `tags_end=26` (:384), `opmask_register/variable/quest_index/local_variable/quick_string` (:387-405), `reg(n)` (:408-412), `find_object` (:414-424), `s0..s67` (:426-494), `pos0..pos63` + `pos_belfry_begin=64` (:497-561), `reg0..reg63`/`reg65` (:563-628), `spf_*` (:630-642) |
| `header_operations.py` | 1901 | **1.060** opcode ataması (`ad = sayı # imza`), en büyük 2767; kontrol op'ları başta (`call_script=1`, `try_end=3`, `else_try=5`, `try_begin=4`, `try_for_range=6`, `try_for_range_backwards=7`, `try_for_parties=11`, `try_for_agents=12`, `try_for_prop_instances=16`, `try_for_players=17`, `store_script_param_1=21`, `store_script_param_2=22`, `store_script_param=23`); `lhs_operations` (:1431+), `global_lhs_operations` (:1778-1787: `val_lshift/val_rshift/val_add/val_sub/val_mul/val_div/val_max/val_min/val_mod`), `can_fail_operations` (:1789-1901) |
| `header_items.py` | 403 | `itp_*` item bayrakları (64-bit ve üstü, ör. `itp_merchandise=0x10000` :52); `ek_*` ekipman slotları (:111-120); `max_inventory_items=96` (:123); hasar türleri cut/pierce/blunt (:128-130); `ibf_*`/`iwf_*` bit konumları (:133-162); paketleme/unpacking fonksiyonları `weight/head_armor/body_armor/leg_armor/difficulty/hit_points/spd_rtng/shoot_speed/weapon_length/max_ammo/swing_damage/thrust_damage/abundance/custom_kill_info` ve `get_*` (:165-276); `get_abundance` 0→100 (:266-270); `itcf_*` yetenek bayrakları (:279-368); bileşik `itc_*` sabitleri (:371-397); `ixmesh_*` (:399-402) |
| `header_troops.py` | 296 | `tf_*`/`troop_type_mask` (:10-31); `ca_*` (:34-37), `wpt_*` (:39-45); `tsf_site_id_mask/entry()` (:82-87); `str_N/agi_N/int_N/cha_N` `bignum`'lu sabitler (:90-205); `level_mask=0xff`, `level_bits=32`, `level(v)` (:207-213); `def_attrib` (:215); yetkinlik bit aralıkları 10 bit (:218-224), `wp_*(x)` (:227-240); `find_troop` **case-sensitive** (:242-252); `upgrade/upgrade2` **troops listesini yerinde büyütür** (:256-296) |
| `header_skills.py` | 474 | `sf_base_att_*`/`sf_effects_party`/`sf_inactive` (:1-5); `skl_*` 0..41 (:8-51); `knows_<beceri>_<sv>` 128+ bitlik büyük tamsayı sabitleri; dosya sonu `num_skill_words = 6` |
| `header_triggers.py` | 336 | `ti_*` tetik aralıkları (46 `ti_* = sayı` ataması; ör. `ti_simulate_battle=-5.0`, `ti_on_presentation_load=-60.0`, `ti_once=100000000.0` :128); `key_*`/`gk_*` tuş/komut sabitleri; tetik demeti konumları `trigger_check_pos=0, trigger_delay_pos=1, trigger_rearm_pos=2, trigger_conditions_pos=3, trigger_consequences_pos=4`; `ti_val(iv)` |
| `header_dialogs.py` | 30 | diyalog demeti konumları `speaker_pos=0 … sentence_consequences_pos=5` (:7-12); `anyone=0xfff`, `repeat_for_*=0x1000..0x5000`, `plyr=0x10000`, `party_tpl=0x20000`, `auto_proceed=0x40000`, `multi_line=0x80000` (:15-25); `other(troop_id)` `<<20` (:27-30) |
| `header_game_menus.py` | 21 | `mnf_join_battle=1`, `mnf_auto_enter=0x10`, `mnf_enable_hot_keys=0x100`, `mnf_disable_all_keys=0x200`, `mnf_scale_picture=0x1000`, `menu_text_color(color)=color<<32` (:14-21); `header_operations`, `header_item_modifiers`, `header_skills`, `header_troops` import eder |
| `header_presentations.py` | 20 | `tf_*` yazı bayrakları (:9-17), `prsntf_read_only=1`, `prsntf_manual_end_only=2` (:19-20) |
| `header_scene_props.py` | 54 | `sokf_*` bayrakları (:7-31); `spbf_hit_points_mask=0xff`, `spbf_hit_points_bits=20`, `spbf_init_use_time_mask=0xff`, `spbf_use_time_bits=28` (:34-37); `spr_hit_points/get_spr_hit_points`, `spr_use_time/get_spr_use_time` (:39-49); `spanim_*` (:53-54) |
| `header_particle_systems.py` | 17 | `psf_always_emit=2`, `psf_global_emit_dir=0x10`, `psf_emit_at_water_level=0x20`, `psf_billboard_2d=0x100`, `psf_billboard_3d=0x200`, `psf_turn_to_velocity=0x400`, `psf_randomize_rotation=0x1000`, `psf_randomize_size=0x2000`, `psf_2d_turbulance=0x10000`, `psf_next_effect_is_lod=0x20000` (:7-17) |
| `header_animations.py` | 150 | `arf_blend_in_*`/`arf_make_*`/`arf_two_handed_blade`/`arf_lancer`/`arf_cyclic`/`arf_use_*` (:1-67); `amf_priority_mask`, `amf_rider_rot_*`, `amf_start_instantly`, `amf_use_*`, `amf_accurate_body`, `amf_client_prediction`, `amf_play/keep/restart/hide_weapon` vb. (:73-110); `acf_*` bayrakları ve `acf_anim_length(x)` (:114-146); `get_byte`, `pack2f`, `pack4f` (float→byte paketleme) |
| `header_music.py` | 45 | `mtf_culture_1..6`, `mtf_culture_all=0x3f`, `mtf_looping=0x40`, `mtf_start_immediately=0x80`, `mtf_persist_until_finished=0x100`, `mtf_sit_*`, `mtf_module_track=0x10000000` (:8-43) |
| `header_sounds.py` | 44 | `sf_2d=1`, `sf_looping=2`, `sf_start_at_random_pos=4`, `sf_stream_from_hd=8`, `sf_always_send_via_network=0x100000`, `sf_priority_15..1=0xf0..0x10`, `sf_vol_15..1=0xf00..0x100` (:7-44) |
| `header_skins.py` | 22 | `voice_die=0 … voice_stun=7`, `skf_use_morph_key_10..70=1..7` |
| `header_scenes.py` | 21 | `scene_name_pos=0`, `passages_pos=8`; `sf_indoors=1`, `sf_force_skybox=2`, `sf_generate=0x100`, `sf_randomize=0x200`, `sf_auto_entry_points=0x400`, `sf_no_horses=0x800`, `sf_muddy_water=0x1000` |
| `header_factions.py` | 26 | `ff_always_hide_label=1`, `ff_max_rating_bits=8`, `ff_max_rating_mask=0xff00`, `max_player_rating(rating)`, `find_faction` (case-sensitive) |
| `header_parties.py` | 110 | `pf_icon_mask=0xff`, `pf_disabled=0x100`, `pf_is_static=0x400`, `pf_label_*`, `pf_always_visible=0x4000`, `pf_default_behavior=0x10000`, `pf_quest_party=0x40000`, `pf_hide_defenders`, `pf_show_faction`, `pf_dont_attack_civilians`, `pf_civilian`; `pf_carry_goods_bits=48`, `pf_carry_gold_bits=56`, `carries_goods(x)`, `carries_gold(x)` (ikinci fonksiyonda tanımsız `big_num` yazımı vardır, kitte çağrılmadıkça etkisiz); `pmf_is_prisoner=1`, `no_faction=-1`, `ai_bhvr_*` 0..11, `player_loot_share=10`, `hero_loot_share=3`, kişilik sabitleri |
| `header_quests.py` | 12 | `qf_show_progression=1`, `qf_random_quest=2`; `header_common` import eder (ID_quests için `opmask_quest_index`) |
| `header_map_icons.py` | 12 | `mcn_no_shadow=1` |
| `header_meshes.py` | 8 | `render_order_plus_1=1` |
| `header_postfx.py` | 8 | `fxf_highhdr=1` (dosya içi başlık adı `header_postfx_params.py`) |
| `header_strings.py` | 16 | `find_string(strings, string_id)` — büyük/küçük harf duyarlı tam eşitlik |
| `header_item_modifiers.py` | 88 | `imod_plain=0 … imod_lordly=29` vb. modifier adları (tam liste kit dosyasında) |
| `header_mission_templates.py` | 163 | `aif_group_bits=0`, `aif_group_mask=0xf`, `aif_start_alarmed=0x10`; `grc_*`, `mordr_*`, `rordr_*`, `wordr_*`, `aordr_*`, `aisb_*`; `mtef_*` bayrakları + bileşik `mtef_leader_only/mtef_regulars_only` (:85-111); `af_*` override bayrakları (:115-134); `requires_third_party=1`; `mtf_*` (:141-146); `max_size=1023`, `xsize_bits=12`, `ysize_bits=22`, `xsize/ysize` (:150-157); `mc_loot=1`, `mc_imprison_unconscious=2`; **ID importları:** `ID_scenes`, `ID_items`, `ID_strings` (:11-13) — bu dosyalar staging'de import anında var olmalıdır |
| `header_mission_types.py` | 11 | `leave_wo_battle=0 … charge_with_ally=10` |
| `header_terrain_types.py` | 13 | `rt_water=0, rt_mountain=1, rt_steppe=2, rt_plain=3, rt_snow=4, rt_desert=5, rt_bridge=7, rt_river=8, rt_*_forest=9..13` |
| `header_ground_types.py` | 13 | `ground_gray_stone=0 … ground_path=10` |
| `header_tableau_materials.py` | 9 | yalnız `header_common` + `header_operations` importu (sabit yok) |

## Derinlemesine çekirdek kurallar

### 1. Opcode/operand kodlaması (`header_common.py` + `header_operations.py`)
- Operand değeri: `id | (tag << 56)`; tag numaraları 1..25, `tags_end=26` (`header_common.py:359-384`). Maskeler:
  `opmask_register=1<<56`, `opmask_variable=2<<56`, `opmask_quest_index=7<<56`, `opmask_local_variable=17<<56`,
  `opmask_quick_string=22<<56` (`:387-405`). `reg(n)` `opmask_register|n`; negatif n hata bastırır (`:408-412`).
- `header_operations.py` 1.060 sayısal opcode ataması yapar; en yüksek 2767. Yorumlardaki imzalar `(<op>, <arg>…)`
  biçimindedir fakat yazıcı tarafından **doğrulanmaz** (argüman sayısı metin listesinden gelir).
- Opcode tablosu kit sürümüne bağlıdır: `header_operations.py` değişince `lhs_operations`, `global_lhs_operations`,
  `can_fail_operations` listeleri de güncellenmelidir. Kitin kendi notu/raporu 1.174 ile 1.171 aynasının aynı olup
  olmadığının bu projede doğrulanamadığını söyler (`notlar/13-py27-txt.md:46,58`). Mevcut UW'nin `kit-meta/easy/ops.json`
  (1060 işlem, `easy/ops.json` başlığı: auto 934 + hand 126) atlas türevidir; TurboUW çekirdek tablosu kit başlıklarıyla
  çapraz test edilmelidir.
- **Sert kodlu `try_for_*` uyarısı:** `process_operations.save_statement_block` yalnız `try_begin, try_for_range,
  try_for_range_backwards, try_for_parties, try_for_agents` için derinlik izler (`process_operations.py:432-439`);
  `try_for_prop_instances` ve `try_for_players` bu listede yoktur (WSE raporu `repolar/wse-for-warband.md:40` bu listenin
  harici yamalarla değiştiğini not eder). Bu yalnız uyarı derinliğini etkiler, operand çıktısını değil.

### 2. Bignum ve bit paketleme (`header_items.py`, `header_troops.py`, `header_common.py`)
- `bignum = 0x40000000000000000000000000000000` (2^126, `header_common.py:355`). Item/troop paketleyicileri
  `((bignum | deger) & maske) << shift` kalıbıyla Python 2'nin işaretsiz/kaymalı davranışını taklit eder; sonuç
  keyfi hassasiyetli int'tir. `process_items.py`/`process_troops.py` unpacking için `>>` + maske kullanır.
- Item stat kelimesi (`header_items.py:133-276`): weight bits 24 (`int(4*x)` 8-bit, okurken `0.25*a`); abundance bits 110
  (0→100 varsayılan); head/body/leg armor bits 0/8/16 (8-bit); difficulty bits 32 (8-bit); hit points bits 40 (16-bit);
  swing damage bits 50 (10-bit = `damage_type<<8 | damage`); thrust damage bits 60 (10-bit, aynı tip düzeni);
  weapon length bits 70 (10-bit); speed rating bits 80 (8-bit); missile/shoot speed bits 90 (10-bit); max ammo bits 100 (8-bit).
  `custom_kill_info` `itp_kill_info_bits=56` üzerinden 3-bit alan.
- Troop: attributes 4×8-bit (str/agi/int/cha) + level bits 32 (8-bit mask); proficiency 7×10-bit, bit konumları 0/10/20/30/40/50/60;
  skill kelimeleri `num_skill_words=6` kez 32-bit (process_troops 6 kez basar); face code 2 adet 256-bit (4×64-bit kelime,
  yüksek kelime önce). `header_troops.upgrade/upgrade2` hedef asker listesinin uzunluğuna göre `[11:11]`/`[12:12]`/`[13:13]`/`[14:14]`
  dilimine `[0,0,0,troop2_no,0]` gibi değerler ekler; **import anında** çalışır (`header_troops.py:256-296`).
- `header_skins.py`/`header_animations.py` gibi dosyalarda yer alan yardımcı fonksiyonlar (`get_byte`, `pack2f`, `pack4f`,
  `acf_anim_length`, `level`, `wp_*`) sabitleri paketlemek içindir; TurboUW modül verisinin tam sayı değerlerini
  kit başlıklarını çalıştırmadan çözmek zorundadır (bkz. README yol haritası "Python ifadesi sorunu").

### 3. Küçük başlıklar
- `header_dialogs.py`, `header_triggers.py`, `header_game_menus.py`, `header_presentations.py`, `header_scenes.py`,
  `header_factions.py`, `header_parties.py`, `header_quests.py`, `header_music.py`, `header_sounds.py`, `header_skins.py`,
  `header_map_icons.py`, `header_meshes.py`, `header_postfx.py`, `header_strings.py`, `header_item_modifiers.py`,
  `header_mission_types.py`, `header_terrain_types.py`, `header_ground_types.py`: sabit tabloları + birkaç yardımcı.
- `header_skills.py`: 42 beceri indeksi (`skl_*`), 6 kelime `num_skill_words=6`, `knows_*` büyük tamsayılar.
- `header_mission_templates.py`: `ID_scenes/ID_items/ID_strings` importuyla `module_mission_templates.py` ve onu import eden
  `process_operations.py` için **ID dosyalarının import anında mevcut olmasını şart koşar**.

## Ortak yardımcılar (özet; ayrıntı kendi md'lerinde)
- `process_common.py`: `convert_to_identifier`, `convert_to_identifier_with_no_lowercase`, `replace_spaces` (`process_common.md`).
- `process_operations.py`: 21 tag operand çözümü (`get_id_value`, `get_identifier_value`), `process_param` (`$`, `:`, `@`,
  sayılar), `save_statement`/`save_statement_block` (biçim + `cf_`/çift param/128+ yerel uyarıları), `save_simple_triggers`
  (başlıksız count + tetik blokları + ek `\n`), `load_*/save_*` yan dosya fonksiyonları, `add_variable/get_variable`
  (`$` asimetrisi), `insert_quick_string_with_auto_id` (`process_operations.md`).
- `module_info.py`: kit kopyasında `export_dir` sabiti; `uw_kitrun::stage` staging kopyasında yeniden yazar
  (`crates/uw_kitrun/src/lib.rs:476-480`).

## Rust ile birebir eşleşme tuzakları (ortak)
1. **Python 2 tamsayı/keyfi hassasiyet:** 56-bit tag kaydırmaları, `bignum`, 256-bit yüz kodları ondalık `%d`; `i64` yetersizdir.
2. **`%f` = 6 ondalık C double biçimi:** tüm float alanlarında; `3.1415926` gibi sabit pi yaklaşımları ve banker'in yuvarlaması
   kit davranışının parçasıdır.
3. **Metin kipi:** Python 2 Windows'ta `\n` → `\r\n`; bazı dosyalarda sonda `\n` yok/çift `\n` var (her adımın md'sinde not edildi).
4. **Kodlama/baytlar:** `module_strings.py` cp1254, `module_scene_props.py` cp1252 başlıkları; Python 2 `str` baytları olduğu
   gibi yazılır. `uw_kitrun` Latin-1 bayt eşlemesi kullanır (`crates/uw_kitrun/src/lib.rs:368-385`); Rust'ta UTF-8 ↔ Latin-1
   dönüşümü kayıpsız modellenmelidir.
5. **Import yan etkileri:** `module_troops` `upgrade()` mutasyonu, `module_sounds` `compile_sounds` in-place dönüşümü,
   `module_animations` `action[0]` mutasyonu, `module_skins` `ID_particle_systems` importu, `header_mission_templates`
   `ID_*` importu. TurboUW Python'u hiç çalıştırmayacaksa bu değerleri derleyici modelinden/overlay'den almalıdır;
   kitteki keyfi Python ifadelerini (mod fonksiyonları) çalıştırmadan çözmek ayrı tasarım konusudur.
6. **1.171 ↔ 1.174:** yerel kit klasörü 1.171'dir; UW hedefi 1.174'tür. Bu incelemede resmî 1.174 kit ile fark
   doğrulanamadı (`notlar/13-py27-txt.md:46,58`); tablolar kitin bu klasöründen birebir okunmuştur, TurboUW sabitleri
   kit sürümüyle birlikte doğrulanmalıdır.

## Entegrasyon testi
Tek kanonik golden `examples/alex` 32 `.txt` çıktısıdır (`crates/uw_cli/tests/kit_identity/alex.txt` FNV-1a özetleri;
`DERLEME_SURESI.md:10-15`). İkincil bayt hedefleri Native için `decompile-x5-rapor.md:41-84`. Başlık dosyaları için ayrı
birim fixture yoktur; `module_*` verileri bu sabitlerin kullanımını dolaylı kapsar.

**Tahmini maliyet (ortak altyapı + sabit/bit tabloları):** 1,5–2,5 gün (tahmin; 1.060 opcode + sabit listeleri + bit
paketleme tablolarının Rust'a aktarımı ve çapraz doğrulaması; kit kodu kopyalanmadan üretilecek; kanıtsız).
