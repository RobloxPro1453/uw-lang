# E2 / Koltuk 2 — Derleyici mühendisi

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Derleyiciye mekanik kelimesi girmez; motor kelimeleri
> kitten (`kit-meta/easy/ops.json`, atlas). Sıfır tavan: 1060 işlem, ~94 kanca, 27 tablo. Native üstü + sıfırdan dönüşüm.
> Bu koltuğun ölçüsü: her öneri "hangi crate/dosya, ne değişir" düzeyinde uygulanabilir mi?

Kısaltmalar: M = `crates/uw_core/src/lower/mod.rs`, CB = `crates/uw_cli/src/core_build.rs`, RT = `py/uw_runtime.py`,
CK = `crates/uw_check/src/lib.rs`, KIT = `Module_system 1.171/`.

## 1. Tez

UW v1'in derleyicisi **gerçek bir derleyici gibi katmanlı** olmalı: ayrıştır → ad çöz + **tür denetimi (tek yer)** →
yapılı ara dil (UIR: sanal yazmaç, blok, askıya alma noktası) → yazmaç tahsisi → Native `Op`. Bugün bu dört iş M'nin
3963 satırında iç içe; B (metin her yerde), D (`wait`) ve E (`override`) bu yapıya eklenirse her biri öncekini bozar.
En önemli 3 şey: **(1) `Ty` + tek denetim geçişi** (ölçek ×1000 türün parçası; sessiz `None`=sayı biter),
**(2) çakışmasız yazmaç tahsisi** (yeni kanıt: Native'in kendisi `s60-67` ve `pos60-63`'ü kullanıyor, aşağıda),
**(3) tek ön yüz**: `uw_syntax`+`uw_check` köprüsü (CB:282-295) kaldırılmadan "tek dil" yoktur.

**Yeni kanıt (bu oturumda grep):** UW'nin "kendi" dediği yazmaçlar Native'de dolu. `s60..s67` KIT'te
`module_dialogs.py` 95, `module_strings.py` 44, `module_scripts.py` 43, `module_game_menus.py` 3 satırda;
`pos60..pos63` `module_scripts.py` 26, `module_mission_templates.py` 6 satırda; `reg52-59` boş, `reg60/61` kullanılıyor.
M:3005 ve M:3077 yorumu ("compiler's own") **yanlış**. Bugün UW kodu Native'in ortasında koşmadığı için (yalnız sona ekleme)
çoğunlukla zararsız; `wrap … before` (E) ve diyalog koşulu (`talk … when`) geldiği an Native'in tuttuğu `s60`'ı ezer.

## 2. Dil v1 önerisi (derleyici gözüyle)

Her yapı: sözdizimi · ne üretir · P0 gerekçesi · turnusol ("örneği duymasaydı yine olur muydu?").

### 2.1 Boru hattı (önce bu; dil yapısı değil ama hepsinin zemini)
- `uw_core/src/` yeni dosyalar: `ty.rs` (`enum Ty { Num(Scale), Bool, Text, Obj(Kind), Pos, List(Box<Ty>, cap),
  Record(Id), Tuple(Vec<Ty>), Handle(FlowId), Unit }`, `Scale = Milli|Raw`), `check.rs` (ad çözme + tür çıkarımı +
  bütün tür hataları; çıktı: her `Expr`'e `Ty` yazılmış HIR), `uir.rs` (sanal yazmaçlı yapılı IR), `regalloc.rs`,
  `flow.rs` (`wait` dönüşümü), `native_edit.rs` (override/wrap).
- M bölünür (davranış değişmeden, ilk iş): `lower/{expr,cond,stmt,items,records,menus,talk,time,ui,kit}.rs`. Sınır M'deki
  mevcut gruplar: ifade M:2987-3420, koşul M:3418-3625, deyim M:2395-2680, öğeler M:1447-2092, tür çıkarımı M:2695-2860
  (→ `check.rs`'e taşınır, `expr_kind`/`getter_kind`/`call_kind` tek `type_of` olur).
- `Scaled::{Lang,Engine}` (M:281) ve `to_engine` (M:2992) `Ty::Num(Scale)`'den otomatik: atama/çağrı sınırında denetçi
  `Milli↔Raw` dönüşümünü kendisi koyar. E1/02(c)'deki `assign_var` (lang_value) / `assign_field` (expr) ikiliği bu
  sayede tek kurala iner. **Bilinmeyen tür = derleme hatası**, sayıya düşüş yok.
- Turnusol: evet; her derleyici böyle katmanlanır, örnekten bağımsız.

### 2.2 Tür modeli
```
let ad = "Alex"                  // Text yerel
var lider_adi: text              // kalıcı metin (kayda girer)
let p = agent.position           // Pos
let (en_iyi, puan) = best_of(party.main)   // demet
record Ganimet { item: item, adet: number }  // kendi kaydın (class değil, v1'de yöntem yok)
var ganimetler: list[32] of Ganimet
```
- Derleyici: Text yerel = sanal metin yazmacı (2.3). Kalıcı `var x: text` = bugünkü gizli troop adı mekanizması
  (`declare_text` M:596, `uwtext_*`, CB:289-291) — yeni mekanizma icat edilmez, **genelleştirilir** (liste elemanı metin =
  ardışık gizli troop aralığı, `slots.lock [new_troops]` sırasıyla).
- `record` = alan başına bir slot aralığı (bugünkü `List{base,len}` M:296 ve `slot_for` M:530 düzeninin çok alanlı hâli);
  `list of Record` = alan başına paralel liste. Yöntem/kalıtım yok (v1 dışı); fonksiyon `fn ver(g: Ganimet)` yeter.
- Demet: çok dönüş = `reg0..regK` (dönüş kanalı tür imzasından); `let (a,b) =` yerel çifti. Kit'in çok çıktılı işlemleri
  (`ops.json`) aynı kanaldan.
- Pos değeri parametre/dönüş/yerel olabilir; global/liste/kayıt alanı **olamaz** (motor konumu slota yazamaz; yazmak
  isteyen x/y/z sayısını saklar). Bu kural `check.rs`'de tek satır hata.
- P0: tür sayısı 9; mekaniğe ait tür yok. Turnusol: evet.

### 2.3 Yazmaç tahsisi (görünmez ama dilin doğruluğu buna bağlı)
- Fiziksel havuzlar: metin `s0..s67`, konum `pos0..pos63`, sayı geçicisi `:_tN` yereli (zaten betik-yereli, sorunsuz).
  **Kural:** Native'in koştuğu bağlamda (wrap/before, diyalog koşulu, menü enter ekleri) UW yalnız Native'in **o kayıtta
  canlı olmayan** yazmaçlarını kullanır. Pratik çözüm: `kit-meta/registers.toml` = atlas çıkarımında KIT'ten ölçülen
  "Native'in hiç yazmadığı yazmaçlar" listesi (bugün `reg52-59` boş; `s`/`pos` için ölçülecek) + Native'in dokunduğu
  yazmaçlar için **kaydet/geri yükle** (`str_store_string_reg` / `copy_position`) sarmalayıcısı, yalnız wrap/diyalog
  bağlamında.
- UIR'de sanal yazmaç; `regalloc.rs` **çağrı grafiğine göre statik pencere** verir: her `fn` kendi yazmaç aralığını
  alır, aralık kendisini (dolaylı) çağıran her `fn`'nin canlı aralığıyla kesişmez. Çağrı grafiği zaten var (M:254 yürüyüşü).
  Havuz biterse **hata** (bugün M:3077/3005 sessizce 9.'yu 1.'nin üstüne yazar).
- Özyinelemeli `fn` metin/konum tutamaz → `check.rs` hatası ("özyinelemeli fonksiyonda metin yereli yok; kalıcı `var`
  kullan"). Sayı özyinelemesi serbest (betik-yereli).
- Metin içi `{expr}` (`reg52..59`, M:3850) aynı tahsise bağlanır; tek metinde 8 sınırı kalkar (gerekirse `s` ara yazmacına
  önceden biçimlenir).
- Turnusol: evet (Python'un yığın çerçevesi gibi).

### 2.4 Zamanda akan kod: `wait`
```
fn veda(baba: agent) {
  show "Babam yaklaştı."
  wait 2 seconds
  wait until baba.distance_to(player.agent) < 3
  show "Git oğlum."
}
on mission.agent_spawn(a: agent) when a.troop == troop.avci_baba {
  let h = start veda(a)          // h: Handle
}
on mission.agent_killed(a: agent) { stop h_of(a) }   // ya da: stop all veda
```
- `wait` yalnız bir **akış fonksiyonunda** (içinde `wait` geçen `fn`) yazılır; akış fonksiyonu yalnız `start f(..)` ile ya
  da başka bir akış fonksiyonundan çağrılır (`check.rs` kuralı). Normal `f()` çağrısı hata: "bu fonksiyon bekliyor; `start`".
- `flow.rs` dönüşümü (UIR üstünde): her `wait` bir **durum** sınırı. Canlılık analizi `wait`'in ötesine geçen yerelleri
  bulur → yalnız onlar **örnek çerçevesine** taşınır. Çerçeve = gizli bir kaydın slotları: örnek `k`, alan `j` →
  `slot = base + k*W + j` (bugünkü `List` slot düzeni, M:556 `list_block`). Alanlar: `durum`, `uyanma_ms`, `bağlam`, canlı
  yereller. Metin yereli `wait`'i geçemez (hata, "kalıcı `var` kullan") — v1'de dürüst sınır.
- Dağıtıcı: mevcut kare dağıtıcısı (`script_uw_mission_frame`, `lower/time.rs:184-195`) her canlı örnek için
  `try_for_range` + `durum`a göre `try_begin` zinciri. Saat: görev içinde `$uw_clock_ms`, haritada saat dağıtıcısı;
  `wait` hangi saatte beklediğini derleme zamanında bilir (E1/03 c1: görev saati haritada akmaz → harita bağlamındaki
  `wait N seconds` = hata, `wait N hours` geçerli).
- Çok örnek: kapasite `start` noktasında değil akış fonksiyonunda: `fn veda(baba: agent) max 8 { … }` (genel sözcük,
  liste kapasitesiyle aynı); dolarsa `start` başarısız olur (koşul işlemi gibi `if start …` ile denetlenebilir).
- İptal: `stop h`, `stop all veda`. Görev bağlamında başlamış örnek görev bitince (`ti_on_mission_end`/
  `ti_before_mission_start` sıfırlaması, time.rs:190) **otomatik iptal**; bunu derleyici bağlam bilgisinden üretir.
- Kayıt: çerçeve slotta → kayda girer. `flows.lock` (slots.lock yanında): akış başına sürüm = durum listesinin parmak izi;
  sürüm değiştiyse yüklemede eski örnekler iptal edilir (veri bozmaktan güvenli). M6 masası bunu onaylamalı.
- `after D {}` (M:2172) bu altyapının özel hâli olarak yeniden yazılır (tek durumlu akış); `detached_block` (M:2142)
  yerellerini görmeme sorunu kendiliğinden kalkar.
- Turnusol: evet (Python üreteci/`await`). Mekanik sözcük yok.

### 2.5 Koşullu sistem / etkinlik
```
system savas_hud active when game.in_mission and player.agent.is_alive {
  on mission.agent_hit(a: agent) { … }
  every 1 second { … }
}
```
- Derleyici: blok içindeki her dinleyicinin koşul bloğunun başına tek `active when` ifadesi eklenir (bugünkü `when` →
  condition block yolu, M:1948-1976). Ayrıca `system X` bir **ad alanı** ve `features/x.uw` dosyası varsayılan olarak
  kendi sistemi. Görev şablonu hedefleme: `active in mission_template.arena` → `MissionTarget::Named` (lib.rs:63-67,
  bugün üreticisi yok) doldurulur; koşul maliyeti yok çünkü tetik yalnız o şablona girer.
- `when` yan etkisiz olmalı (E1/03 c2): `check.rs` koşul bağlamında yalnız okuma + koşul işlemlerine izin verir.
- Turnusol: evet.

### 2.6 Native ezme: `override` / `wrap` / `disable`
```
override script.game_get_troop_wage(troop: troop, party: party) {
  return troop.level * 20
}
wrap script.give_center_to_lord(center: party, lord: troop) {
  before { log "{center.name} verildi" }
  after  { center.relation_to_player += 5 }
}
override menu.town.option.town_leave { text = "Kasabadan çık" }
disable menu.town.option.town_castle      // seçenek koşulu (eq,1,0) olur, liste yeri korunur
override dialog.lord_talk[3] { text = "…" }   // adsız satır: (durum, sıra) + parmak izi
```
- Derleyici: `Lowered.overrides` (lib.rs:178, ölü alan) silinir; yerine `native_edits: Vec<NativeEdit { table, key,
  action: Replace|Before|After|Empty|SetField(name,val), expect: Fingerprint, origin }>`. `key`: `Name(id,#n)` |
  `Option(menu,id)` | `DialogLine{state,nth}` | `TemplateTrigger{template,index}`.
- CB `to_patches_with` (CB:246-248 D4b hatası kalkar) bunları `Patch`'e çevirir; RT'ye **yalnız 2 yardımcı** eklenir:
  `fingerprint(entry)` (Py2.7 `repr`→sha1; tuple/int/str repr deterministik) ve `expect(entry, hash, origin)`
  (uyuşmazlıkta `UwRuntimeError("features/x.uw:12: Native'in bu kaydı değişmiş")`). Ezme işlemleri RT'de **zaten var**:
  `replace_entry` :105, `replace_body` :115, `prepend_ops` :119, `append_ops` :123, `change_option` :257.
- `native.lock`: ilk derlemede (table, key, hash, kit_hash) yazılır; sonra değişirse derleme durur (ROADMAP E amacı).
- `wrap` param okuma: kanca imzası `kit-meta/hooks.toml` ve betiğin kendi `store_script_param` satırlarından; `before`
  bloğu Native'in parametre okumasından **sonra** değil önce koşar → UW kendi `store_script_param`'ını üretir.
- `disable` = gövdeyi/koşulu boşaltır, **kaydı listeden silmez** (id = liste yeri; E1/05 d4).
- Adsız diyalog satırı: kimlik `dialog.<durum>[n]` (n = o durumdaki Native sırası); `uw view` her Native satırının yanına
  bu anahtarı basar (modcu kopyalar, tahmin etmez — AGENTS kural 4). Parmak izi "kastettiğim satır bu" kanıtıdır.
- Çakışma: iki özellik aynı kaydı `override` ederse hata; `wrap` zinciri import sırasıyla, etki raporunda basılır
  (`impact_report` build.rs:243 genişler).
- Turnusol: evet; kelimeler tablo/kayıt adları kitten.

### 2.7 `game_*` kancaları ve dönüş değeri
- `on game.X(..) {}` = Native gövdesinin **sonuna** ekleme (bugün yalnız `game_start`, M:1896). v1: `atlas.is_hook` ile
  49 kancanın hepsi (bugün tek kullanım M:1898).
- Dönüş: `return v` kancanın kanalına derlenir; kanal **veriden**: `hooks.toml` (`trigger_result`/`reg0`/`s0`).
  `check.rs` dönüş türünü kanaldan denetler (s0 kanalı → Text). Kancayı tamamen değiştirmek `override script.game_X`.
- Turnusol: evet (kanal listesi kitten, derleyici hook adı bilmez).

### 2.8 Kayıt tanımı (27 tablo, `like`'sız)
```
new troop veteran { name = "Veteran Guard"  level = 28  faction = faction.kingdom_1
                    items = [item.sword_medieval_a, item.mail_shirt] }
new troop veteran2 like troop.veteran { level = 30 }
```
- Derleyici: `uw_core/src/records.rs` gövdeyi **UW ifadesi** olarak ayrıştırır (bugün ham metin, parse.rs:420-430) ve
  alanları doğrudan `kit-meta/records/<t>.toml` şemasından tipler; `like` isteğe bağlı = "bu kaydın değerlerinden başla".
  Çıktı yine `NewRecord` ama `body: Vec<(field, Value)>`. CB:282-295'teki `uw_syntax::parse`+`check_with_schemas`
  köprüsü kalkar.
- Toplu üretim (derlemde LazyFlag/şablon fonksiyonları, E1/04 d): 2.9 `const fn` ile.
- Görev şablonu: `new mission_template arena_x { flags=… entries=[…]  on agent_spawn(a: agent) { … } }` — tetikler
  kaydın içindeki `on` bloklarıyla (scene prop tetiği zaten böyle, M:1989).
- Sıra: tablo sonuna ekleme + `slots.lock`; aralık sabitleri (`kingdoms_end`) için E1/04 c'deki sorun açık (§4).

### 2.9 Derleme zamanı
```
const fn lord(i: number) -> troop_fields { … }
for i in 1..20 { new troop "lord_{i}" like troop.knight_1_1 { level = 20 + i } }   // üst düzey: comptime
```
- Derleyici: `check.rs` sonrası küçük bir **HIR yorumlayıcısı** (`comptime.rs`): yalnız sabit ifade, `const fn`, üst
  düzey `for`/`if`. Motor işlemi çağıran kod comptime'da hata. Makro yok (v1'de gereksiz, araç zincirini bozar).
- Turnusol: evet (derlem: kayıtlar Python döngüsüyle üretiliyor).

### 2.10 Döngü kontrolü
- Deyim düzeyinde `while cond { }` döngüsü + `break` / `continue`. Öğe düzeyindeki sürekli `while` (M:2092) adını
  `during` ya da `system … active when`'a bırakır (dil mimarının kararı; ben çakışmanın kaldırılmasını şart koşuyorum).
- Üretim: `try_for_range :_w, 0, LIMIT` + `:_brk` bayrağı; `break` = bayrak 1 + kalan deyimler `eq :_brk 0` korumalı;
  `continue` = o yinelemenin kalanını atlayan koruma. LIMIT varsayılan büyük sabit, aşılırsa sessiz bitiş değil
  `uw` hata ayıklama derlemesinde uyarı.
- Turnusol: evet.

### 2.11 Modül / ad alanı
- Dosya = modül; `import economy.wages` → `wages.fn_adı`; `import x as y`. Ad karıştırma `uw_<modül-yolu>_<ad>`
  (bugünkü `uw_<feature>_` öneki genellenir). Görünürlük v1'de yok (hepsi açık); döngüsel import hata.

### 2.12 Hata modeli
- Derleme: tek `uw_diag` tipi (satır+sütun+aralık+yardım); `uw_core::Error` (lib.rs:205) buna geçer. Tür hataları yalnız
  `check.rs`'den. Kit adımı hataları RT'den `origin` ile kaynağa döner (bugün "uw bug" diye yanlış atfediliyor,
  E1/05 c).
- Çalışma zamanı: kit'in koşul işlemi başarısızlığı = `if` içinde değer; `fn` "başarısız olabilir" türü (`-> bool`).
  İstisna yok (motor desteklemez).

### 2.13 Eski ön yüzün emekliliği
Bugün eskiye dayananlar: kayıt (CB:282-295), `override`/`change/remove option` (CK:2480-2650), `uw_decomp`, `roundtrip.rs`,
`words.rs`, `build.rs` (grep `uw_syntax::`). Sıra: (1) 2.8 records.rs → köprü kalkar; (2) 2.6 → override yolu uw_core'da;
(3) `uw_decomp` çekirdek sözdizimi üretir (F/G zaten bunu ister); (4) yalnız-eskide olanlar: `area` → kullanıcı kodu
(`std`), `attempt/require` → `if`, `save` → `var`, ham işlem/`$global` → **kaçış kapısı** `native { (op, args) }` (H);
(5) `tests/golden` girdileri çekirdeğe çevrilir; (6) `uw_syntax`, `uw_lower` silinir; `uw_check`'ten yalnız `Patch` IR +
şema okuyucu kalır, `uw_patch` crate'ine taşınır.

### 2.14 Test stratejisi
1. **Çekirdek altın test** `crates/uw_core/tests/golden/<vaka>/{input.uw, expected.ops}` (`UW_BLESS=1`): `Lowered`'ın
   metin dökümü. Bugünkü golden yalnız eski ön yüzde (`uw_cli/tests/golden.rs` "parses, checks and emits").
2. **`uw_sim`** (yeni crate, en değerli öneri): ~120 Native işlemini (atama, aritmetik, `try_*`, slot, dize yazmacı, konum,
   koşul bayrakları) Rust'ta yorumlayan küçük makine. Ölçek ×1000, yazmaç ezilmesi, `wait` durum makinesi, `break`
   oyunsuz test edilir; özellik testi: rastgele ifade → `uw_sim` sonucu == Rust'ta hesap.
3. **Kit derlemesi**: her `examples/*` gerçek kitle; `native.baseline.json` ile **dokunulmayan** çıktılar bayt-aynı (bugün
   yalnız `build_project` karşılaştırıyor, CB `run` çağırmıyor).
4. **Gidiş-dönüş**: Native → decomp (çekirdek) → derle → 32/32 bayt-aynı (F/G ölçüsü).
5. Oyun: CHECKUP kuyruğu; yalnız motor davranışı (yazmaç, `break` deyimi, akış kaydı) için.

## 3. Yol haritası önerisi

A korunur (saha gerçeği önce). Değişiklikler:
- **B0 (yeni, B'nin ilk adımı): derleyici iskeleti** — M bölünmesi (davranış aynı, testler aynı kalır), `ty.rs`+`check.rs`,
  `uw_sim` ilk 40 işlem, çekirdek altın test. Gerekçe: B1 "metin her yerde" yazmaç tahsisi ister; tahsis UIR ister.
  B0'sız B1 = M'ye yeni yama.
- **B'ye ekle:** 2.3 yazmaç tahsisi + `kit-meta/registers.toml` ölçümü (yukarıdaki s60/pos60 bulgusu yüzünden ZORUNLU).
- **E'yi D'nin önüne al:** E yalnız B'nin değer modeline dayanır; A1 (başlangıç akışı) ve eski ön yüz emekliliğinin yarısı
  E'de. D'nin gerektirdiği "kim bekliyor" C'den gelir; sıra **A → B → C → E → D** ya da C ile E paralel değil ardışık.
- **E sonuna adım:** "E-son: `uw_syntax` emekliliği 1-2-5" (2.13). F/G sonuna: "decomp çekirdek sözdizimi → 3-6".
- **H'ye ekle:** kaçış kapısı `native { }` H1'den önce (eski ön yüzün ham işlem gücünü devralmak için).
- **M'ye ekle:** `flows.lock`/`native.lock` kayıt uyumu (M1 içinde); `uw_sim` bulanık test (M4).
- I: `like`'sız kayıt 2.8 E'de gelirse I yalnız boş taban deneyi kalır.

## 4. Riskler ve açık sorular
1. **Native hangi yazmacı nerede canlı tutuyor?** → atlas çıkarımına "kayıt başına yazılan/okunan yazmaç" sayımı; wrap'lı
   bir Native betiği + `uw_sim` ile ezilme testi; oyunda bir lord diyaloğuna UW koşulu ekleyip `{s60}` metnini gözle.
2. **`try_for_range` döngü değişkenini her yinelemede motor mu yeniler?** (`break` üretimi buna bağlı) → [DENEY] tek görev
   tetiği, `KNOWLEDGE.md`'ye.
3. **Akış çerçevesi kayıtta** sürüm değişince güvenli mi? → kaydet, kodu değiştir, yükle; `flows.lock` sürüm iptali gözle.
4. **Kare dağıtıcısının maliyeti** (örnek × durum zinciri her kare) → `time::report` maliyet tablosuna akış satırı;
   100 örnekle görev FPS ölçümü.
5. **Py2.7 `repr` parmak izi kararlılığı** (float, iç içe tuple) → aynı kit iki kez derle, hash eşit; bir alanı değiştir, farklı.
6. **`wrap before` param okuma**: Native betiği `store_script_param` dışında yazmaç okuyorsa → hooks.toml'a imza
   alanı; 5 gerçek betikte el denetimi.
7. **Aralık sabitleri** (`kingdoms_end`) sona eklenen kayıtları dışarıda bırakıyor → E1/04 c; çözüm "aralık ortasına
   ekleme" id kaydırır = kayıt bozulur. Masa M6 karar vermeli; kanıt: Native krallık döngülerini sayan grep.
8. **Comptime yorumlayıcısı** kapsamı kayabilir → kural: motor işlemi = hata; test: `const fn` + 20 kayıt üretimi.

## 5. Kırmızı çizgilerim
1. **Sessiz yanlış kod yok:** yazmaç rotasyonunun ezmesi, bilinmeyen türün sayıya düşmesi, 9. metnin 1.'yi silmesi gibi
   her "derlendi ama yanlış" yolu derleme hatasına dönüşür. B0 olmadan B1/D/E'ye başlanmaz.
2. **İki ön yüz v1'e girmez:** v1 kapısında (O1) `uw_syntax`/`uw_lower` silinmiş, kayıt yolu uw_core'da olmalı.
3. **Native'in ezilmesi parmak izsiz yapılmaz** ve hiçbir kayıt listeden silinmez (id = liste yeri); Native değişince
   derleme durur, oyun içinde sessiz kayma kabul edilmez.
