# E2 / Koltuk 1 — Dil mimarı

> Perspektif Anayasası: Module System = Assembly, UW = Python. Mekanik kelime yok; motor kelimeleri kitten; sıfır tavan
> (1060 işlem, ~94 kanca, 27 tablo); Native üstü + sıfırdan. "Her şeyi kapsayamayız, her şeyi kapsatırız."

## 1. Tez

UW v1 = **statik türlü, süslü parantezli, Python okunurluğunda küçük bir dil; çalışma zamanı Warband motorudur.**
Sahibi programcıdır: tanıdığı kavramlar (tür, fn, sınıf, modül, olay, eşzamanlı akış) bire bir bulunmalı, MS kavramları hiç.
Benim bakışımdan en önemli üç şey:
1. **Tek değer/tür modeli.** Bugün tür üç yere dağılmış (`Scaled` M:281, `Option<String>` M:2687, `Arg` M:3855) ve bilinmeyen
   her şey sessizce "sayı" (M:2779). v1'de her ifadenin tek bir türü var; ölçek (×1000) türün parçası; bilinmeyen = hata.
2. **Üç zaman ekseni, karışmadan:** *derleme zamanı* (kayıt, sabit, üretim), *yükleme/kayıt* (saklanan durum, `.lock`),
   *çalışma zamanı* (fn, olay, akış). Her yapı tam bir eksene aittir; aynı sözdizimi ekseni bağlamdan değil kuraldan alır.
3. **Tek yol modeli: her şey `tablo.ad.üye`.** Native kaydı, kendi kaydın, sınıf örneğin, olayın, kancan aynı yol
   biçimiyle adlanır; `override`/`on`/`when` bu yolların üstünde çalışan üç genel fiildir. Native'e özel sözdizimi yok.

## 2. Dil v1 önerisi

Gösterim: **Anlam** = derleyici ne üretir. **P0** = hangi genel ihtiyacı kapsatır. **T** = turnusol ("derleyiciyi yazan bu
örneği hiç duymasaydı bu yapı yine olur muydu?").

### 2.1 Değer ve tür modeli

```uw
let hp: number = agent.health * 0.5     // number = 3 ondalıklı sabit nokta (bugünkü ×1000)
let id: int = troop.alex                 // int = motorun ham tamsayısı (id, bayrak, sayaç)
let flags = itp_type_one_handed_wpn | itp_primary      // bit işlemleri yalnız int'te
let ok: bool = agent.is_alive;  let p: pos = agent.position        // konum = değer; p.x
let (gold, debt) = party.money()         // demet: yalnız çok dönüş ve açma; saklanmaz
```
- Türler: `int`, `number`, `bool`, `text`, `pos`, nesne türleri (atlas tablolarının tekilleri: `agent`, `troop`, `party`…),
  `list[N] of T`, `table[K1, K2] of T`, kullanıcı `class`'ı, `fn(...) -> T`, `task`. `none` = nesne türünün "yok"u (-1).
- **Anlam:** `int` = bugünkü `Scaled::Engine`, `number` = `Scaled::Lang`; dönüşüm (`to_engine` M:2992) yalnız iki tür
  karşılaştığında ve **görünür kuralla** olur: `int` → `number` örtük (kayıpsız), `number` → `int` yalnız `int(x)` /
  `round(x)` ile. Kit getter'ının türü kitten (ops.json); `_id`/`_no` sezgisi (M:2814) kalkar.
- **P0:** x1000 sessiz hataları (E1-02 c), bayrak/bit işlemi (derlem N17), çok çıktılı ~25 kit işlemi (B3.1, N14), ilişki
  matrisi (N8). Python'un `int/float` ayrımı programcıya tanıdık. **T:** evet, her dilde var.
- **Metin taşıyıcısı (M4'ün en zor sorusu), üç katman:**
  1. *Geçici* (`let`, ifade ara sonucu, parametre): string yazmaç havuzu **fn başına** ayrılır (bugün küresel 8'li döner,
     M:3077 → 9. metin ilkini sessizce ezer). Çağrıdan önce canlı yazmaçlar saklanır/geri yüklenir; havuz taşarsa hata.
  2. *Kalıcı tekil* (`var title: text`): **zaten var** — gizli troop'un adı değerdir, `slots.lock [text]` (M:591-608,
     core_build.rs:294). E1-02'nin "metin saklanamaz" bulgusu yalnız `let`/alan için doğru.
  3. *Kalıcı çoğul* (`list[N] of text`, `var troop.nick: text`): aynı gizli troop yöntemi, **blok** hâlinde (N kayıt;
     nesne alanında kind'in kayıt sayısı kadar). Dinamik türlerde (`party`, `agent`) kapasite zorunlu:
     `var party.nick: text capacity 256`. [DENEY: troop adı kayıtta kalıyor mu — B1.8]
- **Konum:** geçici = `pos` yazmaç havuzu, metinle aynı fn-başı kural; kalıcı (`var camp: pos`, alan, liste) = dört
  sayı slotu (x, y, z, rot_z). Tam dönüş matrisi saklanmaz (bilinçli sınır, belgeli). Sabit nokta çarpanı derleyicinindir:
  modcunun `set_fixed_point_multiplier` çağrısı derleme hatası (yalnız `ms {}` içinde serbest).
- **Canlı değer:** `var` = saklanan durum (kayıtta kalır); `let` = yerel değer (kopya). Motora bağlı canlı ad
  (`agent.health`) her okunuşta yeniden okunur — yol bir değişken değil, bir *özellik*tir (Python `@property`). Yoklama yok.

### 2.2 İfade ve deyim

```uw
if a.health < 20 and not a.is_player { ... } else if ... { ... }
for i in 0..10 { if i == 3 { continue }  if done { break } }
while queue.length > 0 { ... }                  // deyim döngüsü
let x = if hard { 3 } else { 1 }                // if ifade olarak (tek ifadeli kollar)
assert gold >= 0, "negatif altın"               // yalnız --debug derlemesinde
```
- Yeni: `%`, `&`, `|`, `<<`, `>>` (int), `in` üyelik (`x in heroes`), `if`-ifadesi, `break`/`continue`, deyim `while`.
  Zincir karşılaştırma `a < b < c` (parse.rs:861) **hata** olur (bugün sessizce `(a<b)<c`).
- **Anlam:** `for` → `try_for_range/agents/parties/prop_instances`; `break` = döngü bayrağı + kalan deyimleri saran
  `try_begin` (Native kalıbı), `continue` aynı bayrağın tek yineleme hâli; `while` = üst sınırlı `try_for_range` + bayrak.
- **Madde başı `while` iki anlamlı** (E1-01 d2: madde düzeyinde "sürekli durum", deyimde yok). v1: `while` yalnız döngü;
  sürekli durum `when` bloğuna taşınır (2.6). **P0:** her algoritma (sıralama, arama, kuyruk). **T:** evet.

### 2.3 Fonksiyon

```uw
fn damage(a: agent, mult: number = 1) -> number { if not a.is_alive { return 0 }  return a.health * mult }
fn can_recruit(c: party) -> bool { return c.relation_with(player) > 10 }   // koşulda doğrudan kullanılır
fn best(l: list[16] of troop, by: fn(troop) -> number) -> troop { ... };  inline fn clamp(x: number, lo: number, hi: number) -> number { ... }      // çağrı yerinde açılır
```
- Parametre/dönüş her tür; varsayılan argüman; adlı argüman (`damage(a, mult = 2)`); erken `return` (B2.1); çok dönüş
  (`-> (int, int)`); özyineleme serbest (sayı yerelleri `:ad` betik-yereli, metin/konum havuzu çağrıda saklanır).
- **Anlam:** `fn` → `script_uw_<modül>_<ad>`, sonuç `reg0..regN` (çoklu), parametre `store_script_param`. `-> bool`
  dönen fn **koşul fonksiyonudur**: Native'in `cf_` betiği gibi başarısızlıkla döner; koşul konumunda doğrudan,
  değer konumunda `1/0` (N3). `fn(...) -> T` değeri = betik numarası, çağrısı dolaylı `call_script` (N13; sıralama,
  geri çağrım). `inline fn` = tür denetimli makro: `call_script` yok, 15 argüman sınırı yok, çağıranın koşul zincirine katılır
  (N2; A3.1 şüphesinin doğal çözümü).
- **P0:** derlem 13/17 modda betik değeri, 5 modda op-listesi döndüren yardımcı, 8/17 `cf_`. **T:** evet (genel fn modeli).

### 2.4 Nesne modeli: `class` ve var olan türler (tek nesne modeli)

```uw
var troop.loyalty: int = 50                  // var olan türe alan eklemek (bugün var: slot)
class Camp capacity 16 {
    place: pos
    nights: int = 0
    fn rest(self) { self.nights += 1 }
}
let c = Camp(place = player.party.position);  c.rest();  for k in Camp where k.nights > 3 { k.free() }
extend troop { fn is_lord(self) -> bool { return self.faction != none and self.is_hero } }   // yöntem ekleme
```
- **Tek kural:** her tür bir sınıftır. Motor türünün depolaması motor kaydı + slotları; kullanıcı sınıfının depolaması
  gizli tutucu üstünde slot bloğu (alan başına bir blok, sütun düzeni), örnek = blok içi indeks (`int` taşır).
  `var troop.x` = `extend troop { x: ... }` kısaltması. `for k in Camp` aynı `for t in troop` kuralı.
- **Anlam:** `Camp(...)` boş indeksi bulur (canlılık sütunu), `k.free()` bırakır; kapasite zorunlu (motorda yığın yok).
  Yerleşim `slots.lock`'ta (`[class.Camp]`), alan eklemek/silmek bugünkü kilit kuralıyla (yalnız büyür).
- Kalıtım yok (v1); yalnız `extend` (yöntem/alan ekleme) ve arayüz yok. Gerekçe: az yapı; derlemde kalıtım ihtiyacı yok.
- **P0:** VISION "kendi türünü tanımlama", C2/C3, derlem N12 (tutucu troop/parti dizileri: 01 module_troops.py:49367,
  06 warp:44). **T:** evet (C++ `struct` + yöntem).

### 2.5 Modül ve ad alanı

```uw
import systems.stamina;  import ui.widgets as w     // dosya systems/stamina.uw → ad alanı `stamina`
fn _helper() { }                         // `_` ile başlayan ad modül dışına kapalı (Python geleneği)
```
- Dosya = modül; `import` zinciri yalnız ulaşılan dosyaları derler (bugünkü budama, core_build.rs:92). Ad çakışması
  hata; dışa açıklık için yeni kelime (`pub`) yok — `_` kuralı derleyicide zorunlu. Modülün olayları ve değişkenleri
  modülün ad alanında (`stamina.value`); üretilen adlar `uw_<modül>_<ad>` (C5 kararlılığı).
- **P0:** sahibinin "kütüphane gibi dosya" notu, paket paylaşımı. **T:** evet.

### 2.6 Olay, koşullu sistem, bağlam

```uw
on mission.agent_hit(victim: agent, attacker: agent) when attacker.is_player { ... }
when global.in_hideout {                 // blok: içindeki bütün dinleyicilere aynı koşul
    on mission.frame { ... }
    every 1 second { ... }
}
when mission.template == mission_template.arena_melee { on mission.agent_killed(a: agent) { ... } }
class Watcher capacity 32 {              // örneğe bağlı dinleyici: her canlı örnek için çalışır
    eye: agent
    on mission.frame { if self.eye.can_see(player.agent) { ... } }
}
event quest_done(q: int);  emit quest_done(3);  on quest_done(q) { ... }    // kullanıcı olayı
```
- Üç dik parça: **`on`** (ne zaman), **`when`** (hangi koşulda; dinleyiciye, bloğa, seçeneğe, diyalog satırına, ezmeye aynı
  anlam), **çokluk** (sınıf içindeki `on` = her canlı örnek için). Yeni kelime yalnız `event`/`emit`.
- **Anlam:** `when` koşulu tetiğin koşul bloğuna (M:1948-1976). Koşul **derleme zamanında çözülebilen bağlam eşitliği**
  ise (`mission.template == mission_template.x`) derleyici dinleyiciyi yalnız o şablona koyar (`MissionTarget::Named`,
  lib.rs:63 — bugün üreticisi yok); bu bir **iyileştirmedir, anlam değişmez**. Sınıf dinleyicisi = dağıtıcı içinde canlı
  örnekler üstünde döngü. `emit` = dinleyicilerin derlenmiş betiklerine sıralı `call_script` (sıra = import sırası, belgeli).
- **Olay sonucu:** olayın kitte sonuç kanalı varsa (hooks.toml: `trigger_result`/`reg0`/`s0`) dinleyici `return v` yazar;
  aynı bağlamda iki dinleyici sonuç döndürürse derleme hatası. `game.trigger_result = …` (bugün) kalkar.
- **P0:** koşullu sistem (GUNDEM M2; sahibinin "sistemler yalnız modcunun dediği yerde"), gizlilik örneğini *kelime
  eklemeden* iki yerde kullanmak (C7), derlemin "tetik belirli şablonda" deyimi (E1-10 c4). **T:** evet (Qt sinyali + koşul).

### 2.7 Zaman: `wait` ve görevler (task)

```uw
fn farewell() -> task {                  // içinde wait olan fn bir task'tır; çağrı hemen döner
    camera.focus(father)
    wait 2 seconds
    wait until player.agent.position.distance(gate) < 3
    wait quest_done                      // kullanıcı olayını beklemek
}
let t = farewell();  t.cancel()
fn patrol(a: agent) -> task[16] { ... }  // aynı anda 16 kopya (örnek başına)
every 1 day { ... }                      // = sonsuz döngü + wait (şeker)
after 5 seconds { ... }                  // = tek wait'li task (şeker)
```
- **Tek ilkel `wait`**; `every` ve `after` onun kısaltması kalır (geriye uyum). Python üreteci/`async` gibi: `wait`
  yalnız `-> task` fn'de (derleyici sezer ve imzada ister; görünmez dönüşüm olmasın).
- **Anlam:** gövde `wait` noktalarında durum makinesine bölünür (adım global'i + bugünkü `detached_block`, M:2139, ve
  dağıtıcı, time.rs:124-197). Yereller task-başı gizli global'e (ya da `task[N]` için slot bloğuna) taşınır, `variables.lock`.
  Saat seçimi birimden: saniye/dakika = görev saati (görev bitince task **iptal**, varsayılan), saat/gün = oyun saati.
  Aynı task yeniden çağrılırsa: kapasite 1 ise yeniden başlar (bugünkü `after` kuralı, time.rs:112-117), `[N]` ise boş
  yuvaya; dolu ise çağrı `none` döner.
- **P0:** sinematik, VN, görev zinciri (D, pilot mod); derlemin "faz global'i + zaman damgası" deyimi (E1-03 d, 1257AD
  :3772-3790, process_mission_tmps.py:82). **T:** evet (her dilde coroutine).

### 2.8 Kayıt (record) bildirimi — 27 tablo, `like`'sız

```uw
new troop.alex {
    name = "Alex"; level = 10; faction = faction.player; agility = 14
    items = [item.practice_sword, item.leather_jerkin]
}
new item.my_sword like item.sword_medieval_a { thrust_damage = 25 pierce }
for (i, name) in enumerate(const VILLAGES) {   // madde düzeyinde for = derleme zamanı (2.10)
    new party.village_{i} like party.village_1 { name = name; position = (i * 4, 10) }
}
```
- Gövde artık **ham metin değil** (parse.rs:400-432, CB:282-295 köprüsü kalkar): alan adları `kit-meta/records/*.toml`
  şemasından, değerler derleme zamanında değerlendirilen UW ifadeleri (sabit, `const` fn, liste). `like` isteğe bağlıdır:
  önce kopyalar sonra alanları ezer; yoksa şemanın varsayılanları. Tablonun yolu `troop.alex` (son parça kesilmez, E1-01 c).
- `ty = "raw"` alanlar (scenes 10/11, triggers, scripts…) tiplendikçe açılır; tiplenmemiş alan `raw "..."` ile ve uyarıyla.
  Kod gövdeli tablolar (scripts, triggers, presentations, menus, dialogs, mission template tetikleri) kayıt değil
  **kendi yapılarıyla** tanımlanır (`fn`, `on`, `screen`, `menu`, `talk`): yeni kayıt sözdizimi onlara uygulanmaz.
- Kimlik aralıkları (`kingdoms_begin..end`, E1-04 c): `new faction.x in faction.kingdoms` — aralığa ekleme, kitin aralık
  sabitlerinden; derleyici sınırı kaydırır ve Native'in aralık kullananlarını raporlar [DENEY E4].
- **P0:** I (sıfırdan dünya), derlem N4, 04/07 modların binlerce satırlık konumsal tuple'ları. **T:** evet (struct literal).

### 2.9 Native'i ezmek: tek fiil `override`

```uw
override item.practice_sword { thrust_damage = 30 pierce }          // alan düzeyi (replace_field)
override script.game_get_troop_wage(t: troop, p: party) -> int {    // game_* kancası, dönüş değeriyle
    return native(t, p) * 2                                          // native(...) = orijinal gövde (sarma)
}
override menu.town.option.trade when player.gold > 100             // seçenek koşulu ekle
override menu.start_game_1 { }                                      // boş gövde = kapatmak (kayıt yerinde kalır)
override dialog.start[3] { text = "Dostum!" } when troop.relation(this) > 10
```
- `wrap` ve `disable` ayrı kelime **değil**: sarma = gövdede `native(...)` çağrısı (C++'ta taban sınıf çağrısı, Python
  `super()`), kapatma = boş gövde / `when false`. Kayıt asla listeden silinmez (id = liste konumu).
- `on game.<kanca>` = dinleyici ekler (çok, dönüşsüz); `override script.game_*` = tek sahip, dönüşlü. Aynı kaydı iki
  modül ezerse hata; aynı kaydı `native()` ile sararlarsa zincir sırası import sırasıdır ve raporlanır.
- **Adsız diyalog satırının kimliği:** kanonik ad `dialog.<state>[n]` = o state'in kitteki n. satırı (atlas çıkarır;
  hazırlık satırları sayılır). Yanında okunur seçici `dialog.start["Good day, {playername}"]` (metinle; derleyici n'ye
  çözer, iki eşleşme hata). Her ezme **parmak izi** taşır: `native.lock`'a (tablo, ad, kayıt içeriğinin özeti, kit_hash)
  yazılır; kit değişip özet tutmazsa derleme dosya:satırla durur (VISION "Native değiştiyse durur").
- **Anlam:** `uw_runtime.py` hazır ilkelleri (`replace_field` :110, `replace_body` :115, `prepend_ops/append_ops`
  :119-123, `change_option` :257); `native()` = Native gövdesini gizli `script_uw_native_<ad>` olarak kopyalayıp çağırmak
  (op listesi değer olarak kopyalanır). Boş `overrides` alanı ve D4b hatası (lib.rs:178, core_build.rs:246) kalkar.
- **P0:** E durağının tamamı + H2 (`game_*` dönüş). Derlem: Diplomacy satır içi ekleme, M&H `InsertBefore` (E1-05 d).
  **T:** evet (Python'da her adı yeniden bağlayabilirsin; C++ `override`).

### 2.10 Derleme zamanı: `const`, madde düzeyi `for/if`, `inline`

```uw
const TIERS = [(troop.swadian_recruit, 1), (troop.swadian_footman, 2)]
if build.debug { on key.pressed(key.f12) { debug_menu.jump() } }   // madde düzeyinde if = derleme zamanı
inline for (t, lvl) in TIERS { t.set_slot_level(lvl) }             // fn içinde açılım
```
- **Kural (yeni kelime yok):** madde düzeyinde (fn dışında) çalışma zamanı yoktur, o yüzden orada `for`/`if` her zaman derleme
  zamanıdır; kayıt, seçenek, dinleyici, menü üretir. Gövde içinde açılım isteniyorsa `inline for`/`inline if`; `inline fn`
  makrodur (2.3). Tek kelime `inline`, üç kullanım. `build.debug` ve `uw build --define x` derleme bayrakları.
- Menüde `option for x in <const liste>` = derleme zamanı üretim; diyalogta `reply for t in troop where …` = motorun
  `repeat_for_troops`'u (çalışma zamanı) — **kural koleksiyonun türünden**: `const` → üret, motor türü → motor yineler.
- **P0:** derlemin 1 numaralı eksiği (E1-13 §0: N1, N2, N5, N6, N15, N16). **T:** evet (Zig `comptime`, C++ `constexpr`).

### 2.11 Hata modeli

- **Derleme:** katı (VISION). Bilinmeyen tür/ad, örtük `number→int`, zincir karşılaştırma, havuz taşması, iki sonuç
  döndüren dinleyici, parmak izi uyuşmazlığı = hata; hata `dosya:satır:sütun` + "şunu mu demek istedin" (bugün sütun yok,
  parse.rs:135). Bir hata dosyanın gerisini öldürmez (bugünkü `recover`, iyileştirilir).
- **Çalışma:** motorda istisna yok; v1'de de yok. Başarısızlık `-> bool` fn ve `none` ile değer olarak taşınır. Tanımlı
  davranış: liste dışı okuma 0, yazma yok; `x / 0` debug derlemede `assert` mesajı, normalde 0. `assert` yalnız `--debug`.
  Log satırı kaynağın `dosya:satır`'ını taşır (`Patch.origin` sarıcıya yazılır; LLM'e yapıştırılabilir log).

### 2.12 Kaçış kapısı ve eski ön yüzün emekliliği

- `ms { (agent_set_speed_modifier, a, 120) }`: satır içi MS; UW adları (`a`) yerel değişkene bağlanır. Uyarı: "bunun UW
  karşılığı var: `a.speed_modifier = 120`".
- **`uw_syntax`/`uw_lower` emekliliği — üç adım:** (1) kayıt gövdesi uw_core'da (2.8) → CB:282-295 köprüsü kalkar; kayıt
  şemaları `uw_check`'ten ayrı bir `uw_records` kütüphanesine taşınır (doğrulama kalır, ön yüz gider). (2) eski ön yüzün
  tek başına bildiği her şey genel yapıyla: `override` (2.9), `area`/`on enter area` = `when p.distance(...)` + kullanıcı
  olayı, `attempt/require` = `-> bool` fn, `save` = `var`, `dialog` = `talk`. (3) `uw migrate <eski dosya>` çeviricisi,
  bütün `examples/` uw_core'da, sonra iki crate silinir. Zaman: E durağının sonu (override gelmeden silinemez).

## 3. Yol haritası önerisi

A–O korunur; değişiklikler (gerekçe: yapılar birbirinin ön koşulu):
- **B0 (yeni, B'nin ilk adımı): Tür çekirdeği.** Tek `Ty` enum'u, `int/number` ayrımı, tür hatası tek yerden; tam EBNF
  `parse.rs`'ten çıkarılıp CORE-v0 §3'e yazılır ve dondurulur. B1 (metin) bunun üstüne kurulmazsa ×1000 hataları üç katman
  metinde çoğalır.
- **B'ye ek:** `break/continue/while`, bit işlemleri, `-> bool` fn, fn değeri, çok dönüş (N3/N13/N14 — hepsi fn kimliği).
- **C sırası:** C4 modül → C1 `when` → C2 `class` (sınıf dinleyicisi C1'e dayanır). **C9 (yeni): derleme zamanı**
  (`const` liste, madde düzeyi `for/if`, `inline`). Derlemin 1 numaralı eksiği; D'deki sahneler ve E'deki toplu ezmeler bunu kullanır.
- **D:** `task` modeli (2.7) ile; `every/after` şeker olarak yeniden yazılır (davranış testleri aynı kalır).
- **E'ye çekilenler:** kayıt gövdesi UW ifadesiyle (2.8) E'nin ilk adımı (`override item.x { alan = … }` aynı sözdizimi);
  **H2 (`game_*` dönüşü) E'ye** taşınır (aynı `override` yapısı); eski ön yüz emekliliği E'nin son adımı.
- **H6 (görev şablonu) I'dan önce, E'den sonra:** artık kayıt bildirimi + `on` ile yazılan bir kayıt; ayrı yapı gerekmez.
- **A'ya ek adım:** "eski kayıt açılıyor mu" deneyi (E1-10 S1) şimdi; bütün `.lock` kararları buna yaslanıyor.
- **M'ye ek:** `migrate N { }` (kayıt göçü, N10) — sürüm global'i; [DENEY: yüklemede ilk çalışan tetik].

## 4. Riskler ve açık sorular

| Soru | Kapanış |
|---|---|
| Gizli troop adı kayıtta kalıyor mu, kaç troop'a kadar (metin listesi, alan bloğu)? | B1.8 oyun deneyi: 500 gizli troop'lu derleme, kaydet/yükle |
| `int/number` ayrımı sahibine yük mü? | Alex + 3 sınavı yeniden yaz; açık `int(...)` sayısını say (hedef ≤ 2/dosya) |
| fn-başı yazmaç havuzu + çağrıda saklama: maliyet ve özyineleme doğruluğu | altın test: özyinelemeli metin fn + kit derlemesi + oyunda çıktı |
| `while` sonsuz döngü motoru dondurur; üst sınır ne olmalı? | kitte `try_for_range` sınırı/hızı ölçümü; debug'da sınır aşımı mesajı |
| Görev saatli `task` sahne değişince / kayıtta (VISION: sinematik baştan) | D1/D6 deneyi: sahne geçişi + task ortasında kaydet/yükle |
| `dialog.<state>[n]` başka mod satır eklerse kayar | parmak izi testi: Native'e satır eklenmiş kitle derleme durmalı |
| `native()` kopyası Native'in kendi `call_script` döngülerinde (özyineleme) doğru mu | `game_start` + `game_get_troop_wage` sarma sınavı, oyunda |
| `when` bağlam iyileştirmesinin yanlış daraltması | altın test: eşitlik dışı koşulda daraltma YOK |

## 5. Kırmızı çizgilerim

1. **Sessiz tür yok.** Bilinmeyen tür "sayı" sayılmaz (M:2779 kalkar); `int`/`number` örtük daralmaz; havuz sessiz ezilmez.
   Her ifadenin derleyicide tek bir türü olur, yoksa hata.
2. **Bir anlam, bir yapı.** Aynı iş için iki ön yüz, iki `while` anlamı, üç `ui.` anlamı (E1-08 b), `wrap`+`disable`+`override`
   üçlüsü olmaz; v1 sonunda tek ayrıştırıcı (`uw_core`) kalır. Yeni yapı, var olan bir yapının genellemesiyle karşılanamıyorsa eklenir.
3. **Derleyicide mekanik ya da Native adı yok.** Kanca, tablo, alan, olay adları yalnız atlas/kitten; `inline`, `when`,
   `override`, `task` gibi her yeni kelime turnusolden geçmiş genel bir dil kavramıdır. Kayıt gövdesi ham metin olarak kalmaz.
