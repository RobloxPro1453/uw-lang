# Devir (`2026-12-07`: küçük kalanlar kapandı)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`.

## Nerede ne var
- **master = origin/main**: ayrık iş kalmadı. `cargo test --workspace` 1035 geçti, 0 hata. Dönüş noktası (birleşmeden önce): etiket `birlestirme-oncesi`.
- master'ın çalışma kopyası: `.claude/worktrees/claude-tur`. Ana klasör `gemini/buyuk-tur` dalında ve master ile aynı yerde.
- Son tur: 10 küçük madde kapandı (A2.3, B0.8, B1.3k, B2.2, B2.5k, B3.9, C3.3k, D2k, E3, E7). Çekirdek testli %53,4, v1 %21,9 (`ilerleme.cmd`).
- Önceki turda birleşenler: `wait f()` (D3k.2–.4), Gemini G1–G3 (E8k, E9, E11k, iki cevaplı kancalar, kit okuyucuları, `ui_probe`), C3.2k, `examples/merchant`.

## Gemini yeniden çalışacak (sahibi, 2026-12-07)
- Ana klasörde, `gemini/buyuk-tur` dalında sürer; başlamadan `git merge --ff-only master`. Raporu: `_yerel/GEMINI_RAPOR.md`.
- Kalan işi: **G3.5** E12 araştırma eki (`docs/bilgi/krallik-araligi.md`) → **G4** `uw lsp`, tree-sitter, Zed/VS Code → **G5** B3.3k, C4.3, C4.1, C4.2, C2.3, B2.4k, B2.3k, C5.1–C5.3. Ek: `ui_probe` düzeni (CHECKUP).
- **Aynı işi iki taraf yapmasın:** bu turdaki çakışmaların hepsi G1'in iki kez çözülmesindendi. Gemini çalışırken Claude yukarıdaki maddelere girmez; D kalanları ve amiral gemisi Claude'dadır.
- Gemini'nin tam testi son commit'inde yarım kalmıştı; birleştiren oturum tam testi ve CodeRabbit'i kendisi koşar.

## Sahibinin denemesi bekleniyor (CHECKUP)
- `wait_probe` (`wait 1 day` düzeltmesi), override menü (Kamp), override metin cevabı, `uw log` tuzak notu, tüccar modu (Lonca defteri).
- `ui_probe` denendi: açılıyor, düzeni kötü, açılır liste gri.
- Oyunda hiç denenmeyen yeniler: `wait f()`, `event`/`emit`, diyalog ve tetik ezme, iki cevaplı kancalar.

## Bilinenler
- PR [RobloxPro1453/uw-lang#1](https://github.com/RobloxPro1453/uw-lang/pull/1) = alınan fork commit'leri. Sahibi: "şimdilik kalsın". Kapatma/birleştirme yalnız sözüyle.
- Alınmayan eski dallar (tarihçe): `wip/c1-lib-imports`, `worktree-agent-a680be25b9148e14e`, `port/opencode-t117-t118`, `backup/pre-public-2026-11-26`, `cv/*`. Dal ve worktree temizliği yalnız sahibinin onayıyla.
- Sürüm 0.2.0 yayında (2026-12-07; indirilip denendi). `v*` etiketi gidince `release.yml` derler, dener, yayınlar ve Discord'da duyurur. Sonraki sürüm: `Cargo.toml` sürümü + `.github/release-notes/v<sürüm>.md` + etiket (üçü uyuşmazsa akış durur).
- Sahibinin Qwen denemesi `modyapcaz`: yeri sahibinden öğrenilecek.

## Sıradaki (Claude)
Küçük iş kalmadı sayılır: açık maddeler ya büyük (B0.4–B0.7, B1.1–B1.4, C5.4, C6, E4 `new … before`, E6, E12, E14), ya oyun denemesi bekliyor (A6, A8, B1.5, B2.8, B3.6, C6.1, E5, E11k), ya Gemini'de. E13 (`menu_demo`) E4'ün `before`unu bekler.
D kalanları (`wait olay`, `max N`, görev bitince iptal: önce "interval-0 basit tetik sahnede çalışıyor mu" deneyi, dinleyici sırası) → amiral gemisi orta-küçük meclisi (sahibiyle; `docs/amiral-gemisi/ON_RAPOR.md`).

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90); haftalık bekçi uyarısı işi durdurmaz (haftalık 2026-12-12'de yenilenir). Push'u ajan yapar (`git push origin master:main`).
- Worktree'lerin `target`'ı dal birleşince silinir; salt okur ajana worktree açılmaz.
- Dokunma: `examples/alex/*.uw`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`.
