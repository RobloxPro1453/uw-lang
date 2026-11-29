# E1-06: `uw view` ve kapsam iddiasi (kanit, 2026-11-29)

## (a) Ne var
- `uw view` (`crates/uw_cli/src/view.rs:1-96`): argumanlar yalniz `--atlas`, `--top`; `--help` yok
  (`error: uw view: unknown argument '--help'`). Tek mod: olcu. Bir girdinin bloklarini basma YOK
  (dosya basligi vaat ediyor, `view.rs:1-3`; `cmd` yalniz `measure` cagiriyor).
- Olcu birimi **islem (op)**, blok degil: `measure()` (`cli/view.rs:44-58`) her `RawOp` icin `count.1 += 1`,
  `Viewer::line()` Some ise `count.0 += 1`. 9035/85308 = Native'in 85308 op'undan TEK TEK bakildiginda
  9035'inin bir cekirdek-dil satirina donusmesi. `try_begin/else_try/try_end` ve kosullar (`eq`, `ge`...)
  `line()` icinde None (`core view.rs`: `neg/this_or_next` -> None; test `try_begin` -> None).
- `Viewer::block()` (if/else yapisi) ve `condition()` (kosul yazimi) VAR ama `measure` onlari CAGIRMIYOR ->
  yapi ve kosul op'lari "birakilmis" sayiliyor. ROADMAP F1 ("olcuyu bloga gecir", `ROADMAP.md:244`) bu bosluk.
- `Viewer` kitten (`kit_ops()/kit_properties()`) turetilir. Yazilamayanlar: `Arg::Global/Reg`, `{` veya `"`
  iceren metin, `neg|`/`this_or_next|` tekil satirda, opsiyonel parametre sayisi uyusmazligi.
- Komut ciktisi (calistirdim): `all 9035/85308 10.6%`; dialogs 359/11141 (3.2), items 8/97, menus 1347/8454 (15.9),
  mission_templates 1281/11779 (10.9), presentations 2318/11913 (19.5), scene_props 251/1421, scripts 2928/36740 (8.0),
  simple_triggers 130/2713, tableau_materials 399/563 (70.9), triggers 14/487. En cok birakilan: assign 9880,
  eq 8568, try_end 6732, try_begin 5162, else_try 4794, call_script 3642, ge 2465, str_store_string 2047,
  val_add 2044, gt 1682, try_for_range 1360.
- Gidis-donus: `uw roundtrip` AYRI bir sey (`crates/uw_decomp/src/roundtrip.rs:1-4`: decompile, geri derle, karsilastir).
  Calistirdim: `TOTAL 9113 blocks structured 9113 (100.0%) raw 0 failed 0`, `lines 72303, still Native-shaped 28`.
  Bu uw_decomp'un KENDI "yapili metin" bicimi (Native-sekilli), cekirdek dil DEGIL; birimi blok (9113), view'in 85308 op'undan farkli.
- `uw view` icin gidis-donus testi: `crates/uw_core/tests/view.rs`, 5 test (satir 24-110): tek op'u satira cevirir,
  `back()` ile `on game.start{...}` icinde yeniden derler, ayni op'u bekler (`scene.town_6_center.jump(0)`,
  `troop.player.raise_attribute(ca.strength, 3)`, `mission.jump = mission_template.town_center`); ayrica try->if/else
  blogu ve bilinmeyen op'un kit biciminde kalmasi. `core/src/view.rs` ve `cli/src/view.rs` icinde `#[test]` = 0.
  Corpus capinda (9035 satirin derlenip ayni op'a donmesi) test YOK.

## (b) Belge vs kod
| Iddia | Kod / komut | Durum |
|---|---|---|
| `uw view` 9035/85308 (%10,6) (`ROADMAP.md:16`, `DEVIR.md:43`, `PROGRESS.md:23`) | komut ayni sayiyi verdi | dogru; ama "okunurluk" degil, tek-op kit kelimesi esleme orani |
| "gidis-donus ayni" (`ROADMAP.md:16`, `:256`) | 5 birim test; corpus yok; `uw roundtrip` baska birim/dil | olculmuyor |
| F2 assign/aritmetik ~%35 (`ROADMAP.md:245`) | `view --top 2000` toplam: assign/val_*/store_* ~17790/85308 = ~%20,9 | tutarsiz |
| F3 donguler ~%12 (`:246`) | try_for_* toplam 1570 = %1,8 | tutarsiz (~6x) |
| F4 call_script ~%18 (`:247`) | 3642 = %4,3 | tutarsiz (~4x) |
| F5 slotlar ~%15 (`:248`) | `*_slot*` 6500 = %7,6 | tutarsiz (~2x) |
| (yazilmamis) akis+kosul | eq/ge/gt/lt/try_begin/else_try/try_end ~30348 = %35,6 | en buyuk dilim hic F maddesi degil; "~%35" bununla uyusuyor, F2'ye yanlis atfedilmis olabilir |
Dogrulama: `--top 2000` cikti toplami 76273 = 85308 - 9035. Toplamlari awk ile on-ek kuralindan hesapladim (yaklasik, +-birkac yuz op).

## (c) Yanlis / yari: kapsam sayisi durust mu?
`uw coverage` ciktisi (calistirdim, ust kisim):
```
coverage (silver: a golden test proves the cell; gold: proved in game too)
  tables    10/135    7.4%   gold 0
  hooks      0/45     0.0%   gold 0
  ops        7/1060   0.7%   gold 0
  overall (0.5 tables, 0.3 hooks, 0.2 ops): 3.8%
empty table cells: 125
core language: kit words 663, ops reachable 1013/1060 (95.6%), lowered 663/663, skipped 363
```
- DEVIR/PROGRESS'teki "`uw coverage` 1013/1060 (%95,6)" yalniz **son satir**; komutun basligi (resmi silver
  tanimi, `coverage.rs:1-9`: golden test + `// covers:` + expected ciktisinda kanit) %3,8; ops **7/1060 (%0,7)**,
  hooks 0/45, gold 0.
- "reachable" (`coverage.rs:255-262`): `CoreData::builtin()` (elle `kit-meta/core/properties.toml` +
  `kit_properties(kit_ops())`) icindeki herhangi bir `get/set/cond/run` adiminda gecen farkli Native op adi.
  Yani "bir sozluk girdisi o op'u adlandiriyor". Op basina derleme testi DEGIL.
- "lowered 663/663": `prop.kit` kelimelerinden `probe()` yazilabilen 663'unun tek satirlik programi hatasiz
  lower oldu. `skipped 363` (`{object}` ozne `agent` degilse probe yazilamiyor, `coverage.rs:~263-270`) hic denenmedi.
  Olcut yalniz "hata yok"; cikan op'un dogrulugu/oyun davranisi bakilmaz.
- Nitelik: kit'te 1060 op'un hepsi `ops.json`'da (`auto 934 + hand 126`); 47'si sozluge girmiyor.

Kendi probum (`C:\Users\yasink\AppData\Local\Temp\uwprobe\p1\main.uw`): `uw check` ok, `uw build --no-install` ok (27 sn,
kit python derledi). Emit (`target/uw-build/p1/overlay/module_scripts.py`):
| kelime (sekil) | emit |
|---|---|
| `player.agent.speed` (getter, hedef position_no) | `(agent_get_speed, pos56, ":_uw0")` sonra `(assign, "$uw_main_total", pos56)` |
| `troop.player.inventory_capacity` (getter) | `(troop_get_inventory_capacity, ":_uw1", "trp_player")`, `(val_mul, ":_uw1", 1000)` |
| `player.agent.position` + `p.x` (pozisyon) | `agent_get_position pos57`; `set_fixed_point_multiplier 1000`; `position_get_x` |
| `"{text.store_troop_name(troop.player)}"` (metin) | `(str_store_troop_name, s60, "trp_player")`, `(str_store_string, s61, "@name {s60}")` |
| `player.agent.is_alive` (kosul) | `try_begin; get_player_agent_no; agent_is_alive; ...; try_end` |
| `party.town_6.store_distance_to_party(party.town_7)` (yontem/cok parametre) | `store_distance_to_party_from_party ... val_mul 1000` |
| `party.town_6.ignore_with_player_party` | HATA `'party.ignore_with_player_party' has no value` (47'den biri) |
Bulgular: (1) `let s = player.agent.speed` bir POZISYON yazmaci (pos56) sayi gibi `assign` ediyor: kit parametre adi
`position_no` hedefi; derleyici sessiz, kit uyarisi yalniz "never used". Derleniyor ama anlam belirsiz: "reachable"
!= "dogru calisir" (oyun denemesi yok). (2) Sayilar sessizce x1000 (sabit nokta): `total += 1` -> `(val_add, "$uw_main_total", 1000)`.

Sozluge girmeyen 47 op (kendi aracim, `kit_ops()` x `CoreData::builtin()`: reach 1013, kitops 1060, miss 47):
- 17 akis/kosul, dilin `if/for/and/or/not` sozdizimiyle ZATEN karsilaniyor ama sayi onlari "yok" diyor:
  `try_begin, try_end, end_try, else_try, else_try_begin, try_for_range, try_for_range_backwards, try_for_parties,
  try_for_agents, try_for_prop_instances, try_for_players, this_or_next, neg, eq, gt, ge, is_between`.
- 30 gercek bosluk. Getter: `store_repeat_object, player_get_value_of_original_items, team_get_slot,
  get_trigger_object_position, position_get_screen_projection, mouse_get_world_projection, faction_get_color,
  map_get_random_position_around_position, map_get_land_position_around_position,
  map_get_water_position_around_position, party_get_ignore_with_player_party, agent_get_time_elapsed_since_removed,
  team_get_order_position, scene_prop_get_team, prop_instance_get_scene_prop_kind,
  prop_instance_get_animation_target_position, agent_get_bone_position, store_troop_kind_count,
  store_num_regular_prisoners, store_faction_of_troop, get_startup_sun_light, get_startup_ambient_light,
  get_startup_ground_ambient_light`. Yontem: `party_attach_to_party, party_collect_attachments_to_party,
  party_quick_attach_to_current_battle, change_screen_exchange_members`. Metin: `str_is_empty, str_clear, str_encode_url`.
- Neden: `kit_properties/shape()` parametre kalibinden anlamiyor; `ops.json` `params` bozuk (aciklama metni parametre
  sanilmis): `["agent_get_time_elapsed_since_dead","destination","agent_id"]`, `["0","1 = exchange_leader","party_id"]`,
  `["side (0:players side","1:enemy side"]`, `["party_id","party_id to attach to"]`; `store_repeat_object` parametresiz getter.
  Yani kit kayit-ayristirma sorunu. (`team_get_slot` vb. slot op'lari `kit-meta/easy/slots.json` ile baska yoldan
  erisilebilir olabilir; dogrulamadim.)

Sonuc: "%95,6" = sozluk-adlandirma orani (17'si zaten sozdizimi, 30'u gercek eksik). Silver (golden kanitli) %0,7;
"lowered" hata-yok derleme, 363 kelime denenmedi; gold 0; sinav oyunda 1/11 (`DEVIR.md:43`).

## (d) v1 ne ister
1. Sayilari adlandir: "adlandirilan op" / "lower edilen" / "golden kanitli" / "oyunda kanitli" dort ayri rakam;
   DEVIR/ROADMAP'te "reachable" tek basina "kapsam" diye yazilmasin.
2. `uw view` olcusunu blok tabanli yap (F1): `measure` `Viewer::block()`/`condition()` kullansin; birim hem op hem blok.
   F2-F5 yuzdelerini komut ciktisindan yeniden hesapla; akis/kosul (~%35,6) birinci siraya gelmeli.
3. Gercek gidis-donus: corpus (Native + 17 mod `.txt`) uzerinde view satirlarini `on ...{}` icinde yeniden derle,
   op listesini karsilastir; otomatik test / `uw view --verify`. Su an yalniz 5 elle yazilmis test.
4. `kit_ops` parametre ayristirmasini duzelt (30 gercek bosluk) ve `probe()`'u `agent` disindaki 363 kelimeye genislet.
5. `position_no` hedefli getter'larin (speed, bone_position...) turu: sayi mi vektor mu? Kit ismi bilgi vermiyor;
   motor deneyi (CHECKUP) ve derleyicide tur denetimi.
6. `uw view --help` ve girdi/blok yazdirma modu (dosya basligi vaat ediyor, kod yapmiyor).
