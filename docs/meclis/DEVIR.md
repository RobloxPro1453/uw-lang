# Devir (`2026-12-04`: yeni oturum buradan başlar)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0).
> **Dil tasarımı donmuştur:** `docs/meclis/v2/DIL_V1.md` (kararname 2026-11-29). Yeni yapı/kelime yalnız meclisle önce oraya.

## Yeni oturum: ilk üç iş (sırayla)

1. **Kısa tut.** Önceki oturum tek devasa konuşmada haftalık limiti neredeyse bitirdi (sahibi sordu: neden?). Bu oturum: yeni/kısa konuşma, büyük dosyayı komple okuma (ilgili bölüm), test/derleme çıktısını filtrele (`Select-String` ile yalnız `test result`/hata), ağır okuma ve denetimi alt ajana ver, gözetimsiz çalışmada net durma noktası koy. Sahibine her adımda sade Türkçe, somut anlat ("yazılım bilmediğini farz et").
2. **Sahibinin 3. tur Free Company sonuçlarını oku:** `docs/CHECKUP.md` başı. **Bilinen: #3 DÜZELMEDİ** — sahibi yazdı: "K opens this book…" alt yazısı "Show or hide the banner (HUD)" düğmesiyle çakışıyor (`examples/company/features/hub.uw`: `place()` satır aralığı `0.515 - row * 0.062`, `hint` `y = 0.055`, `b_banner` satır 6; çakışma görünüyor, muhtemelen yazı boyutu/oran). Sahibinin diğer sonuçları gelince topluca işle.
3. **S3 sadeleştirme meclisi:** `docs/meclis/v2/S3_GUNDEM.md` G1–G9. Sahibine her konuyu tek tek, kod örneğiyle ve sade Türkçe sor; kararlar `DIL_V1.md`'ye (yalnız meclis kaydıyla), sonra S4. Ardından ROADMAP **A** (oyunda görülen hatalar) ve **D–E–G** (ağır kısım).

## Nerede kaldık (2026-12-02 / 12-04)

- **Yayında:** `v0.1.0` (GitHub release, sıfır-Rust Windows paketi: `uw setup` + gömülü Python 2.7 + derlenmiş örnek modlar) ve **PolyForm Noncommercial 1.0.0** lisansı (satış yasak, mod/açık kaynak serbest).
- **A0 tamam (A0.1–A0.11):** Native slot/yazmaç/olay/hardwired çakışmaları kapandı (`kit-meta/slot_bases.toml`, `registers.toml`, `event_tables.toml`, `--relock-native`, R15, `cooldown` silindi). CodeRabbit A0'da 2 major + 1 minor buldu (yazı yazmacı taşması, boş kit taraması), düzeltildi, `--fresh` doğrulaması temiz.
- **Free Company #1–#7 düzeltildi** (parşömen katmanı, "Return", V = savaş narası, açık eğitim sahası, han ocağı, harita menüsü bayrağı). Gerçek kitle derlendi (32 `.txt`); **oyunda denenmedi** (3. tur sahibinde). #3 hâlâ açık (yukarıda), #8 (portre boyutu) açık.
- **Stop S1 + S2 tamam** (`docs/meclis/v2/STRES_LND.md`: 113 L&D mekaniği → 95 tam / 6 kısmen / 2 motor sınırı / 3 doğrulanmadı / 7 kapsam dışı; dilde eksik yok; M1–M10 üçlü ölçüm; yeni gündem G7 `std.ui` HUD, G8 `otherwise`, G9 kayıt bayrağı `const fn`). **Kör sınav P için** `ligh and darkness bastan sona tum hikaye/` klasörü **hiç okunmadı; okunmayacak.**
- **Test:** `cargo test --workspace` 689 geçti, 0 hata (2026-12-02); `docs_map` yeşil. Son push `885f35d`.

## Yol haritası gerçeği (sahibine söylenen, tutarlı kal)

- ROADMAP'te 85 açık / 16 bitmiş madde; durak tahminleri toplamı ~58 oturum, tahminsiz duraklarla **60–90 oturum**; haftalık limit ≈ 3–4 oturum → **4–6 ay** (kısa konuşma yöntemiyle 1,5–2× hızlanma beklenir; tahmin %30–50 sapabilir).
- Kullanılabilir çekirdek hedefi: **A, B0, B, C, D, E ≈ 35–40 oturum ≈ 2–3 ay**. En ağır bölge **D–E–G** (G3 tek başına 2–3 oturum); sonra F/H/I orta-ağır, J–R hafif ama **P kör sınavı** sürpriz çıkarabilir.
- Sahibi "somut, görünür ilerleme" istiyor: her turda ona oyunda deneyeceği kısa liste (`CHECKUP.md`) bırak; yalnız "temel" işlerle uzun gitme.

## Flagship mod adayı #2 (sahibinin fikri, 2026-12-04; henüz konuşulmadı, karar yok)

**Masa başı tarzı oyun / aşırı detaylı ticaret modu:** gerçek bir tüccar gibi oynanan, kapsamlı ve karmaşık ama kullanıcıya doğal gelen bir ticaret sistemi; menülerde oyun içi görselleri (mesh/doku) kullanma; gerçekten oynanabilir bir mod. Free Company'den (savaşçı/bölük) farklı eksen: ekonomi, ticaret rotaları, fiyat simülasyonu, envanter/kervan, belki masa başı hissi (menü/ekran ağırlıklı). **Sahibiyle ilerde konuşulacak** (kapsam, ana döngü, hangi Native sistemlerine dayanacağı, hangi dil yeteneklerini sınayacağı: uzun akışlar `wait` D, kayıt/liste B, ekranlar). Şimdilik yalnız not; bu fikir için kod yazılmaz, önce Free Company 3. tur ve S3.

## Çalışma düzeni ve notlar

- **CodeRabbit CLI** (kalıcı ekip üyesi): kod dosyası değişen her turun sonunda `coderabbit review --agent --committed --base-commit <başlangıç> --gate major` (kota: `coderabbit usage`, saatte 10); `.md`/belge turlarında çalıştırma. Karar matrisi `AGENTS.md`; `.coderabbit.yaml` esnek/ucu açık. Antigravity **kendi kotasını okuyamaz**, CodeRabbit kotası okunur.
- **Okuma sırası (gerekirse):** `docs/meclis/v2/SABAH.md` → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` → `SINAVLAR.md`. Belge haritası `docs/HARITA.md`; haritasız belge `cargo test`'i kırar.
- **Dokunma:** `examples/alex/*.uw` (sahibinin dosyaları), `docs/VISION.md`, `.evrim/config.json`, `scripts/`, `Module_system 1.171/`, L&D atlas klasörü (P kör sınavı).
- **Depo ve push:** `origin` = `github.com/RobloxPro1453/uw-lang`, yerel `master` → uzak `main`; testler yeşilken `git push origin master:main`. Yeni oturum önce `git status` (CHECKUP'ta sahibinin elle yazdığı sonuç satırları olabilir; ezme).
