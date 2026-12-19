# REUSE uyumu değerlendirmesi (B04, 2026-12-19)

> **Görev:** B04 [A] P1 — REUSE uyumu değerlendirmesi. Bu bir araştırma belgesidir; **kod yazılmadı**, yalnız bu belge ve `docs/HARITA.md` satırı eklendi. `LICENSE`, `NOTICE`, `deny.toml`, `about.toml`, `ci.yml`, `Cargo.toml`, `studio/package.json`, `examples/merchant/main.uw` değiştirilmedi.
> **Yöntem:** Kaynaklar `docs/acikkaynakarastirma/repolar/{reuse-tool,licensee,polyform-licenses,scancode-toolkit,license-list-data,cargo-about,cargo-deny}.md`, `notlar/17-license-i18n.md`, `ozet_ekosistem.md` ve deponun kendisidir. `reuse 6.3.0` (GPL-3.0-or-later araç; kodu kopyalanmadı) yalnız geçici klasöre `pip install --target <geçici> reuse==6.3.0` ile kuruldu; depo **HEAD `2ef039fb` (2026-12-19 00:57 +0300) anlık görüntüsü** (`git archive HEAD` → geçici klasör, 3526 izlenen dosya) üzerinde `reuse lint --json`, `reuse download`, `reuse spdx` koşturuldu. Pilot denemeler yalnız geçici kopyalarda yapıldı; depoda hiçbir dosya değiştirilmedi. Çalışma ağacındaki B03 değişiklikleri (`deny.toml`/`about.toml` yeni, `ci.yml` değişik) anlık görüntüde yoktur; dosya içerikleri okunarak değerlendirildi. Kanıt kuralı: her hüküm `dosya:satır`, komut çıktısı veya URL'ye dayanır; doğrulanamayan §11'de "doğrulanamadı" yazılıdır.

## 0. Karar önerisi (özet)

**YAP — kısmi değil, düşük maliyetli tam uyum; ama tek yol `REUSE.toml` toplu beyanı + `LICENSES/` + `lint` CI kapısıdır; kaynak dosyalara tek tek SPDX başlığı ekleme (gerekli değil, pahalı ve gereksiz).** Gerekçe: bugünkü anlık görüntüde `reuse lint` uyumsuz (`used_licenses: 0`, 3278/3278 dosyada lisans bilgisi yok, §2). Buna karşılık **10 `[[annotations]]` satırlık** bir `REUSE.toml` + 4 lisans metinli `LICENSES/` klasörü ile pilotta **hiçbir kaynak dosyaya dokunmadan** `reuse lint` yeşile döndü (`compliant: true`, 3278/3278, §6). Üçüncü taraf dosyalar (5 TTF + 4 OFL metni, 1 vendor JS paketi, 4 tree-sitter üretilmiş dosyası) ayrı `override` ile doğru lisanslarına ayrıldı. Tahmini ek emek: **~0,5-1 iş günü** (uygulama + CI + doğrulama; ayrıntı §7). Bu, B03 lisans kapısının (Rust/npm bağımlılık grafiği, §5) **tamamlayıcısıdır**, rakibi değildir; politika denetimi değildir (§8 risk 1). Sahibinin onayıyla ayrı bir işte uygulanır.

## 1. REUSE nedir (sade)

- **REUSE** (FSFE önerisi, spesifikasyon 3.3), depodaki her dosyanın telif ve lisansını makinece okunabilir biçimde göstermeyi amaçlar (`notlar/17-license-i18n.md:11`; `repolar/reuse-tool.md` "Ne yapar"). Üç kural: (1) kullanılan her lisansın tam metni `LICENSES/<SPDX>.txt` altında durur; (2) her dosyaya telif + lisans bilgisi verilir — dosya başına yorum satırı (`SPDX-FileCopyrightText: …`, `SPDX-License-Identifier: …`) **ya da** `REUSE.toml` (v1) `[[annotations]]` toplu eşlemesi; (3) `reuse lint` doğrular (`reuse-tool.md`; `src/reuse/__init__.py:30` `__REUSE_version__ = "3.3"`). Eski `.reuse/dep5` biçiminin yerini `REUSE.toml` aldı; `convert-dep5` yalnız göç aracıdır (`reuse-tool.md`).
- **`reuse lint` ne kontrol eder:** geçersiz/lisanssız/başlıksız dosya, kullanılan ama `LICENSES/`ta olmayan lisans, `LICENSES/`ta olup kullanılmayan lisans, okunamayan dosya, ayrıştırılamayan SPDX ifadesi (`src/reuse/report.py` kümeleri, `reuse-tool.md`). **Ne kontrol etmez:** kodun gerçekten izin verici olduğunu, üçüncü taraf kopyanın doğru atıflandığını, bağımlılık lisanslarını veya hukuki uyumu (README "başka araçlara atıf"; `notlar/17-license-i18n.md:22`; `repolar/licensee.md` Riskler). Uyumsuzlukta `lint` çıkış kodu `1`'dir (`src/reuse/cli/lint.py:127`, `reuse-tool.md`).
- **CI'a giriş:** ayrı hafif bir job/adım (`pip` ile sabitlenmiş `reuse==6.3.0`, ya da Docker imajı); ağır cargo derlemesi gerektirmez (`reuse-tool.md` "Entegrasyonlar"/"Maliyet"). `reuse spdx -o <dosya>` depo için SPDX/SBOM listesi üretir (aynı rapor). FSFE'nin kendi `reuse-tool` kaynağı **GPL-3.0-or-later** olduğundan yalnız ayrı komut/süreç olarak kullanılır; kodu `crates/`, `studio/`, `tools/`, `py/` altına kopyalanmaz, bağımlılığa girmez (`reuse-tool.md` "Lisans ve kod alınabilir mi"; `ozet_ekosistem.md` §2.2; `notlar/17-license-i18n.md:41`). SPDX başlık biçimi, `LICENSES/` düzeni ve `REUSE.toml` şeması fikir/format olarak serbesttir.

## 2. UW'nin bugünkü durumu (ölçülmüş)

- **Kökte:** `LICENSE` (PolyForm Noncommercial License 1.0.0, `LICENSE:1-3`, 131 satır) ve `NOTICE:1-11` (`Required Notice: Copyright (c) 2026 UWLANG (universal_warband) contributors.` + mod yazarlarına açıklama) var. `LICENSES/`, `REUSE.toml`, `.reuse/`, `CONTRIBUTING.md`, kökte `THIRD_PARTY_NOTICES.md` **yok** (`git ls-files` çıktısı; `THIRD_PARTY_NOTICES` yalnız `editors/vscode/THIRD_PARTY_NOTICES.md` ve `studio/THIRD_PARTY_NOTICES.md`).
- **SPDX başlığı:** `git grep -l -E "SPDX-(License-Identifier|FileCopyrightText)" -- . ':!docs/acikkaynakarastirma'` → **0 dosya**. (Tüm depoda 16 eşleşme yalnız `docs/acikkaynakarastirma/` altındaki araştırma yazılarında geçen metinlerdir.)
- **İzlenen dosya sayısı (`git ls-files`): 3526.** Uzantı dağılımı (ilkleri): `.md` 1087, `.uw` 497, `.lock` 430, `.rs` 379, `.ops` 339, `.json` 276, uzantısız 228, `.toml` 70, `.py` 60, `.tsx` 46, `.txt` 39, `.js` 14, `.ts` 11, `.png` 8, `.ttf` 5, `.svg` 4, `.scm` 4, `.yml` 3, `.ico` 3, `.h` 3, `.jpg` 2, `.ps1` 2; diğer az sayıda (`.pyc` 1, `.brf` 1, `.sco` 1, `.c` 1 vb.). Bunların **247'si 0 baytlık** (golden test işaret dosyaları; ör. `crates/uw_core/tests/golden/agent_ai_ext/kit_atlas` boş blob `e69de29b…`) ve 1'i kök `LICENSE`'tır.
- **Kategoriler (komutla sayıldı, toplam 3526):** `crates` 1718 (kaynak `src`/`build.rs` 160 `.rs`; golden dışı test/fixture 205 — 182 `.rs` + 10 `.json` + 8 `.txt` + 3 `.uw` + 1 `.csv` + 1 `.brf`; **golden çıktıları 1313** — 372 `.uw`, 345 `.lock`, 339 `.ops`, 220 boş, 33 `.py`, 4 `.txt`; fuzz 4; `uw_core/std` 10 `.uw`; crate `Cargo.toml`/README 26); `docs` 983 (canlı belgeler 102; `docs/acikkaynakarastirma` 301 `.md`; `docs/arsiv` 580 — 561 `.md`, 17 `.rs`, 1 `.toml`, 1 `.json`); `examples` 211 (110 `.uw`, 83 `.lock`, 11 `.md`, 3 `.toml`, 1 `.json`, 1 `.txt`, 1 `.sco`, 1 uzantısız); `.evrim` 189 (çoğu `receipts/*.json` 173); `kit-meta` 145 (73 `.json`, 45 `.toml`, 20 `.txt`, 7 `.md`); `studio` 99 (`src` 58 — 46 `.tsx`, 10 `.ts`, 1 `.json`, 1 `.css`; `src-tauri` 22 — 16 `.rs`; `assets` 10 — 5 `.ttf` + 2 OFL `.txt` + 2 `.png` + 1 `.jpg`; `public` 2 OFL `.txt`; kök 7); `editors` 45 (vscode, tree-sitter-uw, zed); `.claude`+`.codex`+`.agent`+`.opencode` skill kopyaları 74 (`.claude` ve `.codex` 18+18 dosyası SHA-256 düzeyinde aynı); `py` 27 (25 `.py`, 1 `.ps1`, 1 izlenen `.pyc`: `py/__pycache__/uw_runtime.cpython-312.pyc`); kök 12; `assets` 11; `.github` 8; `lib` 2; `tests` 1; `tools` 1. *(Toplam 1718+983+211+189+145+99+45+74+27+12+11+8+2+1+1 = 3526.)*
- **`reuse lint` başlangıç çıktısı (geçici anlık görüntü, `reuse 6.3.0`, `--json`, ~4,9 sn):** `files_total: 3278` (3526 − 247 boş dosya − kök `LICENSE`); `compliant: false`, çıkış kodu `1`; `used_licenses: []`; `files_with_licensing_info: 0`; `missing_licensing_info: 3278`; `files_with_copyright_info: 158`, `missing_copyright_info: 3120`; `bad/deprecated/missing/unused/read_errors: 0`. 158 "telif bulundu" dosyası gerçek başlık değil, `docs/acikkaynakarastirma` (151 belge) + OFL/notices/release.yml/NOTICE içindeki düz metin "Copyright" satırlarıdır — REUSE'un düz metin taramasının gürültüsünü gösterir.
- **`.gitignore` (`:1-45`)**: `target/`, `Module_system 1.171/`, `denememod/` (18.721 dosya), `yeniduzen-tasari/`, `_yerel/`, `yardimciolabilir/`, `site/`, `ornek-modlar/`, `warband-opensource-mods/` vb. depo dışıdır; VCS varken `reuse lint` bunları taramaz (`reuse-tool.md`; `src/reuse/vcs.py`). `git ls-files -ci --exclude-standard` → 0 (izlenen ama ignore'a takılan dosya yok). Yani kit, üçüncü taraf mod korpusu ve `_yerel` klonları **kendiliğinden kapsam dışıdır**; `REUSE.toml`'da ayrıca dışlamak gerekmez.

## 3. Her dosyada SPDX başlığı gerekli mi? Maliyet

**Hayır, gerekli değil.** REUSE 3.3'te dosya başına yorum satırı bir yoldur; `REUSE.toml` `[[annotations]] path = "…"` toplu beyanı da resmî yoldur (reuse-tool'un kendisi `REUSE.toml` + `po/*.po`, `tests/resources/**`, `changelog.d/**/*.md` için böyle yapar, `reuse-tool/REUSE.toml:1-80`). Binary dosyalara (TTF/PNG/ICO/pyc) zaten yorum başlığı yazılamaz. UW'nin dosya dağılımı ağırlıklı olarak **üretilmiş/veri/belge** olduğundan başlık yolunun maliyeti çok yüksektir:

| Kategori | Dosya | Başlık yerine öneri |
|---|---:|---|
| Golden test üretilmiş çıktıları (`.uw`, `.lock`, `.ops`, `.py`, boş işaretler) | 1313 | `REUSE.toml` varsayılanı (PolyForm); dosyalara dokunma |
| Arşiv belgeleri (`docs/arsiv`, eski `.rs` dahil) | 580 | Varsayılan kapsam — tek tek başlık anlamsız; taşınmış eski koddur |
| Araştırma raporları (`docs/acikkaynakarastirma`) + canlı belgeler | 301 + 102 | Varsayılan; prosaik "Copyright"/"SPDX" satırları `override` ile yok sayılır |
| Örnek modlar (`examples` `.uw`/`.lock`/`.md`, probe'lar) | 211 | Varsayılan; senaryo dosyaları bu sayının içinde (110 `.uw`, 83 `.lock`) |
| `.evrim` makbuz/ölçüm + ajan skill kopyaları | 189 + 74 | Varsayılan (üretilmiş/araç kaydı) |
| El yazımı Rust/TS/TSX kaynak + test kodu | 160 + 205 + 58 + 16 `src-tauri` `.rs` + `editors` el yazımı | Varsayılan; ileride istenirse **yalnız bu sınıfa** `//` satır başlığı eklenebilir (§6 not) |
| `kit-meta` (kitten üretilen/elle tutulan veri; 73 JSON, 45 TOML) | 145 | Varsayılan; köken/lisans açık sorudur (§8 risk 2) |
| Fontlar + OFL metinleri (Inter, Cascadia Code) | 5 `.ttf` + 4 `.txt` | **`OFL-1.1` özel `override`** (§6) |
| `editors/vscode/vendor/languageclient.js` (esbuild paketi) + kökteki `THIRD_PARTY_NOTICES.md` | 1 (+1) | **`MIT AND ISC` özel `override`** (§6); kökteki notices dosyası henüz yok |
| Tree-sitter üretilmiş runtime başlıkları + `parser.c` | 3 `.h` + 1 `.c` | **`MIT` özel `override`** (§6) |
| Kök lisans metni `LICENSE` / lisans metinleri `LICENSES/*` | 1 / 4 | Lint kapsamı dışı (lisans metinleri ayrıca taranmaz) |
| Görseller/ikonlar (`assets`, Studio png/ico/jpg), `Cargo.lock`, `package-lock.json` | 11 + ~7 + 3 | Varsayılan (binary/generated; başlık yazılamaz) |

- **Başlık yolunun maliyeti:** Elle yazılmış olsa bile `.rs`/`.tsx`/`.uw`/`.py`/`.md`/JSON/TOML dahil yüzlerce dosyaya yorum satırı eklemek (kabaca ~600-700 dosya; kesin sayı `reuse annotate` kuru denemesiyle ölçülmedi) satır numaralarını, golden'ları, hash'li testleri ve `git blame`'i etkiler; binary ve üretilmiş golden'lar için zaten çözüm değildir. Toplu `REUSE.toml` bu maliyeti **10 kayıt**'a indirir.
- **Tuzak:** `**` için `precedence = "override"` kullanıldığında dosya içi SPDX yorumları lint tarafından **okunmaz** (kaynak `src/reuse/project.py:258-265`: "covered exclusively by REUSE.toml. Not reading the file contents."). Pilotta `closest` denenince prosaik `SPDX-License-Identifier` geçen 10 `docs/acikkaynakarastirma/repolar/*.md` dosyasında lint kırıldı (`missing_licensing_info: 10`); `aggregate` + dosya başlığı denemesinde ise çıktı `compliant: false` verdi. Bu yüzden eklenen taslakta **varsayılan `override`**'tır; ileride belirli bir kaynak klasörüne başlık eklenmek istenirse o klasör için ayrıca `closest` annotation verilmelidir (doğrulanmadı, denenmedi).

## 4. UW lisansı için doğru SPDX ifadesi

- **Doğru ifade: `PolyForm-Noncommercial-1.0.0`** (başında `LicenseRef-` **yok**; `SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0`, `REUSE.toml`'da `SPDX-License-Identifier = "PolyForm-Noncommercial-1.0.0"`). Kanıt: `repolar/polyform-licenses.md` "Lisans" satırı — `https://spdx.org/licenses/PolyForm-Noncommercial-1.0.0.json` HTTP 200, `licenseId=PolyForm-Noncommercial-1.0.0`; aynı rapor UW `LICENSE` ile upstream `PolyForm-Noncommercial-1.0.0.md` metninin boşluk-normalize **birebir eşit** olduğunu doğruladı; `repolar/license-list-data.md` — listede var, `isDeprecatedLicenseId=false`, `isOsiApproved=false` (source-available, OSI açık kaynak değil); `docs/ROADMAP.md:1146,1152` (`O-K4`/`O4` yayın maddelerinde "lisans").
- **Araçla doğrulama (bu oturum):** `reuse supported-licenses` çıktısında `PolyForm-Noncommercial-1.0.0` listelendi; `python -m reuse download PolyForm-Noncommercial-1.0.0` başarılı oldu (`LICENSES/PolyForm-Noncommercial-1.0.0.txt`, 4694 B; SPDX kanonik metni). UW `LICENSE` 4563 B/131 satır; fark yalnız satır sarma/genişliktir (`repolar/polyform-licenses.md`). Yani `reuse-tool.md` Riskler bölümündeki "`LicenseRef-…` gerekebilir, denenmeli" çekincesi **kapandı**: standart SPDX kimliği geçerlidir. `LicenseRef-…` yalnız SPDX listesinde olmayan lisanslar içindir; burada kullanılırsa yanlış olur.
- **İlgili dosyalar:** `Cargo.toml:24` `license = "PolyForm-Noncommercial-1.0.0"`; 16 crate `license.workspace = true` (`crates/*/Cargo.toml:5`), fuzz `:34` açık; `deny.toml:32`, `about.toml:22`; `studio/src-tauri/Cargo.toml`'da `license` alanı yok (B03 `deny.toml:43-49`/`about.toml:38-43` clarify ile `LICENSE` hash'ine bağladı). `studio/package.json` özel paket, `license` alanı yok. REUSE tarafında bunların hepsi `REUSE.toml` `**` kapsamındadır; ek alan gerekmez (manifest'e ileride `license` eklenirse aynı dize kullanılmalı).
- `NOTICE:1-2` gereği lisanslı dağıtımda şartların/URL'nin ve `Required Notice:` satırının kopyayla iletilmesi gerekir (`polyform-licenses.md`, `Notices` §17-21); REUSE `LICENSE` ve `NOTICE`'a dokunmaz, `LICENSES/PolyForm-Noncommercial-1.0.0.txt` yalnız lisans metnini tamamlar.

## 5. B03 lisans hijyeni (`deny.toml`, `about.toml`, CI `license` job) ile ilişki

- **B03 bugün ne yapar (çalışma ağacı, salt okundu):** `deny.toml:18-35` izin verici lisans allowlist'i (`0BSD`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `BSD-3-Clause`, `CC0-1.0`, `ISC`, `MIT`, `MIT-0`, `Unicode-3.0`, `Unlicense`, `Zlib` + UW kendi lisansı `PolyForm-Noncommercial-1.0.0`); `unused-allowed-license = "allow"`; `[[licenses.clarify]]` `uw-studio`'yu `LICENSE` XxHash32'sine bağlı (`deny.toml:43-49`). `about.toml:9-27` aynı `accepted` listesi (öncelik sırasıyla `A OR B` seçimi), `[uw-studio.clarify]` (`about.toml:38-43`), hedefler Windows/Linux, dev bağımlılıkları dışarıda. `.github/workflows/ci.yml:223` `license` job'ı: `cargo-deny 0.22.3` (SHA-256 doğrulamalı, `ci.yml:238,266,500`) kök ve Studio Tauri crate grafiğini denetler; `cargo-about 0.9.3` (`:240,320,505`) `THIRD_PARTY_NOTICES.md` üretir, kökte izleniyorsa baytlık farkı kapı yapar (`:326-333`; bugün izlenmiyor → `::warning` + artifact); `ci.yml:336-486` Node betiği `studio/package-lock.json` üretim grafini kendi `ALLOWED` listesiyle denetler, ihlalde çıkar `1`, dev-only paketleri atlar; artefaktlar `:488-508`. `release.yml:200-215` paket içine `THIRD_PARTY_NOTICES.txt` yazar (Python 2.7.18 PSF-2 lisans metni `python27\LICENSE.txt`'de; TaleWorlds dosyası paketlenmez, `uw setup/build` resmî ZIP'i SHA-256 doğrulayıp indirir).
- **İlişki:** B03 = **bağımlılık grafiği** lisansı (Rust crate'leri, npm paketleri, üretilen üçüncü taraf bildirimleri). REUSE = **depodaki dosyaların** telif/lisans beyanı ve `LICENSES/` bütünlüğü. Kesişim yalnız `PolyForm-Noncommercial-1.0.0` dizesinin aynı yazılması ve "GPL/LGPL yok" ilkesidir; dosya bazında çakışma yoktur, ikisi birbirinin yerine geçmez.
- **Çakışma riski / yeni yük:** İzinli lisans listesi şu an `deny.toml:18-33`, `about.toml:9-27`, `ci.yml` Node `ALLOWED` (~`:345-358`) ve eklenecek `LICENSES/`+`REUSE.toml` kullanılan lisansları ile 4 yerde ayrı yaşar; elle senkron tutulmalıdır (`cargo-deny` `unused-allowed-license = "allow"` olduğu için artık izin listesi daraltılamaz, ancak yeni bir repo-içi lisans eklenirse `LICENSES/` adı SPDX yazımıyla aynı olmalıdır). Önemli: **`reuse lint` izin politikası uygulamaz** — GPL'li bir dosya doğru `SPDX-License-Identifier: GPL-3.0-or-later` başlığıyla eklenirse REUSE lint yine "uyumlu" der (kontrol listesi `src/reuse/report.py`; `reuse-tool.md`). B03'ün izin verici-only politikası repo-içi dosyaları kapsamaz; `REUSE.toml` varsayılanı `**` olduğundan yeni eklenen üçüncü taraf bir dosya, özel `override` yazılmazsa yanlışlıkla PolyForm etiketi alır (§8 risk 1).

## 6. Örnek `REUSE.toml` taslağı, `LICENSES/` ve CI adımı (geçici kopyada doğrulandı)

**`LICENSES/` (4 metin):** `LICENSES/PolyForm-Noncommercial-1.0.0.txt` (kök `LICENSE`'ın kopyası ya da `reuse download PolyForm-Noncommercial-1.0.0` çıktısı; ikisi de geçerli), `LICENSES/OFL-1.1.txt`, `LICENSES/MIT.txt`, `LICENSES/ISC.txt` (`reuse download OFL-1.1 MIT ISC` ile SPDX kanonik metinleri indirildi; üçüncü taraf metinleri elle uydurulmaz). Kökteki `LICENSE` ve `NOTICE` yerinde kalır.

**Kök `REUSE.toml` taslağı (pilotta birebir bu yapı `override` ile `lint` yeşili verdi; son iki MIT kaydının telifi `_yerel/acikkaynakarastirma/repolar/tree-sitter/LICENSE:1-3`'ten okunan `MIT / Copyright (c) 2018 Max Brunsfeld`'e göre güncellendi, bu iki satırla yeniden koşu yapılmadı):**

```toml
# UW REUSE yapılandırması (REUSE Specification 3.3, REUSE.toml v1) - ayrıntı: docs/bilgi/REUSE.md
version = 1

# Birinci taraf varsayılanı. Sonraki eşleşen kayıt öncekini ezer (reuse: "latest match wins").
[[annotations]]
path = "**"
precedence = "override"
SPDX-FileCopyrightText = "2026 UWLANG (universal_warband) contributors"
SPDX-License-Identifier = "PolyForm-Noncommercial-1.0.0"

# Üçüncü taraf: Inter fontu (OFL-1.1) - telif satırları studio/public/OFL-Inter.txt'ten
[[annotations]]
path = "studio/src/assets/fonts/Inter-*.ttf"
precedence = "override"
SPDX-FileCopyrightText = "2016 The Inter Project Authors (https://github.com/rsms/inter)"
SPDX-License-Identifier = "OFL-1.1"

[[annotations]]
path = "studio/public/OFL-Inter.txt"
precedence = "override"
SPDX-FileCopyrightText = "2016 The Inter Project Authors (https://github.com/rsms/inter)"
SPDX-License-Identifier = "OFL-1.1"

[[annotations]]
path = "studio/src/assets/fonts/OFL-Inter.txt"
precedence = "override"
SPDX-FileCopyrightText = "2016 The Inter Project Authors (https://github.com/rsms/inter)"
SPDX-License-Identifier = "OFL-1.1"

# Üçüncü taraf: Cascadia Code fontu (OFL-1.1, Reserved Font Name)
[[annotations]]
path = "studio/src/assets/fonts/CascadiaCode-*.ttf"
precedence = "override"
SPDX-FileCopyrightText = "2019 Microsoft Corporation"
SPDX-License-Identifier = "OFL-1.1"

[[annotations]]
path = "studio/public/OFL-CascadiaCode.txt"
precedence = "override"
SPDX-FileCopyrightText = "2019 Microsoft Corporation"
SPDX-License-Identifier = "OFL-1.1"

[[annotations]]
path = "studio/src/assets/fonts/OFL-CascadiaCode.txt"
precedence = "override"
SPDX-FileCopyrightText = "2019 Microsoft Corporation"
SPDX-License-Identifier = "OFL-1.1"

# Üçüncü taraf: gömülü vscode-languageclient paketi (MIT + ISC; editors/vscode/THIRD_PARTY_NOTICES.md tablosu)
[[annotations]]
path = "editors/vscode/vendor/languageclient.js"
precedence = "override"
SPDX-FileCopyrightText = "Microsoft Corporation and contributors"
SPDX-License-Identifier = "MIT AND ISC"

# Üçüncü taraf: tree-sitter v0.25.10 üretilmiş runtime başlıkları + parser.c (MIT)
[[annotations]]
path = "editors/tree-sitter-uw/src/tree_sitter/*.h"
precedence = "override"
SPDX-FileCopyrightText = "2018 Max Brunsfeld"
SPDX-License-Identifier = "MIT"

[[annotations]]
path = "editors/tree-sitter-uw/src/parser.c"
precedence = "override"
SPDX-FileCopyrightText = "2018 Max Brunsfeld"
SPDX-License-Identifier = "MIT"
```

- **Pilot sonucu (geçici kopya, 10 annotation; brace'sız sürüm):** `reuse lint --json` **çıkış 0**, `compliant: true`, `files_total: 3278`, `files_with_copyright_info: 3278`, `files_with_licensing_info: 3278`, `used_licenses: ["ISC", "MIT", "OFL-1.1", "PolyForm-Noncommercial-1.0.0"]`; dağılım: PolyForm 3264, OFL-1.1 9 (5 TTF + 4 OFL txt), MIT 4 (3 header + parser.c), `MIT AND ISC` 1. Süre ~4 sn. `reuse spdx -o <dosya>` çıkış 0, ~4,85 sn, 1.425.497 bayt, 3278 `FileName:` kaydı. Kaynak dosyalardan **hiçbiri değiştirilmedi**.
- **Pilotta öğrenilen glob tuzağı:** `path = "studio/{src/assets/fonts,public}/OFL-*.txt"` brace genişletmesi **desteklenmiyor**; eşleşmeyen dosyalar sessizce `**` varsayılanına (PolyForm) düştü (`compliant` yine `true` oldu!). Bu yüzden `studio/public/OFL-*.txt` ve `studio/src/assets/fonts/OFL-*.txt` **ayrı iki kayıt** olarak yazıldı. Uygulamada her üçüncü taraf yolunun lint JSON'unda beklenen lisansla göründüğü ayrıca kontrol edilmelidir.
- **Dosya başına başlık isteğe bağlı (ileride):** Bugünkü ihtiyaç için gerekmez. İstenirse yalnız elle yazılan kaynak klasörlerine (ör. `crates/*/src/**`, `studio/src/**`) `precedence = "closest"` istisnası eklenip `reuse annotate` ile `// SPDX-FileCopyrightText: …` + `// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0` eklenebilir; `**` `override` altında başlıkların okunmadığı, `closest`'in ise prosaik SPDX metinli belgelerde lint'i kırdığı unutulmamalıdır (§3).
- **CI adımı önerisi (`.github/workflows/ci.yml`, B03 `license` job'ına dokunmadan ayrı hafif job; uygulama bu görevde yapılmadı, GitHub'da koşulmadı):**
```yaml
  reuse:
    runs-on: ubuntu-latest
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683 # v4.2.2 (mevcut ci.yml ile aynı pin)
      - name: Install pinned reuse (external GPL tool; not vendored, not a dependency)
        run: |
          python3 -m venv "$RUNNER_TEMP/reuse-venv"
          "$RUNNER_TEMP/reuse-venv/bin/python" -m pip install --disable-pip-version-check "reuse==6.3.0"
      - name: REUSE lint (SPDX headers + LICENSES/ + REUSE.toml)
        run: "$RUNNER_TEMP/reuse-venv/bin/reuse lint"
      # İsteğe bağlı (release/SBOM kaydı): reuse spdx -o "$RUNNER_TEMP/uw.spdx" + upload-artifact
```
  `pip install` sürümü sabit (`reuse==6.3.0`, 2026-10-30, `reuse-tool.md` CHANGELOG); kurulum/hash sabitleme istenirse `--require-hashes` ile ayrı lock eklenebilir (denenmedi). Job ağır cargo derlemesi değildir, sahibinin yerel PC'sini yormaz; toplam ~1 dk kurulum + ~5 sn lint beklenir (lint süresi ölçüldü, kurulum süresi GitHub runner'da doğrulanmadı). Yerel `pipx`/`docker` bu makinede yoktu (`YOK`), CI da bu oturumda koşulmadı.

## 7. Adım adım uygulama planı (tahmini gün/emek)

| # | Adım | Emek | Bitti ölçüsü |
|---|---|---|---|
| 1 | Onay + köken kararı: üçüncü taraf listesine `kit-meta`/`THIRD_PARTY_NOTICES.md` dahil mi? (§8 risk 2-3) ve `docs/acikkaynakarastirma`'nın tamamı PolyForm kabul mü? | 0,1 gün (düşük) | Tek cümlelik yazılı karar; bu belge §0 onaylı |
| 2 | `LICENSES/` ekle: `PolyForm-Noncommercial-1.0.0.txt` (`LICENSE` kopyası ya da `reuse download`), `OFL-1.1.txt`, `MIT.txt`, `ISC.txt` (`reuse download`); kök `LICENSE`/`NOTICE` aynen kalır | 0,1 gün (düşük, mekanik) | 4 dosya, bayt boyutları §6'daki gibi; `LICENSE` boşluk-normalize upstream'e eşit kalır |
| 3 | Kök `REUSE.toml` taslağını (§6) ekle; `editors/vscode/vendor/languageclient.js` için `THIRD_PARTY_NOTICES.md` paket listesini, tree-sitter `LICENSE` telifini bir kez teyit et | 0,15 gün (düşük) | `reuse lint --json` çıkış 0; `compliant: true`; 3278 dosya; dağılım 3264/9/4/1; her üçüncü taraf yolu JSON'da doğru lisansla (özellikle `OFL-*.txt` dört dosya) |
| 4 | `.github/workflows/ci.yml`'ye ayrı `reuse` job'ı (§6) ekle; ilk PR'da bulut Actions'ta yeşili gör; istenirse `reuse spdx` artifact'ı ekle | 0,15-0,25 gün (düşük) | Actions `reuse` job'ı yeşil; kasıtlı bozuk dosya denemesi kırmızı (PR'da geçici test) |
| 5 | İsteğe bağlı, ayrı iş: elle yazılan kaynaklara `//` SPDX başlığı (`reuse annotate` + `closest` istisnası) veya yeni dosya kuralının `CONTRIBUTING`/geliştirici notuna yazılması; `reuse spdx` SBOM'unun yayın kaydına eklenmesi | 0,5-1 gün (orta) | Başlık eklenen dosya listesi ve lint yeşili; istenmezse "yapılmadı: gerekli değil" kaydı |
| | **Toplam (1-4, önerilen minimum)** | **~0,5-0,75 gün** | |
| | **Toplam (5 dahil, başlıklı tam)** | **~1-1,75 gün** | |

- Ek olarak ayrı hijyen işi (bu görevin kapsamı dışında, dokunulmadı): izlenen `py/__pycache__/uw_runtime.cpython-312.pyc` git'ten çıkarılmalı; kök `THIRD_PARTY_NOTICES.md` B03 ile commit edilince varsayılan `**` kapsamında kalır (isterseniz `generated` notuyla ayrı `override` verilebilir); `docs/bilgi/README.md` konu tablosuna REUSE satırı istenirse ayrı belge işinde eklenir (bu görevde yalnız `docs/HARITA.md` satırı yetkiliydi).

## 8. Riskler ve tuzaklar

1. **Yanlış güven / politika boşluğu (yüksek):** `reuse lint` yalnız "her dosyada geçerli telif+lisans bilgisi var mı" der; GPL/AGPL/lisanssız kodu reddetmez (`reuse-tool.md`; `src/reuse/report.py`). Ayrıca `**` `override` yüzünden yeni eklenen üçüncü taraf dosya, `REUSE.toml`'a özel kayıt yazılmazsa **sessizce PolyForm etiketi alır** (pilotta brace hatası tam bunu gösterdi). Önlem: (a) üçüncü taraf ekleyen PR'da `REUSE.toml` override + `LICENSES/<ID>.txt` zorunlu kontrol listesi; (b) ileride `reuse spdx` çıktısındaki lisans kimliklerini `deny.toml`/izin listesiyle karşılaştıran küçük bir CI betiği (bu görevin dışında, öneri) veya en az `LICENSES/` klasöründeki her ID'nin B03 allowlist'inde olduğunu doğrulayan satır.
2. **`kit-meta/` kökeni (yüksek, hukuki):** `kit-meta` 145 dosya; `easy/ops.json`, `constants.json`, `records/*.toml`, `anlam/` vb. Module System 1.171 kitinden/üretimden gelir (`docs/ARCHITECTURE.md:8,41,59-60`; `kit-meta/corpus/README.md`). TaleWorlds kiti dağıtılmaz, resmî ZIP SHA-256 ile indirilir (`release.yml:210-214`); ancak kiten türetilen sözlük/verinin hangi lisansla dağıtılabileceği bu araştırmada **doğrulanamadı** (hukuki görüş gerekir; bu belge hukuki tavsiye değildir). Taslak, deponun mevcut kök `LICENSE` rejimine sadık kalıp `kit-meta`'yı da varsayılan PolyForm kapsamında bırakır; ayrı bir `LicenseRef-…` veya hariç tutma iddiası **önerilmez**, karar sahibinindir.
3. **Üçüncü taraf telif/atıf ayrıntıları (orta):** Pilot, §6'daki telif dizeleriyle yeşil döndü; bu "dizeler hukuken eksiksiz" demek değildir. `languageclient.js` için lisans ifadesi `editors/vscode/THIRD_PARTY_NOTICES.md` tablosundaki 8 paketin MIT/ISC'sinden türetildi (MIT AND ISC); dosyanın içindeki tüm paketlerin bu iki lisanstan olduğu ve tree-sitter üretilmiş `parser.c`/`tree_sitter/*.h` için `2018 Max Brunsfeld` telifinin uygunluğu uygulama sırasında bir kez teyit edilmeli. OFL metinlerindeki `Reserved Font Name Cascadia Code` ve Inter telifi zaten dosyalarda yazılıdır. `editors/vscode/THIRD_PARTY_NOTICES.md` ve `studio/THIRD_PARTY_NOTICES.md` UW'nin bildirim derlemeleridir, varsayılan PolyForm kapsamında bırakıldı (içlerindeki üçüncü taraf atıf metinleri korunur). Ayrıca `docs/acikkaynakarastirma/repolar/*.md` üçüncü taraf README'lerinden alıntı/özet içerebilir; bu, dosya-başlı REUSE'un değil içerik-kökeni denetiminin konusudur (kapsam dışı, açık).
4. **Araç lisansı / tedarik zinciri (düşük-orta):** `reuse-tool` kodu GPL-3.0-or-later (`README.md:345-356`, `pyproject.toml:21`; GitHub API `license=null` "lisanssız" demek değildir) — yalnız ayrı komut; CI'da `pip install reuse==6.3.0` paketi ve alt bağımlılıkları (click, tomlkit, license-expression, python-magic, jinja2, …) çalışır, depoya kopyalanmaz. `pip`/PyPI kurulumunun SHA-256 kapısı yoktur (B03'ün tarball SHA'sı gibi); sürüm sabit tutulmalı, istenirse `--require-hashes` lock'u eklenmelidir. GitHub aynası bir aynadır, asıl geliştirme Codeberg'dedir (`reuse-tool.md`). `notlar/17-license-i18n.md:41` GPL araçların ayrı süreç kullanımı için dağıtım biçimine özel hukuki inceleme notu düşer; bu belge hukuki güvence vermez.
5. **Bakım maliyeti / sessiz kayma (düşük):** Yeni üçüncü taraf varlık ekleyen geliştirici `REUSE.toml` + `LICENSES/` + `HARITA` yanında bunu da güncellemeli; unutulursa lint kırmaz (risk 1). `LICENSES/`'a kullanılmayan bir metin eklenirse `unused_licenses` ile lint kırmızı olur — bu istenen davranıştır. `reuse` sürüm yükseltmesi (6.3.0 → yeni) `REUSE.toml` şemasını veya çıktıyı değiştirebilir; sürüm sabit ve CI'da yeşil doğrulanmalıdır.
6. **Başlık ekleme denemesi (düşük):** `closest`/`aggregate` ile global kayıt + dosya başlığı karıştırılmamalıdır (§3 pilotları); bu yüzden öneri tek yönlü `override` varsayılanıdır. Windows'ta CRLF dosya sonlarında `reuse` davranışı ayrıca incelenmedi; pilot anlık görüntüsü `git archive` ile aynı baytları kullandı (`.gitattributes` yalnız `kit-meta/*.toml`/`easy/*.json` için LF sabitler).

## 9. Geri dönüş planı

- **Tasarım gereği tamamen eklemeli:** önerilen minimum uygulama (adım 2-4) yalnız **yeni** `LICENSES/` (4 dosya), **yeni** kök `REUSE.toml`, `.github/workflows/ci.yml`'ye ek job, `docs/HARITA.md` satırı ve bu belgeyi ekler; hiçbir kaynak/derleme/bağımlılık dosyasına dokunmaz. `Cargo.toml`, `Cargo.lock`, `package.json`, `LICENSE`, `NOTICE`, `examples/merchant/main.uw` değişmez.
- **Geri alma:** `REUSE.toml` ve `LICENSES/` silinir, CI job'ı ve `docs/HARITA.md` satırı geri alınır (tek revert dilimi, <5 dk); derleme/testler etkilenmez çünkü araç hiçbir çalışma zamanı/derleme bağımlılığı değildir. CI kırmızıya dönerse job `if: false` ya da revert ile anında durdurulur; `reuse` hiçbir dosyayı değiştirmez (`lint`/`spdx` salt okunurdur, `annotate` kullanılmaz).
- Adım 5 (isteğe bağlı dosya başlıkları) ayrı dilimde yapılır; geri alınması eklenen yorum satırlarının revert'idir (golden/hash etkisi ölçülüp ayrıca doğrulanmalı).

## 10. Sahibinin oyunda denemesi gereken bir şey var mı?

**Yok.** Bu bir lisans/araç uyumu araştırmasıdır; oyun içi davranış, mod derlemesi veya `.uw`/Module System çıktısı değişmez. Doğrulama CI ve `reuse lint` çıktısıyladır; oyunda denenecek madde yoktur.

## 11. Doğrulanamayanlar / açık kalanlar

- **GitHub Actions'ta koşulmadı:** Önerilen `reuse` job'ı bu oturumda CI'da çalıştırılmadı; `python3 -m venv` + `pip install reuse==6.3.0`'ın `ubuntu-latest` runner'da süresi/başarısı ve `pipx`/Docker yolu doğrulanmadı (yalnız Windows'ta Python 3.12.0 + geçici `--target` kurulumuyla lint/spdx çalıştırıldı). `--require-hashes` lock'u denenmedi.
- **`reuse annotate` çalıştırılmadı:** Elle yazılan kaynak dosyalara başlık ekleme maliyeti (~600-700 dosya tahmini) ve `closest` istisnalı başlık karışımı denenmedi; bu yüzden öneri onlarsız, `override` toplu beyandır.
- **Ticari/hukuki sorular:** `kit-meta` verisinin lisanslanabilirliği (TaleWorlds kitinden türetme) ve `docs/acikkaynakarastirma` içeriğinde üçüncü taraf metin bulunup bulunmadığı bu belgeyle çözülmez; hukuk uzmanı incelemesi gerekir (`notlar/17-license-i18n.md:44`; `polyform-licenses.md` "Riskler").
- **Üçüncü taraf telif dizeleri:** `languageclient.js` lisans birleşimi `editors/vscode/THIRD_PARTY_NOTICES.md` beyanına dayanır; bundle'ın ikili içeriği bağımsız taranmadı (ScanCode çalıştırılmadı). Tree-sitter `LICENSE` telifi `_yerel/acikkaynakarastirma/repolar/tree-sitter/LICENSE:1-3`'ten okundu; bu iki MIT kaydının son haliyle pilot yeniden koşulmadı (aynı yol/glob, yalnız telif dizesi değişti).
- **Kapsam dışı bırakılanlar:** Licensee (Ruby 10.1.0, 47 lisans, PolyForm yok — `repolar/licensee.md`), ScanCode (P1, ayrı dış tarama — `repolar/scancode-toolkit.md`), SPDX License List verisi (`repolar/license-list-data.md`; PolyForm kaydı `isOsiApproved=false`) bu görevde çalıştırılmadı; yalnız raporlarından okundu. `docs/acikkaynakarastirma/repolar/cargo-about.md`, `cargo-deny.md` ayrıntıları B03 kapsamındadır ve burada yeniden üretilmedi.

## 12. Kanıt dizini

- Araştırma raporları: `docs/acikkaynakarastirma/repolar/reuse-tool.md` (lisans, CLI, `REUSE.toml` örneği, riskler, maliyet), `repolar/polyform-licenses.md` (SPDX kimliği, UW `LICENSE` eşitliği), `repolar/license-list-data.md` (PolyForm kaydı), `repolar/licensee.md` (PolyForm yok, P2), `repolar/scancode-toolkit.md` (P1 dış tarama), `docs/acikkaynakarastirma/notlar/17-license-i18n.md` (REUSE+SPDX P0 satırı, GPL araç notu `:41`), `docs/acikkaynakarastirma/ozet_ekosistem.md` §2.2 (lisans tablosu, AW bağımlılık notu).
- Yerel klon/kaynak: `_yerel/acikkaynakarastirma/repolar/reuse-tool/REUSE.toml:1-80` (resmî kullanım), `src/reuse/project.py:210-304` (öncelik/okuma mantığı), `src/reuse/global_licensing.py:493-520,567-621` ("latest match wins"), `README.md:345-356` (GPL lisanslama), `_yerel/acikkaynakarastirma/repolar/tree-sitter/LICENSE:1-3`.
- Depo (çalışma ağacı, salt okundu): `LICENSE:1-3`, `NOTICE:1-11`, `Cargo.toml:24`, `deny.toml:18-35,43-49`, `about.toml:9-27,38-43`, `.github/workflows/ci.yml:223,238,240,266,320,326-333,336-486,500,505` (B03 değişiklikleri, çalışma ağacı), `.github/workflows/release.yml:200-215`, `.gitignore:1-45`, `studio/THIRD_PARTY_NOTICES.md`, `editors/vscode/THIRD_PARTY_NOTICES.md`, `studio/public/OFL-Inter.txt:1-5`, `studio/public/OFL-CascadiaCode.txt:1-6`, `docs/ARCHITECTURE.md:8,41,59-60`, `docs/ROADMAP.md:1146,1152`, `docs/bilgi/README.md` (bilgi tabanı kuralı).
- Komut çıktıları (2026-12-19, bu oturum): `git ls-files` (3526; kategori/uzantı sayımları §2); `git grep ... SPDX` (araştırma dışı 0); geçici `python -m reuse lint --json` başlangıç (`files_total 3278`, `compliant false`, `missing_licensing_info 3278`, `files_with_copyright_info 158`); `python -m reuse supported-licenses` (PolyForm-Noncommercial-1.0.0 listelendi); `python -m reuse download PolyForm-Noncommercial-1.0.0` (4694 B), `OFL-1.1`, `MIT`, `ISC`; pilot §6 (`compliant true`, 3278/3278, dağılım 3264 PolyForm / 9 OFL-1.1 / 4 MIT / 1 MIT AND ISC, ~4 sn); `python -m reuse spdx -o` (çıkış 0, ~4,85 sn, 1.425.497 B, 3278 `FileName:`).
- URL: <https://reuse.software/spec/> (REUSE 3.3 — `notlar/17-license-i18n.md:11` ve `reuse/src/reuse/__init__.py:30`); <https://spdx.org/licenses/PolyForm-Noncommercial-1.0.0.html> (`reuse supported-licenses` çıktısı); <https://github.com/fsfe/reuse-tool> (ayna; asıl <https://codeberg.org/fsfe/reuse-tool>); <https://polyformproject.org/licenses/noncommercial/1.0.0>.
