# Devir (`2026-12-07`: yeni oturum buradan başlar)

Eski DEVIR blokları (temizlik planı, E durağı açılışı, oyundan kanıtlar, sahibinin yönü): `docs/arsiv/devir-2026-12-06.md`.
Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md` → gerekirse ROADMAP'in açık maddeleri.

## Durum
- Tam test 972 geçti, 0 hata (2026-12-07).
- **İki ajan yan yana (sahibi, 2026-12-07):** Gemini ana klasörde `gemini/buyuk-tur` dalında G1–G5 yapıyor (G1 override'ın 8 bulgusu, G2 modcunun takıldıkları, G3 E durağı kalanları, G4 `uw lsp` + tree-sitter + Zed/VS Code, G5 yalnız B3.3k, C4.1–C4.3, C2.3, B2.3k, B2.4k, C5.1–C5.3); raporu `_yerel/GEMINI_RAPOR.md`. Claude `master`'da, ayrı worktree'de (`.claude/worktrees/claude-tur`). Ana klasörde dal değiştirme, G1–G4'e girme.
- **Fork (github.com/cany38/uw-lang, dal `fix/coderabbit-2nd-wave`):** iki commit yazarının adıyla alındı (`cherry-pick -x`): 8 major + `project_events_t123` artık Python 2.7 istemiyor.
- **D3k.1 bitti:** `wait` `if`/`for`/`while` içinde, akışta `break`/`continue`/`return` (`lower/flow_plan.rs`, `tests/flow_run.rs` üretilen işlemleri çalıştıran küçük makine). `list[N] of number` kabul ediliyor.

## Sahibinin denemesi bekleniyor (CHECKUP)
- `wait_probe`: sahnede sayma çalıştı (2026-12-07); durdurma ve kaydet-yükle de çalıştı; `wait 1 day` yeni oyunda 6 saat erken bitiyordu: düzeltildi, yeniden deneme bekleniyor.
- override menü denemesi (Kamp menüsü), override metin cevabı (envanterde "N UW denars"), `uw log` tuzak notu (gerçek günlükte opcode çözümü).

## Sahibinin deneyi (2026-12-06 gece)
- Sabit nokta: git etiketi `deneme-2026-12-06` (uw.exe = PATH'teki uw). Paket masaüstünde: `UW-deneme-2026-12-06` (+ .zip) ve `modyapcaz`.
- Sahibi Qwen Code'a tüccar modunu yazdırıyor: `modyapcaz/TUCCAR_MODU_TALIMATI.md` (9 aşama, 45 adım, ILERLEME.md/KARARLAR.md, git + CodeRabbit `--context` UW belgeleri) ve `modyapcaz/.coderabbit.yaml`. Qwen'in [DİL EKSİĞİ]/[TAKILDI] notları dilin eksik listesidir → ROADMAP girdisi.
- Bu paket 2. dalga CodeRabbit'in 8 major'ı düzelmeden yayınlandı; düzeltince yeni etiket + paket.
- GitHub release sayfası açılmadı (`gh` kurulu değil).

## Sıradaki
0. **Birleşmeyi bekleyen (sahibi: kota az, şimdi birleştirme):** dal `worktree-agent-ac7ef0a62a3af72ca` (4 commit: gölgelenen adlar `wait` boyunca, `wait f(x)`, `let x = wait f()`, tutamaçta kuşak). Kodu okundu, engel yok; kendi dalında 971 test geçti. 5 dosyada çakışır, çözüm: `items.rs` master'ın `take_params`/`close_script` bölünmesi kalır, `fn_item` içinde `flow_body(name)` ve dalın `flow` bayrağı alınır; `flow_run.rs` iki tarafın işlemleri (`val_mod` + tek `val_max`, `store_time_of_day`); `flows.rs` `event` bildirimi artık geçerli, yalnız `wait olay` hatası sınanır; altın dosya UW_BLESS; `variables.lock` iki satır da kalır (önce `__l_from`). Kılavuz + CHANGELOG satırı eklenecek.
   - O dala kadar master'da bilinen hata: akışta iç blokta aynı adla `let`, `wait`'ten sonra dıştakini ezer.
   - CodeRabbit D5 (`event`) ve bu dal için koşmadı: Gemini birleşmesinden sonra tek seferde. Verim kaydı da o turda.
1. **Gemini'nin dalını denetle ve birleştir** (Gemini bitince). G1 iki kez çözüldü: master'da fork'un çözümü (`split_appends`, `locks_native`), Gemini'de `EditChange::Conditional`. `lower/items.rs`'te çakışacak: G3 onun üstüne kurulduğu için denetimden geçerse Gemini'ninki kalır; fork'tan Gemini'de eksik olan test ve düzeltmeler korunur.
2. D kalanları (Claude): `wait f()`, `max N`, görev bitince iptal, D5 `event`/`emit` (ROADMAP D).
3. `examples/merchant/` (ana klasörde, commit'siz; kaynağı belirsiz, dün akşam yazılmış): derle, denetle, sağlamsa ekle.
4. Düzeltmelerden sonra yeni deneme etiketi + paket (eskisi `deneme-2026-12-06`).
5. Amiral gemisi orta-küçük meclisi (sahibiyle; `docs/amiral-gemisi/ON_RAPOR.md`).

## Yöntem (bu oturumdan ölçü)
- 3–4 paralel worktree alt ajanı (ayrık dosya alanları, brief'te "DOKUNMA" listesi, ilk iş `git merge --ff-only master`) + ana oturum yalnız birleştir/test/push: ~1 saatte 7 iş birleşti, ana bağlam %23. Maliyet: 5 saatlik pencerenin ~%80'i. Belge işleri Sonnet'e.
- Alt ajanlar tam testi kendileri koşuyor; ana oturum birleşmeden sonra bir kez daha koşar.

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90); haftalık bekçi uyarısı işi durdurmaz. Push'u ajan yapar (`git push origin master:main`).
- Dokunma: `examples/alex/*.uw`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`.
