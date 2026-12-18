# cargo-deny

> **Özet:** Rust workspace bağımlılıklarını `licenses`, `bans`, `advisories` ve `sources` açısından denetleyen, MIT OR Apache-2.0 çift lisanslı Cargo eklentisi. UW deposunda şu an **hiçbir lisans kapısı yok** (`deny.toml`, `about.toml`, `.reuse`, `REUSE.toml`, CI lisans adımı yok; release yalnız elle 2 maddelik `THIRD_PARTY_NOTICES.txt` yazıyor). cargo-deny + `deny.toml` **P0**; CI'a 0,5–1 günde kurulur ve "sıfır GPL/AGPL/MPL/belirsiz crate" politikasını otomatikleştirir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/EmbarkStudios/cargo-deny> |
| Son commit | 2026-12-08, `20320c6f` (`git log -1`: 2026-12-08 12:09:37 +0100, "Fix some typos (#943)"; GitHub API `pushed_at`: 2026-12-08 11:10:01 UTC; erişim 2026-12-18) |
| Lisans | MIT OR Apache-2.0 — GitHub API `license.spdx_id = Apache-2.0` (tek alan); klon `LICENSE-MIT` + `LICENSE-APACHE` ve `Cargo.toml:11` `license = "MIT OR Apache-2.0"` |
| Klon | `_yerel/acikkaynakarastirma/repolar/cargo-deny/` — SHA `20320c6fdfe3ca25572a6bdd67509079f6df5150` (`git log -1`, `rev-parse HEAD`) |
| Dil / boyut | Rust (edition 2024; `Cargo.toml:10`); sürüm 0.22.3 (`Cargo.toml:5`); `rust-version = "1.95.0"` (`Cargo.toml:17`) — README rozeti 1.88.0 diyor (`README.md:14`), çelişki Cargo.toml lehine; GitHub API size 10.507 KB; 2.537★, 152 fork; default `main` |
| Öncelik | **P0** — doğrudan yakın iş (CI lisans kapısı, temiz oda politikası); zaten olgun araç, kod yazımı yok |

## Ne yapar (kanıtlı)

- **Dört denetim:** `licenses`, `bans`, `advisories`, `sources` (`README.md:63-97`; `src/licenses.rs`, `src/bans.rs`, `src/advisories.rs`, `src/sources.rs`; dokümanlar `docs/src/checks/{licenses,bans,advisories,sources}/README.md`). Kurulum/akış: `cargo install --locked cargo-deny && cargo deny init && cargo deny check` (`README.md:27-30,51-57`); CI için `cargo-deny-action` önerilir (`README.md:23`); "hukuki tavsiye değildir" uyarısı (`README.md:25`).
- **`licenses` denetimi:** Her crate'in SPDX lisans ifadesini `[licenses]` yapılandırmasına karşı değerlendirir. İfade kaynağı önceliği: (1) uygulanmış `[[licenses.clarify]]` (kaynak dosyaların hash'i hâlâ eşleşiyorsa), (2) `Cargo.toml` `license`, (3) `license-file` + **tüm** `LICENSE*` dosyaları (birlikte `AND` — hepsi kabul edilmeli); metinden lisans çıkarımı `confidence-threshold` altındaysa hata; `LicenseRef-…` özel kimlikleri ve `exceptions = [{ crate, allow = [...] }]` desteklenir (`docs/src/checks/licenses/README.md:9-28`; `docs/src/checks/licenses/cfg.md:11-42`). Sınırları açıkça yazar: yanlış/eksik lisans beyanı, beyan-dosya uyumsuzluğu ve kod içine gizlenmiş lisanslar yakalanamayabilir (`licenses/README.md:24-28`).
- **`bans` denetimi:** Belirli crate'leri yasaklama (`deny`), aynı crate'in çoklu sürümlerini tespit (`multiple-versions`), `wildcards`, `skip` / `skip-tree` gerekçeleri, `use-instead`, alternatif crate değişimi, `std-replacements` (`docs/src/checks/bans/README.md:1-31`; `src/bans/{cfg,graph,replacements}.rs`).
- **`sources` denetimi:** Bilinmeyen registry ve git kaynaklarını reddetme; yalnız güvenilen kaynaklardan/vendored dosyalardan kurulum (`docs/src/checks/sources/README.md:1-20`; `src/sources/{cfg,diags}.rs`).
- **`advisories` denetimi:** RustSec/duyuru veritabanı üzerinden bilinen güvenlik açıkları, `unmaintained`, `unsound`, `ignore`, çoklu veritabanı desteği (`src/advisories/helpers/{db,index,parse}.rs`; `deny.toml:13-16`).
- **Bu deponun kendi `deny.toml` örneği (`deny.toml:1-57`):** `targets` 6 tier-1 hedef + `all-features`; `[advisories] unmaintained="all"`, `unsound="all"`, `ignore=[]`; `[bans] multiple-versions="deny"`, `wildcards='deny'`, yasak crate'ler `git2`, `gix`, `openssl`, `openssl-sys`, `libssh2-sys`, `cmake`, `windows` + `skip`/`skip-tree` gerekçeleri; `[sources] unknown-registry="deny"`, `unknown-git="deny"`; `[licenses] confidence-threshold=0.93`, `allow = [Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-3-Clause, MIT, ISC, Unicode-3.0, Zlib]`, `exceptions = [{ crate = "zstd-sys", allow = ["BSD-2-Clause"] }]`. Kendi CI'ı `cargo deny -L debug --all-features --locked check` koşar (`.github/workflows/ci.yaml:113`).
- **Test/kapsam:** `tests/` altında 280 dosya (138 `snapshots/`, 126 `test_data/`, 5 `cfg/`, 2 `rustsec-compat/` + kök dosyalar); `src/sarif/{collector,model}.rs` ile SARIF çıktısı, `src/cargo-deny/{check,init,list,fetch,stats}.rs` CLI komutları; `src/licenses/cfg.rs` 525 satır, `src/licenses/gather.rs` lisans dosyası toplama/`clarify` hash doğrulaması.

## Lisans ve kod alınabilir mi

- **MIT OR Apache-2.0 — kod ve yapılandırma örnekleri atıfla alınabilir.** `LICENSE-MIT` (Copyright 2019 Embark Studios) + `LICENSE-APACHE`; `Cargo.toml:11`. GitHub API yalnız `Apache-2.0` gösterir, çift lisans gerçek.
- Pratikte en doğru kullanım **araç olarak** çalıştırmaktır: `cargo install --locked cargo-deny` veya CI'da resmi GitHub Action/ikili kurulumu. Böylece kod kopyalanmaz; UW'nin kendi `deny.toml` dosyası yazılır (kavram ve anahtar adları için `deny.template.toml` / bu deponun `deny.toml`'u referans alınır; birkaç satır şablon kopyalanırsa MIT/Apache bildirimi eklenir).
- `cargo-deny`'nin kendisi hukuki danışmanlık vermez (`README.md:25`); `allow`/`exceptions`/`clarify` kararları lisans politikasına göre insan tarafından gerekçelendirilir.

## UW'ye somut kazanç

- **CI lisans kapısı (acil):** Kök `deny.toml` + `.github/workflows/ci.yml` içinde yeni bir `license-deny` job'u (Ubuntu, `cargo deny --locked check` veya `cargo-deny-action`). `[licenses]` allow listesi UW politikasına göre: `MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0` (gerekirse `Apache-2.0 WITH LLVM-exception`), `unlicensed = "deny"`, `confidence-threshold = 0.93`; GPL-3.0/Apache? hayır — **GPL/LGPL/AGPL/MPL allow listesinde değil**, dolayısıyla workspace'e giremez. `exceptions`/`clarify` yalnız crate adı + gerekçe yorumuyla.
- **Kaynak denetimi:** `[sources] unknown-registry = "deny"`, `unknown-git = "deny"`; böylece yalnız crates.io (ve gerekirse açıkça listelenen git kaynağı) kullanılır. `Cargo.lock` + `--locked` ile tedarik zinciri sabitlenir.
- **Yasaklar / mükerrer sürümler:** `[bans]` ile bilinmeyen/native bağımlılık çeken veya lisansı uyumsuz crate'lerin geri gelmesi engellenir; `multiple-versions` / `wildcards` disiplini ikili boyutunu ve derleme sürelerini korur. (Depoda `image_dds` crate'inin `intel_tex_2` native bağlantısı yüzünden elle DDS yazıcısına geçildiği notu var: `studio/src-tauri/src/image_dds.rs:164-172` — `[bans]` bunun gibi bilinçli kararları kalıcılaştırır.)
- **Güvenlik duyuruları:** `[advisories]` + RustSec, `uw.exe`/`uw-studio.exe` Windows paketlerine giren bilinen açıkları CI'da yakalar.
- **Bildirim üretimi (ayrı adım):** `cargo-about` (Apache-2.0 OR MIT; `EmbarkStudios/cargo-about`, API 2026-10-26 push, 816★ — bu dalgada klonlanmadı; kaynak `notlar/17-license-i18n.md:18`) ile `THIRD-PARTY-LICENSES` üretimi. `release.yml:200-215` şu an yalnız Python 2.7.18 + TaleWorlds notunu elle `THIRD_PARTY_NOTICES.txt`'e yazıyor; Rust crate lisansları otomatik üretilmiyor. `cargo-deny` ile birlikte lisans hijyenisinin ikinci ayağı olur.
- **REUSE/SPDX (ayrı adım):** `reuse-tool` (GPL-3.0-or-later; ayrı süreç olarak çalıştırılır, kodu vendor edilmez; `notlar/17-license-i18n.md:20`) ile dosya başlıkları/`REUSE.toml` ve `reuse lint`; `CONTRIBUTING` kapsamı. cargo-deny bunu kapsamaz, tamamlayıcıdır.

## Maliyet (gün)

- **0,5–1 gün:** `deny.toml` yazımı (allow listesi + `unlicensed`/`confidence-threshold` + `sources` + `bans` başlangıç), CI job'u (Ubuntu; `cargo-deny` kurulumu; `cargo deny --locked check`), ilk koşuda çıkan ihlallerin incelenmesi ve gerekçeli istisnaların yazılması. **cargo-about + `THIRD-PARTY-LICENSES`** ek 0,5–1 gün; REUSE/SPDX ise ayrı 1–2 gün.

## Riskler ve tuzaklar

- **Kapı ≠ hukuki güvence:** `Cargo.toml`'da yanlış beyan edilen lisans, eksik/uyumsuz lisans dosyası veya kaynak koda gizlenmiş lisans yakalanmayabilir (`docs/src/checks/licenses/README.md:24-28`). Ciddi yeni bağımlılıklarda elle göz atma sürer.
- **İstisna erozyonu:** Her yeni crate için `exceptions`/`clarify`/`skip` eklenirse kapı işlevsizleşir. Kural: her istisna yanına crate + neden + onay satırı; süresiz istisna yok.
- **İlk koşu gürültüsü:** Mevcut `Cargo.lock`'ta çok sürüm (`multiple-versions`), wildcard veya bazı lisanslar (ör. Unicode-3.0, LLVM exception) çıkabilir. `bans` için başlangıçta `multiple-versions = "warn"` yapıp `licenses`/`sources`'u hemen `deny` yapmak; uyarıları ayrı işe yazmak daha yumuşak bir geçiş sağlar.
- **Toolchain:** `rust-version = "1.95.0"` (`Cargo.toml:17`); CI'daki stable toolchain 2026-12-10 pinli (`ci.yml`), MSRV'yi karşılaması beklenir ama doğrulanmalı. README rozeti 1.88.0 eski olabilir; Cargo.toml esas alınmalı.
- **Lisans metni / Apache uyumu:** cargo-deny binary'sini yeniden dağıtırsak MIT+Apache metin/bildirim; yalnız CI'da çalıştırırsak dağıtım yok. `deny.toml` şablonundan alınan yorum/anahtarlar lisanslı değildir ama şablonun birebir kopyası için yine atıf iyi pratiktir.
- **PolyForm-Noncommercial-1.0.0:** UW'nin kendi workspace lisansıdır (`Cargo.toml:24`); cargo-deny kendi crate'ini değil, bağımlılıkları denetler. UW'ye bağımlılık olarak giren çoğu crate zaten MIT/Apache/BSD'dir; `licenses` listesi buna göre yazılmalı.

## Öneri

- **Al (araç + kendi `deny.toml`'u, atıfla)** — **P0, ilk hamle.** İlk somut adım:
  1. Kök `deny.toml`: `[licenses]` `unlicensed = "deny"`, `confidence-threshold = 0.93`, `allow = ["MIT","Apache-2.0","Apache-2.0 WITH LLVM-exception","BSD-2-Clause","BSD-3-Clause","ISC","Zlib","Unicode-3.0"]`; `[sources] unknown-registry = "deny"`, `unknown-git = "deny"`; `[bans] wildcards = "deny"`, `multiple-versions = "warn"` (sonra `deny`'ye sıkılaştır).
  2. `.github/workflows/ci.yml`'a `license-deny` job'u (`ubuntu-latest`, `cargo deny --locked check`; veya `cargo-deny-action`); ilk koşu çıktısını PR/commit'ta raporla.
  3. Ardından `cargo-about` ile `THIRD-PARTY-LICENSES` üretimini `release.yml`'a ekle (elle yazılan `THIRD_PARTY_NOTICES.txt`'i tamamlayacak şekilde).
