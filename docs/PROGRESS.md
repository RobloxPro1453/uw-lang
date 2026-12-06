# İlerleme

En üstte en yeni. Kayıt başına **en çok 5 satır**: ne yapıldı, ne bulundu, nerede takıldı, nasıl doğrulandı, sıradaki ne. Ayrıntıyı tekrarlamayın; ilgili belgeye yönlendirin. Kayıt silinmez; 30 kaydı geçince eskiler tek paragrafa özetlenir, kalıcı bilgi `docs/KNOWLEDGE.md`'ye taşınır.

> Kayıtlar tarihçedir; güncel ölçüler `docs/ROADMAP.md` ve `docs/meclis/DEVIR.md`'de.

<!-- Biçim (bu yorum şablondur, silmeyin):
## 2026-11-28 · D5 metin içi değer (Claude, kodu yalnız Claude yazıyor)
`"Altın: {gold}"`: sayılar derleyicinin `reg52..reg59` yazmaçlarından (Native'de kullanılmıyor, kitte tarandı) tam birim, metin sabitleri satır içi, metin yazmaçları `{sN}` olarak; yazmaçlar derleme boyunca döner, 8'den çok sayı hatadır. HUD etiketi değer içerirse açılışta dolu, her karede `overlay_set_text` ile yenilenir. Dile eklenen kelime: yok (yalnız genel `{…}` olanağı açıldı).
Doğrulama: çalışma alanı 575 test geçti 0 hata (+7); Alex kopyası canlı etiketle kitten 32 dosya çıktı (`"@Stamina: {reg52}"`). Oyunda deneme CHECKUP'ta.
Ek (aynı gün): kitin 29 `str_store_*` işlemi kitin adıyla metin değeri (`text.store_date(24)`) ve genel eşleme `str_store_<şey>_name` → `<şey>.name` okuyucusu (`{troop.player.name}`); metni sayı gibi kullanmak artık derleme hatası (sessizce toplanıyordu). Ölçü: `uw coverage` core erişilebilir işlem **901 → 927/1060 (%87,5)**, `lowered 542/542`; çalışma alanı 578 test geçti 0 hata. Dile eklenen kelime: yok (kitin adları + genel getter/setter eşlemesi).
Sıradaki: koleksiyon `for` döngüleri (`for a in mission.agents`).
## 2026-11-21 akşam · YÖN-3 dil katmanı kararı + çekirdek başlangıcı (Claude + DeepSeek)
Dil meclisi (D1-D4): üç kat tek dil, %88,7 işlem kitten otomatik kolay ada; kör sınav 8 mekanik, özelliğe özel yama 0. Sahibinin esneklik ilkesi (§2b: genel fiiller, main.uw, tam özellikli UI). `uw_core` (dil tanımı + AST), `uw_start` (game_start yorumlayıcısı), `uw coverage` (genel %3,8), 27 tabloda override/like, hardwired listesi birleşti; testler 475 geçti 0 hata. DeepSeek bugün ~$1,5.
Sıradaki: DEVIR en üstteki plan (T-132..T-137 → Alex oyun denemesi).
## 2026-11-21 · YÖN-3 meclisi + dallar birleşti (Claude)
T-116 (lord satırı) ve opencode oturumundan T-117 (etki raporu) + T-118 (override alanı) birleşti; doğrulama: testler 450 geçti 0 hata, `uw new --check` 12815/12815, `build-project --compare-native` 32/32; push edildi.
4 koltuklu meclis (mimar, kanıtçı, avukat, ölçümcü) opencode taslağını denetledi: elle "yapı zinciri" reddedildi, yerine game_start kuru yorumlayıcı + snapshot; override bugün 2/27 tablo; gerçek kapsama tahmini gümüş %8-12. Karar `docs/arsiv/meclis-yon3/KARAR.md`.
Sıradaki: Y3-P0 `uw coverage`, Y3-P1 genel katkı (27 tablo), Y3-P2 yorumlayıcı.
## 2026-01-15 14:30 · kısa başlık (kim: Claude / otonom / sahibi)
Ne yapıldı (commit kısa kimliği). Ne bulundu. Doğrulama: "testler 42/42" gibi komut çıktısından. Sıradaki: ...
-->

## 2026-12-06 öğleden sonra · E durağı başladı: `override`, kanca cevabı, okuyucular, kilit, A2.2 kapandı (Claude + 3 alt ajan)
Oyunla kanıtlı: yaratmasız başlangıç (menü 0 → harita + C kancası 1 + kendi `screen`), `on game.X`, kitte olmayan motor kancaları (C, ok atma), `override` sarma ve kanca cevabı (ücret). Oyun denemesi 3 derleyici hatası yakaladı (×1000 reg0, tür bölmesi, `when` atlaması) → düzeldi.
Dil: `override script.x {…}` / `when false` / `native()` sarma / `-> number` kanca cevabı; 25 yeni kit okuyucusu (alt ajan: 7/32 → 32/32); `native_lock.rs` + `uw_runtime` parmak izi (alt ajan, derlemeye bağlı değil); krallık aralığı araştırması (alt ajan).
Doğrulama: `cargo test --workspace` 903 geçti 0 hata; CodeRabbit 1 major + 1 minor düzeldi. Sıradaki: E11 (menü/diyalog/kayıt override), E8 bağlama, ücret 3. deneme sonucu.

## 2026-12-06 · `on game.<hook>` bütün motor kancaları + dinleyici koşulu hatası (Claude, otonom çevrim)
Yeni derleyici yalnız `on game.start`'ı tanıyordu; artık 49 kit kancasının hepsi (`hooks.toml`) ve motorun kitte olmayan 6 kancası (`kit-meta/engine_hooks.toml`, adlar `rgl_log.txt`'den, ör. `game.character_screen_requested`) yazılabiliyor. Dile eklenen kelime yok: kanca adları veriden.
Bulunan hata: `on game.start when …` / `on menu.X.enter when …` tutmayınca sonraki dinleyiciler sessizce atlanıyordu → her dinleyici kendi `try` bloğunda.
Doğrulama: `cargo test --workspace` 886 geçti 0 hata (+7 `game_hooks.rs`); `examples/probes/hook_probe` kitle derlendi, `scripts.txt`'de `game_character_screen_requested` var. Oyun denemesi CHECKUP'ta (C tuşu).
Sıradaki: oyun sonucu gelince C kancasıyla karakter yaratmasız başlangıç deneyi (A2.2); E10 kalanı `override script.game_X -> T`.

## 2026-12-06 gece · alt ajan turu: B2.3, C3.3, C1.2k–C1.5, D1–D4 kısmi, A2.1 (Claude + 5 alt ajan)
Metin listeleri ve nesne başına metin (B2.3), `class` text/list/pos alanları + büyüme E8 (C3.3), modül yolu adları + `[modules]` kilidi + `uw rename module` + `std/` (C1), `wait`/`start`/flow temeli (D1–D4 kısmi), A2.1 araştırması (yaratma bitti koşulu kitte/modlarda yok, 6 oyun deneyi).
Doğrulama: `cargo test --workspace --no-fail-fast` 878 geçti; tek kırmızı `kit_identity` = sahibinin commit'siz alex/steve dosyaları. CodeRabbit: 4 dal + birleşik inceleme; kalan ertelenenler CHECKUP'ta.
Sıradaki: C3.2k (`f4fc119` eski tabanda, class.rs çakışması: yeniden yap), B2.3k/C3.3k, D1k–D4k + D5–D10, A2 oyun deneyleri.

## 2026-12-06 · C3.3 kısmi: class içinde `pos` alanı (Claude, otonom tek çevrim)
`class Spot max 4 { home: pos }`: 4 sütun, kurucu/atama/okuma/eksen, `none` korumalı; metin alanı B2.3'ü bekliyor (hata söylüyor).
Doğrulama: `cargo test --workspace` yeşil; tek kırmızı `kit_identity` = sahibinin commit'siz alex/steve dosyaları (DEVIR). Golden `class_pos`.
Sıradaki: CodeRabbit borcu sonucu, C3.3 liste alanı, B2.3 kalıcı metin (sonra metin alanı), C1.2k, D.

## 2026-12-05 akşam · /goal turu: fonksiyonlar, `when`, `class`, `lib/`, bölme (Claude, 4 oturum)
Dil: B3.3–B3.5 (türlü/varsayılan/adlı argüman, `-> bool`, `inline fn`), B2.4 liste parametresi, B1.3 `true`=1000, C2.1 `when` blokları,
C2.4 `every frame`, B3.2 `while` uyarısı, C1 `lib/` + `uw fix imports` + döngüsel import hatası, C3.1–C3.2 `class` (`lower/class.rs`).
Derleyici: B0.1/B0.2 altın ağ (52 vaka) + kit özdeşliği, B0.3 `lower/mod.rs` 5600 → 1403 satır (16 dosya, çıktı aynı). Bulunan: `true`(1) ile
koşul değeri (1000) uyuşmuyordu; `call.script(sayı)` kiti çökertiyordu. Doğrulama: çalışma alanı 816 test geçti 0 hata; CodeRabbit 3 tur (kalan küçükler CHECKUP).
Sıradaki: C3.3 (`text/pos` alanlar), C1.2 (`import … as`), B2.1 metin değerleri, D (`wait`).

## 2026-12-05 · A1.3 `uw log` + A1.4 `log_probe` (Claude)
`uw log` oyunun `rgl_log.txt` betik hatalarını `.uw` dosya:satırına çevirir (A1.2 biçimi); derleme her `fn` betiğinin işlem başına UW satırını `sourcemap.json`'a yazar. Biçim mod korpusundan (`At script: X. SCRIPT ERROR ON OPCODE N: …; LINE NO: M:`), `LINE NO` 0/1 tabanı belirsiz → opcode ile seçilir (KNOWLEDGE). `examples/log_probe` bilerek hatalı; CHECKUP'ta sahibine tek adım.
Bulunan: `call.script(<sayı>)` kiti çökertiyor (CHECKUP); alanı olmayan projenin 2. derlemesi `slots.lock` yok diye reddediliyordu (düzeltildi).
Doğrulama: çalışma alanı 758 test geçti, 0 hata; CodeRabbit 1 major + 3 minor, hepsi düzeltildi (`At script:` kaydı hatadan sonra gelir). Sıradaki: sahibinin gerçek `rgl_log.txt`'i → fixture; sonra S3 meclisi / B kalanları.
## 2026-12-05 · Üç dil dalı birleşti: B3.1 döngüler, B3.7 işleçler, B3.8 toplama, B2.7 demet (Claude)
`while … max N`, `break`/`continue`, `% & | ^ << >>`, `count/any/all/sum/min/max`, `return (a, b)` / `let (a, b)` / `t.0` master'da. Birleştirme 2 anlam hatası çıkardı (aggregate yeni `for_head` imzası; `while` içindeki demet dönüşü görünmüyordu), testle düzeltildi.
CodeRabbit (birleşik, `af88dda..`): 1 critical (yanlış alarm, derleniyor) + 10 major; gerçek olanlar düzeltildi (`sum - 1` çıkarma kalır; iç demet dış demeti ezmez/ödünç almaz), kalanlar CHECKUP'ta. Doğrulama: çalışma alanı 751 test geçti 0 hata; kılavuz örneği derleniyor.
Sahibi: tek fren 5 saatlik limit (`cv guard` haftalık freni durdurmaz). Sıradaki: A1.3/A1.4 `uw log`, S3 meclisi, B'nin kalanları.
## 2026-12-05 · A1.1 `--debug` + A1.2 hata biçimi (Claude)
A1.2: çekirdek hataları `dosya:satır:sütun`, kaynak satırı, `^^^` ve ayrı `help:` önerileriyle (`core_build::Problem`, `uw_diag`); `uw check --json` gerçek sütun verir. A1.1: `uw build --debug` her `when`'i `and`/`or` parçalarına ayırıp oyunda `yes`/`NO` (+ sol değer) basar; olaylar 2 sn kısıtlı, yan etkili `fn` parçalanmaz.
CodeRabbit: A1.2'de 1 major (hata başına dosya kopyası → `Arc<str>`) + 1 minor (çok satırlı bitiş sütunu) düzeltildi. Doğrulama: çalışma alanı 696 test geçti 0 hata; company kopyası `--debug` ile kitten 32 dosya çıktı (130 hata ayıklama satırı).
Sahibi: 3. tur sonuçları CHECKUP'ta; 3 mikro hata ertelendi; Free Company test modu, amiral gemisi ekonomi modu (VISION). Sıradaki: A1.3/A1.4 (`uw log`), S3 meclisi.
## 2026-12-02 öğleden sonra · A0 tamam + Free Company 2. tur düzeltmeleri + Stop S1/S2 (Antigravity, gözetimsiz)
A0.1–A0.11 bitti (Native slot/yazmaç/olay/hardwired verisi, `--relock-native`, R15, `cooldown` silindi); CodeRabbit A0'da 2 major buldu (yazı yazmacı taşması, boş kit taraması) → düzeltildi, `--fresh` doğrulaması `blockingFindings: 0`. Free Company #1–#7 düzeldi, CodeRabbit'in bulduğu harita-menüsü bayrağı da kapandı. S1 (113 satır) + S2 (10 mekanik) dolduruldu, ROADMAP S1/S2 `[x]`.
Sıradaki: S3 sadeleştirme meclisi (`S3_GUNDEM.md` G1–G9), Free Company 3. oyun turu (`CHECKUP.md`), A0-1 oyun sınavı.

## 2026-12-02 · Sıfır-Rust `v0.1.0` Windows sürümü + esnek CodeRabbit yapılandırması (Antigravity)
`uw setup` (resmî TaleWorlds Module System 1.171 otomatik indir/SHA-256 doğrula/güvenli aç/`atlas.json` üret), gömülü 27 şema + `lib/core.uw`, mod/features içinden çıplak `uw build`/`uw check`, Steam VDF/Registry/GOG bulucu ve `.github/workflows/release.yml` (`uw-v0.1.0-windows-x64.zip` statik CRT + taşınabilir Python 2.7.18 + `uw-v0.1.0-examples-compiled.zip` + Discord duyurusu) eklendi.
`.coderabbit.yaml` yaşayan mimari/tasarım belgelerini bağlam olarak açık bırakıp ucu açık ilkelere gevşetildi; CodeRabbit evrimsel dersleri `.evrim/otonom/DERSLER.md` ve `KARARNAMELER.md`'ye işlendi.
Doğrulama: `cargo test --workspace` 672 geçti 0 hata (1 yok sayılan); temiz oda testinde `uw setup` otomatik indirme/SHA-256/atlas + `examples/company` (32 `.txt`) + mod içinden çıplak `uw build` `examples/alex` (32 `.txt`) + `features/` içinden çıplak `uw check` yeşil.
Sıradaki: derleyici geliştirme — ROADMAP S durağı (veya A0 / Free Company 2. tur bulguları).

## 2026-12-02 · CodeRabbit CLI kalıcı kurulum + ilk raporun 18 bulgusu ve doğrulaması (Antigravity)
`before-coderabbit` etiketi alındı; `.coderabbit.yaml` (kod odaklı, `.md`/belge/fixture/kit-meta hariç) ve otomatik ajan denetim/karar sistemi (`AGENTS.md`, `KARARNAMELER.md`, `DEVELOPMENT.md`, `WORKER.md`) eklendi.
`_yerel/coderabbit-rapor.md` içindeki 18 bulgunun tamamı (`uw_core` bellek/kilit/yazmaç/`pos63`/karşılaştırma/erişilebilirlik/aspects.toml, `uw_kitrun`, `self_update`, `examples/company`, `py/describe.py` CWE-201, `py/anlam_check.py`, `loop.md`/`otonom`) düzeltildi ve yeni testler eklendi.
Doğrulama: `cargo test --workspace` 666 geçti 0 hata; `examples/company` ve `examples/alex` gerçek kitle derlendi; Python güvenlik testleri yeşil; CodeRabbit `--fresh --gate major` doğrulaması `exit 0` (`blockingFindings: 0`, kalan tek `minor` de düzeltildi).
Sıradaki: ROADMAP S durağı (veya CHECKUP Free Company 2. tur bulguları).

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
