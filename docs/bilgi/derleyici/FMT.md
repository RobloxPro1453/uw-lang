# CST (rowan) ve `uw fmt` tasarımı (L07 — ONAY)

> **Tarih:** 2026-12-19. **Görev:** L07 [T] P1 — tasarım önerisi (ONAY). **Kod yazılmadı, commit yok.** Yalnız bu belge ve `docs/HARITA.md`'ye tek satır.
> **Kapsam:** Bugünkü `uw_core::lex` / `parse.rs` kaybı; yorumları ve boşlukları koruyan rowan CST tasarımı + `uw_core` ile uyum/geçiş planı; `uw fmt` stil/sözleşme kuralları; dört kapılı güvenlik; CLI, yazma güvenliği, LSP formatting ve Studio; kayıp riskleri, geri dönüş, adım planı ve test stratejisi.
> **Kaynaklar:** `docs/acikkaynakarastirma/ozet_derleyici.md` (hüküm satır 124-149), `repolar/{rowan,rust-analyzer,gdck,papyrus-tools,stylua,godot-gdscript-toolkit,ruff,biome,dprint,proptest,insta}.md`, UW kaynağı (`crates/uw_core/src/{lex,parse,ast,error,lib,project}.rs`, `crates/uw_core/src/lower/mod.rs`, `crates/uw_core/tests/golden.rs`, `crates/uw_cli/src/{lsp,rename,fix,main}.rs`, `crates/uw_syntax/src/lib.rs`). Raporlardaki klon kanıtları bu görevde yeniden derlenmedi.
> **Ölçülen sayımlar (bu oturumda komutla):** `uw_core/src/parse.rs` 5.803 satır / 22 `#[test]`; `lex.rs` 465 satır / 0 `#[test]`; `ast.rs` 791 satır; `uw_syntax/src/lib.rs` 3.409 satır / 56 `#[test]`; `uw_cli/src/lsp.rs` 4.233 satır / 29 `#[test]`; `uw_core/tests/golden/` 340 vaka dizini, 340 `input.uw`, 340 `expected.ops`, 340 `expected.lock`, 20 `error_*`; `examples/` altında 111 `.uw` (31 CRLF, 80 LF); `crates/uw_core/std/` 10 `.uw`; `Cargo.lock` içinde `rowan`/`logos`/`proptest`/`insta` yok; yerel `rustc 1.100.1`, `cargo 1.100.1`; `THIRD_PARTY_NOTICES.md` kökte yok. `cargo` bu görevde yalnız `docs_map` testi için koşturuldu; rowan derlenmedi.
> **Kanıt kuralı:** Her hüküm `dosya:satır` ya da rapora dayanır; doğrulanamayan §11'de "doğrulanamadı" diye yazılıdır. Sayısal günler rapor tahminidir, bu görevde ölçülmedi.
> **Lisans kuralı (UW = PolyForm-Noncommercial-1.0.0):** MIT/Apache/BSD/zlib kodu **atıfla** alınabilir; MPL/GPL/LGPL/lisanssız kod ve test snapshot'ı alınmaz, yalnız fikir/davranış referansıdır. Bu belge kod kopyalamaz.

## 0. Karar önerisi (özet — onay Claude'da)

1. **Hedef dil `uw_core` (core v0).** `uw fmt` aktif derleyicinin dilini biçimlendirir; legacy `uw_syntax` (Faz 1 alt kümesi, `#`/`/* */` yorumları) hedeflenmez. Core parse edilemeyen dosya (legacy `.uw` dahil) biçimlendirilmez, birebir değişmeden kalır.
2. **Harici formatter yok; rowan CST pilotu ön koşul kapısıdır.** `ozet_derleyici.md:128` hükmü: sıfırdan `uw_fmt` + `rowan` tabanlı kayıpsız CST pilotu (**5–8 gün**, rapor). Pilot `crates/uw_cst` gibi ayrı bir crate'te `rowan = "=0.18.0-alpha.2"` ile yürür; pilot yeşil olmadan `uw_core` parse/lower zincirine, varsayılan tanı çıktısına ve golden'lara dokunulmaz.
3. **Katmanlar:** `uw_cst` (kayıpsız tam-kapsamlı lexer + olay tabanlı CST parser, yalnız `rowan`a bağlı, G/Ç'siz) → `uw_fmt` (`uw_cst` + `uw_core`a bağlı, G/Ç'siz: `format_text(src, &FormatConfig) -> Result<Formatted, FormatRefusal>`) → `uw_cli` `fmt` kolu ve `uw lsp` `textDocument/formatting` + `rangeFormatting`. CLI, LSP ve Studio (S03 sonrası LSP üzerinden) tek API'yi kullanır.
4. **Tek lexer ilkesi:** Tam-kapsamlı lexer tarayıcının tek sahibidir; `uw_core::lex` onun trivia'sız görünümüdür. Geçişte eski `lex` API'si/signatürü korunur ve iki görünümün token/span/hata eşitliği korpusla kanıtlanır.
5. **Dört güvenlik kapısı her zaman açık:** (1) yeniden ayrıştırma hatasız; (2) anlamlı token dizisi + kanonik AST (ve proje düzeyinde satır-normalleştirilmiş IR) eşit; (3) yorumlar eksiksiz ve sırasıyla aynı; (4) ikinci geçiş sabit nokta. Biri düşerse **dosya değişmez**, neden raporlanır. v1'de kapıları kapatan `--fast` yoktur (papyrus-fmt gibi güvenlik ağı daima açık; gerekirse ayrı onayla).
6. **Az seçenek, sıfır sıralama:** varsayılan 4 boşluk girinti, `max_width = 100` (yumuşak hedef), satır sonu **auto** (dosyanın baskın stili korunur; saf CRLF → CRLF, saf LF → LF, karışık → çoğunluk, eşitlikte LF), mevcut UTF-8 BOM korunur/yenisi eklenmez, dosya tek satır sonuyla biter (0 baytlık dosya 0 bayt kalır). İfade/öğe/import **sıralanmaz**.
7. **Dokunulmaz bölgeler:** dize literalleri (içindeki `{ifade}` dahil), `//` yorum metinleri, `// uw fmt: off`/`on` ve `ignore` bölgeleri, `override <kayıt> { … }` ham kayıt gövdesi (`Override.record`), sayı/ölçü/renk yazımı ve bitişikliğe duyarlı token'lar (`150%`, `15 per second`, `x#2`, `guard_{i}`, `$name`) bayt-ayrı korunur.
8. **CLI:** varsayılan **okuma** (check/list; `--check`, `--diff`, `--json`, `--stdin`, `--lines`); diske yazma yalnız açık `--write` ile, atomik (geçici + rename, `rename.rs:697-738` deseni) ve proje kilidiyle (`rename.rs:240-267`). Çıkış kodu: 0 temiz, 1 biçim farkı var (`--check`/okuma), 2 tamamlanamadı (parse hatası/ret/G/Ç/argüman).
9. **LSP:** `initialize` yeteneklerine `documentFormattingProvider: true` ve `documentRangeFormattingProvider: true` eklenir; yanıt LSP varsayılanı **UTF-16** konumlu `TextEdit[]` (veya değişiklik yoksa `[]`, rette `null` + `window/showMessage`) olur; yalnız bellekteki açık tampon (`docs`) biçimlenir, diske asla yazılmaz.
10. **Tahmini iş (rapor, ölçülmedi):** bu stil/sözleşme notu 0,5–1 gün + CST pilotu 5–8 gün + formatter çekirdeği/dört kapı/CLI/LSP/korpus 10–20+ gün; toplam ufuk **~15–25 gün** (`ozet_derleyici.md:147`, `rowan.md:40-41`). İsteğe bağlı `proptest` pilotu 1–2 gün, `insta` pilotu 0,5–1 gün (`ozet_derleyici.md:147`).
11. **Oyunda denenecek yok:** bu bir geliştirici aracıdır; motor girdisi/çıktısı değişmez. Doğrulama testleri + korpusta satır-normalleştirilmiş IR eşitliği yeterlidir, oyun deneyi gerekmez.

## 1. Bugünkü durum (kanıtlı)

| Konu | Bugün | Kanıt |
|---|---|---|
| Aktif parser | `uw_core::parse`: token → tipli `ast::File`; elle yazılmış özyinelemeli iniş, hataları toplar, bozuk öğeyi atlar; herhangi bir hata varsa `Err(errors)` döner | `parse.rs:1-5,19-68,743-762`; `lib.rs:10-33`; `core_build.rs:733,876,1341`, `lsp.rs:422` bunu çağırır |
| Legacy parser | `uw_syntax::parse`: Faz 1 alt kümesi, `//` `/* */` `#` yorumları tanır, ilk hatada durur; hâlâ `words.rs:688`, `roundtrip.rs:602`, `build.rs:167,1347`, `legacy_conv.rs:42,53` yollarında kullanılır | `uw_syntax/src/lib.rs:1-25,2541-2547`; 3.409 satır / 56 `#[test]` |
| Lexerin attıkları | `//` yorumu satır sonuna kadar tüketilip token üretilmez; boşluk, `\t`, `\r`, BOM (`\u{feff}`) atılır; **bilinmeyen karakter** ilerletilip yalnız hata yazılır, token üretilmez → token kapsamı dosyanın tamamı değildir | `lex.rs:106-108,126-135,149-152` |
| Yeni satır | `\n` **anlamsal** `Tok::Newline` token'ıdır (trivia değil); deyimlerin sonlandırıcısı yoktur, satır sonu deyim/öğe sınırını belirler | `lex.rs:68-69,131-133`; `parse.rs:1-5,3281-3295`; `skip_newlines` `parse.rs:603-608` |
| `#` ve `#n` | `#` yorum değil **renk** (`#3FA34D`); `ad#2` yinelenen kit adı eki yalnız `#` tanımlayıcıya bitişikse ve ardından rakam geliyorsa tek kelimedir | `lex.rs:126-127,143-144,240-252,390-404` |
| Birleşik sayı token'ları | `150%` → `Percent`, `15 per second` → `Rate`, `6 hours` → `Duration`; **token span'ı içindeki boşlukları kapsar** (`skip_space`, `%` bitişikliği koşulu); 3+ haneli ondalık yuvarlanır (`0.1239`); büyük literal uyarıyla kırpılır | `lex.rs:1-5,256-260,292-387,343-351,352-383` |
| Dize ve `{ifade}` | Dize tek `Tok::Str`'dir; `{ … }` içi parser içinde `lex_from` ile alt-lex edilip `TextPart::Expr` olur (spans mutlak); kaçışlar (`\n`, `\"`, `\{` …) ve `{{` yoktur | `lex.rs:406-445`; `parse.rs:4486-4619` (özellikle 4559) |
| `ms { }` ve `$ad` | `ms { … }` ham operasyonlar `MsOp`/`MsArg`'a ayrışır; `$ad` global'de lexer `$`'ı bilinmeyen karakter diye atıp hata yazar, parser önceki bayt `$` ise hatayı düşürür → **bitişikliğe duyarlı** | `parse.rs:3409-3593` (özellikle 3564-3573); `ast.rs:467-500` |
| Ham kayıt gövdesi | `override <kayıt> { <kit-layout> }` gövdesi `raw_braces` ile **kaynak metni olduğu gibi** `Override.record: Option<String>` içine kopyalanır | `parse.rs:2118-2145,2740-2762`; `ast.rs:177-190` |
| `new` kaydı | `new <tür> <id> [like <kayıt>] { alan = ifade … }` alanları `Vec<(Ident, Expr)>`; eski `alan değer` (virgülsüz) yazımı da aynı alan; `body` metin değil AST'dir | `ast.rs:144-162`; `parse.rs:1660-1692,1858-1940` |
| Bitişiklik kuralı | `new troop.guard_{i}` kimlik şablonunda `{` kimliğe **bitişik** olmalı (`peek.span.start == span.end`); boşluk gelirse `{` kayıt gövdesinin açılışı sayılır; şablon metni kaynak diliminden `trim()` ile alınır | `parse.rs:1479-1548` (özellikle 1490-1491,1501-1527) |
| Parser limitleri | Paylaşılan iç içe derinlik `MAX_DEPTH = 48`, zincir `MAX_SPINE = 512`, ifade derinliği `MAX_EXPR_DEPTH = 1024`; aşılınca hata | `parse.rs:496,503,525,609-642` |
| Satır kırılabilen yerler | Parser yalnız açıkça `skip_newlines()` çağırdığı yerlerde satır sonunu yutar: `or`/`and` (`3809,3831`), karşılaştırma (`3879`), bit (`3912`), `+`/`-` (`3959`), `*` `/` `%` (`3986`), tuple/parantez (`4393,4405,4417,4421`) vb.; başka yerde satır sonu ifadeyi bitirir. Tek geri alma `self.pos = save` (`3688`, `attempt` `else` denemesi) | `parse.rs:603-608,3688,3799-3998,4393-4461` |
| AST konumu | Tipli AST + bayt `Span { start, end, line }`; `File` ayrıca `path`, `source`, `warnings` taşır (`source` `--debug` koşul metni için kullanılır) | `ast.rs:5-11,20-44` |
| Lowering | `lower`, `lower_locked`, `lower_with`, `lower_with_outcome` | `lower/mod.rs:393-457` |
| Altında satır taşıyan IR | Biçimlendirme satır numaralarını değiştirir; `Scheduled { file, line }`, `DialogLine.origin`, `NativeEdit.origin`, `ScriptOrigin { file, line, ops: Vec<(ad, satır)> }` alanları satır taşır → IR eşdeğerliği bu alanlar normallenerek kıyaslanır | `lib.rs:111-124,194-196,198-205,269-278` |
| Golden ağı | 340 vaka; her vaka `input.uw` + `expected.ops` + `expected.lock`; iki kez lowering bayt-özdeş; 20 `error_*`; `input.uw` içinde `//== feature <ad>` satırları birden çok özelliğe böler; harness CRLF'i `norm` ile LF'e çevirir (satır sonu testleri bunu kullanmamalı) | `golden.rs:6-23,44-54,56-64`; sayımlar yukarıda |
| Örnekler | `examples/` 111 `.uw`: 31 CRLF, 80 LF → Windows'ta hem CRLF hem LF gerçek; satır sonu politikası baştan net olmalı | sayım (`python`, `examples` altı `.uw`) |
| CLI | `uw fmt` yok (`main.rs:255-298` komut kollarında `fmt`/`format` yok); `uw fix imports` (`fix.rs:1-6,24-56`) ve atomik yazma + `ProjectLock` deseni `rename.rs`'de var | `main.rs:255-298`; `rename.rs:1-11,240-267,697-738` |
| Proje ayarı | `uw.toml` elle satır satır okunur; `[section]` içi anahtarlar yok sayılır, yalnız üst düzey `entry` okunur | `project.rs:1-14,106-121` |
| LSP | `initialize` 12 yetenek sayar (`textDocumentSync: 1` Full), `formatting`/`rangeFormatting` yok; `positionEncoding` bildirilmez; `didOpen`/`didChange` bellekte `docs` tamponu tutar, `didSave` `publish_full`; `splice_range` karakter (Unicode scalar) indeksi sayar, UTF-16 değil; `diag_to_json` sütunları `uw_core::error::line_col` (karakter sayımı) verir | `lsp.rs:2822-2844,2859-2886,2963-2969,1445-1489,1522-1537`; `error.rs:66-85` |
| Studio | Kaynakta `formatting`/`documentFormatting` geçmiyor (grep boş); Studio LSP istemcisi S03 işi | `studio/src`, `studio/src-tauri/src` taraması |
| Bağımlılık | Workspace edition 2024; `Cargo.lock`'ta `rowan`, `logos`, `proptest`, `insta` yok | `Cargo.toml`; `Cargo.lock` taraması |
| Kural | Tasarım ilkesi #4: "Kayıpsız sözdizimi: her `.uw` araçla bozulmadan yeniden yazılabilir (biçimlendirici, GUI, şablon)" | `KARARNAMELER.md` (2026-11-14 Tasarım ilkeleri) |

## 2. Neden rowan CST ön koşul, neden tek başına yetmez?

- **Yorum/boşluk kaybı formatter'ı imkânsız kılar:** bugünkü `ast` span tutar ama `//` yorumları ve boşluklar token akışında yoktur; AST'den yola çıkan biçimlendirici yorumu ya siler ya da satır sonu değiştirerek `return`/deyim sınırını bozar (`parse.rs:3-4,3281-3295`). `lex.rs:126-135,149-152` bu kaybın kanıtıdır. Ayrıca `lint`/`LSP` için kaynağı birebir veren bir ağaç gerekir (`tree.text() == source`).
- **Rowan ne verir:** yeşil (immutable, paylaşımlı) + kırmızı imleç; `GreenNodeBuilder` `token`, `start_node`, `finish_node`, `checkpoint`, `start_node_at`; `SyntaxNode::text()` / `SyntaxText` (kopyasız metin), `text_range`, `token_at_offset`, `covering_element`, `descendants` (`rowan.md:16-19`). Parser'dan bağımsızdır; dilbilgisi/lexer içermez (`rowan.md:20`).
- **Bedeli ve riski:** sürüm `0.18.0-alpha.2` (alpha; `=0.18.0-alpha.2` ile sabitlenmeli, `rowan.md:46`); klonda 7 test özniteliği var, asıl test yükü rust-analyzer'da (`rowan.md:22,49`); `green`/`cursor`/`arc` modülleri `allow(unsafe_code)` ile elle bellek/refcount yönetir (`rowan.md:21,47`); imleç tipleri `!Send`/`!Sync`, paylaşılacaksa yeşil ağaç paylaşılır (`rowan.md:48`); `rustc-hash`, `hashbrown`, `text-size`, `memoffset`, `countme` bağımlılıkları (`rowan.md:11`). UW'nin sıfır-bağımlılıklı alt crate disiplinine göre bu yeni bir güven sınırıdır; bu yüzden pilot kapısı ve pin şarttır.
- **Alternatifler:** `biome` `FormatElement` IR + `CheckReformat` ikinci geçiş (`biome.md:18-19`) ve `gdck-format` Wadler pretty printer + trivia (`gdck.md:17,19`) **kalıp** olarak alınır; ikisinin kodu/tüm crate'i dilimiz için gerekmez. `rowan` yerine kendi yeşil ağacımızı yazmak raporun önerisi değildir (`ozet_derleyici.md:132`); "lexerin attığı boşlukları span boşluklarından geri doldurma" yolu yorum-satır bağını kırılgan kılar.

## 3. Kayıpsız CST tasarımı (`uw_cst` — öneri)

### 3.1 Katmanlar ve bağımlılık yönü

```text
uw_cst  (rowan, G/Ç yok)          : tam-kapsamlı lexer + olay tabanlı parser + SyntaxKind + SyntaxNode sarmalayıcıları
uw_fmt  (uw_cst + uw_core, G/Ç yok): FormatConfig, trivia/yorum yerleştirme, doc (Wadler) yazıcı, dört kapı, FormatRefusal
uw_cli  (uw_fmt)                  : `uw fmt` kolu + `uw lsp` formatting handler'ları + atomik yazma/kilit
Studio                            : aynı API; S03 LSP istemcisi üzerinden formatting (ayrı kod yolu yok)
```

- Neden `uw_cst` ayrı: formatter kodu `uw_core`'a konmaz (`ozet_derleyici.md:131`); CST ileride `uw_core::parse`/LSP tarafından da tek kaynak olarak kullanılacaksa yön `uw_core → uw_cst` olmalıdır (döngü yok). `uw_fmt` kapı için `uw_core::{parse, ast, lower}`'u okur; `uw_core` `uw_fmt`'i bilmez.
- Önerilen modüller: `uw_cst::{lex, syntax_kind, parser, tree, ast_view?}`; `uw_fmt::{config, doc, trivia, lower, gate, lib}`. Wadler/doc yapısı gdck `doc.rs`/`lower.rs`/`trivia.rs` düzeninin fikridir (`gdck.md:17`); satır-tabanlı en hafif sözleşme `papyrus-fmt`'tedir (`papyrus-tools.md:22`).

### 3.2 Token modeli ve tam-kapsam lexer

- **Her bayt tam bir token'a aittir:** `WHITESPACE` (boşluk, `\t`, `\r`, BOM), `COMMENT` (`//` satır sonuna kadar, `\n` hariç), `NEWLINE` (`\n`), ve tüm anlamlı token türleri: kelime (anahtar kelimeler ayrı tür değil; `lex.rs:11-13`), sayı, yüzde, oran, süre, renk, dize, `{ } ( ) , : [ ] . .. = += -= *= /= %= == != < <= > >= + - * / % & ^ << >> |`, `DOLLAR`, `ERROR_CHAR`, `EOF`. `DOLLAR` bugünkü `$ad` kurtarması (`parse.rs:3564-3573`) içindir; `ERROR_CHAR` bugünkü "unknown character"ı taşır (`lex.rs:149-152`).
- **Değişmez:** `SyntaxNode::new_root(green).text() == source` (bayt eşitliği; `SyntaxText` doğrudan `source` ile kıyaslanır). Bu, 340 golden `input.uw` + 111 `examples` `.uw` + `std/` 10 `.uw` + saldırı vakalarında golden testtir.
- **Tek lexer, iki görünüm:** Tam-kapsamlı lexer `uw_cst::lex::lex_full(src)` tüm token'ları ve tanıları döndürür; `uw_core::lex::lex` bunun trivia'sız süzgecidir (boşluk/yorum/BOM atılır, `ERROR_CHAR` hata olarak kalır). Geçiş boyunca eski `lex`/`lex_from` imzaları korunur (`lex.rs:81-91`); korpusta `lex_full` süzgecinin çıktısı `uw_core::lex` ile aynı `Tok`/`span`/hata listesini vermelidir. Böylece kural tek yerde kalır, iki lexer kaymaz.
- **Atomik token sınıfları (formatter asla içini değiştirmez):**
  - `STRING`: tek token; tırnak içi `{ifade}` bugünkü gibi sadece `uw_core::parse` içinde alt-lex edilir (`parse.rs:4559`). CST v1'de dize yaprağı **atomiktir**; ileride istenirse `lex_from` mutlak span'larıyla `TEXT_INTERP` alt düğümleri eklenebilir (formatter yine dokunmaz).
  - `RATE`/`DURATION`/`PERCENT`/`NUMBER`/`COLOR`: kaynak dilimi aynen yazılır (`15 per second` iç boşluklarıyla, `0.1239`, `150%`, `#3FA34D`). Değer AST'de `i64`/milli olsa da formatter kaynak metnini yeniden üretmez.
  - `WORD` (`x#2` birleşik yazımıyla; `lex.rs:240-252`).
  - `//` yorum metni bayt-ayrı korunur (`lex.rs:127-130`).
- **Bitişiklik bilgisi:** CST parser'ın gramer kararı için token'ların kaynak span'ı (`start/end`) tutulur; trivia'sız anlamlı token'lar arasında "boşluk var mı" (gap) sorgulanabilir olmalıdır. `guard_{i}` (`parse.rs:1501-1503`) ve `$ad` (`parse.rs:3569`) bu bilgiye dayanır. Rowan `SyntaxToken`'ın `text_range`'i bunu sağlar; olay parser'ı da `TokenSource`'tan `gap` bayrağını verir.

### 3.3 Ağaç düğümleri (SyntaxKind) ve `ast` eşlemesi

- Üst düzey: `FILE`, `IMPORT`, `ITEM_*` (`CONST`, `VAR`, `FN`, `ON`, `EVENT`, `WHILE_ITEM`, `EVERY_ITEM`, `SCREEN`, `MENU`, `EXTEND`, `TALK`, `NEW_RECORD`, `CLASS`, `OVERRIDE`, `FOR_ITEM` …), `BLOCK`, `STMT_*` (`LET`, `ASSIGN`, `IF`, `RETURN`, `WHILE`, `MS_BLOCK`, `ATTEMPT` …), `EXPR_*` (`LITERAL`, `PATH`, `CALL`, `BINARY`, `UNARY`, `TUPLE`, `LIST`, `RECORD`, `TEXT` …), `PARAM_LIST`, `ARG_LIST`, `TYPE`, `RECORD_FIELD`, `RECORD_HANDLER`, `RECORD_ID_TEMPLATE`, `MS_OP`, `MS_ARG`, `RAW_RECORD_BODY`, `ERROR`.
- Her düğüm `uw_core::ast` içindeki bir tipe karşılık gelir (`ast.rs:20-...`); `ast_view` (geçiş adımı) CST'den aynı `File`'ı üretir. `OVERRIDE` kayıt formunda `{`/`}` arası `RAW_RECORD_BODY` düğümü (içi trivia/token'larıyla kayıpsız) olur; formatter içeriğini bayt-ayrı basar (`ast.rs:177-190`; `parse.rs:2118-2145`).
- **Trivia bağlama kuralı (deterministik):** İki anlamlı token arasındaki tüm trivia (boşluk + yorum + BOM) **sonraki anlamlı token'ın önünde** (leading) yazılır; parser `bump()` ederken bekleyen trivia'yı mevcut düğümün içine, anlamlı token'dan önce akıtır. `NEWLINE` anlamlı token'dır (parser tüketir, `skip_newlines`). Satır sonundaki yorum, `NEWLINE` token'ının leading trivia'sında durur (önceki anlamlı token'a bağlı "trailing yorum" olarak okunur); kendi satırındaki yorum sonraki anlamlı token'ın leading trivia'sındadır. Dosya sonu trivia'sı `FILE`'ın sonundadır. Formatter yorumları bu bağdan okur; gate 3 bayt eşitliğini denetler.
- **Boş satır:** ardışık `NEWLINE` sayısıdır (`skip_newlines`, `parse.rs:603-608`); CST'de kaybolmaz, formatter en fazla bir boş satıra indirir.

### 3.4 Parser: olay akışı + hata düğümleri + hizalama

- **Olay (event) tabanlı iniş:** rust-analyzer/papyrus-tools deseni (`rust-analyzer.md:18-19`; `papyrus-tools.md:18`): parser ağacı değil olay akışı üretir (`Start(kind)`, `Finish`, `Token`, `Error`); ağaç kurucu olayları `GreenNodeBuilder` ile yeşile çevirir, trivia'yı `TokenSource`'tan anlamlı token'dan önce akıtır. `parse.rs`'in gramer kuralları (öncelik sırası, `few`/sözcük kuralları, öğe başlıkları) birebir izlenir; tipli AST üretimi ayrı `ast_view` katmanına ayrılır.
- **Parser asla paniklemez/başarısız dönmez:** `(GreenNode, Vec<Diagnostic>)` üretir; bozuk bölgeler `ERROR` düğümüyle sarılır ve her bayt ağaçta kalır (`rust-analyzer.md:43` ilkesi). Mevcut `recover()` davranışı (`parse.rs:743-762`: satır sonuna, açılı ayraçların içini atlayarak) referanstır. `uw_core::parse` hataları golden-pinli olduğundan (`golden.rs:15-24`), CST tanı metinleri aynı olmak zorunda değildir; **geçiş kapısı** kabul/ret ve kanonik AST eşitliğidir, tanı metin eşitliği ise `parse` devri ayrı işin kapısıdır.
- **Bitişiklik ve geri alma:** `$ad`/`guard_{i}` kararları `gap` bilgisiyle; `attempt` `else` geri alması (`parse.rs:3688`) olay tamponunun işaretlenip geri sarılmasıyla (veya ileriye bakıp `else`in varlığına göre tek yoldan olay üretmeyle) çözülür. Geri alma tek yerdir, tasarımda özel olarak test edilir.
- **Derinlik/limitler:** `MAX_DEPTH`/`MAX_SPINE`/`MAX_EXPR_DEPTH` (`parse.rs:496-525`) CST parser'ında da uygulanır; aşım `ERROR` düğümü + tanı olur, yığın taşması olmaz.

### 3.5 `uw_core` ile uyum ve geçiş planı

| Aşama | İş | `uw_core` / golden etkisi | Kapı |
|---|---|---|---|
| 0 — Pilot | `crates/uw_cst` prototipi: `rowan = "=0.18.0-alpha.2"`; tam-kapsamlı lexer + olay parser + trivia/`ERROR` düğümleri + `gap`; core v0 grameri | **Sıfır:** `uw_core::parse`/`lex`/lower/golden'a dokunulmaz; varsayılan tanı bayt-aynı | `tree.text()==source` (340 golden + 111 example + 10 std + saldırı: boş dosya, kapanmamış dize/yorum/blok, CRLF/BOM/saf `\r`, çok baytlı Unicode, limit sınırları); `lex_full` süzgeci == `uw_core::lex`; CST kabul/ret ve kanonik AST == `uw_core::parse` (340 golden `sources()` bölmesiyle + 20 `error_*` ret) |
| 1 — Görünüm | `uw_cst::ast_view` / `uw_core` adaptörü: CST'den `ast::File`; fark testi CI'da kalıcı | Sıfır (paralel çalışır) | Korpusun tamamında span/`path`/`source`/`warnings` soyulunca `ast::File` eşit; `parse.rs` sonradan değişirse test kırmızıya döner (kayma bekçisi) |
| 2 — Formatter | `uw_fmt` + CLI + LSP; kapı 1'in yetkisi süreç-içi `uw_core::parse` | Sıfır; `fmt` kodu `uw_core`/golden'a yazmaz | Dört kapı + golden/korpus/proptest/LSP/CLI testleri (§5, §10) |
| 3 — Tek kaynak (ayrı iş, onayla) | `uw_core::parse` CST→AST adaptörüne devreder; `uw_core::lex` `lex_full` süzgeci olur; tanı metin/span eşitliği `error_*` + fuzz + golden ile kanıtlanır; LSP `didChange` CST'ye geçebilir | Bu iş `parse.rs`'i değiştirir; golden tanı bölümleri bayt-aynı kalmalı | Mevcut 22 `parse` testi + 340 golden + `crates/uw_core/fuzz` tohumları yeşil; geri dönüş tek commit revert |
| 4 — (isteğe bağlı) | Artımlı reparse/salsa, `token_at_offset` tabanlı LSP iyileştirmeleri | Ayrı iş (L08 ve sonrası) | Ölçülen ihtiyaç |

**Neden iki parser'a geçici katlanılır:** swap kapısı (aşama 3) tanı eşitliği kanıtlanmadan `parse.rs` değiştirilemez; bu arada CST'nin bilinçli bağımsız ikinci uygulama olması formatter kapısında **çapraz doğrulama** sağlar (formatter `uw_core::parse` ile denetlenir). Kayma riski aşama 1'deki corpus fark testiyle yakalanır.

## 4. `uw fmt` kuralları (öneri — "tek stil, az seçenek")

### 4.1 Sözleşme ve seçenekler

- API (G/Ç'siz): `pub fn format_text(src: &str, cfg: &FormatConfig) -> Result<Formatted, FormatRefusal>`; `Formatted { text: String, changed: bool }`; `FormatRefusal::{Parse(Vec<...>), Gate(GateFailure), NotSupported(&'static str)}` (tam adlar uygulamada netleşir). CLI/LSP/Studio yalnız bu çağrıyı kullanır (`ozet_derleyici.md:131`).
- `FormatConfig` (varsayılanlar öneri): `indent = Spaces(4)` (`Tab` seçenek), `max_width = 100`, `line_ending = Auto` (`Lf`, `Crlf`), `trailing_newline = true`. Başka stil seçeneği yoktur (tırnak stili, sıralama, hizalama seçeneği yok — gofmt/papyrus-fmt ilkesi, `papyrus-tools.md:22`).
- **Kaynak yoksa/bilinmeyen sözdizimi:** `uw_core::parse` `Err` dönerse (legacy `uw_syntax` dosyası dahil) `FormatRefusal::Parse`; dosya bayt-ayrı değişmez (`papyrus-tools.md:22`: "ayrıştırılamayanı biçimlendirmez").
- **Proje ayarı v1'de yok:** `uw.toml` elle satır okuyucu `[section]` içini yok sayar (`project.rs:106-121`); `[fmt]` istenirse ayrı iş (yorumlayıcı genişletmesi gerekir). Seçenekler yalnız CLI bayraklarıdır; LSP sunucunun kanonik stilini kullanır (istemci girinti seçeneği v1'de yok sayılır, gofmt gibi).

### 4.2 Somut stil kuralları

1. **Kodlama ve BOM:** Girdi geçerli UTF-8 olmalı (dosya okuma UTF-8; geçersiz bayt = ret, dönüştürme yok). Baştaki UTF-8 BOM varsa korunur, yoksa eklenmez (`lex.rs:134` BOM'u boşluk sayar; papyrus-fmt BOM'u korur).
2. **Satır sonu:** Varsayılan `Auto`: dosyada yalnız CRLF (`\r\n`) varsa CRLF; yalnız LF (`\n`) varsa LF; karışıksa çoğunluk (eşitlikte LF) seçilir ve tüm satır sonları ona çevrilir. `Lf`/`Crlf` açık bayrakla seçilir. Satır içi yalnız `\r` boşluk sayılır (`lex.rs:106-108`), boşluk gibi tek boşluğa iner; dize/yorum içinde dokunulmaz. BOM, satır sonu ve final-newline gate 4'te idempotenttir. (31 CRLF / 80 LF örnek, sayım yukarıda; gdck'in her zaman LF'e çevirmesi UW'de kopyalanmaz — `gdck.md:51`.)
3. **Girinti ve boşluk:** Blok içi bir seviye (4 boşluk / `Tab`); satır sonu boşlukları silinir (yorum satırının *içindeki* boşluklar dahil değil — yorum metni aynen taşınır); ardışık boşluklar tek boşluk; blok `{` öncesi bir boşluk (`if c {`, `fn f(a) {`), `(`/`[`/`.` öncesi boşluk yok (`f(a, b)`, `list[10]`, `a.b`); virgülden sonra bir boşluk; ikili işleçlerin ve atamaların iki yanında bir boşluk (`a = b + 1`, `if x >= 3 and y != 0 {`), tekli `-`/`not` sonrası boşluk kuralı (`not c`, `-1`); `:` tür yazımında `a: agent`, aralık `0..100` bitişik (`lex.rs:3-5`), `field = value`; `return` değersizse satır sonu (`parse.rs:3283-3289`).
4. **Atomik yazımların bitişikliği korunur:** `150%` (`%` rakama bitişik, `lex.rs:343-351`), `15 per second` / `6 hours` (token span'ındaki boşluklar aynen; `lex.rs:352-383`), `ad#2` (`lex.rs:240-252`), `guard_{i}` ve `id_{i}` şablonlarında `{` bitişik (`parse.rs:1501-1503`), `$ad` bitişik (`parse.rs:3569`), `#3FA34D` (`lex.rs:390-404`), dize ve kaçışları, sayı yazımı (`0.500` değişmez), `{expr}` dize içi. Formatter bu token'ları **kaynak dilimiyle** basar; asla yeniden yazmaz.
5. **Boş satırlar:** En fazla bir ardışık boş satır; `{` hemen sonrası ve `}` hemen öncesi boş satır silinir; ardışık iki öğe/ifade arasında kaynakta bir boş satır varsa korunur; dosya başı/sonu boş satırı yok; boş dosya 0 bayt kalır, aksi hâlde dosya tek satır sonuyla biter (`trailing_newline`). Yalnız yorum içeren dosyada yorum(lar) korunur.
6. **Sıralama yok:** import'lar, öğeler, alanlar, seçenekler, kayıt alanları **yeniden sıralanmaz**; yorumların hangi öğeye bağlı olduğu sıralamayla bozulabilir, ayrıca `uw fix imports` (`fix.rs:1-6`) ayrı bir komuttur. Sıralama ancak ayrı, açık istekli bir lint/fix işi olur.
7. **`ms { }`:** Operasyonlar `MsOp`/`MsArg` olarak formatlanır; `neg|this_or_next|op` bitişik korunur, `$ad`, `:ad`, `regN`/`sN`/`posN` yazımları aynen.
8. **Kanonik hizalama yok:** Uzun ifadeleri `=` hizalamak için boşluk doldurulmaz (sadece girinti + kırma).

### 4.3 Uzun satırlar ve kırma

- `max_width` **yumuşak hedeftir** (StyLua'daki gibi "yaklaşık", `stylua.md:52`): sığan satır kırılmaz; sığmayan satır yalnız gramerin satır sonunu yuttuğu noktalardan kırılır.
- **Kırma noktaları (parser kanıtı):** `skip_newlines()` çağrılan yerler — `(`/`[` içi, virgülden sonra (`parse.rs:4393,4405,4417,4421`), ikili işleçten **sonra** (`or`/`and` `3809,3831`, karşılaştırma `3879`, bit `3912`, `+`/`-` `3959`, `*` `/` `%` `3986`), blok içi ifade sınırları. **Asla:** ikili işleçten önce, `return` ile değeri arasında (`parse.rs:3283-3289`), `not` ile işleniği arasında, iki ayrı ifade/öğe arasında (ikisini birleştirmek), atomik token içinde, yorum içinde, `RAW_RECORD_BODY` içinde.
- Kırık devam satırı bir ek girinti seviyesi alır; bir çağrı/parametre listesi sığmıyorsa her öğe kendi satırına iner (biçim kararı deterministik: "hepsi ya da hiçbiri", `biome` `FormatElement` grup sığma fikri, `biome.md:18`). Biçim bellek-içi (+%10 pay) yeterse tek satır, değilse çok satır kuralı uygulanır (kesin formül uygulama işinde testle sabitlenir).
- Yorum satırı **sarilmaz**; yorum içeren satırda kırma gerekirse yorum kendi token'ının ardından `line_suffix` olarak kalır (biome `LineSuffix` fikri, `biome.md:18`); güvenli yerleştirilemiyorsa dosya reddedilir. Trailing yorum sığmayan satırı kırmaya zorlamaz, taşan yorum kabul edilir (yorum asla kesilmez).

### 4.4 Yorum yerleştirme kuralları

- **Türler:** (a) *trailing* — anlamlı token'dan sonra aynı satırda, ardından `NEWLINE`; (b) *own-line* — satırda yalnız boşluk+`//`; (c) *ifade içi* — parantez/liste/çağrı içinde token'lar arasında; (d) *yönerge* — `// uw fmt: off`, `// uw fmt: on`, `// uw fmt: ignore`.
- **Temel kural:** Hiçbir yorum silinmez, eklenmez, metni değiştirilmez, yeni satır içine bölünmez; yorum bir **ifadeden/öğeden diğerine taşınmaz**. Gate 3 bayt eşitliği + sıra kontrolü bunu zorlar.
- *trailing*: ait olduğu anlamlı token'ın bulunduğu satırın sonunda kalır; önündeki kod-yorum aralığı tek boşluğa iner (yorumun kendi metni bayt-ayrı). Birden çok trailing yorum aynı satırda sırayla kalır.
- *own-line*: sonraki öğe/ifadenin girintisiyle basılır (blok kapanışından hemen önceyse iç blok girintisiyle); önceki boş satır en fazla bire iner. Yorumdan sonraki öğe aynı girintide değilse kaynak satır yapısı esas alınır; yorumlar arası boşluk en fazla bir boş satırdır.
- *ifade içi*: yorum içeren ifade **tek satıra birleştirilmez**; kaynak satır sonu korunur (kırma noktası orada kullanılabilir), yorum kendi yerinde kalır. Yorumun solunda/sağında token varsa kaynakta olduğu gibi kendi satırında mı/trailing mi olduğuna bakılır; ifade içinde own-line yorum satırı kaynak sırasını korur.
- **Yönergeler (öneri; core'da yalnız `//` yorumu vardır):**
  - `// uw fmt: off` ile `// uw fmt: on` arası (yönerge satırları dahil) **bayt-ayrı** basılır; `on` yoksa dosya sonuna kadar kapalı sayılır.
  - `// uw fmt: ignore` yalnız kendisinden sonraki öğeyi/ifadeyi bayt-ayrı basar (StyLua `ignore`, gdformat `off/on` fikri; `stylua.md:21`, `godot-gdscript-toolkit.md:20`). Tanınmayan `// uw fmt:` satırı sıradan yorumdur.
  - Yönerge tanıma birebir eşleşmedir (küçük harf, satır sonu boşluğu hariç); dize içinde geçmez; `off` bölgesi dışındaki kapı karşılaştırmaları `off` bölgesini de kapsar (token/yorum eşitliği trivially korunur).
- **Yerleştirilemeyen yorum:** Formatter bir yorumu güvenle basamıyorsa (ör. yalnız bir operatörün iki tarafı arasında sıkışmış ve ifade tek satıra zorlanıyorsa) satırı zorla çok satıra açar; bu da mümkün değilse `FormatRefusal::Gate`/özel ret → dosya değişmez. Sessiz taşıma/silme yasak.

### 4.5 Örnek (önerilen stil)

```uw
// önce
fn    topla( a:number,b : number )->number{
var x=a+b   // trailing yorum
return x
}
const RENK = #3FA34D
const ORAN = 150%
const HIZ = 15 per second // birleşik token aynen

// sonra
fn topla(a: number, b: number) -> number {
    var x = a + b // trailing yorum
    return x
}
const RENK = #3FA34D
const ORAN = 150%
const HIZ = 15 per second // birleşik token aynen
```

*(Örnekteki `fn`/`var`/`return`/`const` bağlamı core v0 sözdizimini gösterir; `->number` yazımının kabulü mevcut `parse.rs` kurallarına göredir; testler gerçek golden girdilerinden üretilir.)*

## 5. Dört kapılı güvenlik (her dosyada, daima)

Kaynak kalıplar: gdck'in dört koşullu güvenlik kapısı (`gdck.md:19`; "Nothing is written until the output has been checked"); gdtoolkit'in yorum korunumu + ağaç değişmezliği + biçim kararlılığı (`godot-gdscript-toolkit.md:20`); papyrus-fmt'in önemli token güvenlik ağı + ayrıştırılamayanı biçimlendirmeme (`papyrus-tools.md:22`); StyLua `verify_ast`'in sınırları (`stylua.md:18,51`, yalnız fikir). Kod alınmaz; kendi tiplerimizle yazılır.

| Kapı | Ne denetler | Nasıl | Başarısızlıkta |
|---|---|---|---|
| **K1 — Yeniden ayrıştırma** | Çıktı geçerli core v0'dır | `uw_core::parse(feature, path, &out)` → `Ok(_)` (hata yok); ayrıca CST parse'ında `ERROR_CHAR`/`ERROR` dışında tanı yok | Ret: dosya değişmez; neden = ilk hata `dosya:satır` |
| **K2 — Anlamlı token + kanonik AST/IR eşitliği** | Hiçbir token eklenmedi/silinmedi/değişmedi; ağaç aynı | (a) CST'den süzülen anlamlı token dizisi (`WHITESPACE`/`COMMENT`/`NEWLINE` hariç tüm token'lar) **kaynak metniyle bayt-özdeş** ve sıra aynı; (b) `parse(girdi)` ve `parse(çıktı)` `ast::File`'ları `span`/`line`/`path`/`source`/`warnings` soyulunca eşit; (c) proje/korpus düzeyinde opsiyonel güçlü kontrol: `lower` çıktısı satır taşıyan alanlar (`Scheduled.line`, `DialogLine.origin`, `NativeEdit.origin`, `ScriptOrigin.line/ops satırı`, `lib.rs:111-124,194-196,198-205,269-278`) normallenerek bayt-özdeş | Ret: ret nedeni + ilk farklı token indeksi / düğüm yolu |
| **K3 — Yorum kaybı yok** | Tüm yorumlar eksiksiz, aynı sırada, aynı baytlarla | CST'den toplanan `COMMENT` metinleri listesi (dosya sırası) girdi ve çıktıda **birebir eşit** (multiset değil, sıralı liste: taşımayı da yakalar); yorum içi baytlar (son boşlukları dahil) aynen | Ret: `CommentPersistence` benzeri neden, eksik/farklı yorum satırı |
| **K4 — Idempotentlik** | İkinci geçiş ilk çıktıyı değiştirmez | `format_text(&out, cfg)?.text == out` bayt-özdeş (K1–K3 de çıktı üzerinde tekrar sessizce geçer) | Ret: ilk fark satırı; biçim kuralı hatası sayılır, dosya değişmez |

- **Sıra:** K1 → K2 → K3 → K4; ilk düşen kapı raporlanır. Dosya değişmediyse `--write` hiçbir yazma yapmaz; LSP `null` döner; `Formatted { changed: false }` ise de yazma yapılmaz.
- **Neden bu kadar sıkı:** satır sonu anlamlıdır (`parse.rs:3-4,3281-3295`); bugünkü lexerin yorum/boşluk/`$` davranışı (`lex.rs:127-135,149-152`; `parse.rs:3564-3573`) sessiz kayıp riski taşır. K2(a) tek başına bile biçimlendirme değişikliklerini sınırlar; K2(b) parser'ın gerçekten aynı ağacı gördüğünü; K2(c) lowering'in aynı kit kodunu ürettiğini kanıtlar. AST'ye bağımlı sayısal dönüşümler (milli sabit nokta, 3+ hane yuvarlama) girdi/çıktı token metni aynı kaldığı için değişmez.
- **`--fast` yok (v1 önerisi):** Kapıları kapatan bayrak veri kaybı yüzeyini büyütür; gdck `--fast` sunsa da (`gdck.md:19`) bizim kural "asla bozmamak, yoksa yazmamak"tır (`ozet_derleyici.md:124`). Performans ölçümü gerekirse kapıların maliyeti ayrı ölçülür, kapatılmaz.
- **Kapı yalnız derleme-anı eşdeğerliğidir; oyun davranışı değil:** biçimlendirme kit girdisi/IR anlamını değiştirmez; oyunda denenecek bir şey yoktur.

## 6. CLI, yazma güvenliği ve yapılandırma

- **Komut yüzeyi (öneri; dprint CLI sözleşmesi envanteri rehber: `dprint.md:17,31`; gdck/papyrus bayrakları: `gdck.md:16`, `papyrus-tools.md:16`):**
  - `uw fmt [yollar…]` — **varsayılan okuma**: biçim gereken dosyaları listeler, hiçbir şey yazmaz; fark varsa çıkış 1, temiz 0, ret/hata 2. Yol verilmezse proje kökü/geçerli klasör (dizinlerde `.uw` taraması `uw_core::project::scan_project` kurallarıyla: gizli klasör, `target`, `node_modules`, iç proje ve kök `std` atlanır, `project.rs:188-230`).
  - `uw fmt --write [yollar…]` — diske yazar (açık izin); atomik, değişmeyen dosyaya dokunmaz; bir dosya ret alırsa o dosya değişmez ve çıkış 2, diğer dosyalar için rapor açıktır (dosya bazında `file: ret nedeni`).
  - `--check` — okuma kipiyle aynı, CI için açık ad; `--diff` — unified diff (okuma; `--check`i kapsar); `--json` — dosya başına NDJSON `{file, changed, ok, reason?}`; `--list-different`; `--fail-fast`; `--quiet`.
  - `--stdin [--name dosya.uw]` — girdiyi stdin'den alır, biçimlendirilmiş metni stdout'a verir; diske yazmaz; rette stdout boş, stderr'e neden, çıkış 2. `--lines A-B` — yalnız tamamen aralığa giren düğümleri biçimlendirir (aralık dışı baytlar aynen); `--stdin` veya dosya ile çalışır (dprint `--lines` ve StyLua aralık fikri, `stylua.md:19`; aralıkta tam olmayan ifade biçimlendirilmez).
  - `--indent spaces|tab`, `--indent-width N`, `--max-width N`, `--line-ending auto|lf|crlf`.
- **Çıkış kodları:** `0` temiz / yazma başarılı ve değişiklik yok; `1` okuma kipinde biçim farkı var (`--check`/`--diff`/varsayılan); `2` tamamlanamadı (argüman, G/Ç, UTF-8 değil, parse hatası, kapı ret). gdck 0/1/2 sözleşmesiyle uyumlu (`gdck.md:16`).
- **Atomik yazma:** `rename.rs::write_atomic` deseni birebir yeniden kullanılır (`rename.rs:697-738`): aynı klasörde `create_new` geçici dosya, `write_all`+`sync_all`, Windows'ta salt-okunur bitinin geçici olarak kaldırılıp geri konması, `rename` ile üzerine yazma, hata hâlinde geçici dosya temizliği. Uygulama işinde bu fonksiyon ortak modüle çıkarılır (şu an `rename.rs` içinde özel; `fix.rs` kendi yazıcısını kullanır, `fix.rs:24-56`). Proje kilidi `ProjectLock::hold` (`rename.rs:240-267`) aynı şekilde paylaşılır; iki `uw` süreci aynı projede iç içe yazmaz.
- **Yazma öncesi:** hesapla → dört kapı → `out != src` kontrolü → atomik yaz. Hata olursa dosya git'teki/eski hâliyle byte-özdeş kalır. Otomatik format-on-save yalnız istemci ayarıyla (editörün kendi özelliği) tetiklenir; `uw` kendiliğinden dosya yazmaz.
- **Yapılandırma:** v1 yalnız CLI bayrakları + gömülü varsayılanlar (§4.1); `uw.toml [fmt]` yok (parser `[section]`ı yok sayıyor, `project.rs:106-121`). Proje başına stil dosyası açmak "az seçenek" ilkesiyle çelişir; istenirse ayrı iş ve ayrı onay.

## 7. LSP formatting entegrasyonu (ve Studio)

- **Yetenekler (`initialize`):** mevcut 12 yetenek bloğuna (`lsp.rs:2822-2844`) `"documentFormattingProvider": true` ve `"documentRangeFormattingProvider": true` eklenir. `positionEncoding` v1'de açıkça `"utf-16"` (LSP 3.17 varsayılanı; istemci farklı teklif etse de sunucu UTF-16 döndürür) olarak bildirilebilir; en azından yanıtlar UTF-16'dır.
- **İstek işleyicileri:** `textDocument/formatting` → parametredeki `textDocument.uri` için `self.docs`'taki **bellek-içi tampon** (`didOpen` 2859-2865 / `didChange` 2867-2886) okunur; diskteki dosya okunmaz ve **diske yazılmaz**. `uw_fmt::format_text(&text, &cfg)`:
  - `Ok(Formatted { changed: false })` → `[]`;
  - `Ok(Formatted { changed: true, text })` → tek tam-belge `TextEdit { range: 0..belge sonu, newText }` (ya da değişen aralıklar için minimal `TextEdit` üreten diff; v1'de tam belge tek edit yeterli, biçim kapıları zaten tüm belgeyi doğruladı);
  - `Err(ret)` → `Value::Null` + `window/showMessage` (type 2 = Warning) `"uw fmt: <dosya>: <neden>"`; ekranı boş bırakmayan kısa neden.
- **`textDocument/rangeFormatting`:** `params.range` içindeki satırlara tamamen giren tam düğümler (öğe/ifade, gerekli leading trivia/yorumlar dahil) seçilir; seçim boşsa `[]`; biçimlendirme tam dosya kapsamında aynı `uw_fmt` üzerinden yapılıp yalnız o düğümlerin aralıkları değiştirilir, aralık dışı baytlar aynen kalır; aralık bir ifadeyi ortadan bölüyorsa düğüm büyütülmez, `[]` döner. K4 idempotentlik tam dosya ve aralık için de geçerli olmalıdır (aralık biçimlendirme ayrı test edilir).
- **Konum kodlaması — bugünkü açık:** `splice_range` karakter (Unicode scalar) indeksi sayar (`lsp.rs:1445-1489`, yorum satır 1447), `diag_to_json` sütunları `error::line_col` karakter sayımıdır (`lsp.rs:1522-1537`, `error.rs:66-85`), `initialize` `positionEncoding` bildirmez (`lsp.rs:2822-2844`). LSP varsayılanı UTF-16 olduğundan emoji/astral karakter içeren satırlarda istemciyle konum kayması mümkündür. Formatting için `uw_fmt` girdi/çıktısı bayt tabanlı olduğundan `LineIndex` yardımcısı (bayt ↔ 0-tabanlı satır, UTF-16 sütun; `\r\n`/`\n`; astral karakter iki birim) yazılır ve `TextEdit.range` buradan üretilir; mevcut `splice_range`/`diag_to_json`'ın düzeltilmesi ayrı küçük iş olarak not edilir (formatting işini bloklamaz, ama testte bilinir).
- **Studio:** S03 LSP istemcisi Monaco'ya `documentFormattingProvider`/`rangeFormattingProvider` bağlar; Studio ek kaynak kodu yazmaz, aynı `uw_fmt` API'si CLI/LSP üzerinden kullanılır (`ozet_derleyici.md:136`). Doğrudan Tauri komutu istenirse aynı `format_text` çağrılır, yine bellek-içi tampon + kullanıcının kaydetmesi.
- **LSP protokol testleri (`lsp.rs` çerçeveli test deseni, 29 mevcut test):** `initialize` yanıtında iki yetenek; `didOpen` farklı tampon + `formatting` isteği → `TextEdit` döner, **diskteki dosya değişmez**; zaten biçimli → `[]`; parse hatalı tampon → `null` + `window/showMessage`, tampon/diskten hiçbir şey değişmez; `rangeFormatting` seçili öğe; emoji/çok baytlı karakter içeren satırda `TextEdit` UTF-16 sütunları; CRLF belge; `didChange` sonrası istek güncel tamponu biçimlendirir.

## 8. Kayıp riskleri, geri dönüş ve lisans/atıf

| Risk | Neden tehlikeli (kanıt) | Önlem / test |
|---|---|---|
| Anlam kaybı: satır sonları | `return` değerini yalnız kendi satırında alır; deyimler satırla biter | K1–K2, `return`/uzun ifade/`else` golden'ları; kırma yalnız `skip_newlines` noktalarında (§4.3) |
| Yorum kaybı / taşınması | Bugünkü lexer `//`'yi atar; yorumlar ifade ortasında olabilir | CST `COMMENT` bayt-ayrı; K3 sıralı liste; `// uw fmt: off/on/ignore`; yorum yerleştirme birim testleri |
| Bitişiklik bozulması | `150 %` `Percent` olmaktan çıkar (`lex.rs:343-351`); `ad #2` başka token; `guard_ {i}` kayıt gövdesi sayılır (`parse.rs:1501-1503`); `$ ad` kurtarma düşer (`parse.rs:3569`) | Bu token'lar atomik kaynak dilimiyle basılır; K2 token eşitliği; özel golden'lar |
| Ham kayıt gövdesi | `Override.record` kaynak dilimini birebir taşır (`parse.rs:2139-2144,2118`) | `RAW_RECORD_BODY` bayt-ayrı; içine formatter girmez; K2 AST `record` eşitliği |
| Dize `{expr}` ve kaçışlar | Dize içi alt-lex (`parse.rs:4559`), kaçışlar; formatter içeriği değiştirirse anlam değişir | Dize atomik; içine dokunulmaz; K2 `Text{parts}` eşitliği |
| Sayı/ölçü/renk yazımı | Lexer sabit nokta/ yuvarlama yapar (`lex.rs:1-5,323-341`); AST değerinden yazmak farklı yazım üretir | Token kaynak dilimi kullanılır, AST değerinden asla |
| CRLF/karışık/BOM/`\r` | Windows'ta 31 CRLF örnek; harness `norm` CRLF farkını gizler (`golden.rs:51-54`); gdck hep LF'e çevirir (`gdck.md:51`) | `Auto` politika + açık bayrak; testler ham baytla (`norm` yok); BOM korunur, eklenmez; mixed → çoğunluk; golden çiftlerinde CRLF/LF |
| Uzun satır kırması | Yanlış noktada kırma ifadeyi böler/yanlış ayrıştırır | Kırma yalnız gramer izinli noktalarda; K1–K2 her golden'da |
| `new`/kayıt alanları | Eski `alan değer` yazımı ve virgüller (`parse.rs:1858-1940`); `record_id_ident` şablonu | CST düğümleri alan/şablon ayrımı korur; `{` sonrası `=` ya da tek boşluk; golden'lar |
| Parser kayması (çift gramer) | Aşama 0–2'de `parse.rs` ve CST ayrı; yeni dil özelliği CST'ye eklenmezse biçimlendirme reddi/eski davranış | Aşama 1 corpus fark testi CI kapısı; swap (aşama 3) için tanı eşitliği kapısı; reddetmek güvenli (yanlış biçimlendirmez) |
| Rowan alpha/unsafe/!Send | `rowan.md:21,46-48` | `=0.18.0-alpha.2` pin; `cargo-deny`/gözden geçirme; imleç iş parçacığına taşınmaz, yeşil ağaç paylaşılır; pilotta ölçülür |
| LSP UTF-16 | Sunucu bugün karakter indeksi kullanıyor (`lsp.rs:1445-1489`); emoji'de aralık kayar | Yeni `LineIndex` UTF-16; emoji/astral + CRLF + disk-dokunulmazlık LSP testleri; `positionEncoding: utf-16` |
| Kullanıcı verisi / `--write` | İlk diske yazan biçimlendirici; veri kaybı en ağır hata | Varsayılan okuma; dört kapı; atomik yazma + ProjectLock (`rename.rs:697-738,240-267`); değişmeyene dokunma; rette yazma yok; geçici dosya testleri |
| Golden telaşı | Biçimlendirici testleri mevcut `expected.*` dosyalarını güncellerse lowering diff'i bury olur | Formatter testleri ayrı klasörde (`uw_fmt/tests/fmt/`), `UW_BLESS` kullanmaz; korpus testi golden girdilerini **okur**, mevcut golden dosyalarına yazmaz |
| `uw.toml` `[fmt]` beklentisi | Parser `[section]`ı yok sayar (`project.rs:106-121`) | v1'de yok; dokümanda açık; istenirse ayrı iş |

**Geri dönüş planı:**
1. Bu belge onaylanmazsa hiçbir kod yazılmaz; mevcut durum değişmez.
2. **Pilot kapısı başarısız olursa (5–8 gün sonunda yeşil değilse):** `crates/uw_cst` workspace'ten çıkarılır/kaldırılır; `uw_core` hiç dokunulmadığı için geri alınacak bir şey yoktur. Formatter yarım sürülmez. Alternatif ancak ayrı onayla: (a) rowan sürüm/sabit hatası ise sürüm pinini değiştir veya `green` yapısını kendi kodumuzla yaz (pahalı, önerilmez); (b) "lexerin attığı trivia'yı AST span'larından yeniden bağlama" yolu ancak ayrı bir tasarımla, testle denenir — satır sonu/yorum güvenliği bu yüzden şüpheli olduğundan varsayılan değildir (`ozet_derleyici.md:132`).
3. **Formatter yayına çıktıktan sonra hata görülürse:** `fmt` komutu ve LSP yetenekleri tek commit ile kapatılabilir (`uw fmt` hiçbir dosya biçimi/`uw.lock` şeması üretmez; biçimlenmiş kaynak da geçerli koddur, kullanıcıda veri göçü yoktur). Kullanıcı dosyaları atomik yazma ve dört kapı nedeniyle rette zaten değişmemiştir; `git diff` ile geri dönüş serbesttir. Otomatik yedek/geri alma altyapısı v1'de yoktur (git vekil; istenirse ayrı iş).
4. **Aşama 3 (`parse` devri) geri dönüşü:** tek commit revert; `parse.rs` ve golden'lar aynı kaldığından eski davranışa anında dönülür.

**Lisans ve atıf (bu görevde dosya değişmez; uygulama işinde yapılacaklar):**
- `rowan` (MIT OR Apache-2.0; `rowan.md:9,24-28`) bağımlılık olarak eklenirse `Cargo.toml` + `Cargo.lock` kaydı ve **`THIRD_PARTY_NOTICES.md`'ye atıf satırı** gerekir; dosya bugün kökte yok (ölçüm), B03 lisans işiyle birlikte oluşturulmalıdır. `proptest` (MIT OR Apache-2.0, dev-dep) ve `insta` (Apache-2.0, dev-dep) için de aynı bildirim.
- **Fikir/kalıp referansı (kod kopyalanmaz):** gdck ve gdck-format (MIT OR Apache-2.0; dört kapı, trivia/Wadler, `--fast`/çıkış kodları — `gdck.md:9,17,19,28`), papyrus-tools/papyrus-fmt (Apache-2.0; tek stil, token güvenlik ağı, ayrıştırılamayanı biçimlendirmeme — `papyrus-tools.md:9,22,30`), rust-analyzer (MIT OR Apache-2.0; olay parser/rowan/`(T, tanılar)` — `rust-analyzer.md:9,18-19`), ruff (MIT; yorum modülü ve snapshot disiplini — `ruff.md:3,20,34`), biome (MIT OR Apache-2.0; `FormatElement`/`CheckReformat` — `biome.md:3,18-19`), gdtoolkit (MIT; üç kapı, `off/on`, `--check/--diff/--fast` — `godot-gdscript-toolkit.md:3,20`), dprint (MIT; CLI sözleşmesi — `dprint.md:31`). Yine de ilk tercih tüm bu kalıpları kendi Rust tiplerimizle sıfırdan yazmaktır; bir kod parçası uyarlanırsa dosya başında telif + lisans + değişiklik notu ve `THIRD_PARTY_NOTICES.md` satırı zorunludur. gdck'in `style-guide/*.gd` fixture'ları CC BY 3.0'dır, alınmaz (`gdck.md:29`); papyrus-tools'un oyun stdlib tabloları/PEX fixture'ları alınmaz (`papyrus-tools.md:31`).
- **`StyLua` MPL-2.0: kod, test snapshot'ı, yardımcı fonksiyon alınmaz** (`stylua.md:3,9,28`); yalnız davranış/CLI fikri (verify, `--check`, aralık, ignore) kaynak bağlantısıyla anılır. GPL/LGPL/lisanssız hiçbir kaynak kullanılmaz.
- Bu görev yalnız tasarım belgesidir; hiçbir üçüncü taraf kodu/snapshot'ı alınmadı.

## 9. Adım adım uygulama planı ve tahmini gün

| # | Adım | Çıktı / kabul | Gün (kaynak; bu belgenin alt dağılımı **tahmin**) |
|---|---|---|---|
| 0 | Bu tasarım ve sözleşme (L07) | `FMT.md` + `HARITA.md` satırı; onay | 0,5–1 (rapor: `ozet_derleyici.md:147`) — bu görev |
| 1 | `uw_cst` pilotu: `rowan` pin + tam-kapsamlı lexer + olay parser + trivia/`ERROR`/`gap` + `ast_view` fark testi | §3.5 aşama 0–1 kapıları yeşil; `uw_core`/golden değişmemiş; `tree.text()==source`; `lex_full` süzgeci == `lex` | 5–8 (rapor: `rowan.md:40`) |
| 2 | `uw_fmt` çekirdeği: `FormatConfig`, trivia/yorum yerleştirme, Wadler doc, atomik bölgeler, dört kapı, `FormatRefusal` | Golden çiftleri + korpus (aşağıda §10) yeşil; K1–K4 her çıktıda | 10–20+ toplamın çekirdek kısmı (rapor: `ozet_derleyici.md:128,147`; alt dağılım tahmin) |
| 3 | Golden + korpus + proptest: `uw_fmt/tests/fmt/` çiftleri, 340 golden biçimlendirme korpusu (20 `error_*` değişmez), `proptest` idempotence/korunum, isteğe bağlı `insta` snapshot'ları (ret/diff/JSON) | §10 kabul komutları yeşil; regresyon tohumları repoda | proptest 1–2 + insta 0,5–1 (rapor: `ozet_derleyici.md:147`) |
| 4 | CLI `uw fmt` + yazma güvenliği + config: kollar, çıkış kodları, `--check/--diff/--json/--stdin/--lines/--write`, atomik yazma + `ProjectLock` paylaşımı, stdin/dizin testleri | CLI testleri yeşil; rette disk bayt-özdeş; okuma varsayılanı | 2–4 (tahmin; `gdck.md:41` benzeri CLI işiyle uyumlu) |
| 5 | `uw lsp` formatting + range formatting + UTF-16 `LineIndex` + protokol testleri | `initialize` iki yeni yetenek; bellek-içi tampon; emoji/CRLF/disk-dokunulmaz testleri; mevcut 29 LSP testi yeşil | 2–4 (rapor benzeri: `gdck.md:42`) |
| 6 | Belge/kullanıcı yüzü (uygulama işinde): kılavuz/`CHANGELOG`/`THIRD_PARTY_NOTICES.md`/gerekiyorsa `uw fmt --help`; oyun deneyi yok | Kullanıcı akışı bir kez gerçekten denendi (ör. bir örnek kopyada `--check`, `--write`, `--stdin`, editörde Format) | 0,5–1 (tahmin) |
| 7 | (Ayrı iş, onayla) `uw_core::parse` CST'ye devri + `uw_core::lex` tek lexer; sonra LSP `didChange` CST | §3.5 aşama 3: 340 golden + 22 parse testi + fuzz tohumları bayt-özdeş tanıyla yeşil | 3–5 (tahmin; raporda ayrı kalem yok) |

**Toplam (1–6): ~15–25 gün** (rapor ufku: `rowan.md:41`, `ozet_derleyici.md:147`; bu görevde ölçülmedi, **tahmin**). Sıra bağımlılığı: 1 → 2 → (3,4,5 paralel yürüyebilir; CLI/LSP aynı API'yi çağırır) → 6; 7 ayrı onay.

## 10. Test stratejisi (kabul ölçütleri)

1. **Golden girdi/çıktı çiftleri (`crates/uw_fmt/tests/fmt/<ad>/{input.uw, expected.uw}` + isteğe bağlı `config.toml`/`refusal.txt`):** her çiftte `format_text(input) == expected`, dört kapı koşulur, `format(expected) == expected` (K4). Kapsanacak özel durumlar: satır başı / satır sonu / ifade içi / blok içi yorumlar; `// uw fmt: off/on`, `ignore`; CRLF, LF, karışık, BOM, yalnız `\r`; tab/boşluk karışık; Türkçe + emoji + çok baytlı Unicode; `"Merhaba {ad}"` ve kaçışlı dizeler (`\"`, `\\`, `\{`, `\n`); `#3FA34D` renk ve `ad#2`; `150%`, `15 per second`, `6 hours`, `0.1239`; `guard_{i}` ve `new` kaydı `alan değer`/`alan = değer`; `override <kayıt> { <ham layout> }`; `ms { (op, $g, :l, reg0) }`; derin iç içe ifade (`MAX_DEPTH`/`MAX_EXPR_DEPTH` sınırına yakın geçerli örnek); boş dosya; yalnız yorum; trailing newline yok/varken; `return` değersiz/değerli; uzun satır kırma (çağrı, parametre listesi, ikili zincir, trailing yorumlu satır); reddedilmesi beklenen bozuk/legacy dosyalar (`refusal.txt`: parse hatası, kapı ret nedeni; çıktı = girdi).
2. **340 golden biçimlendirme korpusu (`crates/uw_fmt/tests/corpus.rs`):** `uw_core/tests/golden/` girdileri **okunur** (golden dosyaları yazılmaz, `UW_BLESS` kullanılmaz). Her vaka golden harness'ının `sources()` bölmesiyle özellik(lere) ayrılır (`golden.rs:6-9,44-75`); normal vakalarda her özellik `format_text` ile biçimlendirilir → K1–K4 + ikinci geçiş; biçimlenmiş kaynaklar lowering edilip orijinalle **satır taşıyan alanlar normallenmiş** dump kıyaslanır (bayt-özdeş; `lib.rs:111-124,194-196,198-205,269-278`) ve iki lowering determinizmi korunur (`golden.rs:13`). 20 `error_*` vakası `parse` `Err` → `format_text` ret, **çıktı girdiyle bayt-özdeş**. Ayrıca düz dosya olarak biçimlendirilebilen her `input.uw` ve `examples/` 111 `.uw` + `std/` 10 `.uw` için K1–K4; `examples`/`std` için lowering/check çıktısı satır-normalleştirilmiş eşitlik testi (atlas gerektiren proje testleri mevcut golden kit atlasıyla `tests/fixtures/` üzerinden veya `examples` projeleriyle sınırlı tutulur).
3. **Özellik tabanlı testler (`proptest`, dev-dep; MIT OR Apache-2.0, taslak `proptest.md:9`):** (a) rastgele geçerli/bozuk UTF-8 (dahil astral, kontrol karakterleri, `\r`, `\n`, BOM) → `format_text` asla paniklemez; `Ok` ise K1–K4 ve `out` UTF-8 geçerli; `Err` ise çağıran hiçbir şey yazmaz; (b) korpus parçalarından türetilen geçerli girdilerde rastgele boşluk/yorum ekleme → `Ok` ise token dizisi ve yorum listesi korunur, `format(Ok)` sabit nokta; (c) `format(input)` optimizasyonu: `Ok` çıktıda en fazla bir boş satır, trailing boşluk yok (yorum içi hariç), final newline sözleşmesi. `proptest-regressions/` tohumları repoda; CI'da `PROPTEST_CASES` sınırlı (rapor: `ozet_derleyici.md:142,217`).
4. **CLI ve yazma güvenliği testleri:** geçici klasörlerde (mevcut `rename.rs`/`fix.rs` test deseni): okuma varsayılanı hiçbir dosyayı değiştirmez; `--check` temiz → 0, fark → 1, parse hatalı → 2 + stderr neden; `--write` yalnız değişen dosyayı atomik yazar (geçici dosya kalmaz), ikinci `--write` hiçbir baytı değiştirmez; salt-okunur dosya davranışı; aynı projede `ProjectLock` çakışması; `--stdin` stdout'a yazar/diske dokunmaz; `--lines` aralık dışı baytları korur; `--diff` unified diff; `--json` NDJSON satırları; dosya zaten biçimliyse `mtime`/içerik değişmez.
5. **LSP testleri:** §7'deki liste; mevcut 29 test ve `initialize` yetenek doğrulamaları yeşil kalır; yeni testler aynı çerçeveli JSON-RPC test desenini kullanır.
6. **CST/lexer testleri (`uw_cst`):** tam-kapsam lexer birim testleri (her token türü, `//`, BOM, `\r`, `$`, bilinmeyen karakter, `150%`, `15 per second`, `6 hours`, `0.1239`, `x#2`, `#3FA34D`, `{expr}` dize, kapanmamış dize/yorum); `tree.text()==source` golden'ları; bozuk girdi saldırıları (boş, yalnız `\n`, 10k derinlik reddi, kapanmamış `{`, yarım `//`, legacy `#`/`/* */`, CRLF/BOM, çok baytlı); `gap` komşuluk testleri (`guard_{i}` vs `guard_ {i}`, `$ad` vs `$ ad`); `attempt` geri alma; `lex_full` süzgecinin `uw_core::lex` ile eşitliği (korpus).
7. **Mevcut testler ve belge kapısı:** `cargo test -p uw_core` (parse/lower/golden) ve `cargo test -p uw_cli --bin uw` (lsp alt kümesi dahil) yeşil; yalnız belge değişen bu görevde `cargo test --test docs_map -p uw_cli -q`. Ağır workspace/release koşturulmaz (AGENTS hibrit kuralı).
8. **Kullanıcı akışı (testin geçmesi kullanım kanıtı değildir):** örnek bir kopyada `uw fmt --check`, `uw fmt --diff`, `uw fmt --write`, `--stdin`, editörde Format Document bir kez gerçekten denenir; ret mesajının sade anlaşıldığı görülür.

## 11. Doğrulanamayanlar, açık kararlar (onay için)

- **Doğrulanamadı:** `rowan 0.18.0-alpha.2`nin bu makinedeki `rustc 1.100.1` ile derlenmesi (denenmedi; rapor MSRV bildirmiyor, `rowan.md:46`); CST pilotunun ve formatter'ın gerçek süresi/belleği (ölçülmedi); raporlardaki gün tahminleri (aktarım); `uw_syntax` legacy emeklilik tarihi (G durağına bağlı); Studio'nun bugünkü `formatting` desteği yalnız kaynak taramasıyla "yok" görüldü (çalıştırılarak sınanmadı).
- **Onay bekleyen tasarım seçimleri:** varsayılan stil (4 boşluk, `max_width = 100`, `line_ending = auto`); `// uw fmt: off/on/ignore` yönerge sözdizimi (core'da `#` yorum değildir, `//` tek yorumdur); `--fast` olmaması; v1'de `uw.toml [fmt]` olmaması; LSP'nin istemci girinti seçeneklerini yok sayması; `uw_cst` + `uw_fmt` ayrımı; aşama 3 (`parse` devri) ayrı iş.
- **Bilerek kapsam dışı:** sıralama/codemod (`uw fix`'in işi), `.uwfmt.toml`/ignore dosyası (ilk sürümde tüm `.uw` dosyaları; gerekirse `--exclude`), dprint Wasm eklentisi (`dprint.md:33`), format-on-type, artımlı önbellek (dprint `dprint.md:17`; önce ölçüm), `uw_syntax` legacy dosyalarını biçimlendirme.
- **Oyunda denenecek:** Yok — geliştirici aracı; oyun içi davranış ve kit çıktısı değişmez.
