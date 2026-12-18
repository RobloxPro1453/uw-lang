# FastNoiseLite (Auburn/FastNoiseLite)

> **Özet:** 16 dile port edilmiş, MIT lisanslı taşınabilir gürültü (noise) kütüphanesi; Rust sürümü crates.io'da `fastnoise-lite` 1.1.1 olarak yayımlı. UW Worldgen için OpenSimplex2/Perlin/Value/Cellular + FBM/Ridged/PingPong + domain warp alanlarını seed'li üretmek üzere sürümü pinlenmiş doğrudan Cargo bağımlılığı adayı; kod alınabilir (MIT), asıl kazanç hazır crate.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/Auburn/FastNoiseLite> · crates.io: <https://crates.io/crates/fastnoise-lite> |
| Son commit | 2026-06-21, `785f37a` (`git log -1`: `2026-06-21 20:35:59 +0100`, "Add missing parens in C variant of SingleValueCubic3D (#177)"; GitHub API `repos/Auburn/FastNoiseLite`: `pushed_at=2026-10-17T21:55:56Z`, `default_branch=master`, `archived=false`. Klon `--depth 1` tek commit olduğundan tarih farkının hangi dal/etiketten geldiği klonda görülmüyor) |
| Lisans | MIT — GitHub API `license.spdx_id=MIT`; kök `LICENSE` ("MIT License", Copyright(c) 2020 Jordan Peck + Contributors); `Rust/Cargo.toml` `license = "MIT"`; `JavaScript/package.json` `"license": "MIT"`; `Rust/src/lib.rs:1-4` MIT başlığı. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/fastnoiselite/` — SHA `785f37a9ad76e283586a379675085f2063ae03f7` (`git log -1 --depth 1`; `git status` temiz) |
| Dil / boyut | 16 dil portu (C, C++, C#, Java, JavaScript/TypeScript, Rust, Go, Zig, Odin, Fortran, Haxe, GML, Pascal, PowerShell, GLSL, HLSL) + C++ `WebPreviewApp` (523 satır). Klon: 53 izlenen dosya, çalışma ağacı 2,0 MB; `Rust/src/lib.rs` 135 KB / 2.709 satır; C# portu 2.141 satır. GitHub boyutu 1.973 KB; 3.634★, 387 fork, 32 açık issue; son GitHub release `v1.1.1` (2024-03-05). Erişim: 2026-12-18 |
| Öncelik | **P0** — Worldgen'in deterministik yükseklik/arazi alanı üretimi için düşük maliyetli, MIT uyumlu, Rust-native bağımlılık; RAPOR.md:404 ve notlar/03-map.md:42 ile uyumlu |

## Ne yapar (kanıtlı)

- **Özellik listesi (`README.md:15-24`):** 2D & 3D örnekleme; OpenSimplex2, OpenSimplex2S, Cellular (Voronoi), Perlin, Value, Value Cubic; OpenSimplex2 tabanlı ve Basic Grid Gradient domain warp; tümü için çoklu fractal seçenekleri; float/double desteği.
- **Rust API (`Rust/src/lib.rs`):** `NoiseType` (6 tür; `:109-117`), `RotationType3D` (`:119-124`), `FractalType` (`None, FBm, Ridged, PingPong, DomainWarpProgressive, DomainWarpIndependent`; `:126-134`), `CellularDistanceFunction` (4; `:136-142`), `CellularReturnType` (7; `:144-153`), `DomainWarpType` (3; `:155-160`). `FastNoiseLite` struct'ı `:210`, `new()` `:272`, `with_seed()` `:277`, `get_noise_2d/3d()` `:424/:444`, `domain_warp_2d/3d()` `:467/:483`; FBM/Ridged/PingPong üretimi `:1026` sonrası, fractal sınır hesabı `calculate_fractal_bounding()` `:677`.
- **Crate özellikleri (`Rust/Cargo.toml`):** paket `fastnoise-lite` sürüm `1.1.1`, edition 2021; feature'lar `default = ["std"]`, `f64`, `std`, `libm`; tek opsiyonel bağımlılık `num-traits = "0.2.18"` (`default-features = false`). `f64` seçilince `std` varsayılanı kalkıyor (Rust/README.md "Feature Flags" bölümü); `libm` ile `no_std`.
- **Yayın (crates.io API, erişim 2026-12-18):** `max_version = 1.1.1`, `updated_at = 2024-03-05`, toplam indirme 276.976; yayın iş akışı `.github/workflows/publish-rust.yml` (`Rust/Cargo.toml` değişince `cargo publish` ile crates.io'ya).
- **Test durumu:** Rust crate'te `#[test]` yok; tüm depoda otomatik test yalnız `JavaScript/test/FastNoiseLite.test.ts` (164 satır, 3 `test(...)`: README basit örnek `:18`, domain warp örneği `:49`, görsel üretme `:61`) ve Zig portundaki `std.debug.assert` çağrıları. Test/benchmark korpusu zayıf; golden değerler kullanan tarafça yazılmalı.
- **Web önizleme:** `WebPreviewApp/` (C++ `main.cpp` 523 satır + CMake) parametreleri görsel denemek için; README'de barındırılan sürüm bağlantısı var. Wiki (Getting Started/Documentation) repo dışında.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT, atıfla).** Depo kökü `LICENSE` standart MIT metni; `Rust/Cargo.toml`, `JavaScript/package.json` ve GitHub API de MIT diyor. UW PolyForm-Noncommercial-1.0.0 ile uyumlu. Kopyalama/uyarlamada telif + MIT izin metni + kaynak bağlantısı dosya başına/commit'e konmalı.
- **Üçüncü taraf atıfları:** README "Credits" (`README.md:87-102`) OpenSimplex2 algoritması (KdotJPG) ve CubicNoise (jobtalle) ile port yazarlarını anıyor. MIT kapsamı içindeki bu atıflar lisans dosyasında korunmalı.
- **Pratik yol:** Kodu UW deposuna vendor etmek yerine `fastnoise-lite = "=1.1.1"` ile crates.io bağımlılığı kullanmak (en az bakım, lisans bildirimi `Cargo.lock`/NOTICE ile). Vendor/port gerekirse `LICENSE` + `Rust/src/lib.rs:1-4` başlığı korunur; opsiyonel `num-traits` bağımlılığının lisansı (MIT/Apache-2.0) ayrıca bildirilir.

## UW'ye somut kazanç

- **Kapanan eksik — Worldgen'de seed'li temel alan üretimi:** UW'de henüz Worldgen yok; planlanan prosedürel Calradia üreticisi için ilk ihtiyaç deterministik yükseklik/arazi gürültüsü. `fastnoise-lite` bu katmanı OpenSimplex2, Cellular/Voronoi, Perlin, Value, FBM/Ridged/PingPong ve domain warp ile tek crate'te karşılar; `uw_sim`/yeni Worldgen modülünde yükseklik alanı, nem/sıcaklık gürültüsü, biyom sınırı bozulması gibi adımlar için doğrudan kullanılır.
- **Somut entegrasyon:** Worldgen crate'ine `fastnoise-lite = "=1.1.1"` (varsayılan `std` + `f32`; gerekirse `features = ["f64"]`) sabit pin; `with_seed(seed)` + parametre paketi (frekans, octave, lacunarity, gain, fractal türü) Worldgen `seed`/ayar kaydından beslenir. Pin sayesinde UP'nin ürettiği arazi ileride sürüm değişse bile aynı seed ile yeniden üretilebilir; seed + parametre + küçük örnek matris üzerinden golden testler yazılır.
- **Karşılaştırma ve seçim:** RAPOR.md:403-404 ve notlar/03-map.md:19-20 `symbios-ground`, `noise-rs` ve `fastnoise-lite`'i Worldgen prototipi adayları olarak listeliyor. `fastnoise-lite` hız/taşınabilirlik ve averaj düşük bağımlılık yüzeyiyle "temel gürültü katmanı"; `symbios-ground` erozyon/hidrolik gibi üst düzey üreticiler için ayrı değerlendirilmeli. Parametre keşfi `WebPreviewApp` mantığından ilham alınarak Studio `map` panelinde önizlemeye bağlanabilir.
- **Sınır:** Bu kütüphane yalnız gürültü üretir; Warband estetiğine benzer arazi şekli, yerleşim dağılımı, nehir ve krallık üretimi FMG/mapgen4 raporlarındaki üst katmanların işi. Çıktı `-1..1` aralığında olduğundan 0..1'e yeniden eşleme çağıran tarafta yapılmalı (`Rust/README.md:36`).

## Maliyet (gün)

- **Bağımlılık olarak ekleme + sarmalayıcı + golden testler: ~0,5-1 gün.** Gerekçe: crate hazır; iş Worldgen modülünde ince bir sarmalayıcı (seed/parametre kaydı, 2D/3D alan örnekleme), sabit sürüm pinleme, lisans/atıf kaydı ve seed→çıktı golden testlerinden ibaret.
- **Kendi Rust kaynağını kopyalayıp vendor etmek: ~2-3 gün (önerilmez).** `Rust/src/lib.rs` 2.709 satır; MIT izin verir ancak crates.io sürümü varken bakım yükü ve güncelleme takibi gereksiz.
- **Asıl özellik (ayrı iş):** Worldgen katmanları, parametre seçimi ve oyun içi araziye dönüşüm/en güzelleştirme ayrı tasarım+yapım işidir; `fastnoise-lite` bunun yalnız temel gürültü adımını çözer.

## Riskler ve tuzaklar

- **Test yokluğu:** Rust crate'te test yok; JS testleri yalnız 3 örnek. "Crates.io'da 277 bin indirme" kalite kanıtı sayılmamalı; UW tarafında belirli seed/parametre çıktıları golden testle sabitlenmeli, sürüm yükseltmesinde bu testler koşulmalı.
- **Feature tuzağı:** `f64` etkinleştirilince varsayılan `std` kalkıyor (`Rust/README.md:23-29`); `f64` kullanılacaksa `std` (veya `libm`) açıkça eklenmeli. `no_std` hedeflenmiyorsa varsayılan `std` ile kalınmalı.
- **Sürüm durgunluğu:** crates.io son yayın 1.1.1 (2024-03-05); depo 2026'da başka dillerde güncellenmeye devam etse de Rust API'si uzun süredir aynı. Sürüm pinlenmeli; yeni sürüm çıkınca altın testlerle karşılaştırılmalı.
- **Lisans temiz ama atıf:** MIT; algoritma kredileri (OpenSimplex2, CubicNoise) korunmalı. `LICENSE` tüm depo için tek dosya; port dizinlerinde ayrı lisans dosyası yok (kaynak başlıkları/README'de belirtilmeli).
- **Yanlış güven / estetik:** Hızlı ve taşınabilir olması Warband'a "benzer" arazi üreteceği anlamına gelmez; ölçek, frekans, octave ve maske seçimi oyun içi/önizleme ile ayarlanmalı. Gürültü tek başına deterministik dünya üretmez; diğer adımların da (özellikle Voronoi hücre, yerleşim, nehir, RNG) deterministik olması gerekir.
- **Klon tarih farkı:** API `pushed_at=2026-10-17`, son commit 2026-06-21; `--depth 1` klonunda aradaki push görünmüyor. Rapor içeriği 785f37a anlık görüntüsüne dayanır.

## Öneri

**Al / bağımlılık olarak kullan (atıfla).** İlk somut adım: Worldgen prototipinde `fastnoise-lite = "=1.1.1"` sabit sürümle OpenSimplex2 + FBm için 2D yükseklik alanı üreten küçük bir `noise` sarmalayıcısı yazmak; `LICENSE`/atıf kaydını eklemek ve en az bir "seed + parametre → örnek matris" golden testi oluşturmak. İkinci adım: aynı seed/parametre setiyle `symbios-ground`/`noise-rs` karşılaştırması yapıp Worldgen için tercih kararını not etmek. Öncelik **P0** (Worldgen yakın işini doğrudan hızlandırır, maliyeti yarım gün).
