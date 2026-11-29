# M4 — Tür, değer, nesne modeli, bellek ve kayıt (Evre 4 masası)

> Taraflar: koltuk 1-8. Zemin: `lower/mod.rs` (`Scaled` :281, `slot_for`/`list_block` :530-596, `declare_text` :596,
> `player_aspect` :968-1000, `expr_kind`/`getter_kind` :2695-2860, `to_engine` :2992), `slots.rs`, `examples/alex/slots.lock`,
> `kit-meta/easy/ops.json` (1060 işlem; parametrede **tür alanı yok**, yalnız ad: 46 işlemde `*_fixed_point`, 254 getter
> `destination` ile başlar — bu oturumda sayıldı), E1/02, E1/10. Bağlayıcı: U8 yazmaç, U9 bellek, U12 kapalı liste, U13
> kayıt, U15 sessizlik yasağı; M3'ün `new … before …` yerleştirmesi. Yeni kanıt: kit `module_constants.py:953`
> `slot_troop_relations_begin = 0` — ilişki dizisi **slot 0'dan** `trp_heroes_end`'e (463) kadar; K1 tam bu.

## 1. Karar

- **K1 — Sayı: yüzeyde tek `number`, içte `Ty::Num(Scale)`, `Scale = Raw | Milli`.** `int` kelimesi yok.
`let hp = agent.hit_points * 0.5` (Raw × Milli → Milli) · `let n = count a in agent where a.is_alive` (Raw) ·
`let f = itp_type_one_handed_wpn | itp_primary` (bit işlemi Raw, derlemede katlanır).
Denetçi ölçeği çıkarır: Raw = tamsayı literal, Raw getter sonucu, sayaç, `.length`, bit işlemi; Milli = kesirli literal,
`/`, `*_fixed_point` kit çıktısı, Milli ile karışan her `+ - *`. Raw+Milli → Milli (kayıpsız). Sınırda (kit parametresi,
slota yazım, `{}` metin) dönüşüm **derleyicinindir** (bugünkü `to_engine`): Milli→Raw = sıfıra doğru kesme (Python
`int()`); sabit kesirli literal Raw parametreye giderse **uyarı**, `--debug`'da kalanlı kesme günlüğe. `%`, `&`, `|`, `^`,
`<<`, `>>` işlenenleri Raw'a çevirir, Raw verir. **Kit parametresinin ölçeği:** `uw easy` üretir, `kit-meta/easy/scales.toml`
(veri, Rust'ta liste yok): param adı `*_fixed_point` → Milli (ve o bloğun başına `set_fixed_point_multiplier 1000`
eklenir: Native betiği çarpanı 100'de bırakabilir, E1/02 örnek `01 module_game_menus.py:4950`); `duration-in-1/1000-seconds`
→ zaman birimi (M1); diğer her şey Raw. **Getter sonuç türü** `kit-meta/easy/types.toml`'dan (doc + ad kuralı + `manual.toml`);
`_id`/`_no` sezgisi (M:2814) kalkar; türü bulunamayan getter = Raw `number` + derleme raporunda "assumed number" satırı
(U15: sessiz değil). Kalıcı alanın ölçeği ilk derlemede kilitlenir (§4). P0: E1/02 (c) x1000 sessiz hataları + "kolay
dil" (sahibi, `ease-over-literal-examples`). Turnusol: evet (Lua/JS tek sayı; ölçek derleyicinin iç işi).

- **K2 — `bool`, `true`/`false`.** `yesno` reddedildi. Koşul işlemi (`ops.json` `kind=condition`, 104) `-> bool`; `bool`
motorda 1/0; `bool`'a sayı atamak hata. Turnusol: evet.
- **K3 — Metin `text`, üç katman** (1, 2, 3 uzlaşısı):
1. *Geçici* (`let t = "…{x}"`, parametre, dönüş): U8 havuzundan `s` yazmacı, fn başına statik pencere; blok/`wait`
   sınırını geçmez (M1), özyinelemeli fn'de hata.
2. *Kalıcı tekil* (`var title: text`): bugünkü `declare_text` (M:596) — gizli asker `trp_uwtext_<mod>_<ad>`, değer = adı.
3. *Kalıcı çoğul* (`var log: list[32] of text`, `var party.nick: text max 256`): **ardışık gizli asker koşusu**,
   `[new_troops]`'ta `uwtext_<mod>_<ad>_<i>`. Statik tabloda (`troop`, `faction`) `max` gerekmez (tablo boyu bilinir);
   dinamik tabloda (`party`, `agent` yasak: görevle ölür) `max N` zorunlu. Büyüme yeni koşu ekler (segment; derleyici
   indeksi segmentlere böler), eski askerler kaymaz. Hızlı metin (`@…`) **değer değildir**, kalıcı sayılmaz (Deney 6).
- **K4 — `pos` geçici değer, kalıcı `pos` = 4 sütun (x, y, z, rot_z).** Anayasa 3 (eziyet derleyicinin) koltuk 6'nın
"açık sayı sütunu" önerisini yener; kayıp görünür kılınır.
`let p = agent.position` = pos yazmacı (U8 havuzu, `pos63` yasak, `wait`'i geçmez). `var home: pos` = 4 Milli sütun;
yazım `position_get_x/y/z` + `position_get_rotation_around_z`, okuma `init_position` + `position_set_x/y/z` + `position_rotate_z`.
Derleme raporu her kalıcı `pos` için: "home: rotation kept only around z". `agent.speed` gibi `position_no` hedefli getter
`pos` döner; `pos`'u `number`'a atamak hata (bugünkü sessiz `assign …, pos56`, E1/06:74).
- **K5 — Demet `(T1, T2, …)`.** Çok dönüş (`-> (number, troop)` → `reg0..regK`), açma `let (a, b) = f()`, parametre;
kit'in çok çıktılı işlemleri demet döner. Kalıcı demet serbest (koltuk 6 yumuşattı): her eleman ayrı sütun. Eleman
erişimi `t.0`. İç içe demet ve demet listesi v1'de yok → hata.
- **K6 — Kullanıcı türü `class`, yöntem `fn(self)`, kalıtım yok, `max N` zorunlu.** `record` reddedildi (27 tablonun
"kayıt"ıyla çakışır, 1 sorgu; U6 zaten `new` = kayıt).
```uw
class Camp max 16 { place: pos;  nights = 0;  owner: troop;  fn rest(self) { self.nights += 1 } }
let c = Camp(place = player.position, owner = troop.player)   // dolu ise none
if c != none { c.rest() };  for k in Camp where k.nights > 3 { k.free() }
```
İniş (U9 a): her alan `uwstore`'da bir sütun + gizli `_alive` sütunu. Örnek = indeks (0..N-1), `none` = -1. Kurucu:
ilk `_alive == 0` indeksi, bütün sütunları varsayılana yazar, `_alive = 1`; dolu → `none` (`--debug` günlük). `k.free()`
= `_alive = 0`. Serbest bırakılmış örneğe erişim: alanlar varsayılanı okur, `--debug` "freed Camp used" günlüğü (kuşak
sütunu v1'de yok; Açık 4). `fn rest(self)` = `script_uw_<mod>_Camp_rest`, `self` Raw indeks parametresi. `for k in Camp`
= `_alive` taraması. Bütün örnekler kalıcıdır (kayda gider); görev-yerel örnek = görev sonunda modcu `free()`'ler.
P0: VISION "kendi türünü tanımla", E2/4 boş dünya lord kişiliği, N12. Turnusol: evet (Python `class`, C `struct`).
- **K7 — Var olan türü genişletme: alan `var troop.x`, yöntem = ilk-parametre kuralı; `extend` ve `class … of … where` yok.**
`var troop.loyalty = 50` (bugünkü yazım, U9 (b) tabanından slot); `fn is_lord(t: troop) -> bool { … }` →
`talker.is_lord()`: ilk parametresi troop olan fn troop'un yöntemidir (koltuk 5 kuralı).
`extend` M3 K10'da kısa yazım olarak kalktı; tekrar açılmaz. `class Lord of troop where` = süzgeçli görünüm;
`fn is_lord` + `for t in troop where t.is_lord()` aynısını yeni kelimesiz yapar. Ad çakışması (kit işlemi ile modcu
fn'i aynı yöntem adı) hata. Turnusol: evet (Rust trait'siz UFCS, Nim, D).
- **K8 — `group` kelimesi yok; adlı küme = `const` aralık ya da liste; Native aralıkları kit sabitinin kendi adıyla.**
```uw
const kingdoms = kingdoms_begin .. kingdoms_end      // kit sabitleri (module_constants.py:1366), tür = faction
const my_lords = [troop.aldric, troop.bera]          // ardışıksa aralık, değilse derleme zamanı liste
new faction.ardan before kingdoms_end { … }          // M3 yerleştirmesi; for k in kingdoms / f in kingdoms
```
Kit `*_begin/*_end` sabitleri atlas'tan değer olarak gelir (tür, kayıt dizgesinden: `"trp_knight_1_1"` → troop); ad
uydurulmaz (Kural 4). `before` Native kimliklerini kaydırır → §4 `KAYIT KIRAR`. P0: E1/13 N19 + E1/04:60. Turnusol: evet.
- **K9 — `player` tek nesne; yönler veri dosyasında.** `kit-meta/core/aspects.toml`: `agent = "mission.player_agent"`,
`troop = { hardwired = "troops", pos = 0 }`, `party = { hardwired = "parties", pos = 0 }` — Native adına (`trp_player`)
değil hardwired yere bağlı (koltuk 4: iki tabanda aynı). `player_aspect` (M:968) üç sabit satırı veriden okur. İki yönde
olan özellik hata ("which one?", §3 E6); hiçbirinde yoksa kit'in `player.*`'ı. `player.agent` vb. açık yön her zaman yazılır.
- **K10 — Üst düzey `let` = canlı ad (bildirim).** `let talker = global.g_talk_troop` her okunuşta hesaplanır (`@property`);
yan etkisiz olmalı (U1 denetçisi), katlanabilirse katlanır, atanamaz. Gövde içi `let` = yerel kopya; `var` = saklanan durum.
- **K11 — `none`** = nesne ve `class` türlerinin "yok"u (motorda -1). `number`/`bool`/`text`'te `none` hata. Kit getter'ının
-1 dönüşü nesne türündeyse `none`'dur; `t.field` `none` üstünde: okuma 0, yazma yok, `--debug` günlük.
- **K12 — Görünürlük: `_` öneki** (dosyaya özel); `pub` yok (U12 küçük kalır). Dışarıdan `_x`'e erişim hata.
- **K13 — `migrate to N { }` önkoşullu.** A0'da `$uw_save_schema` global'i `variables.lock`'a girer, `game_start`'ta
"son `migrate` numarası"na yazılır. `migrate to 2 { … }` = 0 aralıklı basit tetik (Native `$bug_fix_version` deyimi):
`$uw_save_schema < 2` ise gövde bir kez, sonra 2. Numaralar modcunundur, artan, silinemez (silmek uyarı). S1 deneyi
geçene dek kelime ayrıştırıcıda var ama hata verir: "`migrate` waits for the old-save experiment (S1)". Turnusol: evet (Django).
- **K14 — Liste parametresi başvurudur.** `fn top(l: list of troop) -> troop` — kapasite yazılmaz; iniş 3 betik
parametresi (tutucu asker, taban, uzunluk). Değişiklik çağırana görünür (Python). Gövde içi `let l: list[8] of number`
= fn'e ait statik sütun (yeniden girişsiz: özyinelemeli fn'de hata).
- **K15 — `.length`** = listenin bildirilen kapasitesi N (Raw, derleme sabiti); `class` için `count k in Camp`.
- **K16 — Toplama ifadeleri:** yüklem biçimi `count|any|all v in S where c`, değer biçimi `sum|min|max e for v in S [where c]`.
S = kit döngülü tür (`agent`, `troop`, `party`…), liste, `class`, `const` küme. İniş: geçici sayaç yereli + mevcut
`for … where` döngüsü; `any/all` `break`'li (U4). `min/max` boş kümede `none` (nesne) ya da 0 + `--debug` günlük.
`max N` (sınır, bildirim sonunda) ile `max e for` (ifade başında) bağlamdan ayrılır. Turnusol: evet (Python `sum(… for …)`).

## 2. EBNF parçası
```ebnf
type        = "number" | "bool" | "text" | "pos" | kit_kind | class_name
            | "list" [ "[" INT "]" ] "of" type | "(" type { "," type } ")" ;
kit_kind    = IDENT ;   (* atlas tablosu tekili / BARE_OBJECTS; kitten *)   range = expr ".." expr ;
var_decl    = "var" [ kit_kind "." ] IDENT [ ":" type ] [ "=" expr ] [ "in" range ] [ "max" INT ] ;
let_decl    = "let" ( IDENT | "(" IDENT { "," IDENT } ")" ) [ ":" type ] "=" expr ;
const_decl  = "const" IDENT [ ":" type ] "=" expr ;   migrate = "migrate" "to" INT block ;
class_decl  = "class" IDENT "max" INT "{" { field | fn_decl } "}" ;
field       = IDENT [ ":" type ] [ "=" expr ] ;
fn_decl     = [ "inline" ] "fn" IDENT "(" [ "self" | param ] { "," param } ")" [ "->" type ] block ;
param       = IDENT ":" type [ "=" expr ] ;
aggregate   = ( "count" | "any" | "all" ) IDENT "in" expr [ "where" expr ]
            | ( "sum" | "min" | "max" ) expr "for" IDENT "in" expr [ "where" expr ] ;
tuple_expr  = "(" expr "," expr { "," expr } ")" ;   member = expr "." ( IDENT | INT ) ;   literal = … | "true" | "false" | "none" ;
```
Kapalı liste (U12) bu masadan ekler: `number bool text pos list of class self max migrate to true false none count any all
sum min` (`max`, `in`, `for`, `where`, `let`, `var`, `const` zaten var). Çıkar: `int`, `record`, `group`, `extend`, `pub`, `yesno`.

## 3. Hata ve uyarı metinleri
- E1 `features/camp.uw:4:5: error: class 'Camp' needs a size: write 'class Camp max 16 { … }' (instances live in saved slots, there is no heap)`
- E2 `lib/run.uw:12:18: error: 'p' is a position and cannot become a number; use p.x, p.y or p.z`
- E3 `main.uw:7:1: error: 'int' is not a UW type; every number is 'number' (the compiler keeps whole numbers whole)`
- E4 `features/mill.uw:3:1: error: 'group' is not a UW word; write 'const lords = lords_begin .. lords_end' or a list '[troop.a, troop.b]'`
- E5 `lib/names.uw:20:9: error: text 'line' is used after 'wait' (texts live in registers that do not survive a wait); store it in a 'var … : text'`
- E6 `features/friend.uw:9:12: error: 'player.gold' exists on two sides of the player: troop.player.gold and party.main_party.gold; write the one you mean`
- E7 `features/calc.uw:15:3: error: field 'troop.loyalty' was a number in slots.lock and is now text; old saves would read a number as a name — give the field a new name (KAYIT KIRAR)`
- E8 `features/camp.uw:1:13: error: 'Camp' grew from max 16 to max 64, but its columns are full after 16 (reserved 16); give it a new name, or 'migrate to N' to copy`
- W1 `features/home.uw:2:5: warning: 'home' is a saved position: only rotation around z is kept`
- W2 `lib/run.uw:30:22: warning: 2.5 goes to 'agent_set_animation_progress'… which takes a whole number; it becomes 2`

## 4. Kayıt (save) etkisi — `slots.lock` biçim 2 (somut)
```toml
[schema]                   # header comment as today
format = 2                 # lock format; 1 = today's file, read and upgraded once
save_schema = 2            # = highest `migrate to N`; $uw_save_schema written at game_start

[base]                     # U9 (b): object-field base per kind, from kit-meta/slot_bases.toml at first build, then locked
troop = 520                # max(named slot_troop_*, relations_begin 0 + heroes_end 463) + reserve, kit scan
party = 400                # trade_good_prices_begin 250 + num_trade_goods + reserve
agent = 32

[troop]                    # real object fields, field = slot (as today)
loyalty = 520
[scale]                    # "troop.loyalty" = "raw" | "milli"; changing it = KAYIT KIRAR
"troop.loyalty" = "raw"

[store]                    # U9 (a): UW's own data on hidden troops uwstore_<n>, at the end of the troop table
slots = 1024               # per store troop; Deney 13 decides (default stays 1024 until measured)
"race.best"      = { store = 0, base = 0,  len = 5,  reserved = 8,  scale = "milli" }
"Camp._alive"    = { store = 0, base = 8,  len = 16, reserved = 16, scale = "raw" }
"Camp.place.x"   = { store = 0, base = 24, len = 16, reserved = 16, scale = "milli" }
"Camp.owner"     = { store = 0, base = 88, len = 16, reserved = 16, kind = "troop" }

[new_troops]               # as today, plus store troops and text-list troops (one line each)
uwstore_0 = 3
uwtext_notes_log_0 = 4
```
Sütun yerleşimi: ilk-uyan, depo sonuna; `reserved` = `max(N, 8)` ikinin üssüne yuvarlanır (büyüme payı); hiçbir sütun
taşınmaz. Kural (U13): kilit yalnız büyür. **Sessiz:** alan/sütun/sınıf alanı/demet elemanı/`migrate` ekle, `reserved`
içinde büyüt, kaynakta yeniden sırala. **Uyarı:** alan sil (satır kalır), küçült, `migrate` sil. **KAYIT KIRAR:** alanın
türünü ya da ölçeğini değiştir, `uw rename`'siz yeniden adlandır, `before` ile Native aralığına kayıt sok. **Hata:**
`reserved` ötesi büyüme, `[base]`'in altına düşen yeni kit sabiti, depo askerinin Native `*_end`'in önüne düşmesi.
**Biçim 1 → 2 göçü (A0):** bugünkü `[troop] uwlist_*` (trp_player slot 162..253, K1 bölgesi) ve `[party] mill = 250` (K3)
yeni `[store]`/`[base]` yerlerine taşınır; derleyici tek seferlik `migrate to 1` gövdesi üretir (eski slottan yeni yere
kopya). Eski değerler zaten Native'le çakıştığından kopya "kurtarma"dır, garanti değil; rapor bunu söyler.

## 5. Muhalefet şerhi
- **Koltuk 1 (`int` + `number`):** "tam sayı bekleyen yere kesir sessizce gider; bit işlemi kesirliye anlamsız." Ret: ölçek
  çıkarımı tam sayıları Raw tutar, bit işlemi Raw'a çevirir, kesirli sabit uyarı verir; iki sayı türü sahibinin ve LLM'in
  en sık hata kaynağı (`int(x)` gürültüsü; koltuk 1'in kendi deney ölçütü "≤2/dosya"). Deney O1 taşmayı gösterirse yeniden açılır.
- **Koltuk 2/5 (`record`, yöntemsiz):** "yöntem kalıtıma kapı açar." Ret: `fn(self)` yalnız ilk-parametre şekeri, kalıtım
  yasak; `record` adı 27 tablonun kaydıyla çakışır.
- **Koltuk 2/6 (kalıcı `pos` yasak):** "dönüş kaybı sessiz." Ret: kayıp derleme raporunda W1; modcuya x/y/z'yi elle
  yazdırmak Anayasa 3'ü çiğner.
- **Koltuk 4 (`group lords: troop`):** "boş tabanda küme bildirimi gerekir." Ret: `const` aralık/liste + `before` aynısını
  yeni kelimesiz yapar; R5 (ortaya üye) `const` listesine düşerek çözülür.
- **Koltuk 7/8 (`pub`, `yesno`):** "kütüphane yüzü açık olmalı; yesno okunur." Ret: `_` aynı ayrımı sıfır kelimeyle yapar;
  `bool/true/false` her dilde aynı, hata metinleri "yes/no" diye açıklar.

## 6. Açık kalan (yalnız oyun deneyi)
1. **O1 Taşma genişliği:** `store_mul` ile 3·10⁹ × 1000 hesapla, bas. 64-bit ise K1 olduğu gibi; 32-bit ise kalıcı alanlar ve sayaçlar Raw'da zorunlu tutulur, Milli değer ±2.147.483 sınırı derleme uyarısı olur.
2. **Deney 13 (depo boyu):** `troop_set_slot uwstore_0 5000 7` → kaydet/yükle. Geçerse `slots = 4096`, geçmezse 1024 ve çok depo askeri.
3. **B1.8 metin:** 500 gizli asker adı yaz, kaydet/yükle; kalıyorsa K3 2-3 kesin, kalmıyorsa kalıcı metin `[DENEY]` etiketiyle yalnız görev-içi.
4. **O2 `pos` dönüşü:** `position_rotate_z` → `position_get_rotation_around_z` gidiş-dönüş hassasiyeti; 1° üstü kayıpsa W1 metni "rounded".
5. **S1 eski kayıt:** derle-kaydet-alan ekle-derle-yükle; geçerse K13 `migrate` açılır ve biçim 1→2 göçü kurtarma olarak doğrulanır.
6. Kuşak (serbest bırakılan `class` örneği) yalnız S1 + sınav C-3 bayat tutamağı gösterirse eklenir (gizli `_gen` sütunu).

## 7. Uygulama adımları
1. `kit-meta/slot_bases.toml` (yeni, `uw_atlas` üretir: adlı sabitler ∪ `begin + max ofset`) + `highest_slot` (M:538) onu okur — test: "UW ataması Native aralığına düşmez" (alex: troop ≥ 463, party ≥ 250+num_trade_goods). **A0-a.**
2. `uw_core/src/slots.rs`: biçim 2 (`[schema] [base] [scale] [store]`), biçim 1 okuma + tek yönlü yükseltme — test: `tests/slots_lock.rs` + yeni `lock_v1_to_v2.rs` (alex lock'u → beklenen v2, numara korunur, göç gövdesi altın).
3. `uw_core/src/store.rs` (yeni): `uwstore_<n>`, sütun ilk-uyan, `reserved`, segmentli metin; `list_holder` (M:815) kalkar — test: sütun eklemek hiçbir tabanı kaydırmaz; depo askeri Native `*_end` sonrasında.
4. `uw_easy`: `scales.toml` + `types.toml` üretimi (param adı + doc + `manual.toml`) — test: 46 `*_fixed_point` işlemi Milli; `_id` sezgisi kodda 0.
5. `ty.rs` + `check.rs` (B0, koltuk 2): `Ty { Num(Scale), Bool, Text, Obj(Kind), Class(Id), Pos, List, Tuple }`; `expr_kind`/`getter_kind`/`Scaled` (M:281, 2695-2860) buraya; `to_engine` denetçiden — test: altın "x1000" seti
   (E1/02 c'deki her yol: `assign_field` vs `assign_var` aynı ölçek), E2/E3/E7/W2/W3 metinleri.
6. `lower/class.rs` (yeni): kurucu, `free`, `_alive` taraması, `fn(self)` → betik, ilk-parametre yöntem çözümü — test: `uw_sim` iki kamp, dolu `max` → `none`; E1/E8.
7. `lower/pos.rs`: kalıcı `pos` 4 sütun, `set_fixed_point_multiplier 1000` blok başı — test: altın + W1; kit derlemesi.
8. `lower/agg.rs`: `count/any/all/sum/min/max` → mevcut `for … where` — test: `uw_sim` (boş küme, `any` erken çıkış).
9. `kit-meta/core/aspects.toml` + `player_aspect` veriden — test: boş taban (hardwired pos 0) ve Native taban aynı çıktı; E6.
10. `parse.rs`: U12 listesine K-ekleri, `int/record/group/extend/pub/yesno` eski yazım hatası + öneri — test: kapalı liste sözleşmesi, E3/E4 altın.
11. `migrate` (K13): S1 sonrası; `variables.lock`'a `$uw_save_schema` A0'da — test: yeni oyunda göç çalışmaz, eski kayıtta bir kez (oyun).
