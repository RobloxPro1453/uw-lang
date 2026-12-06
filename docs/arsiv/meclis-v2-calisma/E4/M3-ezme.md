# M3 — Native ezme, `game_*` kancaları, diyalog kimliği, kısa yazımlar, boş taban (Evre 4 masası)

> Taraflar: koltuk 1-7. Zemin: `py/uw_runtime.py:105-123,202,257` (ezme ilkeleri hazır), `crates/uw_core/src/lib.rs:178`
> (ölü `overrides`), `crates/uw_cli/src/core_build.rs:246` (D4b hatası), `kit-meta/hooks.toml` (49 kanca, kanallar,
> 4 `review`), `kit-meta/hardwired.toml`, eski ön yüzde oyunda kanıtlı `override menu`/`change option`/`remove option`
> (`crates/uw_check/src/*.rs:5,92-107`). Bağlayıcı: CATISMA §1 (U1 `when`, U6 `new`, U8 yazmaç, U12 kapalı liste, U13, U15).

## 1. Karar

**K1 — Fiil sayısı: tek `override` + `native()`.** `wrap` ve `disable` dile girmez (U12 listesine eklenmez).
`override <yol> { … }` = "bu kimliğin yerine bunu koy"; kayıt yerinde kalır (G15: kimlik = sıra, hiçbir şey silinmez).
```uw
override item.practice_sword { thrust_damage = 30 }          // alan düzeyi: yazılan alan değişir, gerisi Native
override script.give_center_to_lord(center: party, lord: troop) {
    log("before")                                            // öncesi  -> prepend_ops
    native(center, lord)                                     // üst düzeyde TEK native(...) deyimi
    lord.renown += 10                                        // sonrası -> append_ops
}
override script.game_get_troop_wage(t: troop, p: party) -> number { return native(t, p) * 2 }   // kopya biçimi
```
Derleyici iki biçim üretir: (a) **sarma biçimi** — gövdenin üst düzeyinde tek `native(...)` *deyimi* (değeri
kullanılmıyor) varsa öncesi `prepend_ops`, sonrası `append_ops`; Native gövdesi kopyalanmaz, kendi yazmaç düzeni korunur
(koltuk 2/6/7'nin `wrap` güvencesi). (b) **kopya biçimi** — başka her durumda (ifade içinde, `if` içinde, iki kez, hiç)
Native gövdesi `script_uw_native_<ad>` olarak tablonun sonuna kopyalanır (`[new_scripts]` kilidine girer); kopyada
her `set_trigger_result X` → havuz yazmacına `assign`, her `set_result_string sN` → havuz metin yazmacına dönüştürülür;
böylece `native()` değer döndürür (tetik sonucu motorda geri okunamaz, bu dönüşüm zorunlu). `native()` yoksa `replace_body`.
Menü/seçenek/diyalog/tetikte gövde = `on enter`/`on pick`/`on fire` alt bloğu (şemadan); aynı iki biçim uygulanır.
P0: ezme için 1 kelime (+1 çağrı adı), 27 tablonun hepsi aynı kural. Turnusol: evet (Python `super()`, C++ `override`).

**K2 — Kapatma: `override <yol> when false`.** `when` U1'in tek koşul yapısıdır; `override X when c` = "Native kaydı
yalnız c iken çalışır": seçenek/diyalog/tetikte koşul bloğunun başına c eklenir (`change_option` condition, Native'in
kendi gizleme deyimi `(eq,1,0)`); betikte gövde `try_begin c … try_end` içine alınır. `when false` sabit → seçenekte
`(eq,1,0)`, betikte boş gövde. Boş gövde `{}` kapatmak **değildir**: "hiçbir şeyi değiştirme" → uyarı (koltuk 4 sorgu).
Koşulu olmayan tablolarda (`item`, `troop`, `faction`…) `when` hatadır. `disable X` yazılırsa hata + öneri (§3 E3).

**K3 — Kanca yolu: `script.game_X` (kayıt), olay adı `game.X`.** Tek yol modeli: kayda dokunan her şey `<tablo>.<ad>`;
`override game.X` hata + öneri. `game.` ad alanı kit kolay katmanıyla (`game.distance_between…`) ve olaylarla paylaşılır;
`on game.X` ⇔ `script.game_X` eşlemesi mekaniktir: `hooks.toml`'daki her `game_*` başlığı bir olay üretir, el listesi yok.

**K4 — `on game.X` = dinleyici, Native gövdesinin sonuna ekler, çok dinleyici (import sırası), dönüşsüz.** İçinde
`return <değer>` hata: "bu kancanın cevabı var, `override script.game_X … -> T` yaz" (koltuk 3, 4). `on game.X -> T`
(6, 7, 8) reddedildi: iki dönüşlü dinleyici zaten hata olduğundan dönüş = tek sahip = `override`. Kanalı dolu kancada
`on` serbest (yan etki), ama eklenen kod K9 kuralıyla kanal yazmaçlarını (`reg0`, `s0`) saklar/geri yükler.

**K5 — `return` kanalı: `hooks.toml`'daki bütün kanallar.** `return v` kitin o gövdede kullandığı her kanala iner
(`trigger_result` + `review` satırlarında `reg0` da); Deney 5'e dek daraltılmaz (G8). Tür kanaldan: `trigger_result`/
`reg0` → `number`, `s0`/`result_string` → `text`; karışık kanal (`["trigger_result","s0"]`, 5 kanca) → demet
`return (n, "…")`, sıra `hooks.toml` sırası. `channels = []` kancada değerli `return` hata. Kanallı kancada her yol
`return` etmeli (aksi hata; sessiz varsayılan yok, U15). Sarma biçiminde `return` sonrası kısımda serbesttir (Deney 5).

**K6 — İki modül aynı hedefi ezerse:** hedef başına **en çok bir sahip** (kopya biçimi, `replace_body`, `return`'lü
sarma, `when` koşulu) — ikincisi hata, iki satır da gösterilir. Alan düzeyi: farklı alanlar birleşir, aynı alan iki kez
hata. **Dönüşsüz sarma** (yalnız öncesi/sonrası, `return` yok) birden çok olabilir: import sırasıyla zincirlenir
(ilk import en içte), derleme raporunda basılır. Kütüphane bileşimi böyle çalışır (sahibinin import zinciri ilkesi).

**K7 — Parmak izi ve `native.lock`.** Her ezme hedefi için Py2.7 tarafında `fingerprint(entry)` = `sha1(repr(entry))`
(Native kaydı, UW yamalarından önce). Derleyici bekleneni yamaya koyar; `expect()` uyuşmazlıkta kaynak satırlı hata
verir. İlk derlemede yazılır, sonra yalnız büyür (U13):
```toml
# native.lock — written by uw build; commit it. A changed fingerprint stops the build.
kit = "sha1:9c1e…"                       # whole-kit fingerprint (bilgi; tek başına durdurmaz)
[[target]]
path = "dialog.lord_talk[3]"             # K8 biçimi
table = "dialogs"
fingerprint = "sha1:a1f3…"
text = "What can I do for you?"          # yalnız insan için (diyalog/menü/seçenek)
first = "features/court.uw:12"
```
Kaynaktan kalkan hedefin satırı kalır (`unused = true`), silinmez. Kit değişip izi tutmazsa derleme durur;
modcu farkı `uw view <yol>` ile görür, `uw build --relock <yol>` ile o tek satırı onaylar (toplu onay yok).

**K8 — Diyalog satırı kimliği: tek biçim `dialog.<durum>[n]`.** `<durum>` kitin başlangıç durumu dizgesi; `n` = o
durumla başlayan satırlar arasında kit sırası, **0'dan**, hazırlık satırları (`_never_displays`, `uw_runtime.py:191`)
dahil. `[n]` dilin genel indeksidir (yeni simge yok). `.12` (5) sayı yoluyla, `#n` (6, 7) yeni simgeyle reddedildi;
metin seçici `["…"]` (1) ikinci biçim olduğu ve metinler tekrar ettiği için reddedildi — okunurluğu `uw view` (her satırın
yanına anahtarını basar) ve `native.lock`'taki `text` sağlar. Kayma riskini parmak izi kapatır. Aynı kural adsız
tablolara: `trigger[n]`, `simple_trigger[n]`, `mission_template.<ad>.trigger[n]`; seçenek `menu.<m>.option.<id>`.

**K9 — Native ortasında koşan UW kodunun yazmaç kuralı (U8'in uygulaması).** "Native bağlamı" = sarma öncesi/sonrası,
`when` koşulu, Native duruma eklenen diyalog satırının koşulu/sonucu, Native menü/seçeneğe eklenen blok, `on game.X`.
Orada: (1) UW geçicileri yalnız ölçülmüş havuzdan (`kit-meta/registers.toml`: kitin hiç yazmadığı `s`/`pos`/`reg`;
s68+/pos64+ deneyi olumluysa oradan); (2) hedef kanca kanalı (`reg0`, `s0`) ve atlas ölçüsüne göre o kayıtta Native'in
eklenen noktadan **sonra okuduğu** yazmaçlar UW kodundan önce havuza saklanır, sonra geri yüklenir (`assign`,
`str_store_string_reg`, `copy_position`); (3) `s64-67`, `pos63` her durumda yasak; (4) havuz taşarsa hata. Kopya biçiminde
`native()` çağrısını aşan metin/konum yerelleri zaten havuzdadır (Native havuza yazmaz → korunur). Parametre: sarma
öncesinde UW kendi `store_script_param`'ını üretir (Native'in okumasını beklemez).

**K10 — Kısa yazımlar: `menu`, `screen`, `extend`, `talk`, `reply` kalkar; tek biçim `new <yol>` / `override <yol>`.**
U6 her kaydı `new <tablo>.<ad>` ile kurar; `menu x {…}` aynı AST'nin ikinci yazımıdır. `screen` ayrıca kitin `screen.*`
kolay işlemleriyle çakışır (ops.json:11164) → `presentation.x`. Var olan kayda alt kayıt eklemek genel kural:
`new menu.town.option.ride before menu.town.option.town_leave { text = "Ride out"; on pick { … } }` (`before <yol>`
isteğe bağlı başlık eki, yazılmazsa sona; diyalogda motor kuralı gereği Native satırlarının önüne, `insert_before_state`).
```uw
new dialog.start -> dialog.close { text = "Welcome to the Hold."; when talker == troop.lord_bran }   // eski: talk start -> close "…" when …
```
`-> <yol>` diyalogun bitiş durumu başlığıdır (şemanın `next` alanının yazımı; tek tabloda değil, şemada `arrow` işaretli
alan olan her tabloda). Eski yazım derleme hatası + satırın tam yeni hâli önerilir (U3 deseni, sessiz çeviri yok).

**K11 — Boş tabanda eksik `game_*`:** `hooks.toml`'daki her kanca için betik **her zaman var** (motor adla arar);
modcu yazmadıysa yer tutucu **boş gövdedir** — değer uydurulmaz (koltuk 3). Kanalı dolu her yazılmamış kanca için uyarı
("engine reads an unset result"). Deney I1 bir kancada çökme/yanlış davranış gösterirse o kanca `hooks.toml`'da
`required = true` (kanıtla) olur → yazılmazsa hata. Boş tabanda `native()` hata ("no Native body in base empty").

**K12 — Hardwired yer tutucu: asgari geçerli kayıt (şema `default`), Native kopyası değil.** Başvurular yalnız başka
hardwired yer tutuculara. `hardwired.toml` genişler (A0-a): menü 1 `start_phase_2`, `process_dialogs.py:68`'in 15 ayrılmış
diyalog durumu (durum numaralamada ilk sıralar), animasyonlar. Tek istisna veriyle: kaydın `fill = "kit"` alanı —
yalnız kitin "hepsi sabit" dediği tablo (animasyonlar, `module_animations.py:77`); bu Native mekaniği değil motor
sözleşmesidir, yalnız oyunla gelen kaynaklara başvurur. Modcu aynı adla tanımlarsa yer tutucunun yerine geçer.

**K13 — Derleme raporu** (`build.rs:243` etki raporu genişler, her derlemede, `uw build` çıktısı + `target/uw/report.txt`):
hedef yolu · biçim (field/replace/wrap/copy/when) · kaynak satırı · iz durumu (new/same/CHANGED) · sarma zinciri · K9
saklanan yazmaçlar · erişilemez kalan Native menüler (bugünkü uyarı) · boş tabanda yazılmamış kanallı kancalar.

## 2. EBNF parçası
```ebnf
override_item = "override" path [ params ] [ "->" type ] [ when_clause ] [ block ] ;
new_item      = "new" path [ "->" path ] [ "like" path ] [ "before" path ] block ;   (* U6 + K10 *)
when_clause   = "when" expr ;                                   (* U1; yan etkisiz *)
path          = name { "." name | "[" int_lit "]" } ;          (* dialog.start[3], menu.town.option.trade *)
params        = "(" [ param { "," param } ] ")" ;  param = name ":" type ;
native_call   = "native" "(" [ expr { "," expr } ] ")" ;      (* yalnız override gövdesinde, base native *)
on_hook       = "on" "game" "." name [ "(" [ param { "," param } ] ")" ] [ when_clause ] block ;
return_stmt   = "return" [ expr | "(" expr { "," expr } ")" ] ;
```

## 3. Hata ve uyarı metinleri
- E1 `features/court.uw:12:10: error: native fingerprint changed for dialog.lord_talk[3]` — note: locked text "What can
  I do for you?", kit now "Greetings."; help: `uw view dialog.lord_talk` then `uw build --relock dialog.lord_talk[3]`.
- E2 `features/wage.uw:4:5: error: on game.get_troop_wage returns a value` — help: this hook answers the engine (channel
  trigger_result); write `override script.game_get_troop_wage(t: troop, p: party) -> number { … }`.
- E3 `main.uw:20:1: error: unknown word disable` — help: to switch a Native entry off write `override menu.town.option.town_castle when false`.
- E4 `lib/a.uw:8:1: error: script.game_start has two owners` — note: also replaced at `lib/b.uw:3:1`; help: keep one
  replacement, or make both side-effect wraps (one top-level `native()`, no `return`), or use `on game.start`.
- E5 `features/x.uw:9:1: error: dialog.start[40] does not exist` — note: state `start` has 31 lines (0..30); help: `uw view dialog.start`.
- E6 `main.uw:3:1: error: native() in base empty` — help: base empty has no Native body; write the body yourself.
- E7 `main.uw:14:1: error: menu is not a word` — help: `new menu.camp { text = "Camp" … }` (full rewritten line printed).
- E8 `features/wage.uw:4:5: error: not every path returns a number` — help: the engine reads trigger_result; add `return`.
- E9 `features/hud.uw:7:9: error: register pool full in Native context (script.game_start, append)` — note: 6 text values live; help: split into a `fn`.
- W1 `main.uw:30:1: warning: override item.practice_sword {} changes nothing` — help: write a field, or `when false` to switch off (not for items).
- W2 `warning: base empty: 21 hooks with a result are not written (engine reads an unset result)` — list in report.

## 4. Kayıt (save) etkisi
- `native.lock` **kayıt dosyasını değil anlamı** kilitler: Native kaydının kimliği (sıra) hiç değişmez, yalnız içerik.
  Kayıp riski yok; kit değişince yanlış satırı ezme riski E1 ile kapanır.
- Kopya betikler `script_uw_native_<ad>` `[new_scripts]` (`slots.lock` ailesi) ile tablonun sonuna; sıra yalnız büyür.
  Kaynaktan kalkan kopya yer tutucu boş betik olarak kalır (U13).
- `override` ile Native gövdesini değiştirmek kaydın verisini değiştirmez; ama Native'in kayda yazdığı slotları artık
  yazmayan bir gövde eski kayıtta o slotları eski değerle bırakır → rapor "replaced body writes fewer slots" bilgisi.
- Tetik/menü koşulu (`when`) kimlik değiştirmez; G6 deneyi (tetik durumu kayda giriyor mu) sonucuna göre `triggers.lock`.
- Boş tabanda yer tutucular hardwired konumları kilitler; `[new_<tablo>]` kilidi yer tutucuları ilk sıralarda tutar.

## 5. Muhalefet şerhi
- **Koltuk 2, 5, 6, 7 (`wrap`/`disable` ayrı fiil):** "Üç fiil niyeti okunur kılar; `native()`'in konumuyla anlam
  değiştirmesi (sarma ↔ kopya) gizli bir kural." Ret: anlam değişmiyor — her iki biçimde Native gövdesi o noktada bir
  kez koşar; fark yalnız üretilen kod ve rapor bunu `wrap`/`copy` diye basar. `disable` ise `when` varken ikinci koşul
  yapısı olurdu (U1 ihlali); E3 hatası kelimeyi arayanı doğru yazıma götürür.
- **Koltuk 5, 8 (`menu`/`talk` kısa yazımı):** "En sık yazılan satır uzar, LLM ve sahibi zorlanır." Ret: U6 zaten
  `new` dedi, iki yazım bir anlam = 1'in kırmızı çizgisi; maliyet E7 tam-satır önerisi ve `-> <yol>` başlığıyla düşük.
- **Koltuk 6, 7, 8 (`on game.X -> T`):** "Kanca bir olaydır, dönüş olay dinleyicisinde doğal." Ret: tek sahip kuralı
  dönüşü zaten tekilleştiriyor; tekil sahip = `override`. Çok dinleyicili olay + tekil dönüş iki kurala bölünürdü.
- **Koltuk 1 (metin seçici `dialog.start["…"]`):** "Sıra numarası okunmaz." Ret: ikinci biçim; aynı metin birden çok
  satırda (Native'de sık) belirsiz; okunurluk `uw view` + lock `text` ile.
- **Koltuk 4 (kitin en basit değeri / Native kopyası yer tutucu):** Ret: değer uydurmak (kural 4) ve Native sızıntısı;
  boş gövde + uyarı + I1 kanıtlı `required` veriyle aynı güvenliği uydurmasız verir. Animasyon istisnası `fill="kit"` veridir.

## 6. Açık kalan (yalnız deneyle)
| Deney | Ne gözlenir | Sonuca göre |
|---|---|---|
| **Deney 5** (kanal) | `game_get_troop_wage`'de yalnız `reg0` vs yalnız `set_trigger_result` vs ikisi; iki kez `set_trigger_result` | Motor tek kanalı okuyorsa `hooks.toml` daralır (K5 aynı kalır, daha az op); son yazan kazanıyorsa sarma biçiminde `return` serbest, kazanmıyorsa `return`'lü sarma kopya biçimine zorlanır |
| **I1** (boş taban kancaları) | Boş gövdeli 49 kancayla yeni oyun, savaş, kasaba, ücret | Çöken/yanlış davranan kanca `required = true` (K11); hiçbiri değilse uyarı kalır |
| **I1-b** (hardwired) | `start_phase_2`, 15 durum, şema-default yer tutucularla açılış | Bir yer tutucu yetmezse o tabloya `fill = "kit"` (kanıt satırıyla), başkası değişmez |
| **s68+/pos64+** (U8) | `str_store_string s70` ve `pos70` okunur mu | Varsa K9 havuzu oraya, sakla/geri yükle yalnız kanal yazmacı; yoksa ölçülmüş havuz |
| **K9-oyun** | Köy büyüğüne Native durumda eklenen satır + `{s65}` metni; Native hitabı bozulmuyor mu | Bozulursa atlas canlılık ölçüsü genişler (okunan yazmaç listesi) |
| **E-3** (sınav) | Kit kaydı elle değiştirilmiş kopyayla derleme | E1 çıkmalı; çıkmazsa parmak izi `repr` kararsız (Deney: iki derleme aynı hash) |

## 7. Uygulama adımları
1. `kit-meta/hardwired.toml` + `crates/uw_decomp/tests/hardwired_t122.rs`: menü 1, 15 durum, animasyonlar (`fill`) — test: kit ID dosyasıyla konum eşit (A0-a).
2. `kit-meta/records/*.toml` `default` sütunu (U6) — test: hardwired tablolarda her alanın default'u var.
3. `py/uw_runtime.py`: `fingerprint(entry)`, `expect(lst, ref, hash, origin)`, `results_to_pool(ops, reg, sreg)`; silme işlevi eklenmez — test: py altın (aynı kit iki kez = aynı hash; alan değişince farklı; `results_to_pool` tetik sonucunu atamaya çevirir).
4. `crates/uw_core/src/native_edit.rs` (yeni): `NativeEdit { target: Target, form: Field|Replace|Wrap{before,after}|Copy|When(cond), expect, origin }`, `Target = Name|Option|DialogLine{state,n}|Trigger{owner,n}`; K6 sahiplik denetimi — test: iki sahip = E4, iki dönüşsüz sarma = zincir sırası.
5. `crates/uw_core/src/parse.rs` + `ast.rs`: `override_item`, `native_call`, `new … -> … before …`; `menu/screen/extend/talk/reply/disable` E3/E7 — test: U12 kapalı liste testi, eski yazım hata metni altın.
6. `crates/uw_core/src/lower/mod.rs` (+ M bölünmesinde `lower/native.rs`): sarma/kopya ayrımı, K5 kanal inişi (`hooks.toml`), K9 sakla/geri yükle — test: `uw_core/tests/golden` (sarma = prepend/append, kopya + `results_to_pool`, `return` → `set_trigger_result`+`reg0`).
7. `crates/uw_core/src/lib.rs`: `overrides` (ve `disable(native…)` yorumu) silinir → `native_edits`; `crates/uw_cli/src/core_build.rs:246` D4b hatası kalkar, `NativeEdit` → `Patch` (`replace_field/replace_body/prepend_ops/append_ops/change_option/insert_before_state` + `expect`) — test: kit derlemesi + `uw_sim`.
8. `native.lock` okuma/yazma (`crates/uw_core/src/slots.rs` yanında `native_lock.rs`), `--relock <yol>` — test: yalnız büyür, kayıp lock + önceki derleme = hata (U13).
9. `crates/uw_cli/src/build.rs` rapor (K13) + `uw view` diyalog anahtarları — test: rapor altın.
10. Eski ön yüz `override/change option/remove option` sınavları (`examples/menu_demo`) yeni sözdizimine; oyunda aynı görünüm (E2/3 deney 9), sonra `uw_check` yolu emekliye.
