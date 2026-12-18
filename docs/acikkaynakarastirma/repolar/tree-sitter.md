# tree-sitter/tree-sitter

> **Özet:** Herhangi bir dil için artımlı (incremental) beton sözdizimi ağacı üreten, saf C çalışma zamanı ve Rust yazılmış parser üreticisi; `.uw` için ayrı bir grammar + editör vurgulama/bozuk kod parse'ı referansıdır, derleyicinin doğruluk kaynağı (`uw_core` AST'si) olmamalıdır. MIT; **P1**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/tree-sitter/tree-sitter> (HTTP 200; arşivli değil) |
| Son commit | 2026-12-18, `ce7a347` ("build: link libtree-sitter with full RELRO on Linux"); `git log -1` tam SHA `ce7a347dd159ee72f5787a870c0e49af7ef6ad08`, `2026-12-18 11:17:34 -0500`; `git ls-remote origin HEAD` aynı SHA. GitHub API (`gh api repos/tree-sitter/tree-sitter`, 2026-12-18): `pushed_at=2026-12-18T16:17:35Z`, `archived=false`, `default_branch=master`, `stargazers_count=27807`, `license=MIT` |
| Lisans | **MIT** — `LICENSE:1-3` "The MIT License (MIT) / Copyright (c) 2018 Max Brunsfeld"; `Cargo.toml:21` `license = "MIT"`; `lib/Cargo.toml:11` workspace lisansını devralır; GitHub API `license.spdx_id=MIT`; ham `LICENSE` HTTP 200. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/tree-sitter/` — SHA `ce7a347dd159ee72f5787a870c0e49af7ef6ad08` (`git clone --depth 1`, `git log -1`) |
| Dil / boyut | Rust (CLI, üretici, Rust bağlayıcı) + saf C çalışma zamanı. Klon 5,9 MB; 113 `.rs` (~71.6 bin satır), 73 `.c` + 48 `.h`; `lib/src` C kodu ~16,4 bin satır; `lib/binding_rust` ~6,5 bin satır. Çalışma alanı sürümü `0.28.0`, edition 2024, `rust-version = 1.95` (`Cargo.toml:18-24`) |
| Öncelik | **P1** — v0.4 çekirdek derleyicisine doğrudan bağımlılık değil; `uw_syntax`/Studio editörü için artımlı parse, hata kurtarma ve vurgulama sorguları tasarımına ileriye dönük referans. RAPOR satır 209 da P1 diyor. |

## Ne yapar (kanıtlı)

- **Parser üreticisi (grammar DSL → C parser):** `crates/generate/src/` altında `parse_grammar.rs`, `prepare_grammar/`, `build_tables/`, `render.rs`, `templates/` ve `dsl.js` bulunur. Bir dilin `grammar.js` dosyası `tree-sitter generate` ile `src/parser.c` üretir; `README.md:3-10` "parser generator tool and an incremental parsing library ... fast enough to parse on every keystroke ... robust ... even in the presence of syntax errors ... dependency-free runtime written in pure C" der.
- **Artımlı ayrıştırma API'si:** `lib/binding_rust/lib.rs` içinde `pub struct Parser` (`:186`), `Tree` (`:103`), `Language` (`:74`), `Query` (`:347`), `QueryCursor` (`:382`). `Parser::parse(&mut self, text, old_tree: Option<&Tree>)` (`:932`) eski ağacı vererek artımlı güncelleme yapar; `Tree::edit(&InputEdit)` (`:1543`) düzenlemeyi bildirir; `Tree::changed_ranges(&self, other)` (`:1564`) değişen aralıkları döndürür. UTF-16 LE/BE ve özel kodlama girişleri de var (`:1052`, `:1181`, `:1314`).
- **Saf C çalışma zamanı:** `lib/src/parser.c`, `stack.c`, `subtree.c` (`1.329` satır), `lexer.c`, `query.c`, `tree_cursor.c`, `wasm_store.c` (`2.273` satır) vb.; `lib/Cargo.toml` yalnız `links = "tree-sitter"` ile C derlemesini paketler, harici çalışma zamanı bağımlılığı yoktur.
- **Hata kurtarma:** Sözdizimi bozuk girişte `(ERROR)` ve `(MISSING)` düğümleri üretilir; `docs/src/using-parsers/queries/1-syntax.md:69-92` bu düğümlerin sorgulanabilir olduğunu ve eksik düğümlerin kendi türüyle yakalanabildiğini anlatır. `crates/cli/src/tests/pathological_test.rs`, `parser_test.rs`, `tree_test.rs` gibi test dosyalarında `#[test]` sayımı **362** (statik `rg` sayımı).
- **Vurgulama, etiket, sorgu CLI'si:** Ayrı crate'ler: `crates/highlight` (`tree-sitter-highlight`, `src/highlight.rs`; `Cargo.toml:24-28` regex/streaming-iterator/thiserror), `crates/tags`, `crates/loader`, `crates/config`, `crates/cli`. CLI alt komutları `parse`, `test`, `query`, `highlight`, `tags`, `fuzz`, `wasm`, `playground` (`crates/cli/src/`).
- **Test altyapısı:** `crates/cli/src/tests/` altında 17 test dosyası + `helpers/`; `query_test.rs`, `highlight_test.rs`, `corpus_test.rs`, `wasm_language_test.rs`, `async_boundary_test.rs` dahil. Ayrıca `docs/src/cli/test.md:1-40` `tree-sitter test` komutunun corpus'taki beklenen ağaçlarla karşılaştırdığını, `ERROR`/`MISSING` içeren testlerin otomatik güncellenmediğini söyler.
- **Önemli sınır:** Dil gramerleri bu depoda değildir (ör. Rust için ayrı `tree-sitter-rust`). Bu depo üretici + runtime + CLI + Rust/JS/WASM bağlayıcılarıdır.

## Lisans ve kod alınabilir mi

**Evet, MIT kapsamında kod alınabilir** (atıf + lisans bildirimi zorunlu: `Copyright (c) 2018 Max Brunsfeld` ve MIT metni türev/dağıtımda korunmalı). Ancak bu repo UW için **doğrudan kopyalama kaynağı değil, tasarım/bağımlılık referansıdır**: `uw_core`/`uw_syntax` Rust'ta kendi parser'ına sahip; C runtime'ı derleyiciye katmak C derleyicisi ve release paketleme yükü getirir. Bir `tree-sitter-uw` grameri yazılırsa `grammar.js` ve test corpus'u UW'ye ait özgün iştir; bu depodan alınacak varsa yalnız küçük yardımcı kod parçaları MIT atfıyla alınır.

## UW'ye somut kazanç

- **`uw_syntax` / Studio editörü:** `studio/src/panels/editor/index.tsx` bugün Monaco içinde Monarch tarzı tokenizer kullanıyor; `uw lsp` (`crates/uw_cli/src/lsp.rs`) semanticTokens sağlar. Tree-sitter'ın artımlı ağacı, her tuş vuruşunda yalnız değişen alt ağacı güncelleyerek bozuk/yarım `.uw` kodunda bile hızlı vurgulama, katlama (folding), outline, tanım/etiket araması ve hata düğümü üretebilir. Bu, Studio düzenleyicisinde "yazarken parse hatası gösterme" deneyimini güçlendirir.
- **`tree-sitter-uw` grameri:** Ayrı bir grammar deposu/crate'i olarak `.uw` için grammar DSL (`conflicts`, `prec`, `externals`, `supertypes`) ve corpus testleri yazılabilir; `tree-sitter test` corpus'u hızlı regresyon ağı olur. Bu gramer **statik denetleyicinin/derleyicinin yerine geçmez**; yalnız editör/IDE katmanıdır.
- **Vurgulama sorguları:** `tree-sitter-highlight` ve `queries/highlights.scm` modeli, Monaco Monarch gramerindeki kuralların tek kaynaktan (S-expression sorguları) üretilmesine alternatif olur; `tags.scm` yaklaşımı Studio "references/symbol" paneli için hafif bir indeks sağlar.
- **Hata kurtarma ve test yaklaşımı:** `ERROR`/`MISSING` düğümleri ve `tree-sitter test` corpus biçimi, `uw_syntax`'ın hata kurtarma testlerini ve `crates/uw_check` diyagnostik testlerini zenginleştirmek için örnek alınabilir.
- **Örnek ilk adım:** `uw_syntax` + `uw_cli lsp` mevcut yeteneklerini koruyup, yalnız Studio editöründe deneysel `tree-sitter-uw` WASM/yerel çalışma zamanı ile artımlı parse spike'ı açmak; grammar ayrı crate, `uw_core` parser'ı değişmeden.

## Maliyet (gün)

- **Yalnız referans/inceleme (önerilen ilk aşama): 1–2 gün** — `docs/src/creating-parsers/` + `using-parsers/` ve `highlight` crate'ini okuyup `.uw` grammar kapsamı (token'lar, `externals`, `conflicts`, hata kurtarma) taslağı çıkarmak.
- **Gerçek `tree-sitter-uw` grammar + corpus + Studio entegrasyonu: 8–15 gün** — grammar DSL (`.uw` sözdizimi `uw_core`/`uw_syntax` belgelerinden türetilecek), 100+ corpus testi, Rust bağlayıcı veya WASM paketleme, Tauri/Studio paketinde C derleme veya WASM yükleme, Monaco vurgulama/kapatma/outline bağlantısı, mevcut Monarch/LSP semanticTokens ile çakışma temizliği. Sıfırdan Rust yazımı gerekmez, ancak grammar yazımı ve derleyici sözdizimiyle senkron bakımı ayrı iştir.
- **Test korpusu:** `tree-sitter test` altyapısı ve 362 `#[test]` örneği bedava gelir; UW tarafında ayrıca edge-case `.uw` snippet'leri yazılmalı.

## Riskler ve tuzaklar

- **Çift parser / sapma riski:** Tree-sitter'ın hata kurtarmalı CST'si ile `uw_core`/`uw_syntax`'ın gerçek AST'si farklı zamanlarda farklı sonuç verebilir; editörde "geçerli" görünen kod derleyicide hata verebilir. Derleyici doğruluk kaynağı `uw_core` kalmalı, tree-sitter yalnız sunum katmanı olmalı.
- **C/WASM paketleme yükü:** Çalışma zamanı saf C'dir; Rust bağlayıcı `cc` ile C derler (`lib/Cargo.toml` build.rs). Windows release `.exe` + Tauri paketinde WASM (web binding) veya statik C derlemesi ayrı test/boyut yükü getirir; WASM yükleme `wasm_store.c` ve dil başına `parser.wasm` dosyası gerektirir.
- **Sürüm hızı ve kırıcı değişiklikler:** Sürüm 0.28.0, `rust-version = 1.95`; ağustos 2025'te 0.25 hattından bu yana hızlı büyüme. Gramer ABI sürümü (`ABI 14/15`), `tree-sitter-language` crate'i ve parser üretici çıktısı sürümle uyumlu olmalı; `tree-sitter-rust`'ın `Cargo.toml`'daki devDependency'si `tree-sitter = "0.25"` (aşağıdaki rapor) ile bu HEAD arasında sürüm farkı var.
- **Lisans:** MIT temiz; yalnız MIT telif/lisans metni kopyalanan parçalarda korunmalı. `FUNDING.json`, üçüncü taraf test fixture'ları ayrıca gözden geçirilmeli.
- **Yanlış güven:** "Tree-sitter hata kurtarır, o halde parser'ı değiştiririz" cümlesi yanlıştır; tree-sitter `.uw` için sıfırdan grammar yazımı ve sürekli bakım ister. `#[test]` sayısı statik `rg` sayımıdır; bu incelemede `cargo test` çalıştırılmadı (talimat gereği).
- **Doğrulama sınırı:** Yalnız statik klon incelemesi + `gh api` + ham lisans URL'si; `cargo build/test` çalıştırılmadı, çalışma zamanı davranışı oyunda/Studio'da denenmedi.

## Öneri

**Yalnız referans; hemen üretim bağımlılığı ekleme (P1).** İlk somut adım: (1) `uw_syntax` sözdizimi ve `uw lsp` semanticTokens yeteneklerini envanterle; (2) `tree-sitter` `docs/src/creating-parsers/` + `tree-sitter-rust` raporundaki grammar/corpus kalıplarını okuyup `.uw` için hangi editör özelliklerinin (vurgulama, katlama, outline, hata kurtarma) tree-sitter'a değer katacağını tek sayfa taslak yap; (3) yalnız ayrı bir spike'ta `tree-sitter-uw` ile 20–30 örneklik corpus dene; gerçek kazanç ölçülürse ayrı iş maddesi aç.
