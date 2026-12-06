# Evre 5 · Grup 3 — Durak E (Native'i adla ezmek) ve Durak D (zamanda akan kod)

> Yazan: durak masası G3. Bağlayıcı zemin: `CATISMA.md` §1 (U1–U15), `E4/M3-ezme.md` (E), `E4/M1-wait.md` (D), eski
> `docs/ROADMAP.md` E ve D bölümleri (temel alındı; eski E1–E8 / D1–D9 karşılıkları adım sonunda `(eski Ex)` ile anılır).
> Sıra (başkan): A0 → A → B(B0) → C → **E → D** → F … Kitten kelime, mekaniğe özgü kelime yok; kit klasörüne yazılmaz.
> Kod adları gerçek dosyalardır; B0 bölünmesinden sonra yeni olanlar "(B0)" ile işaretli (`crates/uw_core/src/ty.rs`, `check.rs`, `lower/` alt modülleri).

---

## E — Native'i adla ezmek (`override`, `native()`, `when false`, `game_*`, `native.lock`) ve eski ön yüzü emekli etmek

**Amaç.** Native'in 27 tablosundaki herhangi bir kaydı (menü, seçenek, diyalog satırı, betik, tetik, eşya alanı, asker, parti…)
kararlı adıyla **tek fiille** (`override`) değiştirmek, öncesine/sonrasına kod eklemek (`native()`), kapatmak (`when false`);
49 `game_*` kancasını dönüş değeriyle sahiplenmek; Native kaydı değişirse derlemeyi durdurmak; krallık/merkez gibi aralıklı
kayıtlara genel yoldan yeni üye eklemek. Son adım: eski ön yüz (`uw_syntax`, `uw_lower`) emekli.

**Neden şimdi / sıra gerekçesi.** E yalnız B'nin değer modeline (tür, yazmaç tahsisi, `uw_sim`) ve C'nin kayıt literal'ine (U6) /
koşullu sistemine (U1 `when`) dayanır; D'nin çerçevesi (`uwstore`, `on` etkinliği) ise C'den gelir, E'den değil — D'den önce E'nin
nedeni: başlangıç akışı (A1) ve eski ön yüzün yarısı ezme yoluna bağlı, D'nin gerekmediği her şey burada kapanır. Eski ön yüzü
kaldırmak da kayıt literal'i (C) bittiğinde mümkün; ertelenirse iki ön yüz iki kilit sırası üretir (risk R9).

**Giriş koşulu.** A0 bitti (K1, K2, K3 slot çakışması, `hardwired.toml` eksikleri, U11 olay–tablo eşlemesi); B0 + B bitti
(`ty.rs`, `check.rs`, `kit-meta/registers.toml`, `uw_sim` ilk 40 işlem, çekirdek altın test); C bitti (U6 `new <tablo>.<ad>`
kayıt literal'i → `core_build.rs:282-295` köprüsü kalkmış, U7 görev şablonu, U1 `when`, U9 `uwstore` ve `slot_bases.toml`,
U12 kapalı liste testi). Deney **s68+/pos64+** (U8) A0/B'de yapılmış olmalı (E5 adımı sonucuna bakar).

**Tasarım kararları** (M3 K1–K13 aynen; kısa):
- K1 tek fiil `override` + `native()` (sarma biçimi: üst düzey tek `native(...)` deyimi → `prepend_ops`/`append_ops`; kopya
  biçimi: Native gövdesi `script_uw_native_<ad>` olarak sona kopyalanır, `set_trigger_result`/`set_result_string` → havuza `assign`).
  `wrap`/`disable` kelimesi yok (U12). K2 `override X when false`; boş gövde kapatmaz, uyarı (W1).
- K3 kanca yolu `script.game_X`; `override game.X` hata. K4 `on game.X` dönüşsüz dinleyici (E2 hatası dönüşlüde). K5 `return`
  `hooks.toml` kanallarına iner; karışık kanal = demet. K6 hedef başına tek sahip; dönüşsüz sarma zincirlenir (import sırası).
- K7 parmak izi `sha1(repr(entry))` + `native.lock` (yalnız büyür, U13, `--relock <yol>` tek satır). K8 diyalog kimliği
  `dialog.<durum>[n]`. K9 Native bağlamında yazmaç: ölçülmüş havuz + sakla/geri yükle, `s64-67`/`pos63` yasak (U8).
- K10 `menu/screen/extend/talk/reply/disable` kalkar → `new <yol> [-> yol] [like yol] [before yol]` / `override <yol>`; eski yazım
  hata + tam yeni satır önerisi. K11 boş tabanda eksik `game_*` = boş gövde + uyarı (`required = true` yalnız I1 kanıtıyla).
  K12 hardwired yer tutucu = asgari kayıt (şema `default`), `fill = "kit"` yalnız animasyonlarda. K13 derleme raporu.
- Krallık/küme (eski E4, `E3/4-sorgu` B3, `E3/3-sorgu`): `group kingdoms: faction` modcunun bildirimi; `base: native`'de kit
  aralıkları (`kingdoms_begin..end`, `centers_begin..end`) aynı türden önceden bildirilmiş gruptur (`faction.kingdoms`);
  `new faction.x in kingdoms`, `x in kingdoms`, `for k in kingdoms`. İniş: ardışık kimlikli grup = aralık (`is_between`/`try_for_range`),
  ardışık değilse gizli liste → U9(a) `uwstore` (Native askerinde değil). Yeni üyenin aralığa girişi deneyle seçilir (E10).

**Adımlar** (kimlik `E1`…; her adımda test):
- **E1** `kit-meta/hardwired.toml` genişler: menü 1 `start_phase_2`, `process_dialogs.py:68`'in 15 durumu, animasyonlar (`fill = "kit"`);
  `kit-meta/records/*.toml` `default` sütunu (U6). Test: `crates/uw_decomp/tests/hardwired_t122.rs` (kit ID dosyasıyla konum eşit) +
  yeni `records_default.rs` ("hardwired tablolarda her alanın default'u var"). *(A0-a ile kesişirse yalnız eksik kalan tamamlanır.)*
- **E2** `py/uw_runtime.py`: `fingerprint(entry)`, `expect(lst, ref, hash, origin)`, `results_to_pool(ops, reg, sreg)`; silme işlevi yok.
  Test: `py/test_uw_runtime.py` — aynı kit iki kez aynı hash, alan değişince farklı, `results_to_pool` tetik sonucunu atamaya çevirir.
- **E3** `crates/uw_core/src/native_edit.rs` (yeni): `NativeEdit { target, form: Field|Replace|Wrap{before,after}|Copy|When(cond), expect, origin }`,
  `Target = Name|Option|DialogLine{state,n}|Trigger{owner,n}`; K6 sahiplik denetimi. Test: `uw_core/tests/golden/native_edit_*`
  (iki sahip = E4 metni, iki dönüşsüz sarma = zincir sırası).
- **E4** `uw_core/src/parse.rs` + `ast.rs`: `override_item`, `native_call`, `new … -> … before …`, `on game.X`; eski `menu/screen/extend/talk/reply/disable`
  E3/E7 hata metinleri. Test: U12 kapalı liste sözleşme testi, eski yazım hata metni altın dosyası.
- **E5** Deney **s68+/pos64+**: `uw_kitrun` ile `str_store_string s70` + `pos70` okunur mu (kit derlemesi + oyun satırı CHECKUP kuyruğuna).
  Sonuç: varsa K9 havuzu orada, yoksa `registers.toml` havuzu. Test: `uw_core/tests/golden/k9_pool_*`.
- **E6** `uw_core/src/lower/` (B0 sonrası `lower/native.rs`): sarma/kopya ayrımı, K5 kanal inişi (`hooks.toml`), K9 sakla/geri yükle,
  K2 `when` koşulunun seçenekte `(eq,1,0)`/betikte `try_begin` olarak inişi. Test: golden — sarma = prepend/append, kopya + `results_to_pool`,
  `return` → `set_trigger_result`+`reg0`; `uw_sim`: kopya biçiminde `native()` değer döndürür.
- **E7** `uw_core/src/lib.rs:178` (ölü `overrides`, `disable(native…)` yorumu) silinir → `native_edits`; `uw_cli/src/core_build.rs:246` D4b hatası
  kalkar, `NativeEdit` → `Patch` (`replace_field/replace_body/prepend_ops/append_ops/change_option/insert_before_state` + `expect`).
  Test: `examples/*` kit derlemesi, dokunulmayan çıktılar `native.baseline.json` ile bayt-aynı; iki derleme bayt aynı (U14).
- **E8** `uw_core/src/native_lock.rs` (`slots.rs` yanında): oku/yaz/yalnız büyüt, `unused = true`, `uw build --relock <yol>`; kayıp lock + önceki derleme = hata.
  Test: `native_lock.rs` birim + `uw_cli/tests/native_lock.rs` (kit kaydı elle değişmiş kopya → E1 hatası, **E-3 sınavının otomatik yarısı**).
- **E9** `uw_cli/src/build.rs` (etki raporu `build.rs:243` genişler) K13 raporu + `uw view` diyalog anahtarları (`dialog.<durum>[n]` yanında). Test: rapor altın; `uw_cli/tests/view_dialog.rs`.
- **E10** **`game_*` dönüşü (eski H2):** `hooks.toml`'daki 49 başlığın her biri için olay + `override script.game_X -> T`; K11 yer tutucu betikleri
  (`base: empty` kitle derleme); W2 uyarısı; Deney 5 (kanal) satırı CHECKUP'a. Test: her kanca için golden (`game_get_troop_wage` demet/kanal çeşitlerinden
  birer); `uw_sim`: iki `on` dinleyici + bir `override` birlikte; kit derlemesi `base: empty` ile 49 betik var.
- **E11** Tablo yayılımı (eski E3): menü/seçenek, diyalog, betik, basit tetik, görev şablonu tetiği, eşya alanı, asker, parti, fraksiyon, sahne nesnesi — aynı genel
  kuralla, tabloya özel Rust yok. Test: tablo başına bir ezme + bir `when false` (uygunsa) kit derlemesi; kapsam tablosu `uw_cli/tests/override_tables.rs` 27 tabloyu sayar.
- **E12** **Krallık araştırması (eski E4)** + `group`: `kit-meta/records` ve `module_constants.py` taraması → `kingdoms_begin..end`, `centers_begin..end` ve `game_start`
  (`module_scripts.py`) kurulumunu `docs/bilgi/krallik-araligi.md` belgesine; aralığa üye ekleme yolu üç aday arasında `uw_kitrun` + oyun deneyiyle seçilir
  (a: `_end` kaydırma, b: sarma ile yeni gizli liste, c: yalnız sona ekleyip `kingdoms` grubunu ardışık yapma). Sonuç yazılıp kod: `group` ayrıştırma + `in kingdoms`
  inişi. Test: `uw_core/tests/golden/group_*`, `uw_sim` `for k in kingdoms`; kit derlemesi `new faction.x in kingdoms` + `game_start` Native bozulmaz.
- **E13** Eski sınavlar yeni sözdizimine: `examples/menu_demo` (`override menu`/`change option`/`remove option`) → `override … when false` / `new … before …`; oyunda aynı görünüm
  (E2/3 deney 9), sonra `uw_check` ezme yolu kapatılır. Test: `uw_cli/tests/tmp_menu_demo.rs` yeni biçime çevrilir ve `tmp_` önekinden çıkar.
- **E14 (son adım: emeklilik, E2/2-derleyici §2.13)** Önce **göç testi** `uw_cli/tests/migrate_locks.rs`: aynı proje eski ön yüzle ve yeni ön yüzle derlenir; `[new_troops]`
  ve `mod` kayıtlarının kilitleri **aynı numarayı** alır (E1/10 (c)5; R9). Sonra sırayla: (1) `core_build.rs:282-295` köprü kalkmış mı (C'de yapıldı, grep ile doğrula); (2) ezme yolu
  `uw_core`'da (E7); (3) `tests/golden` girdileri çekirdeğe çevrilir (`uw_cli/tests/golden.rs`, `structured.rs`, `naming.rs`); (4) yalnız-eskide olanlar envanteri: `area`→std, `attempt/require`→`if`,
  `save`→`var`, ham işlem/`$global`→kaçış kapısı `native { }` (H4; H gelmediğinden bu kullanıma sahip örnek varsa o örnek `uw_decomp` ile E sonunda eski yolda **dondurulur**, yeni özellik almaz);
  (5) `uw_syntax` ve `uw_lower` çalışma alanından çıkarılır ve silinir **yalnız** `grep -r "uw_syntax::\|uw_lower::" crates` = 0 ise (kalan kullanıcı `uw_decomp`/`roundtrip.rs`/`words.rs` ise
  F/G sonunda "decomp çekirdek sözdizimi" adımına devredilir, DEVIR'e yazılır); (6) `uw_check`'ten yalnız `Patch` IR + şema okuyucu kalır → `crates/uw_patch` (yeni). Test: `cargo build --workspace && cargo test --workspace`, göç testi, `uw coverage` önceki sayıdan düşmez.

**Oyun sınavı** (`E2/8-sinav.md` §3; tuşlar açılış taramasında teyit, A-2 `numpad_4/5` ile çakışmasın):
- **E-1 Başlangıcı ez:** yeni oyun → Native prolog/karakter yaratma yok, kendi 3 soru açılır (`numpad_7` ile soruyu yeniden aç); kaydet-yükle → seçilen cevaplar aynı. (G K L)
- **E-2 Eşya/betik:** kılıç hasarı (`override item.x { thrust_damage }`) envanterde yeni değer; savaş sonu (`override script.game_…`/`native()` sarma) ganimet +1; yükle → hasar aynı. (G K L)
- **E-3 Native değişti:** kit kaydı elle değiştirilmiş kopya → derleme durur (otomatik, `native_lock` testi). (G)
- **H-2 yarısı (parti hızı, `game_*` dönüşü):** `numpad_8`: gece parti yavaş (kanca dönüşü), gündüz Native hızı; yükle → aynı. (G K S)
- Krallık: yeni krallık + lord + şehir Native'e dokunmadan (`numpad_9`: haritada bayrak, lord konuşur); yükle → kayıtta kalır. (K S)
- Menü: bir Native seçeneği `when false` ile gizlenir, `new … before …` ile yenisi araya girer (`menu_demo`).

**Kayıt uyumu.** `native.lock` (yeni, yalnız büyür) anlamı kilitler, kayıt dosyasını değil (kimlik = sıra değişmez); kopya betikler `slots.lock` ailesinde `[new_scripts]`
sonuna; boş tabanda yer tutucular `[new_<tablo>]` ilk sıralarında; `triggers.lock` kararı G6 deneyine (tetik durumu kayda giriyor mu) bağlı. S1 (derle-değiştir-yükle) adımı: E8 sonunda bir
`.sav` alınır, E14 sonunda yeni derlemeyle açılır; **eski/yeni ön yüz kilit numarası aynı** (E14 göç testi).

**Riskler** (hangi deneyle kapanır).
- Sarma/kopya biçimi Native yazmacını bozar → K9-oyun ve s68+ deneyi (E5), `uw_sim` yazmaç ezilme testi.
- `return` kanalı yanlış (iki kez `set_trigger_result`) → Deney 5; sonuç `hooks.toml`'ı daraltır, K5 değişmez.
- Boş tabanda eksik `game_*` çökmesi → I1 (I durağında); E'de yalnız uyarı + kit derlemesi, `required` I'dan sonra.
- Hardwired yer tutucu yetmez → I1-b; yalnız ilgili tabloya `fill = "kit"`.
- Parmak izi `repr` kararsız → E-3 sınavı + iki derleme aynı hash testi (E2/E8).
- Krallık aralığı Native `game_start`'ı bozar → E12 oyun deneyi (yeni oyun + kaydet-yükle); bozarsa aday (b).
- İki ön yüz kilit sırası ayrışır (R9) → E14 göç testi, geçmeden silme yok.

**Bitti ölçüsü.** `cargo test --workspace` yeşil (sayı komut çıktısından); `uw coverage` önceki sayı korunur; `uw build` raporunda her ezme hedefi için biçim/iz durumu satırı; 27 tablonun
hepsinde en az bir ezme golden testi; `grep -rn "Native adı" crates` Rust'ta Native adı = 0 (A0 kapısı bozulmaz); E-1, E-2, H-2(yarı), krallık sınavları oyunda x/N; E-3 otomatik yeşil;
`grep -r "uw_syntax::" crates` = 0 ya da kalan kullanıcı listesi DEVIR'de.

**Bilerek yapılmayan.** `wrap`/`disable`/`mezar taşı`; `on game.X -> T`; metin seçici `dialog.x["…"]`; Native'i toptan dosyalara dökmek (G); `uw migrate` kaynak yeniden yazımı;
`migrate` kelimesi (M4); kaçış kapısı `native { }` (H4); tabloya özel `override` Rust dalı.

**İş tahmini.** ~10–12 oturum (E1–E4: 3; E5–E9: 4; E10–E11: 2–3; E12: 1–2 + oyun; E13–E14: 2). 14 adım.

---

## D — Zamanda akan kod: `wait`, `start`, akış, `event`/`emit`

**Amaç.** Sinematik, VN konuşması, görev zinciri gibi zamanla süren işleri düz kod gibi yazmak (`wait 2 seconds`, `wait until c`, `wait olay`, `wait f()`), kendi olayını
tanımlayıp yaymak (`event`/`emit`/`on`). Elle "faz globali + zaman damgası" durum makinesi (E1-03) ortadan kalkar.

**Neden şimdi / sıra gerekçesi.** Pilot modun çekirdeği (babayla veda, D-1) buna bağlı; bugün `after` zinciri = elle durum makinesi (Assembly eziyeti, Anayasa 3).
D, C'nin etkinlik modelini (U2 import, U1 `when`) ve U9 `uwstore` depo kuralını gerektirir; E'den sonra gelir çünkü akış başlatma kancaları (`on game.start`/menü/diyalog) ezme/olay
yüzeyinin oturmuş hâlini kullanır ve `game_*` dönüşlü kancada `wait` yasağı (E-M1-02) E10'a bağlıdır.

**Giriş koşulu.** C bitti (`uwstore_<n>` sütun düzeni, `slot_bases.toml`, `when`, import zinciri, U7 görev şablonu); B0'dan `ty.rs`/`check.rs`/UIR ve `uw_sim`; E10 (kancalı
dinleyici/override yüzeyi) bitti; A0 K2 (`pos63`) kapısı bitti (konum yazmaç havuzu); U8 deneyi sonucu belli.

**Tasarım kararları** (M1 §1 tablosu aynen; kısa):
- Çıkarım: gövdesinde `wait` geçen `fn` akıştır (imzada kelime yok); çağrı **açık**: `start f(..)` (yanında koşar, tutamaç `flow`) ya da akış içinde `wait f(..)`; düz çağrı E-M1-01.
- İkinci başlatma: yer doluysa `none` döner, `--debug` günlüğe "start ignored"; `max N` (1..255, varsayılan 1) tek sınır kelimesi; iptal yöntem: `h.cancel()`, `f.cancel_all()`, okuma `h.running`, `f.count`; `cancel NAME` kalkar.
- Yereller: `wait`'i geçenler (canlılık) örnek çerçevesine, `uwstore` sütun/alan, satır = örnek (U9); metin/konum `wait`'i **geçmez** (E-M1-03); nesne kimliği sayıdır, geçer.
- `after D { B }` = akış şekeri (`anon.cancel_all(); start anon()`); `every` ayrı yapı kalır. `wait <olay>(..) [when c]` var; `event`/`emit`/`on` kullanıcı olayı, dinleyiciler import sırasıyla.
- Saat: `frame`, `seconds`, `minutes` = görev saati (`$uw_clock_ms`); `hours`, `days`, `weeks` = oyun saati; E-M1-04 harita + saniye hatası. Tutamaç: `((kuşak*256)+k)*256+fid`.
- Kapalı liste (U12): girenler `wait until start event emit max after every flow`; çıkanlar `cancel`, `after … as`. U3 ile uyum: madde düzeyi `while` C'de kalktı; `when c { every frame {} }` yeni akışın "adımlayıcı"sıdır.
- Kayıt: tek dosya `flows.lock`; kuşak parmak izi; görev-bağlı örnek görev bitince iptal ("baştan oynar", VISION:42); harita örneği kayda girer. Görev bitişi: `$uw_in_mission` (kitte tek oyunculu bitiş tetiği yok).

**Adımlar** (M1 §7, `D1`…):
- **D1** `uw_core/src/parse.rs` + `ast.rs`: `wait` (süre / `until` / olay / çağrı), `start`, `event`, `emit`, `max`, `flow` türü; eski `cancel NAME` ve `after … as` hata metni E-M1-07 (tam yeni satır önerisi, sessiz çeviri yok, U15). Test: ayrıştırma altın dosyaları + U12 kapalı liste sözleşme testi güncellenir.
- **D2** `uw_core/src/check.rs` (B0): çağrı grafiği üstünde akış çıkarımı (sabit nokta), `flow` türü + yöntemleri, E-M1-01/02/05/06/08, bağlam analizi (başlatma yerleri: görev/harita/karışık) → E-M1-04, W-M1-01. Test: `uw_core/tests/check_flow.rs` her hata için `dosya:satır:sütun` altın.
- **D3** `uw_core/src/flow.rs` (yeni): UIR'yi `wait` sınırında durumlara böl, canlılık → taşınan yereller, E-M1-03, `wait f()` satır içi açılım, görev-bağlı bayrağı, durum parmak izi. Test: birim test (durum sayısı, taşınan küme); D-1 (§4.5 `farewell`) için beklenen durum tablosu altın.
- **D4** `uw_core/src/lower/time.rs`: görev dağıtıcısına akış bölümü (kuşak sınaması, durum `try_begin` zinciri, `$uw_in_mission`), yeni `script_uw_flow_map` + aralık 0 basit tetik (harita adımlayıcısı), `after` şekeri (sıfır genişlikli çerçeve = eski `$uw_<f>_after<k>` global), `time::report` akış satırları (saat, durum, `max`, maliyet). `lower/mod.rs:2142` `detached_block` yalnız `every` için kalır. Test: bugünkü `after`/`every` davranış testleri **değişmeden** geçer; işlem dökümü altın testi.
- **D5** Olaylar: `event`/`emit` (sıralı `call_script`, statik yeniden yayın E-M1-08), `wait olay … when` gizli dinleyicisi (U11 olay–tablo eşlemesi), `on x(..) max N` dinleyicide `wait` = adsız akış. Test: iki dinleyicinin import sırası, `when` süzgeci, meşgulken gelen olay `none` kuralı.
- **D6** `uw_cli` kilit modülü (`uw_cli/src/flows_lock.rs`, `slots.rs` yöntemiyle): `flows.lock` oku/yaz/yalnız büyüt, kuşak artışı, `retired`, kayıt etkisi raporu satırı ("N akış yeni koduyla sürer", "states changed → saved copies cancelled on load"). Test: gövde değişince `gen` sabit, durum değişince +1; silinen akış `retired`; iki derleme bayt aynı (U14).
- **D7** `uw_sim` (U14): durum makinesi, iki saat, iptal, bayat tutamaç, kuşak iptali, görev bitişi, çok örnek `max N`, `wait olay` + `emit` — oyunsuz. Test: `uw_sim/tests/flow_*.rs`; özellik testi: rastgele akış zinciri `uw_sim` sonucu == Rust'ta referans.
- **D8** Deneyler W1–W5'in oyun kuyruğu `docs/CHECKUP.md`'ye tek sayfa; sonuca göre: W1 olumluysa W-M1-01 kalkar; W2 olumsuzsa görev bitişi = harita adımlayıcısı ilk turu (zaten tasarımda); W3 >%2 düşüş = saatlik dağıtıcıya katlama; W4 kayıt (a) aynı kodla yükle (b) durum ekleyip yükle; W5 D-1 baştan oynar.
- **D9** Sınav programları yeni biçime: §4.5 `farewell.uw` (`flow fn` → `fn`, `start`), D-2 sinematik yeniden yazımı (`cinema.uw` 35 → ≤18 satır), D-3 görev zinciri (`event quest_done`, `wait 2 days`). Test: üçü de `uw build` + `uw_sim` senaryosu (kamera çağrısı sırası, `vn.open` bekleme, gün bekleme sonra olay).
- **D10** Derlem kanıtı: bir modun sıralı sahnesi (sinematik/öğretici) UW'de (MADEN M3 dilimi); `UW_KILAVUZU.md` akış bölümü; `CORE-v0.md` `wait/start/event/emit`.

**Oyun sınavı** (`E2/8-sinav.md` §3):
- **D-1 Babayla veda:** köyde sahne başında `numpad_6` (yeniden oynat); kamera döner, baba konuşur, seçim, bekleme, yay elde; görevden çık-gir → baştan oynar (W5); kaydet-yükle (haritada) → olay zinciri sürer. (G K S)
- **D-2 Sinematik yarıya:** aynı görüntü, `cinema.uw` ≤18 satır. (G S)
- **D-3 Görev zinciri:** köye git → konuş → 2 gün bekle → olay (`numpad_9` yerine günü ilerlet); beklerken kaydet-yükle → kalan süre doğru (W4a); kod değiştirip yükle → iptal günlüğü (W4b). (G K S)
- H-1 dalga arenasının `wait` kısmı D'de test edilir (3 dalga, arada `wait`; şablon H'de).

**Kayıt uyumu.** `flows.lock` (yeni, yalnız büyür), `variables.lock` (`after` tek vade globali aynen), `uwstore_*` kilidi (C'den); `fid` asla yeniden verilmez; sütun ekleme serbest. S1 adımı:
haritada `wait 2 days` bekleyen kayıt (a) aynı derlemeyle (b) durum eklenmiş derlemeyle açılır (W4) — D6 sonunda eski kayıt (B0 öncesi `after` bekleyen) yeni derlemede kaybolmaz.

**Riskler.**
- Görevde oyun saati ilerlemez (G5) → W1; W-M1-01 uyarısı bu deneyle kalkar/kalır.
- Basit tetik görevde koşmuyor (G4) → W2; yedek = harita adımlayıcısı ilk turu.
- Harita adımlayıcısı kare maliyeti → W3.
- Kayıt/kuşak yanlış adımdan devam → W4 + `uw_sim` kuşak testi; kural: yanlış adımdan devam asla.
- Yazmaç taşması (akış gövdesi çok yerel) → derleme hatası (U8) + `uw_sim` testi; `pos63` K2 bulgusu A0'da kapalı olmalı.
- Eski `after`/`every` davranışı bozulur → D4'te mevcut testler değişmeden geçme koşulu.
- `emit` döngüsü / `wait` ile yeniden giriş → E-M1-08 + "devam bir sonraki adımda" kuralı için `uw_sim`.

**Bitti ölçüsü.** `cargo test -p uw_core -p uw_sim -p uw_cli` + `cargo test --workspace` yeşil; her E-M1-xx hatası için `tests/` vakası; `flows.lock` iki derlemede bayt aynı; D-1/D-2/D-3 oyunda x/3;
W1–W5 sonucu `docs/KNOWLEDGE.md` [DENEY] satırı; D-2'de satır sayısı komutla (`wc -l`) ≤18.

**Bilerek yapılmayan.** Gerçek çok iş parçacığı; metin/konum'un `wait`'i geçmesi (v1 sınırı); G2 tetik `delay`; düz çağrıyla otomatik başlatma; `restart/ignore` kelimesi; `stop` anahtar kelimesi; tek oyunculu görev bitişi için kit tetiği uydurmak.

**İş tahmini.** ~7–9 oturum (D1–D3: 3; D4: 2; D5–D6: 2; D7: 1; D8–D10: 1–2 + oyun).
