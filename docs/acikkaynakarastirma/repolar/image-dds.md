# image-dds (image-rs/image-dds, crate `dds`)

> **Özet:** %100 güvenli Rust ile yazılmış, 70'ten fazla DDS biçimini çözen ve çoğunu (BC1–BC5, BC7, sıkıştırılmamış) kodlayan, otomatik mipmap üreten olgun DDS kütüphanesi (crate adı `dds`). Çift lisanslı (MIT OR Apache-2.0) olduğundan UW Studio Photo/varlık hattına doğrudan Cargo bağımlılığı olarak alınabilir; P0.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/image-rs/image-dds> · <https://crates.io/crates/dds> |
| Son commit | 2026-11-03, `05b62a8` (GitHub API `repos/image-rs/image-dds`: `pushed_at=2026-11-03T12:10:04Z`, varsayılan dal `main`, 22★, 5 fork, 13 açık konu; klon `git log -1`: 2026-11-03 13:10:03 +0100, "Rust tests on Arm (#125)") |
| Lisans | **MIT OR Apache-2.0** — `Cargo.toml` `license = "MIT OR Apache-2.0"`; `LICENSE-APACHE` (Apache 2.0 tam metni) + `LICENSE-MIT` (Copyright (c) 2025 Michael Schmidt); `README.md` "Licensed under either of" bölümü. Not: GitHub API `license.spdx_id` yalnız `Apache-2.0` gösteriyor (otomatik algılama); belirleyici olan Cargo.toml + iki lisans dosyasıdır. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/image-dds/` — SHA `05b62a8081d4ad85d5af1683432f55511bb7cbf2` (`git rev-parse HEAD`) |
| Dil / boyut | Rust 2021, `rust-version = "1.87.0"`, paket sürümü `dds 0.2.0`; `src/` 32.779 satır (decode/, encode/, header.rs 2.107, layout.rs 909 vd.); `tests/` + `src/` içinde 105 `#[test]`; `fuzz/decoder/`, `benches/decode.rs` + `encode.rs`, `test-data/` snapshot'ları; GitHub boyutu 11.890 KB |
| Öncelik | **P0** — Studio Photo/Assets DDS açma-yazma ve doku denetimi için en temiz Rust çekirdeği (RAPOR §6–7 önerisiyle aynı) |

## Ne yapar (kanıtlı)

- **Kapsam:** "A DDS decoder and encoder written in 100% safe Rust"; 70'ten fazla biçimde decode, çoğunda encode, yüksek ve düşük seviyeli API, rayon ile otomatik çok iş parçacıklı kodlama, kolay otomatik mipmap üretimi (`README.md:9-17`). Paket açıklaması: "DDS de/encoder written in 100% safe Rust" (`Cargo.toml:9`).
- **Bağımlılıklar:** Zorunlu `astc-decode = "=0.3.1"`, `bitflags = "2.4.0"`, `zerocopy = "0.8.14"`; opsiyonel `glam` + `resize` (`encode` feature'ı, varsayılan açık), `rayon` (`rayon` feature'ı, varsayılan açık; "encoding BCn images 5-20x faster") (`Cargo.toml:29-51`). **`intel_tex_2` bağımlılığı yoktur.**
- **Biçim tablosu** (`supported-formats.md`, test üretimi): BC1_UNORM/DXT1 (65), BC2_UNORM/DXT3 (66), BC2 premultiplied/DXT2 (67), BC3_UNORM/DXT5 (68), BC3 premultiplied/DXT4 (69), BC4_UNORM/SNORM (70-71), BC5_UNORM/SNORM (72-73) satırlarının hepsinde **Encoding ✔ ve Dithering ✔**; BC6H_UF16/SF16 (74-75) yalnız decode (**Encoding ❌**); BC7_UNORM (76) **Encoding ✔**; R8G8B8_UNORM (17), R8G8B8A8_UNORM, B8G8R8A8_UNORM, R8G8B8A8_SNORM, R5G6B5, R16G16B16A16_FLOAT gibi birçok sıkıştırılmamış biçim encode ✔; BC3_UNORM_RXGB ve BC3_UNORM_NORMAL (93-94) encode ✔; ASTC satırlarında encode ❌.
- **API ve başlık/layout:** `Decoder<R>` (`src/decoder.rs:14`; `read_surface` 115, `read_surface_rect` 136, `skip_mipmaps` 188, `read_cube_map` 229), `Encoder<W>` (`src/encoder.rs:15`; `mipmaps: MipmapOptions` 32, `new` 144, `new_image` 176, `write_surface` 133, `finish` — `src/lib.rs` high-level docs "Always use Encoder::finish()"). Doku dizileri, cubemap'ler ve volume'ler için `DataLayout`/`ImageView`/`ImageViewMut` ayrımı (`src/lib.rs:60-93`, `src/lib.rs:237-310`). Başlık ayrıştırma/yazma `src/header.rs` (2.107 satır: DX9/DX10 başlıkları; `tests/header.rs` permissive parse + snapshot testleri). Encode seçenekleri: `EncodeOptions` kalite, hata metriği, dithering (`tests/encode.rs:18-26`; CHANGES "All uncompressed formats … dithering").
- **Mipmap ve doğrulama:** `Encoder::write_surface` mipmap zincirini otomatik üretir (`encoder.rs:129-133,170-218`); `Emitter`/`encode()` düşük seviyeli yol `src/encode/mod.rs:133`, `src/encode/encoder.rs:121,244`. `fuzz/decoder/` hedefi ve CHANGES'te "Fuzz untrusted inputs (#60)", "Handle allocation failures and fixed numeric overflow in decoders (#68)" kayıtları güvenilir girdi işleme yönünde kanıttır (`CHANGES.md:1-40`).
- **Sürüm/aktivite:** `CHANGES.md` 0.2.0 (2025-11-10) BC7 encode, daha hızlı/kaliteli BC1–5 encode, R1_UNROM ve sıkıştırılmamış dithering, `Progress` iptal (`CancellationToken`) ekledi; ilk sürüm 0.1.0 (2025-04-30). GitHub'da 22 yıldız, 5 fork, 13 açık konu; son commit 2026-11-03.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (atıfla):** MIT OR Apache-2.0. UW PolyForm-Noncommercial-1.0.0 ile uyumludur. Apache-2.0 seçilirse `LICENSE-APACHE` kopyası + NOTICE/atıf (telif: Copyright (c) 2025 Michael Schmidt) ve değişiklik bildirimi; MIT seçilirse `LICENSE-MIT` + telif bildirimi korunur. Cargo bağımlılığı olarak kullanmak en pratik yoldur.
- **Bağımlılık ağacı ayrıca denetlenmeli:** `astc-decode`, `bitflags`, `zerocopy`, `glam`, `resize`, `rayon` lisansları normalde izin verici ailedir ancak `cargo-deny`/`cargo-about` ile SBOM teyidi gerekir (bu araştırmada koşturulmadı).
- **README/lisans dosyası kanıtı:** `LICENSE-MIT:1-20` (MIT izni), `LICENSE-APACHE:1-25` (Apache 2.0 başlığı), `Cargo.toml:8` (SPDX ifadesi). GitHub API'nin yalnız Apache göstermesi çift lisansı geçersiz kılmaz; iki dosya da depoda mevcuttur.

## UW'ye somut kazanç

- **Photo paneli DDS oku/yaz genişletmesi:** Bugün Studio'nun DDS yazıcısı elle yazılmış yalnız **BC1/DXT1** kodlayıcıdır (`studio/src-tauri/src/image_dds.rs:300-345`); BC2/BC3/BC4/BC5/BC7 veya sıkıştırılmamış DDS yazamaz. Okuma da `image` crate'in DXT1/3/5 decoder'ı + kendi sıkıştırılmamış fallback'ı ile sınırlıdır (`image_dds.rs:66-86,347-423`; `studio/src-tauri/Cargo.toml:31`). `dds` crate ile:
  - **Decode:** DXT1/3/5 yanında BC4/BC5 (normal map), BC7, sıkıştırılmamış 16/24/32-bit, float, cubemap/array/volume DDS'ler önizlenebilir; bozuk/kesik dosyalar `DecodeError` türleriyle anlamlı raporlanır (teşhis/audit).
  - **Encode:** BC1/BC2/BC3/BC4/BC5/BC7 ve sıkıştırılmamış DDS için kalite/hata metriği/dithering/mipmap zinciri ayarlanabilir; `Header` API'siyle **klasik D3D9 başlığı** seçilerek Warband'ın beklediği DX9 biçimi korunur (Warband'ın yalnız sınırlı DX9 DDS alt kümesi desteklediği notu: `mab_brf_file.bt:66-72`). DX10-only biçimlerin (BC6H, DX10 başlıklı biçimler) oyunda çalışmayacağı ayrıca kod tarafında engellenmeli/uyarılmalıdır.
  - **Mipmap üretimi:** Mevcut elle yazılan `encode_dds_bc1` mip zincirini triangle resize ile kendi kuruyor (`image_dds.rs:301-319`); crate bunu kalite seçenekleriyle standartlaştırır, test edilmiş haldedir.
- **Doku denetimi (`assets audit` / Photo):** DDS başlığından biçim, mip sayısı, DX10 uzantısı, array/cubemap/volume düzeni okunabilir; "Warband DX9 kullanmaz" uyarıları ve desteklenmeyen biçim tespiti `Format`/`Header` API'siyle yapılabilir.
- **Golden ve fuzz kültürü:** 105 test, header/layout/pixel/encode snapshot'ları, fuzz hedefi ve `test-data/` çıktıları UW'nin DDS testlerine örnek olur; sahibin izniyle alınmış küçük yerel Warband DDS örnekleriyle kendi golden'larımız kurulurken crate'in test düzeni referans alınır.
- **`image` crate ile iş bölümü:** PNG/JPEG/BMP/TGA dönüşümleri `image`'da kalır; DDS container+kodlama `dds`'e geçer. (Studio'nun `write_image_file` komutu PNG data URL → DDS dönüşümünü zaten yapıyor; adaptör yalnız RGBA8 buffer'ı `dds::Encoder`'a bağlar.)

## Maliyet (gün)

- **Bağımlılık + adaptör spike'ı:** ~1 gün — `Cargo.toml`'a `dds = "=0.2.0"` ekleme (feature gate ile), `image::DynamicImage`→`ImageView`/RGBA8 dönüşümü, D3D9 başlıklı BC1/BC3/BC5 encode ve decode sarmalayıcısı; Vite/Tauri değil Rust tarafı olduğu için JS değişmez.
- **Parite ve golden testleri:** ~1–2 gün — mevcut elle yazılmış BC1 çıktısıyla karşılaştırma (alfa 1-bit/DXT1, mip zinciri, başlık bayrakları), sentetik fixture'lar, CI'da `x86_64-pc-windows-msvc` ve `gnullvm` derleme kontrolü, Photo UI'da DXT3/DXT5/sıkıştırılmamış seçenekleri ve DX10 uyarısı; eski kod çıkarılması.
- **Toplam tahmini: 2–4 gün** (Photo UI format seçimleri ve audit entegrasyonu dahil). Gerekçe: hazır olgun crate + mevcut `write_image_file` sınırı sayesinde yüzey alanı küçüktür; asıl iş hedef derleyici ve oyun uyumluluğu testleridir.

## Riskler ve tuzaklar

- **İsim karışıklığı — kritik:** Bizim `studio/src-tauri/src/image_dds.rs:166-172` yorumumuz "`image_dds` crate'inin encoder'ı `intel_tex_2` çekiyor, `x86_64-pc-windows-gnullvm` hedefinde native static lib yok" diye elle yazılmış kodlayıcıyı gerekçelendiriyor. Oradaki `image_dds` muhtemelen crates.io'daki **başka** bir paket (`image_dds`, Intel ISPC tabanlı); bu rapordaki `image-rs/image-dds` ise crate adı **`dds`** olan, `intel_tex_2` bağımlılığı olmayan projedir (`Cargo.toml:29-36`). Bu ayrım doğrulanmadan "eski engel bizim adayı da vuruyor" denmemelidir; ancak `dds`'in `astc-decode` + `zerocopy` + `glam`/`resize`/`rayon` bağımlılıklarıyla gnullvm hedefinde derlenmesi de bu araştırmada denenmedi (kural gereği cargo koşturulmadı) — ilk iş CI spike'ıdır.
- **MSRV ve kilit:** `rust-version = "1.87.0"` (`Cargo.toml:6`); çalışma alanının toolchain'i bunun altındaysa yükseltme gerekir. Sürüm 0.2.0'da kırıcı API değişiklikleri var (`CHANGES.md:5-22`); bu yüzden `=0.2.0` pinlemesi ve yükseltme notu gerekir.
- **Warband DX9 uyumu:** Crate DX10 başlığı da yazabilir; oyun Warband'da DX10 başlıklı/BC7/BC6H gibi biçimlerin çalışacağı varsayılmamalıdır. Üreteceğimiz dosyaların klasik D3D9 başlığı, DXT1/3/5 veya sıkıştırılmamış olması; `dwFlags`/`dwCaps`/mip sırası/editörün kabulünün oyun içi doğrulanması gerekir. BC7'yi oyuna yazmak yerine yalnız içeride tutmak/yeniden kodlamak gerekebilir.
- **Kalite/alfa farkı:** Mevcut BC1 kodlayıcı karışık blokta 1-bit alfa seçiyor (`image_dds.rs:193-223`); crate'in BC1 alfa modu ve interpolation kalitesi farklı sonuç verebilir. Mevcut kaydedilen dosyalarla byte-by-byte eşitlik beklenmemeli; görsel/ölçülebilir kalite ve oyun içi testle kıyaslanmalıdır.
- **Güvenlik/performans:** `astc-decode` zorunlu bağımlılık olarak ikili boyutu artırır; büyük DDS'lerde (cubemap/array, dev mip zincirleri) bellek sınırı (`image_dds.rs:64` 25 MB sınırı gibi) üst katmanda korunmalı, `DecodeError` güvenli raporlanmalıdır. Crate gençtir (ilk sürüm 2025-04, 22 yıldız, 13 açık konu); API olgunluğu testlerle desteklense de uzun vadeli istikrar için pin + izleme gerekir.
- **Lisans bildirimi:** MIT veya Apache-2.0 seçimini ürün lisans notlarına yazmak ve `LICENSE-*` dosyasını dağıtımla taşımak gerekir; `astc-decode` gibi transitive bağımlılıkların lisansı ayrıca taranmalıdır.

## Öneri

**Al (Cargo bağımlılığı, atıfla) — P0.** İlk somut adım: ayrı bir iş maddesinde `dds = "=0.2.0"` bağımlılığını yalnız DDS encode/decode sarmalayıcısında kullanacak feature-gated bir spike yapmak; klasik D3D9 başlıklı BC1/BC3/BC5 + sıkıştırılmamış DDS'leri sentetik fixture ve oyundan alınmış (dağıtılmayan) örneklerle mevcut elle yazılmış encode ile karşılaştırmak; CI'da Windows hedeflerinde derlemeyi doğrulamak; ancak parite ve oyun içi test geçince elle yazılmış `encode_dds_bc1`'i kaldırmak. Photo panelinde kaydetme biçimi seçimini (DXT1/DXT3/DXT5/sıkıştırılmamış) bu adaptöre bağlamak.
