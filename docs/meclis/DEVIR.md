# Devir (`2026-12-06` akşam: yeni oturum buradan başlar)

Eski DEVIR blokları (temizlik planı, E durağı açılışı, oyundan kanıtlar, sahibinin yönü): `docs/arsiv/devir-2026-12-06.md`.
Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md` → gerekirse ROADMAP'in açık maddeleri.

## Durum
- master = origin/main (`git log -1`). Tam test 923 geçti, 0 hata (2026-12-06 akşam, son tam koşu).
- **Bu oturumda biten (paralel worktree alt ajanlarıyla, 2 dalga):**
  - `uw explain` kitin anlam/tuzak notlarını gösteriyor (`crates/uw_cli/src/anlam.rs`); tuzak notu `uw build`/`check`/`log` hata çıktısında ve VS Code hover'ında (L3k).
  - E11: `override menu.x`, `menu.x.<seçenek>`, `dialog.<durum>[n]`, `<tür>.<ad> {…}`; E11k.1 `override script.x when c {…}`.
  - E10.3: `-> text` kanca cevabı (s0 / result_string kitin yorumundan), reg0 kancası `-> number`.
  - E8 + E8k: `native.lock` derlemeye bağlı (`native_guard.rs`); betik + bütün-kayıt override + açılışı değiştirilen menüler kilitlenir; `uw build --relock <tablo>.<id>|all`.
  - **Davranış değişikliği:** override'ın türsüz sayı parametresi artık ×1000 okunuyor (önce 100 → 100.000 karşılaştırılıyordu).
  - Belge temizliği: README yeniden tasarım, ROADMAP/CHECKUP/PROGRESS arşivlendi, `crates/uw_start` → `docs/arsiv/crates/`, DERSLER 51→26, KARARNAMELER ETKİN ÖZET.
  - VS Code eklentisi 0.3.0 (simge, snippet, yeni sözdizimi) sahibinin makinesine kuruldu (`%USERPROFILE%\.vscode\extensions\uw-lang.uw-lang-0.3.0`; eski sürüm `_eski_uw-lang-0.2.0_yedek`). `uw` ikilisi `cargo install --path crates/uw_cli` ile güncellendi.

## Sahibinin denemesi bekleniyor (CHECKUP)
- override menü denemesi (Kamp menüsü), override metin cevabı (envanterde "N UW denars"), `uw log` tuzak notu (gerçek günlükte opcode çözümü).

## Sahibinin deneyi (2026-12-06 gece)
- Sabit nokta: git etiketi `deneme-2026-12-06` (uw.exe = PATH'teki uw). Paket masaüstünde: `UW-deneme-2026-12-06` (+ .zip) ve `modyapcaz`.
- Sahibi Qwen Code'a tüccar modunu yazdırıyor: `modyapcaz/TUCCAR_MODU_TALIMATI.md` (9 aşama, 45 adım, ILERLEME.md/KARARLAR.md, git + CodeRabbit `--context` UW belgeleri) ve `modyapcaz/.coderabbit.yaml`. Qwen'in [DİL EKSİĞİ]/[TAKILDI] notları dilin eksik listesidir → ROADMAP girdisi.
- Bu paket 2. dalga CodeRabbit'in 8 major'ı düzelmeden yayınlandı; düzeltince yeni etiket + paket.
- GitHub release sayfası açılmadı (`gh` kurulu değil).

## Sıradaki
1. **ÖNCE (karar tablosu "Duraklat": 8 major):** 2. dalga CodeRabbit (base `e6cd8c7`; tam metin kota harcamadan `coderabbit review findings`). Major'lar, hepsi `crates/uw_core/src/lower/items.rs` + 1 test:
   - ~1474 `gamestart` split'i UW başlangıç işlemleri eklenmeden kapanmalı (başlatıcılar/`on game.start` yalnız Native dalında kalıyor olabilir — ciddi, önce doğrula).
   - ~1458 override `when` koşulu `cond` yerine `when_cond` (yan etki denetimi); koşuldaki fn çağrısı `reg0`/girdi yazmaçlarını Native gövdesinden önce ezebilir → koru ya da reddet.
   - ~1318 `-> text` cevabı her yolda `return` etmeli. ~1338 `game_get_multiplayer_game_type_enum` reg0+reg1 ister: tekli `-> number` reddedilsin.
   - ~1805 koşullu menü değiştirmesi `native.lock`'a girmeli (sarma/metin hariç). ~1806 `drop_unused_std` `native_edits` içindeki `EditChange::Ops`'u da taramalı.
   - `crates/uw_cli/tests/check.rs:118` iki çekirdek check komutu açık atlas fixture'ı almalı.
   Minor'lar: build.rs/build_project.rs tek `TrapNotes` izleyici; gövdesiz `when true` override reddi; menü metni tüm enter işlemlerinden sonra; menü `when` tanı metni; `cf_` denetimi çözümlenmiş adla; CHECKUP `uw log` denemesi tekrarlanabilir hata; VS Code README/package.json `%USERPROFILE%` örneği; ARCHITECTURE/guide/kılavuz: `native()` sarılmış betikler kilitlenir.
2. **Zed eklentisi + modüler editör çekirdeği** (sahibi 2026-12-06, 5s pencere yenilenince): tree-sitter CLI indirme İZNİ VERİLDİ. Sahibi: "v1'den sonra baştan yapmayalım, modüler olsun". Tasarım: zekâ tek yerde — `uw lsp` (Rust dil sunucusu: tanı, hover/explain+tuzak, tamamlama) + tek tree-sitter dilbilgisi (`editors/tree-sitter-uw/`); VS Code ve Zed (`editors/zed/`) ince istemci. VS Code'un `extension.js`'deki kendi mantığı LSP'ye taşınır.
3. ROADMAP E kalanları: E11k (seçenek/diyalogda koşullu Native-ya-da-yeni, `ad#n`, tetik ezme, `override_tables.rs`), E10.3 kalanı (item_extra_text rengi), E8k kalanı (seçenek/diyalog kilidi, kayıp lock).
4. Amiral gemisi orta-küçük meclisi (sahibiyle; `docs/amiral-gemisi/ON_RAPOR.md`).

## Yöntem (bu oturumdan ölçü)
- 3–4 paralel worktree alt ajanı (ayrık dosya alanları, brief'te "DOKUNMA" listesi, ilk iş `git merge --ff-only master`) + ana oturum yalnız birleştir/test/push: ~1 saatte 7 iş birleşti, ana bağlam %23. Maliyet: 5 saatlik pencerenin ~%80'i. Belge işleri Sonnet'e.
- Alt ajanlar tam testi kendileri koşuyor; ana oturum birleşmeden sonra bir kez daha koşar.

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90); haftalık bekçi uyarısı işi durdurmaz. Push'u ajan yapar (`git push origin master:main`).
- Dokunma: `examples/alex/*.uw`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`.
