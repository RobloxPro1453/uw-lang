# tree-sitter/tree-sitter-rust

> **Özet:** Rust dilinin tree-sitter grameri, üretilmiş C parser'ı, 6 dosyalık 302 testlik corpus'u ve `highlights/tags/injections` sorguları; `.uw` grammar/corpus/hata kurtarma tasarımına doğrudan örnek, gramerin kendisi Rust'a özgü olduğu için kopyalanmaz. MIT; **P1**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/tree-sitter/tree-sitter-rust> (HTTP 200; arşivli değil) |
| Son commit | 2026-03-27, `0.24.2` (`77a3747`); `git log -1` tam SHA `77a3747266f4d621d0757825e6b11edcbf991ca5`, `2026-03-27 14:05:57 -0700`; `git ls-remote origin HEAD` aynı SHA. GitHub API (`gh api`, 2026-12-18): `pushed_at=2026-09-16T03:42:31Z` (başka dal/tag push'u olabilir; varsayılan dal HEAD'i 2026-03-27), `archived=false`, `default_branch=master`, `stargazers_count=543`, `license=MIT` |
| Lisans | **MIT** — `LICENSE:1-3` "The MIT License (MIT) / Copyright (c) 2017 Maxim Sokolov"; `Cargo.toml:10` `license = "MIT"`; `tree-sitter.json` `metadata.license = "MIT"`; GitHub API `spdx_id=MIT`; ham `LICENSE` HTTP 200. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/tree-sitter-rust/` — SHA `77a3747266f4d621d0757825e6b11edcbf991ca5` (`git clone --depth 1`, `git log -1`) |
| Dil / boyut | JavaScript grammar DSL + üretilmiş C + çok dilli bağlayıcılar. Klon 7,4 MB; `grammar.js` **1.693 satır**, üretilmiş `src/parser.c` **205.906 satır**, el yazımı `src/scanner.c` **403 satır**; 9 corpus dosyası **6.015 satır / 302 test** (`^====` sayımı); bağlayıcılar `bindings/{c,go,node,python,rust,swift}`; `Cargo.toml` sürümü `0.24.2` |
| Öncelik | **P1** — RAPOR satır 210 ile uyumlu; UW grammar'ı yazılmadan önce token/precedence, `externals`, `conflicts`, hata kurtarma ve corpus test düzeni için örnek. Doğrudan bağımlılık değil. |

## Ne yapar (kanıtlı)

- **Grammar DSL yapısı:** `grammar.js:62-116`: `name: 'rust'`, `extras` (`/\s/`, `line_comment`, `block_comment`, `:63-67`), `externals` (11 dış token: `string_content`, `string_close`, `_raw_string_literal_start`, `float_literal`, blok/doc yorum işaretleri, `_error_sentinel`; `:69-83`), `supertypes` (`_expression`, `_type`, `_literal`, `_declaration_statement`, `_pattern`; `:85-92`), `inline` (`:94-106`), `conflicts` (9 yerel belirsizlik: `[_type, _pattern]`, `[unit_type, tuple_pattern]`, `[scoped_identifier, scoped_type_identifier]`, `[parameters, _pattern]` vb.; `:103-114`), `word: $.identifier` (`:117`). Operatör öncelikleri `PREC` tablosuyla `prec.left` / `prec.right` (`:1075-1107`, `:1194-1208`, `:1505`) uygulanır.
- **Dış tarayıcı (external scanner):** `externals` listesindeki string/float/yorum token'ları `src/scanner.c` (403 satır) içindeki el yazımı C tarayıcıyla üretilir; `_error_sentinel` hata kurtarma modunda tarayıcıya bildirilir (`docs/src/creating-parsers/4-external-scanners.md:303-328` anlatımı).
- **Üretilmiş parser:** `src/parser.c` 205.906 satır; `tree-sitter generate` çıktısıdır, elle düzenlenmez (`include = ["LICENSE", "bindings/rust/*", "grammar.js", "queries/*", "src/*", "tree-sitter.json"]`, `Cargo.toml:17`).
- **Test corpus'u:** `test/corpus/` altında 9 dosya: `async.txt` (14 test), `declarations.txt` (120), `error.txt` (6), `expressions.txt` (76), `literals.txt` (16), `macros.txt` (8), `patterns.txt` (16), `source_files.txt` (24), `types.txt` (22) — toplam **302 test**. Biçim: `====` başlık, Rust girdisi, `---`, beklenen S-expression ağacı (`test/corpus/expressions.txt:1-28`). `error.txt:1-45` bozuk string öneklerinin `(ERROR)` düğümleriyle kurtarılmasını bekler; hata kurtarma davranışı doğrudan test edilebilir hale gelmiştir.
- **Sorgular:** `queries/highlights.scm` (tür/alan/fonksiyon/makro yakalama kalıpları, All-caps sabit ve büyük harf constructor sezgileri `#match?` ile; `:1-50`), `queries/tags.scm` (60 satır; struct/enum/union/type/trait/mod/fn/macro tanımları ve `@reference.call` / `@reference.implementation` etiketleri), `queries/injections.scm` (9 satır; `macro_invocation`/`macro_rule` içindeki `token_tree`'ye Rust dil enjeksiyonu).
- **Çok dilli bağlayıcılar:** `bindings/rust/{build.rs,lib.rs}`, `bindings/c`, `bindings/go`, `bindings/node`, `bindings/python`, `bindings/swift`; `Cargo.toml:15-29` Rust crate'i `tree-sitter-language = "0.1"` ve build bağımlılığı `cc = "1.1"`, dev bağımlılığı `tree-sitter = "0.25"`. `tree-sitter.json` `bindings` bölümünde tüm diller `true`.
- **Örnekler:** `examples/ast.rs` (2.157 satır; README'de parse hızı kıyası için kullanılır), `examples/weird-exprs.rs`.
- **Bakım notu:** Son commit 2026-03-27 (0.24.2); API `pushed_at` 2026-09-16. Bu incelemede `cargo test` / `tree-sitter test` çalıştırılmadı; sayılar statik dosya içeriğinden.

## Lisans ve kod alınabilir mi

**MIT — kod alınabilir (atıf + lisans bildirimiyle).** `LICENSE` telifi `Copyright (c) 2017 Maxim Sokolov` adına; `Cargo.toml` ve `tree-sitter.json` MIT'i doğrular. Ancak UW için doğru kullanım **kopyalamak değil, gramer desenlerini ve corpus biçimini öğrenmektir**: Rust gramerinin kuralları Rust sözdizimine özgüdür, `.uw` gramerine taşınamaz. Alınacaksa yalnız küçük yardımcı kodlar (ör. `bindings/rust/build.rs` iskeleti, corpus test biçimi) MIT telif bildirimiyle alınır; üretilmiş `src/parser.c` (206 bin satır) UW deposuna kopyalanmaz.

## UW'ye somut kazanç

- **`uw_syntax` hata kurtarma ve corpus testleri:** `test/corpus/error.txt` kalıbı (geçersiz token önekleri, eksik kapanışlar, makro içi bozuk ifadeler → beklenen `(ERROR)`/`(MISSING)` konumları) `.uw` parser'ının `uw_syntax` testlerine örnek olur. UW'nin mevcut corpus/golden test düzenine `test/corpus/*.txt` biçiminde bir "bozuk kod kurtarma" dosyası eklenebilir.
- **Grammar tasarımı (ileride `tree-sitter-uw` yazılırsa):** `extras` (boşluk/yorum), `externals` (string/float/raw string/yorum gövdeleri, `_error_sentinel`), `word`, `supertypes`, `inline`, `conflicts`, `prec.left/right` kullanımı birebir şablon olur. `.uw`'nin kit kelimeleri/kind'ları için `highlights.scm` ve `tags.scm` sorguları Mono'daki Monarch kurallarının yerini alabilir.
- **Rust bağlayıcı ve paketleme deseni:** `bindings/rust/build.rs` + `cc` ve `tree-sitter-language` bağımlılığı, `tree-sitter-uw` crate'inin nasıl paketleneceğini gösterir.
- **Ortak dil test örnekleri:** `examples/ast.rs` ve `weird-exprs.rs` gibi zorlu girdi dosyaları, `.uw` için "stres testi" dosyası yazmaya örnek olur (derin iç içe ifadeler, makrolar, uzun nitelik listeleri).
- **`uw lsp` ile ilişki:** `crates/uw_cli/src/lsp.rs` zaten hover/completion/definition/references/rename/semanticTokens/codeAction veriyor; tree-sitter entegrasyonu ancak `uw lsp` çalışmayan ortamlarda (tarayıcı/WebView yalnız editörü) yedek vurgulama/katlama için anlamlıdır. Önce bu boşluk ölçülmeli.

## Maliyet (gün)

- **Yalnız referans/uyarlama (önerilen): 1–2 gün** — grammar/corpus/sorgu yapısını incelemek, `error.txt` senaryolarından `.uw` hata kurtarma test listesi çıkarmak, `highlights.scm`/`tags.scm` sorgu kalıplarını not etmek.
- **UW'ye özgü grammar + corpus yazımı: 5–10 gün** (yalnız `tree-sitter` raporundaki 8–15 günlük işin grammar kısmı; grammar'ın kendisi Rust'tan bağımsız yeni yazım). Bu repo tek başına Rust gramerini kopyalamaya izin vermez; `.uw` sözdizimi baştan modellenir.
- **Test korpusu:** 302 Rust testi doğrudan taşınamaz; yalnız biçim ve `error.txt` yaklaşımı örnek alınır.

## Riskler ve tuzaklar

- **Dil farkı:** Rust grameri `.uw`'ye doğrudan uyarlanamaz; `grammar.js`'i "Rust'tan kopyala-uyarla" yaklaşımı yanlış token/öncelik varsayımları taşır (ör. Rust'ta makro `!`, raw identifier `r#`, lifetime `'a`, attribute `#[...]`; `.uw` bunlara sahip olmayabilir).
- **Sürüm uyumsuzluğu:** Bu repo `dev-dependencies` olarak `tree-sitter = "0.25"` kullanırken `tree-sitter/tree-sitter` HEAD'i `0.28.0` (edition 2024, rust-version 1.95). `tree-sitter-language = "0.1"` uyumu korunmuş olsa da generated parser ABI'si ana depo sürümüyle eşleştirilmelidir.
- **Üretilmiş dev dosya:** `src/parser.c` 205.906 satır; git farkları ve depo boyutu şişer, elle düzenlenmez. UW'de grammar değişince yeniden üretim adımı CI'ya eklenmeli.
- **Bakım hızı:** Son commit 2026-03-27; ana repo ise 2026-12-18'de aktif. Yeni Rust sözdizimi özellikleri (ör. yeni edition değişiklikleri) gecikebilir; `.uw` için bağımsız bakım gerekir.
- **Yanlış güven:** `highlights.scm` içindeki `#match?` sezgileri (All-caps → sabit, Büyük harf → constructor) editöre özgü yaklaşımlardır; derleyici anlamı değildir.
- **Doğrulama sınırı:** Klon statik incelendi; `tree-sitter generate/test` veya `cargo test` çalıştırılmadı. Test sayıları `^====` / dosya satır sayımıdır; çalışma zamanı kanıtı değildir.

## Öneri

**Yalnız referans (P1); gramer kopyalama.** İlk somut adım: (1) `test/corpus/error.txt` ve `expressions.txt` biçimini `.uw` için 15–20 senaryoluk hata kurtarma test taslağına çevir; (2) `tree-sitter` raporundaki grammar kapsam taslağıyla birlikte `externals`/`conflicts`/`prec` kullanımını `.uw` sözdizimine eşle; (3) `tree-sitter-uw` ancak `uw lsp` semanticTokens'ın kapatamadığı bir Studio editör açığı ölçülürse ayrı spike olarak açılır.
