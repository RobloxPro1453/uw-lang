# Evre 5 · Grup 2 — B0 (derleyici iskeleti), B (değerler), C (modüller ve sistemler)

> Zemin: CATISMA U1–U9, U12–U15; `E4/M4-tur.md` (K1–K16, §4 `slots.lock` biçim 2, §7 adımları: **1-3 A0'da (G1), 4,7,8,10,11 B'de, 5 B0'da, 6,9 C'de**); `E2/2-derleyici.md` §2.1-2.3, 2.14;
> `E2/1-dil-mimari.md` §2.2-2.5, 2.10; `E3/1-sorgu.md` (sentezler); `E2/8-sinav.md` §3-4. Kod yolları bu oturumda `grep` ile görüldü; `lower/mod.rs` satır numaraları kayıyor
> (bugün 3963 satır, `expr_kind` :2779, `to_engine` :2992, `player_aspect` :972) — her adım önce `grep` ile yenilenir. **Kit klasörüne yazılmaz.**
> **Kimlik eşlemesi:** eski B1 (metin) → **B2**, eski B2 (fonksiyon) → **B3**, eski B3 (çok çıktı + tür ipucu) → **B1 + B2.7**; B4 = sınavlar (değişmedi).
> Eski C1 (tasarım) kararlaşıldı (U1); eski C4 → **C1**, C1 → **C2**, C2+C3 → **C3+C4**, yeni **C5** (U5/U6/U7), **C6** (`ui.bar` std'ye), C7 sınavlar (değişmedi), C8 derlem kanıtı.
> **Bulgu:** E2/8 §4 örnekleri `pub`, `yesno`, `capacity` yazıyor; M4 (`_` öneki, `bool`, `max N`) bunları geçersiz kıldı — sınav kodları B4/C7'de M4 yazımıyla yeniden yazılır, eskisi geçerli sayılmaz.

---

## B0 — Derleyici iskeleti: bölme, tek tür denetimi, UIR, `uw_sim`, EBNF

**Amaç:** `lower/mod.rs` (3963 satır) tek parçalı; tür bilgisi `expr_kind`/`getter_kind`/`call_kind`/`Scaled`/`to_engine` içinde dağınık ve bilinmeyen tür sessizce sayıya düşer;
yazmaç havuzu sessizce üst üste biner; oyunsuz doğrulama yok. B0: davranış değişmeden bölünmüş, tek `type_of` ile denetlenen, yazmacı tahsisten gelen, `uw_sim` ile sınanan bir hat.
**Neden şimdi / sıra gerekçesi:** B (ölçek, metin, demet, `class`) ve C (`when` denetimi: yan etkisiz; `class` türü) bu hattın üstüne yazılır; üstüne yazılacak kod bölünmemiş `mod.rs`'e eklenirse
bölme sonra imkânsızlaşır (başkan sırası: A0 → A → **B0** → …). `uw_sim` yoksa sınavların "S" kolu (E2/8 §2) hiç koşmaz.
**Giriş koşulu:** A0 bitti (özellikle A0.6 `kit-meta/registers.toml`, A0.3 `uwstore`, A0.11 `kit-meta/core/words.toml`); A'nın ilk adımı `uw build --debug`/`uw log` (hata ayıklama günlüğü) hazır.
**Tasarım kararları:** `E2/2-derleyici.md` §2.1 boru hattı · M4 K1 (`Ty::Num(Scale)`, `Scale = Raw | Milli`) · M4 §7.5 (`ty.rs`+`check.rs`) · U8 (yazmaç: statik pencere, taşarsa hata, özyinelemeli fn'de metin/konum yereli hata E5)
· U14 (çekirdek altın test + `uw_sim` + kit derlemesi + belirlenimcilik) · U12/U15 (kapalı liste, sessizlik yasağı: "bilinmeyen tür = hata ya da raporda 'assumed number'"). **Kademe kararı:** UIR önce yalnız
metin/konum değer üretimini kapsar (sayı yerelleri bugünkü `:_tN` kalır); deyim akışı B3.1'de UIR'e geçer. Büyük patlama yok: her adım altın ağdan geçer.

**Adımlar**
- [ ] **B0.1 Çekirdek altın test iskelesi.** `crates/uw_core/tests/golden.rs` (yeni) + `crates/uw_core/tests/golden/<vaka>/{input.uw, expected.ops, expected.lock}`; `UW_BLESS=1` ile yazılır; `Lowered` metin dökümü
      (`ops` + üretilen `.lock` üçlüsü). İlk ~40 vaka: `tests/*.rs` içindeki gömülü `.uw` dizgelerinden ve `examples/alex/features/*.uw` her dosyadan biri. Test: `cargo test -p uw_core --test golden`; "iki derleme bayt aynı" (U14) her vakada.
- [ ] **B0.2 Kit özdeşliği ağı.** `crates/uw_cli/tests/kit_identity.rs`: `alex`, `praven_start`, `steve`, `sahibindenemesi`, `menu_demo` kit derlemesinin (`module_*.py` + üç `.lock`) özeti `UW_BLESS` ile kayda alınır; bölme/yeniden yazma bunu kırarsa kırmızı.
- [ ] **B0.3 `lower/mod.rs` bölünmesi (davranış değişmez).** Mevcut `lower/{kit,time,ui}.rs` yanına `expr.rs`, `cond.rs`, `stmt.rs`, `items.rs`, `records.rs`, `menus.rs`, `talk.rs`; sınırlar mevcut gruplar (öğeler ~1447-2092,
      deyim ~2395-2680, ifade ~2990-3420, koşul ~3418-3625; ilk iş `grep` ile yenilenir). Tek `impl Lowerer` çoklu dosyada; yalnız `mod`/`use` satırı + taşıma, mantık dokunulmaz. Taşıma başına B0.1+B0.2 yeşil. Hedef: `mod.rs` ≤ 1200 satır.
- [ ] **B0.4 `ty.rs` + `check.rs`.** `crates/uw_core/src/ty.rs`: `Ty { Num(Scale), Bool, Text, Obj(Kind), Class(Id), Pos, List(Box<Ty>, cap), Tuple(Vec<Ty>), Unit }`; `ast.rs`'e `ExprId`, `check.rs` yan tablo `Types: ExprId → Ty`.
      `expr_kind`/`getter_kind`/`call_kind` (M:2716-2860) tek `type_of`; `Scaled` (M:281) kalkar; `to_engine` (M:2992) tür tablosundan dönüşümü koyar (Milli→Raw sıfıra doğru kesme). **Bilinmeyen tür sayıya düşmez:**
      `kit-meta/easy/types.toml` (B1.1) gelene dek bugünkü sezgi korunur ama her kullanımı derleme raporuna "assumed number" satırı yazar (U15). Test: golden `x1000_*` seti (E1/02 c: `assign_field` ≡ `assign_var` aynı ölçek), `error_*` vakaları.
- [ ] **B0.5 Hata modeli.** `uw_core::Error` (`lib.rs:205`) → `uw_diag` tipi (dosya:satır:sütun + aralık + yardım); tür hataları yalnız `check.rs`'ten. Test: golden `error_*` çıktıları M4 §3 metinlerinin biçimini taşır (`E1…E8`, `W1`, `W2`'nin iskeleti; metinler B1-B3'te dolar).
- [ ] **B0.6 `uir.rs` + `regalloc.rs`.** UIR: sanal metin/konum yazmacı (`VReg`), yapılı `Block/If/Loop`; `regalloc.rs`: çağrı grafiği (bugünkü M:254 yürüyüşü) üzerinden fn başına statik pencere; havuz sınırları `kit-meta/registers.toml`'dan (A0.6),
      `s60..s67` / `pos56..63` / `reg52..59` sabitleri (M:455, 3005, 3075, 3849) silinir; havuz taşarsa **hata** (bugün sessiz tur atma); özyinelemeli fn'de metin/konum yereli = E5 hatası; `{expr}` 8 sınırı ara `s` yazmacıyla kalkar.
      Test: golden `regalloc_window`, `error_recursive_text`, `error_pool_full`; kit derlemesi alex (bayt-aynı ya da yalnız yazmaç numarası farkı, fark rapora).
- [ ] **B0.7 `uw_sim` ilk sürüm.** Yeni crate `crates/uw_sim` (bağımlılık yok): `ops.json` adlarıyla ~40 işlem — `assign`, `store_add/sub/mul/div/mod`, `val_*`, `try_begin/else_try/end_try`, `try_for_range`, `try_for_agents` (sahte ajan listesi),
      `call_script` + `store_script_param` + `reg0..`, `troop/party/agent_set_slot` + `_get_slot`, `str_store_string(_reg)`, `str_store_troop_name`, `store_*` toplama, `position_set/get_x/y/z`, `set_fixed_point_multiplier`, eşitlik/küçüklük koşulları;
      bilinmeyen işlem = "unsupported op X" (sessiz geçmez). Anlamlar kit belgesinden elle yazılır; `uw_sim`'in kendisi `crates/uw_sim/tests/ops.rs`'te işlem başına birim testle sınanır.
      `crates/uw_core/tests/sim_*.rs`: `.uw` → `Lowered` → `uw_sim` → beklenen durum (ör. `hp * 0.5` = x1000 kaybı yok; iki metin aynı yazmaçta ezilmez). Özellik testi: rastgele aritmetik ifade (sabit tohumlu `lcg`, `proptest` eklenmez) → Rust hesabı ≡ `uw_sim`.
- [ ] **B0.8 EBNF dondurma.** M4 §2 parçası + `E2/1` §2.2-2.5, 2.10, CATISMA U1-U7 birleştirilip `docs/dil/CORE-v0.md` sonuna "Ek A — Dilbilgisi (EBNF) v1.0" (yeni dosya yok); terminaller `kit-meta/core/words.toml` (A0.11) ile birebir. Test: `crates/uw_core/tests/ebnf_words.rs`
      (EBNF'teki her sabit kelime `words.toml`'da, `parse.rs`'in her `at_word` kelimesi EBNF'te; fark = kırmızı). Sonraki her durak EBNF'e ekleme yalnız bu testle.
- [ ] **B0.9 Gerileme turu.** Her `lower` dosyası baştan okunur (ölü yol, sınava özel dal, kitten gelmeyen kelime); `cargo build --workspace && cargo test --workspace`.

**Oyun sınavı:** yok (altyapı). Gerileme: B0.2 bayt-aynıysa oyun gerekmez; yazmaç numarası değiştiyse A-1 Alex (E2/8 §3) bir kez oynanır: yeni oyun → Praven → Alt ile koş → çubuk dolar/boşalır → kaydet-yükle → çubuk aynı.
**Kayıt uyumu:** `.lock` dosyaları bayt-aynı kalmalı (B0.1 `expected.lock`, B0.2); yazmaç havuzu `.lock` dışı ama kayıt-güvenli (yazmaç kayda gitmez).
**Riskler:** (1) UIR kapsamı şişer → kademe kararı, her adım altın ağ; kapanış: B0.1-B0.2 yeşil kalarak ilerler. (2) `uw_sim` anlamı yanlış yazılır (sahte güven) → ilk 40 işlemin anlamı kit kaynağından satır atıflı; **Deney S0:** 5 işlemlik bir diziyi `uw_sim` ile oyunda (`display_message`) karşılaştır. (3) `Ty` sonradan genişler (Handle: D'de) → enum `#[non_exhaustive]`.
**Bitti ölçüsü:** `cargo test -p uw_core --test golden` ≥ 40 vaka yeşil; `wc -l crates/uw_core/src/lower/mod.rs` ≤ 1200; `grep -rn "Scaled::" crates/uw_core/src` = 0; `cargo test -p uw_sim` yeşil; `uw build` iki kez bayt-aynı.
**Bilerek yapılmayan:** `flow.rs`/`wait` (D), `native_edit.rs` (E), tüm deyimlerin UIR'ye taşınması (B3.1'de başlar), `uw_syntax` emekliliği (E son adım). **İş tahmini:** 4 oturum (B0.1-2: 1; B0.3: 1; B0.4-5: 1; B0.6-8: 1).

---

## B — Değerler tamam: ölçekli sayı, bool, metin, liste, konum, demet, fonksiyon, döngü denetimi

**Amaç:** Bir değerin dilde gidebildiği her yer her tür için çalışır; modcu `×1000`, `reg0`, `s60`, `pos56`, `try_begin` bayrağı yazmaz; birden çok sonuç tek satır; döngüden/gövdeden çıkış doğrudan.
**Neden şimdi / sıra gerekçesi:** Sınavların çoğu metinde, listede, erken `return`'de takıldı (E2/8 B-1…B-4); C'nin `class`'ı `list`/`pos`/metin sütunlarına, `when`'in yan etki denetimi `-> bool` fn'e dayanır. Native'in %35'i atama/aritmetik: F (`uw view`) bunun üstüne kurulur.
**Giriş koşulu:** B0 bitti; A0.3 (`uwstore_<n>`), A0.5 (kilit göçü), A0.6 (registers.toml) bitti. Deney 13 (depo boyu) ve B2.8 deneyleri B2'nin kapanışından önce sonuçlanmalı (A'nın deney turuna konur).
**Tasarım kararları:** M4 K1 (tek `number`, `Raw/Milli`), K2 (`bool`), K3 (metin üç katman), K4 (`pos`), K5 (demet), K11 (`none`), K14-K16 (liste parametresi başvuru, `.length`, toplama ifadeleri), K13 (`migrate`, kapılı), §4 biçim 2 · U3 (`while c max N`
yalnız döngü), U4 (`break`/`continue`/erken `return`), U9 (bellek), U12 (kapalı liste) · `E2/1` §2.2 (zincir karşılaştırma hata, `%`/bit), §2.3 (`inline fn`, `-> bool` koşul fn, fn değeri).

**B1 — Sayı, bool ve kit türü verisi**
- [ ] **B1.1 Tür verisi.** `crates/uw_easy` `uw easy` yeni çıktılar: `kit-meta/easy/scales.toml` (`*_fixed_point` adlı 46 parametre → Milli; `duration-in-1/1000-seconds` → zaman birimi; gerisi Raw) ve `kit-meta/easy/types.toml` (getter sonuç türü: doc + ad kuralı + `manual.toml`;
      `koşul işlemi → -> bool`, 104 işlem). Rust'ta liste yok. Test: `crates/uw_easy/tests/scales.rs` (46 işlem Milli; `_id`/`_no` sezgisi `grep` = 0), bayt-aynı yeniden üretim.
- [ ] **B1.2 Ölçek çıkarımı.** `check.rs` (B0.4): Raw = tamsayı literal/Raw getter/sayaç/`.length`/bit işlemi; Milli = kesirli literal, `/`, `*_fixed_point`, karışım; sınır dönüşümü derleyicinin (Milli→Raw kesme; kesirli sabit Raw parametreye = W2 uyarısı; `--debug` kayıp günlüğü);
      `int` kelimesi E3 hatası; kit blok başına `set_fixed_point_multiplier 1000` (Native betiği çarpanı 100'de bırakabilir, E1/02). Test: golden `scale_*` (raw+milli, `agent.speed`, `%` Raw), `uw_sim` `hp * 0.5` senaryosu, E3/W2 metinleri.
- [ ] **B1.3 `bool`, `true`/`false`, `none`.** `ast.rs`/`parse.rs` literal; `-> bool` fn (B3.4) ve koşul işlemleri `bool` döner (motorda 1/0); `bool`'a sayı atama hata; `none` yalnız nesne/`class` türünde (K11, `t.field` `none` üstünde: okuma 0, yazma yok, `--debug` günlük).
      Test: golden `bool_*`, `error_none_number`.
- [ ] **B1.4 Kayıt kilidi biçim 2.** `uw_core/src/slots.rs`: M4 §4 `[schema] [base] [scale] [store] [new_troops]`; biçim 1 oku + tek yönlü yükselt (A0.5 yalnız numaraları göçürdü, burada biçim yazıcı/okuyucu); `[scale]` değişimi = "KAYIT KIRAR" E7. Test: `crates/uw_core/tests/slots_lock.rs` genişler + yeni `lock_v1_to_v2.rs`
      (alex kilidi → beklenen v2, numaralar korunur, göç gövdesi altın), `lock_scale_change_error`.
- [ ] **B1.5 Deney O1 (taşma genişliği)** `store_mul` 3·10⁹ × 1000: *64-bit ise* K1 aynen; *32-bit ise* kalıcı alanlar ve sayaçlar Raw'da zorunlu, Milli değer sınırı ±2.147.483 derleme uyarısı (`check.rs` tek satır).

**B2 — Metin, liste, konum, demet (kalıcı depolar)**
- [ ] **B2.1 Geçici metin.** `let t = "…{x}"`, parametre, dönüş: `regalloc.rs` pencerelerinden `s` yazmacı; blok/`wait` sınırını geçmez; E5 hatası. Test: golden `text_temp_*`, `uw_sim` iki metin aynı anda canlı.
- [ ] **B2.2 Kalıcı tekil metin.** `var title: text`: bugünkü `declare_text` (M:596) `[new_troops] uwtext_<mod>_<ad>` aynen (yeni mekanizma yok); `var troop.nick: text` statik tabloda `max` gerekmez. Test: `crates/uw_core/tests/text.rs` genişler, `lock_text_single`.
- [ ] **B2.3 Kalıcı çoğul metin.** `var log: list[32] of text`, `var party.nick: text max 256`: ardışık gizli asker koşusu `uwtext_<mod>_<ad>_<i>` (segmentli büyüme, eski askerler kaymaz); dinamik tablo (`party`) `max N` zorunlu, `agent` yasak. Test: golden `text_list`, `lock_text_segment`, `error_text_agent`.
- [ ] **B2.4 Listeler her tür.** `list[N] of T` (`T` = number/bool/text/pos/nesne/`class`); `uwstore` sütunu (A0.3), `for s in names`, `.length` = bildirilen kapasite (K15), liste parametresi başvuru (K14: 3 betik parametresi; `fn top(l: list of troop)`), fn-yerel `let l: list[8] of number` statik sütun (özyinelemede hata).
      `lower/mod.rs:815 list_holder` çağrıları sıfırlanır. Test: `crates/uw_core/tests/lists.rs`, `uw_sim` liste değişikliği çağırana görünür.
- [ ] **B2.5 Metin işlemleri kitten.** uzunluk, alt metin, sayıya çevirme, karşılaştırma (`str_*` kit adlarıyla `ops.json`'dan); `str_clear` boş metin kuralı korunur. Test: kit derlemesi + `text.rs`.
- [ ] **B2.6 `pos`.** `lower/pos.rs` (yeni): `let p = agent.position` = pos yazmacı (`pos63` yasak), `pos`→`number` atama E2 hatası, `var home: pos` = 4 Milli sütun (x, y, z, rot_z), yazım `position_get_x/y/z` + `position_get_rotation_around_z`, okuma `init_position` + `position_set_x/y/z` + `position_rotate_z`; her kalıcı `pos` için W1.
      Test: golden `pos_*`, `uw_sim` gidiş-dönüş, **Deney O2** (`position_rotate_z` → `position_get_rotation_around_z` hassasiyeti; 1° üstü kayıpsa W1 "rounded").
- [ ] **B2.7 Demet.** `-> (T1, T2)` = `reg0..regK`, `let (a, b) = f()`, `t.0`, kit çok çıktılı işlemler (~25, `ops.json` birden çok hedefli) demet döner; iç içe/demet listesi hata; kalıcı demet = eleman başına sütun. Test: golden `tuple_*`, `uw_sim`.
- [ ] **B2.8 Deneyler (oyunda).** **B1.8/Deney 6:** 500 gizli asker adı yaz, kaydet-yükle: *kalıyorsa* B2.2-2.3 kesin; *kalmıyorsa* kalıcı metin `[DENEY]` etiketiyle yalnız görev-içi, B-1/B-2 sınavı "ad kayıtta kalır" maddesi düşer. **Deney 13** (`troop_set_slot uwstore_0 5000 7` → kaydet-yükle): geçerse `slots = 4096`, değilse 1024 + çok depo.

**B3 — Fonksiyon, akış, işleç, toplama**
- [ ] **B3.1 Döngü denetimi.** `ast.rs` `Stmt::While`, `Stmt::Break`, `Stmt::Continue`; `while c max N { }` (`max` yoksa varsayılan sınır, Deney 10 sonucu; `--debug` aşım günlüğü); `try_for_range` + bayrak, `break` = bayrak + kalan deyimleri saran `try_begin`; `try_for_agents/parties` sınırsız döngüde yalnız bayrak;
      erken `return` (döngüden dahil) = dönüş bayrağı + sarma. Deyim akışı burada UIR'e (`uir.rs` `Block/Loop`) geçer. Test: golden `loop_*`, `uw_sim` `break` ve erken `return` (boş küme, ilk elemanda çık).
- [ ] **B3.2 Eski madde düzeyi `while` geçişi.** `Item::While`/`Item::WhileIn` (ast.rs:33-35, `lower/mod.rs:1457,1467`) B3'te **uyarı** olur ("moves to `when c { every frame { } }` in C2"); hata + öneri C2.4'te, çünkü `when`/`every frame` yoksa 8 yerdeki `while key.pressed(…)`
      (`examples/alex/features/{calc,cinema,notes,phone,race}.uw`) yazılamaz hâle gelir. Test: golden `while_item_warns`.
- [ ] **B3.3 Fonksiyon tam.** Tür parametreleri (`p: agent`, `n: number`, `s: text`, `q: pos`, `l: list of T`); varsayılan argüman; adlı argüman; tür uyuşmazlığı "did you mean" hatası; 15 betik argümanı sınırı hatası; özyineleme denetimi (metin/konum yereli yasak, sayı serbest).
      Test: `crates/uw_core/tests/logic.rs` genişler, golden `fn_*`, `error_args_15`.
- [ ] **B3.4 `-> bool` koşul fn.** Koşul konumunda `cf_` biçimi (doğrudan koşul zincirine), değer konumunda 1/0; gövde yan etkili ise koşulda kullanımı `check.rs` hatası (C2 `when` denetimi aynı kuralı kullanır). Test: golden `cond_fn_*`.
- [ ] **B3.5 `inline fn`.** Tür denetimli açılım (UIR'de gövde çağrı yerinde; `call_script` yok, 15 sınırı yok, çağıranın koşul zincirine katılır). Test: golden `inline_*`, kit derlemesi.
- [ ] **B3.6 Fonksiyon değeri `fn(T) -> U`.** **Deney B-fnv:** `call_script` işlenenine yazmaçtaki betik numarası motorda çalışır mı. *Çalışırsa* dolaylı `call_script` (N13); *çalışmazsa* değer parametresi `inline`/derleme zamanı açılır (yalnız `const` fn değerleri; çalışma zamanı seçimi
      `try_begin` zinciri ile üretilir). Test: golden `fn_value_*`.
- [ ] **B3.7 İşleçler.** `%`, `&`, `|`, `^`, `<<`, `>>` (Raw işlenen, Raw sonuç; derlemede katlanır); `a < b < c` zincir karşılaştırma `parse.rs:861` civarında **hata** (bugün sessizce `(a<b)<c`); E-metin "write `a < b and b < c`". Test: golden `ops_bit`, `error_chain_cmp`.
- [ ] **B3.8 Toplama ifadeleri.** `lower/agg.rs` (yeni): `count|any|all v in S where c`, `sum|min|max e for v in S [where c]` → geçici sayaç + `for … where`; `any/all` `break`'li; boş küme `min/max` = `none`/0 + günlük. Test: `uw_sim` (boş küme, `any` erken çıkış), golden `agg_*`.
- [ ] **B3.9 `migrate` kapılı + U12 kapalı liste.** `$uw_save_schema` global'i (A0'da `variables.lock`'a girdi), `migrate to N { }` ayrıştırılır ama "waits for the old-save experiment (S1)" hatası verir (S1 sonrası açılır: A'nın deney turu). `kit-meta/core/words.toml`'a M4 kelimeleri (`number bool text pos list of class self max migrate to true false none count any all sum min`);
      `int/record/group/extend(tür)/pub/yesno` eski yazım hatası + öneri (`extend menu` E'nindir, dokunulmaz). Test: `ebnf_words.rs`, golden `error_old_words`.

**B4 — Sınavlar (oyunda; M4 yazımıyla, `_` önekli, `bool`)**
| Sınav | Dosya | Tuş / nerede | Görülecek | Kaydet-yükle |
|---|---|---|---|---|
| **B-1 Kişi kartı** | `examples/b1_kart/{lib/card.uw,main.uw}` | `numpad_6`, bir lordun yanında | ad, unvan, krallık, ilişki tek ekranda (metin `fn` ile) | yükle → unvan aynı (B2.2) |
| **B-2 Günlük** | `examples/b2_gunluk/` | gün geçince; `numpad_7` ekranı | `list[10] of text` en eski düşer, 11. günde 1. satır yok | yükle → 10 satır aynı |
| **B-3 Ad üretici** | `examples/b3_ad/` | `numpad_8`, bir asker alınca | hece listesinden ad, askerin adı olur (metin `return`) | (S) yalnız ad üretimi |
| **B-4 Yarış v2** | `examples/b4_yaris/` | `numpad_4`, A-2 ile aynı | `list[8] of pos`, erken `return`, `break`; kod A-2'den kısa | yükle → en iyi beş aynı |
Her sınav: G (altın) + K (kit derlemesi) + S (`uw_sim` senaryosu; E2/8 §2 kuralı: sahibi oyunu açmadan üçü yeşil). Excel metin hücresi sınavı (eski B4 maddesi) `examples/alex/features/calc.uw`'in metin sürümü olarak B-1 ile birlikte oynanır.
**Kayıt uyumu:** her yeni sütun `slots.lock` biçim 2 `[store]`'a "yalnız büyür" (U13); S1 (derle-değiştir-yükle): B sonunda bir sınavın kaydı alan eklenerek yeniden derlenip yüklenir; `[scale]` kilidi, `[new_troops]` metin koşuları sayılır. `variables.lock`/`quick_strings.lock` yalnız büyür.
**Riskler:** (1) 32-bit taşma → O1. (2) Gizli asker adı kayıtta kalmıyor → B2.8 sonucu; B-1 maddesi düşer. (3) `uwstore` boyu → Deney 13. (4) `call_script` yazmaç numarası → B-fnv. (5) `pos` dönüş kaybı → O2. (6) Eski `while` 8 yer → B3.2/C2.4 sıralaması.
**Bitti ölçüsü:** `cargo test --workspace` yeşil; `cargo test -p uw_core --test golden` vaka sayısı komuttan; `uw coverage` ulaşılabilir işlem ≥ A sonundaki sayı; B-1…B-4 oyunda x/4 (hedef 4/4); `grep -rn "Scaled\|_id\"\|ends_with(\"_no\")" crates/uw_core/src/lower` = 0.
**Bilerek yapılmayan:** `class` (C), `wait`/akış (D), `if`-ifadesi (`let x = if a {1} else {2}`), `assert`, `in` üyelik, adlı kümeler `const a .. b` (E, `K8`), kalıtım, demet listesi, `str` slotu (motor yok). **İş tahmini:** 7 oturum (B1: 1,5; B2: 2,5; B3: 2; B4+deneyler: 1).

---

## C — Modüller ve sistemler: kütüphane gibi dosya, koşullu çalışan sistem, kendi türün, kayıt literal'i

**Amaç:** Modcu kodu kütüphane gibi düzenler; dosya = modül, `import` zinciri = etkinlik; bir sistem yalnız modcunun söylediği yerde ve kim için çalışır; kendi türünü (`class`) tanımlar; kayıt (`new troop.x { … }`) ve görev şablonu UW ifadesiyle yazılır.
**Neden şimdi / sıra gerekçesi:** Sahibinin iki notu (import zinciri, koşullu sistemler) ve gizlilik dersi (A5). Akış (D: `wait` çerçevesi `uwstore`'da, `when` içinde `every`) ve Native ezme (E: `new … before …`, `game_*`) "hangi kod ne zaman etkin" ve "kayıt nasıl yazılır" sorusuna buradan cevap alır;
E, D'den önce, ikisi C'den sonra (başkan sırası).
**Giriş koşulu:** B bitti (özellikle B0.4 `check.rs`, B2.4 liste/`uwstore`, B2.6 `pos` sütunu, B3.3-B3.4 `fn`/`-> bool`, B3.8 toplama); A0.1 `slot_bases.toml`; B1.4 kilit biçim 2.
**Tasarım kararları:** U1 (tek `when`; dinleyici ve blok; yan etkisiz; `MissionTarget::Named`), U2 (etkinlik = import), U3 (`when c { every frame {} }`), U5 (madde düzeyi `for/if` derleme zamanı, `const`, `const fn`, `inline for`), U6 (kayıt literal'i, şema `default`), U7 (görev şablonu kaydı), U9 (`class` = `uwstore` sütunları; `var troop.x` = `[base]`),
M4 K6 (`class … max N`, `fn(self)`, kalıtım yok), K7 (alan `var troop.x`, yöntem = ilk-parametre kuralı; `extend`/`class … of` yok), K9 (`player` yönleri `aspects.toml`), K10 (üst düzey `let` = canlı ad), K12 (`_` görünürlük; `pub` yok), K4 K8 `const` aralık (E'de), U12, U15.

**C1 — Modül, ad alanı, görünürlük, `std/`**
- [ ] **C1.1 Etkinlik = import (U2).** `crates/uw_cli/src/core_build.rs:92 imported_files`: bugünkü "main.uw'de hiç `import` yoksa her dosya derlenir" kaldırılır → import'suz ama `features/` dolu proje **hata** ("N files are not imported; add `import x`", U15) + yeni `uw fix imports` (eksik import satırlarını `main.uw`'ye yazar; yalnız onay ile).
      Zincirde olmayan dosya "not built" raporu kalır. Test: `core_build.rs` birimleri (`imports_chain_*` genişler), golden `error_no_import`; örnekler `examples/*` bir kez `uw fix imports` ile yeniden üretilir (sahibinin `examples/alex/main.uw` dosyasına dokunulmaz; C-2 kopyası `examples/c2_alex/`).
- [ ] **C1.2 Ad alanı.** `import sistemler.stamina` → `stamina.drain()`, `import x as y`; üretilen adlar `uw_<modül-yolu>_<ad>` (bugünkü `uw_<feature>_` öneki genellenir, `core_build.rs:523` `uw_import_*`); ad çakışması ve döngüsel import = hata. `check.rs` ad çözümü.
      Test: `crates/uw_core/tests/imports.rs` (yeni): iki dosya aynı ad, döngü, `as`.
- [ ] **C1.3 Görünürlük `_` (K12) + kütüphane dosyası kuralı.** `_x` dışarıdan erişimi hata; **kural:** `lib/` ve `std/` klasöründeki dosyalar üst düzeyde `on`/`every`/`when`-blok yazamaz (E: "library files do not listen; put the `on` in a `features/` file and call the function"), yalnız `fn`/`const`/`var`/`class`.
      `features/` ve `main.uw` dinleyebilir. Test: golden `error_lib_listens`, `error_private_access`.
- [ ] **C1.4 Kararlı adlar (eski C5).** [İDDİA] testi: bir dosya yeniden adlandırılmadan taşınmaz; aynı modül yolu → aynı betik/tetik adı; modül yolu değişirse `[new_troops]`/`[store]` anahtarları değişeceğinden `uw rename` ister (U13). Test: `crates/uw_cli/tests/golden` `module_move_needs_rename`.
- [ ] **C1.5 `std/` dizin kuralı.** Repo kökünde `std/*.uw` (UW ile yazılmış), `uw` ikilisine `include_str!` ile gömülü (`crates/uw_cli/build.rs` ya da `core_build.rs`); `import std.ui` çözümü gömülüden; proje kendi `std/` klasörü açarsa ad çakışma hatası; std dosyası da C1.3 kütüphane kuralına tabi.
      Derleyici Rust'unda std'ye özel kelime yok. Test: `imports.rs` `std_import`, `std_shadow_error`; `docs/HARITA.md`'ye `std/` satırı (docs_map testi).

**C2 — `when` (koşullu sistem)**
- [ ] **C2.1 Ayrıştırma.** `parse.rs`: `on … when c { }` (bugün var, `parse.rs:443,459`) + blok `when c { on…; every…; when… }` (iç içe `when` = `and`); `system`/`active`/`in mission_template` yok. `ast.rs` `Item::When { cond, items }`. Test: `crates/uw_core/tests/events.rs` genişler, golden `when_block`.
- [ ] **C2.2 İniş + yan etkisizlik.** Koşul her dinleyicinin koşul bloğunun başına (`lower/mod.rs` dinleyici koşulu yolu); `check.rs` koşul bağlamında yalnız okuma + koşul işlemi + yan etkisiz `-> bool` fn (B3.4); aksi hata. Test: golden `error_when_side_effect`, `uw_sim` `when` kapalıyken dinleyici koşmaz.
- [ ] **C2.3 `MissionTarget::Named`.** `when mission.template == mission_template.x` derleme zamanında çözülürse tetik yalnız o şablona (`lib.rs:63-67`; bugün üreticisi yok) — anlam değişmez, maliyet düşer; çözülmezse koşul bloğunda. Test: golden `when_template_named`, kit derlemesi (tetik yalnız hedef şablonda).
- [ ] **C2.4 `every frame` ve eski `while`'ın kalkışı (U3).** `time.rs`: `frame` birim listesine; eski madde düzeyi `while cond {}` (`Item::While`/`WhileIn`/`otherwise`) **hata + öneri** ("write `when cond { every frame { … } }`"; sessiz çeviri yok); `examples/alex/features/{calc,cinema,notes,phone,race}.uw`'daki 8 yer ve `crates/uw_core/tests/*` çevrilir (alex dosyaları kopyada, sahibi dosyasına dokunulmaz).
      Test: golden `error_while_item`, `time.rs` `every frame`.
- [ ] **C2.5 Sessizlik (U15).** Hiç tetiklenmeyecek dinleyici (import edilmemiş dosya, hedefsiz şablon) = uyarı; `when` içinde boş gövde uyarı. Test: golden `warn_dead_listener`.

**C3 — `class`** · **C4 — Var olan tür: alan, yöntem, `player`**
- [ ] **C3.1 Ayrıştırma + tür.** `ast.rs` `Item::Class { name, max, fields, methods }`, `parse.rs`; `check.rs` `Ty::Class(Id)`, `none` = -1; `max N` yoksa E1. EBNF M4 §2. Test: golden `class_parse`, `error_class_no_max`.
- [ ] **C3.2 İniş.** `lower/class.rs` (yeni): her alan `uwstore` sütunu + gizli `_alive` sütunu (U9 a, B2.4/B1.4 `[store]` satırı); kurucu ilk `_alive == 0` indeksi (dolu → `none`, `--debug` günlük), `k.free()`, `for k in Class` = `_alive` taraması, `count k in Camp`; `fn rest(self)` = `script_uw_<mod>_Camp_rest`, `self` Raw indeks; serbest örnek erişimi varsayılan okur + günlük.
      Test: `uw_sim` iki kamp, dolu `max` → `none`, `free` sonrası yeniden kullanım; `lock_class_columns`.
- [ ] **C3.3 Alan türleri.** sayı/bool/metin (B2.3 koşusu)/`pos` (4 sütun)/nesne/liste alanı (tek düzey); büyüme E8 ("reserved" taşması hata); `max N` büyütme `reserved` içinde sessiz. Test: `lock_class_grow`, `error_class_grow`, kit derlemesi.
- [ ] **C4.1 `var troop.x` ve ilk-parametre yöntemi.** Alan: `var troop.loyalty = 50` slotu `[base].troop` sonrası (A0.1 `slot_bases.toml`), `highest_slot` (M:1225) veriden; yöntem: ilk parametresi `troop` olan `fn` = `talker.is_lord()` (`check.rs` UFCS çözümü); kit işlemi ile aynı ad = hata (K7). Test: golden `ufcs_*`, `error_method_clash`, `native_ranges.rs` (A0.4).
- [ ] **C4.2 `player` yönleri veriden.** `kit-meta/core/aspects.toml` (`agent = "mission.player_agent"`, `troop = { hardwired = "troops", pos = 0 }`, `party = { hardwired = "parties", pos = 0 }`); `player_aspect` (M:972) üç sabit satırı veriden okur; iki yönde olan özellik E6 hatası ("which one?");
      `player.agent` açık yön yazılır. Test: golden `player_aspects`, boş taban (hardwired pos 0) ≡ Native taban çıktısı (A0.9 `no_native_names.rs` ile birlikte).
- [ ] **C4.3 Üst düzey `let` = canlı ad (K10).** `let talker = global.g_talk_troop` her okunuşta hesaplanır, yan etkisiz (C2.2 denetçisi), atanamaz; katlanabilirse katlanır. Test: golden `let_live`, `error_let_assign`.

**C5 — Madde düzeyi derleme zamanı, kayıt literal'i, görev şablonu**
- [ ] **C5.1 `const`, `const fn`, `comptime.rs`.** Yeni `crates/uw_core/src/comptime.rs`: `check.rs` sonrası küçük HIR yorumlayıcısı; yalnız sabit ifade, `const fn`, madde düzeyi `for`/`if`; motor işlemi çağıran kod comptime'da hata; `build.debug` ve `uw build --define x`; `inline for`/`inline if` gövde içi (U5). Makro yok. Test: `crates/uw_core/tests/comptime.rs`, golden `comptime_*`, `error_comptime_engine_op`.
- [ ] **C5.2 Şema `default` sütunu.** `uw_atlas` kitin boş/varsayılan değerinden `kit-meta/records/*.toml`'a `default` üretir (27 tablo); elle düzenlenmez. Test: `crates/uw_atlas/tests` `schema_default` (her alanda `default` ya da "zorunlu" damgası), bayt-aynı yeniden üretim.
- [ ] **C5.3 Kayıt literal'i (U6).** `ast.rs` `NewRecord.body: String` → `Vec<(Ident, Expr)>`; `parse.rs` UW ifadesi gövde; `lower/records.rs` alanları şemadan tipler (`raw` alanlar tiplenir), `like` isteğe bağlı başlıkta, kimlik şablonu `troop.guard_{i}` yalnız madde düzeyinde; `crates/uw_cli/src/core_build.rs:282-295` `uw_syntax::parse` + `check_with_schemas` köprüsü silinir.
      Test: 27 tablonun her biri için golden `record_<tablo>`; kit derlemesi; `uw_syntax`'ın `new` kullanımı kalmadı (`grep`).
- [ ] **C5.4 Görev şablonu (U7).** `new mission_template.x { flags…; entries = [ {…} ]; on agent_hit(…) {…} }`: iç içe `{}` = alt kayıt (şemaya `spawn_records` alt şeması), gövdedeki `on/every` yalnız o şablonun tetik listesine (bugünkü scene prop tetiği kalıbı, `lower/mod.rs` M:1989 civarı). Test: golden `mission_template_new`, `uw_sim` tetik listesi, kit derlemesi.

**C6 — `ui.bar`/`ui.text` → `std/ui.uw`**
- [ ] **C6.1 Deney C-ui (oyunda):** iki salt-okunur sunumu aynı anda ekranda tut (`presentation_start` iki kez). *Birlikte duruyorlarsa* her çubuk kendi sunumu (`std.ui.bar(...)` madde düzeyi `const fn` = `new presentation.uw_bar_<ad>` + `when mission.is_active { every frame {…} }` yeniden başlatma); *çakışıyorsa* tek `std.ui.hud { bars = [...] }` bildirimi, modcu çubukları tek yerde listeler.
- [ ] **C6.2 `std/ui.uw`** yazılır: `lower/ui.rs` (352 satır) mantığı (overlay yerleşimi, `mesh_white_plane` 1/50, `MARGIN`) UW sabit/`fn`'ine; "sunum yoksa yeniden başlat" (`script_uw_mission_frame` dağıtıcısı) UW `when … every frame` olur. Test: `crates/uw_core/tests/hud.rs` std üstünden aynı çıktıyı verir; kit derlemesi.
- [ ] **C6.3 Parser'dan kalkış.** `Item::Ui`, `parse.rs:640`, `lower/mod.rs:1472`, `lower/ui.rs` silinir; `ui.*` eski yazım hata + öneri (`import std.ui`); alex `stamina`/`stealth` çubukları kopyada yeni yazıma. Test: golden `error_ui_old`, A-1 çubuk sınavı oyunda yeniden.

**C7 — Sınavlar (oyunda)**
| Sınav | Dosya | Tuş / nerede | Görülecek | Kaydet-yükle |
|---|---|---|---|---|
| **C-1 Görme iki yerde** | `examples/c1_gorme/{lib/sight.uw,features/castle.uw,features/camp.uw,main.uw}` | kale: menüden "gizlice gir"; kamp: `numpad_9` saklambaç | aynı `lib/sight.uw`: muhafız seni görünce uyarı; kampta yoldaş ebe; sokakta sessiz | yükle → mod hâlâ seçili sahnede (K S L) |
| **C-2 Alex import** | `examples/c2_alex/` | A-1 ile aynı | `main.uw` yalnız `import` satırları + `game.start`; stamina+sprint import zinciriyle | (K) yükle → "Alex" adı, çubuk aynı |
| **C-3 `class Camp`** | `examples/c3_camp/` | `numpad_6` bulunduğun yere kamp kur | iki kamp, her biri yer + gece sayısı; üçüncü deneme `max` doluysa mesaj; `free` sonrası yeniden | yükle → iki kamp, geceler aynı |
Her sınavın G/K/S üçü sahibi oyunu açmadan yeşil; `lib/` dosyaları dinlemez, tuşlar yalnız kullanım dosyasında `const` (E2/8 §2).
- [ ] **C8 Derlem kanıtı.** MADEN M3 dilimi: 17 moddan birinin (Diplomacy) bir menü + slot kümesi `class`/modül olarak `examples/c8_dip/`'te yazılır; kit derlemesi + `uw_sim`; yazılamayan her şey boşluk listesine (CHECKUP).
**Kayıt uyumu:** `class` sütunları `[store]` (hiç sütun taşınmaz), `var troop.x` `[base]`, metin `uwtext_*` koşuları `[new_troops]`; kayıt literal'i yeni asker/kayıt tablo sonuna (`before` E'de). Taşıma/yeniden adlandırma `uw rename`. **S1:** C-3 kaydı alan eklenerek yeniden derlenip yüklenir.
**Riskler:** (1) `lib/` dinleme yasağı `import` ile kütüphane etkinleştirmeyi zorlaştırır → C-1 yazımıyla kanıtlanır; olmazsa Deney: `lib` bayrağı isteğe bağlı (yazılmazsa uyarı). (2) `uwstore` sütun taşması → B1.4 `reserved`. (3) Yeni oyunda `class` tarama maliyeti (`_alive` taraması her çağrıda) → **Deney C-perf:** 64 örnek × her kare, kare süresi. (4) `ui` std'ye taşınınca sunum çakışması → C6.1. (5) `uw_syntax` köprüsü kalkınca `override`/`extend menu` yolu eskiye bağımlı kalır → bu yol E'nin işi, C5.3 yalnız `new`.
**Bitti ölçüsü:** `cargo test --workspace` yeşil; `grep -rn "uw_syntax::" crates/uw_cli/src/core_build.rs` içinde `new` yolu = 0; `grep -n "Item::Ui\|Item::While" crates/uw_core/src` = 0; C-1…C-3 oyunda x/3; aynı `lib/sight.uw` iki bağlamda derleyiciye kelime eklemeden (`words.toml` farkı yalnız M4/U kelimeleri).
**Bilerek yapılmayan:** paket dağıtımı (başka modun kütüphanesini indirmek: L/N), `pub`, kalıtım, `class … of … where`, `group`/`const` aralık kümeleri (E, K8), `wait`/akış (D), `override`/`before` (E), `migrate` açılışı (S1 sonrası), std'nin geri kalanı (K). **İş tahmini:** 6 oturum (C1: 1; C2: 1; C3-C4: 1,5; C5: 1,5; C6+C7+C8: 1).
