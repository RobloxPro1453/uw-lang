# Devir (`2026-12-05` akşam: yeni oturum buradan başlar)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0).
> **Dil tasarımı donmuştur:** `docs/meclis/v2/DIL_V1.md` (kararname 2026-11-29). Yeni yapı/kelime yalnız meclisle önce oraya.

## Sahibinin son sözü (2026-12-05): önce derleyici ve dil

"Mikro hatalara şimdi bakma, derleyici ve dil daha önemli, yol almamız lazım." Mikro (sınav kodu) hataları CHECKUP'ta
"Ertelenen mikro hatalar" başlığında bekliyor; onlara CodeRabbit harcanmaz. **Free Company artık test modu**; amiral gemisi
ekonomi/tüccarlık modu olacak (VISION, kapsamı henüz konuşulmadı). Sahibi "1-2 işi aynı anda yap, CodeRabbit'i etkili kullan,
bitince özet geç" diyor: her turda iki derleyici adımı, her adım ayrı commit + arka planda CodeRabbit.

## GÜNCEL (2026-12-05 akşam): A1.3 `uw log` + A1.4 `log_probe` BİTTİ (kod); oyun kaydı bekleniyor

- `uw log [klasör]` → `rgl_log.txt` (Modules'ün yanı) betik hatalarını `.uw` dosya:satırına çevirir; `uw build` `sourcemap.json`'u
  yapı klasörüne yazar (`core_build::sourcemap_path`). Kod: `crates/uw_cli/src/log.rs`, `uw_core` `Lowered::script_origins`.
- **Sahibinden beklenen:** CHECKUP "Hata kaydı denemesi — log_probe" → gerçek satırlar gelince `crates/uw_cli/tests/fixtures/rgl_log_sample.txt`
  ve `rgl_log_expected.txt` gerçek kayıtla yenilenir; `LINE NO` tabanı ve `At script` sırası KNOWLEDGE'ta "doğrulanmadı" olarak duruyor.
- Yeni bulunan makro hata: `call.script(<sayı>)` kiti çökertiyor (CHECKUP, düzeltilmedi). Sıradaki: S3 meclisi ya da B kalanları (madde 5).

## GÜNCEL (2026-12-05 öğlen): aşağıdaki 1–3 BİTTİ

Üç dal birleşti, CodeRabbit bulguları işlendi (ertelenenler CHECKUP "Derleyici: CodeRabbit'in ertelenen bulguları"),
belgeler güncellendi, 751 test geçti. Worktree dalları (`claude/b3-*`, `claude/b2-tuples-*`) master'da; silmek için sahibine sor.
**Sahibi: tek fren 5 saatlik limit**; `cv guard` haftalık KOTA_FRENI/UYARI işi durdurmaz. Sıradaki: madde 5 (A1.3/A1.4 `uw log`).

## Eski plan (tarihçe) — sahibi "yeni oturum için ayarla" dedi (2026-12-05)

1. **Üç dil dalını master'a birleştir** (sahibi birleştirmeyi yeni oturuma bıraktı; dallar yerelde, push edilmedi).
   **2026-12-05 tur 17:** loops-ops birleşti (`cargo test -p uw_core` 197 geçti, 0 hata); `cv guard` KOTA_FRENI yüzünden
   aggregates + tuples birleştirmesi, tam test, CodeRabbit ve push sonraki oturuma kaldı. Push edilmedi.
   - `refs/heads/claude/b3-loops-ops-9ae2e7` — B3.1 `while … max N`, `break`, `continue` + B3.7 `% & | ^ << >>`, `a < b < c` hatası
     (2 commit; kendi CodeRabbit incelemesi yapılmış, bulgular düzeltilmiş).
   - `refs/heads/claude/b3-aggregates-92af42` — B3.8 `count/any/all/sum/min/max` (1 commit, 13 test; CodeRabbit yok).
   - `refs/heads/claude/b2-tuples-a9622b` — B2.7 `return (a, b)`, `let (a, b) = f()`, `t.0`, çok çıktılı kit işlemleri (1 commit; CodeRabbit yok).
   Sıra: `git merge --no-ff` loops-ops → aggregates → tuples; üçü de `crates/uw_core/src/lower/mod.rs` ve `parse.rs`/`ast.rs`'ye
   dokunuyor, çakışma beklenir (yeni `Expr`/`Stmt` kolları, `chain_parts`/`visit_*` gibi `match`'ler — tüm `match Expr`
   kollarını derleyici gösterir). Her birleştirmeden sonra `cargo test -p uw_core`; sonunda `cargo build --workspace` +
   `cargo test --workspace` (tek tek dallar 709–720 civarı; toplam komuttan alınır).
2. **Tek CodeRabbit** birleşik iş üstünde: `coderabbit review --agent --committed --base-commit af88dda --gate major`
   (A1.1/A1.2 zaten incelendi; `af88dda` sonrası = üç dal + birleştirmeler). Karar tablosu AGENTS.md. Sonra push
   (`git push origin master:main`), worktree dalları silinebilir (sahibine sor).
3. Belgeler: ROADMAP B2.7/B3.1/B3.7/B3.8 işaretle, CHANGELOG'a 3 satır, PROGRESS tek kayıt, README "B: In progress" satırı
   güncellenir; `docs/guide.md` dil temeline yeni yapılar (kısa örnek).
4. **Kota dersi:** bu oturum %45'te paralel 3 oturum açtı + her birine CodeRabbit koydu, sahibi kızdı. Kural: paralel oturumlarda
   CodeRabbit yok, en sonda birleşik işe tek inceleme; uzun konuşmayı uzatma (bağlam 300k'ya çıktı = her çağrı pahalı).
   Proje kota freni (`cv guard`) haftalık tavana yaklaşınca yeni işi durdurur.
5. Sonra: A1.3/A1.4 `uw log`, S3 sadeleştirme meclisi (`docs/meclis/v2/S3_GUNDEM.md`), B'nin kalanları (B1 bool/none, B2.4 liste her tür,
   B3.3–B3.6 fonksiyon tam), C (`class`, `when`), D (`wait`) — amiral gemisi ekonomi modu bunlara dayanır.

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
