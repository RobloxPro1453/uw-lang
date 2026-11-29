# UW v1 karşı sınavları (Büyük Meclis 2, Evre 6)

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Aşağıdaki altı program `DIL_V1.md`'nin **karşı
> sınavıdır**: şartname yalnız kendi sözdizimiyle yazılır, yazılamayan ya da belirsiz kalan her satır §7'ye gider.
> Koşma, stamina, yarış, bina, görme, veda **modcu kodudur** (`lib/*.uw`); dilde kelime değildir. Motor adları kitten:
> işlem adları `kit-meta/easy/ops.json`, sabitler `constants.json`, slotlar `slots.json`, alanlar `kit-meta/records/*.toml`,
> Native kayıtları `Module_system 1.171/module_*.py` ile grep'le doğrulandı (2026-11-29). Doğrulanamayan ad `// KİT?:`.
> Eski taslak ve kurallar: `calisma/E2/8-sinav.md` §2–§4. Biçim her sınavda aynı: `examples/<sınav>/uw.toml` +
> `main.uw` (bağlam: tuş, yer, fiyat, `const`) + `lib/*.uw` (mekanik; tuş/yer/mesaj bilmez).
>
> **Oto kısaltmaları:** **G** altın test (`crates/uw_cli/tests/golden/sinav_<ad>/`), **K** kit derlemesi (staging +
> `uw_check`), **S** `uw_sim` senaryosu (`examples/<sınav>/sim/*.sim`; araç bugün yok, ROADMAP A8 önerisi),
> **L** `uw log` betik hatası 0. Oyunda geçmeyen sınav "geçti" yazılmaz; G/K/S yeşili yalnız "oyuna hazır" demektir.
> Warband görev (mission) içinde kayda izin vermez: her "kaydet-yükle" adımı haritada ya da menüde yapılır.

## 1. Alex başlangıcı (A-1 → C-2)

**Durak:** A (başlangıç + kayıt), C (import zinciri, ad alanı). **Oyunda:** yeni oyun → Native soruları gelmez (motorun
yaratma penceresi A1 sınırına kadar görünebilir) → Praven sokağında "Alex", sabit yüz → **sol Alt** basılıyken koşar,
sol altta yeşil çubuk azalır; bırakınca dolar; çubuk sıfırda koşu biter → şehirden çık (harita) → **kaydet, yükle** →
harita etiketi "Alex", altın 400; Praven'e gir, sokağa yürü: çubuk dolu, Alt yine çalışır. **Oyunsuz ikiz:** G
`sinav_alex`; S `alex.sim`: `t=0 mission town_center; t=0 hold left_alt 4s; expect player.agent.stamina < 100;
t=4s release left_alt; t=10s expect player.agent.stamina == 100`.

```uw
// uw.toml: base = "native", entry = "main.uw"
// ---- lib/stamina.uw — a 0..100 pool on every agent; knows nothing about running or keys
var agent.stamina = 100 in 0..100             // §4.6 alan; ilk değer ajan doğunca mı? (§7 B4)
fn spend(a: agent, amount: number) { a.stamina -= amount }       // `in 0..100` atamada kırpar
fn refill(a: agent, amount: number) { a.stamina += amount }
fn empty(a: agent) -> bool { return a.stamina <= 0 }

// ---- lib/run.uw — faster while `held` and the pool lasts; key, speed and costs are the caller's
import lib.stamina
fn step(a: agent, held: bool, speed: number, cost: number, regen: number) {
    let v = a.speed                            // kit agent_get_speed → pos (hız vektörü)
    if held and v.y > 1 and not stamina.empty(a) {   // KİT?: hız birimi (m/s mi, ×100 mü) [DENEY]
        a.speed_modifier = speed               // kit: 100 = normal; `150%` yazılamaz (§7 B3)
        stamina.spend(a, cost)
        return
    }
    a.speed_modifier = 100
    stamina.refill(a, regen)
}

// ---- lib/hud.uw — one bar that follows a 0..max value; the caller says what to show
import std.ui
var _bar: overlay
var _value = 0
var _max = 100
fn show(value: number, max_value: number) { (_value, _max) = (value, max_value) }
new presentation.uw_bar {
    presentation_flags = [overlay.flag.read_only, overlay.flag.manual_end_only]   // KİT?: prsntf_* easy adı
    on load {
        let back = ui.panel(0.02, 0.02, 0.24, 0.045); back.color = #202020        // std.ui (§7 C2)
        _bar = ui.panel(0.025, 0.025, 0.235, 0.04); _bar.color = #3FA34D
    }
    on run { _bar.size = ((0.21 * _value / _max) * 50, 0.015 * 50) }              // canlı değer, her kare
}

// ---- main.uw — Alex: the context, the key, the start
import lib.stamina
import lib.run
import lib.hud
const RUN_KEY = key.left_alt                   // constants.json: key.left_alt
const SPEED = 150                              // percent of normal
const COST = 3.5                               // per tick (0.1 s) = 35 per second
const REGEN = 1.5
const FACE = "0x00000004bf086143259d061a9046e23500000000001db52c0000000000000000"   // Borcha'nın yüzü
var walked_in = false

on game.start {
    player.raise_attribute(ca.strength, 3); player.raise_attribute(ca.agility, 3)
    player.raise_attribute(ca.intelligence, 1); player.raise_attribute(ca.charisma, 2)
    player.raise_skill(skill.athletics, 2); player.raise_skill(skill.power_strike, 1)
    player.add_gold(400)
    player.add_items(item.linen_tunic, item.wrapping_boots, item.sword_medieval_a, item.smoked_fish)
    player.equip_items()
    player.relocate_near_party(party.town_6, 1)          // haritada Praven'in yanında
}
override menu.start_game_0 { on enter { screen.return() } }    // `return` kelimesi (§7 A1)
override menu.start_phase_2 {
    on enter {
        if walked_in { native() }                         // menü kod alanında native() (§7 E1)
        else {
            walked_in = true
            player.name = "Alex"; player.face_keys = FACE  // yaratma penceresinden sonra [DENEY A1]
            mission.jump = mission_template.town_center
            scene.town_6_center.jump(0)
            screen.mission()
        }
    }
}
on mission.after_mission_start { presentation.uw_bar.start() }    // `start` kelimesi (§7 A1)
every 0.1 seconds {
    let a = player.agent
    if a == none { return }
    run.step(a, key.is_down(RUN_KEY), SPEED, COST, REGEN)
    hud.show(a.stamina, 100)
}
```

## 2. At yarışı (A-2 → B-4)

**Durak:** A (konum, yere oturtma, liste, kayıt), B (liste parametresi, demet takası, erken `return`). **Oyunda:**
Praven sokağı (Program 1'in başlangıcı) ya da at üstünde herhangi bir sahne → **numpad 4**: önünde 30 m arayla 3 bayrak
yere oturur → sırayla 3 m'den geç: "Flag 1 of 3"… → "Finished in N seconds!" → **numpad 5**: en iyi beş tablo 5 sn →
şehirden çık, **kaydet, yükle**, sokağa dön → numpad 5: aynı tablo. Yarış ortasında görevden çıkmak yarışı iptal eder
(VISION "baştan oynar"). **Oyunsuz ikiz:** G `sinav_race`; S `race.sim`: `t=0 key numpad_4; t=1s teleport player
gate 0; t=2s teleport player gate 1; t=3s teleport player gate 2; expect message "Finished in 3 seconds!"; expect best[0]
== 3`; ikinci koşu 5 sn → `best == [3, 5, 0, 0, 0]`.

```uw
// ---- lib/course.uw — lay n flags ahead of an agent, return when it has passed them in order (seconds taken)
fn run(a: agent, n: number, gap_m: number, radius_m: number, flag: scene_prop) -> number {
    let gates: list[8] of scene_prop = []      // görev-yerel liste, akış çerçevesinde (§7 B1)
    _lay(a, n, gap_m, flag, gates)
    let started = mission.time
    for k in 0..n {
        wait until game.distance_between_positions_in_meters(a.position, gates[k].position) < radius_m
        display.message("Flag {k + 1} of {n}")
    }
    return mission.time - started
}
fn _lay(a: agent, n: number, gap_m: number, flag: scene_prop, gates: list of scene_prop) {
    let p = a.position                         // konum wait'i geçmesin diye ayrı fn (§7 D2)
    for k in 0..n {
        p.move_y(gap_m * 100)                  // KİT?: position_move_y birimi cm
        p.z_to_ground_level()                  // kit: position_set_z_to_ground_level
        p.spawn()                              // kit: set_spawn_position (§7 A1: `pos.` öneki)
        gates[k] = prop.spawn(flag)            // sonuç = örnek kimliği (§7 B2: tür prop_instance mı?)
    }
}

// ---- lib/top.uw — keep the smallest non-zero numbers, smallest first; 0 = empty slot
fn insert(best: list of number, t: number) {
    let v = t
    for i in 0..best.length {
        if best[i] == 0 { best[i] = v; return }
        if v < best[i] { (best[i], v) = (v, best[i]) }
    }
}

// ---- main.uw — numpad 4 starts a run (on foot or horse), numpad 5 shows the table
import lib.course
import lib.top
const START = key.numpad_4
const SHOW = key.numpad_5
const FLAG = scene_prop.headquarters_flag_swadian
var best: list[5] of number                    // kayıtta kalır
fn race() {
    let t = wait course.run(player.agent, 3, 30, 3, FLAG)
    top.insert(best, t)
    display.message("Finished in {t} seconds!")
}
on key.pressed(START) {                        // tuş const ile (§7 A2)
    if start race() == none { display.message("Already racing.") }
}
on key.pressed(SHOW) { presentation.best_times.start() }
new presentation.best_times {
    on load {
        for i in 0..best.length {
            let o = ui.text(if best[i] == 0 { "{i + 1}. -" } else { "{i + 1}. {best[i]} s" })
            o.position = (0.40, 0.60 - i * 0.05)
        }
        presentation.duration = 500            // kit: 1/100 saniye
    }
}
```

## 3. Değirmen / bina (A-3)

**Durak:** A (yeni menü seçeneği, `-> bool` koşulu, gün). **Geçilebilir başlangıç:** Program 1'in 400 altını; fiyat 300.
**Oyunda:** Alex başlangıcı → haritada bir köye gir → köy menüsünde "Build a mill here (300 denars)" → seç: altın 100,
mesaj → seçenek o köyde kaybolur, başka köyde görünür ama altın yetmez (gizli; `--debug` günlükte
`player.gold >= 300 NO`) → 1 gün bekle: +20 → **kaydet, yükle** → o köyde seçenek yok, ertesi gün yine +20.
**Oyunsuz ikiz:** G `sinav_mill`; S `mill.sim`: `t=0 gold 400; menu village@party.village_1; expect option build_mill;
pick build_mill; expect gold 100; expect no option build_mill; t=+24h expect gold 120; save_load; t=+24h expect gold 140`.

```uw
// ---- lib/building.uw — at most one per party; every built one pays each day. No word "mill".
var party.built = false                        // her partide kalıcı alan
var _total = 0
fn can_build(at: party, price: number) -> bool { return not at.built and player.gold >= price }
fn build(at: party, price: number) { at.built = true; _total += 1; player.remove_gold(price) }
fn pay(each: number) { if _total > 0 { player.add_gold(each * _total) } }
// Not: `import … as` modülü çoğaltmaz; iki ayrı bina türü için `class Building max 64 { at: party }` (§8).

// ---- main.uw — a mill in villages
import lib.building as mill
const PRICE = 300
const INCOME = 20
let here: party = global.current_town          // canlı ad; tür bildirimi dönüşüm mü? (§7 B5)
new menu.village.option.build_mill when mill.can_build(here, PRICE) {   // `before` yok: sona eklenir
    text = "Build a mill here ({PRICE} denars)"
    on pick {
        mill.build(here, PRICE)
        display.message("Your mill turns by the river. It pays {INCOME} denars a day.")
    }
}
every 1 day { mill.pay(INCOME) }
```

## 4. Görme kütüphanesi iki yerde (A-4 → C-1)

**Durak:** A (kütüphane + bağlam koşulu), C (aynı lib, iki `when` bloğu). **Oyunda (kullanım 1):** bir kalenin dış
menüsünde "Sneak in over the wall" → kale içi; dik dururken 25 m, çömelikken 8 m içinde ve görüş hattındaki savunan
"A guard has seen you!" der, sınama durur. **(kullanım 2):** bir saha savaşı bittikten sonra (düşman ölü, kendi
askerlerin sahada) **numpad 8** → "Hide!"; 20 sn sonra kendi takımından görüş hattında 15/5 m içindeki ilk kişi
"<ad> found you!" der. Praven sokağında hiçbir uyarı çıkmaz. **Kaydet-yükle:** haritada kaydet-yükle; ikisi de kapalı
başlar (`sneaking`/`hiding` kayıtta false). **Oyunsuz ikiz:** G `sinav_sight`; S `sight.sim`: iki ajan, aradaki
mesafe 20/10 m, `los true/false`, `crouch 0/1` → `watcher` sonucu tablosu (8 satır); `numpad_8` + 19 s → mesaj yok,
21 s → mesaj.

```uw
// ---- lib/sight.uw — who of a team sees a target. No context, no key, no message, no word "stealth".
fn sees(w: agent, t: agent, standing: number, crouched: number) -> bool {
    let r = if t.crouch_mode != 0 { crouched } else { standing }
    if game.distance_between_positions_in_meters(w.position, t.position) > r { return false }
    return w.is_in_line_of_sight(t.position)
}
fn watcher(t: agent, team: number, standing: number, crouched: number) -> agent {
    for a in agent where a.is_alive and a.is_human and a.team == team and a != t {
        if sees(a, t, standing, crouched) { return a }
    }
    return none
}

// ---- sneak.uw — use 1: over a castle wall; the defenders' team sees you
import lib.sight
const DEFENDERS = 1                            // [DENEY] visit_town_castle'da savunan takım
var sneaking = false
let here: party = global.current_town
new menu.castle_outside.option.sneak_in {
    text = "Sneak in over the wall"
    on pick {
        sneaking = true
        mission.jump = mission_template.visit_town_castle
        let s: scene = here.slot(town.castle)  // slots.json: town.castle (§7 B5: türlü slot)
        s.jump(0)
        screen.mission()
    }
}
when sneaking and mission.template == mission_template.visit_town_castle {   // KİT?: mission.template (§7 C3)
    every 0.5 seconds {
        let w = sight.watcher(player.agent, DEFENDERS, 25, 8)
        if w != none { display.message("A guard has seen you!"); sneaking = false }
    }
}

// ---- hide_seek.uw — use 2: your own team is "it" after 20 seconds
import lib.sight
const PLAY = key.numpad_8
const HEAD_START = 20 seconds
var hiding = false
var _since = 0
on key.pressed(PLAY) when not hiding {
    hiding = true; _since = mission.time
    display.message("Hide! They start looking in 20 seconds.")
}
when hiding and mission.time > _since + HEAD_START {
    every 0.5 seconds {
        let w = sight.watcher(player.agent, player.agent.team, 15, 5)
        if w != none { display.message("{w.name} found you!"); hiding = false }   // §7 B6: nesne adı metinde
    }
}

// ---- main.uw
import sneak
import hide_seek
```

## 5. Babayla veda (D-1)

**Durak:** D (`wait`, `wait until`, `start`, `flow`, `new presentation`). **Oyunda:** Alex başlangıcı → haritada
`party.village_1`'e gir → köy menüsünde "Visit your father" → köy sahnesi; baba görünür → kamera 3 sn'de babanın
önüne döner → kutu: portre, "So the King's men want you…", iki düğme → "Come with me." seçilirse ikinci satır →
kamera geri, "You received your father's hunting bow.", envanterde av yayı → köyden çık, **kaydet, yükle** → yay
envanterde; köye yeniden girince sahne **yinelenmez**. Sahnenin ortasında Tab ile çıkılırsa akış iptal olur ve sonraki
girişte baştan oynar. Baba ölürse akış iptal. **Oyunsuz ikiz:** G `sinav_farewell`; S `farewell.sim`: `t=0 mission
village_center scene village_1 visitor 11 troop.alex_father; t=3s expect presentation vn_box; click overlay 2; expect
presentation vn_box; click overlay 1; t=+2s expect item hunting_bow; expect said_goodbye == true`.

```uw
// ---- lib/vn.uw — a talk box: portrait, "name: line", one or two buttons; `answer` = last pick (1/2)
var open = false
var answer = 0
var _who: troop
var _line: text
var _a: text
var _b: text
var _left: overlay
fn say(who: troop, line: text, a: text, b: text = "") {
    (_who, _line, _a, _b) = (who, line, a, b)
    open = true
    presentation.vn_box.start()
}
new presentation.vn_box {
    on load {
        let m = ui.mesh_with_tableau_material(-1, tableau_material.game_party_window, _who)   // KİT?: parametre sırası
        m.position = (0.12, 0.08)
        let t = ui.text("{_who.name}: {_line}"); t.position = (0.30, 0.28)
        _left = ui.button(_a); _left.position = (0.30, 0.10)
        if _b != "" { let r = ui.button(_b); r.position = (0.60, 0.10) }   // metin eşitliği (§7 B6)
    }
    on event_state_change(o: overlay) {
        answer = if o == _left { 1 } else { 2 }
        open = false
        presentation.duration = 0
    }
}

// ---- farewell.uw — the scene, top to bottom
import lib.vn
const VISIT_ENTRY = 11                         // village_center'da mtef_visitor_source giriş noktası [DENEY]
new troop.alex_father like troop.farmer { name = "Aldric"; troop_flags = [troop.flag.hero] }
var said_goodbye = false
var scene_flow: flow
new menu.village.option.visit_father when not said_goodbye and global.current_town == party.village_1 {
    text = "Visit your father"
    on pick {
        scene.village_1.modify_visitors()       // kit: modify_visitors_at_site
        game.visitor(VISIT_ENTRY, troop.alex_father)
        mission.jump = mission_template.village_center
        scene.village_1.jump(0)
        screen.mission()
    }
}
fn _find(t: troop) -> agent { for a in agent where a.troop_id == t { return a }; return none }
fn _aim(father: agent) {                       // konum yerelleri wait'i geçemez: ayrı düz fn
    let p = father.position
    p.move_y(-600); p.move_z(250)
    mission.cam_set_mode(1, 0, 0)
    mission.cam_animate_to_position(p, 3000, 0)
}
fn farewell(father: agent) {                   // içinde wait var → akış (max 1)
    _aim(father)
    wait 3 seconds
    vn.say(troop.alex_father, "So the King's men want you. Take my bow.", "I'll come back.", "Come with me.")
    wait until not vn.open
    if vn.answer == 2 {
        vn.say(troop.alex_father, "My place is here, son.", "Goodbye.")
        wait until not vn.open
    }
    player.add_item(item.hunting_bow)
    display.message("You received your father's hunting bow.")
    said_goodbye = true                        // sonda: yarıda kalırsa baştan oynar
    wait 2 seconds
    mission.cam_set_mode(0, 1500, 0)
}
on mission.after_mission_start when not said_goodbye and game.current_scene == scene.village_1 {
    let f = _find(troop.alex_father)
    if f != none { scene_flow = start farewell(f) }   // [DENEY] ziyaretçi bu anda doğmuş mu
}
on mission.agent_killed_or_wounded(dead: agent) when dead.troop_id == troop.alex_father {
    if scene_flow != none { scene_flow.cancel() }
}
```

## 6. Sıfırdan küçük tam dönüşüm (I-1)

**Durak:** I (`empty` taban, `like`'sız `new`, madde düzeyi `for`, `game_*` dönüşü). **Oyunda:** modül listesinde bu
mod → yeni oyun → başlangıç menüsü "The North is cold." → "Ride out" → haritada tek şehir "Hold" ve onun çevresinde
dolaşan "Bran's Host" → Hold'a gir: menü "Talk to Lord Bran" → "Welcome to the Hold." → 5 North Recruit partide; savaş
sonrası XP ile Recruit → Spearman → Guard yükselir; haftalık ücret = seviye × 2 (parti ekranında) → **kaydet, yükle** →
Hold, Bran'ın partisi, asker ağacı ve ücretler aynı; `rgl_log.txt` temiz. **Oyunsuz ikiz:** G `sinav_world`
(üretilen `module_troops.py`'de 4 asker, `upgrade_1` zinciri doğru; yer tutucular raporda); K (boş tabanda staging);
S `world.sim`: `call script.game_get_troop_wage(troop.north_guard, party.main_party); expect reg0 == 36`.

```uw
// uw.toml: base = "empty", entry = "main.uw"   (taban seçimi dilde değil, §9)
// ---- world.uw — one town, one kingdom, one lord, own troop tree. Fields: kit-meta/records/*.toml.
new map_icon.town { mesh_name = "map_town_a"; scale = 0.35; map_icon_flags = [mcn.no_shadow] }
new faction.north { name = "Kingdom of the North"; faction_color = #3355AA }
new item.spear { name = "Spear"; meshes = [("spear_h_2-15m", 0)]          // demet içinde imleç bayrağı (§7 F2)
                 item_flags = [item.type.polearm, item.flag.primary]; thrust_damage = 26; weapon_length = 215 }
new item.mail { name = "Mail Hauberk"; meshes = [("hauberk_a_new", 0)]
                item_flags = [item.type.body_armor]; body_armor = 40; weight = 19 }
const TIERS = [("recruit", "Recruit", 4, [item.spear]),
               ("spearman", "Spearman", 10, [item.spear]),
               ("guard", "Guard", 18, [item.spear, item.mail])]
for (i, (id, title, lvl, gear)) in enumerate(TIERS) {          // enumerate tanımsız (§7 F1)
    new troop.north_{id} {
        name = "North {title}"; faction = faction.north; level = lvl; inventory = gear
        troop_flags = [troop.flag.guarantee_armor]
        upgrade_1 = if i + 1 < TIERS.length { troop.north_{TIERS[i + 1].0} } else { none }
    }
}
new troop.lord_bran { name = "Lord Bran"; troop_flags = [troop.flag.hero]; faction = faction.north; level = 25
                      inventory = [item.spear, item.mail] }
new party_template.bran_host { name = "Bran's Host"; faction = faction.north; icon = map_icon.town   // KİT?: ordu ikonu
                               stacks = [(troop.lord_bran, 1, 1), (troop.north_guard, 10, 20)] }   // ty = raw (§7 F2)
new scene.hold_center { scene_flags = [scene.flag.generate]; min_position = (0, 0); max_position = (100, 100)
                        terrain_code = "0x00000002300491830004a529000036230000312a00003653" }
new mission_template.hold_walk {
    mission_template_flags = []; mission_type = 0          // KİT?: mission_type easy adı
    spawn_records = [ { entry = 0, flags = [mission.entry.flag.scene_source], count = 1 } ]   // §7 F2
}
new menu.hold_menu {
    text = "The walls of the Hold."
    new option.walk { text = "Walk the streets"; on pick {
        mission.jump = mission_template.hold_walk; scene.hold_center.jump(0); screen.mission() } }
    new option.talk { text = "Talk to Lord Bran"; on pick { screen.map_conversation(troop.lord_bran) } }
    new option.leave { text = "Leave"; on pick { screen.return() } }
}
new party.hold { name = "Hold"; faction = faction.north; menu = menu.hold_menu; icon = map_icon.town
                 party_flags = [party.flag.is_static, party.flag.always_visible, party.flag.show_faction]
                 initial_coordinates = (0, 0) }
new menu.start_game_0 {                        // hardwired ad: yer tutucunun yerine geçer (§12.1)
    text = "The North is cold."
    new option.ride { text = "Ride out"; on pick { screen.map() } }   // KİT?: start menüsünden haritaya geçiş
}
let talker = game.conversation_troop           // canlı ad; boş tabanda $g_talk_troop yok
new dialog.start -> dialog.close when talker == troop.lord_bran { text = "Welcome to the Hold." }
on game.start {
    party.hold.slot(town.lord, troop.lord_bran)    // slots.json: town.lord (Native slot adı, §7 F3)
    let host = party.spawn_around(party.hold, party_template.bran_host)
    host.ai_behavior = ai.bhvr_patrol_party; host.ai_object = party.hold
    player.relocate_near_party(party.hold, 2)
    player.party.add_members(troop.north_recruit, 5)
}
override script.game_get_troop_wage(t: troop, p: party) -> number { return game.character_level(t) * 2 }
```

## 7. Boşluk listesi (DIL_V1 ile yazılamayan ya da belirsiz)

Her satır: **bölüm · sorun · önerilen genel düzeltme**. Mekanik kelime önerilmez.

**A. Sözcük ve ad çözümü**
- **A1 · §2/§9 · Kit adları kelimeyle çakışıyor.** `ops.json`'da 101 easy adın bir parçası kapalı listede: `pos.*` 42,
  `text.*` 31, `flow.*` 13, `class` 4 (`troop.class`, `item.class.staff`), `screen.return`, `presentation.start`,
  `quest.start`, `particle_system.emit`, `value.min/max`. Program 1, 2, 5, 6 bunlarsız yazılamıyor. **Öneri:** `.`'dan
  sonra her kelime ad sayılır (üye konumu bağlamsal); tür adı (`pos`, `text`) önek olarak ad alanıdır; sözleşme testi
  (`keywords.rs`) ops.json'u da tarar.
- **A2 · §10/§13 · Tuşun iki yazımı.** §10 `on key.pressed(numpad_4)` (çıplak ad, `properties.toml` `key_{key}`
  şablonu), §13 `key.f12`, kit sabiti `key.numpad_4`. Tuş `const` olunca şablon çıplak ad mı değer mi bekliyor belirsiz.
  **Öneri:** tuş = kitin `key.*` sabiti (değer); `key.pressed(x)` değer alır; çıplak ad yazımı kalkar (P3).
- **A3 · §10 · `ti_*` → olay adı kuralı yok.** §11 örneği `on mission.start`; kitte yok (`ti_after_mission_start`,
  `ti_before_mission_start`). **Öneri:** kural yazılsın: `ti_on_X` → `mission.X`, diğerleri `ti_` düşer; `hooks.toml`
  gibi üretilmiş liste (45 ad) ve `uw view events`.
- **A4 · §5 · `ui.*` işlemleri ile `overlay` türü ayrı.** İşlemlerin öznesi `ui`, atlas türü `overlay`; `o.position =`
  yöntem kuralıyla (`ilk parametre T`) bağlanmalı ama `overlay_set_position` ilk parametresi overlay, öznesi `ui`.
  **Öneri:** özne adı ile tür adı tek kaynaktan (`prefixes.toml`) eşleşsin; `prsntf_*` → `overlay.flag.*` gibi önek
  çakışmaları (presentation bayrağı overlay adı almış) raporda düzeltilsin.

**B. Değer ve tür**
- **B1 · §4.1/§11 · Yerel liste.** `let gates: list[8] of scene_prop = []` tanımlı değil (liste yalnız `var`/uwstore
  sütunu); akış çerçevesinde liste geçer mi belirsiz. **Öneri:** `let` liste = çerçeve sütunu (akışta), düz fn'de
  havuz; `[]` boş liste değeri.
- **B2 · §5 · Sonuç veren kit işleminin türü.** `prop.spawn(k)` örnek kimliği `reg0`'a yazar; türü (`prop_instance`?)
  ve konumu (`gates[k].position` → `prop.position`) şemada yok. **Öneri:** `types.toml`'a sonuç türü sütunu; `reg0`
  sonuçlu her işlem değer döndürür (genel kural, §5'e bir cümle).
- **B3 · §1/§4.2 · `%` sabiti kit yüzdesiyle uyumsuz.** `150%` = 1.5; `agent_set_speed_modifier` 150 bekler. **Öneri:**
  `scales.toml`'a `percent` ölçeği (×100) ve sınırda dönüşüm; yoksa `%` sabiti kit parametresine giderse hata.
- **B4 · §4.6/§12.1 · Ajan alanının ilk değeri.** `var agent.stamina = 100` "game_start'ta yazılır" kuralı ajan için
  anlamsız (ajanlar görevde doğar). **Öneri:** dinamik tablo alanında ilk değer = nesne doğduğunda (ajan:
  `ti_on_agent_spawn`; parti: oluşturma) derleyicinin eklediği atama; derleme raporunda satır.
- **B5 · §4.6 · Kit global/slotunun türü.** `global.current_town` atlas'ta türsüz → `number`; `let here: party = …`
  bir dönüşüm mü, iddia mı tanımsız. `here.slot(town.castle)` sayı döner, `scene` gerekir. **Öneri:** `let x: T = e`
  sayıdan nesneye **açık iddia** (raporda); `slots.json`'a değer türü sütunu (`town.castle: scene`).
- **B6 · §4.3 · Nesnenin adı metinde, metin eşitliği.** `{w.name}`/`{_who.name}` için getter yok (kit `text.store_*_name`,
  `troop.name` yalnız yazıcı); `_b != ""` metinde `==` tanımsız. **Öneri:** `{nesne}` metin içinde kitin
  `str_store_<tür>_name`'iyle ad basar (tabloya bağlı genel kural); `==`/`!=` metinde `str_equals`'a iner.
- **B7 · §1/§3 · `per` oranının değeri ve türü.** `rate` gramerde var, tür listesinde yok; `15 per second` bir `fn`
  parametresine ne olarak gider belirsiz (Program 1 tik başına sabitle dolandı). **Öneri:** `duration`/`rate` tür adı
  (ya da `number` + birim denetimi) ve "kare başına" çevrimin kuralı.

**C. Modül ve std**
- **C1 · §9 · Kök dizin dosyası import'u.** `import sneak` (lib dışı dosya) ve `import lib.x` yol kökü tanımlı değil.
  **Öneri:** kök = `uw.toml` dizini; nokta = klasör.
- **C2 · §9/§19 · `std.ui` v1 değil.** `crates/uw_core/std/ui.uw` yalnız `panel` içerir ve eski yazımda (`fn panel(x1,
  y1, x2, y2): ui`, türsüz parametre). §19 `ui.bar` → std diyor ama std'de çubuk yok. **Öneri:** std v1'e göçsün (türlü
  parametre, `-> overlay`); çubuk modcu kodu kalabilir (Program 1 böyle yazdı).
- **C3 · §10 · Geçerli görev şablonu.** §10 örneği `mission.template` kullanıyor; kitte okuyucu bulunamadı
  (`game.current_scene` var). **Öneri:** derleyicinin bildiği `mission.template` ise `properties.toml`'a belgeli ikinci
  istisna; değilse örnek `game.current_scene` ile düzeltilsin.

**D. Zaman**
- **D1 · §11 · `flow` değişkeninin varsayılanı.** `var scene_flow: flow` atanmadan `none` mı, `.running` `none`'da ne
  döner? **Öneri:** varsayılan `none`; `none.running` = false, `none.cancel()` etkisiz.
- **D2 · §11 · "wait'i geçen yerel" kapsam mı canlılık mı?** `let p` yalnız `wait` öncesi kullanılıyorsa hata mı?
  **Öneri:** canlılık (sonra okunmuyorsa serbest); hata mesajı ilk okunan satırı göstersin.

**E. Ezme**
- **E1 · §12.2 · Menü kod alanında `native()`.** Sarma/kopya kuralı betikler için yazılmış; `override menu.x { on enter
  { if c { native() } else { … } } }` (Native'in giriş bloğunu koşullu çağırmak) tanımsız. **Öneri:** kod alanı = adsız
  betik; aynı sarma/kopya kuralı her kod alanına (`on enter`, `on pick`, tetik) uygulanır.
- **E2 · §12.2/§14 · Boş tabanda `override script.game_*`.** Ezilecek Native yok; fiil `override` mı `new` mı belirsiz.
  **Öneri:** `empty`'de hardwired kayıtlar yer tutucu olarak vardır, `override` onları ezer (tek fiil); belgeye cümle.

**F. Kayıtlar ve boş taban**
- **F1 · §13 · `enumerate` tanımsız.** §13 örneği kullanıyor; ne kelime ne std ne kit. **Öneri:** `for (i, v) in list`
  (§6) madde düzeyine de uygulansın; `enumerate` örnekten silinsin.
- **F2 · §12.1 · `raw` alanlar ve örnek alan adları.** `stacks`, `meshes`, `spawn_records` şemada `raw`/demet; değer
  yazımı yok. §12.1 örneği şemayla uyuşmuyor: `color` (şema `faction_color`), `flags`/`entries` (şema
  `mission_template_flags`/`spawn_records`). **Öneri:** şemaya demet/kayıt eleman türü; örnekler şemadan üretilsin.
- **F3 · §15 · Kit slotuna yazım.** `party.hold.slot(town.lord, x)` boş tabanda Native slot düzenini varsayar; `empty`
  tabanında `slots.json` geçerli mi? **Öneri:** boş tabanda kit slot adları yok sayılır, modcu `var party.lord: troop`
  yazar; `empty` + kit slotu = uyarı.
- **F4 · §12.1/§14 · Boş tabanın hardwired yer tutucuları.** Oyuncu partisinin ikonu, harita konuşma sahnesi
  (`screen.map_conversation`), başlangıç menüsünden haritaya geçiş: hangisi yer tutucu, hangisi modcunun zorunlu
  tanımı belirsiz. **Öneri:** `hardwired.toml`'a `required`/`placeholder` sütunu ve `uw build` eksik zorunluyu söylesin
  [DENEY I1].

## 8. Gerileme seti (her durak sonu, ~20 dk)

| # | Sınav | Kanıtladığı | Oyun adımı (özet) | Oto |
|---|---|---|---|---|
| R1 | §1 Alex | başlangıç, import zinciri, alan, HUD | yeni oyun → Praven sokağı, Alt ile koş, çubuk → haritada kaydet-yükle → "Alex", 400 altın | G K S L |
| R2 | §2 yarış | konum, liste parametresi, akış dönüşü | numpad 4, 3 bayrak, süre → numpad 5 → kaydet-yükle → aynı tablo | G K S |
| R3 | §3 değirmen | yeni seçenek, `-> bool`, gün, parti alanı | köyde kur (400→100) → +20/gün → kaydet-yükle → seçenek yok, gelir sürer | G K S |
| R4 | §4 görme | aynı lib iki `when` bloğunda | kale: muhafız görür; savaş sonu numpad 8: yoldaş bulur; sokakta sessiz | G K S L |
| R5 | §5 veda | `wait`, `start`, `flow`, sunum | köyde veda, iki seçim, yay → kaydet-yükle → yinelenmez; yarıda Tab → baştan | G K S |
| R6 | S1 derle-değiştir-yükle | kilit ailesi, kayıt etkisi raporu | R1–R3 sonrası kaydı al → koda yeni `var party.visits = 0` ekle, `uw build` → rapor "sessiz" → eski kaydı yükle: tablo, değirmen, altın aynı; sonra `var best: list[5] of number` → `of text` yap → rapor `KAYIT KIRAR`, `uw install` `--save-break-ok` ister | G K |
| R7 | A0-1 Native belleği | UW deposu Native slotlarına basmıyor | R1–R5 açıkken Native'i oyna: bir köy yağmala, bir lordla konuş, turnuvaya gir, kaydet-yükle → köy refahı, ilişki, turnuva sonucu Native gibi; `uw build` raporunda `slots.lock [base]` her tür için kitin en yüksek slotu + 1; `uwstore_*` askerleri `*_end` işaretlerinin arkasında | G K L |

Kural: durak bir sınavı yeniden yazdırırsa yeni sürüm setin yerine geçer, eskisi altın testte kalır. G/K/S her
`cargo test`'te koşar; oyun kısmı yalnız sahibinin ya da deney turunun (`docs/CHECKUP.md`) işidir. R6 ve R7 olmadan
A0 kapanmaz; R7'nin ilk koşusu `[DENEY 13]` (depo askerinin slot boyu) ile birlikte yapılır.
