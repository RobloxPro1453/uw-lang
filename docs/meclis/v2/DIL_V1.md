# UW v1 dil şartnamesi (Büyük Meclis 2, 2026-11-29)

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Bu belge yalnız **genel dil yapılarını** tanımlar;
> içinde hiçbir mekanik (koşma, gizlilik, değirmen, sinematik…) yoktur. Motor kelimeleri (işlemler, kancalar, tablolar,
> alanlar, sabitler) **kitten** gelir (`kit-meta/easy/ops.json`, `kit-meta/hooks.toml`, `kit-meta/records/*.toml`, atlas);
> derleyici hiçbirini adıyla bilmez. Sıfır tavan: 1060 işlem, 49 `game_*` + 45 `ti_*` kanca, 27 tablo. İki taban:
> `native` (Native'in üstüne) ve `empty` (sıfırdan tam dönüşüm); her yapı iki tabanda aynı anlamı taşır.
>
> **Kaynak:** karar belgesi `KARAR.md`; uzlaşılar `calisma/CATISMA.md` §1 (U1–U15); masa kararları
> `calisma/E4/M1-wait.md`, `M3-ezme.md`, `M4-tur.md`. Bu şartname ile onlar çelişirse **bu şartname** geçerlidir
> (başkan sentezi); gerekçe ve muhalefet şerhleri masa dosyalarındadır. Sınav programları: `SINAVLAR.md`.
> **Durum:** tasarım donmuş (v1 adayı). Bugünkü `uw_core` bunun bir alt kümesini derler; farklar §19'da, yapım sırası
> `docs/ROADMAP.md`'de. Motor davranışına dayanan her madde `[DENEY]` etiketi taşır ve deneyle kesinleşir (§20).

## 0. Tasarım ilkeleri (her yapı bunlardan geçer)

1. **P0 kapsatma:** "Her şeyi kapsayamayız, her şeyi kapsatırız." Az sayıda genel yapı; yeni kelime ancak var olan bir
   yapının genellemesiyle karşılanamayan bir ihtiyaç için.
2. **Turnusol:** "Derleyiciyi yazan bu örneği hiç duymasaydı bu yapı yine olur muydu?" Hayırsa yapı std'ye ya da modcuya.
3. **Bir anlam, bir yapı:** aynı iş için iki sözdizimi yok (eski kısa yazımlar `menu`/`talk`/`screen`/`extend` bu yüzden
   kalktı, §19).
4. **Sessizlik yasağı:** derlenen ama hiçbir şey yapmayan kod yoktur. Yok sayılan bayrak, hiç tetiklenmeyecek olay,
   bilinmeyen tür, taşan yazmaç havuzu, Native'le çakışan bellek = derleme hatası ya da uyarı.
5. **Assembly eziyeti derleyicinindir:** yazmaç, slot, sabit nokta (×1000), `try_begin` bayrakları, hardwired sıra,
   kayıt numaraları. Modcu bunları görmez ama derleme raporu hepsini gösterir.
6. **Üç zaman ekseni karışmaz:** *derleme zamanı* (kayıt, sabit, madde düzeyi `for`/`if`), *kayıt* (saklanan durum,
   `.lock` dosyaları), *çalışma zamanı* (`fn`, olay, akış).
7. **Tek yol modeli:** kayda dokunan her şey `<tablo>.<ad>[.<alt>…]` yoludur (`troop.alex`, `menu.town.option.trade`,
   `dialog.start[3]`, `script.game_get_troop_wage`). Native kaydı, modcunun kaydı, kancalar aynı biçimle adlanır.

## 1. Sözcük yapısı

- Kaynak UTF-8; yorum `// …` satır sonuna kadar. Blok yorumu yok.
- Deyim ayırıcı: satır sonu **ya da** `;` (aynı satırda birden çok deyim: `a = 1; b = 2`).
- Satır devamı: ikili işleç, virgül ya da açık parantez/köşeli/süslü parantezden sonra satır sonu yutulur.
- Ad: `[A-Za-z_][A-Za-z0-9_]*`. `_` ile başlayan ad dosyaya özeldir (§9).
- Sayı: `12`, `0.5` (en çok 3 ondalık; fazlası **hata**, bugün sessiz kesiliyor), `150%` (= 1.5), `0x1F` (onaltılık,
  tamsayı), `#RRGGBB` (renk, tamsayı).
- Birimli sabit: `<sayı|ifade> <birim>` — birimler `frame(s) second(s) minute(s) hour(s) day(s) week(s)`;
  oran `15 per second` (birim başına). Birim yalnız süre/oran bekleyen konumda anlamlıdır; başka yerde hata.
- Metin: `"…"`, kaçışlar `\n \t \" \\ \{ \}`; `{ifade}` metin içi ifade (her türden; §4.3).
- Uzun sayısal kodlar (yüz kodu): metin olarak yazılır (`"0x0000000…"`), alanın şema türü dönüşümü yapar.

## 2. Kapalı kelime listesi (U12)

Liste **kapalıdır**; `crates/uw_core/tests/keywords.rs` sözleşme testi ayrıştırıcıdaki her kelimeyi bu listeyle
karşılaştırır. Listede olmayan sözcük ayrıştırıcıda özel dal alamaz (hata mesajı için bile).

| Grup | Kelimeler |
|---|---|
| Bildirim | `import` `as` `const` `var` `let` `fn` `inline` `class` `self` `event` `migrate` `to` |
| Kayıt fiilleri | `new` `like` `before` `override` `native` (yalnız `override` gövdesinde çağrı) `ms` (kaçış kapısı) |
| Olay ve zaman | `on` `when` `every` `after` `wait` `until` `start` `emit` |
| Denetim | `if` `else` `for` `in` `where` `while` `break` `continue` `return` |
| Tür adları | `number` `bool` `text` `pos` `list` `of` `flow` |
| İfade | `and` `or` `not` `true` `false` `none` `per` `max` `count` `any` `all` `sum` `min` |
| Birimler (bağlamsal) | `frame(s)` `second(s)` `minute(s)` `hour(s)` `day(s)` `week(s)` |

Kitten gelen tür adları (`agent`, `troop`, `party`, `item`, `faction`, `scene`, `scene_prop`, `mission_template`, …: 27
tablonun tekilleri ve `BARE_OBJECTS`) kelime değil, **atlas verisidir**. Dilin kendi saati `mission.time` (kit dışı, belgeli
tek istisna). Kalkanlar: `screen`, `menu`, `talk`, `reply`, `extend`, `option`, `ui` (std'ye), `cooldown` (std'ye),
`otherwise`, `cancel`, `wrap`, `disable`, `int`, `record`, `group`, `pub`, `yesno`, `flow fn` (§19 göç tablosu).

## 3. Gramer (EBNF)

```ebnf
file        = { import | item } ;
import      = "import" dotted [ "as" IDENT ] ;
dotted      = IDENT { "." IDENT } ;

item        = const_decl | var_decl | let_decl | fn_decl | class_decl | event_decl
            | listener | every_item | when_block | new_item | override_item
            | migrate_item | ct_for | ct_if ;

(* ---- bildirimler ---- *)
const_decl  = "const" IDENT [ ":" type ] "=" expr ;
var_decl    = "var" [ kit_kind "." ] IDENT [ ":" type ] [ "=" expr ] [ "in" range ] [ "max" INT ] ;
let_decl    = "let" ( IDENT | "(" IDENT { "," IDENT } ")" ) [ ":" type ] "=" expr ;
fn_decl     = [ "inline" ] "fn" IDENT "(" [ fparams ] ")" [ "->" type ] [ "max" INT ] block ;
fparams     = ( "self" | param ) { "," param } ;
param       = IDENT ":" type [ "=" expr ] ;
class_decl  = "class" IDENT "max" INT "{" { field | fn_decl } "}" ;
field       = IDENT [ ":" type ] [ "=" expr ] ;
event_decl  = "event" IDENT "(" [ param { "," param } ] ")" ;
migrate_item= "migrate" "to" INT block ;

(* ---- olaylar ve koşullu sistem ---- *)
listener    = "on" event_path [ "(" [ bparam { "," bparam } ] ")" ] [ "max" INT ] [ when_clause ] block ;  (* `max` ... `when` ... ya da `when` ... `max` ...; her biri en çok bir kez *)
bparam      = IDENT [ ":" type ] ;
event_path  = dotted ;                       (* kitten (atlas olay–tablo eşlemesi) ya da kullanıcı event'i *)
every_item  = "every" duration [ when_clause ] block ;
when_block  = "when" expr "{" { item } "}" ;
when_clause = "when" expr ;                   (* yan etkisiz ifade *)

(* ---- kayıtlar ---- *)
new_item    = "new" path [ "->" path ] [ "like" path ] [ "before" path ] [ when_clause ] rblock ;
override_item = "override" path [ "(" [ param { "," param } ] ")" ] [ "->" type ] [ when_clause ] [ rblock ] ;
rblock      = "{" { rfield | listener | every_item | sub_new | stmt_in_hook } "}" ;
rfield      = IDENT "=" expr ;               (* şema alanı ya da modcunun var alanı başlangıcı *)
sub_new     = "new" path_rel [ "->" path ] [ "before" path_rel ] [ when_clause ] rblock ;  (* alt kayıt: seçenek… *)
stmt_in_hook= "on" IDENT block ;              (* şemanın kod alanları: on enter / on pick / on load / on run … *)
path        = IDENT { "." IDENT | "[" INT "]" | "_" "{" expr "}" } ;   (* troop.guard_{i}: yalnız derleme zamanı *)
path_rel    = dotted ;

(* ---- derleme zamanı (madde düzeyi) ---- *)
ct_for      = "for" pattern "in" expr "{" { item } "}" ;
ct_if       = "if" expr "{" { item } "}" [ "else" ( ct_if | "{" { item } "}" ) ] ;

(* ---- deyimler ---- *)
block       = "{" { stmt } "}" ;
stmt        = let_decl | assign | call_stmt | if_stmt | for_stmt | while_stmt
            | "break" | "continue" | return_stmt | wait_stmt | emit_stmt | after_stmt
            | inline_for | ms_block ;
assign      = place ( "=" | "+=" | "-=" | "*=" | "/=" | "%=" ) expr
            | "(" place { "," place } ")" "=" expr ;
place       = postfix ;                        (* ad, alan, liste elemanı, demet elemanı *)
call_stmt   = postfix ;                        (* değeri kullanılmayan çağrı *)
if_stmt     = "if" expr block [ "else" ( if_stmt | block ) ] ;
for_stmt    = "for" pattern "in" expr [ "where" expr ] block ;
pattern     = IDENT | "(" IDENT { "," IDENT } ")" ;
while_stmt  = "while" expr [ "max" INT ] block ;
return_stmt = "return" [ expr ] ;
wait_stmt   = "wait" ( duration | "until" expr | event_path [ "(" IDENT { "," IDENT } ")" ] [ when_clause ] | call ) ;
emit_stmt   = "emit" IDENT "(" [ args ] ")" ;
after_stmt  = "after" duration block ;
inline_for  = "inline" "for" pattern "in" expr block ;
ms_block    = "ms" "{" { ms_tuple } "}" ;      (* kaçış kapısı, §18 *)

(* ---- ifadeler: öncelik düşükten yükseğe ---- *)
expr        = if_expr | or_expr ;
if_expr     = "if" expr "{" expr "}" "else" "{" expr "}" ;
or_expr     = and_expr { "or" and_expr } ;
and_expr    = not_expr { "and" not_expr } ;
not_expr    = [ "not" ] cmp_expr ;
cmp_expr    = bit_expr [ ( "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" ) bit_expr ] ;   (* zincir YOK: a<b<c hata *)
bit_expr    = add_expr { ( "&" | "|" | "^" | "<<" | ">>" ) add_expr } ;
add_expr    = mul_expr { ( "+" | "-" ) mul_expr } ;
mul_expr    = unary { ( "*" | "/" | "%" ) unary } ;
unary       = [ "-" ] postfix ;
postfix     = primary { "." ( IDENT | INT ) | "[" expr "]" | "(" [ args ] ")" } ;
args        = arg { "," arg } [ "," ] ;
arg         = [ IDENT "=" ] expr ;             (* adlı argüman *)
primary     = NUMBER | TEXT | COLOR | "true" | "false" | "none" | IDENT
            | "(" expr ")" | "(" expr "," expr { "," expr } ")"     (* demet *)
            | "[" [ expr { "," expr } ] "]"                         (* derleme zamanı liste *)
            | "{" rfield { ( ";" | NL ) rfield } "}"                (* alt kayıt literal'i; yalnız kayıt alanı değeri *)
            | duration | rate | start_expr | aggregate | "wait" call | after_stmt ;
start_expr  = "start" call ;
aggregate   = ( "count" | "any" | "all" ) IDENT "in" expr [ "where" expr ]
            | ( "sum" | "min" | "max" ) expr "for" IDENT "in" expr [ "where" expr ] ;
range       = expr ".." expr ;
duration    = unary UNIT ;   rate = unary "per" UNIT ;

(* ---- türler ---- *)
type        = "number" | "bool" | "text" | "pos" | "flow" | kit_kind | IDENT (* class *)
            | "list" [ "[" INT "]" ] "of" type | "(" type { "," type } ")"
            | "fn" "(" [ type { "," type } ] ")" [ "->" type ] ;
kit_kind    = IDENT ;   (* atlas: 27 tablonun tekilleri + BARE_OBJECTS *)
```

## 4. Tür ve değer modeli (M4)

### 4.1 Türler
| Tür | Değer | Motorda | Not |
|---|---|---|---|
| `number` | sayı | tamsayı; içte `Raw` ya da `Milli` (×1000) ölçek | `int` yok; ölçek denetçide çıkarılır |
| `bool` | `true`/`false` | 1/0 | koşul işlemi (`ops.json` `kind=condition`) `-> bool` |
| `text` | metin | geçici: `s` yazmacı; kalıcı: gizli asker adı | üç katman (4.3) |
| `pos` | konum | `pos` yazmacı; kalıcı: 4 sütun | `wait`'i geçmez |
| nesne (`agent`, `troop`, …) | kayıt kimliği | tamsayı id | `none` = -1 |
| `class` adı | örnek | `uwstore` sütun indeksi | `none` = dolu/yok |
| `list[N] of T` | dizi | `uwstore` sütunu | parametrede `list of T` = başvuru |
| `(T1, T2…)` | demet | yazmaçlar / sütunlar | iç içe demet yok |
| `flow` | akış tutamacı | tek sayı (kuşak, satır, akış id) | §11 |
| `fn(T…) -> R` | fonksiyon değeri | betik numarası | dolaylı `call_script` |

**Bilinmeyen tür = derleme hatası** (bugünkü "bilinmeyen = sayı" sezgisi, `lower/mod.rs:2779`, kalkar).

### 4.2 Sayı ölçeği
Raw = tamsayı literali, Raw getter sonucu, sayaç, `.length`, bit işlemi; Milli = kesirli literal, `/`, `*_fixed_point`
kit çıktısı, Milli ile karışan `+ - *`. Raw+Milli → Milli. Sınırda (kit parametresi, slot, `{}`) dönüşüm derleyicinindir:
Milli→Raw = sıfıra doğru kesme; kesirli sabit Raw parametreye giderse **uyarı**. Kit parametresinin ölçeği
`kit-meta/easy/scales.toml`'dan (üretilmiş: ad `*_fixed_point` → Milli, `set_fixed_point_multiplier 1000` blok başına),
getter sonuç türü `kit-meta/easy/types.toml`'dan; `_id`/`_no` ad sezgisi kalkar. Kalıcı alanın ölçeği `slots.lock`'ta
kilitlenir. `[DENEY O1]` motor tamsayısı 32/64 bit.

### 4.3 Metin (üç katman)
1. **Geçici** (`let t = "Gold: {g}"`, parametre, dönüş): ölçülmüş yazmaç havuzundan, fn başına statik pencere (§16);
   blok/`wait` sınırını geçmez; özyinelemeli fn'de metin yereli hata.
2. **Kalıcı tekil** (`var title: text`): gizli asker `trp_uwtext_<mod>_<ad>`, değer = adı (bugün var).
3. **Kalıcı çoğul** (`var log: list[32] of text`, `var party.nick: text max 256`): ardışık gizli asker koşusu; statik
   tabloda `max` gerekmez, dinamik tabloda (`party`) zorunlu, `agent` alanında metin yasak (görevle ölür).
`[DENEY B1.8]` gizli asker adları kayıtta kalıyor mu; kalmıyorsa kalıcı metin `[DENEY]` etiketiyle yalnız görev içi.
Hızlı metin (`@…`) değer değildir. Metin işlemleri kitten (`str_*`): uzunluk, karşılaştırma, sayıya çevirme.

### 4.4 Konum
`let p = agent.position` = yazmaç; `p.x`, `p.y`, `p.z` sayı; konum işlemleri kitin `position_*`'ı yöntem olarak
(`p.move_y(300)`, `p.set_z_to_ground_level()`). `var home: pos` = 4 Milli sütun (x, y, z, rot_z); derleme raporu
"only rotation around z is kept". `pos`'u `number`'a atamak hata (bugünkü `agent.speed` sessiz kopyası biter).

### 4.5 Demet, liste, toplama
- Demet: çok dönüş `-> (number, troop)`, açma `let (a, b) = f()`, takas `(a, b) = (b, a)`, eleman `t.0`; kalıcı demet
  eleman başına sütun.
- Liste: `var best: list[5] of number`; `best[i]`; dışı okuma 0, yazma yok + `--debug` günlük; `.length` = kapasite.
- Toplama: `count a in agent where a.is_alive`, `any/all …`, `sum a.hp for a in agent where …`, `min/max … for …`.
  `any/all` erken çıkar. Boş kümede `min/max` → `none` (nesne) ya da 0.
- `x in S`: üyelik (liste, `const` küme/aralık, kit aralığı).

### 4.6 Değişken türleri
- `const` = derleme zamanı değeri (liste/demet/aralık olabilir).
- `var` = kayıtta kalan değişken; `var <tür>.<ad>` = o türün her nesnesinde alan (`var troop.loyalty = 50`).
  `in a..b` değer aralığı (atamada kırpılır), `max N` kalıcı çoğul metin/sütun sınırı.
- `let` (gövdede) = yerel kopya; `let` (madde düzeyinde) = **canlı ad**: her okunuşta yeniden hesaplanan, yan etkisiz
  bildirim (`let talker = global.g_talk_troop`); atanamaz.
- `global.<ad>` = kitin global değişkeni (Native'in `$g_*`'ı); türü atlas/`types.toml`'dan, yoksa `number` + rapor satırı.

### 4.7 `player`
Tek nesne; yönleri (`agent`, `troop`, `party`) `kit-meta/core/aspects.toml`'da **hardwired yere** bağlı (Native adına
değil). Bir özellik birden çok yönde varsa hata ("which one?"); açık yön (`player.party.gold`) her zaman yazılabilir.

## 5. İfadeler
Öncelik §3. `and`/`or` kısa devre; `not`; karşılaştırma zinciri hata; `%` ve bit işlemleri Raw. `if c { a } else { b }`
ifade olarak. Çağrı sonucunda alan/yöntem (`a.target().name`). Yöntem kuralı: ilk parametresi `T` türünde olan her kit
işlemi ve her kullanıcı `fn`'i `T` değerinin yöntemidir (`a.is_in_line_of_sight(p)`, `talker.is_lord()`); ad çakışması
hata. Değişken sayıda argüman: kit işlemi tek tek çağrılır (`player.add_items(a, b, c)`).

## 6. Deyimler ve döngü
- `if/else if/else`; `for x in 0..n`, `for a in agent where …`, `for (i, v) in list`; `while c max N { }` (yazılmazsa
  varsayılan sınır `[DENEY 10]` ile seçilir, `--debug`'da aşım günlüğü). `while` **yalnız döngüdür** (U3).
- `break`/`continue`: Native `#break` deyimi + bayrak; sınırsız kit döngülerinde (`agent`, `party`) yalnız bayrak, maliyet
  raporu.
- `return` her yerden (döngü içinden de); dönüş türlü fn'de her yol `return` etmeli.
- Deyim konumunda sonucu kullanılmayan koşul işlemi hata ("use it in an `if`").

## 7. Fonksiyonlar
```uw
fn damage(a: agent, mult: number = 1) -> number { if not a.is_alive { return 0 }; return a.hit_points * mult }
fn can_recruit(c: party) -> bool { return c.relation_with(player.party) > 10 }   // koşul fonksiyonu
fn best(l: list of troop, by: fn(troop) -> number) -> troop { … }
inline fn clamp(x: number, lo: number, hi: number) -> number { … }
```
- `fn` → `script_uw_<modül>_<ad>`; parametre `store_script_param`; sonuç `reg0..` (demet için ardışık). `-> bool` fn
  koşul konumunda doğrudan (Native `cf_` gibi). Varsayılan ve adlı argüman. Özyineleme: yalnız sayı/nesne yerelleriyle.
- `inline fn` = tür denetimli açılım (çağrı yerine gövde): 15 argüman sınırı ve koşul zincirine katılma için.
- Fonksiyon değeri = betik numarası; dolaylı çağrı.
- İçinde `wait` geçen fn **akıştır** (§11): `start f()` ya da `wait f()` ile çağrılır.

## 8. Kullanıcı türü: `class`
```uw
class Camp max 16 { place: pos; nights = 0; owner: troop; fn rest(self) { self.nights += 1 } }
let c = Camp(place = player.position, owner = troop.player)      // dolu ise none
if c != none { c.rest() }
for k in Camp where k.nights > 3 { k.free() }
```
Her alan bir `uwstore` sütunu + gizli `_alive`; örnek = indeks; kalıtım yok; `max N` zorunlu (motorda yığın yok).
Var olan türe alan `var troop.x`, yöntem ilk-parametre kuralıyla (`extend`, `class … of … where` yok). Örnekler kalıcıdır.

## 9. Modüller
- **Klasör dayatılmaz (sahibi, 2026-12-18):** UW genel amaçlı bir dildir; `.uw` dosyaları proje kökünde ya da istenen
  derinlikte olabilir. `features/` ve `lib/` yalnız gelenek adlarıdır. Tarama gizli klasörleri (`.git`, `.uw-studio`),
  `target`, `node_modules`, kök `std/` klasörünü ve kendi `main.uw`'si olan alt klasörü (iç içe proje) atlar.
- Dosya = modül; `import a.b` dosyayı proje kökünden `a/b.uw` diye arar (klasörler noktayla); tek kelimelik `import kok`
  yalnız `kok.uw`'u arar, başka klasörlerde ad aramaz. Eski yer `features/a/b.uw` yedek olarak denenir; ikisi de yoksa
  hata iki yeri de söyler. `import lib.sight` → ad alanı `sight` (`sight.sees(…)`); `import lib.building as mill` → `mill`.
- **Bağlanan ad:** `import a.b` dosyanın son parçasını (`b`), `import a.b as x` ise `x`'i bağlar; kod dosyaya bu adla
  erişir. Aynı dosyada aynı bağlanan ad iki kez geçemez (hata `as` önerir); `as` ile verilen kısa ad başka bir modülün
  ya da dosyanın kendi üst düzey adının adı olamaz.
- **Adı aynı dosyalar:** farklı klasörlerde aynı adlı dosyalar olabilir. Adı projede tek olan dosyanın feature adı dosya
  adıdır (`features/sistemler/stamina.uw` → `stamina`; kayıtlar ve `slots.lock` değişmez). Aynı adı paylaşan dosyalar
  yoldan ad alır (`ozellikler/stamina.uw` → `ozellikler_stamina`; `features/` öneki atılır, klasörler `_` ile birleşir;
  benzersiz adlarla çakışan yol adı sıralı yol sırasıyla `_2`, `_3` alır).
- **Etkinlik = import zinciri (U2):** yalnız `main.uw` ve ondan ulaşılan dosyalar derlenir; bir dosyanın dinleyicileri dosya
  import edilince etkinleşir. Kütüphane dosyası dinleyici içermeyebilir; içerirse "import edildiği her yerde çalışır".
- `_` ile başlayan ad dosyaya özel; dışarıdan erişim hata. `pub` yok.
- Üretilen motor adları `uw_<modül>_<ad>`; kayda giden her ad modül adından türer (dosya yolundan değil). Modül adı ilk
  kurulumda dosyanın yerinden alınır (`features/sistemler/stamina.uw` → `sistemler_stamina`; kökte `kok.uw` → `kok`);
  `slots.lock` `[modules]` onu taşınmaya karşı sabitler.
- **Proje ayarı dilde değil, veride:** taban seçimi projenin `uw.toml` dosyasındadır (`base = "native"` ya da
  `base = "empty"`, `entry = "main.uw"`); yeni kelime yok. Yoksa `native` varsayılır ve derleme raporu bunu söyler.
- Döngüsel import hata (dosya kendini import edemez; aynı dosyayı iki kez import etmek zararsızdır). `std` sıradan UW
  kaynağıdır (`crates/uw_core/std/*.uw`, `import std.ui`); derleyici std'yi adıyla tanımaz (bugünkü `STD` sabiti kalkar).
  Projenin kendi `std/` klasörüne koyduğu `.uw` ya da `import std.<ad>` ile aynı adlı proje dosyası hata verir.

## 10. Olaylar ve koşullu sistem
```uw
on mission.agent_hit(victim: agent, attacker: agent) when attacker == player.agent { … }
on key.pressed(key_numpad_4) { … }
every 0.5 seconds when sneaking { … }
when sneaking == 1 { every 0.5 seconds { … }; on mission.agent_killed(a: agent) { … } }
when mission.template == mission_template.arena_melee_fight { on mission.agent_hit(a: agent) { … } }
event quest_done(q: number);   emit quest_done(3);   on quest_done(q) { … }
```
- **`on`** olay adları kitten: atlas'ın olay–tablo eşlemesi (`header_triggers.py` "can only be used in") hangi olayın
  hangi tabloya ait olduğunu söyler; yanlış yerde derleme hatası (U11). `on mission.*` varsayılan hedefi: oyuncunun
  girdiği tek oyunculu şablonlar — seçim kuralı kit verisinden (`kit-meta/core/aspects.toml`; bugünkü `multiplayer_`
  öneki Rust'tan çıkar). Kayıt gövdesindeki `on` (`new mission_template.x { on agent_hit … }`, `new item.x { on
  weapon_attack … }`) yalnız o kaydın tetik listesine.
- **`when`** tek koşul yapısı (U1): dinleyiciye, `every`'e, bloğa, kayda (`new`/`override`) aynı anlam: koşul tetiğin
  koşul bloğuna ya da seçeneğin/satırın koşuluna derlenir. Yan etkisiz olmalı (denetlenir). Koşul derleme zamanında
  çözülebilen şablon eşitliğiyse derleyici dinleyiciyi yalnız o şablona koyar (iyileştirme; anlam değişmez).
- **`every D`**: yinelenen; harita süreleri oyun saatine, görev süreleri görev saatine. `every frame` = her kare.
- **Kullanıcı olayı:** `event`/`emit`/`on`; dinleyiciler eşzamanlı, import sırasıyla; dönüşsüz; kendi dinleyicisinden
  statik yeniden yayım hata. Kendi olayının dinleyicisinde gövde `wait` içeriyorsa adsız bir akış olur (`max N`
  ayrıntısı ve sınırları §11'de); motor olaylarının (`mission.*`, `game.*`, `key.*`, kayıt kancaları) dinleyicisi
  `wait`/`max` almaz.
- Yükleme olayı **yoktur** (`on load` uydurulmaz, kitte yok). Eski kayıt göçü `migrate` ile (§15).

## 11. Zaman: akışlar (`wait`) (M1)
```uw
fn farewell(father: agent) {              // içinde wait var → akış (max 1)
    mission.cam_set_mode(1, 0, 0)
    wait 3 seconds
    vn.say(troop.alex_father, "Take my bow.", "I'll come back.", "Come with me.")
    wait until vn.open == 0
    wait 2 seconds
}
var scene_flow: flow
on mission.after_mission_start when said_goodbye == 0 { scene_flow = start farewell(troop.alex_father.agent) }
on mission.agent_killed(a: agent) when a == troop.alex_father.agent { scene_flow.cancel() }
fn chain() { wait quest_done(q) when q == 3; wait 2 days; emit quest_done(4) }
```
- Akış = içinde `wait` geçen fn (çıkarım). `start f()` ilk `wait`'e kadar çağıranın içinde koşar, tutamaç (`flow`) döner;
  akış içinde `wait f()` sonuna dek bekler ve dönüş değerini alır; düz `f()` hata.
- `max N` (1..255, varsayılan 1): dolu ise `start` → `none` (`--debug` günlük). Yeniden başlatma: `f.cancel_all(); start f()`.
- İptal ve okuma: `h.cancel()`, `h.running`, `f.cancel_all()`, `f.count`. Tutamaç dinleyiciler arası yalnız `var`/alanla geçer.
- `wait D` (süre), `wait until c` (yan etkisiz, her adımda okunur), `wait olay(x) when c` (kit ya da kullanıcı olayı;
  değerler parantezdeki adlara gelir, `let x = wait olay(..)` hata çünkü olay değer döndürmez). Olay beklemesi gizli
  bir dinleyici kurar: yalnız akış o bekleme durumundayken ve bekleyen olay yokken gelen olayın değerlerini saklar;
  akış başka yerdeyken ya da zaten bir olay beklerken gelen ikinci olay düşer. `when` olay geldiği anda olayın
  değerleriyle sınanır ve değerle birlikte saklanır (sonraki adımda yeniden okunmaz); `wait` öncesi bir `let`'i
  göremez (derleme hatası). Kit aileleri `mission.<tetik>`, `game.<kanca>`, `scene_prop.<prop>.<tetik>` ve
  `key.pressed`/`key.released`'tir; `menu.*` beklemesi henüz yoktur. `key.pressed`/`key.released` beklemesinde ilk ad
  anahtar seçicidir; ikinci bir ad yazılırsa olayın taşıdığı anahtar numarası ona bağlanır (`wait key.pressed(alt)` bir
  değer bağlamaz; `wait key.pressed(alt, k) when k > 0` bağlar).
- Saat birimden: `frame/seconds/minutes` = görev saati; `hours/days/weeks` = oyun saati. Yalnız haritada başlatılan akışta
  `wait N seconds` hata.
- `wait`'i geçen yereller `uwstore` örnek çerçevesine; **metin ve konum `wait`'i geçemez** (v1 dürüst sınırı).
- Görev-bağlı durumlar görev bitince iptal ("baştan oynar", VISION); haritadaki akış kayda girer; `flows.lock` kuşağı
  durum yapısı değişince artar, bekleyen eski örnekler yüklemede iptal + günlük.
- Dinleyici gövdesinde `wait` = adsız akış (`max 1`, yalnız kendi `event` dinleyicisi). `on x(..) max N { … }`: `N`
  1..255'tir (varsayılan 1), `when`den önce ya da sonra yazılır (ikisi birden hata). `when` koşulu koşu yeri
  alınmadan önce sınanır (tutmayan emit yer yakmaz); en çok `N` kopya eşzamanlı koşar, hepsi meşgulken gelen emit o
  dinleyici için düşer. `wait` içermeyen dinleyicide `max` hata verir; motor/`screen` dinleyicisi ne
  `wait` ne `max` alır. Adsız akış, event'in değil dinleyicinin yazıldığı dosyanın akışıdır; başka dosyanın event'ine
  yazılan `max N` orada ayrı bir akış olur. Motora değer döndüren kancada `wait` hata.
- `after D { B }` = akış şekeri (yeniden kurar; dış `let`'leri görür); ifade olarak `flow` değeri döner (`N = after 3 days { … }`): gramerde `after_stmt` hem deyim hem `primary`dir. `every` ayrı yapı kalır.

## 12. Kayıtlar: `new` ve `override` (U6, U7, M3)

### 12.1 `new` — 27 tablonun hepsi
```uw
new troop.river_guard like troop.swadian_recruit { name = "River Guard"; level = 12 }
new faction.north { name = "Kingdom of the North"; color = #3355AA }
new mission_template.duel { flags = [mtf_battle_mode]; entries = [ { flags = [mtef_team_0], count = 1 } ]
                            on agent_killed_or_wounded(a: agent) { … } }
new menu.camp { text = "You make camp."
                new option.rest { text = "Rest"; on pick { rest_days(1) } } }
new menu.town.option.ride before menu.town.option.town_leave { text = "Ride out"; on pick { … } }
new dialog.start -> dialog.close when talker == troop.lord_bran { text = "Welcome to the Hold." }
new presentation.box { on load { … }; on event_state_change(o) { … } }
```
- Alan adları ve türleri `kit-meta/records/<tablo>.toml` şemasından; yazılmayan alan şemanın `default`'u (kitten okunur,
  okunamayan alan zorunlu). `like` isteğe bağlı, yalnız başlıkta: önce kopya sonra ez. Şemada olmayan ad = modcunun
  `var <tür>.<ad>` alanının başlangıç değeri (`game_start`'ta yazılır).
- İç içe `{ }` = alt kayıt (giriş noktası, seçenek); `on <kod alanı>` = şemanın kod alanı (`on enter`, `on pick`,
  `on load`, `on run`, `on fire`).
- `-> <yol>` = şemada ok işaretli alanın yazımı (diyalog bitiş durumu). `before <yol>` = var olan listeye yerleştirme
  (seçenek, diyalog satırı; Native aralığına kayıt sokmak `KAYIT KIRAR`). Yazılmazsa sona.
- Yeni kayıt tablonun sonuna; sıra `slots.lock [new_<tablo>]` kilidinde (kaynak sırası değil). Hardwired konumlar
  derleyicinindir: `base: empty`'de asgari geçerli yer tutucu (şema `default`), modcu aynı adla tanımlarsa yerine geçer.
- Kimlik şablonu `troop.guard_{i}` yalnız madde düzeyi `for` içinde (§13).

### 12.2 `override` — Native ezme, tek fiil
```uw
override item.practice_sword { thrust_damage = 30 }                     // alan düzeyi
override script.give_center_to_lord(center: party, lord: troop) {        // sarma: üst düzeyde tek native()
    log("before"); native(center, lord); lord.renown += 10 }
override script.game_get_troop_wage(t: troop, p: party) -> number { return native(t, p) * 2 }   // kopya biçimi
override menu.start_game_0 { on enter { screen.map() } }
override menu.town.option.town_castle when false                        // kapatma
override dialog.lord_talk[3] when troop.relation(talker) > 10 { text = "Old friend!" }
```
- Yalnız yazılan alanlar değişir. Kayıt **asla silinmez** (kimlik = sıra). Kapatma = `when false`; boş gövde `{}` = değişiklik
  yok uyarısı. Koşulu olmayan tabloda (`item`, `troop`) `when` hata.
- `native(...)`: gövdenin üst düzeyinde tek **deyim** olarak geçerse **sarma** (öncesi `prepend_ops`, sonrası
  `append_ops`; Native gövdesi kopyalanmaz). Başka her biçimde **kopya**: Native gövdesi `script_uw_native_<ad>`'a
  kopyalanır, tetik/metin sonuçları havuz yazmacına çevrilir, `native()` değer döndürür. `base: empty`'de `native()` hata.
- Hedef başına en çok bir sahip (değiştirme/kopya/dönüşlü sarma/`when`); ayrık alanlar birleşir; dönüşsüz sarmalar import
  sırasıyla zincirlenir ve raporlanır.
- **Parmak izi:** her hedef `native.lock`'a (yol, tablo, `sha1(repr)`, metin, ilk kaynak satırı); kit değişip iz tutmazsa
  derleme durur; `uw build --relock <yol>` tek satır onaylar.
- **Diyalog satırı kimliği:** `dialog.<durum>[n]` (o durumla başlayan kit satırları arasında 0 tabanlı sıra, hazırlık
  satırları dahil); adsız tablolarda aynı kural (`simple_trigger[n]`, `mission_template.<ad>.trigger[n]`); seçenek
  `menu.<m>.option.<id>`. `uw view` her Native satırının yanına anahtarını basar.

## 13. Derleme zamanı (U5)
```uw
const TIERS = [("recruit", 4), ("footman", 10), ("sergeant", 18)]
for (i, (rank, lvl)) in enumerate(TIERS) {
    new troop.north_{rank} { name = "North {rank}"; level = lvl
        upgrade_1 = if i + 1 < TIERS.length { troop.north_{TIERS[i + 1].0} } else { none } }
}
if build.debug { on key.pressed(key_f12) { … } }
```
- **Madde düzeyinde `for`/`if` her zaman derleme zamanıdır** (fn dışında çalışma zamanı yok): kayıt, seçenek, dinleyici
  üretir. Yineleme yalnız `const` değerler ve kit aralıkları üstünde; motor işlemi çağıran ifade hata.
- `const fn`: yalnız sabit ifadeli fn derleme zamanında değerlendirilir. Gövde içinde açılım: `inline for`.
- Kural koleksiyondan: `const` → üret; motor türü (`troop`, `agent`) gövdede → motor yineler.
- Derleme zamanı yerleşikleri (kelime değil, fonksiyon adı): `enumerate(l)`, `len(l)`; `.length` aynı anlamda.
- `build.debug` ve `uw build --define x` derleme bayrakları. Makro ve `comptime` kelimesi yok. Çıktı belirlenimci.

## 14. `game_*` kancaları (M3 K3–K5, K11)
- Olay adı `game.<kanca>` (hooks.toml'daki 49 başlıktan mekanik üretilir); kayıt yolu `script.game_<kanca>`.
- `on game.X { }` = Native gövdesinin sonuna ekleme, çok dinleyici, **dönüşsüz**; değerli `return` hata + öneri.
- `override script.game_X(…) -> T { return v }` = tek sahip, dönüşlü. `return` hooks.toml'daki **bütün** kanallara iner
  (`trigger_result`, `reg0`, `s0`, `result_string`) `[DENEY 5]`'e dek; karışık kanal = demet. Her yol `return` etmeli.
- Motora değer döndüren kancada `wait` ve sunum işlemi hata. Kanca içine eklenen UW kodu kanal yazmaçlarını
  saklar/geri yükler (§16).
- `base: empty`: her kanca için betik her zaman vardır; yazılmamışsa boş gövde (değer uydurulmaz) + kanallı kancalar için
  uyarı; `[DENEY I1]` çöken kanca `hooks.toml`'da `required = true` olur.

## 15. Bellek ve kayıt (save) sözleşmesi (U9, U13, M4 §4)
- **UW'nin kendi verisi** (liste, `class`, kalıcı metin listesi, akış çerçevesi) → `uwstore_<n>` gizli askerleri,
  **sütun düzeni**, slot 0'dan, asker tablosunun en sonunda (Native `*_end` işaretlerinin arkasında).
- **Gerçek nesne alanı** (`var troop.x`, `var party.x`) → taban = kit taramasının o tür için bulduğu en yüksek yazılabilir
  slot + 1 (`kit-meta/slot_bases.toml`, üretilmiş: adlı sabitler ∪ `begin + max ofset`); `slots.lock [base]`'de kilitli.
- **Kilit ailesi** (TOML, commit edilir, yalnız büyür): `slots.lock` (biçim 2: `[schema] [base] [<tür>] [scale] [store]
  [new_<tablo>]`), `variables.lock`, `quick_strings.lock`, `flows.lock`, `native.lock`; `[DENEY 8]` sonucuna göre
  `triggers.lock`. `.lock` yoksa ama önceki derleme varsa hata (sessiz yeniden numaralama yok).
- **Kayıt etkisi raporu** her derlemede: sessiz / uyarı / `KAYIT KIRAR` (tür ya da ölçek değişimi, `uw rename`'siz yeniden
  adlandırma, Native aralığına `before`). `KAYIT KIRAR` varken `uw install` için `--save-break-ok` gerekir.
- **`migrate to N { }`**: `$uw_save_schema` (B3.9'da `variables.lock`'a girer) `< N` ise bir kez çalışan kod (Native
  `$bug_fix_version` deyimi, 0 aralıklı basit tetik). `[DENEY S1]` geçene dek kelime ayrıştırılır ama hata verir.
- Kayıt numaraları: yeniden adlandırma `uw rename` ile kilidi taşır.

## 16. Yazmaç kuralı (U8, M3 K9)
- Native'in kullandığı yazmaç "boş" sayılmaz. `s64-67` ve `pos63` her durumda yasak. `[DENEY 14]` `s68+`/`pos64+` motorda
  varsa UW havuzu oraya; yoksa `kit-meta/registers.toml` (atlas ölçümü: kitin hiç yazmadığı `s`/`pos`/`reg`).
- Havuz fn başına statik pencere (çağrı grafiği); taşarsa derleme hatası.
- **Native bağlamında** (sarma öncesi/sonrası, `when` koşulu, Native duruma eklenen diyalog satırı, Native menüye eklenen
  blok, `on game.X`): kanal yazmaçları ve Native'in sonra okuduğu yazmaçlar saklanır/geri yüklenir.

## 17. Hata modeli ve tanılama
- **Derleme:** `dosya:satır:sütun: error|warning: <mesaj>` + kaynak satırı + işaret + `help:` önerisi (İngilizce; `uw explain
  <kod> --tr` Türkçe). Bir hata dosyanın gerisini öldürmez. Örnekler masa dosyalarında (M1 §3, M3 §3, M4 §3).
- **Çalışma:** istisna yoktur (motorda da yok); başarısızlık `-> bool` ve `none` ile değerdir. `uw build --debug`: menü
  seçeneği/diyalog satırı/`when`'li olay koşulunun her yan etkisiz parçası ayrı hesaplanıp oyunda günlüğe basılır
  (`[uw mill.uw:20] build_mill hidden: player.gold >= 500 NO`); liste taşması, `none` üstünde alan, bayat tutamaç,
  dolu `max`, sıfıra bölme `--debug`'da `dosya:satır`lı. `uw log`: `rgl_log.txt` → UW kaynağına eşleme.
- **Derleme raporu** (`target/uw/report.txt`): ezme hedefleri ve biçimleri, parmak izi durumu, sarma zinciri, saklanan
  yazmaçlar, erişilemez Native menüleri, akışların saatleri ve maliyeti, kayıt etkisi, "assumed number" satırları.

## 18. Kaçış kapısı
`ms { (agent_set_speed_modifier, a, 120) }` — satır içi Module System işlemleri; UW adları (yerel, global, nesne) bağlanır;
UW karşılığı olan işlemde uyarı. Yalnız deyim konumunda. Sıfır tavanın son güvencesi (H durağı).

## 19. Bugünkü dilden göç (sessiz çeviri yok; eski yazım = hata + tam satır önerisi)
| Bugün | v1 |
|---|---|
| `menu x { option y "T" { } }` | `new menu.x { new option.y { text = "T"; on pick { } } }` |
| `extend menu.v { option … }` | `new menu.v.option.<id> { … }` |
| `talk start -> close "T" when c` | `new dialog.start -> dialog.close when c { text = "T" }` |
| `screen s { on load { } }` | `new presentation.s { on load { } }` |
| `ui.bar x { … }`, `ui.text` | `import std.ui` + `ui.bar(…)` (std fonksiyonu) |
| `new troop x like y { ham metin }` | `new troop.x like troop.y { alan = ifade }` |
| madde düzeyi `while c { }` / `while in mission` | `when c { every frame { } }` |
| `after D as N { }` + `cancel N` | `var N: flow` … `N = after D { }` … `N.cancel()` |
| `var x: list[N]` (`trp_player` slotları) | aynı yazım; depo `uwstore` (biçim 2 göçü, A0) |
| `cooldown` | std (`std.time`) |
| eski ön yüz (`uw_syntax`): `override kind x`, `area`, `attempt/require`, `save`, `dialog`, `$g`/`:l` | `override`, kullanıcı kodu, `if`/`-> bool`, `var`, `new dialog`, `ms { }` |

## 20. Deneyle kesinleşecekler (`docs/ROADMAP.md` A6 deney turu)
O1 sayı genişliği · Deney 5 kanca kanalı · Deney 8 eski tip tetik durumu · Deney 10 döngü donma sınırı · Deney 13 depo
askerinin slot boyu · Deney 14 `s68+`/`pos64+` · B1.8 gizli asker adı kayıtta · O2 `pos` z dönüşü · S1 eski kayıt yükleme ·
W1 görevde oyun saati · W2 basit tetik görevde · W4 bekleyen akışla kayıt · I1 boş taban kancaları ve yer tutucular ·
set_player_troop ile yaratma atlama (A1). Her birinin "sonuç şuysa şu seçenek" satırı masa dosyalarında ve ROADMAP'te.

## 21. P0 gerekçe tablosu (her yapı: kapsattığı genel ihtiyaç; neden mekanik kelime değil)
| Yapı | Kapsattığı | Turnusol eşi |
|---|---|---|
| `number`/`bool`/`text`/`pos`/demet/liste | her hesap, ×1000 sessiz hatalarının sonu | Python/Lua değer türleri |
| `fn`, `-> bool`, `inline`, fn değeri | her algoritma; `cf_` deyimi; betik değeri (13/17 mod) | fonksiyon, yüklem, makro olmayan açılım |
| `class` + `var troop.x` + ilk-parametre yöntemi | kendi türün; var olana alan | C `struct` + UFCS |
| `import`/`_`/dosya = modül | kütüphane, paylaşım, etkinlik | Python modülü |
| `on`/`when`/`every`/`event`/`emit` | her tetik, koşullu sistem, kendi olayın | Qt sinyali, C# `event` |
| `wait`/`start`/`flow`/`max` | sinematik, VN, görev zinciri, devriye | Python `await`, asyncio Task |
| `new`/`like`/`before`/alt kayıt | 27 tablo, sıfırdan dünya, görev şablonu, menü, diyalog | struct literal / veritabanı satırı |
| `override`/`native()`/`when false` | Native'i ezme, sarma, kapatma, `game_*` dönüşü | C++ `override`, Python `super()` |
| madde düzeyi `for`/`if`, `const fn` | toplu kayıt üretimi (derlemin 1 numaralı eksiği) | Zig `inline for`, C++ `constexpr` |
| `count/any/all/sum/min/max … where` | sayım/arama (HUD, yapay zekâ seçimi) | Python `sum(… for …)` |
| `migrate to N` | eski kayıt göçü | Django migration |
| `ms { }` | sıfır tavan | satır içi asm |

## 22. Sınav boşluklarının kapanışı (Evre 6 karşı sınav, `SINAVLAR.md` §7; başkan kararı, 1. düzeltme döngüsü)

Bu bölüm yukarıdaki bölümlerle çelişirse **bu bölüm** geçerlidir.

| Boşluk | Karar |
|---|---|
| A1 kelime ↔ kit adı çakışması (`pos.*`, `text.*`, `flow.*` …) | Kelimeler yalnız **deyim/ifade başında ve gramerdeki yerlerinde** ayrılmıştır; `.`'dan sonra her sözcük addır (`p.max`, `screen.return`). Tür adları ad alanı öneki olabilir (`pos.move_y(p, 3)`, `text.length(t)`). |
| A2 tuşun iki yazımı | Kit sabitleri **kitteki adlarıyla** yazılır (Kural 4): `key_numpad_4`, `prsntf_read_only`, `mtf_battle_mode`, `itp_primary`. Öneksiz (`numpad_4`) ya da uydurma önekli (`key.numpad_4`) yazım hata + "did you mean `key_numpad_4`". |
| A3 olay adı türetme | Mekanik kural: `ti_` ve baştaki `on_` atılır, tablo öneki atlas eşlemesinden: `ti_on_agent_hit` → `mission.agent_hit`, `ti_after_mission_start` → `mission.after_mission_start`, `ti_on_scene_prop_init` → `scene_prop.<ad>.scene_prop_init`. §11 örneğindeki `mission.start` → `mission.after_mission_start`. Okunur takma ad yalnız türetilmiş ad dosyasında (`names.uw`), dilde değil. |
| A4 `ui.*` / overlay | Kitin `overlay_*` işlemleri `overlay` türünün yöntemleridir (ilk-parametre kuralı, §5); `create_*_overlay` işlemleri `overlay` döner. `ui.*` std'nin (`std/ui.uw`) fonksiyonlarıdır; derleyicide `ui` yok (C6). |
| B1 yerel liste, boş liste | `let l: list[8] of number` = fn'e ait statik sütun (M4 K14), başlangıç 0; `[]`/`[a, b]` yalnız derleme zamanı değeri (`const`, kayıt alanı). |
| B2 sonuç veren kit işlemi | Sonuç türü `kit-meta/easy/types.toml`'dan (atlas + `manual.toml`); bulunamazsa `number` + rapor satırı "assumed number" (U15). |
| B3 yüzde | `150%` = 1,5 (Milli). Kit parametresi yüzde ölçekliyse (`scales.toml` `percent`: adında `percent`/`percentage` olan parametreler + `manual.toml`) derleyici ×100 çevirir. |
| B4 alan başlangıç değeri | `var <tür>.<ad> = v`: `troop`/`faction`/`item` gibi statik tablolarda `game_start`'ta; `party` kayıt oluşunca ve `game_start`'ta; `agent` ajan doğunca (`mission.agent_spawn`). |
| B5 türsüz kit globali/slotu, `let x: T = e` | Kit globallerinin ve slotlarının türü `types.toml` `[globals]`/`[slots]`'tan; `let x: T = e` **iddiadır** (tür denetlenir, dönüşüm yapılmaz); bilinmeyen kit globaline `: T` yazmak türü o dosya için bildirir ve rapora girer. |
| B6 metinde nesne, metin karşılaştırma | `{obj}` ve `{obj.name}` nesnenin adını basar (kitin `str_store_<tür>_name` eşlemesi). Metin `==` yalnız kitte karşılaştırma işlemi varsa (atlas; `[KİT?]` doğrulanacak, B2 adımı), yoksa derleme hatası "the kit cannot compare texts". |
| B7 `per` oranı | `x per second` türü `number` (saniye başına). `every D` bloğunda `+=`/`-=` sağında oran yazılırsa derleyici D ile çarpar; başka yerde (parametre dahil) saniye başına sayıdır, çarpma modcunundur. |
| C1 import kökü | Kök = `uw.toml`'un klasörü; `import lib.sight` = `<kök>/lib/sight.uw`; `std.` öneki ayrılmıştır (`crates/uw_core/std/`). |
| C2 `std/ui.uw` eski yazımda | C6 adımı onu v1 yazımıyla yeniden yazar (çubuk dahil); o güne dek sınavlar `ui.bar` std fonksiyonu varmış gibi yazılır. |
| C3 `mission.template` | Çalışma zamanı okuyucusu yoktur; yalnız `when mission.template == mission_template.x` **derleme zamanı yerleştirme** olarak geçerli; başka ifadede hata. |
| D1 `flow` varsayılanı | `none`; `none.running` = `false`, `none.cancel()` hiçbir şey yapmaz. |
| D2 `wait`'i geçen yerel | **Canlılık** (sonra okunan yerel), kapsam değil. |
| E1 menü kod alanında `native()` | `override menu.x { on enter { …; native(); … } }`: `native()` o kod alanının Native op listesidir; sarma/kopya kuralı (§12.2) aynen. |
| E2 boş tabanda `game_*` | Her tabanda `override script.game_X`; yer tutucunun sahibi derleyicidir; `new script.game_X` hata. |
| F1 `enumerate` | §13: derleme zamanı yerleşiği (kelime değil). |
| F2 `raw` alanlar, örnek alan adları | Tiplenmemiş alan (`stacks`, `meshes`, `spawn_records`…) tiplenene dek (I5) yalnız kitin tuple yazımıyla `raw "(…)"` değeri + uyarı. Bu belgedeki ve `SINAVLAR.md`'deki alan adları temsilîdir; geçerli ad yalnız şemadakidir (`uw check` söyler). |
| F3 boş tabanda kit slot adları | Yalnız içe aktarılan kütüphane (ya da Native betiği) tanımlıyorsa geçerli; yoksa hata "no Native in base empty: `slot_town_lord` is a Native script slot; declare `var party.lord: troop`". |
| G1 gramerde tanımsız uçlar (2026-11-29 sabah denetimi) | `call` = `(` … `)` ile biten `postfix`; `INT`/`NUMBER`/`TEXT`/`COLOR`/`UNIT` §1'deki sözcük kurallarıdır; `ms_tuple` = `(` kit işlem adı `{ "," expr }` `)` (§18). `stmt_in_hook` parametre alabilir: `"on" IDENT [ "(" bparam { "," bparam } ")" ] block` (`on event_state_change(o)`). B0 EBNF adımı bunları `uw_core` ayrıştırıcısıyla birebir eşler. |
| G2 `class` örneğini bırakmak | Her `class` örneğinin üretilmiş `free()` yöntemi vardır (kurucu gibi derleyici üretir, kelime değil): `_alive` sütununu sıfırlar; bırakılmış örneğe erişim `--debug`'da `dosya:satır`lı günlük. |
| G3 nesnesiz kit işlemlerinin adı (`screen.map()`, `screen.return()`) | Açık uç: ad alanı türetme kuralı (`change_screen_*` → `screen.*` gibi) bugün `kit-meta/core`'da veri olarak duruyor; B2'de kural mekanik olarak belgelenir ve her nesnesiz işlemin hem kit adıyla (`change_screen_map()`) hem türetilmiş adıyla yazılabildiği test edilir. Türetilmiş ad yoksa kit adı tek yazımdır. |
| F4 hardwired zorunluluk | `kit-meta/hardwired.toml`'a `required` sütunu, değerleri Deney I1'den; o güne dek hepsi yer tutucu + bilgi satırı. |
