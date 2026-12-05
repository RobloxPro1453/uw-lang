# Devir (`2026-12-05` akşam: yeni oturum buradan başlar)

## EN SON (2026-12-05 gece, /goal turu kapandı): önce bunu oku

**Durum:** master = origin/main, `cargo test --workspace` yeşil (sayı PROGRESS'te). Bu turda biten (4 oturum): B3.3–B3.5 fonksiyonlar +
`inline fn`, B2.4 liste parametresi, B1.3 `true`=1000, C2.1 `when` blokları, C2.4 `every frame`, B3.2 `while` uyarısı, C1 `lib/` +
`uw fix imports` + döngüsel import hatası, C3.1–C3.2 `class` (`crates/uw_core/src/lower/class.rs`), B0.1/B0.2 altın ağ + kit özdeşliği,
B0.3 bölme (`lower/` 16 dosya, `mod.rs` 1403 satır). CodeRabbit: tüm turlar yapıldı, kalan küçükler CHECKUP'ta. İlerleme: v1 %8, çekirdek %19.

**Yeni oturumun ilk işleri (sahibinin isteği, 2026-12-05, sırayla):**
1. **Verim incelemesi (kapsamlı ama limiti az yiyerek):** 1–2 oturum önce ~2 saat aralıksız, 2–3 alt ajanla çalışılmış ve 5 saatlik
   limitin yalnız %30–40'ı harcanmıştı. Loglardan (`cv status` tur ölçüleri: Claude çağrı, yük, bağlam ort/son, kod satırı; oturum
   dökümleri; git log) o turu bu tur ve önceki turlarla karşılaştır: limit %/biten madde, test artışı, kod/çağrı, bağlam büyüklüğü.
   Gerçekten verimli miydi, neden? Ders çıkarsa `cv lesson` (genelleşiyorsa `--evrensel`) ve KARARNAMELER'e yöntem; gerekirse turların
   gidişatını eskiyle kıyaslayan kalıcı bir komut yaz (ör. `cv` ya da `uw` altında). Bu turda görülen: bağlam ~%47'ye çıktı, ana oturum
   tek başına çok iş yaptı; alt oturumlar (golden-net, lower-split) ucuz ve hızlıydı.
2. **"Baştan sona neler yaptık" görünümü** (hafıza `history-view`): README/ROADMAP'te eski işler dahil, durak durak, tarihli, güzel biçimde
   "neredeyiz". Bir sonraki büyük belge güncellemesinde (README yeniden tasarım + tüm belgeler).
3. Sonra dil: C3.3 (`class` metin/konum alanı), C1.2 kalanı (`uw_<modül-yolu>_<ad>`, ad çakışması; `as` yapıldı), B2.1/B2.6 (metin ve konum değerleri), D (`wait`).
   Not: 1. ve 2. madde bu turda alt oturumlarla yapıldı (`py/round_compare.py`, README zaman çizelgesi); `examples/alex/*.lock`'ta
   birinin `--debug` derlemesinden `uw_dbg_*` girdileri var → kit özdeşliği testi çalışma alanında kırmızı (derleyici hatası değil).
   Açık soru: SORULAR "lib/ dinleyebilir mi" (DIL_V1 §9 uygulandı).

**Dikkat:** bağlam büyüyünce turu yeni oturumda sürdür; büyük işleri alt oturumlara ver (worktree), ana oturum incele/birleştir.

## Sahibinin kuralları (2026-12-05)

- **Önce derleyici ve dil;** mikro (sınav kodu) hataları CHECKUP "Ertelenen mikro hatalar"da bekler, onlara CodeRabbit harcanmaz.
- **Tek fren 5 saatlik plan limiti** (`get_usage`); `cv guard` haftalık KOTA_FRENI/UYARI işi durdurmaz (KARARNAMELER).
- Her turda 1–2 derleyici adımı; paralel oturum yok; CodeRabbit en sonda birleşik işe tek kez; bitince sade özet.
- **Free Company = test modu;** amiral gemisi ekonomi/tüccarlık modu (kapsam henüz konuşulmadı, kod yazılmaz).

## Yeni oturum: ilk işler (sahibi CHECKUP'a deneme sonuçlarını yazıp "merhaba" diyecek)

1. `git status` → CHECKUP'taki **Sonuç:** satırlarını oku (sahibinin elle yazdıkları; ezme). İki yeni deneme:
   - **#1 `log_probe`:** gelen gerçek `rgl_log.txt` satırlarıyla `crates/uw_cli/tests/fixtures/rgl_log_sample.txt` ve
     `rgl_log_expected.txt` yenilenir; KNOWLEDGE'taki "doğrulanmadı" (`LINE NO` tabanı, `At script` sırası) kanıtla düzeltilir;
     `uw log` gerçek kayıtla çalıştırılıp sahibine sonucu gösterilir. Biçim tahminden farklıysa `crates/uw_cli/src/log.rs` düzeltilir.
   - **#2 `--debug`:** satırlar beklendiği gibiyse A1.1 oyunda kanıtlandı (ROADMAP/KNOWLEDGE'a [DENEY]); değilse kök neden.
   - Her bulguyu mikro (sınav kodu) / makro (dil/derleyici) diye ayır; mikro ertelenir.
2. Makro hata: `call.script(<sayı>)` kiti çökertiyor (CHECKUP "Henüz düzelmeyenler"); küçük, ilk turda düzelt (derleme hatası ya da doğru biçim).
3. Sonra yol haritası: **S3 sadeleştirme meclisi** (`docs/meclis/v2/S3_GUNDEM.md`) ya da **B'nin kalanları** (B1 bool/none, B2.4 liste her tür,
   B3.3–B3.6 fonksiyon tam) → C (`class`, `when`) → D (`wait`). Amiral gemisi ekonomi modu B–D'ye dayanır.
4. Temizlik (sahibine sor): yerel `claude/b3-*`, `claude/b2-tuples-*` dalları master'da, silinebilir. `examples/alex/quick_strings.lock`
   eski bir derlemeden kirli; sorulmadan commit edilmez.

## İlerleme ölçüsü (README'deki, 2026-12-05)

`assets/readme/make-progress.ps1 -Out <tam yol>\assets\readme\progress.svg` üretir: her durak ROADMAP'teki oturum tahmininin
ortası kadar ağırlık, dolu kısım işaretli madde oranı. Sonuç: **kullanılabilir çekirdek (S..D) %13, v1 bütünü (S..O) %6.**
Bir önceki konuşmada sahibine söylenen "%23" yalnız madde listesi olan ilk durakların madde sayısıydı; yanıltıcı, kullanılmaz.
Durak bitince betikteki `d` değerlerini güncelle, yeniden üret, README'deki "Done / Next" satırını eşitle.

## Nerede kaldık (2026-12-05 sonu)

- **Bugün biten:** üç dil dalı (B3.1 `while … max N`/`break`/`continue`, B3.7 `% & | ^ << >>`, B3.8 `count/any/all/sum/min/max`,
  B2.7 demet) birleşti; A1.3 `uw log` (`crates/uw_cli/src/log.rs`, `uw build` `sourcemap.json` yazar) + A1.4 `examples/log_probe/`.
  Daha önce aynı gün A1.1 `--debug`, A1.2 zengin hata biçimi. Hepsi `origin/main`'de.
- **Test:** `cargo test --workspace` 758 geçti, 0 hata (uw-log oturumu, 2026-12-05). CodeRabbit'in ertelenen bulguları CHECKUP'ta.
- **Oyunda denenmedi:** `uw log` (gerçek kayıt yok), `--debug` → CHECKUP #1, #2.

## Yol haritası gerçeği (sahibine söylenen, tutarlı kal)

- ROADMAP'te 77 açık / 23 bitmiş madde (2026-12-05 akşam; sabah 83/18); durak tahminleri toplamı ~58 oturum, tahminsiz duraklarla **60–90 oturum**; haftalık limit ≈ 3–4 oturum → **4–6 ay** (kısa konuşma yöntemiyle 1,5–2× hızlanma beklenir; tahmin %30–50 sapabilir).
- Kullanılabilir çekirdek hedefi: **A, B0, B, C, D, E ≈ 35–40 oturum ≈ 2–3 ay**. En ağır bölge **D–E–G** (G3 tek başına 2–3 oturum); sonra F/H/I orta-ağır, J–R hafif ama **P kör sınavı** sürpriz çıkarabilir.
- Sahibi "somut, görünür ilerleme" istiyor: her turda ona oyunda deneyeceği kısa liste (`CHECKUP.md`) bırak; yalnız "temel" işlerle uzun gitme.

## Amiral gemisi: ekonomi/tüccarlık modu (sahibi 2026-12-05 seçti; kapsam henüz konuşulmadı)

**Masa başı tarzı oyun / aşırı detaylı ticaret modu:** gerçek bir tüccar gibi oynanan, kapsamlı ve karmaşık ama kullanıcıya doğal gelen bir ticaret sistemi; menülerde oyun içi görselleri (mesh/doku) kullanma; gerçekten oynanabilir bir mod. Free Company'den (savaşçı/bölük) farklı eksen: ekonomi, ticaret rotaları, fiyat simülasyonu, envanter/kervan, belki masa başı hissi (menü/ekran ağırlıklı). **Sahibiyle ilerde konuşulacak** (kapsam, ana döngü, hangi Native sistemlerine dayanacağı, hangi dil yeteneklerini sınayacağı: uzun akışlar `wait` D, kayıt/liste B, ekranlar). Şimdilik yalnız not; bu fikir için kod yazılmaz, önce Free Company 3. tur ve S3.

## Çalışma düzeni ve notlar

- **CodeRabbit CLI** (kalıcı ekip üyesi): kod dosyası değişen her turun sonunda `coderabbit review --agent --committed --base-commit <başlangıç> --gate major` (kota: `coderabbit usage`, saatte 10); `.md`/belge turlarında çalıştırma. Karar matrisi `AGENTS.md`; `.coderabbit.yaml` esnek/ucu açık. Antigravity **kendi kotasını okuyamaz**, CodeRabbit kotası okunur.
- **Okuma sırası (gerekirse):** `docs/meclis/v2/SABAH.md` → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` → `SINAVLAR.md`. Belge haritası `docs/HARITA.md`; haritasız belge `cargo test`'i kırar.
- **Dokunma:** `examples/alex/*.uw` (sahibinin dosyaları), `docs/VISION.md`, `.evrim/config.json`, `scripts/`, `Module_system 1.171/`, L&D atlas klasörü (P kör sınavı).
- **Depo ve push:** `origin` = `github.com/RobloxPro1453/uw-lang`, yerel `master` → uzak `main`; testler yeşilken `git push origin master:main`. Yeni oturum önce `git status` (CHECKUP'ta sahibinin elle yazdığı sonuç satırları olabilir; ezme).
