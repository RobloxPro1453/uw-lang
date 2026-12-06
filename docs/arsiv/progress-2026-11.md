# ARŞİV — eski ilerleme kayıtları (2026-11-14 … 2026-11-30)

> Durum: arşiv. Güncel kayıtlar `docs/PROGRESS.md`; kalıcı bilgi `docs/KNOWLEDGE.md` ve `docs/bilgi/`.


## 2026-11-30 akşam · Amiral gemisinin 1. oyun turu: 4 derleyici hatası + A0 (Claude)
Sahibinin ekran görüntüleriyle: erken `return` fonksiyonu durdurmuyordu (bayrakla düzeldi), sahne karşılaştırması ×1000,
fonksiyona verilen yazı rastgele oyun metni, alanlar Native slot aralıklarında (A0.2/A0.3: veriden sınır, `trp_uwstore`).
Mod: parşömen ekranlar (`mesh.load_window`), tek HUD düzeni, iki sütunlu merkez ekranı, görev notları, menü dönüşleri.
Doğrulama: workspace 655 test geçti; mod kitle derlenip kuruldu (2988 satır → 14146). Sıradaki: CHECKUP 2. tur.

## 2026-11-30 · Amiral gemisi mod "Free Company of Calradia" (Claude + 8 DeepSeek yazarı)
`examples/company/`: 11 dosya, 3041 satır UW → 14103 satır üretilmiş Module System; kitle derlenir, Warband'a kuruldu.
Çekirdek + ana ekran (K, Praven'de masa, harita menüleri) Claude; 8 sistem DeepSeek, birleştirme ve düzeltmeler Claude.
Makro düzeltme: modun kendi diyalog durumu kit derlemesini kırıyordu (`uw_runtime`, test). Dil boşlukları KNOWLEDGE'da.
Doğrulama: `uw build examples/company` done; oyun denemesi CHECKUP'ta (10 madde). Sıradaki: sahibinin oyun turu.

## 2026-11-30 · DeepSeek anlam verisi, L&D atlası = P kör sınavı, çalışma alanı toparlandı (Claude + başka oturum)
Son DeepSeek bütçesi ($1.87) `kit-meta/anlam/`: işlemler 1057/1060, kancalar, slot 569, global 793, S1 kopya kâğıdı (113), S2 MS tarafı, tuzaklar.
Başka oturum L&D Chapter I anlatı atlasını yerelde bitirdi; sahibi amacını koydu: v1 mühürlenince kör sınav (ROADMAP > P, VISION).
Kök: eski kopyalar `_yerel/arsiv/`, ikonlar `assets/kaynak/`. Doğrulama: `anlam_check.py`, `docs_map` yeşil; kod değişmedi.
Sıradaki: S1 (veriyle).

## 2026-11-29 akşam · 5 oyun deneyi turu, mikro/makro ayrımı, K-RENK ve K-SİMGE (Claude + Sonnet/Opus oturumları)
Sahibi CHECKUP'la 5 tur denedi; her bulgu kitten kanıtla mikro (sınav kodu → `examples/alex` düzeltildi) ya da makro
(derleyici) diye ayrıldı (yeni kararname). Makro: K-RENK ve K-SİMGE genel kuralla düzeldi (değer kendi birimini taşır;
kit yazıcısı kendi birimini tutar), 648 test geçti, 5. turda oyunda doğrulandı. K3 değirmenin nedeni çıktı (A0).
Doğrulama: `cargo test --workspace` (derleyici oturumu), `docs_map` yeşil. Sıradaki: S.

## 2026-11-29 öğleden sonra · Belge yenilemesi ve S durağı (Claude + Sonnet/Haiku denetçiler)
3 denetim + 4 düzeltme + 1 doğrulama alt ajanı. Eski meclisler/planlar arşive (ARS-09…13), CHECKUP 162→38 satır (yalnız
sahibinin deneyecekleri), KNOWLEDGE tarihçesi arşive, ucuz model anlatımı AGENTS/WORKER/VISION'dan kalktı, kararnameler
işaretlendi, `finalForm` O durağına bağlandı, README profesyonel yazıldı. ROADMAP'e A0'dan önce **S** (Light & Darkness stres
sınavı + kolaylık turu). Doğrulama: `docs_map` yeşil. Sıradaki: S.

## 2026-11-29 sabah · Büyük Meclis 2. aşama bitti: DIL_V1 + yapım kitabı ROADMAP (Claude, gözetimsiz, iki pencere)
8 koltuk kör öneri, 4 çapraz sorgu, 3 masa (`wait`, ezme, tür/bellek), 5 durak grubu, karşı sınav, 8 oy: `docs/meclis/v2/KARAR.md`. Ürünler: `DIL_V1.md` (donmuş şartname, EBNF, kapalı kelime listesi), yeni `docs/ROADMAP.md` (A0 → A → B0/B → C → E → D → F…O; her adım dosya+test), `SINAVLAR.md` (6 program), `ESKI_DENETIM.md`, `SABAH.md`; 4 kararname.
Bulundu: bugün kayıt bozan üç hata (K1 liste ↔ ilişki dizisi, K2 `s60-67`/`pos` yazmaçları, K3 `mill = 250` ↔ ticaret fiyatı) → yeni A0 durağı; "28 tablo" aslında 27; kapsam tek rakamı yanıltıcı (dört rakam: 1013/663/7/0).
Doğrulama: `docs_map` testi yeşil (yalnız belge değişti); kod değişmedi.
Sıradaki: A0.

## 2026-11-29 gece · Büyük Meclis v1: yol haritası A–O (Claude)
Dört koltuk (mimar, sahibi, risk, motor) Claude'la kör yazılıp çatıştırıldı (dış motor yoktu): `docs/arsiv/meclis-v1/KARAR.md`. Yeni `docs/ROADMAP.md`: v1'e kadar 15 durak (A saha gerçeği → B değerler → C modül/sistem → D `wait`/olay → E Native ezme → F `uw view` %95 → G Native UW projesi → H motorun %100'ü → I boş dünya → J varlıklar → K std → L araçlar → M sağlamlık → N pilot → O v1), her durakta adımlar, bitti ölçüsü, açılış ve kapanış taraması. Eski yol haritası `docs/arsiv/roadmap-2026-11-29.md`; kararname "Yol haritası biçimi".
Ölçüler (komuttan): `uw coverage` 1013/1060 (%95,6); `uw view` 9035/85308 (%10,6); sınav 1/11 oyunda. Doğrulama: `docs_map` testi yeşil (yalnız belge değişti).
Sıradaki: A durağı (5 oyun sonucu, deney turu sayfası, `uw log`, Qwen kalanları).

## 2026-11-29 gece · Tek pencerede 12 genel yapı taşı ve 7 yeni sınav (Claude, /loop gözetimsiz)
Dil: metin değişkeni, `import` + alt klasör, `menu`/`extend menu`, kit globalleri (`global.x`), kit slotları (`t.occupation`), kit betikleri (`script.x(…)`), konum adları (`let p = …position`, `p.x`), `rows[i].prop =`, diyalog satırı (`talk`/`reply`), yeni kayıt (`new troop x like y {…}`), sahne nesnesi olayları, kitin isteğe bağlı parametreleri. Hatalar: boş metin bütün hızlı metinleri kaydırıyordu (telefon), `or`/`else` yanlış derleniyordu (Qwen), "doğru = 1" ölçeği. Kayıt uyumu: hızlı metin/global/sona eklenen kayıt sırası kilitte.
Ölçü: `uw coverage` 1013/1060 (%95,6), kit kelimesi 610 → 663; çalışma alanı **646 test geçti, 0 hata**. Sınavlar (hepsi gerçek kitle derlendi, `alex` kuruldu): notes, camp, mill, cinema, race, story, friend, guards, tree. Oyunda denenecekler CHECKUP'ta.
Sıradaki: DEVIR.

## 2026-11-28 akşam · Genel yapı taşları uçtan uca: liste, ekran+olay, görev olayları, std, tek nesne (Claude, /loop)
Dil: liste (`list[N]`, `of <tür>`, kayıtlı slot bloğu), `screen` (presentation + kitin `ti_on_presentation_*` olayları + kayıt alanları), `on mission.<olay>` (bütün `ti_on_*`, `when` = tetik koşulu), UW ile yazılmış std (`ui.panel`), `fn f(): ui`, `(x, y)` konum, `player` tek nesne, getter sonuç türü (`<tür>_id`), canlı üst düzey `let`, Türkçe "did you mean" (`kit-meta/aciklama`). Kit kuralı düzeltmeleri: sonuç yazan function/method değerdir, başka şeyi alan fonksiyon/koşul argümandır; `uw` kendini güncelliyor (staging + takas).
Ölçü: `uw coverage` erişilebilir işlem **927 → 1013/1060 (%95,6)**, `lowered 610/610`; çalışma alanı **616 test geçti, 0 hata**. Sınav programları (hepsi gerçek kitle derlendi, derleyicide sınava özel kelime yok): sayaç (oyunda geçti), sıralama, hesap makinesi + Excel (sahibi denedi: arka plan ve Esc eksikti → dile genel olarak eklendi), telefon, düşen bildirimi, envanter.
Açık: metin değişkeni (Native s0..s67'yi neredeyse tamamen kullanıyor; kalıcı metin depolama kararı gerekiyor), oyunda deneme kuyruğu CHECKUP'ta. Sıradaki: DEVIR.

## 2026-11-28 · Çekirdek Dil Meclisi + dilim 1: türlü değerler ve tür üzerinden `for` (Claude, tur 15)
Meclis `docs/arsiv/meclis-cekirdek/KARAR.md`: P0 kapsatma ilkesi (sahibinin "her şeyi kapsatırız" sözü girdi), türlü değerler, tür adı = bütün nesneleri; `mission.agents` tarzı kelimeler reddedildi; dilim sırası S6.
Kod: yereller tür taşıyor, özellik/alan türe göre çözülüyor; `for a in agent where …` (kitin `try_for_*` adından), `for t in troop` (atlas sayısı), `for i in 0..10` (eski bin kat sayma hatası düzeltildi), `fn f(a: agent)`. Dile eklenen özel kelime: yok.
Doğrulama: çalışma alanı 589 test geçti 0 hata (+11, `tests/kinds.rs`); `uw build examples/alex --no-install` yeni sınav `features/headcount.uw` ile kitten 32 dosya. Oyun deneyi CHECKUP'ta.
Ek: sahibi sayacı oyunda göremedi; kök neden PATH'teki eski `uw.exe` (12:51). `uw` artık açılışta kaynak yeniyse kendini `cargo install` ile kurup komutu yeniden çalıştırıyor (gerçek deneme: 13 sn, sonraki açılış 37 ms). Dilim sırası sahibinin sınavlarına (Excel, telefon) göre ROADMAP D5'te: bellek → ekran+olay → metin → motor olayları → tek nesne.
Sıradaki: dilim 2, liste (DEVIR'de adım adım).

## 2026-11-28 · D5 metin içi değer (Claude, kodu yalnız Claude yazıyor)
`"Altın: {gold}"`: sayılar derleyicinin `reg52..reg59` yazmaçlarından (Native'de kullanılmıyor, kitte tarandı) tam birim, metin sabitleri satır içi, metin yazmaçları `{sN}` olarak; yazmaçlar derleme boyunca döner, 8'den çok sayı hatadır. HUD etiketi değer içerirse açılışta dolu, her karede `overlay_set_text` ile yenilenir. Dile eklenen kelime: yok (yalnız genel `{…}` olanağı açıldı).
Doğrulama: çalışma alanı 575 test geçti 0 hata (+7); Alex kopyası canlı etiketle kitten 32 dosya çıktı (`"@Stamina: {reg52}"`). Oyunda deneme CHECKUP'ta.
Ek (aynı gün): kitin 29 `str_store_*` işlemi kitin adıyla metin değeri (`text.store_date(24)`) ve genel eşleme `str_store_<şey>_name` → `<şey>.name` okuyucusu (`{troop.player.name}`); metni sayı gibi kullanmak artık derleme hatası (sessizce toplanıyordu). Ölçü: `uw coverage` core erişilebilir işlem **901 → 927/1060 (%87,5)**, `lowered 542/542`; çalışma alanı 578 test geçti 0 hata. Dile eklenen kelime: yok (kitin adları + genel getter/setter eşlemesi).
Sıradaki: koleksiyon `for` döngüleri (`for a in mission.agents`).

## 2026-11-25 gece · Perspektif hizalaması (Assembly→Python) + derleyici teftişi ve kapsam sıçraması (Antigravity)
Eski yön belgeleri (`yon3/`, v1 kılavuzu) silinmeden `git mv` ile `docs/arsiv/` sicil defterine (`ARS-01..08`) taşındı; `AGENTS.md`, `ARCHITECTURE.md`, `DEVELOPMENT.md`, `UW_KILAVUZU.md` "Assembly→Python, sıfır mekanik, saf dil" anayasasına hizalandı; A+B+C tamamlama planı `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md` ve 24 dosyalık yerel `yardimciolabilir/` Ar-Ge kütüphanesi kuruldu.
Derleyicide (`uw_core`/`uw_easy`) 4 gerçek darboğaz/hata giderildi: sabit nokta `*`/`/`/`*=`/`/=` 1000× ölçek hatası, `fn` çağrıları (`call_script` + `reg0` → `:local`, ≤15 parametre), `header.rs` `+=` liste okuması ve parametreli `get`/`cond`/sabit-nokta kit şekilleri.
Doğrulama: çalışma alanı **568 test geçti, 0 hata**; `uw coverage` core erişilebilir işlem **386/1060 (%36,4) → 901/1060 (%85,0)** (`lowered 515/515`); `uw view` Native okunabilirlik **%4,7 → %21,8** (`18.576/85.308`); `uw build examples/alex --no-install` yeşil.
Sıradaki: `DIL_TAMAMLAMA_TEFTISI.md` sırasıyla `{…}` metin birleştirme + koleksiyon `for` döngüleri (D5), `events.toml` ile 45 `ti_*` + 49 `game_*` kancası ve 28 tablo şema bildirimi.

## 2026-11-22 öğleden sonra · D4b ilk oyun denemesi → düzeltme (Claude, tur 14 devamı)
Sahibi denedi: Praven sokağında başlıyor, ama motor yaratmayı bitmemiş sayıyor (eşya/beceri yok, parti adı "(1)", C yaratma kipinde, onaylayınca yüz editörü + `start_phase_2`). Kitte bitiren işlem yok ([DENEY] `baslangic-akisi.md`).
Düzeltme (yalnız Alex kodu + genel olanak): menü 0 → `menu.start_phase_2.jump()`, Praven atlaması `start_phase_2`'de; stat/beceri/eşya/para/parti adı Alex `game.start`'ında. Dile: kit sabiti kolay adla (`ca.strength`), `value` adlı kit parametresi.
Doğrulama: 558 test; `uw build examples/alex` 32 dosya. İkinci oyun denemesi CHECKUP'ta.
İkinci deneme: `start_phase_2`'ye atlamak da yaratmayı bitirmiyor → motorun karakter ekranı + yüz editörü atlanamaz ([DENEY]). Alex artık soruları `screen.return()` ile geçiyor, ad/yüzü `start_phase_2`'de veriyor; sahibi: "Alex basamak, hedef değil" → D5'e geçilir.
Üçüncü deneme: Praven, kodun yüzü/kıyafeti doğru; motorun karakter ekranı bir kez geliyor (motor sınırı, sahibi istemiyor). Sahibinin D8 taslağı ROADMAP'e yazıldı.

## 2026-11-22 öğle · D4b: başlangıç kitin kelimeleriyle (Claude, tur 14)
Yeni dile dört genel olanak: kit varlığı adla (`<tür>.<kit adı>`, tür = atlas tablosunun tekili; varlık yalnız kendi türünün kelimelerini alır), kitin `method`/`function` işlemleri eylem olarak, metin gizli `s60..s67` yazmacından, `on menu.<ad>.enter` (kit menüsünün giriş bloğuna ek). CORE-v0 §4 "Kit things".
Alex `main.uw`: ad, kitten yüz kodu, Praven yanına taşıma, `menu.start_game_0` açılınca `town_6_center`'a atlama, dönüşte haritaya. Derleyiciye Alex'e özgü kelime eklenmedi.
Doğrulama: 556 test (yeni `tests/start_flow.rs` 7); `uw build examples/alex` 32 dosya; `uw coverage` core: 386/1060 işlem (%36,4), 471/471 kelime derleniyor. Oyunda denenmedi (CHECKUP). Eski dallar (T-059/61/62/126) bu turda ele alınmadı.

## 2026-11-21 akşam · YÖN-3 dil katmanı kararı + çekirdek başlangıcı (Claude + DeepSeek)
Dil meclisi (D1-D4): üç kat tek dil, %88,7 işlem kitten otomatik kolay ada; kör sınav 8 mekanik, özelliğe özel yama 0. Sahibinin esneklik ilkesi (§2b: genel fiiller, main.uw, tam özellikli UI). `uw_core` (dil tanımı + AST), `uw_start` (game_start yorumlayıcısı), `uw coverage` (genel %3,8), 27 tabloda override/like, hardwired listesi birleşti; testler 475 geçti 0 hata. DeepSeek bugün ~$1,5.
Sıradaki: DEVIR en üstteki plan (T-132..T-137 → Alex oyun denemesi).

## 2026-11-21 · YÖN-3 meclisi + dallar birleşti (Claude)
T-116 (lord satırı) ve opencode oturumundan T-117 (etki raporu) + T-118 (override alanı) birleşti; doğrulama: testler 450 geçti 0 hata, `uw new --check` 12815/12815, `build-project --compare-native` 32/32; push edildi.
4 koltuklu meclis (mimar, kanıtçı, avukat, ölçümcü) opencode taslağını denetledi: elle "yapı zinciri" reddedildi, yerine game_start kuru yorumlayıcı + snapshot; override bugün 2/27 tablo; gerçek kapsama tahmini gümüş %8-12. Karar `docs/arsiv/meclis-yon3/KARAR.md`.
Sıradaki: Y3-P0 `uw coverage`, Y3-P1 genel katkı (27 tablo), Y3-P2 yorumlayıcı.

## 2026-11-22 öğleden sonra · D4s: kelimeler kitten (Claude, otonom çevrim 9)
Yeni dil motor kelimelerini `kit-meta/easy/ops.json`'dan alıyor (`lower/kit.rs`, ~300 kelime); kit okuyucusu alt satırdaki imzaları da okuyor (parametresi boş işlem 98 → 69). Elle `agent.speed`/`agent.moving` ve `cooldown` kalktı; Alex `sprint.uw` hareketi `player.agent.speed > 0.5`, dinlenmeyi `mission.time + 2 seconds` ile kendi yazıyor.
Dile eklenen kelime: `mission.time` (derleyicinin kendi görev saati; kitin zamanlayıcıları ayrı saat) + genel olanaklar (konum/hız `.x .y .z` ve uzunluk, süre değeri, `150%` = 150). Turnusol: hiçbiri Alex'e özgü değil, kitte karşılığı olan elle kelime yok (test `kit_vocab.rs`).
Doğrulama: 547 test; `uw build examples/alex` 32 dosya. Oyunda denenmedi (CHECKUP). DeepSeek T-171 (`uw coverage` yeni dil satırı) şeritte.


## 2026-11-22 · Alex koşu hataları düzeldi + evet/hayır özelliği (Claude, otonom çevrim 8)
Yeni dilde koşul-yalnız özellik (`agent.moving`, `kit-meta/core/properties.toml`) çıplak yazılınca koşul, değer olarak 1/0 (`lower/mod.rs` `cond_path`); aynı adlı alan önceliklidir. `examples/alex/features/sprint.uw`: hareket şartı + bitince 2 sn `tired`. Damıtma: yinelenen ders birleşti, evrensel aday yok.
Doğrulama: `uw build examples/alex --no-install` 32 dosya; `crates/uw_core/tests/moving.rs` 4 test; toplam 543 test geçti. Oyunda denenmedi: CHECKUP.
Sıradaki: sahibinin denemesi; D4b başlangıç akışı.


## 2026-11-22 · D4a yeni dil uw build'de (Claude, tur 13)
`uw_cli::core_build`: `main.uw` (mod satırı olmayan) projeyi tanır, `uw_core` çıktısını `uw_check` yamalarına çevirir (yeni eylemler: NewScript, AppendTriggers, NewPresentation), aynı emit/kit/kurulum yolundan geçirir; kare tetiği 41 tek oyunculu şablona. Gerçek atlasla ilk koşu iki gizli hata buldu: `neq/lt/le` kitte işlem değil (`neg|eq/ge/gt` takma adı), ajan alanı başlangıç değeri yoktu (artık `ti_on_agent_spawn`).
Doğrulama: `uw build examples/alex --no-install` kit 32 dosya, hata 0; `presentations.txt`'de `prsnt_uw_hud 3`; testler geçti. Oyunda denenmedi: CHECKUP'ta adım adım.
Sıradaki: sahibinin denemesi → D4b başlangıç akışı.
## 2026-11-22 · D3 HUD + tuşlar (Claude, tur 12)
`uw_core`: `ui.bar`/`ui.text` → tek `prsnt_uw_hud` (yükle: overlay'ler; her kare: değer/görünürlük), kare dağıtıcısı açık değilse başlatır. `on key.pressed/released` kare dağıtıcısında; `key_<ad>` yoksa `gk_<ad>`. Tuş işlemleri `properties.toml`'a taşındı (bekçi test "özellik adı derleyicide yazılmaz" yakaladı); `control.held/pressed` ifadeleri de geldi.
Doğrulama: `tests/hud.rs` 4 test (Alex stamina çubuğu birebir); çalışma alanı 537 geçti 0 hata. Ekranda görülmedi: D4'te.
Sıradaki: D4 Alex dilimi (`uw_core` → `uw build`, slots.lock dosyası, oyun denemesi).
## 2026-11-22 · D2 zaman + dağıtıcılar (Claude, tur 11)
`uw_core`: `every`/`after … as`/`cancel`/`cooldown`, süre değeri (`6 hours`), `while`/`while in mission` ve `per second` oranları artık işleme iniyor. Tek oyun-saati tetiği (`script_uw_game_clock`) + sahne başına 1 kare + 1 başlangıç tetiği (`script_uw_mission_frame`, saklanan `$uw_clock_ms`); aynı sıklıktaki bloklar periyoda yayılıyor; `lower::time::report` maliyet raporu. Cooldown hazır-olma zamanı olarak saklanıyor (kare başı maliyet 0).
Doğrulama: `crates/uw_core/tests/time.rs` 10 yeni test (Alex sprint+stamina tek karede); çalışma alanı 533 geçti 0 hata. Oyunda denenmedi: uw_core henüz `uw build`'e bağlı değil.
Sıradaki: D3 (hud + ui.bar + on key), sonra D4 Alex dilimi (build bağlantısı + slots.lock dosyası + oyun denemesi).
## 2026-11-22 · M1 + D0 + D1 (Claude + DeepSeek, tur 10)
M1: `uw corpus` 17 modu (≈3,3 milyon satır) saydı → `kit-meta/corpus/` (937/1060 işlem kullanılıyor, 123 hiç).
D0: DeepSeek 127 adsız işleme ad verdi; `uw easy` artık elle verilen adları `ops.json`'a "M" kuralıyla yazar (1060/1060). Yolda bulunan hata: `manual.toml` okuyucusu adı bir önceki işleme bağlıyordu, düzeltildi.
D1: `slots.lock` (`uw_core::slots`, `lower_locked`): alan numarası derlemeler arasında sabit; 6 yeni test.
Sıradaki: DEVIR en üst (D2 zaman + dağıtıcı; M2 için para gerekir).
## 2026-11-21 gece 2 · Maden: 17 açık kaynak mod + "maden" meclisi (Claude + DeepSeek, tur 9)
Önceki oturumun 7 dalı birleşti (uw_core ayrıştırıcı+lower, uw_easy sabit/slot+işlem sözlüğü, parti işlemleri, 2 stres tablosu); testler 510/510.
DeepSeek 17 modu taradı (`docs/bilgi/altyapi/`, özet `OZET.md`) ve 11 konuda karşılaştırdı (`docs/bilgi/maden/`, 1006 kanıt satırı betikle doğrulandı).
Meclis `docs/arsiv/meclis-maden/KARAR.md`: derleyicide yalnız slot/tetik/id/yazmaç üreten şey; sıra D0-D9, ilk dilim Alex; T-134..T-137 atıldı. ROADMAP'e Maden programı M1-M6.
Sıradaki: DEVIR en üst (M1 envanteri → D0 → D1).
## 2026-11-21 gece · Beyin fırtınası: "MS = assembly, UW = Python" (Claude + sahibi)
YÖN-3 planı da örnekten iş listesi çıkardığı için askıya alındı (T-134..T-137). Sınır kuralı, import ile modülerlik, Native = içe aktarılabilir kod, class, MS dışı araçlar VISION "2026-11-21 akşam"a yazıldı. Kod değişmedi.
Sıradaki: DEVIR en üst (warband-opensource-mods klasörü → mod taraması → meclis → yeni ROADMAP).

## 2026-11-16 22:00 · Döngü 7: DeepSeek paketleri (otonom, T-100..T-113, ~$1.2)
T-100..T-107, T-109..T-113 birleşti: owner alanı, dialog, area/on enter, uw check/words/find, VS Code hata+tamamlama+hover, name_tr ve çeviri ekleri, rename --texts, denetim raporları (docs/bilgi/denetim/) ve ilk düzeltmeleri. Owner gerçek kitle denendi (Sargoth → vaegirs: yalnız scripts.txt farklı). Doğrulama: testler 436 geçti, uw new --check 12815/12815, build-project 32/32. Sıradaki: T-108 raporu, T-114 (koşul sözcükleri), denetim tur 2, oyun denemeleri (CHECKUP).

## 2026-11-16 · Döngü 5: uw rename, town like, VS Code v0 (otonom, T-094/T-098/T-099 ~$0.23)
`uw rename` gerçek projede UTF-8 olmayan bir Native dil dosyasında (es/party_templates.csv) duruyordu → o dosya atlanıp yazılıyor. Ölçü: testler 395/395, adlı proje 12815/12815, build-project 32/32. Sıradaki: dialog kolay yazımı, owner alanı, VS Code'da hata gösterimi (LSP), akıllı checkup.

## 2026-11-16 · Döngü 4: troop like, in menu, kılavuz + sahibinin çeviri deneyi (otonom, T-091..T-093 ~$0.27)
Sahibinin deneyi gerçek hata buldu: proje languages/ yoksa kurulum oyunu İngilizceye düşürüyordu (düzeltildi). T-092 sahte atlasta yeşil, gerçek Native'de `like swadian_crossbowman` bulunamıyordu (ad names.uw'de yok): kit adı da kabul edildi, gerçek mod derlendi. Ölçü: testler 386/386, roundtrip --names 9113 + 12815, build-project 32/32.

## 2026-11-16 · Döngü 3: every, çeviriler, explain adları, fn tek yerde (otonom, T-087..T-090 ~$0.18)
Ölçü ana dalda: testler 379/379, roundtrip --names 9113/9113 + 12815/12815, build-project 32/32. fn açma kopyası silindi (uw_check::check_block_with). Oyun deneyi CHECKUP'ta (çeviri). Sıradaki: `in menu` + kimliksiz seçenek, `troop … like …`, owner alanı (Claude tasarımı), genel akıllı checkup.

## 2026-11-16 · Döngü 2: save, player nesneleri, proje kelimeleri, kılavuz (otonom, T-083..T-086 ~$0.27)
Ölçü ana dalda: testler 370/370, `roundtrip --names` 9113/9113 blok + 12815/12815 kayıt, build-project 32/32, menu_demo derlendi. Borç: T-084 fn açmayı uw_cli/roundtrip.rs'de kopyaladı (uw_check'te `check_block` fn alamıyor) → tek yere toplanmalı (CHECKUP). Sıradaki: borç, `in menu`/`dialog` kolay yapıları, P3b-dil.

## 2026-11-16 · Döngü: kelime kütüphanesi + nesne yazımı + okunaklı parti (otonom, DeepSeek T-079..T-082 ~$0.30)
`lib/core.uw` 11 kelime (`uw build` yükler), `player.gold += n` nesne yazımı, parti kaydında icon/none, şehir sahibi yorumu. Şeritlerde atlas yok → gerçek-atlas testleri orada atlanıyor; ölçü ana dalda: testler 365/365, adlı proje 12815/12815, build-project 32/32, menu_demo derlendi. Sıradaki: kütüphanede `player.*` nesneleri, `uw build-project` lib yüklesin, `save` kalıcı değişken.

## 2026-11-16 · P5b ad katmanı + `uw create` + `fn` (Claude + DeepSeek, tur 7)
Claude: names.uw çekirdeği (atlas'ta oyun adı katmanı, 1111 ad), `uw create`, klasörü tanıyan `uw build`. DeepSeek T-075..T-078 (~$0.21): tam İngilizce alan adları, başlıkta oyun adı, `uw build`'de adlar + `roundtrip --names`, `fn` satır içi kelimeler. Ölçü: adlı proje 12815/12815, build-project 32/32 bayt eşit; testler 352/352. Kayıt uyumu deneyi (sahibi) başarılı → bilgi. Stres testi raporu özetlendi (`docs/bilgi/ornek-modlar.md`), depoya alınmadı. Sıradaki: T-079 `lib/core.uw` ilk kelimeler (şeritte), sonra P6 nesne yazımı (`player.gold`).


Daha eski 24 kayıt: `docs/arsiv/progress-2026-11.md`.

## 2026-11-16 · P5 (okunaklı alanlar) ilk tur + odak değişikliği (Claude + DeepSeek)
T-058 çekirdek (`ref`, `flags`, `bits`, `list` türleri; çözülemeyen bit `rest`), T-059..T-066 tablo şemaları (~$0.8). Ölçü: 12815/12815, 9113/9113, kit 32/32; kapsam: 58 alan türlü (ör. troops 7/14, items 5/10, parties 5/12). Şeritlerin durduğu 4 eski "hep ham" testi Claude güncelledi. Testler 339/339. Sahibi: kolaylığa odaklan → `docs/arsiv/meclis-yon1-yon2/kolay-dil-taslak.md`, kararname "önce temel, sözdizimi en son". Oyun deneyi: TR çeviri dosyası adı eziyor (`docs/bilgi/proje-kipi-deneyi.md`). Gece: anlam kütüphanesi araştırması T-067..T-074. Sıradaki: araştırmaları birleştir, P5b ad katmanı.

## 2026-11-15 · P3b v1: `uw new` klasörü derleniyor, 32/32 çıktı Native'le bayt bayt aynı (Claude + DeepSeek)
Claude: tam tablo modül yazıcı (`project::pymodule`; metin latin-1 baytı kaçışlı, ondalık Python repr), `uw build-project --native-check` (kitin modülü `native_module_X.py` olarak yanında: yardımcı adlar `find_troop`, `level_bits` için şart). DeepSeek: T-056 `uw.lock` + `project::load` (silme = açık hata, yeni kayıt sona), T-057 `uw build-project <dir> [--compare-native] [--no-install]` (~$0.08). Ölçü: `uw new` → `build-project --compare-native` 32/32; Praven adı değişince yalnız parties.txt farklı (31/32). Testler 301/301. Kalan P3b: tombstone silme, aralık kilidi, ters dizin hatası; oyun deneyi CHECKUP'ta.

## 2026-11-15 · P2 bitti: `require` / `attempt` / `for` — Native biçimli satır 5518 → 28 (Claude + DeepSeek)
Döküm "diğer"in döngü kapanışı olduğunu gösterdi; `for <değişken> in <tür>(…)` eklendi (tür = kitin `try_for_<tür>`'ü, YON2-KARAR §8). Claude AST düğümleri + require/attempt denetimi; DeepSeek T-052 ayrıştırıcı, T-053 indirgeme + for denetimi, T-054 çevirici, T-055 kılavuz §11 (~$0.2). Ölçü: 9113/9113 blok, 12815/12815 kayıt, satır 72303, Native biçimli 28 (hepsi gövdesinde `else_try` olan döngü, kararla L0); `uw new --check` 12815/12815; testler 287/287. Sıradaki: P3b (`base = "project"` derleme, `.txt` bayt eşitliği).

## 2026-11-15 · P3a bitti: `uw new --from native` Native'i okunaklı proje klasörüne döküyor (Claude + DeepSeek)
7 şerit (T-043..T-051, ~$0.45): kayıtlarda kod blokları `ops { … }`, klasör düzeni (22 şehir, 48 kale, 110 köy, 120 lord, 121 leydi kitin aralıklarından), `uw new`/`--check`, `reg0`/`pos1`/slot adları, ham satır dökümü (bekçi `neg|` 1865, ara hesaplı kol 527, `this_or_next` 549, döngü-else 77, diğer 2500), sıra bağları yeniden ölçüldü (`docs/bilgi/sira-baglari.md`: 238 aralık, 48 zincir, 586 ofset sitesi; Gemini'nin 256/416'sı geçersiz), kılavuz bölümü. Claude: iki parçayı bağladı, `--check` blokları işlem olarak karşılaştırır (atlas `1262` ile `(1262,)` aynı işlem; kesin ölçü P3b'nin `.txt` eşitliği). Ölçü: 6194 dosya, 12815/12815; testler 259/259. Sıradaki: P2 `require`/`attempt` gramer + IR (Claude).

## 2026-11-15 · P1 bitti: 27 tablonun 12815 kaydı UW kayıt biçiminde birebir geri dönüyor (Claude + DeepSeek)
T-030 çekirdek + 12 paralel şerit (T-031..T-042, ~$0.6). 6 şerit çekirdek hatası bildirip doğru durdu; Claude düzeltti (liste biçimli kayıt `list = true`, kimliksiz kayıt = sıra no, `:`/`=` içeren kimlik tırnaklı). `uw roundtrip`: kayıtlar 12815/12815, işlemler 9113/9113. 201 alan adı kit satırıyla denetlendi (1 şüpheli: `passages`, kitte var). Testler 228/228. Ders: şerit klasörlerine atlas + kit bağı gerekir. Sıradaki: P3a `uw new --from native`.

## 2026-11-15 · Yön 2 büyük meclisi: karar (Claude + 4 koltuk)
Koltuklar: mimari (Sonnet), UX (DeepSeek, $0.003), risk ve maliyet (Haiku). Karar `docs/arsiv/meclis-yon1-yon2/YON2-KARAR.md`: tek kayıt biçimi (iki tur: ham sonra okunaklı), `base = native|project`, tombstone + aralık kilidi, `require`/`attempt` (`try` ret), sıra P1→P3a→P2→P3b. KARARNAMELER, ARCHITECTURE, ROADMAP güncellendi; tarifler T-030..T-034 hazır, başlatılmadı. Bulgu: atlas büyük tamsayıları `serde_json` f64'e düşürüyor (T-030 düzeltir). Sıradaki: `cv delegate run T-030`.

## 2026-11-15 · Gidiş-dönüş: yapılı oran %94,9 → %100 (Claude, tur 6)
Ölçüm ham kalış nedenini gruplar (`uw roundtrip` özeti + `raw.txt`). Üç neden, hepsi küçük düzeltme (DeepSeek'e iş çıkmadı, $0): `lt/le/neq` takma adları atlas'ta yok (333 blok), tek başına saf `or` bayrakla derleniyordu (173), `A and (B or C)` parantezsiz basılıyordu + parser koşulda parantezi tanımıyordu (77). Temiz olmayan `try` bloklarının içi artık yapılı. Sonuç: 9113/9113 yapılı, 0 hata; satır düzeyinde Native kalan %7,3 (5518/75165). Testler 188/188. Sıradaki: "önce hesapla sonra sına" kollarının sözdizimi (sözdizimi kararı), sonra veri kayıtları meclisi.

## 2026-11-15 · Kaldıraç: Native işlem bloklarının %100'ü UW'ye çevrilip geri dönüyor (Claude + DeepSeek, tur 5)
`uw_decomp` iskeleti + ölçüm motoru ve `uw roundtrip` Claude; çevirici, parse_block, check_block, 7 tablo çıkarıcısı DeepSeek (T-020..T-029, 10/10 PASS, ~$0.32). 9113 blok: 9113 birebir (8644 yapılı, 469 ham), 0 hata. Bulunanlar: tek elemanlı demet argümanı, liste satır, rakamla başlayan yerel ad, ondalık olay numarası (KNOWLEDGE). Gemini kopyası: defter boş, hiçbir şey alınmadı (kanıt belgeleri `geminiversion/docs/meclis/` içinde). Testler 184/184. Sıradaki: ham kalan 469 bloğun nedenleri (okunaklılık şeritleri), sonra veri kayıtları meclisi.

## 2026-11-15 · Gramer 2 çalışıyor: hesap, if, menü seçenekleri (otonom, Claude + DeepSeek)
Gramer kararı (docs/arsiv/meclis-yon1-yon2/gramer-2-oneri.md), AST/IR iskeleti Claude; ayrıştırıcı, lower, denetim, emit DeepSeek (T-014..T-018), uw_runtime menü yardımcıları Claude. `examples/menu_demo` kit'ten geçti ve oyuna kuruldu (b7ee758); oyunda denenmedi (CHECKUP). Lower'da this_or_next + ara hesap hatası bulundu, düzeltildi. Testler 141/141 + runtime 15/15. Kılavuz 3.5-3.8. Sıradaki: altın testler (gerçek atlas parçası), oyun deneyi, bağlayıcı sırası.

## 2026-11-15 · graph_viewer bitti, açıklamalar (Claude + DeepSeek)
Viewer (`docs/graph_viewer/program/app`, kendi deposu): soldan sağa, geri oklar etiket, konsolsuz exe, açıklama ve buton kodu paneli. `py/describe.py`: DeepSeek kit kaynağından Türkçe açıklama (ops, menü, görev şablonu, sunum, sahne, script) → `kit-meta/aciklama/`; `uw graph --json` bunları ve `condition`/`does`/`on_enter_does` deyimlerini ekler (uw-flow/1'e yalnız yeni alan). Testler: flow_json 5/5.

## 2026-11-15 · `uw graph --json` (Claude)
graph_viewer'ın verisi artık derleyiciden: `uw graph --json flow.json [menü]` (`crates/uw_cli/src/flow_json.rs`). Gerçek atlasta `py/flow_export.py` ile birebir aynı (409 düğüm, 554 seçenek, 949 ok); çıplak `start_phase_2` kabul. Testler: `tests/flow_json.rs` 4/4. Sıradaki: diyaloglar ve mod farkı alanları.

## 2026-11-15 · Sahibinin notları belgelendi, graph_viewer brief'i (Claude)
`--debug` oyunda doğrulandı (`_` boşluk görünüyor, CHECKUP). Akış şeması okunaksız → ayrı proje `graph_viewer` için `docs/graph_viewer/README.md` + `DATA.md` (`uw-flow/1`) ve `py/flow_export.py` (217 menü, 554 seçenek, 949 bağlantı). ROADMAP: graph arayüzü, ad tutarlılığı, menü dili istek listesi. Kod: yalnız dışa aktarma betiği (kota).

## 2026-11-15 · Tur 4 (kapandı): keşif araçları, DeepSeek şeritleri (Claude orkestra)
Sahibi DeepSeek'e izin verdi (8-10 işçi). Claude: model ileri dizini + `engine_roots`, `uw build --debug` (217 menü kodunu oyunda yazar). 7 tarif (T-004..T-010) 7 şeritte; birleşenler: T-007 (`tr.rs`, resmî TR metin yükleyici), T-010 (D2 a/d/e, Claude çalıştırdı: 3/3 ok). Çalışan: T-004 akış ağacı, T-005 Mermaid/HTML, T-006 etki raporu, T-008 browse leads-to, T-009 explain leads-to.
Sonra: 7 dalın 7'si verify PASS, birleşti; Claude `uw graph` ve etki raporunu bağladı (praven_start: prolog zinciri + gizli CHEAT seçeneğinin eşyaları). DeepSeek 0,21 $. Testler 81/81.
Sıradaki: resmî TR metni browse/explain'e (`tr.rs` hazır, bağlanmadı); `--debug` diyaloglar; modun kendi akış şeması.

## 2026-11-15 · praven_start oyunda doğrulandı, akış şeması fikri (sahibi + Claude)
Sahibi `praven_start`'ı oyunda denedi: karakter yaratma Native gibi geldi, prolog gelmedi, Praven yanında harita (bilgi/baslangic-akisi.md [DENEY]). Sahibinin fikri: ters dizinden olay örgüsü / akış şeması (VISION, ROADMAP); ajan da karar öncesi kullanım verisine bakar (KARARNAMELER). DEVIR durum raporu yeniden yazıldı.
Sıradaki: karakter yaratmayı UW ile değiştirmek (option, if, yeni menü) ya da akış şeması.

## 2026-11-15 · Tur 3: dil + uw build, praven_start uçtan uca (Claude, Opus)
Sözdizimi meclisi (2 koltuk, oybirliği): süslü parantez (KARARNAMELER). `uw_syntax` (yapıştırma dostu, kapanmamış `{` satırıyla), `uw_check` (atlas: op, ref, kit sabiti; öneri; en az değer sayısı), `uw_emit` (D4 biçiminde sarmalayıcı), `uw build` (kitrun + `Modules/<mod>` kurulumu, `.uw-mod` işareti). Atlasa 3056 kit sabiti. `examples/praven_start` derlendi ve kuruldu: Native'den yalnız `menus.txt` farklı. Testler 62/62.
Sıradaki: sahibinin praven_start oyun denemesi; `if`/ifadeler, `override` için başka türler, `uw new`.

## 2026-11-15 · uw browse (TUI) ve okunaklı explain (Claude, Opus)
Sahibi explain çıktısını anlaşılmaz buldu → ortak model (`uw_cli/src/model.rs`: arama dizini, oyundaki ad, ters kullanım dizini), gruplu `explain`, `uw browse` (ratatui). Atlas: diyaloglara kitin `dlga_` kimliği (`conversation.txt`'den) ve metin satırı (2461/2773). Arayüz gerçek terminalde açıldı; tuş testleri TestBackend ile. Testler 44/44.
Sıradaki: sahibinin `uw browse` denemesi; resmî Türkçe metinler (`languages/tr`) aramaya; sözdizimi meclisi.

## 2026-11-15 · Tur 2: uw explain, uw_runtime, D2 b/c, D4 hazır, hooks.toml (Claude, tamamı Opus)
`uw explain` gerçek atlasla çalışıyor (atlasa kitten `ref_tag` eklendi: kod `mnu_`/`mt_` der, ID dosyası `menu_`/`mst_`). `uw_runtime.py` + D2 (b) paylaşılan trigger (21 şablon) ve (c) `ad#n`: 13/13 kontrol, çıktıda yalnız hedef satır değişti. D4: 3 test modu `Modules/uw_sonda_a/b/c`'ye kuruldu, adımlar CHECKUP'ta. `kit-meta/hooks.toml` 49 kanca. Bulgular KNOWLEDGE'da (find_object ilki seçer, hızlı metin kayması). Testler 38/38.
Sıradaki: sahibinin D4 sonucu → `docs/bilgi/`; D2 (a/d/e); sözdizimi meclisi; diyalog kaynak satırları + `uw find`.

## 2026-11-15 · Tur 1: Faz 0 deneyleri ve Rust iskeleti (Claude + DeepSeek)
D1 temiz (29 adım, 0 uyarı, 32 çıktı, belirlenimci), D2 ana testi ve D3'ün tamamı (27 tablo) bayt bayt eşit: "Native + fark" kanıtlandı. Atlas betiği + `uw_atlas`, `uw_diag` (DeepSeek, gözden geçirildi), `uw_kitrun` (Claude; sahibi: çekirdeği Opus yazsın). Bulgu: kit tuple/liste ayırır, atlas korur (KNOWLEDGE). Testler 29/29.
Sıradaki: `uw explain`, D2 alt testleri için `uw_runtime.py`, D4 oyun sondası tarifi CHECKUP'a, kit-meta, sözdizimi meclisi.

## 2026-11-15 · Meclis sonrası: Manus değerlendirmesi, sahibinin cevapları, devir (Claude)
Manus'un meclise cevabı kitte doğrulandı (ID bootstrap boşluğu → iki staging; D3 sırası; ad çakışması, kopyalama sınırı, göç kuralları). Sahibi 4 soruyu cevapladı: built-in yok (`disable native.prologue` kaldırıldı, genel `disable menu …`), oyun sondaları onaylı, önce `base native`, Python 2.7 şimdilik kabul; 5. soru sade dille yeniden soruldu. Kümülatif bilgi tabanı ilkesi KARARNAMELER'e. Kod yok.
**Yeni oturum önce `docs/meclis/DEVIR.md`'yi okur.** Sıradaki: beyin fırtınası (DEVIR §7 gündemi), kod yok.

## 2026-11-15 · Büyük mimari meclisi (Claude moderatör; 1 Opus, 2 Sonnet, 3 Haiku)
4 tur: kanıt (kit + Manus/Perplexity raporları doğrulandı) → iki tasarım → çapraz eleştiri → karar. Karar "Native + fark" (değer düzeyinde yama): Native `module_*.py` değişmeden kalır, UW ince sarmalayıcı üretir; Faz 1'de Native girdisi silinmez. ARCHITECTURE yeniden yazıldı (taslak değil), 10 kalıcı kural KARARNAMELER'e, ROADMAP Faz 0 = D1-D10 deneyleri. Ayrıntı: `docs/arsiv/meclis-yon1-yon2/KARAR.md`. Kod yok.
Sıradaki: sahibinin 5 onayı (SORULAR.md), sonra Faz 0: D1 temiz build → atlas betiği → D2 gidiş-dönüş → D4 oyun sondası.

## 2026-11-15 · Tasarım haftası kapandı, kodlamaya hazır (Claude + sahibi)
Beyin fırtınası 3-4: ad uydurma yasağı ve Native bulma araçları, diyalog kimliği/resmî TR çeviri bulgusu, DeepSeek iş verme kuralları, gözetimsiz döngü kuralları (soru yok, oyun deneyi kuyruğu, bütçe tavanı 15$). AGENTS/DEVELOPMENT yer tutucuları dolduruldu, DEVIR güncellendi. Sıradaki: Faz 0 D1.

## 2026-11-15 · Beyin fırtınası 2. tur (Claude + sahibi)
12 cevap süzülüp VISION'a "(süzüldü)" etiketiyle işlendi; 3 açık soru kapandı. Bilgi tabanı `docs/bilgi/` açıldı (kanıt etiketli); `map.txt` biçimi okundu → yükseklik haritası dönüştürücüsü yapılabilir görünüyor. 6 açık kaynaklı mod `ornek-modlar/`'a yalnız kaynak dosyalarıyla indirildi (yerel). Sözdizimi/paket/diyalog-işaretleme girdileri `MECLIS_GUNDEMI.md` sonunda. Kod yok.

## 2026-11-15 · Keşif ve tasarım beyin fırtınası (Claude + sahibi)
VISION, ROADMAP, ARCHITECTURE (taslak), KARARNAMELER dolduruldu; finalForm = Faz 1 (Rust derleyici, praven_start, "oh be" 5 dakika ölçüsü). Kod yok. Sıradaki: yeni oturumda büyük meclis (`docs/arsiv/MECLIS_GUNDEMI.md` > Meclis talimatı); meclisten önce kod ve otonom döngü yok.

## 2026-11-14 · claudevolution kuruldu
`cv init` iskeleti kurdu: belgeler, `.evrim/config.json`, beceriler. Sıradaki: `init` becerisiyle VISION'ı doldurmak, sonra `durum`.
