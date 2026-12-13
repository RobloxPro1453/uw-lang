# Fonksiyon değeri tasarımı (B3.6 / B-fnv) — SAL-A07

> Durum: **tasarım (audit kanıtı)**. Taban `6db0324`. Bu belge SAL-A07 çıktısıdır:
> sözdizimi + anlam kararı, entegratörün `parse.rs`/checker/lowering kablolaması için
> kesin bağlama noktaları ve bekleyen oyun deneyine (B-fnv) bağlı **çift-yollu** indirme.
> Kod değişmedi; `parse.rs` SAL-A11 (`Item::Ui`) ile çakışmaması için bilerek el değmedi.

## 1. Kanıt durumu (ölçülen, varsayılan değil)

| Madde | Durum | Kaynak |
|---|---|---|
| Sözdizimi donuk | `type = … \| "fn" "(" [type…] ")" [ "->" type ]` (DIL_V1:157); değer = "betik numarası", indirme = "dolaylı `call_script`" (DIL_V1:175,245); kanonik örnek parametre: `by: fn(troop) -> number` (DIL_V1:239) | `docs/meclis/v2/DIL_V1.md` |
| Yol haritası işi | B3.6 açık `[ ]`; B-fnv çalışırsa dolaylı `call_script` (N13), çalışmazsa yalnız `const`/`inline` derleme-zamanı açılım; test adı `golden fn_value_*` | `docs/ROADMAP.md:459` |
| Oyun deneyi (B-fnv) | **Henüz koşulmadı**: CHECKUP maddesi hazır (Q tuşu, 5 satır, PASS/FAIL ayrımı net), "Sonuç:" boş; `docs/KNOWLEDGE.md`'de B-fnv/`[DENEY]` kaydı **yok** | `docs/CHECKUP.md:167-180` |
| Probun derleme biçimi | Ham prob indirilir ve hedefli testle kilitli: `assign :target_id, 610` + `(call_script, :target_id, 21)`; doğrudan kontrol çağrısı + dönüş `42` denetimi testte | `examples/probes/fn_value/features/probe.uw`, `crates/uw_core/tests/probe_lower.rs` |
| Kitin kendi sözü | `lower/mod.rs:1924-1926`: kit `call_script` betiğini metin okur; "The engine takes the script's number from a local just as well." — kit-kodu çıkarımı, oyun kanıtı **değil** | `crates/uw_core/src/lower/mod.rs` |
| Emit kapısı | `call_script` işlenen `Int`/`Reg` ise `:temp`'e `assign` eder (mod.rs:1945-1949); `Arg::Local` olduğu gibi geçer → dolaylı çağrının emit tarafı bugün hazır | aynı |

**Sonuç:** Tasarım tek yola bağlanamaz. Aşağıdaki yüzey (sözdizimi + checker kuralları)
iki indirme yolunda da aynıdır; yalnız lowering ve izin matrisi B-fnv sonucuna göre seçilir.
B-fnv sonucu gelmeden hiçbir golden `expected.ops` bless'lenmez (aksi, kanıt olmayanı
kanıt gibi yazar).

## 2. Karar: yüzey ve izin matrisi

### 2.1 Sözdizimi (DIL_V1'den aynen, yeni kelime yok)

Anayasaya uygun: `fn` zaten dil kelimesi; tür konumundaki kullanımı yeni sözcük getirmez.

```uw
fn damage(a: agent, mult: number = 1) -> number { … }

// (a) parametre biçimi — kanonik (DIL_V1:239)
fn best(l: list of troop, by: fn(troop) -> number) -> troop {
    let top = by(l[0])          // değer üzerinden çağrı: konumsal, tüm argümanlar
}

// (b) çıkarım — yerel, tür RHS'deki adlı fn'in imzasından gelir
let key = damage                // key: fn(agent, number) -> number
let hp = key(some_agent, 2)     // (c) aşağıya bakınız

// (c) const takma adı — derleme zamanı değer (DIL_V1 §4.6), iki yolda da çalışır
const heal = damage
```

Notlar:
- **Açıklamalı `let` yok (v1):** `let g: fn(number) -> number = double` bugün açıkça
  reddediliyor (`parse.rs:2425-2437`: `let` sonrası tür yalnız `list`, öteki çıkarılır).
  Bu korumayı fn türüne gevşetmek `Stmt::Let`'e alan ister; v1'de çıkarım yüzeyi yeterli,
  gevşetme entegratörün isteğe bağlı adımı (K-P3).
- **Adlı argüman / varsayılan, değer çağrısında yok:** fn türü parametre *adı* taşımaz
  (`fn(troop)`, `a` değil). Varsayılan doldurma çağıran tarafın işidir; kimlik çalışma
  zamanında bilinemez (yol A) → değer çağrısı **konumsal ve tam aritili** olmak zorunda.
  Adlı yazım değer çağrısında checker hatası (sessizce yok saymak yasak).
- Dönüş: yazılmamışsa birim; `-> bool` koşul konumunda kullanılabilir (doğrudan fn gibi);
  demet dönüş `reg0..` ardışık (DIL_V1:242) — değer çağrısı da aynı yazmaçları okur.

### 2.2 Değerin kaynakları (v1 izinli)

1. Adlı UW fn yolu: `damage`, `modül.damage` (import edilmişse var olan yol çözümlemesiyle).
2. Yukarıdakine `const` takma adı (`const heal = damage`).
3. Fn-türlü parametre/yerel (çalışma zamanı değeri — yalnız yol A; yol B'de hata, §4).
4. Fn-türlü fn'in **dönüşü**: DIL_V1 grameri `-> fn(…) -> …`'yi kapsar ama bugünkü
   `ret_kind: Option<Ident>` tek ad taşır; v1'de **ertelendi** (K-P4, §6'daki genişletmeyle gelir).

### 2.3 Yasaklılar (v1, checker hatası — sessiz kabul yok)

| Kaynak | Neden |
|---|---|
| `inline fn` değeri | Betiği yok; açılacak gövde kimlik ister. Yol B'de const-`inline` açılımı ayrıca konuşulur (§4), yol A'da hata. |
| `wait` içeren (akış) fn | Akış fn'i senkron çağrılamaz (DIL_V1:246, §11); akış tutamacı `flow` türüdür, fn değeri değil. |
| Kit betiği (`script.x`) | Kit betiğinin `reg0`/parametre sözleşmesi UW fn'inki değildir; ayrı karar (K-D1). |
| Nesne/yöntem değeri (`a.is_alive`'li çağrı yolu, `Camp.reset` yazımı) | Yöntem kuralı ilk parametreyi bağlar; değer biçimi ayrıca tasarlanır (K-D2). |
| Anonim fn / lambda ifadesi | `Expr`'de karşılığı yok; v1'de yok, istenirse ayrı meclis maddesi (K-D3). **2026-12-13'te K-D3 uygulandı** (§9): yeni `Expr` varyantı yerine parser senteziyle geldi. |
| Kalıcı saklama: `var` alanı, `class` alanı, `list[N] of fn(…)` | Betik numarası derleme artefaktıdır; fn eklenince kayar. Kayıt şeması kilidi (slots.lock analoğu) kurulmadan kalıcı fn değeri = sessiz kayıt kırımı. Yerel/parametre/const ile sınırlı. |
| 15'ten çok parametreli fn türü | `call_script` sınırı (mevcut `error_args_15` davranışı); tür yazılan yerde hata. |

Tür uyumu: parametre türleri ve dönüş **birebir eşit** (tür yoksa `number` sayılan bugünkü
normalleştirmeyle). Ölçek (`Raw`/`Milli`) checker'ın imza ölçeklerinden gelir; değerin
kimliği ölçeği değiştirmez.

## 3. Yol A — dolaylı `call_script` (B-fnv PASS ise)

İndirme adımları (entegratör):
1. **Betik-indeks tablosu (en kritik parça).** Değer ataması `assign :yerel, <indeks>`
   üretir; indeks derleme anında bilinmeli. Tek kaynak şart: indeks tablosu, kit
   derleyicisinin `scripts.txt`'ye yazdığı sıranın **aynısı** olmalı (Native sayısı
   atlas'tan + UW betikleri mint sırasında). Prob 610'u kendi `scripts.txt`'sinden okuyup
   yeniden derlemede sabit bulmuş (`probe.uw:19-24`) — sıra kararlı ama Rust tarafında
   sahipli değil. K-A1: sıraların aynı fonksiyon/registry'den geldiği kanıtlanmadan
   tablo yazılmaz; uyuşmuyorsa K-A2 (kit derleyicisinin `assign` işleneninde ad→indeks
   yeniden yazımı kapsamı) araştırılır. Sabit `610` benzeri sayı derleyiciye **giremez**.
2. Değer okuma: yerel→yerel `assign` kopyası; `const` takma adı aynı yolu izler.
3. Çağrı: argüman hazırlığı doğrudan çağrıyla **aynı** (metin `s`-yazmaç penceresi,
   `pos`, liste-tutucu kimliği, ölçek düzeltmeleri), yalnız işlenen-0 `script_<ad>`
   yerine `Arg::Local(:<tutucu>)` olur. Emit bunu bugün geçirir (mod.rs:1945).
   Dönüş yazmaçları (`reg0…`) doğrudan çağrıyla aynı okunur.
4. Etki saflığı: `call_script` işleneni `Local` ise UIR/regalloc/purity hedef kimliğini
   bilmez (mod.rs:1932-1943 yalnız ad taşır). Karar: değer çağrısı **etkili** sayılır;
   saflık isteyen konumlarda (örn. toplama `where`) checker/lowering hata verir, sessiz
   geçmez (K-A3).

## 4. Yol B — yalnız `const` açılımı (B-fnv FAIL ise)

- İzinli: adlı fn değeri ve `const` takma adı.
- Adlı fn çağrısı: doğrudan `call_script` (kimlik bilinen) — sözdizimi değişmez.
- `const` üzerinden çağrı: kimlik derleme zamanında çözülür, doğrudan çağrıya iner.
- Fn-türlü parametre/yerel (çalışma zamanı kimliği): **derleme hatası**, mesaj B-fnv
  sonucunu ve `const` çözümünü gösterir. Çalışma-zamanı seçimi için `try_begin` zinciri
  **yapılmaz**: yanlış-ama-geçerli indekse çağrı `try_begin` ile yakalanamaz; zincir
  ancak indeks karşılaştırmasıyla olur ve o da yol A indeks tablosunu gerektirir —
  yani FAIL durumunda kazanç yok (ROADMAP'taki "try_begin zinciri" notu bu yüzden
  burada bilinçli olarak daraltıldı; gerekçesi §7 K-B2).
- `inline fn` değeri bu yolda const ise çağrı yerine gövde açılır (mevcut inline yolu).
- DIL_V1 §4.1 satırı + §7 "dolaylı çağrı" cümlesi meclis kararıyla "yalnız const"
  diye düzeltilir (E6 DENETİM'in şimdiden istediği satır); bu belge o düzeltmeyi yapmaz.

## 5. Entegratör bağlama noktaları (SAL-A11'den ayrık bölgeler)

Sıra: önce yüzey (5.1-5.3), sonra yol (5.4). `parse.rs`'te `Item::Ui` bölgesine dokunulmaz.

### 5.1 AST (`crates/uw_core/src/ast.rs`)
- `TypeExpr` (ast.rs:278) bugün `name/size/of/max` taşır. Öneri **iskelet yolu (S)**:
  mevcut `list:<öğe>` kodlamasının (parse.rs:1944) emsaliyle fn türü de normalize
  metin olarak: `param_kinds` içindeki `Ident.text = "fn(number)->number"`. Sıfır
  AST kırılması; checker tek yardımcıda geri çözer. **Kalıcı yol (P)**: `TypeExpr`'e
  `func: Option<Box<FnTypeSig>>` + `param_kinds: Vec<Option<TypeExpr>>` genişlemesi
  (Fn/Event/On kayıtları dahil geniş yayılım). Karar: iskelet S ile iner, indirme
  adımında P'ye geçiş ayrıca puanlanır; S'in metin biçimi P'de alanlara açılır
  (ikisi de aynı yazımlardır, göç yalnız iç temsildedir).
- `Expr::Path` / `Call{callee: Path}` değişmez: `damage`, `by(x)` bugün de ayrışır.
  Yeni `Expr` varyantı **yok** (lambda ertelendi).

### 5.2 Parser (`crates/uw_core/src/parse.rs`)
- `fn_signature` (parse.rs:1914, tür kolu :1935-1947): `fn` görüldüğünde `(`…`)`
  içinde tür listesi (her öğe tek `type_name`; `list of T` kolu :1940'teki gibi),
  sonra isteğe bağlı `->` + tür ya da `(tür,…)`. Sonuç S kodlamasıyla `param_kinds`'e.
  Bu, parametre konumunun tek bağlama noktasıdır (DIL_V1:239 örneği buradan beslenir).
- `written_type` (parse.rs:1797): `var`/liste dışı türler için aynı fn-türü kolu —
  yalnız gelecekteki `let`-açıklama gevşetmesi (K-P3) ve `const` türü istenirse buradan.
- `let` koruması (parse.rs:2430): v1'de **değişmez** (çıkarım yüzeyi §2.1b yeterli).

### 5.3 Checker (`crates/uw_core/src/ty.rs`, `check.rs`)
- `Ty`'ye `Fn { params: Vec<Ty>, ret: Box<Ty>, ret_tuple: Vec<Ty> }` varyantı
  (`#[non_exhaustive]` enum ty.rs:90 hazır) + `Ty::name()` biçimi `fn(…) -> …`.
- Adlı fn yolu `Expr::Path` ise imzası `Ty::Fn` olur (yalnız değeri beklenen konumlarda);
  doğrudan çağrı yolu değişmez.
- Değer çağrısı (callee tek parçalı yerel + `Ty::Fn`): aritilik/tür/ölçek imzadan;
  adlı argüman → hata (§2.1). `-> bool` imzası koşul konumuna açık (cond yolu).
- Yasaklar §2.3: her biri konum span'li hata (katalogda sıradaki serbest kod entegratörün;
  bu belge kod numarası uydurmaz).
- Kalıcı konum denetimi: fn türü `VarDecl.ty`, `ClassField.ty`, `list[…]` öğesi olarak
  görünürse hata (yol ayrımı beklemeden kesin — iki yolda da yok).

### 5.4 Lowering (yol seçimi sonrası)
- Çağrı çözümleme üç yerde: `lower/expr.rs:949`, `lower/stmt.rs:597` (değer dönüşlü/dönüşsüz),
  `lower/cond.rs:101,165` (`-> bool` koşul fn'i), `lower/tuple.rs:297` (demet dönüş).
  Dördü de bugün `user_fn(parts)` ad çözümlemesine gider; entegratör yerel-fn-türü kolunu
  buraya ekler (tek yardımcı: argüman hazırlığı + işlenen-0 seçimi).
- Yol A: §3 adımdaki indeks tablosu `lower/items.rs` betik mint sırasından beslenir.
- Yol B: kimlik çözümü checker'da biter; lowering doğrudan çağrıya iner, yeni yol yok.

## 6. K-maddeleri (sahibi/meclis/entegratör kararı bekleyenler)

- **K-0 (ön koşul):** B-fnv oyun deneyi (CHECKUP:167) koşulup `[DENEY]` yazılmadan
  yol seçilmez; bu tasarımın audit kredisi yalnız belgedir.
- **K-A1:** Rust mint sırası ≡ kit `scripts.txt` sırası kanıtı (indeks tablosunun temeli).
- **K-A2:** Sıralar ayrılırsa kit derleyicisinde `assign` ad→indeks yeniden yazımı olur mu?
- **K-A3:** Değer çağrısının saflık/etki varsayımı (etkili say + saflık konumunda hata).
- **K-B1:** FAIL ise DIL_V1 §4.1/§7 "yalnız const" düzeltmesi (meclis).
- **K-B2:** ROADMAP "try_begin zinciri" notunun bu belgede daraltılmasının onayı (§4 gerekçe).
- **K-D1:** Kit betiği değeri. **K-D2:** Yöntem değeri. **K-D3:** Lambda/anonim fn.
- **K-P3:** `let`'e fn-türü açıklaması (Stmt::Let genişlemesi). **K-P4:** Fn-dönüşlü fn
  (`ret_kind` genişlemesi) — ikisi de yol P (kalıcı temsil) ile birlikte gelir.

## 7. Bekleyen golden girdisi

`examples/probes/fn_value_syntax/` (bu şeridin kendi dizini) tasarlanmış yüzeyin
çalışan örneğini taşır: parametre, çıkarım, const takma adı, `-> bool` koşul değeri.
Entegratör parser iskeletini indirdiğinde bu dizin `tests/golden/fn_value_*` kasalarına
(bkz. ROADMAP:460) çevrilir; `expected.ops` yalnız o zaman ve yalnız dikkatli bless
ile üretilir. Bugün dizin **bilerek derlenemez** — hedefli test
(`crates/uw_core/tests/fn_value_design.rs`) bunu temiz ret olarak kilitler ki sessiz
yarım-parçalanma (panic/yanlış kabul) fark edilmeden geçmesin.

## 8. Denetim (2026-12-12, Tur26 — kod yok, meclis öncesi yoklama)

Bu bölüm yukarıdaki tasarımın bugünkü kodda hâlâ geçerli olup olmadığını ölçer;
hiçbir satır kodu değiştirmez.

**Hâlâ doğru olanlar (ölçüldü):**

- Emit iddiası (§1) bugün de geçerli: `lower/mod.rs:2007-2011` yalnız `Int`/`Reg`
  işlenen için tutucu `assign` üretir; `Arg::Local` olduğu gibi geçer. Kitin
  `call_script` işlenenini metin okuduğu uyarısı `mod.rs:1986-1988`'de duruyor.
- `Ty` hâlâ `#[non_exhaustive]` (`ty.rs:99-100`): `Fn` varyantı dış kırılma yapmadan eklenebilir.
- §5.2 bağlama noktaları yerli yerinde: `fn_signature` `parse.rs:1931`, `written_type`
  `parse.rs:1814` (numaralar kaymış, yapı aynı).
- Pin testleri bugün yeşil: `fn_value_design` (temiz ret) ve `probe_lower`
  (değişken işlenenli çağrı) 2026-12-12'de koşuldu, ikisi de geçti.
- B-fnv hâlâ sahibinin oyunu: CHECKUP "Sonuç:" boş. Probun kendisi temp kopyada
  kit derlemesinden yeşil geçti (32 dosya, çıkış 0) — paket çalışır durumda.

**Sapma / yeni bulgu:**

- §5.4 "dört çağrı noktası" listesi artık eksik: `user_fn` çözümlemesi bugün sekizden
  çok dosyada çağrılıyor (`expr`, `stmt`, `cond`, `tuple` + `pos`, `flow`, `class`,
  `kinds`, `purity`, `events`). Değer-çağrısı kolu bu noktalara tek tek eklenirse
  yayılım büyür; dilimden önce çağrı çözümlemesini tek yardımcıda toplamak ayrı bir
  iş olarak puanlanmalı (meclis kararı: bu merkezileştirme dilim 0'a girer mi?).
- K-A1 (indeks tablosu = kit `scripts.txt` sırası) bugün de açık: betik mint sırasının
  tek sahibi yok; prob sırayı kendi `scripts.txt`'sinden okuyor (§3 adım 1 aynen geçerli).

**Önerilen dar ilk dilim (meclis onayı + K-0 şartıyla; bu bölüm onay değildir):**

0. **B-fnv sonucundan bağımsız:** (a) `const` takma adı indirmesi (§4'ün iki yolda da
   doğru kısmı — kimlik derleme zamanında çözülür, doğrudan `call_script`); (b) yüzey
   iskeleti: parametre konumunda fn-türü ayrışır + `Ty::Fn` checker (§5.1–5.3, S yolu).
   Çalışma-zamanı değer çağrısı bu dilimde temiz hatayla reddedilir; hangi yolun
   açılacağını B-fnv + K-A1 seçer.
1. **Yalnız B-fnv PASS ve K-A1 kanıtı varsa:** indeks tablosu + dolaylı çağrı (§3).
   FAIL ise dilim 0 kalıcı olur ve K-B1 (DIL_V1 "yalnız const" düzeltmesi) meclisçe yazılır.

**Karar bekleyenler (özet):** K-0 B-fnv oyun sonucu (sahibi), K-A1/K-A2 indeks sırası
kanıtı, çağrı-çözümleme merkezileştirmesinin dilim 0'a girip girmeyeceği.

**Uygulandı (2026-12-12, dalga 36 — dilim 0):** §8'deki dar dilim 0'un iki ayağı da kodda:
(a) `const` takma adı indirmesi — `user_fn`/`ordered_args` const zincirini çözer, takma çağrı
doğrudan hedefe iner (golden `fn_value_const_alias`); (b) yüzey iskeleti — parametre konumunda
`fn(T, …) -> U` ayrışır ve `fn(…)->…` kind metni olarak taşınır, `Ty::Fn` varyantı + `fn_kind_ty`
çözücüsü eklendi, fn-türlü parametreler declare'da kabul edilir; çalışma-zamanı değer çağrısı
temiz hatayla reddedilir (golden `error_fn_value_runtime_call`, mesaj B3.6'yı anar). Çağrı
çözümleme merkezileştirmesi ayrıca yapılmadı: `user_fn` zaten tek merkezdi, takma-ad çözümü
oraya girdi. Kalan: dilim 1 yalnız B-fnv PASS + K-A1 ile (indeks tablosu + dolaylı çağrı);
checker tarafında fn-türü ortamı hâlâ scopeless (Ty::Fn şekli hazır, kullanımı dilim 1'de).

## 9. K-D3 anonim fn (2026-12-13, uygulandı)

Dilim 1 de indi (B-fnv oyunda PASS + indeks tablosu köprüde). Kalan tek fn yüzeyi
anonim fn idi. Karar: **yeni `Expr` varyantı yok** — parser, `fn` sözcüğü + `(` ile başlayan
bir değeri sentezlenmiş adlı fn'e çevirir (`__anon<N>`, dosya başına ayrıştırma sırasıyla
numaralanır, dosyanın `Item::Fn`'lerinin sonuna eklenir). Değer, adlı fn ile birebir aynı
yoldan gider: script indeksi taşır, let-bağlı/argüman değerleri dolaylı çağrıyla çağrılır,
hemen çağrı (`fn(x){…}(5)`) doğrudan çağrıya iner.

Anlam sınırları (bilerek dar):

- Gövde düz bir fn gövdesidir: parametreleri, top-level `var`'ları (globals) ve kayıtları
  görür. **Çevre yerellerini yakalayamaz** — Warband betiklerinin ortamı (environment)
  yoktur; yakalama denemesi bilinmeyen ad hatasıyla reddedilir. Yakalama isteyen fn,
  değeri parametreyle taşır.
- Parametre varsayılanı yazılamaz (değer çağrısı her zaman tam aritilidir; §2.1).
- `wait` içeren gövde değer olamaz (§2.3 yasağı aynen; akış tutamacı `flow` türüdür).
- Kalıcı saklama yasağı aynen geçerli (§2.3): değer yalnız yerel/parametre/const'ta yaşar.

Kanıt: `fn_value_design` testleri (üç kullanım yolu, yakalama reddi, globals görünürlüğü,
varsayılan reddi, wait yasağı) + golden `fn_value_anon` + gerçek modda kit tam derleme
(köprünün anon betiğe yazdığı indeks overlay'de doğrulandı). Oyun kanıtı: B-fnv'nin PASS'i
aynı dolaylı çağrı yolunu kapsar; anon biçimine özel oyun deneyi CHECKUP kuyruğunda değil,
aynı yol olduğu için ayrıca istenmedi — istenirse prob `deneme_mod`'daki `anon.uw`.
