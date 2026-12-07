# Devir (`2026-12-07`: sıradaki oturum = BÜYÜK BİRLEŞTİRME)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `_yerel/GEMINI_RAPOR.md` → gerekirse `docs/BILGI_DIZINI.md`.

**Sahibinin isteği (2026-12-07):** Gemini bitince alt ajanlarla büyük bir oturum; ayrık kalan her şey tek seferde birleşsin, denetlensin, parça kalmasın. Birleşme bitmeden yeni özellik açma.

## Nerede ne var
- **master = origin/main**, 972 test geçti (2026-12-07). Worktree: `.claude/worktrees/claude-tur`. İçinde: fork'un 8 düzeltmesi, D3k.1 (`wait` blok içinde), blokta gölgelenen adlar (düz fonksiyon), D5.1 `event`/`emit`, oyun saati düzeltmesi.
- **Ana klasör `gemini/buyuk-tur` dalında** (1997052'den ayrıldı; oradaki DEVIR eskidir). Commit'siz `CHANGELOG.md`, `examples/README.md`, `examples/merchant/` Gemini'nin de bu oturumun da işi değil: silme, ezme.

## Birleşecekler (sırayla)
1. **`worktree-agent-ac7ef0a62a3af72ca`** (4 commit, kendi dalında 971 test): `wait` boyunca gölgelenen adlar, `wait f(x)`, `let x = wait f()`, tutamaçta kuşak. Kod okundu, engel yok. Önce bu: master'daki bilinen hatayı kapatır (akışta iç blokta aynı adla `let`, `wait`'ten sonra dıştakini ezer). Çakışmalar:
   - `lower/items.rs`: master'ın `take_params`/`close_script` bölünmesi kalır; `fn_item` içine dalın `flow` bayrağı ve `flow_body(name)` alınır.
   - `tests/flow_run.rs`: iki tarafın işlemleri (`val_mod`, tek `val_max`, `store_time_of_day`). `tests/flows.rs`: `event` bildirimi artık geçerli, yalnız `wait olay(..)` hatası sınanır.
   - `golden/flow_wait_start`: UW_BLESS, farkı oku. `wait_probe/variables.lock`: iki satır da kalır, önce `__l_from`.
   - Sonra kılavuzlara `wait f()` bölümü + CHANGELOG + ROADMAP D3k.2–.4.
2. **`gemini/buyuk-tur`.** 2026-12-07 sabahı G1 ve G2 bitmişti (10 commit, raporuna göre 944 test), G3'e geçiyordu. **Aşağısı o anın hâli: önce `git log master..gemini/buyuk-tur` ve raporun güncelini oku.**
   - G1 `override` (`EditChange::Conditional`), G2.1 `uw create` artık çekirdek mod açıyor, `check`/`build` aynı proje sınıflandırıcısını kullanıyor, G2.2 kit okuyucuları 304/306, G2.3 kılavuzda `class` + listeler (kılavuz örneklerini derleyen test), G2.4 45/45 sunum işlemi + `ui_probe`.
   - Beklenen: G3 (E11k, E8k, E10, E9, E12 araştırma), G4 (`uw lsp`, tree-sitter, Zed/VS Code), G5 (B3.3k, C4.1–C4.3, C2.3, B2.3k, B2.4k, C5.1–C5.3).
   - **Çakışan 6 dosya (hepsi G1'in iki kez çözülmesinden):** `native_guard.rs`, `uw_cli/tests/check.rs`, `lower/items.rs`, `lower/mod.rs`, `tests/overrides.rs`, `py/hooks_meta.py`. Karar: Gemini'nin `EditChange::Conditional` çözümü kalır (G3 onun üstünde); fork'unki (`split_appends`, `locks_native`, `place_override` içindeki `keep_reg0` satırları, `all_paths_return`) çıkar. Dikkat: `wait f()` dalı `all_paths_return`'ü kullanıyor → Gemini'nin `block_always_returns_value`'suna bağla. Fork'tan korunur: `parse.rs`'te `-> text when false` ölü fonksiyon üretmemesi, `project_events_t123` (Python 2.7'siz), testlerinin davranış kısmı.
   - Çakışmasa da birlikte sına: `expr.rs`/`kinds.rs` (ikisi de değişti), `on x(..)`/`event` ile Gemini'nin proje sınıflandırıcısı (`event` ile başlayan dosya çekirdek mod sayılmalı), kılavuzların iki tarafı, editör dilbilgisinde `event`/`emit`/`wait f()`/`let x = wait f()`.
3. **`worktree-agent-a9328e254e772ff72`** (C3.2k: `--debug`'da dolu kurucu ve serbest örnek uyarısı, 1 commit, `class.rs`'te küçük çakışma): ROADMAP C3.2k hâlâ açık; denetle, al.
4. **`examples/merchant/`** ("Kalradya: Mürekkep Yolu", ~270 satır, kaynağı belirsiz): derle, denetle, sağlamsa iki belge satırıyla ekle.
5. Alınmayacaklar: `wip/c1-lib-imports` (işi master'da başka commit'le var; silmeden önce farkı doğrula), `worktree-agent-a680be25b9148e14e` (içeriği alınmış), `port/opencode-t117-t118`, `backup/pre-public-2026-11-26` ve 172 `cv/*` (tarihçe). Eski worktree/dal temizliği yalnız sahibinin onayıyla.

## Oturumun akışı (öneri)
1. Gemini'nin gerçekten durduğunu doğrula (son commit zamanı, ana klasörde commit'siz derleyici dosyası yok). Dönüş noktası: `git tag birlestirme-oncesi master`.
2. Salt okur alt ajanlarla Gemini'nin dalını iş iş denetle (G2, G3, G4, G5 ayrı): rapordaki iddia kodda ve testte var mı, test gevşetilmiş mi, uydurma kit adı ya da mekaniğe özel kelime var mı. Birleştirmeyi ana oturum yapar; çakışan dosyaya iki ajan sokma.
3. Her birleşmeden sonra ilgili testler; hepsi bitince tam kapı + `wait_probe`, `ui_probe` ve `examples/company` gerçek kitle (`UW_KIT`, `--no-install`).
4. CodeRabbit tek seferde, klasöre bölerek: D5 (`event`), `wait f()` dalı ve Gemini'nin işi hiç incelenmedi. Taban `c616432`; ondan öncesi incelendi.
5. Push; README/ROADMAP/CHANGELOG/PROGRESS; verim kaydı (bu oturumunki de yapılmadı); yeni deneme etiketi + paket (eskisi `deneme-2026-12-06`, 8 major düzelmeden çıkmıştı). Ana klasörü master'a almadan önce merchant dosyalarını koru.
6. Haftalık kota 2026-12-12'de yenilenir (2026-12-07'de ~%80 doluydu): az kaldıysa 1 → 2 → push, gerisi sonraki oturuma.

## Sahibinin denemesi bekleniyor (CHECKUP)
- `wait_probe`: sayma, durdurma, kaydet-yükle çalıştı. `wait 1 day` yeni oyunda 6 saat erken bitiyordu: düzeltildi, yeniden deneme bekleniyor.
- override menü (Kamp), override metin cevabı ("N UW denars"), `uw log` tuzak notu. Yeni: `ui_probe` (Gemini, kamp menüsünden "Open UI widget gallery"), `event`/`emit` için probe yok.

## Bilinenler
- PR [RobloxPro1453/uw-lang#1](https://github.com/RobloxPro1453/uw-lang/pull/1) = alınan fork commit'leri. Sahibi: "şimdilik kalsın". Kapatma/birleştirme yalnız sözüyle (öneri: içerik değişmeden `-s ours` ile Merged göstermek).
- Sahibinin Qwen denemesi `modyapcaz`: masaüstünde bulunamadı, yeri sahibinden öğrenilecek; [DİL EKSİĞİ]/[TAKILDI] notları ROADMAP girdisi.

## Birleşmeden sonra
D kalanları (`wait olay`, `max N`, görev bitince iptal: önce "interval-0 basit tetik sahnede çalışıyor mu" deneyi, dinleyici sırası) → amiral gemisi orta-küçük meclisi (sahibiyle; `docs/amiral-gemisi/ON_RAPOR.md`).

## Yöntem (bu oturumdan ölçü)
- 3–4 paralel worktree alt ajanı (ayrık dosya alanları, brief'te "DOKUNMA" listesi, ilk iş `git merge --ff-only master`) + ana oturum yalnız birleştir/test/push: ~1 saatte 7 iş birleşti, ana bağlam %23. Maliyet: 5 saatlik pencerenin ~%80'i. Belge işleri Sonnet'e.
- **Disk:** her worktree kendi `target`'ını biriktirir (2026-12-07: 22 klasör, ~124 GB; silindi). Bir alt ajanın dalı birleşince o worktree'nin `target`'ı hemen silinir; salt okur ajana worktree açılmaz. Ana klasörün `target`'ı (~21 GB) Gemini bitince `cargo clean` ile boşaltılabilir.
- Alt ajanlar tam testi kendileri koşuyor; ana oturum birleşmeden sonra bir kez daha koşar.

## Kurallar (kısa)
- Tek fren 5 saatlik pencere (~%90); haftalık bekçi uyarısı işi durdurmaz. Push'u ajan yapar (`git push origin master:main`).
- Dokunma: `examples/alex/*.uw`, `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`.
