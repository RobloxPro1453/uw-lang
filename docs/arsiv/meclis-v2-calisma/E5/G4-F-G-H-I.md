# Evre 5 · Grup 4 — Duraklar F (Native'i okumak), G (Native bir UW projesi), H (motorun %100'ü), I (sıfırdan dünya)

> Yazan: durak masası G4. Bağlayıcı zemin: `CATISMA.md` §1 (U1–U15), `E4/M1-wait.md`, `E4/M3-ezme.md` (K11–K12), `E5/G3-E-D.md` (E14 emeklilik adımı), eski `docs/ROADMAP.md` F–I
> (temel alındı; eski adımlar `(eski Fx)` ile anılır). Kanıt: `E1/06-view-kapsam.md`, `E1/04-tablolar.md`, `E2/4-sifirdan.md`, `E2/2-derleyici.md` §2.13–2.14, `E1/13-derlem.md`.
> Sıra: … C → E → D → **F → G → H → I** → J … Başkan kararı: eski H2 (`game_*` dönüşü) E10'da, eski H6 (görev şablonu) C'de, `uw_syntax`/`uw_lower` silinmesi **G'nin son adımı**
> (ölçüt: `grep -r "uw_syntax::\|uw_lower::" crates` = 0). Kitten kelime; mekaniğe özgü kelime yok; kit klasörüne yazılmaz.
> Ölçüm (bu belge yazılırken komutla): `uw_syntax::`/`uw_lower::` geçen dosya 10 (uw_check 151 satır, uw_decomp `lib.rs` 5, uw_cli `build.rs` 2, `core_build.rs`, `roundtrip.rs`, `words.rs`, 4 test).
> `uw_core` yalnız `uw_atlas`'a bağlı; `uw_decomp` yalnız `uw_atlas` + `uw_lower`'a; `uw_check` `uw_decomp`'a bağlı (yön: check → decomp).

---

## F — Native'i okumak: `uw view` (okunurluk ölçüsü blok tabanlı, ≥ %95 op)

**Amaç.** Native'in her kaydı (menü, seçenek, diyalog, betik, tetik, sunum…) çekirdek dilde okunur ve görünüm geri derlenince aynı işlem dizisini verir; `uw view <yol>` bir kaydı
bütün olarak basar. Görünümde kit biçiminde kalan her satır dilin eksik listesidir (Anayasa 3: eksik = dilin değil derleyicinin borcu).

**Neden şimdi / sıra gerekçesi.** G (Native'i dosyalara dökmek) görünüm yazıcısını olduğu gibi kullanır; E ezmek için `uw view` ister (M3 K7: farkı `uw view <yol>` ile görür). B'nin değer
modeli (tür, havuz) ve C'nin kayıt literal'i olmadan "yazılabilir" kavramı tanımsız; bu yüzden F, E'den sonra gelir. Eski ROADMAP yüzdeleri yanlıştı (E1/06 b): gerçek dağılım komut çıktısından:
akış+koşul `try_*/else_try/eq/ge/gt/lt` ≈ %35,6 · atama/aritmetik/`store_*` ≈ %20,9 · `*_slot*` ≈ %7,6 · `call_script` %4,3 · `try_for_*` %1,8 (eski F3 "%12", F4 "%18", F5 "%15" idi). En büyük dilim hiçbir eski F maddesinde değildi.

**Giriş koşulu.** B0+B (`ty.rs`, yazmaç havuzu `registers.toml`), C (U6 kayıt literal'i, U1 `when`), E (E4 `parse.rs` `override`/`new … before`, E9 diyalog anahtarları `dialog.<durum>[n]`) bitti. E14 (emeklilik) F'yi **beklemez**.

**Tasarım kararları.**
- Birim hem **op** hem **blok** (E1/06 d2): `measure()` (`uw_cli/src/view.rs:44`) `Viewer::block()`/`condition()` çağırır (`uw_core/src/view.rs:130,185`); dört ayrı rakam adlandırılır ve
  DEVIR/ROADMAP'te "kapsam" tek başına yazılmaz: **adlandırılan** (sözlükte adı var, bugün 1013/1060) · **lowered** (hatasız iner, 663/663) · **golden kanıtlı** (`uw coverage` başlığı, bugün ops 7/1060) · **oyunda kanıtlı**.
- Yazılamayan Native argümanları (`Arg::Global`, `Arg::Reg`; E1/06 a): `$g_x` → `global.g_x` (okur/yazar), yazmaç → kitin kendi adı (`reg0`, `s5`, `pos3`). U8 yasağı (UW kodunda `s64-67`/`pos63`) yalnız **yazılan** UW kodu içindir; görünüm ve `--verify` testi
  "Native bağlamı" bayrağıyla derler (denetim kapalı, uyarı satırı). Yeni kelime yok: hepsi kit adı.
- Çok çıktılı işlem (`_get_` + birden çok hedef) B3 demetiyle (`let (x, y) = …`); `position_no` hedefli getter türü (E1/06 d5) `ty.rs`'te "konum" (kit parametre adı `position_no` türü belirler); sayı ×1000 görünümde **ham** değil `Num(Scale)` (M4) — Native'in ham tamsayısı `Num(Raw)`, yazım `raw(…)` değil sade sayı ve satır sonunda yorum yok (değer modeli B'den).
- Gidiş-dönüş gerçek tanımı: görünüm satırları `on …{}` içinde yeniden derlenir, **op listesi aynı** (E1/06 d3). `uw roundtrip` (`uw_decomp`, Native-şekilli yapılı metin, blok birimi) **ayrı şeydir**; belgede ayrı adlanır.
- Kit `ops.json` parametre kaydı bozuk (E1/06 c: 30 gerçek boşluk; "açıklama metni parametre sanılmış") → düzeltme F'dedir (`kit_ops()` ayrıştırması), çünkü Viewer kitten türetilir; H1 bunun üstüne kalan op'ları alır.

**Adımlar.**
- **F1** `uw_cli/src/view.rs`: `uw view --help`, `uw view <yol>` (kayıt yolu M3 K8 biçimi: `menu.village`, `dialog.start[3]`, `script.x`; her diyalog satırının yanına anahtarı) — dosya başlığının vaadi (`view.rs:1-3`) gerçekleşir. Test: `uw_cli/tests/view_cmd.rs` (yol → beklenen metin altın; olmayan yol E5 hata metni).
- **F2** `measure()` blok tabanlı + dört rakam: `uw_cli/src/view.rs` ve `coverage.rs` çıktısı "named / lowered / golden / game" satırları; "reachable" sözcüğü yalnız "named" diye çıkar. Test: `uw_cli/tests/view_measure.rs` (küçük atlas, bilinen oran).
- **F3** Akış + koşul (≈ %35,6): `try_begin/else_try/try_end` → `if/else if/else`; `eq/ge/gt/lt/is_between` → ifade; `this_or_next`/`neg` → `or`/`not` (A7.4 `cond_not` kuralı aynı tablo). `uw_core/src/view.rs` `block()`+`condition()`. Test: `uw_core/tests/view.rs` genişler (her koşul kalıbı gidiş-dönüş, doğruluk tablosu `and_or_not` altınıyla aynı).
- **F4** Atama/aritmetik (≈ %20,9): `assign`, `val_*`, `store_*` → `let`/`+=`/atama; Native global/yazmaç yazımı (yukarıda). Test: view testlerine her `val_*` işlemi; `uw_sim` ile "görünüm = ham işlem" değer eşitliği (B0 `uw_sim`).
- **F5** `call_script` (%4,3) → `script.<ad>(…)`; dönüş `reg0` ise `let v = script.f(…)` (atlas çıkış kanalı); kit çıkışı yoksa `reg0` açık okunur. Test: 20 gerçek Native çağrısı altın.
- **F6** Slotlar (%7,6) → `x.<slot_adı>` (`slot_bases.toml`/`slots.json`); adsız slot `x.slot[n]` (genel indeks). Test: slot tablosundaki her tür için bir satır.
- **F7** Döngüler (%1,8): `try_for_range` → `for i in a..b`; `try_for_agents/parties/prop_instances/players` → `for a in agents` (kit adı). Test: golden + `uw_sim`.
- **F8** Metin/konum blokları: `str_store_*` → `"{…}"`, `position_*` → `p.x`; `{`/`"` içeren metin kaçışı (E1/06 a yazılamayan). Test: `view_text.rs`.
- **F9** `kit_ops()` ayrıştırma düzeltmesi (30 op) + `probe()`'u `agent` dışı 363 kelimeye genişlet (`coverage.rs`): `ops.json` `params` doğrulama testi ("parametre adı bilinen kit adı mı"). Test: `uw_cli/tests/coverage_params.rs`; sonuç `skipped` 363 → komut çıktısı.
- **F10** Kayıt bütünü: `uw view menu.X` metin + seçenekler + atlamalar tek görünüm; diyalog durumu bütün satırlarıyla (E9'un anahtar yazımını tamamlar). Test: `uw_cli/tests/view_record.rs` (`village` menüsü altın).
- **F11** Gerçek gidiş-dönüş: `uw view --verify` Native + 17 mod `.txt` derlemi (`kit-meta/corpus`) üzerinde her görünüm satırını geri derler, op listesini karşılaştırır; `uw_core/tests/view_corpus.rs` (örnek altküme her `cargo test`te, tam ölçüm elle). Birim: op ve blok. Bugünkü yalnız 5 elle test (`uw_core/tests/view.rs`).
- **F12** Belge: CORE-v0 "Reading Native", `UW_KILAVUZU` "Native'i oku"; ROADMAP/DEVIR'de dört rakam. Test: `docs_map`.

**Oyun sınavı.** F-1 "Köy menüsünü oku" (`E2/8` §3, türü V = görünüm): sahibi `uw view menu.village` çıktısından bir seçeneği (ör. değirmen koşulu) Module System'e bakmadan anlatır; A3 türü bir sorunun kökünü görünümde bulur. Oyun gerekmez; tuş yok.
Gerileme seti A-1 Alex ve A-3 değirmen, F'nin derleyiciye dokunan adımlarından sonra bir kez yeniden oynanır (F derleyiciyi yalnız `ty.rs` türü için değiştirir).

**Kayıt uyumu.** Salt okur: hiçbir `.lock` değişmez. S1: gerek yok. Tek risk "Native bağlamı" bayrağının üretim derlemesine sızması → test: `uw build` U8 denetimi açık.

**Riskler.** (1) %95'e erişilmez (kalan op'lar atlas dışı) → F2 dört rakamı kalan her op için nedeni (liste) basar; ölçüt "≥ %95 **veya** kalan her op nedenle belgeli". (2) Görünüm satırı geri derlenince farklı op (kalıp çakışması) → F11 op listesi karşılaştırması, sapma = görünüm kuralı yanlış, atlama yok. (3) `position_no` türü kit adından çıkmıyor → Deney: `agent.speed` değerini oyunda yazdır (CHECKUP kuyruğu); sonuç sayıysa tür `number`, vektörse demet. (4) 17 mod `.txt`'inde Native'de olmayan op (mod uzantısı) → `corpus` kapsamı "kit op'u" ile sınırlı, dışı sayılmaz.

**Bitti ölçüsü.** `uw view` çıktısı: op birimiyle ≥ %95 (kalan her op nedenli), `cargo test --workspace` + `uw_core/tests/view_corpus.rs` yeşil; `uw coverage` dört rakamı komut çıktısı; sınav F-1 yapıldı (x/N: 1/1).
**Bilerek yapılmayan.** Görünümü düzenlenebilir proje yapmak (G); `uw roundtrip`'i çekirdek görünüme çevirmek (G4); `kit_ops` dışındaki atlas çıkarımı.
**İş tahmini.** 6–8 oturum (F3/F4 ikisi büyük; F9 kit verisi).

---

## G — Native bir UW projesi (`uw new --from native`) ve eski ön yüzün silinmesi

**Amaç.** Native'in tamamı klasörlere ayrılmış, okunur, **düzenlenebilir** çekirdek-dil dosyaları olarak dökülür; dökülmüş projeden derlenen oyun Native ile aynı oynar; modcu "istemediğini sil,
istediğini o dosyada değiştir" der. Aynı adımda `uw_decomp` çekirdek sözdizimi üretir ve `uw_syntax` + `uw_lower` çalışma alanından silinir (`grep -r "uw_syntax::\|uw_lower::" crates` = 0).

**Neden şimdi / sıra gerekçesi.** F görünüm yazıcısını ve "yazılamayan = `ms {}`" ihtiyacını verdi. Dökücü bugün eski biçimi üretiyor (`uw new --from native`, `crates/uw_decomp/src/project/mod.rs`: "Export only … not compiled yet"),
bu yüzden eski ön yüz silinemiyor: decomp çekirdek sözdizimi üretmeden iki ön yüz sonsuza dek yaşar (E2/2 §2.13 adım 3; kırmızı çizgi 2: "iki ön yüz v1'e girmez").
E14'te silme `grep = 0` şartına bağlıydı ve kalan kullanıcı decomp/`roundtrip.rs`/`words.rs` ise G'ye devredilmişti; kalan silme burada biter.

**Giriş koşulu.** F bitti (görünüm yazıcısı, `view_corpus`). E14 adımları (1)–(4) ve (6) bitti: köprü kalkmış (`core_build.rs:282-295`), ezme yolu `uw_core`'da, `Patch` IR + şema okuyucu `crates/uw_patch`'te, göç testi `uw_cli/tests/migrate_locks.rs` yeşil, "yalnız-eskide" envanteri (`area`, `attempt/require`, `save`, ham işlem/`$global`) yazılı. C bitti (U6 kayıt literal'i; dökülen kayıt `new <tablo>.<ad> { … }`).

**Tasarım kararları.**
- Dökülen biçim **çekirdek sözdizimidir**: kayıt = U6 `new` literal'i; betik/menü/diyalog/tetik gövdesi = F'nin görünüm yazıcısı; U7 görev şablonu iç içe `entries`; U12 kapalı liste dışında kelime üretilmez. Eski Native-şekilli yapılı metin (`readable_t059…t112` testleri) tarihe karışır.
- **`ms { }` çekirdeği G'de** (H2 tamamlar): dökücü hiçbir işlemi atamaz; görünümde yazılamayan her işlem `ms { (op, args…) }` olarak dökülür. Bu, E14'ün "kaçış kapısı H'ye bağlı" kaydını kapatır (E2/2 §2.13 adım 4; G3 `native { }` yazmıştı, `native(…)` çağrısıyla çakıştığı için kelime **`ms`** seçilir, E2/1 §218; başkana işaret).
- Klasör düzeni konu başına, okunur ad kimlikten ayrı (`town_6` → `praven` yalnız ad ipucu; kimlik değişmez, `slots.lock` U13): `native/menus/…`, `native/scripts/<küme>/…`, `native/dialogs/<durum>.uw`, `native/troops.uw`… Bağ denetimi (silinen dosyaya bağlılar) `uw graph`/`impact.rs` kapsama bağlı.
- Karışık kip (eski G4): bir dosya dökülmüş, kalanı "Native + fark" — iki kipte de aynı `override`/`new` sözdizimi (M3 K1); dökülmüş kayıt Native kaydının yerine geçer, parmak izi `native.lock` dökülmeyen kayıtlar için sürer (K7).
- Derleme eşitliği ölçüsü bayt değil **kayıt/işlem anlamı**, mümkünse bayt: dökülmüş projeden derlenen `module_*.txt` ↔ Native'in `.txt`'i; kıyas `kit-meta/native.baseline.json` + 32/32 (E2/2 §2.14-4).

**Adımlar.**
- **G1** Klasör düzeni ve ad kuralı: `uw_decomp/src/project/layout.rs` (var) çekirdek biçime göre güncellenir; `kit-meta/aciklama` okunur adlar. Test: `uw_decomp/tests/layout_*.rs` (27 tablonun dosya yolu belirlenimli; iki dökümde bayt aynı).
- **G2** `ms { }` çekirdeği: `uw_core/src/parse.rs` (`ms_block`), `ast.rs`, `lower/ms.rs` (`(op, argümanlar)` kit adıyla; argüman `:yerel`/`$global`/UW adı çözümlenir, `set_fixed_point_multiplier` yalnız burada serbest). Test: `uw_core/tests/golden/ms_*`, kitle derleme; `uw_sim` ham işlemi yürütür. (H2 uyarıyı/UW bağlamayı ekler.)
- **G3** `uw_decomp` yazıcıları çekirdeğe: `decompile.rs`, `records.rs` (2165 satır), `extract/{menus,dialogs,scripts,triggers,presentations,mission_templates,other}.rs` çıktısı F yazıcısı + U6 literal'i; `uw_decomp/Cargo.toml` `uw_lower` yerine `uw_core` (`to_raw` `lib.rs:105-118` kalkar, kendi `RawOp`). Test: `uw_decomp/tests/*` beklenen metinler yeni biçime (`UW_BLESS=1`, her satır el denetimi: kapsam silinmez).
- **G4** `uw roundtrip` ve araçlar: `uw_cli/src/roundtrip.rs:195` `parse_block` → çekirdek ayrıştırıcı; `words.rs:270` `Item::Fn` → çekirdek AST; `build.rs:374,378` eski ayrıştırma yolu kaldırılır (artık tek yol `core_build.rs`). Test: `uw roundtrip` komutu `TOTAL 9113 blocks structured … failed 0` önceki sayıdan düşmez (komut çıktısı).
- **G5** Geri derleme eşitliği: `uw build` dökülmüş proje → `.txt` ↔ Native `.txt`; `uw_cli/tests/native_project.rs` (iki yönlü: kayıt bazında fark raporu, 27 tablo). Ölçüt 32/32 dosyadan kaçı bayt-aynı; farklar sınıflandırılır (sıra/boşluk/anlam) ve anlam farkı 0 olmalı.
- **G6** Karışık kip: `uw.toml`'da `base = native` + dökülmüş alt küme; dökülmeyen kayıtlar `native()` ile Native'den gelir (M3). Test: bir menü dökülür, kalan Native; derleme `native.baseline.json` ile yalnız o menü farklı.
- **G7** Silme ve bağ denetimi: dosya silinince ona bağlı olanlar derleme hatası ("şunu kullanan 4 yer var", konum listesi); `uw_cli/src/impact.rs`/`graph.rs` kayıt bağ grafiğine bağlanır. Test: turnuva dosyası silinir → beklenen 4+ bağ hatası; silinmiş dosyanın kimliği `slots.lock`'ta yer tutucu olarak kalır (kimlik = sıra, hiçbir kayıt silinmez; M3 §4).
- **G8** Eski test girdileri: `uw_cli/tests/{golden,structured,naming,tmp_menu_demo}.rs` kalan `uw_syntax` girdileri çekirdeğe (E14-3 yapmışsa doğrula; kalan = burada). Test: `grep` ile sıfır.
- **G9** **Silme:** `uw_check` içinde kalan `uw_syntax`/`uw_lower` kullanımı (151 satır) `uw_patch` taşımasının ardından sıfırlanır; `uw_syntax`, `uw_lower` (ve boşalan `uw_check`) çalışma alanından çıkar, dizinler silinir; `Cargo.toml` `members`; `docs/ARCHITECTURE.md`, `docs/HARITA.md` crate listesi aynı commit'te. Test (kapı): `grep -r "uw_syntax::\|uw_lower::" crates` = 0 + `cargo build --workspace` + `cargo test --workspace` + `uw coverage` önceki sayıdan düşmez + iki derleme bayt aynı. Sıfır değilse kalan her kullanıcı satırı tek tek adlanır; silme yapılmaz.
- **G10** Belge + DEVIR: `CORE-v0`, kılavuz "Native'i dosyalara dök"; `docs/KNOWLEDGE.md`'ye "eski ön yüz kaldırıldı, eski golden biçimi yok".

**Oyun sınavı.** G-1 (`E2/8` §3, G K V L): `uw new d --from native && cd d && uw build` → **dökülmüş Native ile** yeni oyun, bir savaş, kaydet/yükle Native gibi (menü `F5`/Native kısayolu; ek tuş yok); sonra turnuva dosyası silinir → bağ hatası (derlemede, oyun yok); sonra bir şehir menüsünü dosyasında değiştir → oyunda yeni seçenek. Yükle: eski `.sav` (G10).

**Kayıt uyumu.** Hedef: Native'in kendi `.sav` dosyası dökülmüş projede açılır (hardwired sıra, kimlik = sıra). Dökülmüş projede `slots.lock [new_<tablo>]` boş başlar (hiç yeni kayıt yok); dosya silinirse kimlik yer tutucu. S1: dökücü ilk çalışmasından sonra `.sav` alınır, G9 sonrası yeni derlemeyle açılır. `base = native`'den dökülmüşe geçiş `.lock` ailesini değiştirmez (test: iki derleme `slots.lock` aynı).

**Riskler.** (1) Dökülmüş çıktı bayt-aynı değil (sıra/boşluk) → G5 farkları sınıflar; anlam farkı bulunan blok `ms { }` ile dökülür (kayıp yok). (2) `uw_check` içindeki 151 kullanım yalnız Patch IR değil → G9 öncesi `uw_patch` taşıması E14-6'da bitmediyse G9 ölçütü sıfır olmaz: **silme ertelenmez, ayrı adım "G9a uw_check ayrıştırma"** DEVIR'e yazılır. (3) `uw_decomp` testlerinin beklenen çıktıları 80+ dosya → toplu `UW_BLESS` yutma riski; her dosya `git diff` ile gözden geçirilir. (4) Okunur ad çakışması (iki `town_6` benzeri) → aynı adlı kayıtlara `_2` eki ve `native.lock`'a yaz; çakışma sayısı raporda.

**Bitti ölçüsü.** `grep -r "uw_syntax::\|uw_lower::" crates` çıktısı boş; `cargo build/test --workspace` yeşil; G5 raporunda anlam farkı 0; sınav G-1 oyunda (1/1).
**Bilerek yapılmayan.** Native'in eski sürüm `.sav`'ları; dökülmüş Native'i ekstra otomatik sadeleştirme (okunurluk iyileştirmesi F'de); `uw_syntax` için uyumluluk kabuğu.
**İş tahmini.** 8–10 oturum (G3 en büyüğü, 2–3 oturum; G9 yarım gün ama yan etkisi geniş).

---

## H — Motorun %100'ü: kalan işlemler, `ti_*` kancaları, kaçış kapısı, presentation

**Amaç.** 1060 işlemin her biri, 45 `ti_*` kancası her tabloda (tabloya göre), presentation/overlay/tableau işlemleri UW'den erişilir; yetmeyen yerde `ms { }` ham satır yazılır.
Eski H2 (`game_*` dönüşü) E10'da, eski H6 (görev şablonu) C'de bitti; H onların üstüne kalanı kapatır.

**Neden şimdi / sıra gerekçesi.** Anayasa 3 (sıfır tavan). E–G çıkarken yazılamayan şeyler listesi çıktı (F9 `skipped`, G2 `ms {}` ihtiyacı); I (boş dünya) 27 tablonun tüm tetiklerine ve sunum işlemlerine ihtiyaç duyar. Sıra: F/G → H → I.

**Giriş koşulu.** G bitti (`ms {}` çekirdeği G2'de, F9 `kit_ops` düzeltmesi), E10 (`game_*`), C (`new mission_template`, `ui.bar` std'ye), U11 olay–tablo eşlemesi A0'dan (atlas alanı). `uw_sim` ilk sürümü (B0).

**Tasarım kararları.**
- `ms { }` tek kaçış kapısıdır (G2'de çekirdek): içinde kit işlemleri `(op, a, b)` kit adıyla; UW adları (`let` yerelleri, `x.alan`, `global.x`) argüman olarak bağlanır; derleyici içeriği ayrıştırıp **yazmaç/slot kullanımını sayar** ve U8/K9 çakışmasında uyarı verir; `ops.json`'da UW karşılığı olan işlemde "bunun UW karşılığı var: `agent.speed = …`" uyarısı (U15 sessizlik yasağı: ham satır sessiz kalmaz). Mekanik anlam taşımaz (Anayasa 2).
- `ti_*` kancası = `on <tablo>.<olay>` (U11); tabloya özel Rust yok: atlas "can only be used in" alanı + `kit-meta/records/*.toml` `triggers` alanı tiplenir (bugün `ty="raw"`: items, scene_props, mission_templates, party_templates). Yanlış yerde kanca = hata (A0'da yapıldı, burada 45'in tamamı kapsanır).
- Presentation: `presentation.x` (M3 K10; `screen` kelimesi kitin `screen.*` kolay işlemleriyle çakışır); overlay işlemleri kitten, her sunum tetiği `ti_on_presentation_*`.
- U9/U15: sıcak kancada (`game_get_*`, `ti_on_agent_hit` her ajan) `wait`/sunum işlemi hata (M1 "kanca sıcak yol"); `--debug` kip sayaç (E2/3 §4).
- Anlam kanıtı kuralı: H'de op "lowered" ≠ "doğru"; her op sınıfı için `uw_sim` ya da kit derlemesi + gerektiğinde oyun satırı (CHECKUP). Kapsam sayısı dört rakamla (F2) yazılır; "1060/1060" yalnız **adlandırılan** için.

**Adımlar.**
- **H1** Kalan işlemler: F9 sonrası `skipped` listesi (komut çıktısı; ilk ölçümde 47'den 17'si akış/koşul sözdizimiyle karşılanıyor, 30'u gerçek boşluk — F9 bunları kapatır); her kalan op: genel kurala bağlanır ya da nedeni `kit-meta/engine-facts.toml`'a ([DENEY] etiketi) yazılır (çok oyunculu, yalnız `ms`). Test: `uw_cli/tests/coverage_ops.rs` ("her op: lowered ∨ nedenli"); `uw coverage` 1060 adlandırılan veya nedenli.
- **H2** Kaçış kapısı tamamlanır: UW adı bağlama, yazmaç/slot sayımı, "UW karşılığı var" uyarısı (`ops.json`→kelime eşlemesi), `ms` içinde `try_begin` bloğu. Dosya: `uw_core/src/lower/ms.rs`, `parse.rs`. Test: `golden/ms_bind_*`, `uw_sim`; sınav H-2 ikinci yarısı.
- **H3** `ti_*` kancaları, tablo tablo: 45 kancanın her biri için hangi tabloda geçerli (atlas), `on item.<ad>.weapon_attack`, `on scene_prop.<ad>.use`, `on mission_template.<ad>.agent_hit`, harita ikonu, parti şablonu. Test: `uw_core/tests/golden/ti_<kanca>`(45 dosya) + `uw coverage` hooks satırı 45/45 silver; `uw_sim` olay tetikler.
- **H4** Presentation tam: `ops.json` overlay/presentation grubunun hepsi (liste kutusu, kaydırma, giriş kutusu, `overlay_set_*`), tableau (`new tableau_material.x { … }` + view %70,9 zemin), `ti_on_presentation_*`. `crates/uw_core/src/lower` sunum yolu; `ui.bar` std'ye taşınmıştır (C). Test: golden + kit derlemesi `examples/…/presentation`.
- **H5** `uw_sim` kapsamı: simülatörün işlem sınıfları listesi (bugünkü ~120 → kapsanan sınıflar `kit-meta/core`'da etiketli); simüle edilemeyenler "oyun gerekir" etiketi (`uw sim --list`). Test: `uw_sim` bulanık (rastgele ifade) kalıbı kalan sınıflara genişler.
- **H6** Sıcak yol sayaç/maliyet raporu: `uw build --debug` `game_get_*` ve `ti_*` kancalarına çağrı sayacı; `time::report` satırı (E2/3 §4). Test: rapor altın; oyunda 200 ajan karesi M'de ölçülür.
- **H7** Belge: `CORE-v0` "Escape hatch" ve "Events by table", kılavuz "ms ne zaman"; `docs/bilgi/engine-facts` [DENEY] sonuçları.

**Oyun sınavı.** H-1 Dalga arenası (`E2/8` §3; G K S L; **C'nin görev şablonu + D'nin `wait`'ine dayanır**): kendi `new mission_template.arena` 3 dalga, dalgalar arası `wait`; `numpad_6` ile gir, her dalgada düşman sayısı artar, kaydet-yükle sonrası yeniden başlar (görev kayıtta yok, VISION:42). H-2 Parti hızı/`ms{}` (G K S): `numpad_8` gece parti yavaş (E10 kancası, E sınavında yarım) + bir işlem **yalnız** `ms { (…) }` ile (ör. kit işlemi UW karşılığı olmayan bir getter çıktısı ekranda). Ek: kendi tableau'lu bir ekran (sancak/portre), `numpad_0` ile aç, Esc kapatır.

**Kayıt uyumu.** `ms` içindeki global/slot kullanımı derleyici tarafından `variables.lock`/`slots.lock`'a işlenir (gizli slot sızmaz); `ti_*` kancası eklemek tetik listelerini büyütür: G6 deneyi (tetik durumu kayda giriyor mu) sonucuna göre `triggers.lock` (E'de açıldıysa burada sıra kuralı). Presentation durumu kayda girmez. S1: H3 sonunda `.sav` alınır, H7 sonrası açılır.

**Riskler.** (1) `ms` içinde Native yazmaç/`pos63` kullanımı (K2 pos63 blokları aralarda tutuyor) → H2 sayımı uyarı verir, hata değil; `s64-67`/`pos63` yazımı hata (U8) — Deney s68+/pos64+ sonucuna göre pencere. (2) Sıcak yoldaki kanca UW maliyeti kareyi düşürür → H6 sayaç, M'de 200 ajan ölçümü. (3) Bazı işlemler motorda belgesiz davranış (çok oyunculu) → `engine-facts.toml` "[DENEY gerekli]", kapsam yüzdesinden çıkarmak yok, "nedenli" sayılır. (4) 45 kancanın tablo eşlemesi kit yorumundan eksik çıkar → `header_triggers.py` taraması + oyun satırı; eksik = A0 verisine ek.

**Bitti ölçüsü.** `uw coverage` adlandırılan op 1060/1060 veya her istisna nedenli; hooks satırı 45/45 silver; `ms {}` testleri yeşil; sınav H-1, H-2, tableau ekranı (3/3).
**Bilerek yapılmayan.** Çok oyunculu işlemlerin oyun doğrulaması; derleyicide presentation şablonu ("liste ekranı" gibi) — onlar K'nın std'si; `native { }` adı.
**İş tahmini.** 6–8 oturum (H3 ve H4 ikişer; H1 komut çıktısına göre).

---

## I — Sıfırdan dünya: `base: empty`

**Amaç.** Modcu boş tabanla başlar: şehrini, krallığını, kültürünü, lordunu, eşyasını, görev şablonunu, sunumunu kendisi `like`'sız tanımlar; motorun konumsal kurallarını (hardwired 61 kayıt, `game_*` dönüşleri) derleyici
yer tutucuyla doldurur; Native'in hiçbir betik kuralı (kültür, şehir sahibi) derleyiciye girmez (Anayasa 2, 4).

**Neden şimdi / sıra gerekçesi.** 27 tablo `new` ile yazılabilir (C kayıt literal'i) ve H bütün işlem/kanca/ekranı verdi; boş tabanın artık eksik parçası yoktur, yalnız motor ön koşulları kalmıştır. I1 deneyi (kodsuz) **A'nın deney turunda yapılmış sayılır**; I'nın girişi onun sonucudur.

**Giriş koşulu.** **I1 sonucu yazılı:** `docs/bilgi/bos-taban.md` — R1 (eksik `game_*` çökme/yanlış mı; hangi kanca `required = true`), R2 (items hardwired sınırı 17 mi 125 mi), R3 (haritasız/1 düğümlü harita açılıyor mu), R4 (`start` diyalog durumu, `close` sabiti), yer tutucuyla `start_phase_2`/15 diyalog durumu açılışı (I1-b). Yoksa **I başlamaz**, adım I0 olarak oyun turuna eklenir. E (K11–K12 uygulama: `hooks.toml` `required`, hardwired `fill`), E12 `group`, C (U6, U7, U9), H bitti.

**Tasarım kararları.**
- **Taban seçimi:** `uw.toml` `base = "native" | "empty"`; **kayıt açıldıktan sonra değiştirilemez** (kayıt uyumu: tablolar tamamen farklı; değişirse `.lock` varlığı hata, U13). `uw new --empty` iskeleti (E2/4 eksik adım).
- **Yer tutucu = asgari geçerli kayıt** (M3 K12): `kit-meta/records/*.toml` `default` sütunu (E1'de eklendi) + `hardwired.toml` 61 kayıt; modcu aynı kit adıyla `new troop.player { … }` tanımlarsa yer tutucunun yerine geçer; tanımlamazsa bilgi satırı. Animasyonlar `fill = "kit"` (tek istisna). Native kopyası **değil**.
- Eksik `game_*` = boş gövde + W2 uyarı (K11), `required = true` olanlar zorunlu; `native()` boş tabanda E6 hatası.
- **Aralık/küme** (`E3/4-sorgu` B3): boş tabanda `*_begin/_end` yok; `group lords: troop` modcu bildirir; `new troop.x in lords`, `x in lords`, `for l in lords`; iniş aralık ya da gizli liste (`uwstore`, U9a), `slots.lock` sırasıyla çakışırsa liste yoluna düşer (R5 testi). Native tabanda aynı yapı kit aralığıdır (E12).
- Modcunun ilişkileri = modcunun alanları (`var town.lord: troop`, `var faction.culture: faction`; U9b taban); kayıt gövdesinde şema dışı ad = o `var` alanının başlangıcı (`game.start`'a yazılır). Okunur ad çakışması: modcunun `new` adı atlas takma adından üstün, çakışma bilgi satırı (E3/4 A3).
- 256 bit yüz kodu ve float harita koordinatı ayrı **literal türleri** (`bits`/`coord`); ×1000 sayı modeline sığmaz (E2/4 R8); şema türü kitten.
- Tabloya özel kod yok; 27 tablo (atlas, E1/04: "28" sayısı yanlış — belgelerde 27'ye çevrilir, `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md` ve `AGENTS.md`'deki "28" ifadesi kitten sayılmış tablo listesine düzeltilir).

**Adımlar.**
- **I1** I1 sonuçlarını koda bağla: `hooks.toml` `required = true` (deney kanıtı satırıyla), `hardwired.toml` `fill = "kit"` yalnız kanıtlı tablolarda, items sınırı (R2) hardwired'e; `docs/KNOWLEDGE.md`'ye [DENEY]. Test: `uw_decomp/tests/hardwired_t122.rs` genişler, `kit-meta` tutarlılık testi (`required` olanın betiği yazılmamışsa hata).
- **I2** `base: empty` derleme yolu: `uw_cli/src/core_build.rs` tablo listelerini Native yerine yer tutucu listesiyle kurar (`py/uw_runtime.py` `empty_base(table)`: HW kayıtları şema default'larıyla; silme işlevi yok, Native listesi yüklenmez); `uw new --empty` iskeleti. Test: kit derlemesi — hiçbir şey yazmayan `base: empty` mod, I1 deneyindeki elle kırpık modülle **aynı tablolar**; iki derleme bayt aynı.
- **I3** Yer tutucu üretimi ve ezme: 61 hardwired kayıt sırasıyla `[new_<tablo>]`'in ilk sıralarında, modcu aynı adla tanımlarsa yerine geçer (`uw_core/src/lower` konum kuralı, tabloya özel Rust yok). Test: golden `empty_hw_*` (troop `player` tanımlı/tanımsız, parti `main_party`), `uw_sim`.
- **I4** Boş tabanda `game_*` ve `native()`: E10 yer tutucu betikleri; `native()` hatası; W2 raporu. Test: `uw_cli/tests/empty_hooks.rs` (49 betik var, 21 kanallı yazılmamış uyarı listesi).
- **I5** `raw` alanların tiplenmesi tamamlanır (C'de yapılmayan): faction `relations` (`{ faction.x: -1.0 }`), scene `terrain_code`, party `initial_coordinates`, mission_template `spawn_records`/`triggers`, triggers/scripts/strings `raw`. Ölçü: 27 tabloda `ty="raw"` sayısı komut çıktısı (bugün yüksek: scenes 10/11, meshes 11/12, tableau 10/10); her kalan raw alan için "kitten kanıtlı" nedeni. Test: `kit-meta/records` tutarlılık + `uw_cli/tests/records_raw_count.rs`.
- **I6** 27 tablonun her biri sıfırdan `new` (like'sız): `ref_tag`'siz tablolar (info_pages, postfx_params, skins, dialogs, triggers, simple_triggers; E1/04 d4) dahil; `uw_cli/tests/new_all_tables.rs` 27 satırı sayar; kit derlemesi her tablo için bir kayıt. Mod-yerel Python yardımcıları yerine UW karşılığı (derlem: `LazyFlag`, `default_kingdom_relations` → `const` + liste birleştirme, E1/13 N1/N4) 3 örnekle.
- **I7** `group` boş tabanda (modcu bildirimi) + 3 kademe × 6 kültür = 18 asker üreten dosya düzeyi `for` (C'de yazıldı) ile birlikte; R5 testi: iki sürüm derle, kimlikler sabit. Test: `golden/group_empty_*`.
- **I8** Dünya ilişkileri ve bağ denetimi: şehir → krallık, lord → krallık/şehir, kültür → asker ağacı; sahipsiz şehir hatası iki yeri gösterir ("lord_aldric ardan'a bağlı ama ardan tanımsız; en yakın: faction.arden"); `uw graph` kayıtlar arası. Test: `uw_cli/tests/world_links.rs`.
- **I9** Karakter ve parti tanımı: yüz kodu `bits`, `skills = { … }` (bits parçaları ifade), envanter listesi, `new party_template`, `ai_behavior` kitten; lordun haritada dolaşması modcunun kodudur (Native'in `script_npc_decision` kuralı derleyiciye girmez; isterse G'nin dökümünden `import`). Test: golden + kit derlemesi.
- **I10** Harita ön ayarı: R3 sonucu "1 düğümlü harita açılıyor" → `empty` onu üretir; "açılmıyor" → `empty` ön ayarı Native'in harita dosyasını (motor verisi, kod değil) kopyalar ve tablolar boş; J4 gerçek harita üretimidir (öne çekilmez). `uw new --preset native|empty` ayrı ön ayar listesi (eski I5). Test: `uw_cli/tests/presets.rs`.
- **I11** Belge: `CORE-v0` "Empty base", kılavuz "10 dakikada boş dünya"; `docs/VISION.md` bitiş çizgisi maddesi için sahibine bildirim.

**Oyun sınavı.** I-1 Küçük dünya (`E2/8` §4.6; G K S L): `numpad_1` oyun açılır → tek şehir/krallık/lord, oyuncu şehirde; lord haritada dolaşır (`numpad_2` ile konumunu yaz), konuşulur (`start` durumu), 3 kademeli asker ağacı bir seviye yükseltilir; kaydet-yükle → her şey yerinde. Gerileme seti A-1, C-1, D-1 bu tabanda değil `native`'de oynanır (taban değişimi yasak).

**Kayıt uyumu.** `[new_<tablo>]` yer tutucular ilk sıralarda ve kilitli; `base` değişimi hata (yukarıda); yeni sürümde eklenen lord eski kayıtta yok (E1/13 N10; R9) → `migrate` U13 kapsamı M'de; I'da yalnız "yeni üye `slots.lock` sonuna" kuralı test edilir. S1: I10 sonunda `.sav`, I11 sonrası açılır.

**Riskler.** (1) Eksik `game_*`/hardwired yer tutucusu motoru çökertir (I1 sonucu olmadan) → giriş koşulu zorunlu; çökerse o kayıt `fill = "kit"` ya da `required` (K11/K12 kuralı, kanıt satırıyla). (2) `group` aralık ↔ `slots.lock` çatışması (R5) → I7 iki sürüm testi. (3) Haritasız oyun açılmaz (R3) → I10 yedeği. (4) Şema `default`'ları kitten tam okunamaz (E2/4 R6) → okunamayan alan zorunlu alan olur, hata metni alanı söyler; `uw new --from native` taraması 27 tabloyu sayar. (5) Tablo sayısı belgelerde 28 geçiyor → I6/I11 düzeltir. (6) `mission_templates.toml` `spawn_records` tipli değil → I5.

**Bitti ölçüsü.** `uw new --empty && uw build` boş mod oyunda açılıyor (I1 sonucuyla aynı); `new_all_tables` 27/27; `records_raw_count` her raw nedenli; `cargo test --workspace` yeşil; sınav I-1 oyunda (1/1).
**Bilerek yapılmayan.** Gerçek harita/arazi/ses/model (J); Native lord/ekonomi AI'sını derleyiciye eklemek; `migrate` (M); `native haritası içi boş` dışındaki ön ayarlar.
**İş tahmini.** 7–9 oturum (I2, I5, I6 büyük; I1 sonucu iyi çıkarsa alt sınır).
