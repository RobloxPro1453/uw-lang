# E2 Koltuk 5: Native üstüne küçük mod yazan sahibi (kullanıcı)

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Derleyiciye mekanik kelime yok; motor kelimeleri
> kitten; sıfır tavan; hem Native üstü hem sıfırdan. Turnusol: "derleyiciyi yazan bu örneği hiç duymasaydı bu yapı yine
> olur muydu?" Bu dosyadaki her yapı bu soruyla sınandı; mekaniğe ait her kelime örnek dosyanın içindedir, dilde değil.

Bakış: sahibi (programcı; MS'i 12 LLM'le öğrenemedi; gösterimle öğrenir). "Oh be": ekle/çıkar tek satır, haritada başla
5 dakika, "oyunda olmadı"nın cevabı bir komut. Kanıt: `examples/alex` (YALNIZ okundu), `E1/12-arac-saha.md` (20 özellikten oyunda 4 onaylı, 3 başarısız, 12 bekliyor).

## 1. Tez

1. **Sessizlik en büyük düşman.** Bugün `--debug` çekirdekte yok sayılıyor (E1/12 A4), eski sözdizimli projeler `check`te
   ne "ok" ne hata basıyor (B2), değirmen seçeneği görünmüyor ve nedeni elle bile bulunamadı (B4 #3). v1'in ilk sözü:
   **derlenen ama hiçbir şey yapmayan kod yoktur; oyunda olmayan şeyin nedeni bir komutla görünür.**
2. **Tek isim, tek nesne, okunur ad.** `player.agent.position`, `troop.player`, `party.town_6`, `global.g_talk_troop`
   aynı kafada dört ayrı dünya. v1: `player.position`, `party.praven`, canlı takma ad (`let talker = …`).
3. **Dosya = kütüphane, `main.uw` = içindekiler listesi.** Bir özelliği açmak/kapamak `main.uw`'de tek `import` satırı;
   bir sistem yalnız modcunun söylediği yerde çalışır (gizlilik "her yerde" hatası, B4 #4, dilin varsayılanından doğdu).

## 2. Dil v1 önerisi (her yapı bir Alex dosyasının yeniden yazımıyla; satırlar yorum/boş dahil elle sayıldı)

### 2.1 Modül, import zinciri, koşullu sistem (stealth.uw: 29 satır → 8 + 10, ikinci kullanım +8)

Kural: yalnız `main.uw` ve onun `import` zinciri derlenir (bugün her `features/*.uw` kendiliğinden etkin); bir dosyanın
olay blokları (`on/every/while`) dosya import edilince etkinleşir. Koşul her olay bloğundaki genel `when` (bugün
`on mission.*`'ta var; `every`/`while`'a genişler). Ayrı "sistem" kelimesi yok: `when` + modcunun `var`'ı yeter (turnusol:
geçer). Ad alanı: `sight.sees`; `_` ile başlayan ad dosyaya özel (`pub` yok).

```
// lib/sight.uw — who sees whom. Runs nowhere by itself: no on/every/while here.
fn sees(w: agent, t: agent, near: number, far: number) -> bool {
    let range = far
    if t.crouch_mode != 0 { range = near }
    return w.is_alive
       and w.position.distance_in_meters(t.position) < range    // kit: get_distance_between_positions_in_meters
       and w.is_in_line_of_sight(t.position)
}
// features/sneak_in.uw — only in the scene the modder's own menu option opens
import lib.sight
var sneaking = false            // set to true by this mod's "Sneak in" option, false on mission end
var seen = false
every 0.5 seconds when sneaking {
    let now = false
    for a in agent where a.team != player.team and sight.sees(a, player, 8, 25) { now = true; break }
    if now and not seen { display.message("You have been seen!") }
    seen = now
}
```
İkinci kullanım (sahibinin saklambaç örneği) aynı kütüphane, başka koşul, başka "kim": `features/hide_seek.uw`
8 satır (`every 0.5 seconds when hide_and_seek { for a in agent where a.is_ally … sight.sees(a, player, 4, 12) … }`).
Derleyici "gizlilik" bilmez; `player` agent beklenen yerde ajan yönüne çözülür (2.2). **Yöntem çağrısı kuralı**: ilk
parametresi o türden olan her kit işlemi o değerin yöntemi gibi yazılır; kısa ad (`distance_in_meters`) ops.json'a
kolay ad olarak girer (önerim, ad kuralı 1. koltuğa açık). Açıp kapamak: `main.uw`'de `import features.sneak_in` satırı.

### 2.2 Tek nesne modeli ve canlı ad (friend.uw: 13 → 3; headcount.uw: 23 → 8)

`player` tek nesnedir: `player.gold` (birlik yönü), `player.position`/`player.team` (görevdeki ajan yönü),
`player.party` (ana parti). Bir özellik birden çok yönde varsa derleyici "hangisi?" diye hata verir, sessiz seçmez.
Görev dışında ajan yönü okunursa: derlemede uyarı yok ama `--debug`'da oyunda mesaj (bkz. 2.9).
Üst düzey `let` **canlı addır**: her okunuşta yeniden hesaplanır (Python property). Elle yenileme (`every 1 second`) yok.

```
// friend.uw sonrası
let talker = global.g_talk_troop                     // live: always the troop you are talking to
talk start -> lord_start "Ah, {player.name}, my friend! It is good to see you."
    when talker.occupation == slto.kingdom_hero and talker.player_relation > 10
```
```
// headcount.uw sonrası
let friends = count a in agent where a.is_alive and a.is_human and a.is_ally
let foes    = count a in agent where a.is_alive and a.is_human and not a.is_ally
ui.text headcount { label = "Friends: {friends}   Foes: {foes}"   position = top_left   color = #E8D9A0 }
```
`count … where` genel toplama ifadesidir (`sum`, `min`, `max`, `any` aynı kalıp); `for … where` zaten var.

### 2.3 Okunur adlar (main.uw'de `party.town_6` = Praven)

Atlas her kaydın kitteki görünen adını bilir. v1: görünen addan türetilen takma ad (`party.praven`) yalnız **atlasta
tekse** üretilir; çakışmada derleyici adayları listeler; kit kimliği (`town_6`) hep geçerli. Ad kitten okunur, uydurulmaz
(kural 4). Editörde `town_6` üstünde "Praven (town)"; `uw find Praven` iki yönde çalışır.

### 2.4 Native ezme: `on X` ekler, `override X` koyar, `disable X` boşaltır (main.uw: 50 → 18; bütün statlarla 25)

Sahibinin 1. saha sonucu (Praven'de başlamıyor) sözdizimi eksikliği değil, **iki ayrı şeyin karışması**: (a) çekirdekte
ezme yok (`core_build.rs:249`), (b) karakter ekranı + yüz editörü adımı motorda, iki deneyle atlatılamadı
(`docs/bilgi/baslangic-akisi.md:20-28`). Ama deney b (aynı dosya :10) "menü 0'da haritaya geç = bütün zincir atlanır,
`game_start`'taki konum kalır" diyor. Yani haritada başlamak bugün de mümkün; eksik olan sahibinin bunu **bilmesi**.

```
// main.uw sonrası (haritada başlangıç; sokakta başlangıç A1 deneyine bağlı)
import features.sprint                // sprint imports stamina itself; writing both is fine
import features.mill
const FACE = "0x00000004bf086143259d061a9046e23500000000001db52c0000000000000000"

on game.start {
    player.name = "Alex"
    player.face_keys = FACE
    player.raise_attribute(ca.strength, 3)    // ... the other raise_* lines as today
    player.add_gold(400)
    player.add_items(item.linen_tunic, item.wrapping_boots, item.sword_medieval_a)
    player.equip_items()
    player.relocate_near_party(party.praven, 1)
}

override menu.start_game_0 {
    on enter { screen.map() }         // Native's questions, creation chain and prologue never open
}
```
Anlam: `override menu.X { … }` yazılan alanları değiştirir, yazılmayanlar Native kalır (`uw_runtime.replace_field`/
`replace_body` hazır, E1/05). `disable menu.X.option.Y` seçeneği boşaltır, listeden silmez (id kayması yok).
`override script.X` gövdeyi değiştirir; `wrap script.X { … original() … }` Native gövdesini çağırarak sarar (2.10).
**Derleme raporu zorunlu**: "start_game_0: Native'in enter'ı boştu; seçenek 'Continue...' artık ulaşılamaz; menü
start_game_1..4, start_phase_2 hiçbir yerden açılmıyor." (bugün eski yolda var: `build.rs:243-280`). Parmak izi:
ezilen kaydın içeriği değişirse derleme durur (VISION 2026-11-15). Geri almak = satırı silmek.
`player.add_items(a, b, c)`: değişken sayıda argüman, kit işlemi tek tek çağrılır (genel kural, 4 satır kazanç).

### 2.5 Adsız diyalog satırının kimliği

Native diyalog satırının adı yok (E1/05 c). Öneri: kararlı ad = `dialog.<başlangıç durumu>.<o durumdaki sıra>`
(`dialog.start.12`), `native.lock`'ta metin + içerik özeti ile saklanır; kit değişince "dialog.start.12 artık
'…' değil" hatası. Modcu adı **ezberlemez**: `uw find "good to see you"` ya da editörde satırın metnine tıklayınca ad
gelir. `override dialog.start.12 { text = "…" }`, `disable dialog.start.12`. `talk` bugünkü gibi önüne ekler.
Açık çatışma: VISION:25 "start'ı oyunun başı sandım" diyor; durum adı kitten gelir, yeniden adlandırma derleyici
kelimesi olur. Çözüm adlandırma değil açıklama: hover "start = a talk opens", hata metinleri bunu söyler.

### 2.6 Tür modeli: konum değeri, liste, `break` (race.uw: gate_x/gate_y kalkar; add_time 15 → 7)

Türler: `number`, `bool`, `text`, nesne türleri (atlas tablosu: `agent`, `troop`, `party`…), `position`, `list[N] of T`,
kayıt (`record`). Tür bilinmiyorsa **hata**, sessiz "sayı" değil (bugün `expr_kind` → `None`, E1/02 c).
`position` değişkende, listede, parametrede, dönüşte durabilir (derleyici yazmaç/slot kaydını kendi yapar).
`notes.uw` zaten `var title: text` ve `+=` ile derleniyor; metin değişkeni v1'de kayıtta kalır (deneyle doğrulanmalı).
```
var gates: list[3] of position              // ... in the numpad_4 block:
    let p = player.position
    for k in 0..3 {
        p.move_y(3000)                       // 30 m ahead
        p.set_z_to_ground_level()            // kit: position_set_z_to_ground_level (A2, sahibinin 2. maddesi)
        gates[k] = p
        prop.spawn(scene_prop.headquarters_flag_swadian, p)
    }
    if player.position.distance_in_meters(gates[next]) < 3 { … }   // in the racing block
fn add_time(t: number) {                     // keep the five best, smallest first
    let carry = t
    for i in 0..5 {
        if best[i] == 0 { best[i] = carry; break }
        if carry < best[i] { let old = best[i]; best[i] = carry; carry = old }
    }
}
```
`break`/`continue` her döngüde; `while <koşul> { }` **deyim** olarak döngüdür. Çakışma: bugün üst düzey `while` =
"koşul doğruyken her karede". Öneri: üst düzeyde `while` kalır (Alex'in 8 dosyası kullanıyor), gövde içinde `while`
döngüdür; bağlam ayırır, hata mesajı ikisini söyler. Demet/çoklu dönüş: `fn f() -> (number, number)`, `let (a, b) = f()`
v1'de olsun; kayıt dönüşü onu kapsıyorsa demet ertelenebilir.

### 2.7 Kayıt (record) ve yeni tablo kaydı (guards.uw 11 → 11, ama `like` zorunlu değil)

```
new troop river_guard {                    // without `like`: every field has the kit schema's default
    name = "River Guard"
    plural_name = "River Guards"
    like = troop.swadian_recruit           // optional: copy the rest from a Native record
}
record Camp { place: position, nights: number, owner: troop }
var camps: list[8] of Camp
```
27 tablonun hepsi `new <tablo> ad { alan = … }` ile; alan adları `kit-meta/records/*.toml`'dan; eksik zorunlu alan
derleme hatası ve "şunları yaz" listesi. `record` modcunun kendi türüdür (slot/global dizi, `slots.lock`).

### 2.8 Zamanda akan kod `wait` (cinema.uw: 35 → 18)

```
var started = 0
screen chapter {
    on load { let t = ui.text("Chapter I - The Road to Praven"); t.position = (0.33, 0.75) }
    on run  { if mission.time > started + 6 seconds { presentation.duration = 0 } }
}
while key.pressed(numpad_3) {
    let p = player.position
    p.move_y(-800)                         // 8 m behind you
    p.move_z(400)                          // 4 m up
    mission.cam_set_mode(1, 0, 0)
    mission.cam_set_position(p)
    p.move_y(1600)
    mission.cam_animate_to_position(p, 6000, 0)
    started = mission.time
    chapter.start()
    wait 6 seconds                         // locals and the rest of the block resume here
    mission.cam_set_mode(0, 500, 0)
}
```
`playing` bayrağı ve ikinci `while` (elle durum makinesi) kayboldu. Anlam: derleyici gövdeyi adım global'i + D2
dağıtıcısıyla böler, `let`'leri gizli global'e taşır. Sahibi için üç kural, hata mesajında da yazar: (1) görev biterse
bekleyen akış iptal; (2) aynı akış beklerken yeniden tetiklenirse baştan başlar (bugünkü `after` gibi); (3) kayıtta
bekleyen akış yok sayılır. Bunlar dışı (`wait until`, kendi olay) sahibinin küçük modları için ikinci öncelik.

### 2.9 Hata modeli ve araçlar (sahibinin en çok istediği bölüm)

**Derleme hatası** `uw_diag` biçiminde (bugün tek satır, E1/12 A2): dosya:satır:sütun, kaynak satırı, işaret, öneri,
ve **ne yapmalı** cümlesi:
```
error[E0412]: 'agent.speed' can only be read
  --> features/sprint.uw:6:5
   |  agent.speed = 2
   |  ^^^^^^^^^^^ the kit has agent_get_speed but no agent_set_speed
   = try: player.speed_modifier = 150%   (kit: agent_set_speed_modifier)
```
**Sessizlik yasağı** (derleme hatası olur): yok sayılan bayrak (`--debug`), işe yaramayan blok (import edilmemiş dosyada
`on`), eski sözdizimli proje (`mod` satırı: "v1 bunu okumaz, `uw migrate`"), hiç tetiklenmeyecek olay
(`on mission.on_init_item` görev şablonuna konuyor, E1/03).
**`uw build --debug`** (çekirdekte): her menü seçeneği, `talk` satırı ve `when`'li olay için koşulun **her parçası**
ayrı hesaplanıp başarısız olunca oyunda mesaj basılır:
`[uw mill.uw:20] village/build_mill hidden: player.gold >= 500 yes; has_mill(current_town) == 0 NO (= 1)`.
Değirmen gibi "seçenek görünmüyor" sorununun cevabı bu tek satırdır. Ayrıca liste taşması, sıfıra bölme, görev dışında
ajan okuma `--debug`'da dosya:satırlı mesaj; normal derlemede maliyet yok.
**`uw log`**: `rgl_log.txt`'i okur, son oturumun betik hatalarını UW kaynağına (dosya:satır) eşler, LLM'e
yapıştırılacak kısa paket basar. **`uw why <şey>`** (statik): "`menu.village` seçeneği `build_mill` şu koşulla görünür;
`global.current_town`'ı Native `village` enter'ında atar (module_game_menus.py:7344)".
**`uw run`**: derle + kur + Warband'ı modla aç. **Saha sonucu**: `uw tried mill fail "seçenek yok"` CHECKUP kuyruğuna satır yazar; deney listesi
(`uw tries`) bekleyen sınavları "tuş, nerede, ne görülmeli" ile basar (ROADMAP A5'in araç hâli).
**Editör**: LSP; `player.` yazınca bütün yönlerin alanları; `town_6` üstünde "Praven"; diyalog satırı adı hover'da;
kaydedince `uw check` hatası satırında; "bu kit işleminin UW adı ne" araması (`uw explain jump_to_scene`).
Hata ve ipucu metinleri İngilizce (açık depo), `uw explain E0412 --tr` Türkçe uzun açıklama.

### 2.10 Diğerlerine tavrım (kısa)

- **`game_*` kancaları**: `wrap script.game_get_troop_wage(t: troop) -> number { return original() * 2 }`;
  dönüş kanalını (reg0/`trigger_result`/s0) derleyici `kit-meta/hooks.toml`'dan seçer, modcu bilmez. Ayrı söz yok.
- **`comptime`/makro**: v1'de yok; `const` ifadeleri ve sabit listeler yetiyor, makro LLM'le öğrenmeyi zorlaştırır.
- **Görev şablonu**: tablo kuralıyla (2.7: `new mission_template …`); `when mission.template == …` olay koşulu olarak.
- **`uw_syntax` emekliliği**: `menu_demo`/`praven_start`/`sahibindenemesi` v1'e çevrilip altın teste girer, eski ön yüz silinir.

## 3. Yol haritası önerisi (A–O korunur; sıra ve ekler)

1. **A önce, ama A6 (araç) A'nın ilk işi**: `uw build --debug` çekirdekte + derleme hatası biçimi + `uw log`. Gerekçe:
   değirmen (A3) bu araç olmadan yine "elle teşhis" kalır (E1/12 B4 #3); her sonraki durak bu araçla daha ucuz kapanır.
2. **A1'de deney b'yi ilk dene**: menü 0'da `screen.map()` + her şey `game.start`'ta; C ekranı kipi ne oluyor? Geçerse
   "5 dakikada haritada başla" bugünkü dille kapanır; sokakta başlangıç kanıtlı motor sınırı olarak belgelenir.
3. **E'nin "küçük ezme" dilimi (menü/seçenek/betik `override`/`disable`/`wrap` + rapor + parmak izi) D'den önce**: Native
   üstü modcu için başlangıç ve seçenek kaldırma `wait`'ten daha sık. Diyalog ve kayıt tabloları E'nin ikinci yarısı.
4. **C (import/`when`) B ile birlikte**: import zinciri Alex'in düzenini değiştirir; B'nin tür işi biterken değil önce.
5. **Eksik adımlar**: (a) her durağın bitti ölçüsüne "sessizce yok sayılan bir şey kaldı mı" taraması; (b) her sınava 1
   dakikalık "dene" kartı + isteğe bağlı GIF (gösterimle öğrenme A'dan başlar, N'yi beklemez); (c) okunur adlar (2.3) B'de.

## 4. Riskler ve açık sorular (her biri neyle kapanır)

- **Deney b'de C ekranı yaratma kipinde mi?** Kapanış: A1.2(a) oyun deneyi; sahibi C'ye basar, ad değişiyor mu bakar.
- **Canlı `let` maliyeti** (`count a in agent` her UI karesinde): 200 ajanlı savaşta kare süresi ölçümü.
- **Görünen ad çakışması** (aynı adlı iki köy/lord): atlas taraması; çakışma %5'i geçerse yalnız editör hover'ı kalır.
- **Diyalog sıra adı kırılgan** (başka mod önüne satır koyarsa `start.12` kayar): iki modlu `native.lock` altın testi.
- **`--debug` koşul parçalama** yan etkiyi iki kez çalıştırabilir: yalnız yan etkisiz ifadede parçala; altın test.
- **Metin değişkeni kayıtta kalıyor mu** (`notes.uw`): oyun deneyi, kaydet-yükle.
- **Üst düzey `while` (sürekli) ile gövde `while` (döngü) karışıklığı**: 3 LLM'e aynı görev; yanlış yazım oranı ölçüsü.

## 5. Kırmızı çizgilerim

1. **Sessizce yok sayılan hiçbir şey.** Bayrak, blok, sözdizimi, olay: ya çalışır ya derleme hatası/uyarısı verir.
2. **Aynı şey için iki ad zorunluluğu.** Oyuncu `player`'dır; `troop.player` / `player.agent` ayrımını modcuya
   dayatan bir v1 kabul etmem (kit kimliği isteyene açık kalır).
3. **Başlangıcı ya da bir mekaniği kapatan özel kelime** (`skip_intro`, `disable(native.character_creation)`). "5 dakika"
   ölçüsü genel `override`/`disable` + derleme raporu + belgedeki tek örnekle karşılanır; acil diye kural bozulmaz.
