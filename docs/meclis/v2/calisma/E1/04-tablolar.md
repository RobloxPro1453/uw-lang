# E1 / Tema 4 — kayit tablolari ve kayit semalari (kanit, teori yok)

Kisaltma: CK = crates/uw_check/src/lib.rs; LM = crates/uw_core/src/lower/mod.rs; CB = crates/uw_cli/src/core_build.rs; SC = kit-meta/records/<t>.toml.
Not: `kit-meta/records/README.md` YOK (ls). Sema dosyasi 27 adet; atlas da 27 tablo (target/uw-staging/atlas.json, node ile sayildi). "28" sayisi kodda dogrulanamadi.

## (a) Ne var
Mekanizma tek ve genel (tabloya ozel kod yok):
- uw_core on ucu: `new <kind> <id> like <rec> { ... }` -> ast.rs:56 `Item::NewRecord`, parse.rs:399-431 (govde ham metin, suslu parantez sayilarak kesilir, parse.rs:420-430). `new` yalniz atlas tablosunda `ref_tag` varsa kabul (LM:1294-1301); `town/castle/village` -> parties (LM:1302-1311). Yer sirasi `slots.lock [new_<table>]` (LM:610-616, 3841-3842).
- Govde sonra eski on uca verilir: CB:282-295 metni `"<kind> <id> like <like> {body}"` yapip `uw_syntax::parse` + `uw_check::check_with_schemas` cagirir -> `Action::NewRecord` (CK:102-106). Yani uw_core `new` = eski on ucun `like` ogesine kopru.
- Eski on uc: `Item::Like` genel; tablo = `copy_table` (CK:2138-2154): semasi olan her tablo, ama 7 kelime haric (menu, dialog, script, trigger, simple_trigger, presentation, mission_template; CK:2146-2147; hata CK:2907-2911 "not in UW yet").
- `override <kind> <id> {alan deger}` -> `Action::ReplaceRecord` (CK:107-111, uretim CK:2510); YALNIZ eski on uc (uw_syntax/lib.rs:785-801, 1318). uw_core parse.rs'te `override` yok (grep: yalniz `extend` :264, `new` :265).
- Sifirdan (like'siz) kayit: YOK. `like` zorunlu (parse.rs:403-407 hata "a new record is a copy of one of the kit's").
- Kaldirma/devre disi: yalniz menu secenegi `remove option` (CK:94-95, 1718-1743) ve uw_core `overrides` (menu/script/trigger govdesi, lib.rs `overrides` alani). Kayit silme: kanit yok (hizalama bozar; hardwired.toml:1-12).

Matris (sema = SC dosyasi var; `new` = uw_core yolu; `like` = eski yol genel kod; ov = override; alan = toplam/raw/ref, SC'den sayildi)
| tablo | sema | uw_core `new` | like | ov | alan/raw/ref |
|---|---|---|---|---|---|
| animations | var | evet (ref_tag anim) | evet | eski on uc | 4/2/0 |
| dialogs | var | HAYIR (ref_tag null) | HAYIR (OWN_WORD) | kanit yok | 7/6/0; ayri `talk/reply` var |
| factions | var | evet | evet | evet (CK:2140) | 7/6/0 |
| info_pages | var | HAYIR (ref_tag null) | evet | eski | 3/3/0 |
| items | var | evet | evet | evet | 10/5/0 |
| map_icons | var | evet | evet | eski | 8/6/1 |
| menus | var | evet ama CK reddeder | HAYIR (OWN_WORD) | `extend menu` / `overrides` | 6/5/0; `menu NAME{}` ayri yol (LM:1334) |
| meshes | var | evet | evet | eski | 12/11/0 |
| mission_templates | var | evet ama reddedilir | HAYIR | yok | 6/5/0; yaratma yolu YOK (yalniz tetik ekleme) |
| music | var | evet | evet | eski | 4/2/0 |
| particle_systems | var | evet | evet | eski | 24/23/0 |
| parties | var | evet (+town/castle/village) | evet | eski | 12/5/5 |
| party_templates | var | evet | evet | eski | 7/3/3 |
| postfx_params | var | HAYIR (ref_tag null) | evet | eski | 6/5/0 |
| presentations | var | evet ama reddedilir | HAYIR | yok | 4/2/1; ayri `presentation` var |
| quests | var | evet | evet | eski | 4/3/0 |
| scene_props | var | evet | evet | eski | 5/4/0 |
| scenes | var | evet | evet | eski | 11/10/0 |
| scripts | var | evet ama reddedilir | HAYIR | `overrides` (govde) | 2/2/0; `fn` yolu ayri |
| simple_triggers | var | HAYIR | HAYIR | yok | 2/2/0; `every/after` yolu ayri |
| skills | var | evet | evet | eski | 5/4/0 |
| skins | var | HAYIR (ref_tag null) | evet | eski | 18/15/2 |
| sounds | var | evet | evet | eski | 3/2/0 |
| strings | var | evet | evet | eski | 2/2/0 |
| tableau_materials | var | evet | evet | eski | 10/10/0 |
| triggers | var | HAYIR | HAYIR | `overrides` | 5/5/0 |
| troops | var | evet | evet | evet (CK testi 3228) | 16/7/4 |
"evet" kaniti: genel kod yolu (CK:2138-2154, LM:1294-1301) + atlas ref_tag/sema varligi. Tablo basina AYRI test yalniz troops/items/parties/factions icin goruldu (CK:4236-4337, 4371); diger tablolarda uctan uca calistigi KANITLANMADI. "eski" = eski on uc (uw_syntax/uw_check), uw_core degil. 28. tablo: kanit yok.
`ty="raw"` baskin: scenes 10/11, meshes 11/12, tableau 10/10, triggers/scripts/strings/info_pages/simple_triggers hepsi raw = tipli dogrulama yok.

## (b) Dokuman-kod uyusmazliklari (docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md B.3, satir 58-73)
1. "28 tablonun alan semalari zaten hazir" (:60) -> 27 sema, 27 atlas tablosu. Satir 22 de "28 tabloyu tamamladiginda" der.
2. Ornek soz dizimi `troop veteran_guard like swadian_sergeant { name = "..." level = 28 items = [item.x] }` (:63-68) -> gercek uw_core: `new troop id like x { ham metin }` (parse.rs:399) ve govde `name = ...` degil kitin kayit duzeni (`agility 18`; `level "high"` ve `weapon 3` hata, CK:4287-4290). `items = [item.x]` UW ifadesi degil.
3. "tabloya ozel Rust kodu yazmadan tek genel kayit bildirimi eklenecektir" (:60) -> bildirim zaten var, ama govdesi UW ifadesi degil (ham).
4. `override item.practice_sword { thrust_damage = (25, pierce) }` (:70-73) -> uw_core'da `override` yok (parse.rs:264-265); eski on uc: `override item practice_sword { alan deger }` (uw_syntax/lib.rs:785-801), `=` ve `(25, pierce)` demeti yok.
5. Satir 22: `uw_syntax`/`uw_lower` "yalniz eski altin testler icin duruyor" -> yanlis: uw_core kayit yaratmak icin bu on ucu CAGIRIYOR (CB:285-291). Emekli etmek kayit yolunu kirar.
6. :62 yorumu "sifirdan tanimlama" -> kod `like` zorunlu (parse.rs:403-407).

## (c) Yanlis / yarim
- `new ... like` govdesi ham metin: LM:1320-1326 `body: body.clone()`; lib.rs:150-160 "as written". UW degisken/ifade/fonksiyon kullanamaz; hata satiri yalniz kayit basina gider (origin).
- `like` yalniz kit kaydini kopyalar (CK:2966-2990 "is not a Native {word}"); modun kendi yeni kaydina `like` icin atlas_with_new_records (CK:2164-2200) okunmadi.
- Sira-sabit kayitlar: kit-meta/hardwired.toml 61 `[[record]]` (ornek trp_player pos 0, :20-27); `grep hardwired crates/*/src` KULLANIM YOK -> yalniz uw_decomp testi okur (baslik :14-15). `new` sona eklenir, numara slots.lock ile korunur (LM:610) ama silme/yer degistirme engeli yok.
- Kimlik araliklari (kingdoms_begin/end, lords_begin, npc_kingdoms_begin): modlarda constants'ta sabit (04:module_constants.py:1535-1536, 1579; 07:module_constants.py:527-530; 07:module_factions.py:196 `kingdoms_end` kaydi). UW tarafinda karsiligi yok: CK/LM'de `_begin` taramasi yalniz `try_begin`. `new faction` kayit sonuna eklenir -> `fac_kingdoms_end` SONRASINA duser; aralik dongusu yeni kralligi gormez. Konum kaniti: 07:module_factions.py:196.
- Kayitlar arasi referans: semada `ty="ref..."` var (troops 4, parties 5, party_templates 3, skins 2, map_icons 1, presentations 1; SC) -> `records::parse_with_blocks` atlas ile cozer (uw_check records, CK:1198-1201); ref'siz alanlar (faction iliskileri, scenes, meshes, tableau; hep raw) denetimsiz (factions 6/7 raw).
- Hata mesaji celiskisi: uw_core `new menu x like y` ref_tag'i bulur (LM:1294) ama CK:2907 "not in UW yet" der: kullanici gec ve yaniltici hata gorur.

## (d) v1 icin gerekenler ve gercek modlar
v1 icin:
1. `like`siz kayit + `override`/degistir uw_core'da (simdi yok); modlar tum kayitlari sifirdan yaziyor.
2. Govdenin ham metinden UW ifade/alan atamasina gecmesi (sema `ty` tipleri var; raw alanlar tiplenmeli: faction relations, scenes, meshes, tableau, triggers, scripts, strings).
3. 7 OWN_WORD tablosu icin ya `like` ya ayri kuruculari uw_core'da: mission_templates yaratma hic yok; presentations/scripts/menus/dialogs/simple_triggers/triggers ayri yollar (menu LM:1334, talk/reply, `fn`, `every`).
4. ref_tag'siz tablolar (info_pages, postfx_params, skins, dialogs, triggers, simple_triggers) icin `new` yolu (LM:1294 kosulu ref_tag'e bagli).
5. Aralik/sira modeli: `kingdoms_end`, `lords_begin` gibi sinirlar; hardwired.toml'u derleyiciye baglamak (simdi yalniz test).
6. Silme/devre disi birakma (silmek ID kaydirir; yer tutucu ornegi var: CB:297-299 gizli troop, tf_inactive).
7. Tablo sayisini netlestirmek (27 mi 28 mi).
Gercek modlar (hepsi konumsal Python tuple, sabit araliklar, sablon fonksiyonlar):
- 04 Medieval Conquests: module_factions.py:81 `("kingdom_1","Teutonic Order",0,0.9,[iliski listesi],[],0x00e9e9e9)`; :25 elle uzun iliski listeleri; module_troops.py 9316 satir, lord :2720 (`tf_hero, no_scene, 0, fac_kingdom_1, [itm_...], str_30|agi_19|..., wp(440), knows_..., 0x...yuz`); module_parties.py 1192 satir; araliklar module_constants.py:1535-1536, 1579.
- 07 Brytenwalda: module_factions.py:104 `("kingdom_1","Cantware",0,0.9, default_kingdom_relations + [...])` (liste birlestirme); module_parties.py:79 `("town_1","Cantwaraburh", LazyFlag("icon_square_town")|pf_town, no_menu, "pt_none","fac_neutral",0,ai_bhvr_hold,0,(-116.75,137.69),[],170)` — mod-yerel Python yardimcilari (LazyFlag, default_kingdom_relations); UW'nin bunu karsilayacak genel kurulus (fn/sablon/liste birlestirme) gerek.
- 3. mod (02 Twilight): module_parties.py yolu bulunamadi, okunmadi — kanit yok.
Ortak: kayit = konumsal tuple; iliskiler ve sira sabit araliga bagli; uretim sablon fonksiyonla toplu. UW'nin `new ... like` + ham govde modeli bu kullanimdan (toplu uretim, hesapli alan, aralik) cok geride.
