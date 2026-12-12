# Denetim 2026-12-12 — 01: `crates/uw_core`

**Kapsam:** `crates/uw_core` (parse / check / lower / ty / error / slots / regalloc —
derleyicinin kalbi; yaklaşık 41 bin satır üretim kodu, 53 test dosyası). Yöntem:
dosyaları baştan sona okumak değil, şüpheli desenleri (unwrap/expect/index, `as`
cast, saturating/wrapping, döngüler, sessiz fallback) grep'leyip her adayı
bağlamında doğrulamak. Temel doğrulama: `cargo test -p uw_core --lib` →
**231 passed, 0 failed** (bu denetim sırasında koşuldu). Kanıtlayamadığım her
şey "şüphe" diye işaretli; kanıtladıklarım kesin hüküm.

---

## Bulgular

### [KRİTİK] Parser'ın kabul ettiği ağaç, lowering'i stack overflow'la öldürüyor

**Kanıt:** `crates/uw_core/src/parse.rs:241-250` — kodun kendi yorumu itiraf ediyor:

> "the *lowering's* walk is the known remainder: measured on a 2 MiB debug thread
> it overflows between depth 350 and 400 standing alone, and at far less composed
> inside nested blocks (depth 250 inside 30 `if` blocks already overflows…)"
> (parse.rs:241-244)

Parser, `MAX_EXPR_DEPTH = 1024` (parse.rs:250) derinliğe kadar ağaç kurmayı
*bilerek kabul ediyor* (gerekçe: iki tam `MAX_SPINE` zincirini reddetmemek).
Ama aynı dosyanın kabul ettiği 400-derin bir ifade, 2 MiB thread'de lowering
walk'unda stack overflow yapıyor. Stack overflow Rust'ta panic değildir;
process abort'tur — kullanıcıya hata mesajı da gidemez.

**Neden sorun:** "Dosyayı derleyici taşıyamıyor" ile "derleyici çöküyor" aynı
şey değil. Geçerli (parser'a göre) bir `.uw` dosyası, uzaktan/kötücül niyet
bile gerekmeksizin, el yazısı derin bir aritmetik zinciriyle bile derleyici
process'ini öldürebilir. Yorum "follow-up for the lowering" deyip geçiyor
(parse.rs:245-249) ama takip kaydı yok; sınır düşürülmemiş, walk iterative
değil.

**Öneri:** Ya lowering'in ifade walk'ını (ve `ty::type_of_with` +
`check::check_expr` rekürsiyonlarını) explicit stack'e çevir, ya da
`MAX_EXPR_DEPTH`'i lowering'in taşıyabildiği sınıra (ölçülen 350'nin altında,
bileşik durumda daha da altında) indirip gerekçeyi yeniden yaz. İkisinden
biri yapılana kadar bu, belgelenmiş bir çökme yoludur. 2 MiB thread'de
lowering'i koşan bir regression testi de yok (yorum yalnızca drop + checker
walk'unu doğruladığını söylüyor, parse.rs:240-241).

---

### [KRİTİK] Kilit dosyalarında i64 taşması: debug'da panic, release'de sessiz veri bozulması

**Kanıt (dur-kalk zinciri tamam):**

1. `crates/uw_core/src/slots.rs:296-306` — slot değerleri yalnızca `< 0`
   denetimiyle kabul ediliyor; üst sınır yok. `validate_store_column`
   (slots.rs:855-878) da aynısını yapıyor: negatif yasak, tavan yok.
2. `crates/uw_core/src/slots.rs:408` overlap denetimi:
   `a.base < b.base + b.len && b.base < a.base + a.len` — `i64::MAX` yakınında
   `base + len` overflow eder. Aynı toplamlar hata mesajında da basılıyor
   (slots.rs:414-416). `set_store_column`'da birebir aynısı: slots.rs:733.
3. `crates/uw_core/src/flows_lock.rs:463-471` — `next_fid()`:
   `.max().unwrap_or(0) + 1`. `parse` (flows_lock.rs:177-181) fid için yalnızca
   `fid >= 1` istiyor; `fid = 9223372036854775807` geçerli sayılıyor, sonra
   +1 taşıyor.
4. `crates/uw_core/src/flows_lock.rs:381,406` — `entry.r#gen += 1`;
   `parse` gen için yalnızca `>= INITIAL_GEN` istiyor (flows_lock.rs:182-187).
5. `crates/uw_core/src/lower/mod.rs:1571` — `lock.highest(&lock_table).map_or(0, |n| n + 1)`
   (saturating değil; komşu kodlarda saturating_add kullanılmış,
   örn. declare.rs:519-523 — tutarsızlık da burada).
6. Workspace profili `overflow-checks` açmıyor:
   `Cargo.toml:33-36` (release: lto/strip/codegen-units). Yani release'de
   taşmalar **wrap** ediyor.

**Neden sorun:** slots.lock / flows.lock commit'li, elle düzenlenebilir
metinler. `base = 9223372036854775807, len = 5` yazan bir satır:
debug/test derlemesinde parse anında panic (overflow), release derlemesinde
sessizce **overlap denetimini baypas eder** — iki store column aynı slotlara
yazmaya devam eder (kayıt bozulması sınıfı, en ağır hata türü). fid wrap ise
iki flow'a aynı fid'i verir. Fail'in şekli derleme profiline göre değişiyor;
ikisi de kabul edilemez.

**Öneri:** Üç lock parser'ına da üst sınır koy (slot/fid/gen için makul
tavan, örn. `i32::MAX` — Warband slot/fid evreni zaten küçük) ve aritmetiği
`checked_add` + açık `Err` ile yap. Taşan değer testi ekle (aşağıda test
boşlukları).

---

### [ORTA] `check_expr`, her düğümde alt ağacı yeniden tipliyor: karesel iş + string alloc fırtınası

**Kanıt:**

- `crates/uw_core/src/check.rs:720` — `check_expr` önce `type_of_with(expr)`
  çağırıyor (bütün alt ağaç üzerinde rekürsif).
- `check.rs:783-784` — Binary'de `check_binary` (check.rs:835'te sol ve sağ
  için **yeniden** `type_of_with`) sonra sol/sağ için rekürsif `check_expr`
  (her biri yine tam alt ağaç). Yani derin bir sol-zincirde her seviye
  diğerini iki kez tipliyor: toplam iş O(N²).
- `check.rs:759` — Unary iç düğümü üçüncü kez tipliyor.
- `check.rs:903` — `check_condition` koşulu bir kez daha tipliyor.
- Her `type_of_with`, `Path` düğümlerinde `path_names` ile **iki String
  tahsis edip join ediyor** (`crates/uw_core/src/ty.rs:517-531`) ve bunu
  embedded `KitData`'da hash lookup için kullanıyor (ty.rs:578-582, 586-589).

**Neden sorun:** İzinli en derin ağaç 1024 (parse.rs:250): tek bir ifade
~10⁶ hash lookup + string tahsisi üretebilir. Dosya genelinde davranış
kareselden kötüsü değil ama "büyük girdide üstel/karesel" kalıbının ders
kitabı örneği; ayrıca aynı tip bilgisi 3 kez hesaplanıp atılıyor (side
table'a yazılan değer, yandaki iki hesapla aynı oluyorsa bile).

**Öneri:** Tek geçiş: `type_of_with`'i iç düğümden döndür, Binary/Unary
kararını o değerle ver. `path_names` için Cow veya interned anahtar.

---

### [ORTA] regalloc SCC'si "iterative" değil — rekürsif + her adımda adjacency clone

**Kanıt:** `crates/uw_core/src/regalloc.rs:747` yorumu
"Strongly connected components (Kosaraju, **iterative**)" diyor ama
`visit` (regalloc.rs:750-765) ve `gather` (778-793) özyinelemeli closure'lar;
üstelik her ziyarette `for callee in next.clone()` (regalloc.rs:760) ve
`for caller in next.clone()` (789) ile komşuluk kümesinin tamamı kopyalanıyor.

**Neden sorun:** (a) Dokümantasyon-kod çelişkisi: "iterative" iddiası yanlış.
(b) Çağrı zinciri derinliği = rekürsiyon derinliği. Binlerce `fn`'nin
zincirleme çağrıldığı bir modda (veya kötü niyetli girdide) visit/gather
stack'i KRİTİK-1'dekiyle aynı sınıftan şişirir. (c) Clone'lar gereksiz iş:
indeks aralığını iterator etmek yeterliydi.

**Öneri:** Explicit stack'e çevir, yorumu düzelt, clone'ları kaldır.

---

### [ORTA] Lowering'in planner'a "güvenerek" index/expect yaptığı yerler diagnostic'e dönüşmüyor

**Kanıt (seçilmiş, bağlamı okunmuş olanlar):**

- `crates/uw_core/src/lower/flow.rs:1677` —
  `.expect("the planner checked it is an event")` hemen ardından
  `self.fn_params[&key].clone()` (flow.rs:1678) ve döngüde
  `params.kinds[index]` (flow.rs:1695). Planner üçünü de "checked" sayıyor;
  biri kaçırırsa kullanıcı girdisiyle **panic**, hata mesajı değil.
- `crates/uw_core/src/lower/flow_plan.rs:812` aynı desen:
  `.expect("the caller checked it is an event")` → `self.ctx.fn_params[&key]`
  (flow_plan.rs:816).
- `crates/uw_core/src/lower/inline.rs:236` — `inline_key(parts).expect("caller checked")`.
- `crates/uw_core/src/lower/expr.rs:706` —
  `flow_handle(...).expect("a value for running")`; guard yukarıda
  `expr_kind == "flow"` (expr.rs:704) ama `flow_handle` sözleşmesindeki
  örtük coupling hiçbir tipte görünmüyor.
- `crates/uw_core/src/lower/class.rs:318,443,460,475,637-638,669` —
  `fields[index]` + `.pos.expect(...)` / `.list.expect(...)` zinciri.
  (Bunlarda guard'ların tam kapsamını tek tek kanıtlayamadım; **şüphe**
  olarak işaretliyorum — ama desen aynı: invariant kodda değil, yorumda.)

**Neden sorun:** Planner ve lowering aynı crate'de; sözleşme kayarsa
(sonradan eklenen bir event şekli, sayımı tutmayan bir argüman listesi)
bedel, kullanıcıya giden `file:line: mesaj` yerine process panic'i olur.
Bu site'lerin hiçbiri için "planner gerçekten garanti ediyor" testi yok.

**Öneri:** Index/expect yerine `ok_or_else(error at span)`. En azından
`fn_params[&key]` ve `kinds[index]` için `get()` + named error.

---

### [ORTA] `line_at`, metin interpolasyonu başına dosya başından tarıyor: O(interpolasyon × dosya boyutu)

**Kanıt:** `crates/uw_core/src/lex.rs:93-95`:

```rust
pub fn line_at(text: &str, offset: usize) -> u32 {
    text[..offset.min(text.len())].matches('\n').count() as u32 + 1
}
```

Çağrı yerleri: `crates/uw_core/src/parse.rs:3819, 3838, 3863, 3871, 3919` —
hepsi `text()` içinde, yani her `{expr}` ve her kaçış karakteri için dosya
başlangıcından itibaren tam tarama. Aynı desenin altı kopyası TOML hata
eşlemesinde de var (`crates/uw_core/src/lower/mod.rs:252,266,292,316,337,364`)
ama onlar yalnızca gömülü küçük dosyalarda hata anında çalışıyor; `line_at`
asıl sıcak yol.

**Neden sorun:** K interpolasyonlu büyük dosyada iş O(K × N). Üstelik
gereksiz: lexer token'a zaten `span.line` dolduruyor (lex.rs:176-178) ve
`Tok::Str` başlangıcının satırı biliniyor; metin içi satır, başlangıç
satırı + aradaki `\n` sayısıyla (yalnız string aralığı) bulunabilir.

**Öneri:** `line_at`'i string aralığıyla sınırla ya da token satırını taşı.

---

### [ORTA] İki geçişli lowering: tam klon + iki tam tur + O(E²) hata dedup + modül kontrolünde yeniden lex

**Kanıt:**

- `crates/uw_core/src/lower/mod.rs:463` — `let mut all: Vec<File> = files.to_vec();`
  her `lower_once`'da tüm AST'yi derin kopyalıyor; `lower_with` bunu iki kez
  koşuyor (mod.rs:441,445), yani tipik build her dosyayı 2× klon + 2× lower.
  Kodun kendi yorumu maliyeti itiraf ediyor: "including std costs ~400 ms of
  declare work per call in debug builds" (mod.rs:417-420).
- `crates/uw_core/src/lower/mod.rs:618-622` — hata dedup'u
  `told.contains(&error)` ile doğrusal tarama: E hata için O(E²),
  her karşılaştırma `Error`'un string alanlarıyla.
- `crates/uw_core/src/modules.rs:52` — `modules::check` her dosyanın
  source'unu **yeniden lex** ediyor (parser zaten lex etmişti);
  `top_names(owner)` da pencere başına yeniden hesaplanıyor (modules.rs:119).

**Neden sorun:** Bunlar tek tek küçük ama çarpanlar birikiyor: 2 pass ×
klon × re-lex × O(E²) dedup. Büyük modlarda derleme süresi gereksiz yere
şişiyor; `skip_std` hızlı yolu yorumu (mod.rs:417-420) sorunun bilindiğini
ama kökün (iki pass + klon) durduğunu gösteriyor.

**Öneri:** File'ları `Rc`/paylaşılan slice ile taşı veya tek sefer klonla;
dedup için `HashSet<(file,line,message)>`; lexer token'larını File'da sakla
veya modül kontrolünü parser çıktısından besle.

---

### [ORTA — şüphe] `uw_pool` boş/kısa/geçersiz dış veride panic üreten cast ve index'ler

**Kanıt:** `Arg::Reg(u8)` (lib.rs:52) register numarasını 8 bit'e sıkıştırıyor.
Üretim yerlerinin bir kısmı korumasız:

- `crates/uw_core/src/lower/items.rs:2716-2717` — `uw_pool[0]`, `uw_pool[1]`
  doğrudan index (uzunluk ≥2 varsayımı kodda yok).
- `crates/uw_core/src/lower/text.rs:20` — `pool[pool.len() - 1 - k]`:
  boş pool'da `usize` underflow → panic. `text_fn_reg` bunu k=0 ile
  koşulsuz çağırıyor (text.rs:35).
- `crates/uw_core/src/lower/pos.rs:195,212` ve `tuple.rs:312,647,682` —
  `uw_pool[index] as u8`: değer 255 üstüyse sessiz wrap (yanlış register!).
- `CoreData::from_toml`, yalnızca **string** pool boşsa gömülü değerle
  dolduruyor (lower/mod.rs:383-385); numeric/position pool boş kalırsa
  yukarıdaki yollar panic'e açık. `CoreData::from_path` pub API
  (mod.rs:345) — yani gömülü dosyayla sınırlı değil, dış veriyle tetiklenebilir.

**Şüphe gerekçesi:** Gömülü `registers.toml` bugün sağlam olduğu için pratik
tetikleyici, dışarıdan yüklenen bozuk/boşaltılmış bir registers dosyası
olur. Kod yolu kesin; tetiklenebilirlik veri kaynağına bağlı.

**Öneri:** `registers_from_toml`'da her pool için minimum uzunluk + değer
aralığı (≤255) doğrula; cast yerlerinde `try_into` + named error.

---

### [KÜÇÜK] Lexer sayı literallerini sessizce bozuyor: kesir kesiliyor, devasa sayı kırpılıyor

**Kanıt:** `crates/uw_core/src/lex.rs:309-314` — kesir kısmında yalnızca ilk
3 basamak alınıyor (`digits.chars().take(3)`), kalan basamaklar *sessizce
atılıyor*: `0.1234` → 123 (milli), `1.2345` → 1234. Hata/uyarı yok, test yok
(`0.1234`/`1.2345` araması crate'de sonuç vermedi). Buna karşın yüzde
kesri **yuvarlanıyor** (lex.rs:321-322: `milli.saturating_add(500) / 1000`) —
iki komşu kod yolu iki farklı politika. Devamı: `lex.rs:296-301` saturating
çoğaltma — 26 basamaklı literal sessizce `i64::MAX` milli oluyor
(clamp davranışı testle pinlenmiş: tests/lane7_regressions.rs:20-22; yani
bilinçli karar ama kullanıcıya söylenen hiçbir şey yok).

**Öneri:** 3'ten uzun kesirde ya yuvarla (yüzdeyle tutarlı) ya hata ver;
clamp durumunda en azından bir diagnostic üret.

---

### [KÜÇÜK] Sabit katlama sessizce wrap ediyor; bit-op katlaması hata veriyor — tutarsız katılık

**Kanıt:** `crates/uw_core/src/lower/expr.rs:1155-1166` — `wrapping_add`,
`wrapping_sub`, `wrapping_rem` ve `(... as i128 * ...) as i64` kırpması:
taşan sonuç sessizce sarıyor. Aynı dosyanın bit-op katlaması ise taşmada
hata veriyor (expr.rs:1240-1243, `checked_mul(...).ok_or_else("too large")`).
İki kardeş yol iki farklı politika.

**Neden sorun:** Katlanmış sabit ile runtime'da engine op'una çevrilen aynı
ifadenin taşma davranışı ayrışabilir (şüphe: engine tarafının taşma
davranışını kanıtlayamıyorum). En azından kendi içinde tutarsız.

**Öneri:** İki yolda da aynı politikayı seç (tercihen: taşmada named error).

---

### [KÜÇÜK] `fn_kind_ty`, çıplak `list`'i `Obj("list")` diye tipliyor — bugün zararsız, yarın mayın

**Kanıt:** Parser, parametre tipinde `list of number`'ı çıplak `"list"`
olarak kodluyor (`crates/uw_core/src/parse.rs:2024-2026`; fn-type içinde de
aynı: parse.rs:732-734) — `list:<kind>` yalnızca kind'li listelerde yazılıyor.
Ama `crates/uw_core/src/ty.rs:418-424` `word_ty` içinde `"list"` hiçbir
özel dala girmiyor ve `Obj("list")` oluyor; `list:` içermeyen her sözcük
Obj sayılıyor. Ayrıca `word_ty`'deki `list:` rekürsiyonunun derinlik sınırı
yok (ty.rs:418-419), oysa aynı dosyadaki kardeş fonksiyon
`schema_ty_at` 16 derinlik sınırını bilerek koyuyor (ty.rs:459-462).

**Neden sorun:** Bugün tek çağıran sonuç `Ty`'yi atıp yalnızca `is_some()`
bakıyor (lower/inline.rs:211), o yüzden yanlış tip kimseyi ısırmıyor. Ama
fonksiyon "kind text → Ty" sözleşmesiyle sunuluyor; ilk gerçek tüketicisi
gelince `fn(list of number)` parametresini obje sanacak. Derinlik sınırının
olmaması da aynı dosyada iki ayrı standart demek.

**Şüphe notu:** Girdi parser'dan geldiği için iç içe `list:list:...` bugün
üretilemiyor (eleman tipi tek ident) — rekürsiyon riski pratikte düşük.

**Öneri:** `"list"` için `List(Num(Milli))` dalı ekle; rekürsiyonu
`schema_ty` ile aynı sınırla koru.

---

### [KÜÇÜK] `Ty::Fn` aynı veriyi iki kez taşıyor: `ret` ve `ret_tuple`

**Kanıt:** `crates/uw_core/src/ty.rs:450` —
`ret: Box::new(Ty::Tuple(tuple.clone())), ret_tuple: tuple`. Aynı tuple
hem `ret`'in içinde hem ayrı alanda yaşıyor; `name()` ise `ret_tuple`
doluyken `ret`'i tamamen yok sayıyor (ty.rs:163-171).

**Neden sorun:** İki temsil, bir doğru kaynak olmaması demek. `ret`'i okuyan
gelecekteki bir tüketici Unit sanabilir, tuple sanabilir — ikisi de "haklı"
görünecek. Drift'e davetiye.

**Öneri:** Tek temsil: ya `ret: Box<Ty>` (tuple dahil) ya `ret_tuple`;
`name()` ve kurucuları tek kaynaktan besle.

---

### [KÜÇÜK] `SlotLock::insert` yazma yolunda invariant uygulamıyor (bugün guard'lı, yarın açık)

**Kanıt:** `crates/uw_core/src/slots.rs:809-829` — `insert` negatif slotu
reddetmiyor, var olan `(kind, name)`'i farklı numarayla sessizce eziyor,
aynı numarayı ikinci bir alana vermeyi de engellemiyor. Oysa `parse` aynı
şeyleri reddediyor (slots.rs:300-306): yani `insert` ile üretilen bir lock,
`to_text` → `parse` turunda patlayabilir (kendi ürettiğini okuyamayan
writer). Üç çağıranın üçü de `get().is_none()` guard'lı
(declare.rs:517, mod.rs:1355, mod.rs:1570) — bugün erişilemez olduğu için
KÜÇÜK, ama invariant yorumda yaşıyor, tipte değil. Aynı dosyada
`set_module` (slots.rs:756-758) boş part adı ve üzerine yazmayı da
doğrulamıyor.

**Öneri:** `insert`'te `slot >= 0` + duplicate-slot + "var olanı farklı
numarayla ezme" reddi ekle; guard'ları kaldırma, ucuzlasınlar.

---

### [KÜÇÜK] Dokümantasyon–kod çelişkileri (üçü kesin, biri kayıt amaçlı)

1. **`[schema]` adı format-1'de sıradan kind değil.** slots.rs:45-47
   "in a format-1 file they stay ordinary kind tables" diyor; ama okuyucu
   `[schema]`'yı **her zaman** format bildirimi sayıyor (slots.rs:206-240:
   `format = 34`'lük bir kind tablosu "unsupported format" hatası olur,
   `stamina = 34` satırlı `[schema]` tablosu "has no `stamina` line"
   hatası olur). `insert` da `schema`'yı her formatta reserved sayıyor
   (slots.rs:810-813). `base/scale/store` için doc doğru, `schema` için yanlış.
2. **"Production fingerprinting lives in flows_lock" yanlış.**
   flow_plan.rs:156 yorumu böyle diyor; oysa üretim parmak izini
   `Plan::structure()` hesaplıyor, tüketenler flow.rs:803 ve mod.rs:1654
   (FlowMeta.fingerprint). flows_lock yalnızca opak string saklıyor.
   `fingerprint()` sarmalayıcısı üretimde hiç çağrılmıyor — `#[allow(dead_code)]`
   yalnızca testler için duruyor. Yorum ölü kodu da yanlış gerekçelendiriyor.
3. **regalloc "iterative"** — yukarıda [ORTA] ile aynı bulgu.
4. **(Kayıt amaçlı, çelişki değil)** error.rs:38-49'daki "Producer status
   (audited 2026-12-11)" notunu doğruladım: E0308 gerçekten class.rs:91-96'da
   üretiliyor; E0301/E0304 iddiaları parse tarafındaki testlere dayanıyor.
   Not doğru ama tek günlük bir denetim anlık görüntüsü; kod değiştikçe
   bayatlayacak. Ya testle pimle ya da "tarihli" olduğunu öne çıkar.

---

### [KÜÇÜK] Tekrarlanan bloklar: aynı kod üç/dört kez yazılmış, biri düzelsin ötekiler unutulsun

**Kanıt (grep ile sayıldı):**

- TOML anahtar alıntılama `fn key()` üç kopya: slots.rs:124, flows_lock.rs:480,
  native_lock.rs:279 — birebir aynı gövde.
- Scale sözcüğü iki kaynak: `slots::scale_word` (slots.rs:95-100) ile
  `ty::Scale::word` (ty.rs:55-60) aynı `"raw"/"milli"` eşlemesini yapıyor.
- TOML hata eşleme closure'ı altı kopya: lower/mod.rs:245-367
  (event_tables, registers, slot_bases, slot_families, aspects, from_toml).
- Milli→ondalık gösterimi: exact bir formatter var (declare.rs:1070-1076)
  ama 10 yer f64 bölmesi kullanıyor (parse.rs:110,118,120; class.rs:333;
  lists.rs:300,541; text_runs.rs:186; expr.rs:1276; items.rs:1536,2220).
  f64 gösterimi büyük değerlerde hassasiyet kaybeder ve bilimsel gösterime
  kayabilir (ör. saturate olmuş devasa literal hata mesajında `9.223e18`
  gibi görünür — kozmetik ama tutarsız).
- `Arg::Reg(n) => format!("reg{n}")` ve kardeş render dalları view
  ailelerinde dağınık (view_h1.rs:183,312; view_text.rs:348; view_f6.rs:212;
  view.rs:452) — kapsam kalbin dışı ama aynı crate; render politikası
  değişirse beş yer avlanacak.

**Öneri:** `key()` ve scale sözcüğünü tek ortak modüle; TOML hata eşlemesini
tek helper'a; milli formatter'ını tek fonksiyona çek, f64'lüleri kaldır.

---

### [KÜÇÜK] Sessiz veri düşürme noktaları (her biri tek satır, toplamı desen)

- `crates/uw_core/src/ty.rs:292,296` — `KitData::from_texts` TOML hatasını
  `.ok()` ile yutup boş tabloya dönüyor. Gömülü veri (include_str!) için
  "graceful absence" dokümante; ama bozuk gömülü dosyada alarm yok — checker
  sessizce körleşir (her şey Unknown → W3 yağmuru, gerçek neden görünmez).
- `crates/uw_core/src/lower/kit.rs:411-414` — aynı `sig_key`'e sahip ama
  farklı `path`'li kit girdisi sessizce atılıyor (`Some(_) => {}`).
- `crates/uw_core/src/lower/kit.rs:995,1000` — hooks channels/comment
  dizisindeki string-olmayan öğeler `filter_map` ile sessizce düşüyor.
- `crates/uw_core/src/flows_lock.rs:311-314` — `set_copies` aralık dışı
  değeri sessizce yutuyor ("declaration error's business" — çağıran
  unutursa copies sessizce 1 kalır).
- `crates/uw_core/src/parse.rs:3879,3903` — string içi `{expr}` alt-parser'ının
  `warnings` alanı birleştirilmiyor; yalnızca `errors` taşınıyor. Alt-parser
  üretebileceği tek warning türü bu yolda var mı kanıtlayamadım (**şüphe**)
  ama yapı gereği her warning sessizce düşer.
- `crates/uw_core/src/view.rs:107-113` — SlotView cache anahtarı
  `kit_hash + üç len`; `kit_hash` boş atlas'larda (`unwrap_or("")`) aynı
  uzunluklu iki farklı atlas aynı anahtara çarpabilir (**şüphe** —
  kit_hash'in gerçek atlas'larda her zaman dolu olduğunu kanıtlayamadım).

**Öneri:** En azından ilk ikisine diagnostic/log; kit.rs:413'teki düşüş
sayacı veya hata olarak yüzeye çıksın.

---

### [KÜÇÜK] Tutarsız hata/denetim politikaları

- **Çift kod prefix'i:** regalloc mesajları `"E5: ..."` ile başlıyor
  (regalloc.rs:231,251,263,281) ve ayrıca `code: E5_REGISTER_LIFETIME`
  taşıyor. `Error`'un Display'i kodu basmıyor (lib.rs:356-359) ama katalog
  render yolu kullanan tüketici kodu iki kez görebilir (**şüphe** —
  `uw_cli` render yolunu bu denetimde izlemedim). Tek yerden karar verilsin.
- **Katılık tutarsızlığı:** `not 5` checker'da E2 mismatch (check.rs:760)
  ama `5 and true` sessiz geçiyor (check.rs:871-879 yalnızca Text'i
  reddediyor). Biri sıkı biri gevşek; gerekçe (sayı koşulu serbest)
  `and/or` için de geçerliyse unary de gevşesin, değilse binary de sıkılaşsın.
- **İki lock, iki katılık:** native_lock fingerprint'te sha1 zorunlu
  (native_lock.rs:105-107); flows_lock yalnızca boş-olmama denetliyor
  (flows_lock.rs:188-198) — yazım hatası olan bir fingerprint sessizce
  kilitlenir, `grow` karşılaştırması hep "değişti" sanır.

---

### [KÜÇÜK] Test boşlukları (grep ile doğrulandı)

1. **Fuzz kapsamı dar:** `crates/uw_core/fuzz/fuzz_targets/` altında yalnızca
   iki hedef var (`sal_e07_parse_fuzz`, `sal_e07_lock_read_fuzz`). Parse ve
   lock okuma fuzz'lanıyor; **lower / check / regalloc hiç fuzz'lanmıyor** —
   tam da KRİTİK-1 ve ORTA-3'teki panic sahanın olduğu yerler.
2. **Overflow değeri testi yok:** crate genelinde `i64::MAX` geçen test
   yalnızca lex saturate testi (tests/lane7_regressions.rs:20-22). Lock
   dosyalarına devasa fid/gen/base/slot yazan hiçbir test yok; KRİTİK-2'deki
   yollar test ağının dışında.
3. **Kesir testi yok:** 4+ basamaklı ondalık (`0.1234`) hiçbir testte yok;
   truncate davranışı ne pinli ne reddedilmiş.
4. **KRİTİK-1 regression testi yok:** parse.rs:240-249 yorumu drop ve
   checker walk'unu 2 MiB thread'de doğruladığını söylüyor ama lowering
   walk'unun çöktüğü derinlik için bir test (veya xfail kaydı) yok.
5. **Regalloc recursion derinliği:** uzun çağrı zinciri (örn. 10 bin fn)
   testi yok; components'ın rekürsiyonu ölçülmemiş.

---

### [NOT] Bilerek bırakılanlar — bulgu değil, kayıt

- `Error`'un `Display`'i kodu basmıyor (lib.rs:358) ve `Error.code == ""`
  "uncatalogued" demek (lib.rs:350-353): eski düz hataların çoğu codesiz.
  error.rs:48-49 bunu açıkça söylüyor ("one by one"). Borç biliniyor; yine de
  `uw explain` / golden'lar code bekleyen tüketiciler için bu, sessiz
  eksiklik değil, izlenen borçtur.
- `Types::push`'ta `ExprId(self.tys.len() as u32)` (check.rs:176): 4 milyar
  ifadede wrap eder — pratik dışı. NOT.
- `SlotLock` PartialEq `legacy`'yi bilerek yok sayıyor (slots.rs:159-172,
  dokümante). Testler yeşil; NOT.
- `turns as u8` cast'i (flow_plan.rs:116) `turns` bool olduğu ve kodlama
  dokümanı 0/1 dediği için güvenli.

---

## Temiz çıkan alanlar

Dürüst muhasebe — inceleyip sorun bulamadıklarım:

- **Parser kurtarma döngülerinin ilerleme garantisi.** `block_body`
  (parse.rs:2469-2489) + `recover` (parse.rs:456-484) + `file` döngüsündeki
  açık `bump` koruması (parse.rs:566-573): her Err yolu ya token tüketiyor,
  ya loop başındaki RBrace/EOF/Newline kontrollerine düşüyor. Sonsuz döngü
  yolu bulamadım. `bump()` EOF'ta ilerlemeyi reddediyor (parse.rs:259-265)
  ama döngüler bunu hesaba katıyor.
- **Parser derinlik bütçeleri** (düşürme/bindings): paylaşılan `MAX_DEPTH=48`,
  `ascend`'de saturating_sub, `MAX_SPINE`/`MAX_EXPR_DEPTH` sayacı ve
  `refuse_too_deep`'un wrap *öncesi* reddi tutarlı. (Sorun, savurganlığın
  kendisinde değil; [KRİTİK-1] — limit lowering'in taşıyabileceğinin üstünde.)
- **Lexer'ın geri kalanı:** saturating çarpma (testli), renk doğrulaması
  (lex.rs:364-378), kaçışlı/iç-içe string işleme (lex.rs:381-438), `take_word`'daki
  `#n` eki kuralı. Bilinen tek sessizliği [KÜÇÜK-lex] altında topladım.
- **Checker'ın bilinmeyen politikası:** Unknown tip mismatch üretmiyor ama
  her unknown kullanımı W3 "assumed number" olarak yazılıyor
  (check.rs:722-735) — sessiz kabul yok, en azından izi var.
- **Lock parser'larının genel katılığı** (overflow hariç): slots'da aynı-kind
  duplicate slot reddi (slots.rs:303-305), scale/base çelişkisi reddi,
  flows_lock'da fid/gen/copies aralıkları + bilinmeyen key reddi
  (flows_lock.rs:153-187,199-219), native_lock'da sha1 zorunluluğu.
  Reader'lar yazıcıdan sıkı — olması gereken yönde.
- **flows_lock `grow` / fid_for semantiği:** retired fid'in yeniden
  kullanılmaması, sıralı tahsis (flows_lock.rs:333-348) — okuduğum kadarıyla
  tutarlı ve testlerle pinli.
- **regalloc'un sayım çekirdeği:** `sweep_max` (regalloc.rs:443-455),
  interval kurulumu ve detect-reuse demotion'ı; Kosaraju'nun *mantığı*
  (recursion hariç); Kahn topo + longest-path entry hesabı (regalloc.rs:925-985).
  Algoritma doğru görünüyor; sorun temsil/recursion/perf katmanında.
- **`flows_lock`/`slots`/`native_lock` metin turları:** sıralı, byte-stable
  fixed point olma iddiası testlerle pinli, yazıcılar `toml::Value::from`
  üzerinden alıntılıyor (kaçış hatası yok).
- **error.rs kataloğu:** tek kaynak `uw_diag` re-export'u, severity koddan
  türetiliyor (check.rs:76-78,86-93) — kind/severity ayrışması yapısal olarak
  imkânsız. [KÜÇÜK-doc] maddesindeki tarihli not dışında temiz.
- **Üretim kodunda hijyen:** `println!/eprintln!/dbg!` 0 adet, `TODO/FIXME`
  0 adet, Türkçe hata mesajı 0 adet (grep ile sayıldı). Prod `unwrap/expect`'ler
  parser'ın kendi `expect()` metodu hariç az sayıda ve çoğu guard'lı
  (örn. expr.rs:1053'teki `regs == num_pool_len` guard'ı `% 0`'ı engelliyor;
  flow.rs:804 `frames[0]` planner yapısından geliyor).
- **Mevcut testler yeşil:** `cargo test -p uw_core --lib` → 231 passed,
  0 failed. (Bu yalnızca lib birim testleridir; 53 entegrasyon test dosyasının
  tamamını bu denetimde koşmadım — dürüstlük kaydı.)
