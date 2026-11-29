# E1-08 Sunum/UI + menu/diyalog kaniti (tema 8+9)
Kanit: dosya:satir okundu. Ek deney: mill.uw tek basina `uw build --no-install` ile derlendi (cikti target/uw-build/m/overlay/).

## (a) VAR olan
**UI**
- Iki yol. (1) HUD: `ui.bar|text NAME {props}` -> TEK gizli sunum `prsnt_uw_hud`, prsntf_read_only|manual_end_only (lower/ui.rs:1-2,21,331-338). load'da overlay'ler bir kez, run'da her kare value/max/visible/label tekrar okunur (ui.rs:4-9,143-186). Motor "tek sunum" kurali: keep_up, herhangi bir `screen` sunumu aktifken HUD'u baslatmaz (ui.rs:343-349); mission_frame yoksa baslatir (ui.rs:8).
  (2) `screen NAME { on load/run/event_state_change(o)/mouse_press/mouse_enter_leave }` -> bir `Presentation` kaydi (lower/mod.rs:1485-1597). Olay adlari kitten dogrulanir (`ti_on_presentation_*`, mod.rs:1542-1554). Alanlar yalniz `presentation_flags`, `background_mesh` (mod.rs:1496-1534). `on load` yoksa `presentation_set_duration 999999` otomatik (1582-1587); varsa basina eklenir (1562-1564). Bagli ad `o` = `store_trigger_param_1`, tipi `ui` (1565-1568).
- Overlay op kapsami (kit-meta/easy/ops.json okundu): header_operations.py'deki create_*_overlay/overlay_* op'larinin hepsi ulasilabilir: ui.text/mesh/button/image_button/slider/progress/combo_button/text_box/check_box/simple_text_box/number_box/listbox/game_button/in_game_button/combo_label, ui.mesh_with_tableau_material, ui.image_button_with_tableau_material, ui.mesh_with_item_id; ozellikler text,color,alpha,hilight_*,size,position(get/set),val,boundaries,area_size,mesh_rotation,display,tooltip,container_overlay,additional_render_height,material; yontemler add_item, animate_to_*, obtain_focus; `game.container_overlay` (= set_container_overlay). Kural: create_*_overlay otomatik `ui.<orta>` (uw_easy/src/ops.rs:559,677-679). Kapsam SIFIR TAVAN: ulasilamayan overlay op'u bulunamadi.
- `ui` bir tur: `ui.button("7")`, `b.position=(x,y)`, `o == close` (calc.uw:17,31,86); `list[16] of ui` (sheet.uw:8-10). std/ui.uw: `panel(x1,y1,x2,y2)` UW ile yazilmis, cagrilmazsa atilir (std/ui.uw:7-12; mod.rs:224).
- Gercek programlar: calc.uw(103 satir), sheet.uw(95; number_box, `trigger.param_2` sheet.uw:80), phone.uw(54; `on run` canli saat/sayac phone.uw:33-36), roster.uw(38; dongu ile satir), story.uw(69; tableau portre story.uw:33), cinema.uw(35; screen + kamera).
- Esc kapatma: `on mission.escape_pressed when game.is_presentation_active(X)` (calc.uw:97, sheet.uw:89, phone.uw:48, roster.uw:34, story.uw:62): ayni 3 satir 5 dosyada.

**Menu**
- `menu NAME {text=..; on enter{}; option ID "Txt" when C {..}}` -> yeni game_menus (mod.rs:1600-1646); `extend menu.kit_menu {option..}` -> seceneklerin SONUNA ekler (mod.rs:1693-1711; core_build.rs:316-318 `OptionPlace::End`); id `uw_<feature>_<id>` (mod.rs:1718). Metin delikleri `{x}` kosul blogunda doldurulur (mod.rs:1729,1749-1765). `on menu.X.enter` kit menusune eklenir (CORE-v0.md:188).
- camp.uw (21 satir): menu + extend + `screen.return()` + `campsite.jump()`.

**Diyalog**
- `talk FROM -> TO "text" when C {..}` / `reply ...` -> `module_dialogs` satiri, hedef state'in kit satirlarinin ONUNE (lib.rs:135-148; mod.rs:1651-1690; core_build.rs:322-342). Konusmaci SABIT: `anyone` veya `anyone|plyr` (core_build.rs:326). friend.uw tek satir (friend.uw:11-13).
- Eski on uc `dialog <troop> <name> {..}` (uw_syntax/src/lib.rs:955-962; uw_check/src/lib.rs:1480-1600, konusmaci uw_check:1592) core hattinda yok.

## (b) DOKUMAN vs KOD
- CORE-v0.md:46,282-284 `ui.bar/text` HUD; ui.rs:65-67 `ui.image/button/panel` HUD parcasi olarak "not lowered yet". Ayni `ui.` on eki iki ayri sey: ust duzey HUD ogesi (`Item::Ui`, parse.rs:275) ile ekran icinde kit fonksiyonlari (`ui.button(...)`, ops.rs N1) + std `ui.panel(...)` fonksiyonu. Yeni modcu icin karisik.
- CHECKUP.md:82 "village menusunde 21+ secenek": Native village menusunde ~11 secenek saydim (Module_system 1.171/module_game_menus.py: village_manage, recruit_volunteers, village_center, village_buy_food, village_attack_bandits, village_wait, collect_taxes_qst, train_peasants_against_bandits_qst, village_hostile_action, village_reports, village_leave). "21+" iddiasi dogrulanmadi, buyuk olasilikla yanlis.
- ROADMAP.md:83 A3.1 ("menu kosulunda and + kullanici fn supheli") uretilen cikti ile desteklenmiyor (c-1).

## (c) YANLIS / YARIM
1. **Mill hatasi (A3.1)**: uretilen kosul: `(store_troop_gold,":_uw2","trp_player"),(val_mul,":_uw2",1000),(ge,":_uw2",500000),(call_script,"script_uw_mill_has_mill","$current_town"),(assign,":_uw3",reg0),(eq,":_uw3",0)` (target/uw-build/m/overlay/module_game_menus.py:35-51); betik: `party_get_slot ":_uw0" ":v" 250; assign reg0 ":_uw0"` (overlay/module_scripts.py:33-37). Native kendisi ayni kalibi secenek kosulunda kullanir: `call_script ...; assign ":max_skill", reg0; val_add ...` (Module_system 1.171/module_game_menus.py:4019-4022) ve yerel degiskenli kosul (3257-3260). Yani `call_script`+`eq` ve ":yerel" menu kosulunda GECERLI; `and` duz ardisik kosul (mod.rs:3437-3440), `or` degil. Derleyici ENGEL DEGIL gorunuyor. Kalan adaylar [HIPOTEZ, oyunda denenmedi]: (i) baslangic altini 400 (examples/alex/main.uw:21 `add_gold(400)`) -> `ge 500000` kosulu gold<500 iken secenegi saklar; (ii) `$current_town` bos; (iii) secenek sayisi/ekran sinirı. Oyun ici `uw build --debug` ile bakilmali.
2. **Sabit konusmaci**: `talk/reply` hep `anyone`; `repeat_for_troops/parties/..`, `party_tpl`, `auto_proceed`, `multi_line`, belirli troop'a baglama YOK (core_build.rs:326; kit dialogs.toml:13-19 bayraklari sayiyor, dil kullanamiyor). Mod ornegi: `anyone|plyr|repeat_for_troops` + `store_repeat_object ":troop_no"` ile secim listesi (01-anno-domini-1257/module_dialogs.py:6314-6327; ayrica :321,:432,:6417,:6932,:7083). Secim/VN diyalogunun temeli; UW'de yazilamaz.
3. **Kaydirma/container**: `game.container_overlay = X` op'u var ama kalip elle: gercek mod `create_text_overlay(..., tf_scrollable_style_2)` + `overlay_set_position` + `overlay_set_area_size` + `set_container_overlay` + her ogeyi `:cur_y` ile elle yerlestirme (01-anno-domini-1257/module_presentations.py:3295-3311; ayrica :1989,:3104,:5578,:6222). UW ornek programlarinda hic scroll yok; koordinatlar elle (calc.uw:81, roster.uw:30, sheet.uw:14-20).
4. **HUD**: yalniz bar+text; image/button/panel yok (ui.rs:65-67). Tek-sunum kurali: mod baska tam sunum acarsa HUD kaybolur, bir kare sonra doner (ui.rs:343-349); iki sunumun ayni anda gorunmesi motorda yok.
5. **Tableau**: kayit olarak (`kit-meta/records/tableau_materials.toml`) var; `cur_tableau_*` op'lari ops.json'da, ama dilde tableau tanimlama bicimi yok (core'da "tableau" yalniz tur listesinde lower/kit.rs:109). Yalniz Native tableau'lari kullaniliyor (story.uw:33). `new X like Y {..}` govdesi ham metin (parse.rs:400-424).
6. **Menu**: `menu` yalniz `text` alani + tek `on enter` (mod.rs:1610-1628). mnf_* bayraklari, menu mesh (`set_game_menu_tableau_mesh` op'u var), secenek yeri yok. `extend` yalniz sona (core_build.rs:316); runtime `add_option(after=/before=)` hazir (py/uw_runtime.py:241) ama dil alani yok.
7. **Fare/olay**: `mouse_press`, `mouse_enter_leave` var (parse.rs:309) ama ornek programlarda 0 kullanim, 5 `event_state_change` -> testsiz.
8. **Tekrar**: 5 dosyada ayni `presentation.duration = 0` + escape kancasi; `.position = (...)` satirlari ekran kodunun buyuk kismi (calc/sheet/phone). Dil sorunu degil, kutuphane fn ile cozulebilir.

## (d) v1 ICIN GEREKENLER
1. Diyalog satirina kit bayraklariyla genel alanlar: konusmaci troop/`plyr`, `repeat_for` + dongu nesnesi (`store_repeat_object`), `auto_proceed`, `multi_line` — yeni kelime yok, kit adlari (dialogs.toml:13-19).
2. `talk` yeni `to` state'lerini kendi state'i olarak tanimlama/dogrulama kurallari belgelenmeli (mod.rs:1651; `to` icin dogrulama OKUNMADI).
3. Menu: bayrak alani (mnf_*), `extend` ile `before/after` yerlestirme (uw_runtime.py:241 hazir).
4. Kaydirma: std/ui.uw'ye UW ile yazilmis `scroll_list` yardimcisi (area_size + container_overlay) — dil degil kutuphane; Native stats ekrani (module_presentations.py:5578 civari) deneme kaynagi.
5. Mill: kod degisikligi degil, once oyunda `--debug` ile `$current_town`, altin ve secenek sayisi bakilmali; altin test `menu_option_fn_cond` (yukaridaki 6 op) Native 4019-4022 kalibiyla ayni oldugundan guvenle eklenebilir.
6. `ui.` ad cakismasi (HUD ogesi / ekran fonksiyonlari / std panel) giderilmeli veya belgelenmeli (b-1).
