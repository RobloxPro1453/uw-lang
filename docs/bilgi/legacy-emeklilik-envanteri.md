# Legacy emeklilik envanteri — kalan kullanıcılar ve silme sırası

> Durum: ölçüm belgesi (SAL-A16, plan §4). Kod değişikliği yok; yalnız sayım ve sıra.
> Taban: **`6db0324`** commit ağacı. Çalışma kopyasındaki eşzamanlı şerit değişiklikleri
> sayıma girmez — bütün sayımlar taban ağacına sabitlidir (`git grep … 6db0324 -- …`).
> "Legacy" = eski hat: `uw_syntax` (ayrıştırıcı, 3.162 satır) → `uw_check` ön ucu →
> `uw_lower` (eski düşürme). Karşıtı: çekirdek hat (`uw_core` + `core_build`).

## 1. Yöntem (komutlar)

Oluşum (occurrence) sayıları — önceki sayımla (112 / 104 / 117) aynı yöntem, tabanda birebir tuttu:

```powershell
git grep -h -o -E 'uw_syntax::' 6db0324 -- crates | Measure-Object -Line   # 112
git grep -h -o -E '\bls::'      6db0324 -- crates | Measure-Object -Line   # 104
git grep -h -o -E 'uw_lower::'  6db0324 -- crates | Measure-Object -Line   # 117
```

Satır sayıları için `-n`'li biçim: `git grep -n -E 'uw_syntax::' 6db0324 -- crates`.

**Prod/test kuralı:** `crates/*/tests/` altındaki satırlar testtir; `src/` içindeki satırlar,
dosyanın `#[cfg(test)]` aralığının dışındaysa prod, içindeyse testtir. Tabandaki aralıklar:
`uw_check/src/lib.rs` 3063–sonu, `uw_cli/src/build.rs` 858–1165 + 1167–sonu,
`uw_cli/src/core_build.rs` 1129–1132 (tek fonksiyon! `to_patches` sarmalayıcısı) + 1938–sonu,
`uw_cli/src/legacy_conv.rs` 823–sonu, `roundtrip.rs` 321–sonu, `words.rs` 308–sonu,
`uw_decomp/src/decompile.rs` 638–sonu, `uw_decomp/src/lib.rs` 131–sonu,
`uw_lower/src/lib.rs` 381–sonu, `uw_syntax/src/lib.rs` 2425–sonu.
Yorum satırındaki (`//` ile başlayan) oluşumlar ayrıca işaretli; başlık sayıları ham toplamdır.

## 2. Başlık sayımları (taban 6db0324)

| Örüntü | Oluşum | Satır | Dosya | Prod (kod+yorum) | Test (kod+yorum) |
|---|---|---|---|---|---|
| `uw_syntax::` | **112** | 109 | 14 | 65 (63+2) | 47 (44+3) |
| `\bls::` (yalnız `legacy_conv.rs`) | **104** | 97 | 1 | 104 (102+2) | 0 |
| `uw_lower::` | **117** | 112 | 3 | 87 (84+3) | 30 (30+0) |

Önceki sayımlar (112 / 104 / 117) tabanda **değişmemiş** — bu hat şu an kıpırdamıyor;
aşağıdaki kırılım yenidir.

### `uw_syntax::` dosya dosya (oluşum)

| Dosya | Prod | Test |
|---|---|---|
| `crates/uw_check/src/lib.rs` | 57 kod + 1 yorum (satır 96) | 29 kod (`mod tests` 3063–) |
| `crates/uw_cli/src/build.rs` | 3 kod (144, 783, 787) | 0 |
| `crates/uw_cli/src/core_build.rs` | **1 kod (1355 — prod!)** | 0 |
| `crates/uw_cli/src/legacy_conv.rs` | 0 (bkz. `ls::`) | 1 kod (828, test yardımcısı) |
| `crates/uw_cli/src/roundtrip.rs` | 1 kod (195) | 0 |
| `crates/uw_cli/src/words.rs` | 1 kod (291) | 0 |
| `crates/uw_decomp/src/decompile.rs` | 0 | 4 kod + 1 yorum (851) |
| `crates/uw_decomp/src/lib.rs` | 1 yorum (4) | 0 |
| `crates/uw_cli/tests/golden.rs` | — | 2 |
| `crates/uw_cli/tests/migrate_locks.rs` | — | 1 kod (79) + 1 yorum (13) |
| `crates/uw_cli/tests/naming.rs` | — | 1 |
| `crates/uw_cli/tests/structured.rs` | — | 2 |
| `crates/uw_decomp/tests/core_spellings.rs` | — | 1 kod (58) + 1 yorum (2) |
| `crates/uw_syntax/tests/adversarial_limits.rs` | — | 3 |

### `uw_lower::` dosya dosya (oluşum)

| Dosya | Prod | Test |
|---|---|---|
| `crates/uw_check/src/lib.rs` | 79 kod + 2 yorum (96, 227) | 30 kod |
| `crates/uw_decomp/src/lib.rs` | 5 kod (`to_raw` imzası+gövde, 106–119) | 0 |
| `crates/uw_lower/src/lib.rs` | 1 yorum (10) | 0 |

### Gizli yüzeyler (sayıma girmeyen ama silmeyi bağlayanlar)

1. **`ls::` takma adı (104 oluşum, tamamı prod):** `legacy_conv.rs:42`
   `use uw_syntax as ls;` — `uw_syntax::` araması bu dosyada yalnız 1 (test satırı) bulur.
   Gerçek legacy kullanımı 104'tür; dosyada ikisi yorumdur (258, 274).
2. **Çıplak içe aktarım (`uw_check`):** `uw_check/src/lib.rs:20,22` 14 adı çıplak alır
   (`Arg, Block, Cond, DialogLine, Expr, FieldValue, File, Ident, Item, Member, Place,
   Stmt, When, Call`). Prod bölümünde bu adların `::` öneksiz kelime oluşumu ~281'dir
   (en kalabalık: `Cond` ~62, `Expr` ~44, `Arg` ~43, `Stmt` ~38 — kelime sayımı, yaklaşık).
   Yani 87 oluşumluk `uw_syntax::` sayısı gerçek bağlılığı olduğundan küçük gösterir.
3. **`uw_lower::{Op, Value}` yeniden aktarımı:** gerçek tipler `uw_patch`'tedir
   (`uw_lower/src/lib.rs:11` `pub use uw_patch::{Op, Value}`). `uw_decomp::to_raw`'ın
   5 oluşumu da bu takma yoldandır — yol değişikliği, tip değişikliği değil.
4. **Yorum oluşumları toplamı küçük:** `uw_syntax::` 5, `uw_lower::` 3, `ls::` 2.
   Silme anında yorumlar da koda gömülü belgeleri etkiler ama engel değildir.

## 3. Prod giriş noktaları (legacy hattı kim, nereden çağırıyor)

Yönlendirme: `crates/uw_cli/src/main.rs:461` — `is_core_project` (`core_build.rs:44`,
klasörde `mod ` ile başlamayan `main.uw` var mı) değilse eski `build::run` hattı.

| # | Çağıran (taban) | Ne |
|---|---|---|
| P1 | `build.rs:139` `check_sources` (144, 783 `uw_syntax::parse`; 166 `uw_check::check_with_schemas`) | Legacy derleme kapısı; yerleşik `lib/core.uw` + mod dosyaları |
| P2 | `check.rs:86–109` `check_folder` | `uw check` legacy kolu; bulgular + `legacy_conv` ile çekirdek denetimi |
| P3 | `build.rs:356–362` (`build_checked_with` kuyruğu) | Legacy klasörde derleme öncesi çevrilmiş çekirdek denetim kapısı |
| P4 | `legacy_conv.rs` tamamı (1.020 satır; prod 822'ye dek, test 823–) | Yalnız **denetim için** çevirici; çağıranlar P2/P3. `mod legacy_conv` `main.rs:14` |
| P5 | `build_project.rs:71,388,940` `word_sources` | Proje derlemesi kelime kaynaklarını legacy `Source` olarak üretir |
| P6 | `words.rs:291` (`parse_sources` üzerinden) | Kelime listesi, `Item::Fn` adlarını legacy ağaçtan toplar |
| P7 | `roundtrip.rs:195–196` | `uw roundtrip`: `parse_block` + `uw_check::check_block_with` |
| P8 | **`core_build.rs:1355`** | Çekirdek hattın **prod** içinde legacy ayrıştırıcıya tek bağımlılığı: eklenmiş `new … like …` kayıt metnini (`format!("{} {} like {} {{{}}}\n")`, 1353) legacy `parse` + `check_with_schemas` (1355–1360) ile yeniden okur. Silme sırası için kritik (K6) |
| P9 | `uw_check` ön ucu (`check` 2168, `check_with_schemas` 2175, `check_block*` 3021/3029; `Source` 290) | `uw_lower::lower/lower_from` çağırır (582, 1410) |
| P10 | `uw_decomp::to_raw` (`lib.rs:106`) | Prod ama yalnız `uw_patch` tiplerini `uw_lower::` yoluyla alır (Madde 2.3) |

`uw_check` **bir bütün olarak silinemez** (K7): `uw_patch` tiplerini yeniden aktarır
(`lib.rs:303` — `Checked, Patch, Op, Value, Action, NewTrigger, NewDialogLine,
NewOption, OptionPlace`) ve `uw_record_patch` işlevlerini (`306`). Prod tüketiciler:
`uw_emit` (`use uw_check::{…}` `uw_emit/src/lib.rs:13`), `core_build.rs:18`,
`build.rs` (`Checked/Patch/Value` türevleri). Emekli olan, `uw_check` içindeki legacy
**ön uç**tur (CRLF değil): `Source` + `check*` + `Ctx` makinesi (prod gövde ~3.062 satırın
büyük kısmı) ve onun `uw_syntax`/`uw_lower` bağımlılıkları.

Bağımlılıklar (taban `Cargo.toml`): `uw_check → uw_syntax, uw_lower`;
`uw_cli → uw_syntax, uw_check`; `uw_decomp → uw_lower` prod + `uw_syntax` yalnız
dev-dependencies; `uw_emit → uw_check` (yalnız yeniden aktarılan patch tipleri için);
`uw_lower → uw_diag, uw_patch`; `uw_syntax → uw_diag`.

## 4. Test yüzeyi

| Test | Legacy bağı |
|---|---|
| `crates/uw_cli/tests/golden.rs` + 28 altın klasörü (`tests/golden/*/`, 68 dosya) | Legacy hat kasaları; `save_values`, `area_enter`, `condition_words` boşlukları da burada (§5) |
| `crates/uw_cli/tests/migrate_locks.rs` | Legacy + çekirdek kilit geçidi karşılaştırması (79) |
| `crates/uw_cli/tests/naming.rs`, `structured.rs` | `parse_block` + `check_block` round-trip'leri |
| `crates/uw_decomp/tests/core_spellings.rs` | İki okuyucuyu karşılaştırır — göçün ölçüm aleti (58) |
| `crates/uw_syntax/tests/adversarial_limits.rs` | Crate'in kendi testi; crate silinirse birlikte gider |
| `#[cfg(test)]` gövdeleri: `uw_check` (29+30 oluşum), `uw_lower` (381–854), `uw_decomp/src/decompile.rs` (638–, 5 oluşum), `legacy_conv` (823–) | İlgili crate/modülle birlikte emekli olur |

Çekirdek altınları ayrıdır: `crates/uw_core/tests/golden/` 125 klasör (taban) — bu
envantere girmez.

## 5. Çekirdek boşlukları: attempt / require / area / save / $global

Ölçüm alanı: tabandaki 218 izlenen `.uw` dosyası (`git ls-tree`, `*.uw`).

### 5.1 `attempt` — `.uw` kullanımı **0**

- Legacy: `uw_syntax::Stmt::Attempt` (`lib.rs:221–223`;
  ayrıştırma `attempt_stmt` 2036–2064), `uw_check` kolu (734), düşürme
  `uw_lower::Stmt::Attempt` (`lib.rs:70`) → `try_begin/else_try/try_end`
  (`uw_lower:189–198`). Anlam: Native `try_begin` kolları; ilk kolun `require`ları tutarsa o kol işler.
- Çekirdek (taban): `ast::Stmt`'te karşılığı yok; yazılış ancak el ile `if` ya da `ms{}`
  ham `try_begin` ile. `legacy_conv.rs:377–383` denetimde kolları düzleştirir (anlam korumaz).
- Plan: SAL-B12 (G3a) çekirdeğe taşıma şeridi. Kapanışı beklemeden veri taşıması gerekmez (kullanım 0).

### 5.2 `require` — `.uw` kullanımı **0**

- Legacy: `uw_syntax::Stmt::Require` (`lib.rs:218–220`); düşürmede `uw_lower:124`
  koşulu kol başına satır içi yazar (tutmazsa bloğun kalanı işlemez).
- Çekirdek: `Stmt::Require` yok; muadili kalan gövdeyi `if` içine almak.
  `legacy_conv.rs:369–374` denetim için boş gövdeli sözde `If` üretir (sonraki satırları korumaz).
- Plan: B12'deki "`require` kararı" (§5.1 ile aynı şerit).

### 5.3 `area` + `on enter <area>` — yalnız 2 legacy altın girdisi

- Legacy: `Item::Area` (`uw_syntax:101–103`) + `Item::AreaEnter` (`104–106`);
  `uw_check` alanları toplar (2246–2280, ≥3 köşe, tek tanım) ve tetiği kurar (2839–2865):
  0,25 saatlik simple-trigger ile nokta-içinde-çokgen örneklemesi.
- Çekirdek: `Area` öğesi / alan-olayı yok. `legacy_conv.rs:713–717` alanı **atlayıp sayar**
  (`skipped_legacy` sayacına girer, `check.rs:94–109`); `AreaEnter`'ı sözde
  `On{event:[enter, area]}`'ye çevirir (718–742).
- Kullanım: `tests/golden/area_enter/input.uw:5,7` ve `condition_words/input.uw:11,13`.
  Başka `on enter { … }` yazılışları menü/ekran koludur, alan değildir.
- Taşıma maliyeti: çekirdekte alan desteği **yok**; ya yeni destek, ya `every` +
  elle nokta-çokgen hesabı. İki altın girdisinden biri emekli ya da yeniden yazılır (K2).

### 5.4 `save` — 1 altın dosyası, 2 satır

- Legacy: `Item::Save` (`uw_syntax:93–95`): oyun başında bir kez yazılan, kayıtta yaşayan
  `$global`. `uw_check` ad çakışmasını reddeder (2204–2243; op/sabit/kit adı ise E0217),
  başlangıç değerini toplar (2283–2284) ve çıplak adı `$<name>` okur (`lib.rs:906`).
- Çekirdek: `var` karşılığı kısmi — `legacy_conv.rs:699–706` denetimde `VarDecl{init}`'e
  çevirir ama çekirdek `var`'ı özellik-kapsamlıdır (adı mangled global'e gider); çıplak ad
  `$name` demek değildir. Ad değişimi olmadan birebir taşıma yok (K3).
- Kullanım: `tests/golden/save_values/input.uw:5–6` (`save rich`, `save gold`);
  çıplak ad kullanımları aynı dosya 9–12, 18.

### 5.5 `$global` — çekirdekte yalnız `ms{}` içinde

- Legacy: `Arg::Global` (`uw_syntax` Arg, 312) — normal konumda atama hedefi, operand, koşul.
- Çekirdek (taban): normal ifadede `$name` yok; yalnız `ms{}` ham bloğunda
  `MsArg::Global` (`ast.rs:451–452`; ayrıştırıcı kurtarması `parse.rs:2821–2837`,
  kodun kendi K-notu: "give the lexer a `$name` token and delete this rescue", 2836).
  `legacy_conv.rs:249–252` sigili tek parçalı `Path` olarak korur — yalnız denetim için.
- Kullanım (60 satır/17 dosya; 24'ü yalnız yorum): normal konumda `$` legacy altın
  girdilerinde yaygın (ör. `assign_and_arith` 5 satır, `object_words` 5 satır) ve
  `lib/core.uw:91` (`assign(:out, $player_honor)`); çekirdek girdilerinde kod satırı
  olarak **yalnız `ms{}` içinde** (7 satır: `c8_diplomacy_overrides` 3, `ms_raw_block`
  1, `examples/c8_dip/features/diplomacy.uw` 3). Mekanik göç için lexer token'ı gerekir (K4).

## 6. Silme sırası (yapraktan köke)

Her adım kendi kapısıyla: etkilenen paket testleri + tam kapı (bkz. AGENTS.md 3 katman).
Sıra, bağımlılık yönünün tersidir; hiçbir adımda iki crate birden silinmez.

1. **`uw_decomp` dev-bağımlılığı:** `core_spellings.rs`'teki eski-okuyucu karşılaştırması
   çekirdek okuyucusuna taşınır (SAL-B19/G8 alanı); `uw_syntax` dev-dependency düşer.
2. **`uw_decomp → uw_lower` yolu:** `to_raw` imzası `uw_patch::{Op, Value}` alır
   (tipler zaten öyle; Madde 2.3); `uw_lower` bağımlılığı düşer. **[K6 ile birlikte değil, bağımsız]**
3. **`core_build.rs:1355` kayıt-metin yeniden ayrıştırması:** eklenen kayıt,
   legacy metin turu olmadan `Action::NewRecord`'a gider (kayıt katmanı zaten
   `uw_record_patch`/`uw_check` yeniden aktarımında). Çekirdek prod hattındaki son
   legacy bağı kalkar. (K6)
4. **Legacy altın kasaları (28 klasör):** ya çekirdek hattına taşınır ya emekli olur;
   `save_values`/`area_enter`/`condition_words` §5 kararlarıyla birlikte değerlendirilir.
   `adversarial_limits.rs` crate'le birlikte gider (adım 9 sonrası).
5. **`roundtrip.rs` çekirdek ayrıştırıcıya** (SAL-B15/G4); sonra `check_block*` legacy
   API'si tüketicisiz kalır (yalnız testler kullanır, adım 4 ile gider).
6. **`words.rs` + `build_project.rs:word_sources`:** kök `lib/core.uw` legacy
   kitaplığı, çekirdek `std/` karşılıklarıyla değişir; legacy `Source` üretimi biter.
7. **`legacy_conv` + legacy denetim kolları (`check.rs` legacy kolu, `build.rs:356–362`
   kuyruğu):** ancak legacy proje türü kararı alındığında (K5). Dönüştürücünün
   §5 yaklaşıklıkları ("denetim için" çeviriler) çalıştırılabilir göç sayılmaz (K8).
8. **`build.rs` legacy derleme hattı** (`check_sources`, `build_checked` legacy kolu;
   `main.rs:461` yönlendirmesinin else dalı): K5 kararı + adım 6–7 sonrası.
9. **`uw_check` ön ucu bölünür:** `Source`, `check*`, `Ctx` makinesi ve `min_args`
   (yalnız içeride kullanılır) legacy ile gider; yeniden aktarılan `uw_patch` /
   `uw_record_patch` yollarının tüketicileri (`uw_emit`, `core_build`, `build`) doğrudan
   asıl crate'lere taşınır ya da ince yeniden-aktarım crate'i kalır (K7 kararı).
   `uw_syntax::E0100_UNEXPECTED` kullanımı (`uw_check:116`) katalog yoluyla çözülür
   (`uw_diag` kataloğu zaten taşır).
10. **`uw_lower` silinir** (adım 2 + 9 sonrası tüketicisi kalmaz).
11. **`uw_syntax` silinir** — en son; `ls::` 104 oluşumu `legacy_conv` ile (adım 7) gider,
    `uw_check` çıplak adları (Madde 2.2) adım 9 ile gider.

## 7. K maddeleri (karar / engel)

| ID | Madde | Kanıt / yer |
|---|---|---|
| K1 | `attempt` + `require` çekirdek dili kararı: plana (B12/G3a) göre parser+check+lower ile ekle **ya da** el ile `if`/`ms` karşılığını belgeleyip yapıları düşür. `.uw` kullanımı 0 olduğu için veri engeli yok; maliyet dil tasarımı. | §5.1–5.2 |
| K2 | `area`/`on enter <area>`: çekirdek desteği ekle **ya da** yapıları emekli et (müdahale: `every` + elle nokta-çokgen). Etkilenen: 2 legacy altın girdisi. | §5.3 |
| K3 | `save` eşlemesi: çekirdek `var` özellik-kapsamlı; çıplak ad ≠ `$name`. Taşıma adı/adları değiştirir ya da `$global` (K4) ile çözülür. | §5.4 |
| K4 | Çekirdek lexer'ına `$name` token'ı (kodun kendi K-notu var). Olmadan mekanik `.uw` göçü normal konumdaki `$`'ları taşıyamaz. | `parse.rs:2836` |
| K5 | Legacy proje türü kararı: `main.uw`'siz örnek projeler (`examples/praven_start`, `examples/sahibindenemesi` — tabanda 1'er dosya) çekirdeğe taşınacak mı, yoksa legacy dalı (`main.rs:461` else) düşecek mi? | §3, §6.7–8 |
| K6 | `core_build.rs:1355` prod bağımlılığı: çekirdek derlemesi eklenen kaydı legacy ayrıştırıcıyla okuyor. Görünmez köprü; adım 3'te kapanır. | §3 P8 |
| K7 | `uw_check` bütünüyle silinemez: paylaşılan patch-IR aktarımı prod'da yaşıyor (`uw_emit` dahil). Emeklilik = ön-ucu bölmek; crate'in ince kalıp kalmayacağı karar. | §3 |
| K8 | `legacy_conv` yaklaşıklıkları göç değildir: Require→boş `If`, Attempt→düzleştirme, Area→atla+say (yalnız denetim). Bunlara dayanarak "taşındı" sayma. | §5 |

## 8. Özet

- Taban sayımları önceki envanterle aynı: **`uw_syntax::` 112, `ls::` 104, `uw_lower::` 117.**
- Prod gerçek yük: `uw_syntax::` 65 (63 kod), `ls::` 102 kod, `uw_lower::` 87 (84 kod);
  gerisi test/yorum. Ama gizli yüzey (takma ad + çıplak adlar) prod bağlılığını büyütür.
- `.uw` tarafında boşluk yapılarından hiçbiri ürün örneklerine girmemiş (attempt/require 0;
  area/save yalnız legacy altınlarında; `$` çekirdekte yalnız `ms{}` içinde).
- En zor düğümler kodda değil kararda: K5 (legacy proje türü) ve K7 (`uw_check` bölünmesi).
  Teknik olarak ilk üç adım (dev-dep, yol değişimi, kayıt-metni köprüsü) kararsız yapılabilir.
