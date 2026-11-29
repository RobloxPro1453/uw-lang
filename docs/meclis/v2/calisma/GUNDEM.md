# Büyük Meclis 2 — Evre 0: Gündem (başkan, 2026-11-29 04:3x)

> **Perspektif Anayasası (her koltuğun ilk satırı):** Module System = Assembly, UW = Python. Derleyiciye mekanik kelime
> yok; motor kelimeleri kitten (`kit-meta/easy/ops.json`, atlas); sıfır tavan (1060 işlem, ~94 kanca, 28 tablo); hem
> Native üstü hem sıfırdan dönüşüm. Eski belgeler %100 doğru kabul edilmez: her iddia dosyadan doğrulanır.

## Okunan girdiler (başkan)

`docs/meclis/v2/TASARIM.md`, `docs/meclis/DEVIR.md`, `docs/arsiv/meclis-v1/KARAR.md`, `docs/ROADMAP.md` (A–O), `docs/VISION.md`,
`docs/dil/CORE-v0.md`, `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md`, `docs/CHECKUP.md` (üst), `.evrim/otonom/NOTLAR.md`,
`.evrim/otonom/KARARNAMELER.md` (başlıklar).

## Başkanın ilk gözlemleri (kanıt dalgasına sorulacak)

1. **TEFTİŞ eskimiş görünüyor:** "metin içi ifade hata veriyor" ve "yalnız sayısal `for`" diyor; CORE-v0 §4/§6 ikisinin de
   (D5, dilim 5) yapıldığını söylüyor. Hangisi doğru? (→ ESKI_DENETIM)
2. **İki ön yüz:** `uw_syntax` + `uw_lower` (eski) ile `uw_core` (yeni) yan yana. `dialog … first_meeting`, `area`,
   `mod` satırlı projeler eski ön yüzde. v1'de tek dil mi olacak, eski ne zaman emekli? Bugün hangi özellik yalnız eskide?
3. **CORE-v0 §3 grameri eksik:** `screen`, `menu`, `extend`, `talk/reply`, `new … like`, `global.`, `list[N]`,
   `import`, `on scene_prop…` gramerde yok, yalnız düzyazıda. DIL_V1 tam EBNF'i koddan (`parse.rs`) çıkarmalı.
4. `lower/mod.rs` 3963 satır: tek dosyada her şey. Durum makinesi (`wait`) ve `override` bu dosyaya mı girecek?
5. Metin modeli: "A text is not a number: it can be shown, not stored in a variable" (CORE §6) — B1 bunun tersini
   istiyor; taşıyıcı (string register ömrü) en zor tasarım sorusu.
6. `after` bloğu çevresindeki `let`'leri görmüyor (CORE §4 Time) — `wait`'in yerel değişken taşıma sorusu bununla aynı.
7. Olay modeli: `on mission.*` "her görevde oyuncu varsa" çalışıyor — koşullu sistem (C) tam da bu varsayılanı kırar.

## Temalar (Evre 1: her tema bir Sonnet kanıt ajanı)

Her ajan dört başlık yazar: **(a) bugün gerçekte ne var** (dosya:satır), **(b) belgede söylenip kodda olmayan**,
**(c) kodda olup yanlış/yarım olan**, **(d) derlemde (17 mod + `ornek-modlar/` + `docs/bilgi/maden/`) en az 3 örnek**.
Çıktı: `calisma/E1/<no>-<ad>.md` (≤200 satır), dönüş ≤30 satır.

| # | Tema | Sorular | Kanıt kaynakları |
|---|---|---|---|
| 1 | Sözdizimi / ayrıştırıcı | Gerçek gramer nedir (her `item`/`stmt`)? CORE §3 ile fark? Hata kurtarma? Anahtar kelime listesi gerçek mi? | `crates/uw_core/src/{lex,parse,ast}.rs`, CORE-v0 §2–3 |
| 2 | Tür/değer/ifade, sabit nokta | Türler nerede çıkarılıyor? ×1000 sınırları, `Scaled::Engine`, yes/no, nesne id, metin, konum; tür hatası nerede eksik? | `lower/mod.rs` (`expr_kind`, `call_kind`, `getter_kind`, `arith`), `cekirdek/KARAR.md` |
| 3 | Olay/tetik/kanca/zaman | `on`, `every`, `after`, `while`, dağıtıcılar; hangi `ti_*`/`game_*` gerçekten bağlı? `wait` için zemin? | `lower/time.rs`, `lower/mod.rs` `on_item`, `kit-meta/hooks.toml`, kit `header_triggers.py` |
| 4 | 28 tablo ve kayıt şemaları | `kit-meta/records/*.toml` kaç tablo, alanlar tam mı; `new … like` hangi tablolarda çalışıyor; `uw_check` | `kit-meta/records`, `crates/uw_check`, `lower/mod.rs` new |
| 5 | Native ezme/birleştirme/staging | `extend menu`, `on menu.X.enter`, `talk` nasıl Native'e ekleniyor; staging zinciri; `override` için zemin; parmak izi | `crates/uw_cli/src/{core_build,build,build_project}.rs`, `crates/uw_kitrun`, `crates/uw_emit` |
| 6 | Decomp + `uw view` | 9035/85308 nasıl ölçülüyor; gidiş-dönüş testi; F adımları gerçekçi mi | `crates/uw_decomp`, `uw_core/src/view.rs`, `uw_cli/src/view.rs` |
| 7 | Kapsam iddiası | 1013/1060 "ulaşılabilir" gerçekten yazılabilir mi? 5 rastgele işlemi elle dene (derle); kalan 47 | `uw_cli/src/coverage.rs`, `lower/kit.rs`, `kit-meta/easy/ops.json` |
| 8 | Sunumlar/UI | `screen`, `ui.*`, HUD, overlay; std/ui.uw; eksik overlay işlemleri | `lower/ui.rs`, `std/ui.uw`, `examples/alex/features/*` |
| 9 | Menü/diyalog | `menu`, `extend`, `talk/reply`, eski `dialog` (uw_syntax); diyalog durumları, `first_meeting` | `lower/mod.rs` menü/talk, `uw_syntax`/`uw_lower`, `kit-meta/records/{menus,dialogs}.toml` |
| 10 | Savaş: görev şablonu/ajan/takım | mission template tanımı, ajan olayları, takım, giriş noktası; derlemde nasıl | `kit-meta/records/mission_templates.toml`, `maden/battle-triggers.md` |
| 11 | Kayıt (save), slot, veri yapıları | `slots.lock`, `variables.lock`, `quick_strings.lock`, liste blokları, metin yazmaçları; save'i bozan ne | `uw_core/src/slots.rs`, `core_build.rs`, `maden/data-modeling.md` |
| 12 | Araçlar | CLI komutları (gerçekten çalışan), hata mesajı kalitesi, VS Code, log; `uw explain/find/graph` | `crates/uw_cli/src/*`, `crates/uw_diag`, `editors/` (varsa) |
| 13 | 17 mod derlemi | Gerçek modların dilde karşılığı olmayan ihtiyaçları (en az 10, her biri dosya:satır) | `warband-opensource-mods/MOD-INDEX.md`, `mods/*`, `ornek-modlar/*`, `docs/bilgi/maden/*` |
| 14 | Saha sonuçları ve sınavlar | CHECKUP oyun sonuçları, Qwen bulguları, `examples/*` sınavları: hangisi derleniyor (komutla), hangisi oyunda | `docs/CHECKUP.md`, `examples/*`, `docs/KNOWLEDGE.md`, `cargo test` |

## Koltuklar (Evre 2) ve çapraz sorgu çemberi (Evre 3)

1 Dil mimarı · 2 Derleyici mühendisi · 3 Motor uzmanı · 4 Sıfırdan dönüşüm modcusu · 5 Native üstü küçük mod yazan
sahibi · 6 Risk/veri kaybı · 7 Kırmızı takım (Anayasa avcısı) · 8 Sınav tasarımcısı. Çember: k → k+1, k+2 (mod 8).

## Açık büyük sorular (masalara aday)

- **M1 `wait` / zamanda akan kod:** durum makinesi mi, nereye yazılır, yerel değişken, iptal, kayıt.
- **M2 Koşullu sistem / etkinlik:** `when` bloğu mu, modül etkinliği mi, örneğe bağlı dinleyici mi.
- **M3 Native ezme:** `override`/`wrap`/`disable` biçimi, parmak izi, kararlı ad (adsız diyalog satırları!).
- **M4 Tür ve değer modeli:** metin değişkeni, `class`, demet, konum değeri, canlı değer.
- **M5 Durak sırası ve eski ön yüzün emekliliği.**
- **M6 Kayıt uyumu (`.lock` ailesi, `wait` durumu, ezilen kayıtların id'si).**
