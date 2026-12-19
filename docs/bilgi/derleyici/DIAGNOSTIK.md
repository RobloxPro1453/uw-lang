# Diyagnostik kütüphanesi kararı (L05)

> **Tarih:** 2026-12-19. **Görev:** L05 [A] — diyagnostik kütüphanesi araştırması; kod yazılmadı, yalnız bu belge ve `docs/HARITA.md` satırı.
> **Kapsam:** ariadne, annotate-snippets, miette, codespan-reporting adayları; bugünkü `uw_diag` çıktısıyla karşılaştırma, geçiş maliyeti ve riskler.
> **Yöntem:** Klonlar `_yerel/acikkaynakarastirma/repolar/{ariadne,annotate-snippets-rs,miette,codespan}/` içinden okundu; raporlar `docs/acikkaynakarastirma/repolar/{ariadne,miette,codespan,annotate-snippets-rs}.md` ve sentez `docs/acikkaynakarastirma/ozet_derleyici.md` kullanıldı. Adaylar **derlenmedi/çalıştırılmadı**; `cargo` yalnız belge haritası testi için koşturuldu. Gerçek çıktı örnekleri mevcut `target/debug/uw.exe` (`uw 0.3.1`) ile geçici klasörlerde alındı; `docs/KNOWLEDGE.md` içinde bu konuya doğrudan giren örnek bulunamadı (yalnız satır 118'de alakasız bir "unknown name" geçiyor).
> **Kanıt kuralı:** Her hüküm `dosya:satır` kanıtına veya ada geçen rapora dayanır; doğrulanamayan §7'de "doğrulanamadı" diye yazılıdır.
> **Lisans kuralı (UW = PolyForm-Noncommercial-1.0.0):** MIT/Apache-2.0/BSD/zlib kodu **atıfla alınabilir**; GPL/AGPL/LGPL/lisanssız kod kopyalanmaz. Dört adayın dördü de izin verici lisanstadır (aşağıda kanıtlı); yine de bu belge kod kopyalamaz, yalnız bağımlılık/atıf veya fikir önerir.

## 0. Karar önerisi (özet — karar Claude'da)

1. **Çekirdek `uw_diag` değişmez:** sıfır bağımlılıklı kalır, varsayılan `Diagnostic::render` çıktısı bayt-aynı korunur. Dış kütüphane bağımlılığı **bugün eklenmez**; dört aday da tasarım/çıktı referansıdır.
2. **Zengin (renkli/çok etiketli/erişilebilir) CLI çıktısı istenirse tek aday `annotate-snippets = "=0.12.18"`** (MIT OR Apache-2.0): aktif `rust-lang` bakımı (son commit 2026-12-08), `Patch` ile `-`/`+` düzeltme satırları, `no_graphics` (ekran okuyucu/Braille), `short_message`, güvenilmeyen kaynak temizliği (`normalize_untrusted_str`), ASCII/Unicode dekor, `no_std + alloc`. Yalnız `uw_cli` içinde opsiyonel `rich-diag` özelliği arkasında; varsayılan `uw check`/golden metni değişmeden. Önce 4–5 gerçek tanıyla küçük prototip + snapshot + "varsayılan bayt-aynı" kanıtı; belirgin fayda yoksa bağımlılık eklenmez.
3. **codespan-reporting yedek/hafif seçenek:** en az bağımlılık (`unicode-width`, opsiyonel `termcolor`), Rich/Medium/Short + ASCII, 92 snapshot; ancak `Patch` diff'i, `no_graphics`/ekran okuyucu modu ve kaynak temizliği yok, son commit daha eski (2026-02-28).
4. **miette bağımlılık olarak önerilmez:** `std::error::Error` tabanlı trait + derive modeli bizim düz veri yapımıza çeviri ister; `fancy`/`backtrace`/`supports-*`/`textwrap` gibi ağır opsiyonel bağımlılıklar getirir. Ekran okuyucu ihtiyacı annotate-snippets'in `no_graphics`'iyle daha hafif karşılanır. Yalnız çok etiketli şema / tema fikri referans olarak kalır.
5. **ariadne bağımlılık olarak reddedilir:** GitHub deposu arşivli/Codeberg'e taşınmış (güncel Codeberg durumu doğrulanamadı), çıktı yerleşimi açıkça semver dışı (`README.md:103-106`), 4 bağımlılık getirir. En fazla etiket önceliği/yerleşim sezgileri için fikir referansıdır.
6. **Kütüphaneden bağımsız çekirdek iyileştirmeleri (sıfır bağımlılık):** gerçek çok satırlı span devam çizgisi, sekme genişletme, kontrol/bidi karakter temizliği, ikincil etiket için isteğe bağlı model (çok dosyalı `slots.lock` çakışması gibi). Bunlar `uw_diag` içinde kendi kodumuzla yapılır; kapsam kararı ayrı iştir.

## 1. Bugünkü durum (kanıt)

| Konu | Bugün | Kanıt |
|---|---|---|
| `uw_diag` | 708 fiziksel satır, **15 `#[test]`**, **sıfır bağımlılık** (en dipte yaprak crate) | `crates/uw_diag/src/lib.rs` (`rg -c "#[test]"` = 15); `crates/uw_diag/Cargo.toml` `[dependencies]` boş; `crates/uw_diag/README.md:5` "Depends on: nothing"; `crates/uw_core/src/error.rs:12-16` |
| Tanı modeli | `Diagnostic { code, message, span, notes, help }` — **tek birincil `Span { start, end }`**, ikincil etiket/çok dosya/kaynak kimliği yok | `crates/uw_diag/src/lib.rs:29-32, 154-160` |
| Şiddet | Yalnız `Error` / `Warning`; şiddet koddan katalogla türetilir | `lib.rs:128-132, 385-390` |
| Çizim (`render`) | `error[E0302]: …` + `--> ad:satır:kolon` + cetvel + tek kaynak satırı + `^` dizisi + `= help:` (yardımın her satırı için bir) + `= note:`; renk, terminal genişliği, Unicode genişlik, sekme açma yok | `lib.rs:172-228` |
| Çok satırlı span | Gerçek ok/çerçeve yok: başlangıç satırındaki metnin sonuna kadar `^` basar, sonraki satırları çizmez | `lib.rs:199-207` |
| Satır/kolon | Kolon = karakter sayısı; CRLF'in `\r`'ı kolon sayılmaz; tek geçişte baş/bitiş + satır metni | `lib.rs:49-73, 80-120` |
| "Did you mean" | Damerau-Levenshtein `suggest` → `unknown_name` içinde `help: did you mean '…'?` | `lib.rs:394-419, 454-466` |
| Golden sözleşmesi | Tanılar `== diagnostics` altında `uw_diag` çerçevesiyle dump edilir ve metin bayt-özdeş beklenir; 20 `error_*` dahil 339 vaka (+ `common` klasörü = 340 dizin) | `crates/uw_core/tests/golden.rs:13-24`; dizin sayımı (`Get-ChildItem`) |
| `uw check --json` | Nesne başına `file, line, column, end_line, end_column, severity, code, message, help` + sonda `summary` | `crates/uw_cli/src/check.rs:19-28, 191-233, 567+` |
| LSP | `diag_to_json` yalnız `range, severity, source, message`, varsa `code`; `relatedInformation`/`tags` yok | `crates/uw_cli/src/lsp.rs:1523-1538` |
| `uw build` çizimi | `Problem::render`: span + metin varsa `uw_diag::Diagnostic` çağırır (kodı yoksa `error:`), yoksa elle `--> dosya:satır` + `= help:` | `crates/uw_cli/src/core_build.rs:626-652` |
| Ek not katmanı | `anlam::TrapNotes` (kit tuzak notları) çizilmiş metnin sonuna `= note:` ekler; yani notlar zaten `uw_diag` dışından eklenen bir katman | `crates/uw_cli/src/anlam.rs:290-323` |

## 2. Bugünkü gerçek çıktılar (yan yana karşılaştırmanın sol sütunu)

Aşağıdakiler bu oturumda `target/debug/uw.exe check <geçici klasör>` ile alınmış gerçek çıktılardır (yollar kısaltıldı; ikili bu görev için yeniden derlenmedi). Adayların birebir çıktısı **alınmadı** (derlenmediler); §3'te yalnız kendi test/README snapshot'larından alıntı vardır.

**(A) İki hata birlikte — kodsuz lowering hatası + kodlu tip hatası** (`fn main` içeren core klasör):

```text
error: unknown name 'praven'
 --> main.uw:2:13
  |
2 |     let a = praven + 1
  |             ^^^^^^
  |
error[E0302]: arithmetic needs numbers: number and text
 --> main.uw:3:13
  |
3 |     let b = 1 + "x"
  |             ^^^^^^^
  |
  = help: both sides of arithmetic must be numbers
```

Aynı klasörün `--json` çıktısından iki satır (sonda `summary`):

```json
{"code":"uw","column":13,"end_column":19,"end_line":2,"file":"<tmp>/main.uw","help":"","line":2,"message":"unknown name 'praven'","severity":"error"}
{"code":"E0302","column":13,"end_column":20,"end_line":3,"file":"<tmp>/main.uw","help":"both sides of arithmetic must be numbers","line":3,"message":"arithmetic needs numbers: number and text","severity":"error"}
{"summary":{"assumed_number":2,"errors":2,"warnings":0}}
```

Not: lowering hatalarında kod hâlâ boş (`error:`), `uw_diag::Diagnostic` kod verilince `error[E0302]:` basar (`core_build.rs:624-636`) — kütüphane seçiminden bağımsız, L12'nin konusu.

**(B) "Did you mean" — `uw_diag`'ın kanonik çerçevesi** (`crates/uw_diag/src/lib.rs:17-25` dokümanı ve `:497-504` testi):

```text
error[E0001]: unknown name 'pravn'
 --> start.uw:3:22
  |
3 |   dialogue:  praven, pravn
  |                      ^^^^^
  |
  = help: did you mean 'praven'?
```

**(C) Çok satırlı span bugün kesiliyor** (`let a = (1 +` / `"x")` iki satıra yayılan ifade):

```text
error: a text is not a number: it cannot be added, taken away, multiplied or divided
 --> main.uw:2:14
  |
2 |     let a = (1 +
  |              ^^^
```

Span 2. satırdan 3. satıra uzanmasına rağmen yalnız 2. satırın sonuna kadar `^^^` çizildi; 3. satır görünmüyor (`lib.rs:200-204`).

**(D) Sekmeli satırda şapka kayıyor** (kaynakta satır başı `\t`):

```text
error: unknown name 'praven'
 --> main.uw:2:10
  |
2 | 	let a = praven + 1
  |          ^^^^^^
```

`render` kaynak satırı ham basar (sekme açmaz), şapkayı `col-1` boşlukla koyar (`lib.rs:197, 208-214`); 10. kolon için 9 boşluk, sekmenin terminalde kapladığı genişliğe bağlı olarak `praven`'in altına denk gelmez. Terminal sekme genişliği değişkendir; çıktıda sekme ham durur.

**(E) Kapsam dışı gözlem:** `mod …` içeren klasörde eski ön yüz (legacy folder) yolunda `= help: help: write …` gibi **çift `help:`** görüldü (iki ayrı probda). Çizici seçimiyle ilgisi yok; L12 hata mesajı denetimine aday not.

## 3. Adaylar: kimlik, lisans, bakım, bağımlılık (kanıtlı)

Klon son commit'leri `git log -1` ile bu oturumda doğrulandı; test sayıları klonda `rg -o "#\[test\]" -g "*.rs"` toplamıdır. GitHub arşiv/Codeberg bilgisi `repolar/ariadne.md:3, 8, 40` raporundan (2026-12-18) aktarılmadır; bu oturumda GitHub API'ye gidilmedi.

| Aday | Sürüm | Lisans (kanıt) | Son commit (klon) | Klonda test | Çalışma zamanı bağımlılıkları |
|---|---|---|---|---|---|
| **uw_diag (bugün)** | — | PolyForm-Noncommercial-1.0.0 (proje) | — | 15 | yok |
| **ariadne** | 0.7.0 | **MIT** — `Cargo.toml` `license = "MIT"`, `LICENSE`; README rozeti MIT/Apache dese de esas MIT | `5e62913` 2026-03-22 | 44 | `yansi 1.0`, `unicode-width 0.2.0`, `strip-ansi-escapes 0.2.1`, opsiyonel `concolor 0.1` |
| **annotate-snippets** | 0.12.18 | **MIT OR Apache-2.0** — `Cargo.toml:6`, `LICENSE-MIT` + `LICENSE-APACHE` | `2d04ec8` 2026-12-08 | 269 | `anstyle 1.0.13` (default-features kapalı), `unicode-width 0.2.3`, opsiyonel `memchr 2.8.0` (`simd`) |
| **miette** | 7.6.0 | **Apache-2.0** — `LICENSE`, `Cargo.toml` | `e853bbf` 2026-06-25 | 222 | zorunlu `unicode-width 0.2.0`, `cfg-if 1.0.0`; opsiyonel `derive`; `fancy-base`: `owo-colors 4`, `textwrap 0.16`; `fancy-no-backtrace` ek `terminal_size 0.4`, `supports-hyperlinks/color/unicode 3`; `fancy` ek `backtrace 0.3.69`, `backtrace-ext 0.2.1`; `syntect-highlighter` ek `syntect 5.1` |
| **codespan-reporting** | 0.13.1 | **Apache-2.0** — `LICENSE`, `codespan-reporting/Cargo.toml` | `b563293` 2026-02-28 | 25 (+92 `.snap`) | zorunlu `unicode-width >=0.1,<0.3`; opsiyonel `termcolor 1.0.4` (varsayılan açık), `serde 1` |

MSRV/edition (klon `Cargo.toml`): annotate-snippets edition 2024, `rust-version = 1.88.0`; miette edition 2018, MSRV 1.82.0; codespan edition 2021, MSRV 1.67; ariadne edition 2018, README MSRV 1.85.0. UW workspace edition 2024; yerel `rustc 1.100.1` — dördü de engel değil.

### Özellik karşılaştırması (istenen sütunlar)

| Özellik | uw_diag (bugün) | ariadne | annotate-snippets | miette | codespan-reporting |
|---|---|---|---|---|---|
| **Renk** | Yok (düz ASCII) | Var: 8/24-bit renk, `Config`/`CharSet`, `yansi`/`concolor` | Var: `Renderer::styled()` ANSI + hyperlink; `plain()` renksiz; `DecorStyle::{Ascii,Unicode}` (styled varsayılanı ASCII) | Var: ANSI grafik, tema; `Narratable` ekran okuyucu modu `NO_COLOR`/CI sezgisiyle açılır (README:14, 77-89) | Var: `termcolor` + `Styles`; renksiz `PlainWriter`; `Chars::ascii()`/`box_drawing()` |
| **Çok etiket / çok dosya** | Tek birincil span | Var: çok etiket, çok dosya (`Cache`/`FileCache`/`FnCache`), etiket önceliği/sırası | Var: `Report = &[Group]`, çok snippet, birincil/ikincil `AnnotationKind`, `Origin`/`section` | Var: `labels` (`SourceSpan`), ilgili hatalar, `SourceCode` trait'i | Var: `Vec<Label<FileId>>`, `LabelStyle::{Primary,Secondary}`, `Files` trait'i + `SimpleFiles` |
| **Yardım / öneri** | `= help:` (her satır ayrı), `= note:`; did-you-mean yardım metni | Etiket mesajları + `with_note`; çok etiketli not | `Message`, `Title` (`id`, `id_url`, `footnote`), `Patch` ile `-`/`+` düzeltme satırları | `help`, `url`, `related`, neden zinciri, kod bağlantıları | `notes: Vec<String>` + etiket mesajı; ayrı `Patch`/diff yok |
| **Çok satırlı span** | Kesilir (§2-C) | Var | Var (grafik iç içe köşe/ok; `graphics.rs` ~2.746 satır) | Var (tek/çok satırlı vurgulama, README) | Var (ASCII snapshot: `fizz_buzz__rich_ascii_no_color.snap`) |
| **Erişilebilirlik / ek modlar** | Yok | Planlanan listede (README "Planned Features": screenreader vb.) | `no_graphics` (TTS/Braille; `NO_GRAPHICS=1` önerisi), `short_message`, anonim satır no, `normalize_untrusted_str` | `NarratableReportHandler`, JSON, debug handler'ları | `DisplayStyle::{Rich, Medium, Short}`; ekran okuyucu modu yok |
| **Lisans** | PolyForm-NC (kendi) | MIT (atıf) | MIT OR Apache-2.0 (atıf) | Apache-2.0 (atıf; eyre/thiserror/ariadne kökenli kod bildirimi, rapor `miette.md:25`) | Apache-2.0 (atıf) |
| **Bakım** | Proje içi | GitHub arşivli/Codeberg; Codeberg doğrulanamadı; 0.7.0 | Aktif `rust-lang`; 0.12.18 (2026-11-10); 0.12.17/18'de API yeniden adlandırmaları | 7.6.0 (2026-06-25), 1.0 öncesi; olgun | 0.13.1, "üzerinde çalışıyoruz" (README); son commit 2026-02-28 |
| **Bağımlılık** | **Sıfır** | 3 zorunlu + 1 opsiyonel | 2 zorunlu (+1 opsiyonel simd) | 2 zorunlu + geniş opsiyonel ağaç (üstteki tablo) | 1 zorunlu (+2 opsiyonel) |
| **no_std** | Hayır (std; saf, G/Ç yok) | Raporda yok (std) | **Var:** `std` kapalıyken `#![no_std]` + `alloc` (`src/lib.rs:94-98`); varsayılan `std` | Yok (`std::error::Error` tabanlı) | Yok (`std` özelliği; edition 2021) |
| **Performans** | Tek geçiş `span_view`; **ölçülmedi** | **Ölçülmedi** | **Ölçülmedi** | **Ölçülmedi** | **Ölçülmedi** |
| **Yerleşim kararlılığı** | Golden'larla bayt-pinli | README:103-106: API semver, **çıktı yerleşimi semver dışı** | 0.x; sürüm yükseltmede snapshot bilinçli güncellenmeli (`=0.12.18` pinle) | 7.x 1.0 öncesi; 0.x sınıfı risk | 0.x; `=0.13.1` pinle |

### Adayların kendi örnek çıktılarından alıntı (bizim hatamızla değil, kendi testlerinden)

**annotate-snippets** — `tests/formatter.rs:8-31`, aynı girdi `Renderer::plain()` (ASCII), Unicode dekor ve `no_graphics`:

```text
error: oops
 --> <current file>:2:8
  |
2 | Second oops line
  |        ^^^^ oops

error: oops
 at <current file>:2:8: oops
```

**codespan-reporting** — `codespan-reporting/tests/snapshots/term__fizz_buzz__rich_ascii_no_color.snap` (kısaltıldı): tek tanıda ikincil etiket + 4–8. satırları kapsayan çok satırlı birincil etiket ve alt not:

```text
error[E0308]: `case` clauses have incompatible types
  --> FizzBuzz.fun:8:12
  |
3 |   fizz1 : Nat  String
  |                 ------ expected type `String` found here
4 |   fizz1 num = case (mod num 5) (mod num 3) of
  | /-------------'
5 | |     0 0 => "FizzBuzz"
...
8 | |     _ _ => num
  | |            ^^^ expected `String`, found `Nat`
  | \--------------' `case` clauses have incompatible types
  |
  = expected type `String`
       found type `Nat`
```

**ariadne** kendi `insta` snapshot testleriyle (`src/report/tests.rs:1-10, 38-70`), **miette** kendi `tests/graphical.rs`, `narrated.rs`, `test_json.rs` dosyalarıyla çok etiket/renk/ekran okuyucu/JSON davranışını test eder (rapor `miette.md:19`). Bu belgede UW tanılarıyla aday çıktısı yan yana **üretilmedi** (§7).

## 4. Hangi boşluk hangi kaynakta (özet eşleme)

| İhtiyaç | Bugün | Kütüphanesiz bizde | annotate-snippets | codespan-reporting | ariadne / miette |
|---|---|---|---|---|---|
| `file:line:col` + caret + help/note (varsayılan) | Var, golden-pinli | Korunur | `plain()` benzer çıktı verir (yerleşim farklı olabilir) | Rich/Medium/Short | Benzer |
| Renkli terminal çıktısı | Yok | Kendi ANSI'miz (riskli, elle) | `styled()` | `termcolor` + `Styles` | Var |
| Çok etiketli / çok dosyalı tanı | Modelde tek span | **Önce model alanı gerekir** | Var | Var | Var |
| Çok satırlı span çizimi | Kesiliyor | Sınırlı elle (4–8 gün tahmini) | Hazır | Hazır | Hazır |
| Düzeltme önerisi diff'i (`-`/`+`) | Yok (`help:` düz metin) | Elle | **`Patch`** | Yok | Raporda yok |
| Ekran okuyucu / Braille | Yok | Elle | **`no_graphics`** | Yok | miette `Narratable` |
| Kaynak temizliği (kontrol/bidi karakter) | Yok | Kısa elle | **`normalize_untrusted_str`** | Raporda yok | Raporda yok |
| Kısa mesaj modu | Yok | Kolay | `short_message` | `DisplayStyle::Short` | Tema/mesaj ayarı |

## 5. Geçiş maliyeti ve riskleri

**Maliyet tahminleri** (kaynak: sentez `ozet_derleyici.md:34-39, 103-108` ve aday raporlarının "Maliyet" bölümleri; gün tahminleri ölçülmüş değil):

| Seçenek | Tahmini maliyet | Risk |
|---|---|---|
| Yalnız referans/inceleme (kod yok) | 0,5–1 gün | Yok |
| `uw_cli`'de opsiyonel rich katman — annotate-snippets | 2–4 gün | Orta: dönüştürücü + snapshot matrisi + atıf |
| `uw_cli`'de opsiyonel rich katman — codespan-reporting | 2–3 gün | Orta: dönüştürücü + Rich/Medium/Short × renk × ASCII snapshot'ları |
| `uw_cli`'de opsiyonel katman — miette (`fancy-no-backtrace`) | 2–3 gün (+ bağımlılık ağırlığı) | Orta/yüksek: trait çevirisi, ağır ops ağaç |
| `uw_diag` çekirdeğini bir kütüphaneyle yeniden yazmak | 5–8 gün | **Yüksek:** yüzlerce golden kırılır, sıfır-dep sınırı kalkar — önerilmez |
| `uw_diag`'a çok etiketli alanları kendi kodumuzla eklemek | 2–4 gün | Mevcut `Diagnostic {` yapı-literal'ları (6 dosyada 22 eşleşme, `rg`; bazıları başka `Diagnostic` tipleri olabilir) yeni alanla kırılır; kurucu/`Default` ile geçiş gerekir |
| Çok satırlı/sekme/temizlik düzeltmeleri | Küçük, ayrı iş | Çok satırlı span/sekme içeren golden varsa çıktı değişir — bilinçli güncelleme gerekir |

**Riskler:**

1. **Varsayılan çıktı sözleşmesi:** Golden tanı metni bayt-aynı (`golden.rs:13-24`); varsayılan renderer'ı değiştirmek 20 hata dahil golden'ları ve kullanıcının alıştığı çıktıyı topluca değiştirir. Rich katman **yalnız açık bayrak/ayarla** (ör. `--rich` / `--diagnostic-style`) açılmalı; TTY'ye göre otomatik renk/çizim, boru hattı/CI/LLM yapıştırma çıktısını bozabilir. Varsayılanın bayt-aynı kaldığı mevcut golden + yeni bir "varsayılan değişmedi" testiyle kanıtlanmalı.
2. **Sıfır bağımlılık sınırı:** `uw_diag` bilinçli olarak yaprak ve bağımlılıksız (`uw_core/src/error.rs:12-16`; README:5). Bağımlılıklar `uw_diag`'a değil, yalnız `uw_cli`'ye (opsiyonel özellik arkasına) girmeli; aksi hâlde her tüketici `unicode-width`/`anstyle`/`yansi` vb. çeker.
3. **Yerleşim/API oynaklığı (0.x):** annotate-snippets 0.12.17–0.12.18'de yeniden adlandırma ve deprecated özellik var (rapor `annotate-snippets-rs.md:47`); codespan 0.13.1, miette 7.6.0 1.0 öncesi; ariadne çıktı yerleşimini açıkça semver dışı ilan ediyor. Sürüm `=` ile sabitlenmeli; snapshot güncellemeleri bilinçli yapılmalı.
4. **Ortam/kolon uyumu:** Renk ve Unicode kutu çizimi `TERM`, `NO_COLOR`, CI, terminal genişliği ve Unicode genişliğine duyarlıdır; kütüphaneler `unicode-width` kullanırken UW kolonu **karakter** sayar (`lib.rs:49-53`). Dönüştürücü bayt span'ini doğru kaynağa/kolona eşlemeli; CRLF, sekme (bugün zaten kayıyor, §2-D), çok baytlı UTF-8 ve kontrol/bidi karakterli kaynak ayrı test edilmeli. Adayların Windows terminalde gerçek renkli çıktısı bu oturumda çalıştırılmadı.
5. **Lisans/atıf:** Dördü de izin verici (MIT/Apache-2.0). Ancak kökte `THIRD_PARTY_NOTICES.md` bugün **yok** (yalnız `studio/THIRD_PARTY_NOTICES.md` ve `editors/vscode/THIRD_PARTY_NOTICES.md` var); B03 görevi kökte `cargo-deny`/`cargo-about` ile üretimi planlıyor. B03'ten önce bağımlılık eklenirse kökte atıf/lisans bildirimi (geçişli crate'ler dahil) o işte eklenmeli; geçişli lisanslar burada tek tek doğrulanmadı (`cargo-deny` ile teyit). Kod kopyalanırsa dosya başına telif/lisans + kaynak bağlantısı şart; bu belge kopyalamayı önermiyor.
6. **Model sınırı:** Kütüphaneler yalnız verilen span'ları biçimlendirir; `uw_diag::Diagnostic` tek span taşıdığı için çok dosyalı `slots.lock` çakışmasında iki ayrı dosyayı aynı raporda göstermek **kütüphane seçimiyle değil**, önce `uw_diag` modelini genişletmekle olur. Aynı şekilde kodsuz lowering hataları (§2-A) renderer değişince kod kazanmaz.

## 6. Önerilen sıra (Claude'un kararına)

1. **Karar kaydı:** harici bağımlılık yok; `uw_diag` çekirdeği ve varsayılan metin aynen kalır. Bu belge adaylar için referans noktasıdır.
2. **Zengin çıktı istenirse prototip (ayrı iş):** `uw_cli`'de `rich-diag` özellik bayrağı + `annotate-snippets = "=0.12.18"`; 4–5 gerçek tanı (§2-A/B/C/D + çok etiketli bir kurgu) `plain` ASCII, `styled` Unicode, `no_graphics`, `short_message` ile snapshot'lanır; varsayılan `uw check` metninin bayt-aynı kaldığı golden + yeni testle kanıtlanır; kullanıcıya belirgin fayda yoksa bağımlılık kaldırılır. (Hafif alternatif istenirse codespan-reporting `=0.13.1` aynı düzenekle.)
3. **Sıfır bağımlılıklı çekirdek iyileştirmeleri (ayrı karar/iş):** çok satırlı spanın devam satırlarını gösterme, sekme genişletme, kontrol/bidi karakterleri temizleme, kodsuz lowering hatalarına katalog kodu verme (L12) ve çok etiketli tanı için isteğe bağlı model. Bunlar `uw_diag`'ın sıfır-dep ve golden disiplinini korur.
4. **Rich katman kalıcı olursa:** sürüm pinleme (`=0.12.18`), kök lisans/atıf bildirimi (B03 ile ya da ondan önce), `--rich` davranışının belgelenmesi ve snapshot testleri (ASCII/Unicode × renk/renksiz × `NO_COLOR`/CI × CRLF/UTF-8/sekme).

## 7. Doğrulanamayanlar

- Adayların hiçbiri derlenip çalıştırılmadı; UW'nin gerçek hatasıyla aday çıktısı birebir üretilmedi (§3'teki aday alıntıları kendi test/snapshot'larındandır).
- Çalışma zamanı performansı, ikili boyut ve derleme süresi etkisi ölçülmedi.
- ariadne GitHub arşiv/Codeberg durumu rapor bilgisidir; Codeberg deposu bu dalgada klonlanmadı/doğrulanamadı.
- Geçişli bağımlılık lisansları tek tek doğrulanmadı (raporlar da doğrulamadı); `cargo-deny` ile teyit gerekir.
- Renkli/Unicode çıktılar Windows terminalinde bu oturumda denenmedi.
- GitHub API yıldız/arşiv bilgileri (raporlarda 2026-12-18) yeniden sorgulanmadı; klon son commit'leri ve test sayıları bu oturumda doğrulandı.
- Gerçek `uw check` örnekleri çalışma ağacında başka ajanların değişiklikleri varken mevcut `target/debug/uw.exe` (`uw 0.3.1`) ile alındı; bu görev için yeniden derleme yapılmadı.
- `codespan-reporting`'in `ascii-only` özelliğinin kodda işlevsel karşılığı rapora göre bulunamamıştı (`Chars::ascii()` kullanılıyor); bu oturumda ayrıca kazılmadı.
