# Devir (`2026-12-08`: Wave 0, 1A, 2)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`.

## Nerede ne var
- Bu klasörde `main` dalı. `origin/main` başlangıçta `70d22ac` (v0.2.0) idi; Wave 0, 1A, 2 ve bu devir notu ayrı commit'ler olarak eklendi.
- **1A:** `21c80e6` `-> number` fonksiyonları ve motor kancası cevapları her yolda değer döndürüyor; inline fonksiyon biçimi de testle kapalı.
- **Wave 2:** `6f10857` `crates/uw_sim` (75+ işlem, bağımlılık yok), `crates/uw_sim/tests/ops.rs`, `crates/uw_core/tests/sim_core.rs` (4 test + 60 sabit tohumlu LCG denemesi).
- **Wave 0:** `assets/readme/make-progress.ps1` satır 24 ve 41 `-cmatch`; Türkçe Windows'ta `I` durağı artık sayılıyor. Ölçü: v1 %22.3, çekirdek %54.4.
- `cargo test --workspace`: **1050 geçti, 0 hata.** Kit/atlas testleri bu çalışma kopyasında **koşmadı**: `Module_system 1.171/` ve gerçek atlas yok; ilgili testler `skipped`.
- CodeRabbit koşmadı (CLI kurulu değil); 1A'yı denetçi elle inceledi: temiz (6 `-> number` fonksiyonu sonda `return` ile bitiyor, alex'te yok, determinism.rs kitsiz koşuyor). `uw_sim` ayrıntılı incelenmedi.

## Gemini devri (sahibi, 2026-12-07)
- Gemini artık bu projede çalışmıyor. Şerit ana sohbette:
  - **G3.5:** E12 krallık aralığı araştırması (`docs/bilgi/krallik-araligi.md`), her an yapılabilir.
  - **G4:** `uw lsp`, tree-sitter, Zed/VS Code; **B0.5 `uw_diag` sonrası**.
  - **G5:** B3.3k, C4.3, C4.1, C4.2, C2.3, B2.4k, B2.3k, C5.1–C5.3; **Wave 3 sonrası** (aynı `uw_core` dosyaları).
- Eski `master`, `.claude/worktrees/claude-tur`, `gemini/buyuk-tur` bilgileri bu klasörde geçersiz; dal adı `main`.
- `ui_probe` düzeni hâlâ sahibinin oyun denemesi bekliyor.

## Sahibinin denemesi bekleniyor (CHECKUP)
- **Deney S0 şu an yapılamıyor:** bu makinede kit, Python 2.7 ve Warband yok. 5 işlemlik dizinin `uw_sim` ile oyunda `display_message` karşılaştırması risk olarak kayıtlı. Wave 3 çıkışında `uw build` yerine çekirdek çıktısı (`Lowered` + emit) iki koşuda bayt-aynı denetlenir ve rapora "kitsiz doğrulandı" yazılır.
- Önceki bekleyenler: `wait_probe` (`wait 1 day`), override menü (Kamp), override metin cevabı, `uw log` tuzak notu, tüccar modu (Lonca defteri).
- Oyunda hiç denenmeyen yeniler: `wait f()`, `event`/`emit`, diyalog ve tetik ezme, iki cevaplı kancalar.

## Bilinenler
- **1B yapılmadı:** CHECKUP'taki 11 ertelenmiş borç açık. **2B yapılmadı:** `uw_sim` için 20+ senaryo ve ≥200 LCG denemesi açık. **Wave 3 başlamadı.**
- PR [RobloxPro1453/uw-lang#1](https://github.com/RobloxPro1453/uw-lang/pull/1) = alınan fork commit'leri. Sahibi: "şimdilik kalsın". Kapatma/birleştirme yalnız sözüyle.
- Alınmayan eski dallar (tarihçe): `wip/c1-lib-imports`, `worktree-agent-a680be25b9148e14e`, `port/opencode-t117-t118`, `backup/pre-public-2026-11-26`, `cv/*`. Dal ve worktree temizliği yalnız sahibinin onayıyla.
- Sürüm 0.2.0 yayında (2026-12-07; indirilip denendi). `v*` etiketi gidince `release.yml` derler, dener, yayınlar ve Discord'da duyurur. Sonraki sürüm: `Cargo.toml` sürümü + `.github/release-notes/v<sürüm>.md` + etiket (üçü uyuşmazsa akış durur).
- Sahibinin Qwen denemesi `modyapcaz`: yeri sahibinden öğrenilecek.

## Sıradaki
- **Wave 3 önerisi:** 3A `B0.4` (`ty.rs` + `check.rs`) → 3B `B0.5` (`uw_diag`) → 3C `B0.6` (`uir.rs` + `regalloc.rs`) → 3D `B2.1k` → 3E `B0.9`. **Sahibinin onayı olmadan başlama.**
- G3.5 araştırma Wave 3 ile paralel olabilir; G4 B0.5 sonrası; G5 Wave 3 sonrası.
- Büyük açık maddeler: B1.1–B1.4, C5.4, C6, E4 `new … before`, E6, E12, E14. Oyun denemesi bekleyenler: A6, A8, B1.5, B2.8, B3.6, C6.1, E5, E11k. E13 (`menu_demo`) E4'ün `before`unu bekler.
- D kalanları (`wait olay`, `max N`, görev bitince iptal: önce "interval-0 basit tetik sahnede çalışıyor mu" deneyi, dinleyici sırası) → amiral gemisi orta-küçük meclisi (sahibiyle; `docs/amiral-gemisi/ON_RAPOR.md`).

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90); haftalık bekçi uyarısı işi durdurmaz (haftalık 2026-12-12'de yenilenir). Push'u ajan yapar (`git push origin main`).
- Worktree'lerin `target`'ı dal birleşince silinir; salt okur ajana worktree açılmaz.
- Dokunma: `examples/alex/*.uw`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`.
