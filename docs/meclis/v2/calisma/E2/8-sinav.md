# E2 · Koltuk 8 — Sınav tasarımcısı

> Perspektif Anayasası: Module System = Assembly, UW = Python. Her mekanik (stamina, koşma, yarış, değirmen, görme, veda)
> `lib/*.uw` içinde modcu kodudur. Turnusol: "derleyiciyi yazan bu sınavı hiç duymasaydı bu yapı yine olur muydu?" — evet.

## 1. Tez
UW v1 "Python kütüphanesi + ince betik" ikilisine benzemeli. Benim bakışımdan 3 şey: (1) **ölçü yalnız oyunda çalışan
gerçek UW programıdır**; derlenmek ya da yüzde artmak ölçü değildir. (2) **Her sınavın oyunsuz ikizi olur** (altın test +
kit derlemesi + `uw_sim` senaryosu); sahibi oyunu açmadan önce üçü yeşildir, oyun yalnız motor davranışını kanıtlar.
(3) **Sınav = kütüphane + kullanım**: kütüphane ne zaman, kim için, hangi tuşla çalışacağını bilmez; aynı kod C, D, I
duraklarında yeniden kullanılır — gerileme seti budur.

## 2. Sınav kuralları
- **Biçim:** `examples/<sınav>/lib/*.uw` (mekanik, `pub` yüzü; kendiliğinden olay dinlemez) + `main.uw` (bağlam: nerede,
  kim, tuş, fiyat). **Tuş** daima kullanım dosyasında `const`: `numpad_*`, `F9..F12`; sahibinin `alt`'ı istisna. Kit oyunun
  varsayılan atamalarını vermiyor: Kontroller ekranı bir kez okunup `kit-meta/core/default_keys.toml` [DENEY]; `uw build`
  çakışmada uyarır. **Geçilebilir başlangıç:** sınav ön koşulunu (altın, eşya, yer) kendi kurar (bugünkü değirmen 400
  altınla başlayıp 500 istiyor: seçenek A3 hatasından bağımsız da görünmez). **Oyun adımı:** yeni oyun → nereye → tuş →
  ne görülür → **kaydet-yükle** (zorunlu) → ne hâlâ görülür.
- **Oto:** **G** altın test (`crates/uw_cli/tests/golden/`, bugün 28 klasör) · **K** kit derlemesi (staging + `uw_check`)
  · **S** `uw_sim` (ÖNERİ, bugün yok): indirilmiş işlem dizisini sahte motor durumunda yorumlar; senaryo
  `t=0 key numpad_4; t=1s move player +30m; expect message "Flag 1 of 3"`; fizik/görüş hattı senaryo girdisi; ilk sürüm
  sınavların kullandığı ~120 işlem, gerisi "bilinmeyen işlem" · **L** `uw log` (A6): betik hatası 0 · **V** `uw view` (F).

## 3. (A) Duraklar ve sınavları
| D | Sınav | Ne kanıtlar | Oyunda | Oto |
|---|---|---|---|---|
| A | A-1 Alex | başlangıç akışı | yaratma yok (ya da kanıtlı sınır) → Praven sokağı, ad/yüz sabit, Alt ile koş, çubuk; yükle → C ekranında "Alex" | G K L |
| A | A-2 At yarışı | konum, yere oturtma, liste, kayıt | `numpad_4`: 3 bayrak yerde, sırayla geç, süre; `numpad_5` en iyi beş; yükle → aynı | G K S |
| A | A-3 Değirmen | `extend menu` + `fn` koşulu + gün | köyde seçenek → altın düşer → ertesi gün +20; yükle → seçenek yok | G K S |
| A | A-4 Görme tek yer | kütüphane + `if` bağlam | yalnız seçilen sahnede uyarı; sokakta sessiz | G K L |
| B | B-1 Kişi kartı | metin alanı, metin `fn` | lord: ad, unvan, krallık, ilişki; yükle → unvan aynı | G K S |
| B | B-2 Günlük | `list[10] of text` | her gün satır, en eski düşer | G K S |
| B | B-3 Ad üretici | metin `return` | yeni asker hece listesinden ad alır | G S |
| B | B-4 Yarış v2 | `list of pos`, erken `return`, `break` | A-2 aynı, kod kısa (§4.2) | G S |
| C | C-1 Görme iki yerde | aynı lib, iki `when` | kale "gizlice gir": muhafız görür; kamp saklambacı: yoldaş ebe | G K S L |
| C | C-2 Alex import | `import`, ad alanı, `pub` | A-1 aynı; main.uw kısa | G K |
| C | C-3 `class Camp` | kullanıcı türü | iki kamp, her biri yer + gece; yükle | G K S |
| D | D-1 Babayla veda | `flow fn`, `wait`, `wait until` | kamera döner, baba konuşur, seçim, bekleme, yay elde | G K S |
| D | D-2 Sinematik yarıya | `wait` vs `after` | `cinema.uw` 35 → ≤18 satır, aynı görüntü | G S |
| D | D-3 Görev zinciri | `event`/`emit`, gün bekleme | köye git → konuş → 2 gün → olay | G K S |
| E | E-1 Başlangıcı ez | `override`/`disable` | Native prologu yok, kendi 3 sorun | G K L |
| E | E-2 Eşya / betik | `override item`, `wrap script` | kılıç hasarı yeni; savaş sonu +1 ganimet | G K L |
| E | E-3 Native değişti | parmak izi | ezilen kit kaydı değişince derleme durur | G |
| F | F-1 Köy menüsünü oku | `uw view menu.village` | sahibi bir seçeneği MS'e bakmadan anlatır | V |
| G | G-1 Dökülmüş Native | `uw new --native` | yeni oyun, savaş, kaydet/yükle Native gibi; turnuva dosyası silinince bağ hatası | K V L |
| H | H-1 Dalga arenası | `mission_template` tanımı | kendi şablon, 3 dalga, arada `wait` | G K S L |
| H | H-2 Parti hızı / `ms{}` | `game_*` dönüşü, kaçış kapısı | gece parti yavaş; bir işlem yalnız `ms {}` ile | G K S |
| I | I-1 Küçük dünya | `base empty`, `like`'sız `new` | §4.6: tek şehir/krallık/lord, lord dolaşır, konuşulur, ağaç yükselir | G K S L |
| J | J-1 Kendi varlığın | varlık klasörü | kendi modelli kılıç; menüde kendi müziğin | K |
| K | K-1 Ayar ekranı | std bileşenleri | mod seçenekleri kayıtta; envanter fiyata göre sıralı | G K S |
| L | L-1 Editörle / LLM | LSP, tanıtım dosyası | sahibi belgesiz yazar; 3 LLM × 3 görev derlenme oranı | K |
| M | M-1 Eski kayıt / 200 ajan | `.lock` uyumu, tick | v(A) kaydı açılır, A-2 listesi aynı; kare hızı kayıtlı | K L |
| N | N-1 Pilot dilim | hepsi | köy → oduncu → avcı baba → muhafız → veda | K S L |
| O | O-1 Tam tur | gerileme | bütün sınavlar tek deney turunda | hepsi |

**Gerileme seti (her durak sonu, 5 sınav, ~15 dk):** A-1 Alex (başlangıç + kayıt), A-2 yarış (konum + liste), A-3
değirmen (menü + gün), C-1 görme iki yerde (koşullu sistem), D-1 veda (`wait`). Bir durak sınavı yeniden yazdırırsa
(B-4, C-2, D-2) yeni sürüm setin yerine geçer, eskisi altın testte kalır. G/K/S kısmı her `cargo test`'te koşar.

## 4. (B) Altı sınav programı — v1 taslağı
Kullandığım v1 yapıları: `import lib.x (as y)` → `x.f()`, `pub`; `when <koşul> { on/every/while … }` koşullu sistem
bloğu (içindeki her dinleyicinin koşul bloğuna derlenir); `text`, `pos`, `yesno`, nesne türlü `var`, `list[N] of <tür>`,
`none`; erken `return`, `break`; `flow fn` + `wait D` / `wait until c` + `start f()`; `override`; `on game.<kanca>(…) ->
<tür>`; `new <tür> <ad> { alan = … }` (`like` isteğe bağlı); `base empty`. `// BOŞLUK:` = bugünkü `uw_core` yazamaz.

### 4.1 Alex başlangıcı (A-1 → C-2)
```uw
// lib/stamina.uw — a 0..100 pool on every agent; knows nothing about running
pub var agent.stamina = 100 in 0..100
pub fn refill(a: agent, r: rate) { a.stamina += r }  // BOŞLUK: `rate` (x per second) as a parameter, frame-scaled in a fn
// lib/run.uw — faster while `held` and stamina lasts; key and numbers are the caller's
import lib.stamina
pub fn step(a: agent, held: yesno, speed: percent, cost: rate) {
    if held and a.speed > 0.5 and a.stamina > 0 {
        a.speed_modifier = speed ; a.stamina -= cost
        return                                       // BOŞLUK: early return (B2.1)
    }
    a.speed_modifier = 100%
}
// main.uw — Alex: the context, the key, the start
import lib.stamina
import lib.run
const RUN_KEY = alt                                  // BOŞLUK: a key as a const value
const FACE = "0x00000004bf086143259d061a9046e23500000000001db52c0000000000000000"
var walked_in = 0
on game.start {
    player.name = "Alex"                             // BOŞLUK: survives the engine's face editor only in start_phase_2 (A1)
    player.face_keys = FACE
    player.add_gold(400)                             // + stats and gear as in today's main.uw
    player.relocate_near_party(party.town_6, 1)      // next to Praven
}
override menu.start_game_0 { on enter { screen.return() } }   // BOŞLUK: override (E1); today `on …enter` appends
on menu.start_phase_2.enter when walked_in == 0 {    // BOŞLUK: `when` on a menu enter
    walked_in = 1 ; mission.jump = mission_template.town_center
    scene.town_6_center.jump(0) ; screen.mission()
}
ui.bar stamina_bar { value = player.stamina  max = 100  position = bottom_left  size = (220, 14)  color = #3FA34D }
when in mission {                                    // BOŞLUK: `when` system block (C1)
    while true {
        stamina.refill(player.agent, 15 per second)  // BOŞLUK: namespace call (C4)
        run.step(player.agent, key.held(RUN_KEY), 150%, 35 per second)
    }
}
```

### 4.2 At yarışı (A-2 → B-4)
```uw
// lib/course.uw — n gates on the ground ahead of a position
pub var gates: list[8] of pos                        // BOŞLUK: list of positions
pub var count = 0
pub fn lay(from: pos, n: number, gap: number, flag: scene_prop) {
    count = n
    let p = from
    for k in 0..n {
        pos.move_y(p, gap)
        pos.set_z_to_ground_level(p)                 // the kit's position_set_z_to_ground_level (easy name: verify)
        gates[k] = p
        pos.spawn = p ; prop.spawn(flag)
    }
}
pub fn near(a: agent, k: number, radius: number) -> yesno {
    return game.distance_between_positions_in_meters(a.position, gates[k]) < radius
}
// lib/top.uw — keep the smallest numbers, smallest first
pub fn insert(best: list of number, t: number) {    // BOŞLUK: list parameter by reference; assigning a parameter
    for i in 0..best.length {                        // BOŞLUK: `.length`
        if best[i] == 0 or t < best[i] {
            (best[i], t) = (t, best[i])              // BOŞLUK: tuple assignment (B3.1)
            if t == 0 { break }                      // BOŞLUK: break
        }
    }
}
// main.uw — numpad 4 starts a race (foot or horse), numpad 5 shows the table
import lib.course
import lib.top
const START = numpad_4
const SHOW = numpad_5
var best: list[5]                                    // saved; 0 = no time yet
var next = -1                                        // -1 = not racing
var started = 0
on key.pressed(START) {
    course.lay(player.agent.position, 3, 3000, scene_prop.headquarters_flag_swadian)
    (next, started) = (0, mission.time)
}
while next >= 0 and course.near(player.agent, next, 3) {
    next += 1
    if next == course.count {
        let t = mission.time - started
        top.insert(best, t)
        display.message("Finished in {t} seconds!")
        next = -1
    }
}
on key.pressed(SHOW) { table.start() }                // BOŞLUK below: a field on a call result
screen table { on load { for i in 0..5 { ui.text("{i + 1}. {best[i]} s").position = (0.4, 0.6 - i * 0.05) } } }
```

### 4.3 Değirmen / bina (A-3)
```uw
// lib/building.uw — one building of a kind per party; each built one pays per day
pub var party.built = 0                              // a saved field on every party
pub var total = 0
pub fn can_build(v: party, price: number) -> yesno { return v.built == 0 and player.gold >= price }
pub fn build(v: party, price: number) { v.built = 1 ; total += 1 ; player.remove_gold(price) }   // BOŞLUK: `;`
pub fn pay(each: number) { if total > 0 { player.add_gold(each * total) } }
// main.uw — a mill in villages; the start must make the exam passable (Alex has 400)
import lib.building as mill                         // BOŞLUK: `import … as`
const PRICE = 300 ; const INCOME = 20
extend menu.village {
    option build_mill "Build a mill here ({PRICE} denars)" when mill.can_build(global.current_town, PRICE) {
        mill.build(global.current_town, PRICE)       // BOŞLUK: kit global typed `party` (B3.2)
        display.message("Your mill turns by the river. It will pay {INCOME} denars a day.")
    }
}
every 1 day { mill.pay(INCOME) }
```

### 4.4 Görme kütüphanesi iki yerde (A-4 → C-1)
```uw
// lib/sight.uw — who of a team sees a target. No context, no key, no message, no word "stealth".
pub fn sees(w: agent, t: agent, standing: number, crouched: number) -> yesno {
    let r = if t.crouch_mode != 0 { crouched } else { standing }
    if game.distance_between_positions_in_meters(w.position, t.position) > r { return no }   // BOŞLUK: early return
    return w.is_in_line_of_sight(t.position)
}
pub fn watcher(t: agent, team: number, standing: number, crouched: number) -> agent {
    for a in agent where a.is_alive and a.is_human and a.team == team and a != t {
        if sees(a, t, standing, crouched) { return a }    // BOŞLUK: return out of a for
    }
    return none                                      // BOŞLUK: `none` object value
}
// sneak.uw — use 1: sneak into a castle; the guards' team sees you
import lib.sight
var sneaking = 0
extend menu.castle_outside {
    option sneak_in "Sneak in over the wall" {      // BOŞLUK: a center's castle scene as a typed kit slot (verify)
        (sneaking, mission.jump) = (1, mission_template.visit_town_castle)
        global.current_town.castle_scene.jump(0) ; screen.mission()
    }
}
when sneaking == 1 {
    every 0.5 seconds {
        let w = sight.watcher(player.agent, 1, 25, 8)     // team 1 = defenders [HİPOTEZ, deney 4]
        if w != none { display.message("A guard has seen you!") ; sneaking = 0 }
    }
}
// hide_seek.uw — use 2: hide and seek in camp; companions are "it" after 20 s
import lib.sight
const PLAY = numpad_8
var hiding = 0 ; var started = 0
on key.pressed(PLAY) when hiding == 0 {
    (hiding, started) = (1, mission.time) ; display.message("Hide! They start looking in 20 seconds.")
}
when hiding == 1 and mission.time > started + 20 seconds {
    every 0.5 seconds {
        let w = sight.watcher(player.agent, player.agent.team, 15, 5)
        if w != none { display.message("{w.name} found you!") ; hiding = 0 }   // BOŞLUK: `;` two statements on a line
    }
}
```

### 4.5 Babayla veda: diyalog + kamera + bekleme (D-1)
```uw
// lib/vn.uw — a talk box: portrait, name, line, two choices; `answer` = last pick (1/2)
pub var open = 0
pub var answer = 0
var who: troop                                       // BOŞLUK: object-typed variable
var line: text ; var first: text ; var second: text   // BOŞLUK: text variables (B1)
pub fn say(t: troop, l: text, a: text, b: text) {   // BOŞLUK: text parameters (B1.4)
    (who, line, first, second) = (t, l, a, b)       // BOŞLUK: tuple assignment
    open = 1
    box.start()
}
screen box {
    var left: ui                                     // BOŞLUK: screen-local variable
    on load {
        ui.mesh_with_tableau_material(-1, tableau_material.game_party_window, who).position = (0.12, 0.08)
        ui.text("{who.name}: {line}").position = (0.30, 0.28)
        left = ui.button(first)
        left.position = (0.30, 0.10)
        ui.button(second).position = (0.60, 0.10)
    }
    on event_state_change(o) {
        answer = if o == left { 1 } else { 2 }       // BOŞLUK: `if` as a value
        open = 0
        presentation.duration = 0
    }
}
// farewell.uw — the scene, top to bottom (troop.alex_father: `new troop alex_father { … }`, §4.6 form)
import lib.vn
flow fn farewell(father: agent) {                    // BOŞLUK: flow fn (D2 state machine)
    let p = father.position
    pos.move_y(p, -600) ; pos.move_z(p, 250) ; mission.cam_set_mode(1, 0, 0)
    mission.cam_animate_to_position(p, 3000, 0)
    wait 3 seconds                                   // BOŞLUK: wait
    vn.say(troop.alex_father, "So the King's men want you. Take my bow.", "I'll come back.", "Come with me.")
    wait until vn.open == 0                          // BOŞLUK: wait until
    if vn.answer == 2 { vn.say(troop.alex_father, "My place is here, son.", "Goodbye.", "") ; wait until vn.open == 0 }
    player.add_item(item.hunting_bow)
    wait 2 seconds
    mission.cam_set_mode(0, 1500, 0)
}
var said_goodbye = 0
on mission.start when said_goodbye == 0 and mission.scene == scene.village_1 {   // BOŞLUK: kit names for "mission start" and "current scene"
    said_goodbye = 1 ; start farewell(troop.alex_father.agent)          // BOŞLUK: start; a troop's agent in this scene
}
```

### 4.6 Sıfırdan küçük tam dönüşüm (I-1)
```uw
// world.uw — empty base: one town, one kingdom, one lord, own troop tree. Fields: kit-meta/records/*.toml.
base empty                                           // BOŞLUK: empty base + hardwired records (trp_player, p_main_party…)
new faction north { name = "Kingdom of the North"  color = #3355AA }      // BOŞLUK: `new` without `like` (I2)
new troop north_recruit  { name = "North Recruit"  faction = faction.north  level = 4   upgrade_1 = troop.north_spearman }
new troop north_spearman { name = "North Spearman" faction = faction.north  level = 10  upgrade_1 = troop.north_guard
                           inventory = [item.spear, item.leather_jerkin] }
new troop north_guard    { name = "North Guard"    faction = faction.north  level = 18
                           inventory = [item.war_spear, item.mail_hauberk] }
new troop lord_bran { name = "Lord Bran"  troop_flags = [tf_hero]  faction = faction.north  level = 25 }
new party_template bran_host { name = "Bran's Host"  troops = [(troop.lord_bran, 1), (troop.north_guard, 20)] }
new scene hold_center like town_6_center { }        // terrain/props reused honestly until J
new party hold { name = "Hold"  party_flags = [pf_town]  faction = faction.north  position = (0, 0) }   // BOŞLUK: party fields (position, icon)
on game.start {
    party.hold.owner = troop.lord_bran               // the kit's slot (slots.json: verify name)
    let host = party.spawn_around(party.hold, party_template.bran_host)   // BOŞLUK: a spawn op's result as a value (B3)
    host.set_ai_behavior(ai_bhvr_patrol_party) ; host.set_ai_object(party.hold)
    player.relocate_near_party(party.hold, 1) ; player.add_troops(troop.north_recruit, 5)
}
on game.get_troop_wage(t: troop) -> number { return t.level }   // BOŞLUK: game_* hook with a return value (H2)
talk start -> close "Welcome to the Hold." when talker == troop.lord_bran   // BOŞLUK: $g_talk_troop as typed `talker`
```

## 5. Boşluk listesi (dil şartnamesine döner)
1. **Değerler (B):** `text` değişken/parametre/alan; nesne türlü `var`; `pos`, `list[N] of pos`, `none`; liste parametresi
   (başvuru), `.length`, parametreye atama; demet ataması; `if` ifade; çağrı sonucunda alan; tuş ve `rate` değer olarak;
   kit globali/slotu türlü (`current_town: party`, `castle_scene`, `talker`); sonuç veren kit işlemi (`spawn_around`).
2. **Akış (B/v1):** erken `return`, döngüden `return`, `break`; satırda `;`. 3. **Modül (C4):** `import … as`, `x.f()`,
   `pub`, ekran içi yerel. 4. **Koşullu sistem (C1):** `when <koşul> { … }`, menü girişinde `when`. 5. **Zaman (D):**
   `flow fn`, `wait`, `wait until`, `start`; görev başı ve geçerli sahne için kitin adları. 6. **Ezme (E):** `override
   menu.x { on enter }`. 7. **Kanca (H2):** `game_*` dönüşlü. 8. **Boş taban (I):** `base empty`, hardwired kayıtlar,
   `like`'sız `new` (27 tablo), `upgrade_1`/parti alanları. 9. **Motor sınırı adayı (A1):** ad/yüz `game.start`'ta kalıcı mı.

## 6. Yol haritası önerisi (sınav bakışından)
- A–O sırası korunur. **A8 `uw_sim` ilk sürümü** eklenir (oyunsuz ikiz yoksa B–D'nin 12 sınavı sahibinin oyun saatine
  biner; ilk ölçü A-2/A-3 senaryoları sim'de geçer). **Tuş tablosu** A5'e. **Gerileme seti** "Durak sonu taraması"na zorunlu.
- Boşluk 2 ve çağrı sonucunda alan B'ye; `when` bloğu ve modcunun kendi ad alanı C'ye açık madde (bugün ROADMAP'ta yok).

## 7. Riskler ve açık sorular
1. **`uw_sim` sahte yeşil verir.** Kapanış: A-2/A-3 oyun sonucu = sim sonucu mu; farkta sim düzeltilir; rapor "mantık
   yeşil" (sim) ile "motor yeşil"i (oyun) ayrı yazar.
2. **`alt` oyunun bir kontrolüyle çakışabilir** [HİPOTEZ]. Kapanış: Kontroller ekranı okuması (A5).
3. **Ad/yüz yaratma penceresinden sonra ezilir.** Kapanış: A1.2 deneyleri; sınırsa boşluk 9 "belgeli, kapanmaz".
4. **Kalede savunan takım numarası** (§4.4'te `1`). Kapanış: `visit_town_castle`'da ajan takımlarını basan tek deney.
5. **Bekleyen `flow` kayıtta.** Kapanış: veda ortasında kaydet/yükle; VISION varsayılanı "baştan oynar" doğrulanır.

## 8. Kırmızı çizgilerim
1. Oyunda çalıştırılmamış sınav "geçti" yazılmaz; G/K/S yeşili yalnız "oyuna hazır" demektir.
2. Bir sınav yazılamıyorsa boşluk genel yapıya döner (§5), `race`/`mill`/`sight` gibi bir kelimeye asla.
3. Kütüphane bağlam (tuş, sahne, takım, mesaj, fiyat) sabitlemez; aynı kütüphane iki yerde kullanılmadan C kapanmaz.
