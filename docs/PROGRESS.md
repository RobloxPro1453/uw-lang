# İlerleme

En üstte en yeni. Kayıt başına **en çok 5 satır**: ne yapıldı, ne bulundu, nerede takıldı, nasıl doğrulandı, sıradaki ne. Ayrıntıyı tekrarlamayın; ilgili belgeye yönlendirin. Kayıt silinmez; 10 kaydı geçince eski aylar `docs/arsiv/progress-<yıl>-<ay>.md`'ye taşınır (2026-11: `docs/arsiv/progress-2026-11.md`; 2026-12 başı: `docs/arsiv/progress-2026-12.md`), kalıcı bilgi `docs/KNOWLEDGE.md`'ye.

> Kayıtlar tarihçedir; güncel ölçüler `docs/ROADMAP.md` ve `docs/meclis/DEVIR.md`'de.

## 2026-12-08 · Wave 1B ve 2B: borçlar kapandı, `uw rename` güvenli
- 1B 11/11: olay/renk, `--debug`, `menu.camp#x`, atlas-kit kontrolü, atomik+kilitli `uw rename`, ayrıştırıcı kenarları, iç içe `when`, `uw_decomp` elle incelemesi (`9c57a26`, `fcd9d8c`, `4076b58`, `103cd1d`, `5eaa4b1`).
- 2B: `uw_sim` senaryo/kenar testleri + sim_core 48 (LCG 200+224); toplam `cargo test --workspace` **1205 geçti, 0 hata** (kitsiz doğrulandı). CodeRabbit CLI yok, kapı elle incelemeyle karşılandı.
- Yan bulgu: `uw setup` atlas'a staging yolu yazıyordu; gerçek kit hash'i yazıldı (`098088c`). `S0` oyun deneyi açık/risk kayıtlı; Wave 3 açık onay bekliyor.
- Kayıt: `docs/meclis/DEVIR.md` baştan yazıldı. GitHub'a gönderim yayın onayı bekliyor.
Wave 0: `make-progress.ps1` Türkçe Windows'ta `I` durağını da sayıyor (`-cmatch`); v1 %22.3, çekirdek %54.4.
1A: `-> number` fonksiyonları ve kanca cevapları her yolda değer döndürüyor; inline biçim testi eklendi. 1B (CHECKUP borçları) yapılmadı.
Wave 2: `crates/uw_sim` (75+ işlem) + `sim_core` (4 test, 60 LCG); 2B (20+ senaryo, ≥200 LCG) açık. Deney S0 bu makinede kit/Warband olmadığı için yapılamıyor; risk kayıtlı.
Doğrulama: `cargo test --workspace` 1050 geçti, 0 hata. Kit/atlas testleri bu çalışma kopyasında koşmadı (gerçek kit ve atlas yok; ilgili testler skipped). Gemini artık yok; G3.5/G4/G5 ana sohbette.

## 2026-12-07 · küçük kalanlar tek pakette: 10 madde kapandı, ölçü düzeldi
Kapanan: A2.3, B0.8, B1.3k, B2.2, B2.5k, B3.9, C3.3k, D2k, E3, E7 (ayrıntı ROADMAP'te maddelerin yanında). Gemini'ye ayrılan maddelere girilmedi.
Ölçü: D6–D10 ve L1–L9 kutusuzdu, sayılmıyordu (L tek kutuyla "%100 iddia" görünüyordu); kutu kondu. Çekirdek testli %45,8 → %53,4, v1 %18,8 → %21,9 (eski sayımla %56,7 ve %23,3 olurdu).
Doğrulama: `cargo test --workspace` 1034 geçti, 0 hata; `values_kit.rs` gerçek kitle derledi; oyunda denenmedi. Sıradaki: D kalanları (D3k–D5k), B0.7 `uw_sim`.
Ardından: README yeniden tasarlandı (örnekleri `guide_examples.rs` derler); sürüm 0.2.0 yayınlandı, yayındaki paket indirilip denendi (1035 test, 0 hata).

## 2026-12-07 · büyük birleştirme: `wait f()`, Gemini'nin turu, C3.2k, tüccar modu
Ayrık duran dört iş master'da: akış içinden akış bekleme ve değer alma; 27 tabloda `override`, iki cevaplı kancalar, seçenek/diyalog/tetik kilidi, `uw view`, 304/306 okuyucu, `ui_probe` (Gemini G1–G3); `--debug` sınıf uyarıları; `examples/merchant`.
İki kez çözülmüş G1'de Gemini'ninki kaldı. Denetimde bulunan: metinli demette (`return ("a", f("b"))`) sayının çağrısı metni eziyordu, düzeldi.
Doğrulama: `cargo test --workspace` 1026 geçti, 0 hata; `wait_probe`, `ui_probe`, `company`, `merchant` gerçek kitle derlendi; yeni parçalar oyunda denenmedi (`ui_probe` açıldı, düzeni kötü: CHECKUP).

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
