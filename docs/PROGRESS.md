# İlerleme

En üstte en yeni. Kayıt başına **en çok 5 satır**: ne yapıldı, ne bulundu, nerede takıldı, nasıl doğrulandı, sıradaki ne. Ayrıntıyı tekrarlamayın; ilgili belgeye yönlendirin. Kayıt silinmez; 10 kaydı geçince eski aylar `docs/arsiv/progress-<yıl>-<ay>.md`'ye taşınır (2026-11: `docs/arsiv/progress-2026-11.md`), kalıcı bilgi `docs/KNOWLEDGE.md`'ye.

> Kayıtlar tarihçedir; güncel ölçüler `docs/ROADMAP.md` ve `docs/meclis/DEVIR.md`'de.

## 2026-12-07 · fork'un 8 düzeltmesi alındı; `wait` blokların içinde (D3k.1)
cany38'in fork'undan iki commit (2. dalga CodeRabbit'in 8 major'ı, Python 2.7'siz test). Akış gövdesi artık durum grafiği: `if`/`for`/`while` içinde `wait`, `break`/`continue`/`return`; `list[N] of number`.
Doğrulama: `cargo test --workspace` 949 geçti 0 hata; üretilen işlemler testte çalıştırıldı; `wait_probe` gerçek kitle derlendi, oyunda denenmedi. Sıradaki: Gemini'nin dalını denetleyip birleştirmek.

## 2026-12-06 akşam (2. dalga) · L3k tuzak notları her yolda, E10 metin kanalları, betikte when, E8k kilit tüm kayıtlarda
`build`/`check`/`log`/VS Code hover'da kit tuzak notu; `override -> text`/`reg0`, `override script/menu when c`; `native.lock` bütün-kayıt override'ı ve açılış bloğu değişen menüleri kilitliyor. **Davranış:** override'ın türsüz sayı parametresi artık ×1000.
Doğrulama: `cargo test --workspace` 923 geçti 0 hata geçti. Kalan: E11k (seçenek/diyalog koşulu, `ad#n`, tetik), oyun denemeleri (CHECKUP).

## 2026-12-06 akşam · paralel alt ajan turu: explain anlam/tuzak, E11 override, E8 native.lock, belge temizliği
`uw explain <ad>` kit anlam/tuzak notlarını gösteriyor (`anlam.rs`; hata çıktısına "note: kit trap"); E11: `override` menü, seçenek, diyalog satırı, kayıt (atlas doğrulamalı); E8: `native.lock` `uw build`'e bağlandı (`native_guard.rs`, `--relock`).
Belge: README yeniden tasarım, ROADMAP/CHECKUP/PROGRESS arşivlendi, `crates/uw_start` arşive, DERSLER 51→26, KARARNAMELER ETKİN ÖZET.
Doğrulama: `cargo test --workspace` 906 geçti 0 hata geçti. Kalan: E11k, E8k, L3k (ROADMAP); menü probu CHECKUP'ta, diyalog oyunda denenmedi.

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
