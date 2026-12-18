# Arayüz (presentation/overlay) envanteri — Faz 0/1

> Durum: **envanter + kanıt haritası**; yeni motor davranışı iddia etmez. Her satır kaynak dosya:satırla
> desteklenir. `Module_system 1.171/` yalnız okundu; commit/push yoktur. Bu belge `examples/deney_ui/`
> deney modunun (Ajan 2) "(g) Kanıtsız ve önemli" girdisidir.
>
> Kapsam: `Module_system 1.171/header_operations.py:363-419` arasındaki **52 sunum/overlay işlemi**
> (4 sunum kontrolü + 18 oluşturma + 26 özellik/eylem/animasyon + 3 eşya ayrıntısı + `show_object_details_overlay`,
> ayrıntılı dağılım §3) ve **5 `ti_on_presentation_*` tetiği**; ayrıca girdi/konum/tableau yardımcı işlemleri.
> `cursor.*` tableau çizim ailesi (30+ işlem, `hdr-ops:1021-1046`) ayrı bir ailedir ve burada
> teker teker listelenmez; sınırı §3.5'tedir.

## Kısaltmalar ve kanıt etiketleri

| Kısa ad | Gerçek dosya |
|---|---|
| `hdr-ops` | `Module_system 1.171/header_operations.py` |
| `hdr-pres` | `Module_system 1.171/header_presentations.py` |
| `hdr-trig` | `Module_system 1.171/header_triggers.py` |
| `prs` | `Module_system 1.171/module_presentations.py` |
| `ti.json` | `kit-meta/anlam/kancalar/ti.json` |
| `anlam-02` | `kit-meta/anlam/islemler/ops-02.json` |
| `tuzak-2` | `kit-meta/anlam/tuzaklar/tuzak-2.md` |
| `ui.uw` | `crates/uw_core/std/ui.uw` |
| `KNOW` | `docs/KNOWLEDGE.md` |
| `CHECK` | `docs/CHECKUP.md` |
| `maden-ui` | `docs/bilgi/maden/ui-presentations.md` |
| `golden-overlay` | `crates/uw_core/tests/golden/overlay_full/input.uw` |
| `expected.ops` | `crates/uw_core/tests/golden/overlay_full/expected.ops` |
| `ui_probe` | `examples/probes/ui_probe/main.uw` |
| `screens.rs` | `crates/uw_core/tests/screens.rs` |
| `constants.json` | `kit-meta/easy/constants.json` |
| `CORE-v0` | `docs/dil/CORE-v0.md` |
| `ROADMAP` | `docs/ROADMAP.md` |

**Kısa yollar:** `prs` içindeki bir Native sunumunun satırı `sunum_adi:satır` (ör. `game_credits:62`) diye yazılır;
`module_*.py:satır` = `Module_system 1.171/module_*.py:satır`; `golden-overlay` dışındaki golden girdileri
`<ad>/input.uw:satır` = `crates/uw_core/tests/golden/<ad>/input.uw:satır` (ör. `misc3_ext/input.uw:99-102`,
`ti_g3_presentation_mouse/input.uw:13-18`); `misc3_ext/input.uw` aynı kuraldır.

Kanıt etiketleri (`docs/bilgi/README.md:7-12`):

- **EVET** — `KNOWLEDGE.md`/`CHECKUP.md` içinde işlemi/özelliği doğrudan gösteren oyun kaydı var; kaynak verilir.
- **KISMİ** — kayıt işlemin bir kısmını ya da dolaylı bir yolu kapsıyor; tam işlem için kanıt yok.
- **HAYIR** — `KNOWLEDGE.md`/`CHECKUP.md` içinde bu işlem için [DENEY]/oyun kaydı yok.
- **[KİT]** yalnız koddan/başlıktan (`prs`, `hdr-*`, `ti.json`, `anlam-02`); **[DERLEM]** UW derleyici/test/golden'dan;
  ikisi de **oyun kanıtı değildir**.

UW'in derleme düzeyi kanıtı (oyun değil): `crates/uw_core/tests/screens.rs:369-400`
`every_kit_overlay_op_in_ops_json_is_lowerable` `native` içinde `overlay` geçen **45/45** işlemi kontrol eder;
`golden-overlay` bütün overlay oluşturma/özellik/animasyon çağrılarını tek ekranda derler
(`golden-overlay:126`), `crates/uw_core/tests/golden/overlay_full/expected.ops:373-740` beklenen IR'dır.
Sunum tetikleri: `load`/`run`/`event_state_change` `crates/uw_core/tests/screens.rs:179-366`, fare ikilisi
`crates/uw_core/tests/golden/ti_g3_presentation_mouse/input.uw:13-18`, yaşam döngüsü
`crates/uw_core/tests/golden/ti_g3_presentation_lifecycle/input.uw:14-18`.

## 1. Sunum kaydı ve UW `screen` karşılığı

`presentations` kaydının alanları (`kit-meta/records/presentations.toml:9-31`; Native örneği `prs:19`):
`id` (`prsnt_` öneki), `presentation_flags`, `background_mesh` (mesh tablosu indeksi), `triggers`.

| Alan | Motor anlamı / sınır | UW karşılığı | Kaynak |
|---|---|---|---|
| `id` | Sunum adı; `prsnt_` öneki | `screen AD { … }` → kayıt adı `uw_<dosya>_<AD>` üretilir; `AD.start()` o sunumu açar | `kit-meta/records/presentations.toml:7-12`; `crates/uw_core/src/lower/items.rs:273-275`; `crates/uw_core/tests/screens.rs:69-73` |
| `presentation_flags` | `prsntf_read_only=0x1`, `prsntf_manual_end_only=0x2` (`hdr-pres:19-20`); Native örnekleri: `game_credits` read_only (`prs:19`), `game_custom_battle_designer` manual_end_only (`prs:366`), `battle` iki bayrak da yok (`prs:9796`) | `presentation_flags = overlay.flag.read_only` ya da `(overlay.flag.read_only, overlay.flag.manual_end_only)`; yalnız `overlay.flag.*` sabitleri kabul edilir | `hdr-pres:19-20`; `kit-meta/easy/constants.json:15200-15216`; `crates/uw_core/src/lower/items.rs:177-193`; `examples/alex/features/stamina.uw:21` |
| `background_mesh` | Pencere arka planı mesh'i; harita/menü ekranlarında `mesh_load_window` (`prs:19`, `prs:366`, `prs:8587`), görev içi 3B sunumlarda `0` (`prs:7621`, `prs:9796`) | `background_mesh = mesh.load_window`; alan mesh referansı ister | `kit-meta/records/presentations.toml:21-26`; `crates/uw_core/src/lower/items.rs:164-176`; `crates/uw_core/tests/screens.rs:112-123` |
| `triggers` | `(ti_on_presentation_*, blok)` listesi; 5 tetik §2'de | `on load { }`, `on run { }`, `on event_state_change(o) { }`, `on mouse_enter_leave(o) { }`, `on mouse_press(o) { }` | `crates/uw_core/src/parse.rs:1278-1279`; `crates/uw_core/src/lower/items.rs:148-151,207-265` |

UW'in kendiliğinden yaptıkları (derleyici, [DERLEM]):

- `on load` gövdesinin başına `presentation_set_duration 999999` eklenir; `on load` hiç yazılmadıysa gövde yine bu tek işlemle
  oluşturulur (`crates/uw_core/src/lower/items.rs:239-245,267-271`). Ekran `presentation.duration = 0` yazılana kadar açık kalır
  (`crates/uw_core/src/lower/items.rs:148-151`).
- Bağlı ad (`event_state_change(o)`, `mouse_press(o)`, `mouse_enter_leave(o)`) `store_trigger_param_1` ile nesne kimliğini alır
  (`crates/uw_core/src/lower/items.rs:246-254`); diğer değerler `trigger.param_2`, metin kutusu içeriği `trigger.text` (s0) olarak okunur
  (`crates/uw_core/tests/screens.rs:360-365`; `ui.uw:330`).
- `on run` içinde geçen süre `trigger.param_1`'dir (`crates/uw_core/tests/golden/ti_g3_presentation_lifecycle/input.uw:14-15`).
- 3B görev sunumu tuzağı [DENEY 2026-12-02]: görevde `background_mesh = mesh.load_window` verilirse
  `presentation_set_duration, 0` sonrası boş parşömen ekranda kalabilir; Native görev sunumları alanı `0` bırakıp arka planı
  `create_mesh_overlay` (`ui.mesh(mesh.load_window)`) ile `ti_on_presentation_load` içinde çizer (`KNOW:108`; `prs:7621`; `prs:9796`).
- `prsntf_*` bayraklarının ikisi de alex HUD ekranlarında kullanılıp oyunda iki ekran birlikte görüldü (`examples/alex/features/stamina.uw:20-21`;
  `examples/alex/features/headcount.uw:26-27`; `CHECK:254`), fakat iki bayrağın davranış farkı ayrıca ölçülmedi.
- `Esc` tuzağı: tek oyunculu görevde `ti_escape_pressed` motorun duraklatma menüsünü açmasını engellemez (`KNOW:109`);
  `prsntf_manual_end_only` sunumun Esc'i yutup yutmadığı `docs/bilgi/motor-siniri-yollari.md:30,71-72`'de deney bekleyen yoldur.

## 2. Sunum tetikleri (`ti_on_presentation_*`)

Header yorumları her tetiğin **altındaki** satırdadır (`hdr-trig:99-110`); anlam tablosu `ti.json:388-441`.
Native'de tetik başına kullanım sayıları `prs` içindeki 49 sunum üzerinden sayıldı.

| Tetik (değer; satır) | Ne zaman / ne yapar | Parametreler (kanal) | Native kullanımı (sunum:satır; toplam) | UW karşılığı | Oyunda kanıtlı mı |
|---|---|---|---|---|---|
| `ti_on_presentation_load` (-60; `hdr-trig:99`, `ti.json:388-396`) | Sunum ilk yüklendiğinde; nesneler burada oluşturulur | Yok | 49/49 sunumda 1 kez; ilk `game_credits:20`, `game_multiplayer_admin_panel:1744` | `on load { … }`; başına otomatik `presentation_set_duration 999999` (`items.rs:239-245`; `parse.rs:1278-1279`) | **EVET** — [DENEY 2026-11-22] HUD (`KNOW:22-25,27`); [DENEY 2026-12-06] `start_probe` kendi ekranı (`KNOW:55`) |
| `ti_on_presentation_run` (-61; `hdr-trig:100-101`, `ti.json:397-407`) | Sunum açık kaldığı sürece her kare | `trigger_param_1`: geçen süre (ms) | 38/49 sunumda 1 kez; ilk `game_credits:43`, `:45` `store_trigger_param_1 :cur_time`, eşikler `:47,48,272`; `game_multiplayer_admin_panel:2959` Esc yakalama | `on run { … }`; süre `trigger.param_1` (`crates/uw_core/tests/golden/ti_g3_presentation_lifecycle/input.uw:14-15`; `items.rs:263`) | **EVET** (kare yenileme): [DENEY 2026-11-22] çubuk azalıp doluyor (`KNOW:22-25`); `key.pressed(escape)` ile kapatma [DENEY 2026-12-06] (`KNOW:55`). `trigger.param_1` süre değeri ayrıca kanıtsız |
| `ti_on_presentation_event_state_change` (-62; `hdr-trig:102-104`, `ti.json:408-419`) | Sunumdaki bir nesnenin durumu değişince | `p1`: nesne kimliği; `p2`: değer (varsa); metin kutusunda içerik ayrıca `s0` | 27/49 sunumda 1 kez; ilk `game_custom_battle_designer:861` (`:863-864`), `name_kingdom:8616` (`:8617-8623`, metin `s0` → `s7` `:8619-8620`), `game_multiplayer_admin_panel:2757` (`:2758-2759`) | `on event_state_change(o) { … }`; `o` p1, değer `trigger.param_2`, metin `trigger.text` (derleyici `s0`'dan kopyalar) (`items.rs:246-254`; `screens.rs:179-366`, özellikle `:360-365`; `ti_g3_presentation_lifecycle/input.uw:17-18`) | **HAYIR** — temiz [DENEY] yok; eski gözlem "hesap makinesi düğmeleri ara sıra takılıyor" (`CHECK:264`); `ui_probe` açıldı ama yerleşim bozuk/açılır liste gri (`CHECK:233`) |
| `ti_on_presentation_mouse_enter_leave` (-63; `hdr-trig:105-107`, `ti.json:420-431`) | Fare bir nesneye girer/çıkar | `p1`: nesne kimliği; `p2`: **0 giriş, 1 çıkış** | 3/49: `game_custom_battle_designer:1649` (`:1660` giriş/çıkış ayrımı), `multiplayer_item_select:4381` (`:4393` `0` giriş), `battle:11301` (`:11307` `0`→beyaz, `:11313`→0 vurgu; `overlay_animate_to_color` `:11308-11316`) | `on mouse_enter_leave(o) { … }`; p2 `trigger.param_2` (`parse.rs:1278-1279`; `items.rs:209`; `crates/uw_core/tests/golden/ti_g3_presentation_mouse/input.uw:17-18`) | **HAYIR** — Native örneği var, UW'de oyun kaydı yok |
| `ti_on_presentation_mouse_press` (-64; `hdr-trig:108-110`, `ti.json:432-441`) | Bir nesneye fareyle basılınca | `p1`: nesne kimliği; `p2`: **0 sol, 1 sağ, 2 orta** | 1/49: `multiplayer_item_select:4982` (`:4983-4984`; `:4989` `mouse_state==1` sağ tık → seçili eşya yuvasını temizler) | `on mouse_press(o) { … }`; p2 `trigger.param_2` (`parse.rs:1278-1279`; `ti_g3_presentation_mouse/input.uw:13-14`) | **HAYIR** |

Not: `maden-ui:37` (16. tarım deseni) fare giriş/çıkışını "param 2 as 0/1 (leave/enter)" diye sırasız yazar; kit yorumu
`hdr-trig:107` ve `ti.json:424-427` **0 = giriş, 1 = çıkış** der; Native `battle:11307-11316` de `0`'da vurguyu açıp
`1`'de sıfırlar. Bu belgede kit + Native sırası esas alınır.

## 3. Motor işlemleri (52 işlem)

Easy adlar `kit-meta/easy/ops.json`'dan gelir (`uw` sözcükleri `kit-meta/easy/ops.json` + `ui.uw:294-332`).
"Native kullanımı" `prs` sayımıdır (yorum satırları hariç); "tümü" ifadesi `Module_system 1.171/*.py` içindir.

### 3.1 Sunum kontrolü (4)

| İşlem (native; easy) | Ne yapar | Parametreler (kit) | Native kullanımı (sunum:satır; toplam) | UW karşılığı (std/ui.uw ya da söz) | Oyunda kanıtlı mı |
|---|---|---|---|---|---|
| `start_presentation`; `presentation.start` (`hdr-ops:363`, `anlam-02:102`) | Bir sunumu başlatır | `presentation_id` | `prs` 108 kez; ilk `game_profile_banner_selection:335`; ayrıca menü 8, görev 52, betik 32, basit tetik 2 | `screen.start()` → `start_presentation` (`screens.rs:69-73`; `expected.ops:342`); `keep_alive` içinde `p.start()` (`ui.uw:123-127`) | **EVET** — [DENEY 2026-11-22] HUD (`KNOW:22-25,27`); [DENEY 2026-12-06] `start_probe` ekranı (`KNOW:55`); `CHECK:254` C-ui |
| `start_background_presentation`; `presentation.start_background` (`hdr-ops:364`, `anlam-02:103`) | Arka planda çalışan sunumu başlatır; başlık: yalnız oyun menülerinde | `presentation_id` | **0** (kitin tümünde çağrı yok) | `screen.start_background()` (`golden-overlay:122`; `expected.ops:346`); doğrudan söz `presentation.start_background` (`ui.uw:328`) | **HAYIR** — `CHECK:228` denenmemişler listesinde adıyla geçer |
| `presentation_set_duration`; `presentation.duration` (`hdr-ops:365`, `anlam-02:104`) | Etkin sunumun süresini ayarlar; birim **1/100 s**; etkin bir sunum olmalı | `duration-in-1/100-seconds` | `prs` 198 kez; ilk `game_credits:47` (`1000000`), `:57` (`0`), `game_profile_banner_selection:325` (`999999`) | `presentation.duration = N` (`ui.uw:328`; `golden-overlay:103,108,114`); `on load` otomatik `999999` (`items.rs:239-245`) | **KISMİ** — `0` ile kapatma [DENEY 2026-12-06] (`KNOW:55`) ve `999999`/keep-alive C-ui (`CHECK:254`); sıfır dışı otomatik kapanma süresi ve 1/100 s birimi kanıtsız |
| `is_presentation_active`; `game.is_presentation_active` (`hdr-ops:366`, `anlam-02:105`) | Verilen sunumun etkin olup olmadığını denetler (koşul) | `presentation_id` | `prs` 1 kez: `multiplayer_ccoop_victory_message:13615`; ayrıca `module_mission_templates.py:964`; `module_scripts.py:10796` | `game.is_presentation_active(s)` (`ui.uw:117-127`; `screens.rs:76-99`) | **KISMİ** — `ui.keep_alive` bunu kullanır ve C-ui PASS (`CHECK:254`; `ui.uw:123-127`), ama "eski sunum / yeni sunum / iki sunum" için dönüş değeri doğrudan ölçülmedi |

### 3.2 Oluşturma (18)

`create_*_overlay` işlemleri overlay kimliği üretir (`hdr-ops:367-407`); Native'de her biri bir globale yazar
(ör. `prs:1938`). UW'de hepsi `ui.<ad>(…)` çağrısıdır ve `ui` türünde değer döner (`screens.rs:179-366`;
`golden-overlay`).

| İşlem (native; easy) | Ne yapar | Parametreler (kit) | Native kullanımı (sunum:satır; toplam) | UW karşılığı (std/ui.uw ya da söz) | Oyunda kanıtlı mı |
|---|---|---|---|---|---|
| `create_text_overlay`; `ui.text` (`hdr-ops:367`; `anlam-02:106`) | Yazı kaplaması oluşturur | `destination`, `string_id`, isteğe bağlı `flags` (yazı bayrakları; `anlam-02:106`) | `prs` 355 kez; ilk `game_credits:62` (`tf_center_justify\|tf_double_space\|tf_vertical_align_center`); ör. `name_kingdom:8591`, `multiplayer_stats_chart:6420` | `ui.text("…"[, flags])` / `ui.text_at(label, x, y)` (`ui.uw:94,150`; `golden-overlay:23`; `screens.rs:208`; `ui_probe:33`) | **EVET** — [DENEY 2026-12-06] `start_probe` ekran yazıları/statlar (`KNOW:55`); [DENEY 2026-11-29b-f] `^` satır sonu, renk düzeltmesi (`KNOW:80`); `CHECK:254` |
| `create_mesh_overlay`; `ui.mesh` (`hdr-ops:368`, `anlam-02:107`) | Mesh kaplaması oluşturur | `destination`, `mesh_id` | `prs` 95 kez; ilk `game_custom_battle_designer:507`; beyaz düzlem `multiplayer_stats_chart:6581`; ayrıca `module_scripts.py` 2 | `ui.mesh(m)` / `ui.mesh_at(m, x, y)`; düz dikdörtgen `ui.panel(x1,y1,x2,y2)` (`ui.uw:7,336`; `golden-overlay:20,25`) | **EVET** (beyaz düzlem/panel yolu) — [DENEY 2026-11-22] `mesh_white_plane` ölçüsü (`KNOW:22-25,27`); 3B görev arka planı tuzağı [DENEY 2026-12-02] (`KNOW:108`). `std/ui.uw` panel ile yeniden oyun tekrarı `docs/ROADMAP.md:537`'de açık |
| `create_button_overlay`; `ui.button` (`hdr-ops:369`, `anlam-02:108`) | Düğme kaplaması oluşturur | `destination`, `string_id`, isteğe bağlı `flags` (`anlam-02:106,108`) | `prs` 72 kez; ilk `game_profile_banner_selection:287`; tıklama `name_kingdom:8610,8617-8623` | `ui.button(label[, flags])` / `ui.button_at(label, x, y)` (`ui.uw:102`; `golden-overlay:86`; `screens.rs:270`) | **HAYIR** — [DENEY] yok; eski gözlem `CHECK:264`; `ui_probe` yerleşimi bozuk (`CHECK:233`) |
| `create_image_button_overlay`; `ui.image_button` (`hdr-ops:370`, `anlam-02:109`) | İki mesh'li resim düğmesi (normal + basılı) | `destination`, `mesh_id` (normal), `mesh_id` (basılı) | `prs` 46 kez; ilk `game_profile_banner_selection:313`; eşya yuvası `multiplayer_item_select:3567`; ayrıca `module_scripts.py` 1 | `ui.image_button(normal, pressed)` / `ui.image_button_at(...)` (`ui.uw:345`; `golden-overlay:37`) | **HAYIR** |
| `create_slider_overlay`; `ui.slider` (`hdr-ops:371`, `anlam-02:110`) | Kaydırıcı oluşturur | `destination`, `min_value`, `max_value` | `prs` 12 kez; ilk `game_custom_battle_designer:670` (`0,100`); `sliders:11474-11477` | `ui.slider(min,max)` / `ui.interactive_slider_at(min,max,x,y)` (etkileşimli); `ui.slider_at` ve `ui.settings_slider` yalnız gösterim (`ui.uw:190,250,354`; `golden-overlay:51`) | **HAYIR** |
| `create_progress_overlay`; `ui.progress` (`hdr-ops:372`, `anlam-02:111`) | İlerleme çubuğu oluşturur | `destination`, `min_value`, `max_value` | **0** (kitin tümünde; `hdr-ops:372` dışında çağrı yok) | `ui.progress(min,max)` / `ui.progress_at(...)` (`ui.uw:362`; `golden-overlay:55`; `ui_probe:52`) | **HAYIR** — Native örneği de yok |
| `create_combo_button_overlay`; `ui.combo_button` (`hdr-ops:373`, `anlam-02:112`) | Açılır liste düğmesi oluşturur | `destination` | `prs` 10 kez; ilk `game_multiplayer_admin_panel:2028` (harita sayısı >12 değilse; >12 ise `combo_label` `:2024-2029`) | `ui.combo_button()` / `ui.combo_button_at(x,y)` (`ui.uw:370`; `golden-overlay:57`) | **HAYIR** — `ui_probe` açıldı, açılır liste gri (`CHECK:233`) |
| `create_text_box_overlay`; `ui.text_box` (`hdr-ops:374`, `anlam-02:113`) | Yazı kutusu oluşturur (çok satırlı; `maden-ui:33`) | `destination` | **0** (kitin tümünde çağrı yok) | `ui.text_box()` / `ui.text_box_at(x,y)` (`ui.uw:386`; `golden-overlay:63`) | **HAYIR** — Native çağırmıyor; modlarda kullanım `maden-ui:33` |
| `create_check_box_overlay`; `ui.check_box` (`hdr-ops:375`, `anlam-02:114`) | Onay kutusu oluşturur | `destination`, `mesh_off_id`, `mesh_on_id` — Native 22/22 çağrıda kapalı/açık mesh'leri verir (`anlam-02:114`) | `prs` 22 kez; ilk `game_multiplayer_admin_panel:1938` (`mesh_checkbox_off`, `mesh_checkbox_on`); val `:1944` | `ui.check_box(off, on)` / `ui.checkbox(x,y,label,checked)` / `ui.settings_toggle(...)` (`ui.uw:167,234`; `golden-overlay:84`; `screens.rs:240,245`) | **HAYIR** |
| `create_simple_text_box_overlay`; `ui.simple_text_box` (`hdr-ops:376`, `anlam-02:115`) | Basit yazı kutusu oluşturur | `destination` | `prs` 4 kez; `game_multiplayer_admin_panel:1972,1992,2006`; `name_kingdom:8596` | `ui.simple_text_box()` / `ui.simple_text_box_at(x,y)` (`ui.uw:394`; `golden-overlay:66`) | **HAYIR** |
| `create_image_button_overlay_with_tableau_material`; `ui.image_button_with_tableau_material` (`hdr-ops:395`, `anlam-02:134`) | Tableau materyalli resim düğmesi oluşturur; `mesh=-1` varsayılan mesh üretir (`hdr-ops:395-396`) | `destination`, `mesh_id`, `tableau_material_id`, `value` | `prs` 21 kez; ilk `custom_banner:8757` (`mesh_color_picker`,`tableau_color_picker`) | `ui.image_button_with_tableau_material(...)` / `ui.image_button_tableau_at(m, material, value, x, y)` (`ui.uw:455`; `golden-overlay:35`) | **HAYIR** |
| `create_mesh_overlay_with_tableau_material`; `ui.mesh_with_tableau_material` (`hdr-ops:397`, `anlam-02:135`) | Tableau materyalli mesh kaplaması oluşturur; `mesh=-1` varsayılan mesh (`hdr-ops:397-398`) | `destination`, `mesh_id`, `tableau_material_id`, `value` | `prs` 17 kez; ilk `game_custom_battle_designer:408` (`tableau_game_party_window`); `multiplayer_item_select:4349` | `ui.mesh_with_tableau_material(...)` / `ui.mesh_tableau_at(m, material, value, x, y)` (`ui.uw:446`; `golden-overlay:33`; `examples/alex/features/story.uw:33`) | **KISMİ** — `troop_note_mesh` portresi 0.35 boyutta da küçük [DENEY 2026-11-29b-f] (`KNOW:80`); oluşturma/ölçek yolu tam kanıtlı değil |
| `create_game_button_overlay`; `ui.game_button` (`hdr-ops:399`, `anlam-02:136`) | Oyun (menü stilinde) düğmesi oluşturur | `destination`, `string_id`, isteğe bağlı `flags` (`anlam-02:136`) | `prs` 3 kez; `game_custom_battle_designer:536,848,853` | `ui.game_button(label[, flags])` / `ui.game_button_at(label, x, y)` (`ui.uw:421`; `golden-overlay:82`) | **HAYIR** |
| `create_in_game_button_overlay`; `ui.in_game_button` (`hdr-ops:400`, `anlam-02:137`) | Oyun içi düğme oluşturur | `destination`, `string_id`, isteğe bağlı `flags` (`anlam-02:137`) | `prs` 3 kez; `multiplayer_item_select:3760,3766,3824` | `ui.in_game_button(label[, flags])` / `ui.in_game_button_at(label, x, y)` (`ui.uw:429`; `golden-overlay:88`) | **HAYIR** |
| `create_number_box_overlay`; `ui.number_box` (`hdr-ops:401`, `anlam-02:138`) | Sayı kutusu oluşturur | `destination`, `min_value`, `max_value` | `prs` 17 kez; ilk `game_multiplayer_admin_panel:2165` (`2, ccoop_max_num_players+1`), `:2173` (`2,201`), `:2193`; val `:2181,2197` | `ui.number_box(min,max)` / `ui.number_box_at(min,max,x,y)` (`ui.uw:402`; `golden-overlay:68`; `examples/alex/features/sheet.uw:56`) | **HAYIR** |
| `create_listbox_overlay`; `ui.listbox` (`hdr-ops:402`, `anlam-02:139`) | Liste kutusu oluşturur; header tek parametre yazar, Native 4/4 çağrıda `string_id`, `flags` verir (`"str_space"`, `0`; `anlam-02:139`) | `destination`, `string_id`, `flags` | `prs` 4 kez; `battle:10224-10227` | `ui.listbox(" ", 0)` / `ui.listbox_at(x,y)`; giriş bileşeni `ui.list_view(x,y)` (boyut `0.6,0.6`) (`ui.uw:412,501`; `golden-overlay:70`; `crates/uw_core/tests/golden/ui_list_view/input.uw`) | **HAYIR** |
| `create_mesh_overlay_with_item_id`; `ui.mesh_with_item_id` (`hdr-ops:403`, `anlam-02:140`) | Bir eşyayı gösteren mesh kaplaması oluşturur | `destination`, `item_id` | `prs` 10 kez; ilk `multiplayer_item_select:3568`; `coop_assign_drop_to_group_member:13273`; ayrıca `module_scripts.py` 1 | `ui.mesh_with_item_id(item)` / `ui.mesh_with_item_at(it, x, y)` (`ui.uw:437`; `golden-overlay:31`) | **HAYIR** |
| `create_combo_label_overlay`; `ui.combo_label` (`hdr-ops:407`, `anlam-02:144`) | Açılır liste etiketi oluşturur | `destination` | `prs` 8 kez; ilk `game_custom_battle_designer:393`; `game_multiplayer_admin_panel:2026` (harita >12 dalı) | `ui.combo_label()` / `ui.combo_label_at(x,y)` (`ui.uw:378`; `golden-overlay:60`) | **HAYIR** |

### 3.3 Özellik, eylem ve animasyon (26)

Bu gruptaki işlemler oluşturulan `ui` değeri üzerinde doğrudan söz/yöntemdir (`ui.uw:323-332`).
Animasyonların ayrıntılı özeti §4(b)'dedir.

| İşlem (native; easy) | Ne yapar | Parametreler (kit) | Native kullanımı (sunum:satır; toplam) | UW karşılığı (std/ui.uw ya da söz) | Oyunda kanıtlı mı |
|---|---|---|---|---|---|
| `overlay_set_text`; `ui.text` (`hdr-ops:377`, `anlam-02:116`) | Kaplamanın yazısını değiştirir | `overlay_id`, `string_id` | `prs` 44 kez; ilk `game_profile_banner_selection:286`; `name_kingdom:8603`; ayrıca `module_scripts.py` 49 | `o.text = "…"` (`ui.uw:324`; `examples/alex/features/stamina.uw:33`; `screens.rs:179-366`) | **EVET** — [DENEY 2026-12-06] `start_probe` statları doğru (`KNOW:55`); [DENEY 2026-11-29b-f] ekran yazısı (`KNOW:80`); `CHECK:254` |
| `overlay_set_color`; `ui.color` (`hdr-ops:378`, `anlam-02:117`) | Kaplamanın rengini ayarlar; RGB `0xRRGGBB` (`hdr-ops:378`) | `overlay_id`, `color` | `prs` 230 kez; ilk `game_credits:63`; yazı rengi `multiplayer_stats_chart:6431,6434`; `battle:10239` `0xFFFFFFFF` (8 hane) | `o.color = #RRGGBB` (`ui.uw:5,324`; `screens.rs:165-177`; `golden-overlay:21,24,26`) | **EVET** (kısmen) — K-RENK renk yolu [DENEY] oyunda düzeldi 7/7 (`KNOW:80,84`); 8 haneli `0xFFFFFFFF` yorumu kanıtsız |
| `overlay_set_alpha`; `ui.alpha` (`hdr-ops:379`, `anlam-02:118`) | Kaplamanın saydamlığını ayarlar; alfa `0xAA` (`hdr-ops:379`) | `overlay_id`, `alpha` | `prs` 58 kez; ilk `game_credits:64`; beyaz düzlem `0xD0` (`:6583`); liste kutusu `0x60` (`:10256`); ayrıca `module_scripts.py` 10 | `o.alpha = N` (`0..255`; `ui.uw:59-60,324`; `golden-overlay:22`) | **HAYIR** — açık [DENEY] kaydı yok |
| `overlay_set_hilight_color`; `ui.hilight_color` (`hdr-ops:380`, `anlam-02:119`) | Vurgu rengini ayarlar; RGB `0xRRGGBB` | `overlay_id`, `color` | `prs` 5 kez; `multiplayer_team_select:3194,3198,3222,3229`; `multiplayer_escape_menu:7700` | `o.hilight_color = #RRGGBB` (`ui.uw:325`; `screens.rs:213`; `golden-overlay:40`; `expected.ops:438`) | **HAYIR** |
| `overlay_set_hilight_alpha`; `ui.hilight_alpha` (`hdr-ops:381`, `anlam-02:120`) | Vurgu saydamlığını ayarlar; alfa `0xAA` | `overlay_id`, `alpha` | **0** (kitin tümünde) | `o.hilight_alpha = N` (`ui.uw:325`; `screens.rs:214`; `golden-overlay:41`) | **HAYIR** |
| `overlay_set_size`; `ui.size` (`hdr-ops:382`, `anlam-02:121`) | Kapalamanın boyutunu konumun x/y'sinden alır | `overlay_id`, `position_no` | `prs` 336 kez; ilk `game_credits:67`; beyaz düzlem `16500` (`:6589-6591`, ekran birimi başına 50 → 330 birim, `KNOW:27`) | `o.size = (w, h)` (`ui.uw:8-10,324`; UW sayıları ×1000 → `expected.ops:393-395`, panel `:22-32`) | **KISMİ** — yalnız beyaz düzlem/çubuk ölçüsü [DENEY 2026-11-22] (`KNOW:22-25,27`); yazı/bileşen ölçekleri kanıtsız |
| `overlay_set_position`; `ui.position` (`hdr-ops:383`, `anlam-02:122`) | Kapalamanın konumunu konumun x/y'sinden alır | `overlay_id`, `position_no` | `prs` 599 kez; ilk `game_credits:70`; `game_multiplayer_admin_panel:1924-1926`; ayrıca `module_scripts.py` 45 | `o.position = (x, y)` (`ui.uw:9,324`; `expected.ops:18-21`; `screens.rs:55-73`) | **EVET** — HUD sol altta [DENEY 2026-11-22] (`KNOW:22-25`); `start_probe` yazı konumları (`KNOW:55`) |
| `overlay_set_val`; `ui.val` (`hdr-ops:384`, `anlam-02:123`) | Kaplamanın değerini ayarlar; açıklama: kaydırıcı, açılır düğme, onay kutusu (`hdr-ops:384`) | `overlay_id`, `value` | `prs` 186 kez; ilk `game_custom_battle_designer:405` (combo); slider `:671`; slider `:818`; checkbox `:1944`; liste kutusu `:10257`; sayı kutusu `:2181`; ayrıca `module_scripts.py` 23 | `o.val = v` (`ui.uw:163-165,324`; `screens.rs:228,241,256`) | **HAYIR** |
| `overlay_set_boundaries`; `ui.boundaries` (`hdr-ops:385`, `anlam-02:124`) | Alt/üst sınırı ayarlar | `overlay_id`, `min_value`, `max_value` | `prs` 2 kez; `game_custom_battle_designer:817,833` (slider `0,100` iken `1000,75000`; anlam testte) | `o.boundaries(min,max)` (`ui.uw:325`; `screens.rs:227`; `ui_probe:47`) | **HAYIR** |
| `overlay_set_area_size`; `ui.area_size` (`hdr-ops:386`, `anlam-02:125`) | Alan boyutunu konumun x/y'sinden alır | `overlay_id`, `position_no` | `prs` 18 kez; ilk `game_custom_battle_designer:456` (`360×130`); `game_multiplayer_admin_panel:1929` (`640×520`); `multiplayer_team_select:3173` (`405×500`) | `o.area_size = (w, h)` (`ui.uw:325,461-471`; `screens.rs:278-281`) | **HAYIR** |
| `overlay_set_mesh_rotation`; `ui.mesh_rotation` (`hdr-ops:387`, `anlam-02:126`) | Mesh dönüşünü konumun x/y/z'sinden alır | `overlay_id`, `position_no` | `prs` 0; kitin tümünde 1 kez `module_scripts.py:30428` | `o.mesh_rotation = (x, y, z)` (`ui.uw:325`; `screens.rs:275`; `ui_probe:111`) | **HAYIR** |
| `overlay_add_item`; `ui.add_item` (`hdr-ops:388`, `anlam-02:127`) | Combo/liste kutusuna öğe ekler (`hdr-ops:388`) | `overlay_id`, `string_id` | `prs` 54 kez; ilk `game_custom_battle_designer:402`; `battle:10229` (liste kutusu); ayrıca `module_scripts.py` 3 | `o.add_item("…")` (`ui.uw:327,370; golden-overlay:58,61,71`) | **HAYIR** |
| `overlay_animate_to_color`; `ui.animate_to_color` (`hdr-ops:389`, `anlam-02:128`) | Rengi süre boyunca hedef renge yumuşatır; süre 1/1000 s; alfa kullanılmaz | `overlay_id`, `duration-in-1/1000-seconds`, `color` | `prs` 72 kez; ilk `battle:11308` (`mouse_enter_leave` `:11301` giriş `:11307` beyaz / `:11313` 0) | `o.animate_to_color(ms, #RRGGBB)` (`ui.uw:327`; `screens.rs:219`; `golden-overlay:43`; `ui_probe:157`) | **HAYIR** |
| `overlay_animate_to_alpha`; `ui.animate_to_alpha` (`hdr-ops:390`, `anlam-02:129`) | Saydamlığı süre boyunca değiştirir; yalnız alfa kullanılır | `overlay_id`, `duration-in-1/1000-seconds`, `color` | `prs` 121 kez; ilk `game_credits:71` (`1000, 0xFF`); `:76` (`1000, 0x00`); ayrıca `module_scripts.py` 18 | `o.animate_to_alpha(ms, alpha)` (`ui.uw:327`; `screens.rs:220`; `golden-overlay:44`) | **HAYIR** |
| `overlay_animate_to_highlight_color`; `ui.animate_to_highlight_color` (`hdr-ops:391`, `anlam-02:130`) | Vurgu rengini süre boyunca değiştirir; alfa kullanılmaz | `overlay_id`, `duration-in-1/1000-seconds`, `color` | **0** (kitin tümünde) | `o.animate_to_highlight_color(ms, #RRGGBB)` (`ui.uw:327-328`; `screens.rs:221`; `golden-overlay:45`) | **HAYIR** |
| `overlay_animate_to_highlight_alpha`; `ui.animate_to_highlight_alpha` (`hdr-ops:392`, `anlam-02:131`) | Vurgu saydamlığını süre boyunca değiştirir; yalnız alfa | `overlay_id`, `duration-in-1/1000-seconds`, `color` | **0** (kitin tümünde) | `o.animate_to_highlight_alpha(ms, alpha)` (`ui.uw:327-328`; `screens.rs:222`; `golden-overlay:46`) | **HAYIR** |
| `overlay_animate_to_size`; `ui.animate_to_size` (`hdr-ops:393`, `anlam-02:132`) | Boyutu süre boyunca hedefe taşır | `overlay_id`, `duration-in-1/1000-seconds`, `position_no` | **0** etkin (yalnız yorumlu `#(overlay_animate_to_size, …)` `coop_assign_drop_to_group_member:13285`) | `o.animate_to_size(ms, (w, h))` (`ui.uw:328`; `screens.rs:223`; `golden-overlay:47`) | **HAYIR** |
| `overlay_animate_to_position`; `ui.animate_to_position` (`hdr-ops:394`, `anlam-02:133`) | Konumu süre boyunca hedefe taşır | `overlay_id`, `duration-in-1/1000-seconds`, `position_no` | `prs` 2 kez; `game_credits:270` (`70000ms`, y `-4800`→`760`); `coop_assign_drop_to_group_member:13278` (`400ms`) | `o.animate_to_position(ms, (x, y))` (`ui.uw:328`; `screens.rs:224`; `golden-overlay:48`) | **HAYIR** |
| `set_container_overlay`; `game.container_overlay` (`hdr-ops:404`, `anlam-02:141`) | Yeni kaplamaların bağlanacağı kapsayıcıyı seçer; `-1` sıfırlar | `overlay_id` | `prs` 16 kez; ilk `game_multiplayer_admin_panel:1930`; sıfırlama `:2729`; `multiplayer_team_select:3174`; `multiplayer_stats_chart:6382`; `multiplayer_stats_chart_deathmatch:7033` | `game.container_overlay = alan` / `= none` (`ui.uw:320-321,463-464`; `golden-overlay:75-79`; `screens.rs:283-287`) | **HAYIR** |
| `overlay_get_position`; `ui.position` (`hdr-ops:405`, `anlam-02:142`) | Kaplamanın konumunu bir konuma yazar (tek okuyucu; `maden-ui:46-49`) | `destination` (pos), `overlay_id` | `prs` 1 kez: `multiplayer_item_select:4475` (hedef overlay'in konumu item detay için) | `let p = o.position` (geri okuma; `ui.uw:324`; `golden-overlay:49`; `expected.ops:456-457`) | **HAYIR** |
| `overlay_set_display`; `ui.display` (`hdr-ops:406`, `anlam-02:143`) | Kaplamayı gösterir/gizler (`1` göster, `0` gizle) | `overlay_id`, `value` (bool) | `prs` 41 kez; ilk `multiplayer_flag_projection_display:5919-5922`; aç/kapa `:5970-5973` | `o.display = 1/0` ya da `ui.show(p, on)` (`ui.uw:108-112,324`; `golden-overlay:90`) | **HAYIR** |
| `overlay_obtain_focus`; `ui.obtain_focus` (`hdr-ops:408`, `anlam-02:145`) | Kaplamanın klavye odağını almasını sağlar; başlık: yalnız yazı kutuları | `overlay_id` | **0** (kitin tümünde çağrı yok); modlarda yazı kutusundan hemen sonra çağrılır (`maden-ui:77-79`) | `o.obtain_focus()` (`ui.uw:327`; `screens.rs:247`; `golden-overlay:65`) | **HAYIR** |
| `overlay_set_tooltip`; `ui.tooltip` (`hdr-ops:410`, `anlam-02:146`) | Kaplamanın ipucu yazısını ayarlar | `overlay_id`, `string_id` | `prs` 11 kez; ilk `multiplayer_item_select:4208`; `:4295` (s0 ile dinamik) | `o.tooltip = "…"` (`ui.uw:326`; `golden-overlay:42`; `expected.ops:441`) | **HAYIR** |
| `overlay_set_container_overlay`; `ui.container_overlay` (`hdr-ops:411`, `anlam-02:147`) | Bir kaplamanın kapsayıcısını değiştirir; `-1` sıfırlar | `overlay_id`, `container_overlay_id` | **0** (kitin tümünde çağrı yok); modlarda mevcut overlay'i kapsayıcıya taşımak için (`maden-ui:62-65`) | `child.container_overlay = alan` (`ui.uw:326,465`; `golden-overlay:79`) | **HAYIR** |
| `overlay_set_additional_render_height`; `ui.additional_render_height` (`hdr-ops:412`, `anlam-02:148`) | Kaplamaya ek çizim yüksekliği verir; birim başlıkta yazmıyor (`anlam-02:148`) | `overlay_id`, `height_adder` | **0** (kitin tümünde) | `o.additional_render_height = N` (`ui.uw:326`; `screens.rs:217`; `golden-overlay:30`) | **HAYIR** |
| `overlay_set_material`; `ui.material` (`hdr-ops:413`, `anlam-02:149`) | Kaplamanın materyalini ayarlar; anlam notu: string no/kimlik belirsiz, kitte kullanılmıyor (`anlam-02:149`) | `overlay_id`, `string_no` | **0** (kitin tümünde) | `o.material = "…"` (`ui.uw:325`; `golden-overlay:29`; `expected.ops:403` string yazmacına iner) | **HAYIR** |

### 3.4 Eşya/nesne ayrıntıları (4)

`show_object_details_overlay` `hdr-ops:415`'te bu grubun üstündedir; 3 eşya işlemi `hdr-ops:417-419`'dadır.
UW'de hepsi doğrudan kit sözcüğüdür (`ui.uw:329`; `crates/uw_core/tests/golden/misc3_ext/input.uw:99-102`).

| İşlem (native; easy) | Ne yapar | Parametreler (kit) | Native kullanımı (sunum:satır; toplam) | UW karşılığı (std/ui.uw ya da söz) | Oyunda kanıtlı mı |
|---|---|---|---|---|---|
| `show_object_details_overlay`; `ui.show_object_details` (`hdr-ops:415`, `anlam-02:150`) | Nesne ayrıntılarını gösterir/gizler (`0` gizle, `1` göster); bağlam görev (`anlam-02:150`) | `value` (bool) | `prs` **0**; kitin tümünde 4 kez `module_mission_templates.py:4423,4429,4437` (ve bir çağrı daha) | `ui.show_object_details(0\|1)` (`ui.uw:329`; `golden-overlay:89`; `expected.ops:701`) | **HAYIR** |
| `show_item_details`; `ui.show_item_details` (`hdr-ops:417`, `anlam-02:151`) | Bir eşyanın ayrıntı penceresini gösterir; `price_multiplier` yüzde | `item_id`, `position_no`, `price_multiplier` | `prs` 2 kez; `multiplayer_item_select:4480,4486` (konum `overlay_get_position` `:4475`'ten) | `ui.show_item_details(item, pos, fiyat)` (`misc3_ext/input.uw:101`) | **HAYIR** |
| `close_item_details`; `ui.close_item_details` (`hdr-ops:418`, `anlam-02:152`) | Eşya ayrıntı penceresini kapatır; parametresiz | Yok | `prs` 4 kez; `multiplayer_item_select:3559,4566,5099`; `coop_assign_drop_to_group_member:13450` | `ui.close_item_details()` (`misc3_ext/input.uw:99`) | **HAYIR** |
| `show_item_details_with_modifier`; `ui.show_item_details_with_modifier` (`hdr-ops:419`, `anlam-02:153`) | Değiştiricili eşyanın ayrıntısını gösterir; `price_multiplier` yüzde | `item_id`, `item_modifier`, `position_no`, `price_multiplier` | **0** (kitin tümünde) | `ui.show_item_details_with_modifier(item, modifier, pos, fiyat)` (`misc3_ext/input.uw:102`) | **HAYIR** |

### 3.5 Yardımcı girdi, konum ve tableau işlemleri

Bunlar 52'lik sayıya dahil değildir; arayüzle birlikte kullanılan motor işlemleridir.

| İşlem (native; easy) | Ne yapar | Parametreler | Native kullanımı (satır; toplam) | UW karşılığı | Oyunda kanıtlı mı |
|---|---|---|---|---|---|
| `key_clicked`; `key.clicked` (`hdr-ops:71`) | Tuş tam o karede tıklandı mı (koşul) | `key_id` | `prs` 21 kez; ilk `game_credits:56` (run içinde Esc/Enter/Space vb.); `game_custom_battle_designer:1673,1676`; `game_multiplayer_admin_panel:2963` | Ekran içinde `key.pressed(escape)` → `key_clicked` (`expected.ops:716`; `screens.rs:32`); ayrıca üst düzey `on key.pressed(q)` sentetik dağıtıcısı (`items.rs:2550-2551`) | **EVET** — [DENEY 2026-12-06] `start_probe` Ekranı Esc ile kapandı (`KNOW:55`); [DENEY 2026-11-29b-f] tek oyunculu görevde Esc (`KNOW:76`) |
| `key_is_down`; `key.is_down` (`hdr-ops:70`) | Tuş şu anda basılı mı (koşul) | `key_id` | `prs` **0**; kitin tümünde presentation içinde yok | `key.is_down(...)` doğrudan koşul sözü (`kit-meta/easy/ops.json` entry `key.is_down`) | **HAYIR** |
| `game_key_clicked`; `game.key_clicked` (`hdr-ops:73`) | Oyun tuş eşlemesi o karede tıklandı mı | `game_key_id` | `prs` 3 kez; `battle:11445,11454,11461` | doğrudan koşul sözü (`kit-meta/easy/ops.json` entry `game.key_clicked`) | **HAYIR** |
| `game_key_is_down`; `game.key_is_down` (`hdr-ops:72`) | Oyun tuş eşlemesi basılı mı | `game_key_id` | `prs` **0** | doğrudan koşul sözü (`kit-meta/easy/ops.json` entry `game.key_is_down`) | **HAYIR** |
| `mouse_get_position`; `pos.mouse_get` (`hdr-ops:74`) | Fare x/y'sini verilen konuma yazar | `position_no` | `prs` 1 kez: `battle:11183` (harita düzlemi testi; ardından `set_fixed_point_multiplier, 1000` `:11184`, x/y okuma `:11185-11186`) | `pos.mouse_get(pos)` (kit sözü; `misc3_ext` golden kapsamı) | **HAYIR** |
| `mouse_get_world_projection`; `mouse.world_projection` (`hdr-ops:357`) | Kamera konumu + farenin dünya izdüşümü | `position_no_1`, `position_no_2` | **0** (kitin tümünde) | `mouse.world_projection` (kit sözü; `ops.json` entry; `crates/uw_core/tests/tuples.rs:123` sözdizimi) | **HAYIR** |
| `position_get_screen_projection`; `pos.screen_projection` (`hdr-ops:356`) | Dünya konumunun ekran izdüşümü | `position_no_1` (hedef), `position_no_2` | `prs` 11 kez; ilk `multiplayer_flag_projection_display:5950` (bayrak işareti dünya üstünde; `run` içinde), `:5982,6001`; `multiplayer_flag_projection_display_bt:6094,6108` | `pos.screen_projection` (kit sözü; golden `misc3_ext` kapsamı) | **HAYIR** |
| `set_fixed_point_multiplier`; `game.fixed_point_multiplier` (`hdr-ops:1177-1179`) | Sabit nokta çarpanını ayarlar; varsayılan 1 | `value` | `prs` 56 kez; ilk `game_credits:46`; her `load` başında `1000` (`game_custom_battle_designer:368`, `game_multiplayer_admin_panel:1745`); ayrıca görev 14, betik 36 vb. | UW sayı/konum bağlamında kendisi `set_fixed_point_multiplier 1000` yayar (`expr.rs:528-533`; `tuple.rs:460-461`; `kit.rs:695-711`; `expected.ops:18-21`); doğrudan `set_fixed_point_multiplier` `ms {}` kaçışında serbest (`crates/uw_core/src/lower/ms.rs:12`) | **KISMİ** — [DENEY 2026-11-22] HUD koordinatları doğru (`KNOW:22-25,27`); ham çarpan taşması `tuzak-2:10`'da uyarı, ayrı oyun kaydı yok |
| `set_game_menu_tableau_mesh`; `game.game_menu_tableau_mesh` (`hdr-ops:1076-1077`) | Oyun menüsünde çizilecek tableau mesh'ini belirler; bağlam menü | `tableau_material_id`, `value`, `position_register_no` | `prs` **0**; `module_game_menus.py` 21 kez (`:12590,12618,12680` ör.) | `game.game_menu_tableau_mesh(...)` (kit sözü; golden `menu_tableau_mesh/input.uw:4`) | **HAYIR** |
| `cur_tableau_add_tableau_mesh`; `cursor.tableau_add_tableau_mesh` (`hdr-ops:1021`) | Çizilmekte olan tableau'ya başka tableau materyalinin mesh'ini ekler | `tableau_material_id`, `value`, `position_register_no` | `prs` **0**; `module_tableau_materials.py` 14 kez (`:39,41,57` ör.) | `cursor.tableau_add_tableau_mesh(...)` (kit sözü; golden `game_misc_ext` kapsamı); tableau çizim ailesi `ui.uw:331-332`'de bilinçli olarak dışarıda | **HAYIR** |

`cursor.*` ailesinin diğer üyeleri (`cur_tableau_add_mesh`, `cur_tableau_add_troop`, ışık/kamera vb.) `hdr-ops:1022-1046`
ve `kit-meta/easy/ops.json` içindedir; hepsi overlay oluşturmaz (`ui.uw:331-332`) ve `module_tableau_materials.py` /
`module_items.py` gibi kayıtlarda kullanılır. Bu envanterin konusu dışındadır.

## 4. Bileşen türleri, animasyon, girdi, çoklu sunum, koordinat ve sınırlar

### (a) Bileşen türleri

| Bileşen | Motor işlemi / Native örneği | UW karşılığı (std/ui.uw / söz) | Oyunda kanıt | Bilinen sınır / not |
|---|---|---|---|---|
| Metin | `create_text_overlay` 355; `game_credits:62`; `name_kingdom:8591` | `ui.text` / `ui.text_at` (`ui.uw:94`); `o.text = "…"` (`ui.uw:324`); tablo hücresi `table_row` (`ui.uw:150`) | **EVET** — `start_probe` (`KNOW:55`), `^` satır sonu ve renk (`KNOW:80`), C-ui (`CHECK:254`) | Yazı bayrakları `hdr-pres:9-17`; bayrakların görünür etkisi ve ölçek sınırları kanıtsız (§4(f)) |
| Düğme | `create_button_overlay` 72; `game_profile_banner_selection:287`; tıklama `name_kingdom:8610,8617-8623` | `ui.button` / `ui.button_at` (`ui.uw:102`); karşılaştırma `on event_state_change(o)` (`ui.uw:165-166`) | **HAYIR** | Eski gözlem: hesap makinesi düğmeleri ara sıra takılıyor (`CHECK:264`); temiz [DENEY] yok |
| Düğme (oyun stili) | `create_game_button_overlay` 3; `game_custom_battle_designer:536,848,853` | `ui.game_button` / `ui.game_button_at` (`ui.uw:421`) | **HAYIR** | 3. bayrak parametresi isteğe bağlı (`anlam-02:136`) |
| Düğme (oyun içi) | `create_in_game_button_overlay` 3; `multiplayer_item_select:3760,3766,3824` | `ui.in_game_button` / `ui.in_game_button_at` (`ui.uw:429`) | **HAYIR** | 3. bayrak parametresi isteğe bağlı (`anlam-02:137`); widget galerisi bunu Close düğmesi yapar (`ui_probe:139`) |
| Resim / mesh | `create_mesh_overlay` 95; `game_custom_battle_designer:507`; beyaz düzlem `multiplayer_stats_chart:6581`; item mesh `multiplayer_item_select:3568`; tableau mesh `game_custom_battle_designer:408` | `ui.mesh` / `ui.mesh_at` (`ui.uw:336`); `ui.panel` (`ui.uw:7`); `ui.mesh_with_item_id` (`ui.uw:437`); `ui.mesh_with_tableau_material` (`ui.uw:446`) | **EVET** yalnız beyaz düzlem/panel [DENEY 2026-11-22] (`KNOW:22-25,27`); tableau portre **KISMİ** (`KNOW:80`); item mesh **HAYIR** | Beyaz düzlemde boyut 1 = ekran biriminin 1/50'si (`KNOW:27`; `ui.uw:6`); 3B görevde kayıt arka planı `mesh_load_window` tuzağı (`KNOW:108`) |
| Resimli düğme | `create_image_button_overlay` 46; `game_profile_banner_selection:313`; `multiplayer_item_select:3567`; tableau'lu `custom_banner:8757` | `ui.image_button` / `ui.image_button_at` (`ui.uw:345`); `ui.image_button_with_tableau_material` / `ui.image_button_tableau_at` (`ui.uw:455`) | **HAYIR** | İki mesh: normal + basılı (`hdr-ops:370`; `anlam-02:109`); vurgu rengi `overlay_set_hilight_color` 5 Native çağrısı (`multiplayer_team_select:3194` vb.) |
| Onay kutusu | `create_check_box_overlay` 22; `game_multiplayer_admin_panel:1938`; val `:1944` | `ui.check_box(off,on)` / `ui.checkbox(x,y,label,checked)` / `ui.settings_toggle` (`ui.uw:167,234`); değişim `trigger.param_2` (`ui.uw:165-166`) | **HAYIR** | Native 22/22 çağrıda `mesh_checkbox_off/on` (`anlam-02:114`); başlangıç değeri `overlay_set_val` (`prs:1944`) |
| Kaydırıcı | `create_slider_overlay` 12; `game_custom_battle_designer:670`; val `:671`; boundaries `:817,833`; boyut `900×1000` `:672-674` | Etkileşimli: `ui.slider(min,max)` / `ui.interactive_slider_at` (`ui.uw:186,354`); görüntü: `ui.slider_at` / `ui.settings_slider` (`ui.uw:190,250`) | **HAYIR** | Değişen değer `trigger.param_2` (`ui.uw:165,187,325`); Native `create(0,100)` ardından `boundaries(1000,75000)` (`prs:816-818,832-834`) — sınır birimi/semantiği başlıkta açıklanmıyor, deney gerekir |
| Açılır liste (combo) | `create_combo_button_overlay` 10; `game_multiplayer_admin_panel:2028`; `create_combo_label_overlay` 8; `game_custom_battle_designer:393`; öğe `overlay_add_item` 54 (`:402`); seçim `overlay_set_val` (`:405`); olay `:866-869,876-879` | `ui.combo_button` / `ui.combo_button_at` (`ui.uw:370`); `ui.combo_label` / `ui.combo_label_at` (`ui.uw:378`); `o.add_item`, `o.val`, `trigger.param_2` (`ui.uw:326-327,370,378`) | **HAYIR** — `ui_probe` açıldı, açılır liste gri (`CHECK:233`) | Native harita listesi >12 olunca `combo_label`, değilse `combo_button` seçer (`prs:2024-2029`); ikisi arasındaki motor farkı başlıkta yok, deney gerekir |
| Liste kutusu | `create_listbox_overlay` 4; `battle:10224-10227` (`"str_space",0`); `add_item` `:10229`; boyut `600×600` `:10247-10249`; alfa `0x60` `:10256`; seçim `:10257`; okuma `:11103-11110` | Ham: `ui.listbox(" ",0)` / `ui.listbox_at` (`ui.uw:412`); seçim bileşeni: `ui.list_view(x,y)` boyut `(0.6,0.6)` (`ui.uw:501-506`); `add_item`, `val`, `trigger.param_2` | **HAYIR** | Native yalnız `battle` dört kutu (`prs:10224-10227`); seçim 0 tabanlı, ekleme sırası (`ui.uw:480-494`); satır yüksekliği/kutu ölçüsü başlıkta yok (`ui.uw:489-491`) |
| Kaydırılır alan (scrollable) | `create_text_overlay ... tf_scrollable` (`game_multiplayer_admin_panel:1923`), konum `:1924-1926`, `overlay_set_area_size 640×520` `:1927-1929`, `set_container_overlay` `:1930`, sıfırlama `-1` `:2729`; stil-2 `multiplayer_team_select:3167-3174` (alan `405×500`); `tf_scrollable` `game_custom_battle_designer:447-456` (alan `360×130`) | `ui.scrollable_at(x,y,w,h)` (`ui.uw:466-471`; `text.flag.scrollable`); çocuklar `game.container_overlay = alan` / `= none` ya da `child.container_overlay` (`ui.uw:463-465`); programla kaydırma konumu ayarlayan op yok (sağ sütun) | **HAYIR** | Kaydırma konumunu programla ayarlayan bir op `hdr-ops:363-419`'da yok; `tf_scrollable_style_2` (`hdr-pres:17`) Native'de 14 kez sayıldı, UW bayrağı `text.flag.scrollable_style_2` var (`constants.json:22159`), kullanımı kanıtsız; kapsayıcı kalıcıdır, `-1`/none ile kapatılmalı (`maden-ui:58-65`) |
| Metin girişi | `create_simple_text_box_overlay` 4: `game_multiplayer_admin_panel:1972,1992,2006`, `name_kingdom:8596`; ön yazı `overlay_set_text` `:1976,8603`; içerik `s0` → `name_kingdom:8619-8620`, `admin_panel:2788-2789`; `create_text_box_overlay` Native **0** | `ui.simple_text_box` / `simple_text_box_at` (`ui.uw:394`); `ui.text_box` / `text_box_at` (`ui.uw:386`); `o.text = "…"`; `o.obtain_focus()` (`ui.uw:327,384-386`); `trigger.text` (s0 kopyası, `screens.rs:360-365`) | **HAYIR** — `ui_probe` yalnız görsel deneme, temiz etkileşim kaydı yok (`CHECK:233`) | Native `text_box` ve `obtain_focus` çağırmıyor; çok satırlı iddiası yalnız mod kaynağı (`maden-ui:33`); odak yalnız yazı kutularında (`hdr-ops:408`); `s0` hemen kopyalanmalı (`maden-ui:74-76`) |
| Sayı girişi | `create_number_box_overlay` 17; `game_multiplayer_admin_panel:2165,2173,2193`; val `:2181,2197`; olay değeri `param_2` genel desen `:2757-2759` | `ui.number_box(min,max)` / `ui.number_box_at` (`ui.uw:402`); `o.val`; `trigger.param_2` (`ui.uw:313,324`) | **HAYIR** | `examples/alex/features/sheet.uw:56,80` kullanır ama oyun kaydı yok; min/max sınırı ve değer formatı kanıtsız |
| İlerleme çubuğu | `create_progress_overlay` **0** Native (`hdr-ops:372`, `anlam-02:111`) | `ui.progress(min,max)` / `ui.progress_at` (`ui.uw:362`; `ui_probe:52`); `o.val = v` | **HAYIR** | Native örneği yok; değer aralığı/sınır davranışı kanıtsız; `ui.uw:360-361` "0..max" der (galeri yorumu) |
| Tablo / ızgara | Ayrı motor bileşeni yok; Native sütunları tek tek `create_text_overlay` döngüleriyle dizer (ör. `multiplayer_stats_chart:6408-6445`; kaydırılabilir kapsayıcı `:6382`); ızgara/satır oluşturan op `hdr-ops:363-419`'da yok | `ui.table_row` (`ui.uw:150`), `ui.table_header` (`ui.uw:208`), `ui.table_rule` (`ui.uw:218`), `ui.table_band` (`ui.uw:226`), `settings_*` satırları (`ui.uw:234-291`); başlık/örnek: `crates/uw_core/tests/golden/std_ui_components/input.uw` | **HAYIR** | Kaydırılan tablo yardımcısı bilinçli olarak yok (`ui.uw:131-137`; `ui.uw:497-500`); satır sayısı modcunun döngüsünde, `y` adımı örneklerde 0.033/0.05 (`ui.uw:142-143`) |

### (b) Animasyon işlemleri

Altı işlemin ortak birimi başlıkta **1/1000 saniye** (`hdr-ops:389-394`; `anlam-02:128-133`). Bu, sunum süresi
`presentation_set_duration`'ın **1/100 saniye** biriminden farklıdır (`hdr-ops:365`; `anlam-02:104`).

| İşlem | Hedef değer | Native kullanımı | UW | Oyunda kanıt |
|---|---|---|---|---|
| `overlay_animate_to_color` | RGB renk (alfa kullanılmaz; `hdr-ops:389`) | 72; ilk `battle:11308` (`mouse_enter_leave` içinde 250 ms; giriş `0` → beyaz, çıkış `1` → 0, `:11307-11316`) | `o.animate_to_color(ms, #RRGGBB)` (`ui.uw:327`; `screens.rs:219`; `golden-overlay:43`; tek kullanım `ui_probe:157`) | **HAYIR** |
| `overlay_animate_to_alpha` | Yalnız alfa; hedef `0xFF`/`0x00` | 121; ilk `game_credits:71` (`1000,0xFF`), `:76` (`1000,0x00`), `:133` (`1000,0`) | `o.animate_to_alpha(ms, alpha)` (`ui.uw:327`; `screens.rs:220`; `golden-overlay:44`) | **HAYIR** |
| `overlay_animate_to_highlight_color` | Vurgu RGB | 0 (kitin tümünde) | `o.animate_to_highlight_color(ms, #RRGGBB)` (`ui.uw:327-328`; `screens.rs:221`; `golden-overlay:45`) | **HAYIR** |
| `overlay_animate_to_highlight_alpha` | Yalnız vurgu alfası | 0 (kitin tümünde) | `o.animate_to_highlight_alpha(ms, alpha)` (`ui.uw:327-328`; `screens.rs:222`; `golden-overlay:46`) | **HAYIR** |
| `overlay_animate_to_size` | Hedef boyut (`position_no` x/y) | 0 etkin (yalnız yorumlu `#(overlay_animate_to_size, …)` `coop_assign_drop_to_group_member:13285`) | `o.animate_to_size(ms, (w,h))` (`ui.uw:328`; `screens.rs:223`; `golden-overlay:47`) | **HAYIR** |
| `overlay_animate_to_position` | Hedef konum (`position_no` x/y) | 2; `game_credits:270` (`70000ms`, y `-4800`→`760`), `coop_assign_drop_to_group_member:13278` (`400ms`) | `o.animate_to_position(ms, (x,y))` (`ui.uw:328`; `screens.rs:224`; `golden-overlay:48`) | **HAYIR** |

Mod kaydı: hover geri bildirimi `overlay_animate_to_color`/`overlay_animate_to_alpha` ile `ti_on_presentation_mouse_enter_leave`
içinde 2/17 modda (`maden-ui:37`). Native'de de renk animasyonu bu tetikte kullanılır (`prs:11301-11316`); alfa animasyonu
`game_credits` run tetiğinde fade için (`prs:71,76`); konum animasyonu credits kaydırma ve eşya hareketi için (`prs:270,13278`).
Animasyonların kesilmesi, gizli overlay'de çalışması, üst üste binmesi ve `duration=0` sonrası davranışı için [DENEY] yoktur.

### (c) Fare / klavye olayları

Beş sunum tetiği ve parametreleri §2'dedir (`hdr-trig:99-110`; `ti.json:388-441`). Özet ve UW karşılığı:

- **Tıklama:** Düğme/checkbox/slider/combo/listbox/sayı kutusu değişimleri Native'de `ti_on_presentation_event_state_change` ile
  `p1 = nesne kimliği`, `p2 = değer` olarak gelir (`game_custom_battle_designer:861-864`; `game_multiplayer_admin_panel:2757-2759`;
  checkbox val örneği `prs:1944`; liste kutusu değeri `battle:11103-11110`). UW: `on event_state_change(o)` + `trigger.param_2`.
- **Üzerine gelme/çıkma:** `ti_on_presentation_mouse_enter_leave`, `p2` 0 giriş / 1 çıkış (`hdr-trig:105-107`; `ti.json:420-431`);
  Native hover örneği `battle:11301-11316`, `game_custom_battle_designer:1649-1667`, `multiplayer_item_select:4381-4393`.
  UW: `on mouse_enter_leave(o)` (`parse.rs:1278-1279`; `ti_g3_presentation_mouse/input.uw:17-18`). Oyun kanıtı **HAYIR**.
- **Fareyle basma:** `ti_on_presentation_mouse_press`, `p2` 0 sol / 1 sağ / 2 orta (`hdr-trig:108-110`; `ti.json:432-441`);
  Native tek örnek `multiplayer_item_select:4982-4989` (sağ tık = 1). UW: `on mouse_press(o)`; oyun kanıtı **HAYIR**.
- **Tuş:** Ekran içinde `key.pressed(escape)` → `key_clicked` (`expected.ops:716`; `screens.rs:32`) ve [DENEY 2026-12-06]
  `start_probe`'ta `on run { if key.pressed(escape) { presentation.duration = 0 } }` çalıştı (`KNOW:55`; `examples/probes/start_probe/main.uw:56-58`).
  Native run tetiklerinde `key_clicked` 21 kez (`game_credits:56`, `game_custom_battle_designer:1673,1676`,
  `game_multiplayer_admin_panel:2963` vb.), `game_key_clicked` 3 kez (`battle:11445,11454,11461`); `key_is_down` ve
  `game_key_is_down` sunumlarda **0**. Üst düzey `on key.pressed(q)` görev dağıtıcısının sentetik olayıdır (`items.rs:2550-2551`).
- **Fare konumu:** `mouse_get_position` Native'de 1 kez `battle:11183` (harita tıklaması; ardından fixed point 1000 `:11184`);
  `mouse_get_world_projection` kitin tümünde **0**. UW'de kit sözü (`pos.mouse_get`, `mouse.world_projection`); `ui.uw` yardımcısı yok; oyun kanıtı **HAYIR**.
- **Esc / duraklatma:** Tek oyunculu görevde `ti_escape_pressed` motorun duraklatma menüsünü açmasını engellemiyor (`KNOW:109`);
  eski gözlemde "Ekran açıkken Esc duraklatma menüsünü de açıyor" (`CHECK:264`). `start_probe`'ta ekran Esc ile kapanırken
  (`KNOW:55`) bu menünün açılıp açılmadığı kayıtta ayrıca yazılmıyor; `prsntf_manual_end_only`'nin Esc'i yutup yutmadığı
  `docs/bilgi/motor-siniri-yollari.md:30,71-72`'de açık deney sorusudur. **Kanıtsız ve önemli.**

### (d) Aynı anda birden çok sunum

- **Kayıtların iddiası [KİT]:** `is_presentation_active` bir sunumun etkin olup olmadığını denetler (`hdr-ops:366`);
  `presentation_set_duration` "etkin sunumun" süresini ayarlar (`hdr-ops:365`); `start_presentation` ve
  `start_background_presentation` iki ayrı işlemdir; ikincisinin başlığı "yalnız oyun menülerinde" der (`hdr-ops:363-364`).
  UW `ui.uw:114-122` ve `crates/uw_core/src/lower/ui.rs:7-12` "motor aynı anda tek presentation gösterir; yeni
  `start_presentation` açık olanı kapatır" iddiasını taşır; `docs/KNOWLEDGE.md:106` aynı cümleyi kayıt gibi yazar;
  `docs/bilgi/motor-siniri-yollari.md:31` "aynı anda iki sunum yok — gerçek sınır (tek sunum), yol var: tek pencere
  yöneticisi sunum" der.
- **Oyun kaydı [DENEY]:** `examples/alex` `stamina_hud` ve `headcount_hud` iki ayrı `screen`'dir; ikisi de
  `presentation_flags = (overlay.flag.read_only, overlay.flag.manual_end_only)` taşır (`examples/alex/features/stamina.uw:9-14,20-21`;
  `examples/alex/features/headcount.uw:26-27,39-43`) ve her kare `ui.keep_alive(...)` çağırır (`ui.uw:123-127`).
  `CHECK:254` (2026-12-13, sahibi): **"alex C-ui iki ekran yazısı aynı anda (2026-12-13) — GEÇTİ: Sol altta
  Stamina ve sol üstte Friends/Foes aynı anda ve titremeden durdu."** Böylece iki `screen`'in aynı görevde birlikte
  göründüğü oyunda kanıtlanmıştır. Bu, `KNOW:106`/`ui.uw:116`/`docs/bilgi/motor-siniri-yollari.md:31`'deki "tek sunum"
  cümlesiyle **çelişir**; hangi mekanizmanın (motorun ikisini birlikte çizmesi mi, keep-alive döngüsünün sunumları
  sırayla tazelemesi mi) iki metni ayakta tuttuğu ve `is_presentation_active`'in her id için ne dediği yazılı değildir.
- **`start_background_presentation`:** kitin tümünde **0** çağrı; UW'de yalnız golden derlemesi var (`golden-overlay:122`;
  `expected.ops:346`); `CHECK:228` deney bekleyenler listesinde adıyla geçer. Menüde arka plan + ön plan sunumu birlikte
  çalışır mı, `presentation_set_duration=0` hangisini kapatır — **kanıtsız**.
- **Kalıcılık/silme:** Sunum süresi dolunca veya kendini kapatınca biter; overlay'leri öldüren ayrı bir yok etme op'u yoktur
  (`maden-ui:66-69`); tam ekran UI (log penceresi, istatistik sekmeleri) çalışan sunumları öldürebilir ve yeniden
  `start_presentation` gerekir (`maden-ui:84-87`). UW'de bunun için `ui.keep_alive` (`ui.uw:114-127`) ve
  `game.is_presentation_active` koşulu kullanılır; C-ui PASS bu bekçinin iki HUD'u ayakta tuttuğunu gösterir (`CHECK:254`).
- **Sonuç:** Tek sunum modeli varsayımı `ui.uw:116`, `crates/uw_core/src/lower/ui.rs:8-11`, `KNOW:106`, `docs/bilgi/motor-siniri-yollari.md:31`'de hâlâ
  yazılıyken C-ui PASS iki ekranın birlikte durduğunu söyler; bu çelişki kapanmadı, §5'te 1. sıradadır.

### (e) Ekran çözünürlüğü ve koordinat sistemi

- **Native sabit nokta:** Sunum `load` tetikleri `set_fixed_point_multiplier, 1000` ile başlar (`game_credits:46` run içinde,
  `game_custom_battle_designer:368`, `game_multiplayer_admin_panel:1745`, `multiplayer_welcome_message:2971`,
  `battle:9798`, `sliders:11473`); `prs` içinde 56 kullanım vardır. Uyarı [KİT]: çarpan global bir ayardır; bir tetikte
  değiştirip geri almamak sonraki koordinatları bozar (`tuzak-2:10`). UW, konum demeti ve sabit noktalı okuyucularda
  `set_fixed_point_multiplier 1000`'i kendisi yayar (`expr.rs:528-533`; `tuple.rs:460-461`; `kit.rs:695-711`;
  `expected.ops:18-21`); ham `set_fixed_point_multiplier` yalnız `ms {}` kaçışında serbesttir (`crates/uw_core/src/lower/ms.rs:12`).
- **Ekran birimi [DENEY 2026-11-22]:** Presentation ekranı **x 0..1000, y 0..750 (tepe 750)**; UW `screen` birimleri
  `x 0..1, y 0..0.75` olarak yazılır (`ui.uw:3`; `CORE-v0:141`), derleyici bileşenleri ×1000 sabit noktaya çevirir
  (`screens.rs:55-73`; `expected.ops:18-21`). `CHECKUP`/`KNOWLEDGE`: `KNOW:22-25,27`. (Mod madenciliği belgesi
  `maden-ui:54-57` y-oranını "0..1000" diye genelleştirir; bu, Native `KNOW:27` ölçü kaydıyla uyuşmaz — bu belgede
  ölçü kaydı `0..1000 × 0..750` esastır.)
- **Beyaz düzlem ölçüsü [DENEY 2026-11-22]:** `mesh_white_plane` boyut 1'de ekran biriminin **1/50**'sidir
  (`KNOW:27`; `ui.uw:6`). `ui.panel(x1,y1,x2,y2)` bu yüzden boyutu `((x2-x1)*50, (y2-y1)*50)` yazar (`ui.uw:7-12`);
  derleyici bu sayıları ×1000 yapar (`expected.ops:22-32`: `ui.panel(0.05,0.04,0.95,0.72)` → 0.9×50×1000 = 45000). Native karşılığı:
  `multiplayer_stats_chart:6589-6591` `16500` boyut → 330 birim (`KNOW:27`). Panel/çubuk için [DENEY 2026-11-22]
  doğru çıktı; ancak `std/ui.uw` ile oyun tekrarı `ROADMAP:537`'de "A-1 çubuk sınavının oyun tekrarı açık" notundadır.
- **Ölçek/çözünürlük:** Mod belgesi "koordinatlar ekran uzayıdır; boyutlar piksel değildir, çözünürlükle ölçeklenir"
  der (`maden-ui:54-55`). `KNOWLEDGE`/`CHECKUP`'ta farklı çözünürlük, en-boy oranı, tam ekran/pencere, 4:3/16:9
  karşılaştırması yapan bir [DENEY] kaydı **yoktur**; 2026-11-22 kaydı tek bir Alex koşusudur (`KNOW:22-25,27`).
  Sabit nokta 1000 / y 0..750 / 1/50 kuralının başka çözünürlükte nasıl göründüğü **kanıtsız ve önemlidir**.
- **Yön ve konum örnekleri:** Native `game_multiplayer_admin_panel` kapsayıcısı `(59,50)`, alan `640×520`
  (`prs:1924-1929`); `game_custom_battle_designer` kaydırılır yazı `(320,560)`, alan `360×130` (`prs:451-456`);
  `game_credits` yazıları `(500,375)` / `(250,485)` gibi konumlarda (`prs:201-203,220-222`); UW `ui.uw:3` "y 0..0.75 up"
  der ve `ui.bottom_left` `y=0.02`, `ui.top_left` `y=0.75-0.02-h` döndürür (`ui.uw:22-56`). `ui_probe` açıldığında
  yazılar/düğmeler üst üste bindi ve açılır liste gri çıktı (`CHECK:233`) — yerleşim/ölçü matematiği için uyarı işaretidir.
- **Konum okuma/yazma:** `overlay_set_position/size/area_size` bir `position_no`'nun x/y'sini kullanır (`hdr-ops:382-386`);
  UW `(x,y)` demeti bir konum kaydına ×1000 yazılır (`expr.rs:528-533`; `screens.rs:55-73`). `overlay_get_position` tek
  okuyucudur (`maden-ui:46-49`; `prs:4475`); UW'de `let p = o.position` ile okunur (`golden-overlay:49`; `expected.ops:456-457`).
  Dünya üstü işaret için `position_get_screen_projection` Native'de 11 kez `prs` içinde kullanılır (`multiplayer_flag_projection_display:5950`
  ve `multiplayer_flag_projection_display_bt:6094` vb.); UW'de kit sözü vardır, oyun kanıtı **HAYIR**.

### (f) Yazı tipi, boyut, renk ve saydamlık sınırları

- **Yazı tipi ailesi:** Kitin 1.060 işlemi arasında `font` geçen işlem yoktur (`kit-meta/easy/ops.json` içinde `font`
  eşleşmesi 0; `hdr-ops`'ta yalnız 3. satırdaki "cfontains" yazım hatası). Yani font ailesi seçen bir motor işlemi
  listelenemez; yazı görünümü için yalnız bayraklar ve ölçek vardır. (Font ailesi değiştirmenin motorda başka yolu
  olup olmadığı bu envanterin kapsamı dışında ve kanıtsızdır.)
- **Yazı bayrakları [KİT]:** `tf_left_align=0x4`, `tf_right_align=0x8`, `tf_center_justify=0x10`, `tf_double_space=0x800`,
  `tf_vertical_align_center=0x1000`, `tf_scrollable=0x2000`, `tf_single_line=0x8000`, `tf_with_outline=0x10000`,
  `tf_scrollable_style_2=0x20000` (`hdr-pres:9-17`). Easy adlar `kit-meta/easy/constants.json:22114-22189`
  (`text.flag.center_justify`, `.with_outline`, `.scrollable`, `.scrollable_style_2`, `.single_line`, `.double_space`,
  `.vertical_align_center`, `.left_align`, `.right_align`). UW bu bayrakları `text.flag.*` olarak ham sabit geçirir
  (bit OR'unda 1000'e bölünmez; `screens.rs:344-351`); örnek kullanımlar `ui_probe:33,125,139`,
  `ui.uw:467` (`scrollable`). Native kullanım sayıları (yorum hariç): `tf_center_justify` 179 (ilk `prs:62`),
  `tf_right_align` 32 (ilk `prs:6494`), `tf_left_align` 8 (ilk `prs:3919`), `tf_double_space` 13 (ilk `prs:62`),
  `tf_vertical_align_center` 11 (ilk `prs:62`), `tf_scrollable` 5 (ilk `prs:447`; admin panel `:1923`),
  `tf_scrollable_style_2` 14 (ilk `prs:3167`), `tf_single_line` 30 (ilk `prs:370`), `tf_with_outline` 37 (ilk `prs:370`).
  Bunların görsel sonucu (özellikle `tf_scrollable_style_2`, `tf_double_space`, `tf_with_outline`, sağ/sol hizalama)
  oyunda ayrı ayrı Kanıtlanmadı.
- **Boyut:** Yazı/mesh `size` değeri bir ölçek çiftidir; UW sayıları ×1000 sabit noktaya gider (`expected.ops:393-395`:
  `size=(2.0,2.0)` → `2000`). `ui.uw:91-92` `t.size = (1.5, 1.5)`'i "150%" diye yorumlar; Native credits yazıları
  `1750` ölçeği (`prs:195-203`) ve tipik `1000` (`prs:262-264`) kullanır. Yazı boyutu ölçeğinin hangi aralıkta
  kırpıldığı/taştığı ve çözünürlükle nasıl ölçeklendiği kanıtsızdır; panel/beyaz düzlem için 1/50 kuralı `KNOW:27`'de
  doğrulanmıştır. `ui_probe` yerleşim kayması (`CHECK:233`) ölçüm/ölçek varsayımlarının sınanması gerektiğini gösterir.
- **Renk:** `overlay_set_color` RGB `0xRRGGBB` bekler (`hdr-ops:378`; `anlam-02:117`), `overlay_set_hilight_color` de
  RGB (`hdr-ops:380`). UW `#RRGGBB` sabiti 1000'e bölünmeden ham geçirilir (`screens.rs:165-177`; `items.rs:2997`).
  [DENEY]: renk değeri oyunda düzeldi (K-RENK, 5. tur 7/7, `KNOW:84`); ekran yazısının renk yolu 5. turda düzeldi
  (`KNOW:80`). Native renkler arasında 8 haneli `0xFFFFFFFF` de geçer (`prs:10239`); başlık 6 haneli RGB der — 8 haneli
  değerin nasıl yorumlandığı (alfa taşıyor mu) kanıtsızdır.
- **Saydamlık:** `overlay_set_alpha` alfa `0xAA` (`hdr-ops:379`; `anlam-02:118`); `overlay_set_hilight_alpha` da
  `0xAA` (`hdr-ops:381`; `anlam-02:120`). Native örnekleri: `0x00` (`prs:76,133`), `0x60` liste kutusu (`prs:10256`),
  `0xD0` beyaz düzlem (`prs:6583`), `0xFF` (`prs:261,197,4301`). UW `o.alpha = N` 0..255 sayısıdır; `ui.bar` arka plan
  alfasını yarıya böler (`alpha / 2`, `ui.uw:58-68`). 0 ve 255 dışı sınırların motorda kırpılıp kırpılmadığı, negatif/
  255 üstü değerin davranışı ve saydamlığın metin/mesh/düğme üzerinde ayrı ayrı etkisi için [DENEY] **yoktur**.
- **Satır sonu:** `^` metin içinde satır sonu olarak çalışır [DENEY 2026-11-29b-f] (`KNOW:80`; `examples/alex/features/story.uw:14`).
- **Satır kırılması/taşma:** Metin kutusunun veya yazının kapsayıcı dışına taşması, otomatik satır sarma, taşan yazının
  kırpılması için başlıkta/oyun kaydında veri yok; panelin içine sığdırma modcunun işi olduğu `ui.uw` örneklerinden
  görülür (`ui.uw:142-145` 0.033/0.05 adım), kanıt değildir.

## 5. (g) Kanıtsız ve önemli — deney modunun deneme listesi (öncelik sırasıyla)

Öncelik ölçütü: (1) mimariyi veya birden çok ekranı birden bağlayan yaşam döngüsü/çelişki, (2) yerleşimin her ekranda
doğru görünmesini belirleyen koordinat/ölçek, (3) veri girişi ve etkileşimli değer kanalı, (4) yüksek kullanım
sıklığındaki bileşenler ve kaydırma, (5) görsel cila/animasyon/ikincil yardımcılar. Her madde `examples/deney_ui/`
için tek tek denenebilecek bir gözlem ve "ne görülürse ne olur" ölçütü taşır; her deneyden sonra [DENEY] kaydı
`docs/KNOWLEDGE.md` + gerekirse `kit-meta/engine_hooks.toml` güncellenmelidir (otomatik oyun testi burada kural değil;
sahibin 2 dk'lık denemeleri esastır).

| # | Kanıtsız konu | Neden bu öncelikte | Deneyde aranacak somut gözlem / ölçüt | Kaynak |
|---|---|---|---|---|
| 1 | **Çoklu sunum ve yaşam döngüsü:** iki `screen` aynı anda; `start_presentation` öncekini kapatıyor mu; `presentation.duration = 0` hangisini kapatır; `is_presentation_active(A)` B açıkken ne der; `start_background_presentation` menüde ne yapar; `prsntf_read_only`/`manual_end_only` farkı | Bütün HUD + modal pencere mimarisi buna dayanır. `KNOW:106`/`ui.uw:116`/`docs/bilgi/motor-siniri-yollari.md:31` "tek sunum" derken `CHECK:254` C-ui PASS "iki ekran aynı anda titremeden durdu" der; çelişki kapanmadı. `start_background_presentation` Native'de 0 kez çağrılır ve `CHECK:228`'de denenmemiştir. | A ve B iki ayrı ekranı sırayla aç; A'nın yazısı B açıkken kayboluyor mu/titriyor mu; B kapanınca A geri geliyor mu; her ekranda `is_presentation_active(A/B)` değerini ekranda göster; menüde bir seçenekten `start_background` aç, üstüne normal sunum aç (arka plan görünür kalıyor mu, `duration=0` hangisini kapatıyor?); `prsntf_manual_end_only` ile Esc menüsü geliyor mu | `hdr-ops:363-366`; `KNOW:106`; `CHECK:254,228`; `docs/bilgi/motor-siniri-yollari.md:30-31`; `ui.uw:114-127`; `crates/uw_core/src/lower/ui.rs:7-12`; `golden-overlay:118-122` |
| 2 | **Koordinat sistemi, yön, ölçek ve yerleşim:** 0..1000×0..750; x sağa/y yukarı; `size` birimleri; `white_plane` 1/50; farklı çözünürlük/en-boy oranı; taşma/negatif koordinat | Her ekranın görünümü buna bağlı. `KNOW:22-25,27` tek bir Alex koşusunda doğruladı; `ui_probe` oyunda açıldı ama yazılar/düğmeler üst üste bindi (`CHECK:233`), bu yüzden mevcut kural setiyle yerleşim güvenilir değil. Farklı çözünürlük hiç denenmedi. | Köşelere (0,0), (0.75,0)/(1,0.75) işaret koy; 4:3 ve 16:9 (pencere/tam ekran) ve farklı çözünürlüklerde ölç; bir 0.5×0.1 panelin gerçek ekran oranını cetvelle/ekran görüntüsüyle kıyasla; yazı boyutlarını 0.5/1.0/1.5/2.0 ölçekleriyle aynı ekrana koy; ekran dışına taşan öğe kırpılıyor mu gör | `KNOW:22-25,27`; `ui.uw:3,6-12,22-56`; `hdr-ops:382-386`; `maden-ui:54-57`; `CHECK:233`; `ROADMAP:537` |
| 3 | **Metin girişi, odak ve içerik kanalı:** `simple_text_box` vs `text_box`, `obtain_focus`, ön yazı `o.text`, `trigger.text`/`s0`, odak kaybı, çok satırlı mı; **sayı kutusu** (`number_box`) min/max ve değeri | İsim yaratma, hesap makinesi, sohbet, formların girişi buna dayanır. Native `create_text_box_overlay` ve `obtain_focus`'u **0** kez çağırır; `simple_text_box` 4 kez (`prs:1972,1992,2006,8596`). `trigger.text`'in `s0`'dan kopyalandığı derleme düzeyinde (`screens.rs:360-365`), oyunda etkileşim kanıtsız. | `simple_text_box` ve `text_box`'u yan yana koy, ikisine de başlangıç yazısı ver; `obtain_focus()` çağrılanın direkt yazı alıp almadığını, ötekinin tıklanınca odaklanıp almadığını dene; yazılanı `trigger.text` ile başka overlay'e yansıt; satır sonu/backspace/uzun metin ve imleç davranışını gör; sayı kutusuna sınır dışı değer girip `param_2`'nin kırpılıp kırpılmadığını oku | `hdr-ops:374,376,401,408`; `prs:1972,2788-2789,8596,8619-8620,2165,2181`; `maden-ui:33,74-79`; `screens.rs:360-365`; `ui.uw:386,394,402`; `examples/probes/ui_probe/main.uw:73-80` |
| 4 | **Düğmeler ve tıklama:** `button` (düz), `game_button`, `in_game_button`, `image_button` normal/basılı, tableau'lu `image_button`, tıklama `event_state_change` mi `mouse_press` mi, `hilight_color`/`tooltip` | Her ekranın eylemi düğmeyle başlar. Native örnekleri bol (`button` 72, `image_button` 46) ama UW'de temiz [DENEY] yok; eski gözlem "hesap makinesi düğmeleri ara sıra takılıyor" (`CHECK:264`) ve `ui_probe` yerleşimi bozuk (`CHECK:233`). | Dört düğme türünü ve resimli düğmeyi (normal/basılı farklı mesh) aynı ekrana koy; her birine tıklayınca `event_state_change` parametrelerini ekranda yaz; hangi tetiğin geldiğini (event_state_change/mouse_press) ve tıklama bölgesinin görünen dikdörtgenle örtüştüğünü gör; `tooltip`in fare üstüne gelince görünüp görünmediğini ve `hilight_color`in etkisini gözle; hızlı ard arda tıklamada "takılma" oluyor mu | `hdr-ops:369-370,380,395,399-400,410`; `prs:287,313,536,848,3760,4208,4982`; `CHECK:264,233`; `ui.uw:102,345,421,429,455`; `golden-overlay:37-48,82-88` |
| 5 | **Kaydırıcı, onay kutusu, combo, liste kutusu ve değer kanalı:** `trigger.param_2` değerleri (0 tabanlı indeks, 0/1, kırpma), `overlay_set_val` ile başlangıç, `boundaries` (`1000,75000` gizemi), `combo_button` vs `combo_label`, `list_view`/`listbox` boyutu; `progress_at` | Ayarlar, karakter yaratma, sıralama/seçim ekranlarının çekirdeği. Native'de slider 12, checkbox 22, sayı kutusu 17, combo 10+8, listbox 4; ama UW'de tek tek kanıtlanmadı; `ui_probe`'da açılır liste gri (`CHECK:233`); `progress` Native'de 0; `overlay_set_boundaries` Native'de yalnız 2 ve semantiği başlıkta yok. | Her widget'ı tek ekrana koy: slider'ı 0..100 sürükle, `param_2`'yi ve `o.val` ile geri yazınca tutarlılığı yaz; `boundaries(1000,75000)` sonrası slider değerinin ne döndüğünü gözle; checkbox'a tıkla 0/1; combo'da 3 öğe ekle seçilen indeksi yaz; liste kutusunda 2 ve 4 öğe ile seçimi 0..3 oku, boyut/ölçek görünümünü kontrol et; sayı kutusunda `param_2`; `progress_at` val yüzdesini dolduruyor mu, max dışında ne oluyor | `hdr-ops:371-373,375,384-385,401-402,407`; `prs:670-677,816-834,1938-1944,2024-2029,10224-10257,11103-11110`; `anlam-02:110-114,123-124,138-139,144`; `ui.uw:167,190,250,354,362,370,378,402,412,501`; `CHECK:233` |
| 6 | **Kaydırılır alan (scrollable):** `tf_scrollable` / `tf_scrollable_style_2`, `area_size`, `set_container_overlay`, çocuk konumları, kırpma, tekerlek/kaydırma, `-1` sıfırlama; `listbox`'tan farkı | Uzun listeler (asker, envanter, seçenek) için tek yol; 17/17 modun kullandığı desen (`maden-ui:19`). UW'de `scrollable_at` var ama oyun kanıtı yok; `ui.uw` kaydırmalı liste yardımcısı vermeyi bilinçli reddediyor (`ui.uw:131-137,497-500`), yani davranış modcunun elinde. | İçine 20 satır metin koyulan 0.3×0.2'lik alan aç; fare tekeriyle veya sürüklemeyle içerik kayıyor mu, kapsayıcı dışına taşan kırpılıyor mu; `tf_scrollable` ve `style_2`yi yan yana kıyasla; `game.container_overlay = none` sonrası sonraki overlay dışarıda mı kalıyor; `child.container_overlay` ile sonradan taşınan çocuk doğru konumlanıyor mu | `hdr-pres:14,17`; `hdr-ops:386,404,411`; `prs:447-456,1923-1930,2729,3167-3174,6382`; `maden-ui:19,58-65`; `ui.uw:461-472` |
| 7 | **Yazı bayrakları, hizalama, boyut ve renk/saydamlık sınırları:** 9 `tf_*` bayrağının görünür etkisi, `size` ölçek aralığı, `^` dışı satır kırma, RGB doğruluğu, `0xFFFFFFFF` (8 hane) rengi, alfa 0..255 sınırı/negatif/aşım, `hilight_*` | Görsel dil (VN diyalogu, HUD, başlıklar) için gerekli; temel metin ve renk yolu dışında hiçbiri [DENEY] değil. Native 8 haneli renk de geçiyor (`prs:10239`), alfa örnekleri 0..255; font ailesi işlemi yok. | Tek ekranda her bayrağı ayrı satırda dene (sol/sağ/orta hizalama, çift boşluk, dikey ortalama, tek satır, dış çizgi, kaydırılabilir/stil-2); aynı metni 0.5/1/1.5/2 ölçekleriyle koy; kırmızı/yeşil/mavi ve `0xFFFFFFFF` benzeri 8 haneli değeri kıyasla; alfa 0, 64, 128, 255 ve 256/-1 dene; hilight renk/alfasını fareyle gör | `hdr-pres:9-20`; `hdr-ops:378-381,389-394`; `prs:62,195-203,6431-6434,6583,10239,10256`; `KNOW:80,84`; `ui.uw:91-92`; `screens.rs:165-177,344-351`; `constants.json:22114-22189` |
| 8 | **Fare olayları ve animasyon işlemleri:** `mouse_enter_leave` (0 giriş/1 çıkış), `mouse_press` (0/1/2), `mouse_get_position`, altı `animate_to_*`, süre birimi 1/1000 s, kesme/gizleme sırasında davranış, hover animasyonu | Hover geri bildirimi, sağ tık menüleri, geçiş/cinematic cilası için gerekli. Native'de `animate_to_color` 72 (`battle:11308` hover), `animate_to_alpha` 121, `animate_to_position` 2; UW'de tetikler derlenir (`ti_g3_presentation_mouse`) ama oyunda sıfır kanıt. | Bir düğmeyi `animate_to_color`/`animate_to_alpha` ile hover'da 250 ms'de renk/alfa değiştir; `mouse_enter_leave`'de `param_2` 0 mı 1 mi ekranda yaz; `mouse_press`'te sol/sağ/orta için 0/1/2 yaz; altı animasyonu tek ekranda (renk, alfa, highlight renk/alfa, boyut, konum) 400–1000 ms başlat; animasyon sırasında ikinci kez tetikle, gizle (`display=0`) ve `duration=0` ile kapat; `mouse_get_position` x/y değerlerini köşe testiyle gör (`battle:11183` sırası gibi) | `hdr-trig:105-110`; `hdr-ops:74,357,389-394`; `prs:11301-11316,71,76,270,13278,1649,4381,4982,11183`; `golden-overlay:43-48`; `screens.rs:219-224`; `ti_g3_presentation_mouse/input.uw:13-18`; `maden-ui:37` |
| 9 | **`on run` süre değeri ve zamanlama:** `trigger.param_1` gerçekten geçen ms mi; `presentation_set_duration` sıfır dışı süreler (1/100 s), otomatik kapanma, `999999` sınırı; her karede ağır iş/çağrı | Animasyon, debounce, bekleme ve otomatik kapanan pencereler buna bağlı. `ti_g3_presentation_lifecycle` yalnız derler (`input.uw:14-15`); Native `game_credits` run içinde `:cur_time` eşikleri kullanır (`prs:45,47,269-272`); tuzak notu "run içinde her kare pahalı/hatalı çağrı oyunu bozabilir" der (`tuzak-2:13`; `prs:5081-5090` yorumlu blok). | `load` anından itibaren sayacı ekrana yaz (`trigger.param_1`), 1/5/10 sn sonra okunan değeri kronometreyle kıyasla; `presentation.duration = 100` (1 sn?) ve `0` verip kapanma anını ölç; 999999'un pratikte açık kaldığını gör; run içinde birkaç overlay metni güncelleyerek FPS/donma olup olmadığını gözle | `hdr-trig:100-101`; `ti.json:397-407`; `prs:43-48,269-272,5081-5090`; `tuzak-2:13`; `ti_g3_presentation_lifecycle/input.uw:14-15`; `items.rs:239-245,267-271` |
| 10 | **Item/portre/tableau ve yan özellikler:** `mesh_with_item_id`, `mesh_with_tableau_material` (`troop_note_mesh`), `image_button_with_tableau_material`, `overlay_set_tooltip`, `hilight_color/alpha`, `mesh_rotation`, `material`, `additional_render_height`, `show_object_details`, `show_item_details`/`with_modifier`/`close_item_details` | Envanter, karakter sayfası, VN portresi ve ipucu için gerekli; çoğu Native'de 0–17 kez ve hiçbiri UW'de oyun kanıtlı değil; portre yalnız "0.35 boyutta da küçük" gözlemiyle KISMİ (`KNOW:80`). | Bir item mesh'ini (`item.practice_sword`) ve bir `troop_note_mesh` portresini farklı boyutlarda (0.35/0.55/1.0) koy, doğru ölçek/konumda çiziliyor mu gör; iki mesh'li resim düğmesinde basılı mesh ve `hilight_color` farkını gözle; `tooltip`i dene; `mesh_rotation` ile bir beyaz düzlemi 15° döndür; `material`/`additional_render_height`in görünür etkisini gözle (etkisizse not düş); envanterde bir eşyaya gelince `show_item_details` ve `close_item_details`in konum/pencere davranışını gör; `show_object_details(1/0)`u görevde dene | `hdr-ops:387-388,403,410-419`; `prs:3568,408,4208,8757,4475-4486,3559,4552,13273`; `KNOW:80`; `ui.uw:325-329,437,446,455`; `golden-overlay:28-35,40-42,89`; `misc3_ext/input.uw:99-102` |
| 11 | **Ekran içi konum izdüşümü ve fare dünyası:** `position_get_screen_projection`, `mouse.world_projection`, `overlay_get_position` geri okuma | Dünya üstü işaret/HUD (bayrak, isim levhası, hedef göstergesi) ve tıklama hedefi ölçümü için gerekli; Native `prs` içinde 11 kez (`multiplayer_flag_projection_display:5950`; `_bt:6094`), `mouse_get_world_projection` 0 kez, `overlay_get_position` 1 kez (`multiplayer_item_select:4475`). UW'de hiçbiri oyunda kanıtlı değil. | Görevde bir ajanın/nesnenin üstüne `position_get_screen_projection` ile bir metin işareti koy, kamera dönünce işaretin nesnenin üstünde kalıp kalmadığını gör; ekran dışı koordinatlarda işareti gizle (Native `:5955-5956` bant kontrolü); fareyi köşeye götürüp `pos.mouse_get` x/y'sini yaz; `let p = o.position` ile bir overlay'in konumunu okuyup tekrar yaz, kayma olmuyor mu gör | `hdr-ops:74,356-357,405`; `prs:5950-5956,6094,11183,4475`; `maden-ui:32,46-49`; `golden-overlay:49`; `expected.ops:456-457` |
| 12 | **Giriş dışı ikincil özellikler:** `set_game_menu_tableau_mesh`, `cursor.*` tableau çizimi, `set_fixed_point_multiplier` taşması, `game_key_clicked`/`key_is_down`/`game_key_is_down`, `start_background_presentation`'ın menü arka planıyla etkileşimi | En sık ihtiyaç duyulmayan ancak menü süsü/banner, özel tableau ve ileri girdi için gerekli; `set_game_menu_tableau_mesh` 21 kez menüde (`module_game_menus.py:12590`), `cur_tableau_add_tableau_mesh` 14 kez (`module_tableau_materials.py:39`), `prs`'de ikisi de 0; `mouse_get_world_projection` ve `show_item_details_with_modifier` kitin tümünde 0. | Bir menüye `game.game_menu_tableau_mesh(tableau_material..., value, pos)` ekleyip banner/portre çizildiğini gör; tablet materyalinde `cursor.tableau_add_mesh` benzeri tek çağrıyla mesh eklemeyi dene (mümkünse); `key_is_down`/`game_key_is_down`i bir görev tetiğinde basılı tutarak yokla; `game_key_clicked`in `battle:11445` gibi grup kısayollarıyla çalıştığını dene | `hdr-ops:70-73,357,417-419,1021-1046,1076-1077`; `module_game_menus.py:12590`; `module_tableau_materials.py:39`; `prs:11445`; `ui.uw:331-332`; `golden-overlay` kapsam listesi |

## 6. Kapsam notları

- **`ui_probe` durumu:** `examples/probes/ui_probe/main.uw` bütün widget türlerini (slider, progress, checkbox, sayı kutusu,
  iki metin kutusu, combo button/label, listbox, mesh, item mesh, image button, kaydırılabilir kapsayıcı, in-game button)
  derlemeye sokar (`crates/uw_core/tests/golden/overlay_full/input.uw:1-6` benzeri kapsam); oyunda açıldığında "yazılar/
  düğmeler üst üste biniyor ve açılır liste gri" kaydı vardır (`CHECK:233`; `docs/arsiv/progress-2026-12.md:266`).
  Bu bir **çalışma kanıtı değil**, yerleşim ve combo için **olumsuz/kısmi gözlem**dir.
- **Eski gözlemler:** "Hesap makinesi düğmeleri ara sıra takılıyor" (`CHECK:264`, 2026-11-29/30) ve "Ekran açıkken Esc
  duraklatma menüsünü de açıyor" (`CHECK:264`) temiz [DENEY] kaydı değildir; bu belgede yalnız uyarı olarak anılır.
- **Kanıtlanan çekirdek (özet):** `screen` açma/kapama (`start()` + `duration = 0`) [DENEY 2026-12-06] (`KNOW:55`), metin
  ve konum/renk [DENEY 2026-11-22 ve 2026-11-29b-f] (`KNOW:22-25,27,80,84`), iki HUD ekranının birlikte durması [DENEY
  2026-12-13] (`CHECK:254`), görevde `background_mesh = mesh.load_window` tuzağı [DENEY 2026-12-02] (`KNOW:108`),
  `mesh_white_plane` 1/50 ve ekran 0..1000×0..750 [DENEY 2026-11-22] (`KNOW:22-25,27`). Bunların dışındaki bütün
  bileşen/olay/animasyon iddiaları ya [KİT] ya da [DERLEM]'dir; **oyunda kanıt için `KNOWLEDGE.md`/`CHECKUP.md`'ye
  yeni [DENEY] kaydı gerekir.**




