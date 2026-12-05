# Devir (`2026-12-05`: yeni oturum buradan başlar)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0).
> **Dil tasarımı donmuştur:** `docs/meclis/v2/DIL_V1.md` (kararname 2026-11-29). Yeni yapı/kelime yalnız meclisle önce oraya.

## Sahibinin son sözü (2026-12-05): önce derleyici ve dil

"Mikro hatalara şimdi bakma, derleyici ve dil daha önemli, yol almamız lazım." Mikro (sınav kodu) hataları CHECKUP'ta
"Ertelenen mikro hatalar" başlığında bekliyor; onlara CodeRabbit harcanmaz. **Free Company artık test modu**; amiral gemisi
ekonomi/tüccarlık modu olacak (VISION, kapsamı henüz konuşulmadı). Sahibi "1-2 işi aynı anda yap, CodeRabbit'i etkili kullan,
bitince özet geç" diyor: her turda iki derleyici adımı, her adım ayrı commit + arka planda CodeRabbit.

## Yeni oturum: ilk işler (sırayla)

1. **Kısa tut** (bağlam her çağrıda yeniden okunur): dosyaları dar oku, test çıktısını süz, sahibine sade Türkçe anlat.
2. **A1.3 + A1.4 `uw log`:** önce A1.4'ün bilerek hatalı mini modu (`examples/log_probe/`); sahibi bir kez açar, `rgl_log.txt`
   fixture olur; sonra `uw log` + `target/uw/sourcemap.json`. A1.1'in `[uw dosya:satır]` biçimi buna temel.
3. **S3 sadeleştirme meclisi** (`docs/meclis/v2/S3_GUNDEM.md` G1–G9): sahibine tek tek, kod örneğiyle sor → `DIL_V1.md` → S4.
   Ardından ROADMAP **A2** (yaratmasız başlangıç), **D–E–G** (ağır kısım).

## Nerede kaldık (2026-12-05)

- **A1.1 bitti:** `uw build --debug` (çekirdek proje) her `when`'i parçalayıp oyunda `[uw features/x.uw:20] option y: a >= 5 -> NO (3)`
  basar; olaylar 2 sn kısıtlı (`$uw_dbg_N`, `variables.lock`'a girer), yan etkili `fn` çağıran `when` parçalanmaz (uyarı).
  `--debug` yokken çıktı bayt bayt aynı (test). **Oyunda denenmedi** (CHECKUP'a sahibi için madde eklenebilir: alex'i
  `--debug` ile kurup köyde "Build a mill" satırlarını okumak; A4.1 de bunu bekliyor).
- **A1.2 bitti:** çekirdek hataları `--> dosya:satır:sütun` + kaynak satırı + `^^^` + `help:` önerileri; `uw check --json` gerçek sütun.
- CodeRabbit A1.2: 1 major + 1 minor düzeltildi. **Test:** `cargo test --workspace` 697 geçti, 0 hata (2026-12-05; CodeRabbit A1.1 bulguları da düzeltildi).
- `examples/alex/quick_strings.lock` oturum öncesinden kirli (bir alex derlemesinin çıktısı); sahibine sorulmadan commit edilmedi.

## Yol haritası gerçeği (sahibine söylenen, tutarlı kal)

- ROADMAP'te 83 açık / 18 bitmiş madde (2026-12-05); durak tahminleri toplamı ~58 oturum, tahminsiz duraklarla **60–90 oturum**; haftalık limit ≈ 3–4 oturum → **4–6 ay** (kısa konuşma yöntemiyle 1,5–2× hızlanma beklenir; tahmin %30–50 sapabilir).
- Kullanılabilir çekirdek hedefi: **A, B0, B, C, D, E ≈ 35–40 oturum ≈ 2–3 ay**. En ağır bölge **D–E–G** (G3 tek başına 2–3 oturum); sonra F/H/I orta-ağır, J–R hafif ama **P kör sınavı** sürpriz çıkarabilir.
- Sahibi "somut, görünür ilerleme" istiyor: her turda ona oyunda deneyeceği kısa liste (`CHECKUP.md`) bırak; yalnız "temel" işlerle uzun gitme.

## Amiral gemisi: ekonomi/tüccarlık modu (sahibi 2026-12-05 seçti; kapsam henüz konuşulmadı)

**Masa başı tarzı oyun / aşırı detaylı ticaret modu:** gerçek bir tüccar gibi oynanan, kapsamlı ve karmaşık ama kullanıcıya doğal gelen bir ticaret sistemi; menülerde oyun içi görselleri (mesh/doku) kullanma; gerçekten oynanabilir bir mod. Free Company'den (savaşçı/bölük) farklı eksen: ekonomi, ticaret rotaları, fiyat simülasyonu, envanter/kervan, belki masa başı hissi (menü/ekran ağırlıklı). **Sahibiyle ilerde konuşulacak** (kapsam, ana döngü, hangi Native sistemlerine dayanacağı, hangi dil yeteneklerini sınayacağı: uzun akışlar `wait` D, kayıt/liste B, ekranlar). Şimdilik yalnız not; bu fikir için kod yazılmaz, önce Free Company 3. tur ve S3.

## Çalışma düzeni ve notlar

- **CodeRabbit CLI** (kalıcı ekip üyesi): kod dosyası değişen her turun sonunda `coderabbit review --agent --committed --base-commit <başlangıç> --gate major` (kota: `coderabbit usage`, saatte 10); `.md`/belge turlarında çalıştırma. Karar matrisi `AGENTS.md`; `.coderabbit.yaml` esnek/ucu açık. Antigravity **kendi kotasını okuyamaz**, CodeRabbit kotası okunur.
- **Okuma sırası (gerekirse):** `docs/meclis/v2/SABAH.md` → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` → `SINAVLAR.md`. Belge haritası `docs/HARITA.md`; haritasız belge `cargo test`'i kırar.
- **Dokunma:** `examples/alex/*.uw` (sahibinin dosyaları), `docs/VISION.md`, `.evrim/config.json`, `scripts/`, `Module_system 1.171/`, L&D atlas klasörü (P kör sınavı).
- **Depo ve push:** `origin` = `github.com/RobloxPro1453/uw-lang`, yerel `master` → uzak `main`; testler yeşilken `git push origin master:main`. Yeni oturum önce `git status` (CHECKUP'ta sahibinin elle yazdığı sonuç satırları olabilir; ezme).
