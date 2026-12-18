# oxipng

> **Özet:** Rust ile yazılmış, çok iş parçacıklı, kayıpsız PNG/APNG optimizatörü; hem CLI hem kütüphane olarak çalışır. UW'nin Studio/asset dışa aktarma ve `uw pack` paketleme yolunda PNG'leri küçültmek ve metadata'yı denetlemek için olgun, MIT lisanslı isteğe bağlı bir araçtır; çekirdek derleyici bağımlılığı değildir (P1).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/oxipng/oxipng> |
| Son commit | 2026-12-11, kısa `2b17f56` (`git log -1`: `2026-12-11 07:48:02 +1300`, mesaj "Fix MSRV in read me"; GitHub API paylaşılan IP kotası yüzünden 403 döndü; `github.com/oxipng/oxipng` HTML sayfası `isArchived:false`, `spdxId:"MIT"`; erişim 2026-12-18) |
| Lisans | **MIT** — `LICENSE` "The MIT License (MIT) Copyright (c) 2016 Joshua Holmer"; `Cargo.toml` `license = "MIT"`; HTML `spdxId:"MIT"` |
| Klon | `_yerel/acikkaynakarastirma/repolar/oxipng/` — SHA `2b17f565eb075c0a0ca554e922a19a922935ecf5` (`git log -1`, `--depth 1`, dal `master`) |
| Dil / boyut | Rust (edition 2024, crate sürümü `10.2.1`, MSRV `1.88.0`); 43 `.rs` dosyası / 10.448 satır Rust; 314 izlenen dosya, klon 28,7 MB; `tests/` altında 10 test dosyası ve 300 `#[test]` (ayrıca `src` içinde 1 test) |
| Öncelik | **P1** — PNG çıktıları için olgun, hazır araç; v0.4.0 çekirdek kapısı değil, v0.5 asset/paketleme ve Studio dışa aktarma işine isteğe bağlı CLI/kütüphane olarak değer katar |

## Ne yapar (kanıtlı)

- **Kayıpsız PNG/APNG optimizasyonu:** README "multithreaded lossless PNG/APNG compression optimizer"; `src/lib.rs:168` `optimize(InFile, OutFile, &Options)` dosya/stdin → dosya/stdout akışını, `src/lib.rs:286` `optimize_from_memory(&[u8], &Options)` bellek içi optimizasyonu, `src/lib.rs:70-160` `RawImage` + `create_optimized_png` ise ham pikselden PNG üretmeyi sağlar. Kütüphane kullanımında `binary` özelliğinin kapatılması önerilir (README "Library Usage").
- **Seçenekler ve optimizasyon seviyeleri:** `src/options.rs:88-156` `Options`; filtre stratejileri, interlacing (`interlace`), alfa optimizasyonu (`optimize_alpha`), bit derinliği/renk türü/palette/grayscale indirgemeleri, IDAT yeniden kodlama, `force`, `strip: StripChunks`, `deflater` (varsayılan libdeflater; Zopfli özelliği), `timeout` ve eşik alanları. CLI'da `-o 0..6`/`-o max` (varsayılan `2`; README "not a brute-force optimizer" diyerek üst seviyenin her zaman daha küçük sonuç vermediğini açıkça yazar), `--fix`, `--force`, `--zopfli`, `--alpha`, `--interlace`, `--timeout`, eşikler (`src/cli.rs`; `MANUAL.txt:11-200`).
- **Girdi/çıktı ve metadata denetimi:** `MANUAL.txt:45-80` `--preserve`, `--dry-run`, `--strip safe|all|<liste>`, `--keep`, `--recursive`, `--dir`, `--out`, `--stdout`; `-s` = `--strip safe`. `src/headers.rs:78-103` `StripChunks` varyantları (`None`, `Strip`, `Safe`, `Keep`, `All`); `Safe` görüntüyü etkilemeyen parçaları atar, `Keep` yalnız listelenenleri korur. `MANUAL.txt:54-71` uyarıları: `--strip all` APNG'yi standart PNG'ye çevirir; `bKGD/sBIT/hIST` renk türü/bit derinliği değişince zaten atılır; `caBX` ve `iDOT` varsayılan olarak atılır, `--keep` ile korunmaları optimizasyonu iptal eder.
- **İndirgeme ve sıkıştırma motoru:** `src/reduction/{palette,bit_depth,color,interlace,alpha}.rs` (palette sıralama algoritmaları: `src/reduction/palette.rs:77,135,144,159`; 16→8 bit `src/reduction/bit_depth.rs:11,61`; RGB→grayscale / indexed `src/reduction/color.rs:38,101,142`); `src/filters/` satır filtreleri; `src/deflate/` libdeflater/Zopfli sarmalayıcıları. Zaman aşımı `Deadline` (`src/lib.rs:528-560`) her deneme öncesi kontrol edilir; devam eden tek bir işlem kesilmez (`MANUAL.txt:196-200`).
- **APNG sınırı:** README "APNG support" yalnız alfa optimizasyonu, tüm karelerin yeniden filtrelenmesi/sıkıştırılması; dönüşümler kapalıdır. `src/apng.rs` ve `tests/files/apng_file.png` vardır.
- **Paralellik ve determinizm:** `src/main.rs:106` `par_iter()` ile dosyalar paralel işlenir; `-t/--threads` ve `--sequential` (`MANUAL.txt:211-219`) sıra determinizmi ve CPU/bellek sınırı için vardır (işlem sırası determinizmi isteniyorsa dosya paralelliğini `--sequential` kapatır).
- **Test ve CI yapısı:** `tests/alpha.rs`, `filters.rs`, `flags.rs`, `interlaced.rs`, `interlacing.rs`, `lib.rs`, `raw.rs`, `reduction.rs`, `regression.rs`, `strategies.rs` (toplam 300 `#[test]`) ve `tests/files/` altında filtre/derinlik/renk türü matrisi, bozuk başlık, APNG, C2PA imzalı PNG gibi fikstürler. `.github/workflows/oxipng.yml`, `docker.yml`, `deploy.yml` mevcut; bu incelemede derleme/test **çalıştırılmadı** (kurallar gereği `cargo` yok).
- **Yazma davranışı (güvenlik açısından önemli):** `src/lib.rs:247-268` çıktıyı doğrudan `File::create(output_path)` ile hedef yolun üzerine yazar; geçici dosya + atomik `rename` yoktur. `--preserve` yalnız yazma bittikten sonra izinleri ve değişiklik zamanını geri koyar (`src/lib.rs:270-281`). Aynı dosyaya yerinde optimizasyon sırasında süreç kesilirse hedef PNG yarım/bozuk kalabilir.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (MIT).** `LICENSE` MIT metnidir; `Cargo.toml` `license = "MIT"`; GitHub HTML `spdxId:"MIT"`. UW'nin PolyForm-Noncommercial-1.0.0 kuralına göre MIT, atıf ve lisans bildirimiyle Cargo bağımlılığı olarak kullanılabilir ya da uyarlanabilir.
- Kaynak dosya/parça kopyalanırsa Joshua Holmer telif satırı ve MIT izni korunur; `Cargo.toml` bağımlılığıysa `Cargo.lock` ve lisans bildirimi (ör. `NOTICE`/belge) yeterlidir. `tests/files/` altındaki PNG fikstürlerinin ayrı kökeni olabilir; test görselleri kopyalanmadan önce köken lisansı ayrıca doğrulanmalıdır — bu incelemede her fikstürün kökeni doğrulanamadı.
- Kod tabanının tamamını UW deposuna gömmek gerekmez; en düşük riskli kullanım isteğe bağlı dış CLI veya Cargo'da opsiyonel özellik olarak bağlamaktır.

## UW'ye somut kazanç

- **Studio/asset dışa aktarma (PNG üreten yollar):** `image` crate'i zaten Studio'da PNG/JPEG/BMP/TGA/DDS okuma için kullanılıyor (`studio/src-tauri/Cargo.toml:31`); oxipng bu PNG çıktılarını kayıpsız küçültmek, gereksiz metadata parçalarını seçerek temizlemek için doğrudan adaydır. Kullanıcıya `--dry-run` ile "kazanç X bayt / %Y" raporu, `--strip safe` ya da açık `--keep ...` seçimi ve `-o` seviyesi sunulabilir.
- **`uw pack` / paketleme:** Mod paketine giren PNG'lerin boyutunu düşürmek, paket raporunda dosya başına kazanç ve atılan metadata parçalarını göstermek; APNG içeren paketlerde `--strip all` kullanılmaması gerektiğini uyarı olarak yazmak (MANUAL'deki "all converts APNGs to standard PNGs" tuzağı).
- **Denetim aracı:** `StripChunks::Keep`/`Strip` ve `Safe` semantiği, UW'nin "metadata'da ne var, hangisi güvenle atılır" raporu için hazır bir sözlüktür; C2PA/imzalı içerik gibi parçaların otomatik silinmemesi eşiği tasarlanırken `MANUAL.txt:64-68` ve `tests/files/c2pa-signed.png` dikkate alınmalıdır.
- **Kütüphane API'si:** `optimize_from_memory` ve `RawImage::create_optimized_png` sayesinde geçici dosya açmadan bellek içi optimizasyon mümkündür; ancak dosyaya yazacak çağıran UW kodu kendi geçici dosya + atomik yeniden adlandırma sarmalayıcısını kullanmalıdır.

## Maliyet (gün)

- **Dış CLI entegrasyonu (önerilen ilk yol): 0,5–1 gün.** Ayarlarla açılan isteğe bağlı `oxipng` çalıştırılabilir yolu, sürüm/çıkış kodu kontrolü, `--dry-run` ve JSON/özet çıktısı, süreç zaman aşımı, geçici dosyaya yazıp doğruluk (PNG yeniden açılabiliyor mu / boyut) kontrolü ve atomik `rename`, 5–8 küçük test (bozuk PNG, optimizasyon gerekmiyor, APNG, `--preserve`, iptal). Araç yoksa özellik sessizce devre dışı kalır.
- **Cargo'da opsiyonel kütüphane bağımlılığı: 1–2 gün.** `default-features=false` ile `binary` kapatma, MSRV (Rust 1.88.0) ve bağımlılık ağacı (rayon/libdeflater/zopfli/clap) incelemesi, lisans bildirimi, bellek içi API için testler; derleme süresi ve ikili boyut etkisi ölçülür.
- **Kendi optimizasyonunu yazmak: önerilmez** (haftalar); bu olgunlukta bir araç varken gereksizdir.

## Riskler ve tuzaklar

- **Veri kaybı / atomik olmayan yazma:** Kaynak hedef dosyayı doğrudan `File::create` ile açar (`src/lib.rs:247-268`). UW kuralı 1 gereği yerinde optimizasyon asla doğrudan oxipng'e bırakılmamalı; önce geçici dosyaya yaz, çıktıyı doğrula, sonra atomik `rename` et (veya önce yedek al). `--preserve` bunu çözmez.
- **`--alpha` teknik olarak kayıplıdır:** Tamamen saydam piksellerin renk değerlerini değiştirir (README "technically a lossy transformation"). Piksel-mükemmel testler, görsel karşılaştırma ya da gizli RGB'nin anlamlı olduğu asset'lerde istenmeyebilir; varsayılan kapalı tutulmalı, kullanıcı bilinçli açmalı.
- **Metadata sürprizleri:** `caBX` ve `iDOT` varsayılan olarak atılır; `--keep` ile korunurlarsa optimizasyon iptal olur (`MANUAL.txt:64-68`). `--strip all` APNG'yi PNG'ye çevirir. `--strip safe` bile bazı parçaları (cICP, iCCP, sRGB, pHYs, acTL, fcTL, fdAT hariç) siler; imza/provenance metadata'sı olan PNG'lerde kullanıcı onayı ve `--keep` gerekir.
- **Zaman aşımı yumuşaktır:** Süre kontrolü her deneme öncesidir; tek bir yavaş sıkıştırma denemesi bütçeyi aşabilir (`MANUAL.txt:196-200`). UI iş parçacığında çalıştırılmamalı, alt süreç/arka plan görevi olarak sınırlanmalıdır.
- **Determinizm ve kaynak kullanımı:** Varsayılan çok iş parçacıklıdır; dosya işleme sırası determinizmi için `--sequential` veya `--threads 1` gerekir (`MANUAL.txt:211-219`). Büyük klasörlerde CPU/bellek tüketimi sınırlandırılmalıdır.
- **Bakım/uyum:** Depo canlı (`maintenance = actively-developed`, sürüm 10.2.1, edition 2024, MSRV 1.88.0); UW çalışma alanının Rust sürümü ve hedef platformlarıyla uyum ayrıca kontrol edilmeli, sürüm sabitlenmelidir (`Cargo.lock`). APNG desteği sınırlıdır; animasyonlu PNG'lerde dönüşüm beklenmemelidir.
- **Fikstür lisansı:** `tests/files` görselleri bu raporda tek tek lisans doğrulamasından geçirilmedi; UW test korpusuna kopyalanmamalıdır.

## Öneri

**Al / uyarla — isteğe bağlı araç olarak (P1), çekirdek bağımlılık değil.** İlk somut adım: Studio/asset dışa aktarma veya `uw pack` için ayarla açılan bir `oxipng` alt süreç sarmalayıcısı prototipi (yol yoksa devre dışı); varsayılan `-o 2 --strip safe --dry-run` mantığı, çıktıyı geçici dosyaya yazıp doğrulama + atomik `rename`, `--alpha` ve `--strip all` için açık onay/uyarı, süreç zaman aşımı ve 5–8 test. Olumlu ölçümden sonra istenirse Cargo'da opsiyonel kütüphane bağımlılığına geçilir; kod tabanı kopyalanmaz.
