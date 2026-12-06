# Evre 5 · Grup 5 — Duraklar J, K, L, M, N, O

> Yazan: durak masası G5. Bağlayıcı zemin: `CATISMA.md` §1 (U1–U15), `E4/M1-wait.md` (D: `flows.lock`), `E4/M3-ezme.md` (E: `native.lock`),
> eski `docs/ROADMAP.md` J–O (temel alındı; eski adım karşılığı adım sonunda `(eski Jx)`). Kanıt: `E1/12-arac-saha.md`,
> `E1/08-ui-menu-diyalog.md`, `E2/5-sahibi.md` §2.9, `E2/6-risk.md` §2b, `E2/7-kirmizi.md` §2A #1/#17 + "yalnız std" listesi + §2C,
> `E2/8-sinav.md` §3, `E3/6-sorgu.md` (`migrate`). Sıra (başkan): … I → **J → K → L → M → N → O**.
> `docs/meclis/v2/DIL_V1.md` henüz yok (yalnız `TASARIM.md`); "DIL_V1 atfı" yerine CATISMA U#/M# numarası yazıldı, O1 DIL_V1'i CORE-v1'e çevirir.
> Kod adları gerçek dosyalardır (`crates/uw_core/src/lower/mod.rs`, `crates/uw_cli/src/*.rs`, `crates/uw_core/std/ui.uw`); B0 sonrası yeni modüller "(B0)".

---

## J — Varlıklar ve harita: dosyayı koy, UW halletsin

**Amaç.** Modcu model, doku, ses, müzik, harita dosyasını `assets/` altına koyar; kodda adıyla kullanır. `module.ini`, `.brf`
kaydı, tablo girdisi (`meshes`, `sounds`, `music`, `skins`…) ve dosyanın çıktı klasörüne kopyası derleyicinin işidir.
**Neden şimdi.** I ile kendi dünyası olan modcunun ilk duvarı varlıktır (`E2/4-sifirdan.md:173`: boş tabanda mesh adları atlas'ta yok → J).
Native üstü modda da gerekir (kendi kılıcın). J, K'dan önce: std bileşenlerinin ses/doku istemesi (K) varlık yoluna dayanır.
**Giriş koşulu.** I bitti (`base: empty` oyunda, I1 sınavı), C bitti (U6 `new <tablo>.<ad>`: `mesh = …` alanı yazılabilsin).
Deney **J-D1** (aşağı) A/I turunda yapılmış olmalı.

**Tasarım kararları.**
- J-K1 Varlık kelimesi yok (U12): `assets/` klasör taraması; dosya adı = kimlik (`assets/meshes/kendi_kilicim.brf` → `mesh.kendi_kilicim`),
  başka tablo alanı gibi kitten şemadan (`kit-meta/records/*.toml`, `meshes`/`sounds`/`music`/`skins`) türeyen yol (`mesh.*` kimlik
  türü derleme zamanlıdır; eksik dosya = derleme hatası, "did you mean" ile).
- J-K2 Derleyici yalnız KOPYALAR ve KAYDEDER; `.brf` içeriğini çözmez ve 3B araç yazmaz. `.brf` içindeki mesh adları dosyadan okunur
  (başlık ayrıştırıcısı yalnız adları sayar) → kitin `module_meshes`'inin dosyadan üretilen eşi.
- J-K3 Harita (J4–J5): iki katman. (a) **Hazır sahne dosyası**: `assets/scenes/x.sco` + `new scene.x { terrain_code = … }` (kopya, v1 çekirdek);
  (b) **koddan sahne nesnesi** `scene.spawn_prop` zaten kit işlemi (`prop_instance_*`, görev içi) = modcu kodu. Editörsüz sahne
  yazımı **v1 dışı** (bkz. Bilerek yapılmayan); yükseklik haritası → arazi kodu üretimi Deney J-D2 sonucuna bağlı.
- J-K4 Kayıt: varlık adı → kimlik numarası `slots.lock` ailesine değil `assets.lock`'a (TOML, yalnız büyür, U13); kayda giren yalnız
  kimlik, dosya içeriği değil.
- J-K5 Çok dilli mod (eski "bekleyen havuz"): metinler `languages/<kod>/` dosyalarına, `quick_strings.lock` anahtarlarıyla; J6 sonrası kanıtlanır.

**Adımlar** (kaba: 3–4 oturum + 1 deney oturumu).
- J0 **Deney J-D1** (oyunda): elle `.brf` + `.dds` + `module.ini` `[resources]` ile Warband'ın Native'e eklenen bir mesh/doku/ses'i yükleme sırası ve
  adlandırma kuralı (kit klasörüne yazılmaz; staging'de). Sonuç `docs/KNOWLEDGE.md` [DENEY]. Test: kayıt `uw tries` kuyruğunda.
- J1 `crates/uw_cli/src/assets.rs` (yeni): `assets/` taraması, ad doğrulama (küçük harf `a-z0-9_`, çakışma = hata), `assets.lock`. Test:
  `crates/uw_cli/tests/assets_scan.rs` (çift ad, eksik dosya, yeniden sıralama numarayı oynatmaz = `slots_lock.rs` kalıbı).
- J2 `.brf` ad okuyucusu `crates/uw_emit` yanına (`brf_names.rs`): dosyadaki mesh adlarını listeler; `mesh.<ad>` kimlikleri üretir. Test: altın dosya
  (küçük örnek `.brf` fixture, telif yok, kendi ürettiğimiz).
- J3 Kayıt şemalarında varlık yolu alanları: `kit-meta/records/*.toml`'da `kind = "asset"` işaretli alanlar (mesh adı, ses dosyası, doku adı) `mesh.x`
  gibi UW ifadesini kabul eder, sayı/metin yazılırsa hata. Test: `crates/uw_core/tests/assets.rs` (`item … { mesh = mesh.kendi_kilicim }` derlenir, kitten
  gelen `mesh_xxx` adı da çalışır).
- J4 `sounds`/`music` tabloları dosyadan: `assets/sounds/*.wav|ogg`, `assets/music/*.ogg` → `new sound.x`/`new music.x` otomatik değil, **yalnız
  başvurulan** dosya kaydedilir (kullanılmayan atılır, K5 ile aynı kural). Test: kit derlemesi (`module_sounds.py`/`module_music.py` çıktısında satır).
- J5 Harita dosyası kopyası + `new scene.x` / `new party_template`'ten sahneye bağlama (`scenes` tablosu, I'nın `base: empty` yolu). Test: kit derlemesi + `uw_sim`
  değil (sahne oyunda), sınav J-3.
- J6 Çıktı klasörü: `uw build` varlıkları `Modules/<mod>/Resource|SceneObj|Sounds|Music`'e kopyalar; hash yoksa kopyalamaz (hız). Test:
  `crates/uw_cli/tests/build_assets.rs` (ikinci derleme dosya yazmaz).
- J7 Yükseklik haritası → arazi kodu (**yalnız J-D2 olumluysa**): `uw terrain png2code` küçük araç; olumsuzsa `[-]` ve "harita editörle, dosya yerleşir".

**Oyun sınavı** (E2/8 J-1 + eski J6; hepsi oyunda).
- J-1 Kendi modelli kılıç: `uw build` → Warband → Native yeni oyun → konsol/`reg` değil, **mağaza menüsü** (köyde "kılıcı al" seçeneği, A-3 değirmen kalıbı) →
  eşya envanterde kendi modelinle görünür; kaydet-yükle sonrası aynı.
- J-2 Kendi müziğin menüde: menü açılınca `music.kendi_muzigim` çalar, çıkınca durur; yükle → menü yine çalar.
- J-3 Kendi çizdiğin küçük harita: dosya klasöre konur, menü seçeneğiyle girilir; çıkış menüsü çalışır.

**Kayıt uyumu.** `assets.lock` (yeni, yalnız büyür; silinen dosya = uyarı "kilitte duruyor"). Varlık yeniden adlandırma = **KAYIT KIRAR**
uyarısı (E2/6 §2b yeniden adlandırma satırı); `uw rename` varlık adını da döner. S1 adımı: derle → kaydet → yeni mesh ekle → derle → yükle.

**Riskler.**
- Eşya kimliğine bağlı kayıt `.brf` sırasına bağlı olabilir → J-D1 + `assets.lock` testi.
- Kit `module_meshes`'in `.brf` adlarını sabit sırayla ister → J0 deneyi, sonuca göre `mesh` kimliği "listeye sona eklenir".
- Telifli dosya sızar (Native/TaleWorlds varlığı depoya) → `.gitignore` kuralı + `uw build` Native dosya hash'iyle uyarır; sınav varlıkları kendi ürettiğimiz küçük fixture.

**Bitti ölçüsü.** `cargo test -p uw_core -p uw_cli assets` yeşil; J-1/J-2/J-3 oyunda geçti; `assets.lock` testi; sınav x/N tabloya (`E2/8` J satırı).
**Bilerek yapılmayan.** 3B modelleme/doku çizimi (modcu Blender kullanır); editörsüz sahne nesnesi yerleştirme (`.sco` yazıcı) v1 dışı; `.brf` yazma/dönüştürme.

---

## K — std: UW ile yazılmış standart kütüphane (D9)

**Amaç.** Herkesin yeniden yazdığı genel parçalar `std/*.uw` olarak UW'yle yazılır, derleyici onları adıyla tanımaz. Std, dilin kendi sınavıdır:
std'yi yazarken dilde eksik çıkan bir şey L'den önce kapanır.
**Neden şimdi.** B–J dilin bütün yapılarını ve varlık yolunu verdi; std ilk büyük kütüphane. **C ile ayrım:** `ui.bar`/`ui.text`'in Rust'tan
std'ye taşınması ve `STD` sabitinin dizin taramasına dönmesi C'ye çekildi (C: çatışma tablosu M5, E2/7 #1, #17); **K yalnız kalan bileşenleri ve `std/` dizin kuralını** yazar.
**Giriş koşulu.** C bitti (`std/ui.uw` içinde `fn bar(...)`, `STD` sabiti kalktı, `import std.ui` çalışıyor); H bitti (kancalar tam); J bitti
(ses/doku adı std'de kullanılabilir).

**Tasarım kararları.**
- K-K1 `std/` kuralı (E2/7 #17): `crates/uw_core/std/*.uw` **dizin taraması** (`include_dir`/`build.rs` ile gömülür; `lower/mod.rs:224` listesi yok). Std dosyası
  `import std.<ad>` ile gelir, otomatik içe alma yok; açık `prelude` dosyası (`std/prelude.uw`) isteğe bağlıdır ve **yalnız** `import`/`pub use` satırı taşır.
- K-K2 Derleyici std'yi tanımaz: Rust'ta `std` adı, `ui`, `cooldown`, `bar` kelimesi geçmez; sözleşme testi (O ölçüsü) "Rust'ta Native/mekanik adı = 0" + `tests/kit_vocab.rs`.
- K-K3 Modcu dosyası std'yi gölgeler: `features/ui.uw` aynı ad = projenin kendisi kazanır (bugünkü davranış korunur; uyarı "std.ui gölgelendi").
- K-K4 Yalnız-std listesi (E2/7): `cooldown, timer, bar, progress, label, button, list_view, table, slider, checkbox, anchor adları, sprint,
  stamina, stealth, teleport, heal, respawn, spawn_wave, cutscene, camera_pan, fade, quest_chain, reputation, lord, kingdom, camp, sort, shuffle,
  format_number, pad, split`. Ölçüt: tasarım kararı (varsayılan, eşik, düzen) taşıyorsa ya da kitte tek işlemi yoksa std/modcu. **K'nın kapsamı** bunların
  kütüphane/ekran/genel olanları (`list, text, time, ui`); `sprint, stealth, teleport, heal, respawn, spawn_wave, quest_chain, reputation, lord, kingdom, camp, cutscene`
  **modcu/örnek kodudur** (`examples/*/features`), std'ye girmez (Anayasa 2). Std'ye yalnız birden çok modun kullandığı **genel yapı** girer.
- K-K5 Kullanılmayan atılır; kitin kuramadığı yalnız çağrılırsa hata (bugünkü kural); std sürümü `std/VERSION` + CORE-v1 sürümüne bağlı (O1).

**Adımlar** (kaba: 4–5 oturum).
- K1 `std/list.uw`: `sort`, `shuffle`, `find`, `filter`, `sum` (B'nin `list` + `inline for`/`fn` ile; uwstore sütunu üstünde). Test: `uw_sim` senaryoları
  `std_list_sort.toml`, `std_list_shuffle_seeded.toml` (kit `store_random` taban ucu; belirlenimli test için tohum `uw_sim`'de).
- K2 `std/text.uw`: `format_number`, `pad_left/pad_right`, `split`, `join`, `lower`/`upper` (kitte yoksa yazılmaz, öneri hata). Test: altın test `crates/uw_core/tests/std_text.rs`;
  metin havuzu taşması (B metin modeli) sınır testi.
- K3 `std/time.uw`: `Timer` sınıfı (`class Timer`, `start/elapsed/done`), `cooldown` **fonksiyon/sınıf olarak** (`fn cooldown(ms) -> Timer`); `wait` ile yazılabilen her şey `wait` ile (D). Test:
  `uw_sim` `std_cooldown.toml` (3 saniye bekle → bayrak).
- K4 `std/ui.uw` kalan bileşenler (bar/text C'de bitti): `label`, `button`, `list_view`, `table`, `slider`, `checkbox`, `progress`, 9 çapa sabiti. Her biri iki UW satırlı ilkelden (`presentation`/overlay,
  `E1/08`) kurulur; "ham metin/Rust" dalı eklenmez. Gerekli genel Rust ilkeleri C'de bitmiş olmalı (HUD'a asılı overlay + canlı bağlı değer); eksikse **K0** adımı: eksik ilkel adı ve
  testi C'ye geri bildirilir, Rust'ta yeni "button" kelimesi eklenmez. Test: kit derlemesi `std_ui_components.uw` + `uw_sim` ekran bağlama.
- K5 `std/settings.uw`: kalıcı mod ayarı (`var global.mod_options`, `slider/checkbox` + menü, kayıtta kalır). Test: `uw_sim` kaydet-yükle (S1 küçük sürümü: ayar ekle, derle, yükle).
- K6 Dizin taraması sözleşme testi: `crates/uw_core/tests/std_dir.rs` (yeni dosya `std/x.uw` bırak → `import std.x` çalışır, Rust'a dokunulmaz); Rust'ta `ui`/`std` dize sabiti yok (grep testi).
- K7 Eski 3 sınavı std'ye taşı: `examples/alex/features/*` içinde en uzun 3'ü (sıralama/sayı biçimi/cooldown kullanan) std ile **kısalır**; satır sayısı önce/sonra `uw coverage` yanında basılır.
- K8 Belge: `docs/UW_KILAVUZU.md` std bölümü; `docs/dil/CORE-v1` std sürümü.

**Oyun sınavı.** K-1 (E2/8): **Ayar ekranı** — köyde menü "Mod ayarları" → iki kaydırıcı + bir onay kutusu; değiştir, çık; kaydet-yükle sonrası değerler aynı. **Sıralı envanter tablosu**:
menü → "Envanter (fiyata göre)" → std `table` + `sort` ile liste, ilk satır en pahalı; satıra tıkla (ya da numpad) seçilir. Tuşlar `F5`/`F9` oyun kısayolunu **ezmez** (test: çakışma tablosu `docs/CHECKUP.md`).
**Kayıt uyumu.** Yeni `var`lar `slots.lock`'a girer (yalnız büyür). std'de alan ekleme eski kaydı bozmaz; alan **silme** uyarı. `settings.uw` kayıt sözleşmesi: `$uw_save_schema` (M2) yazılınca ayar sürümlü.
**Riskler.** (1) `uwstore` sütunu üstünde `sort` yavaş → Deney K-D1: 100 elemanda tick maliyeti (`uw_sim` sayar, oyunda ölçülür), >2 ms ise `sort` "her karede çağrılmaz" uyarısı. (2) Std'nin
bileşenleri Anayasa'yı delerse (varsayılan renk Rust'a kaçar) → `kit_vocab.rs` + "Rust'ta Native adı = 0" testi. (3) std sürümü kırıcı değişir → O1 dondurur, K5 sürüm alanı.
**Bitti ölçüsü.** `cargo test -p uw_core std_` yeşil; K-1 oyunda; eski sınavlardan 3'ü std'ye geçti ve satır sayısı kısaldı (sayılar `wc -l` çıktısıyla PROGRESS'e).
**Bilerek yapılmayan.** Mekanik std'si (sprint/stealth/quest_chain kütüphanesi: örnek kod, std değil); std paket yöneticisi (N4); Rust'ta bileşen.

---

## L — Araçlar: LSP, VS Code, `uw report`, LLM tanıtım dosyası

**Amaç.** Yazarken tamamlama/hata/ipucu; oyunda hatayı bulmak; bir LLM'in UW'yi tek dosyadan öğrenmesi.
**Neden şimdi.** Dil K ile sabitlendi; araç dilin üstüne bir kez kurulur. **Önemli:** `uw build --debug`, `uw log`, hata biçimi (dosya:satır:sütun + öneri + "ne yapmalı") **A'nın ilk adımında** yapıldı (E2/5 §2.9, E1/12 A2/A4);
L onları **kullanır**, yeniden yapmaz. L'nin kendi işi: LSP, VS Code, `uw report`, `uw why`, `uw tried/tries`, LLM dosyası, akış şeması.
**Giriş koşulu.** K bitti; A'dan `uw log` ve `--debug`; E'den `native.lock`/olay–tablo eşlemesi (hover açıklaması için).

**Tasarım kararları.**
- L-K1 LSP sunucusu `crates/uw_lsp` (yeni, `tower-lsp`): `uw_core` ayrıştırıcı + `uw check` hata çekirdeği; ayrı hata yolu yok. Kod tamamlama kitten (`uw words --core` ile aynı kaynak, `kit-meta/easy`), okunur adlar `names.uw` (E2/7 #14).
- L-K2 `uw why <şey>` statik: "bu seçenek şu koşulla görünür, şu global'i Native şu girişinde atar" (E2/5 §2.9); koşul bir **dilin yan etkisiz ifadesi** (U1) olduğundan parçalar `--debug`'daki gibi listelenir.
- L-K3 `uw tried <ad> pass|fail "<not>"` → `docs/CHECKUP.md` kuyruğuna biçimli satır; `uw tries` bekleyen sınavları "tuş, nerede, ne görülmeli" ile basar (E2/5 §2.9; ROADMAP A5'in araç hâli). Kuyruk dosyası sahibinin elle yazdığı bölümü bozmaz (yalnız satır ekler; veri kaybı kuralı 1: test).
- L-K4 `uw report`: hata + ilgili kaynak + son `rgl_log` satırları + `slots.lock` özeti **tek metin**; LLM'e yapıştırılır. Kişisel yol temizlenir (public repo kuralı).
- L-K5 LLM tanıtım dosyası `docs/LLM.md` (ya da `uw llm` çıktısı): kapalı kelime listesi (U12) + 10 örnek + sık hata; **üretilir** (elle yazılmaz; liste `kit_vocab` testiyle aynı kaynaktan), sürümlenir.

**Adımlar** (kaba: 5–6 oturum).
- L1 `crates/uw_lsp`: `initialize`, `publishDiagnostics` (`uw check --json` yolu), kaydedince. Test: `crates/uw_lsp/tests/diag.rs` (hatalı dosya → beklenen aralık).
- L2 Tamamlama + hover: `town_6` → "Praven", diyalog satırı adı, `player.` yönleri, `kit-meta/aciklama` metni. Test: `tests/complete.rs` altın JSON.
- L3 Tanıma git + "kit işleminin UW adı ne?" (`uw explain jump_to_scene` zaten var: `crates/uw_cli/src/explain.rs`; çekirdeğe bağla). Test: `uw_cli` altın.
- L4 `editors/vscode`: renklendirme (mevcut) + LSP istemcisi; **belge/kod uyuşmazlığı kapanır** (README `0.1.0` diyor, vsix `0.2.0`: E1/12 A3); `pack.py` → CI'ya bağlı olmayan tek komut `uw install-editor`. Test: vsix kurulumu elle (L7 sınavı).
- L5 `uw why` (L-K2) + `uw tried/tries` (L-K3). Test: `crates/uw_cli/tests/why.rs`, `tests/tries.rs` (CHECKUP kopyasında; asıl dosyaya yazma testi `tempdir`).
- L6 `uw report` + `docs/LLM.md` üretici (`uw llm`). Test: `report_no_personal_paths.rs` (çıktıda `C:\Users` yok).
- L7 `uw graph` yeni dile bağlanır (eski L6): modun + Native'in menü/diyalog/betik grafiği; `ulaşılamayan aşama` bulucu (hikâye grafiği) buraya. Test: `uw graph --json` altın (`flow_json.rs`).
- L8 Oyun içi hata ayıklama menüsü (eski L3): **yalnız modcu kodudur** (`std/debug.uw`: `F12` ile global listesi, olay sayacı); derleyiciye kelime girmez. Tuş çakışması kontrolü.
- L9 **LLM ölçümü:** `docs/LLM.md` ile üç model (Claude, ChatGPT, Antigravity/Gemini) aynı üç görevde (A-1 Alex benzeri, A-3 değirmen, D-1 veda) derlenen kod üretir mi; sonuç `uw tried`.

**Oyun sınavı.** L-1 (E2/8): sahibi editörle, belgeye bakmadan yeni bir sınav yazar (kendi seçtiği); `uw build` → oyunda çalışır. L-2: `--debug` ile "seçenek neden görünmüyor" tek satırda
(A-3 değirmen, mesaj oyunda görünür); `uw log` aynı hatayı dosya:satırla verir. **Kayıt uyumu:** L yeni `.lock` yaratmaz; `uw tried` CHECKUP dışında dosya yazmaz. S1 adımı yok (araç).
**Riskler.** (1) LSP `uw_core` iç kararlılığına bağlı → hata çekirdeği tek yol; (2) `tower-lsp` bağımlılığı (derleme süresi) → ayrı crate, `cargo build -p uw_cli` etkilenmez; (3) LLM ölçümü modele bağlı, tekrarlanamaz → 3 deneme/ort., sonuç tarihli.
**Bitti ölçüsü.** `cargo test -p uw_lsp -p uw_cli` yeşil; L-1 sahibi geçti; L9 oranları kayıtlı (hedef: derlenen çıktı ≥ 2/3 görev × 3 model; sayı kayıttan, tahmin değil).
**Bilerek yapılmayan.** Kendi editör (UW Studio/TurboUW → v1 sonrası); canlı menü önizlemesi; çok dilli hata metni (yalnız `uw explain E… --tr`).

---

## M — Sağlamlık: kayıt uyumu tam, `.lock` ailesi, tick maliyeti, belirlenimcilik, bulanık test

**Amaç.** Büyük mod UW'de yazılınca da derleme hızlı, oyun akıcı, eski kayıt açılır; kırıcı değişiklik **söylenir**.
**Neden şimdi.** Dil donmadan (O1) önce sözleşmeler sınanır; her durakta S1 gerileme adımı (derle-değiştir-yükle) zaten var, M uzun sürüm sıçramasına ve 200 ajana kalır.
**Giriş koşulu.** L bitti; D bitti (`flows.lock`), E bitti (`native.lock`), A0 bitti (`slot_bases`).
**Sözleşme (E2/6 §2b, U13).** (S) tek sürümde kayıt bozulmaz (çakışma = hata); (E) eski kayıt yeni sürümde **söylenir**, engellemez: her derleme "kayıt etkisi" raporu; kırıcı değişiklik `KAYIT KIRAR`, `uw build --save-break-ok` olmadan kurulmaz.

**Tasarım kararları.**
- M-K1 `.lock` ailesi: `slots.lock`, `variables.lock`, `quick_strings.lock` (bugün) + `flows.lock` (D), `native.lock` (E), `assets.lock` (J), `slots.lock` kuşakları, `uwstore.lock` (U9 sütun düzeni; A0/C'de doğar), `triggers.lock` (**yalnız Deney M-D1 "basit tetik sırası kayıtta mı" olumluysa**; olumsuzsa yok). Hepsi TOML, yalnız büyür, `.lock` yoksa ama önceki derleme varsa hata, git'ten geri getirme önerisi.
- M-K2 Kayıt etkisi tablosu = E2/6 §2b'nin 16 satırı; her satır bir **altın test** (`crates/uw_cli/tests/save_effect.rs`, tablo sürücülü).
- M-K3 `$uw_save_schema` global'i (kilitli, `game_start`'ta yazılır, kitten `$bug_fix_version` deyimiyle birlikte): kayıt hangi kilit sürümünden → `migrate from N { }` (**M-D2'ye bağlı**: kayıtta sürüm görünüyorsa kelime listesine girer U12 + meclis; görünmüyorsa `migrate` yok, `KAYIT KIRAR` raporu yeter — E3/6 sorgu).
- M-K4 Belirlenimcilik: aynı girdi → **bayt aynı** çıktı (iki derleme `cmp`); `HashMap` sırası/zaman damgası/mutlak yol çıktıya sızmaz.
- M-K5 Tick maliyeti (eski D2): her zamanlı kod için çağrı-başı işlem sayısı derleme raporunda (`uw build` "tick: ≈N işlem/kare" statik üst sınır), `uw_sim` ölçer, oyunda `uw log --tick` ölçü ile karşılaştırılır; pahalı döngü uyarısı (`while … max N` büyük).
- M-K6 Bulanık test: ayrıştırıcı + `.lock` okuyucu + `uw_sim` için `proptest`/`cargo fuzz` (çalışma süresi sınırlı); çökme/panik = hata.

**Adımlar** (kaba: 5–6 oturum).
- M1 `save_effect.rs`: tablonun 16 satırı (alan ekle/sil/yeniden adlandır, liste büyüt/küçült, tür değişimi, `class` alanı, kayıt sil/sırala, `override`, `wait` gövdesi, kit tohumu, `.lock` silinmesi, troop tabanı). Test = kendisi; eksik satır `uw rename` önerir.
- M2 `$uw_save_schema` yazımı (`lower/` içinde `game_start` zinciri; ham kit gereği `bug_fix_version`) + S1 deneyi oyunda: derle → kaydet → alan+liste+kayıt+`wait` ekle → derle → yükle. Sonuç KNOWLEDGE [DENEY]. (M-D2)
- M3 `merge_variables` testi (E1/10 (c)4 eksikti): kit tohumu değişince `variables.lock` kayması **hata**; test `crates/uw_core/tests/merge_variables.rs`.
- M4 Kayıt etkisi raporu + `--save-break-ok` (`crates/uw_cli/src/build.rs`): her derleme sonu 3 satır; `install` engeli. Test: altın çıktı.
- M5 Belirlenimcilik testi: `cargo test -p uw_cli deterministic_build` (iki derleme `cmp -s`); çıktı klasöründe mutlak yol grep = 0.
- M6 Tick raporu (M-K5): `crates/uw_core/src/lower/` içinde çağrı grafiği maliyeti; `uw build` satırı; `uw_sim` işlem sayacı. Test: `uw_sim` senaryosu (`tick_budget.toml`).
- M7 Bulanık test: `crates/uw_core/fuzz/` hedefleri (`parse`, `lock_toml`); CI kapısı değil, `cargo test --features fuzz-smoke` 10 sn.
- M8 Ölçek: derlemden 3 gerçek sistem (MADEN M3 çevirisi: ör. bir ticaret, bir lord, bir görev sistemi) tek projede; derleme süresi `uw build --time` ile kaydedilir (sayı komuttan).
- M9 `migrate` (**yalnız M-D2 olumlu**): `migrate from N { }` ayrıştırıcı + `$uw_save_schema` karşılaştırması + `uw_sim` göç senaryosu; olumsuzsa `[-]`.

**Oyun sınavı** (E2/8 M-1). M-1a: v(A) sürümünde kaydedilen oyun (A-2 yarış listesi + A-3 değirmen günü) v(şimdi) sürümünde açılır, listeler ve değirmen aynı. M-1b: büyük savaş (200 ajan, bütün sınavlar açık) kare hızı `uw log --tick`
ile kayıtlı; eşik **ölçüye göre** konur (varsayılan 30 FPS altı = hata; sayıyı deney belirler, uydurulmaz). M-1c: `.lock` bilerek silinince derleme hata verir.
**Kayıt uyumu.** M durağın kendisidir: bütün `.lock` dosyaları için "yalnız büyüdü mü" testi `tests/lock_growth.rs` (önceki sürümün `.lock`'u fixture; yeni derleme ile `diff` yalnız satır eklemeli).
**Riskler.** M-D1 (basit tetik sırası kayıtta mı → `triggers.lock` gerek mi), M-D2 (kayıtta sürüm okunur mu → `migrate`), M-D3 (200 ajanda tick eşiği), M-D4 (`uwstore` sütun büyütmesi eski kayıtta güvenli mi, risk R9 ile). Her biri oyunda tek deney, adı sonuçla birlikte KNOWLEDGE'a.
**Bitti ölçüsü.** `cargo test --workspace` yeşil, `save_effect` 16/16, `deterministic_build` geçer; M-1a/b/c oyunda; derleme süresi kayıtlı.
**Bilerek yapılmayan.** Native'in eski sürümlerinin kayıt dosyalarıyla uyum; saniye başına ayrıntılı profil (yalnız statik üst sınır + ölçüm); çok oyunculu.

---

## N — Pilot mod ve öğretim

**Amaç.** Sahibinin kendi hikâyesinin dilimi UW ile yazılır (VISION his ölçüsü); öğretim gösterimli; paket paylaşımı.
**Neden şimdi.** M ile sözleşmeler sağlam; dili donduran O'dan önce gerçek bir kullanıcı (sahibi + dışarıdan biri) onu sınar. Eksik çıkan her şey O'dan önce kapanır.
**Giriş koşulu.** M bitti (kayıt güvenilir); L bitti (editör + LLM dosyası); sahibinin pilot hikâyesinin yazılı özeti (VISION'dan).

**Tasarım kararları.**
- N-K1 Pilot dilim: köy → oduncu genç → avcı baba → kraliyet muhafızları → **babayla veda** (diyalog + kamera + `wait`), **tek `main.uw` + ≤ 5 özellik dosyası**; sahibi kendisi yazar, Claude yalnız yardım eder; kaç satır, kaç hata, kaç `uw why`/`uw log` çağrısı **sayılır** (his ölçüsü sayıya dökülür).
- N-K2 Her yeni kavram için çalışan örnek + ekran görüntüsü (video/gösterim: sahibi görsel öğrenir): `docs/ogretici/*` (HARITA'ya eklenir) — **tek örnek = tek `.uw` + beklenen oyun görüntüsü + tek komut**.
- N-K3 Örnek modlar: `examples/` altı "aç, çalıştır, kodu oku" (Alex + sınav galerisi); her örnek `cargo test` altında derlenir (`tests/examples_build.rs`).
- N-K4 Paket paylaşımı (eski N4): `import` zinciri (U2) + `uw.toml` içinde `[deps] ad = { git = "…", rev = "…" }`; `rev` zorunlu (tekrarlanabilir). Kelime yok (`extern`/`package` kapalı listeye girmez; Deney N-D1: manifest yetmezse küçük meclis).
- N-K5 Öğretim gösterisinin doğruluğu: ekran görüntüleri `uw tried` ile üretilmiş sınavlardan; kimliksiz/kişisel bilgi taraması.

**Adımlar** (kaba: 4–5 oturum + sahibi süresi).
- N1 Pilot hikâye taslağı (sahibi + Claude: diyalog/kamera/bekleme listesi); `examples/pilot/` iskeleti `uw new` ile. Test: `uw check examples/pilot` yeşil.
- N2 Pilot yazımı (sahibi): her hata/eksik **sınıflandırılır** (dilde eksik/araçta eksik/öğretimde eksik) `docs/CHECKUP.md`'ye; dilde eksik ise O'dan önce kapanır (öncelik 1).
- N3 `examples/pilot` oyunda: tam akış, kaydet-yükle (veda ortasında kaydet → "baştan oynar", M1-wait §8).
- N4 `docs/ogretici/` 8 kavram (menü, diyalog, `when`, `wait`, `class`, `override`, std, varlık): her biri çalışan örnek + görüntü; `tests/tutorials_build.rs` derler.
- N5 Paket: `uw.toml` `[deps]` çözümü (`crates/uw_cli/src/deps.rs`, git klonu `--rev`); Test: yerel git fixture, sürüm sabitleme, `rev` yoksa hata. Kütüphane dosyası olay dinlemez (U2) kuralı pakette de geçerli.
- N6 **Dış kullanıcı sınavı:** öğreticiyi bir arkadaşa/LLM'e ver; 1 saatte bir sınav yazılır mı. Ölçü: derlenen sınav sayısı, takıldığı yer (`uw report` paketleri).

**Oyun sınavı** (E2/8 N-1): pilot dilim sırayla: köy ekranı → oduncu genç konuşur → avcı baba (yaya/ok) → kraliyet muhafızları geliş → veda sahnesi (kamera döner, baba konuşur, seçim, yay) → kaydet-yükle (veda ortası: baştan oynar). N-2: dış kişi 1 saatte sınav yazdı mı (evet/hayır + takıldığı yer).
**Kayıt uyumu.** Pilot kendi `slots.lock`'ını taşır; paket bağımlılığı eklenince `.lock`'a **paket sürümü** satırı (çözülen `rev`). S1 adımı: pilot kaydını alıp bir `var` ekleyerek yeniden derle, aç.
**Riskler.** Sahibi yazarken kelimeyi hatırlayamaz → N-K1 sayım, L (LSP) ölçüsü; `rev` sabitleme ve paket çakışması (iki paket aynı `new troop.x`) → `import` hata "ad iki dosyada"; öğretici zamanla eskir → `tests/tutorials_build.rs` onu CI'da yakalar. Deney N-D1: manifest paket için yeterli mi.
**Bitti ölçüsü.** N-1 oyunda; N-2 sonucu kayıtlı; `cargo test -p uw_cli tutorials examples` yeşil; dilde-eksik bulguları kapalı.
**Bilerek yapılmayan.** Paket deposu/merkezî mağaza; çok oyunculu; sahibinin hikâyesinin tamamı (yalnız dilim).

---

## O — v1 kapısı: dilin donması

**Amaç.** Dili dondur (`docs/meclis/v2/DIL_V1.md` → **CORE-v1**), ölçüleri tabloya yaz, yayınla, `finalForm`'u yenile.
**Neden şimdi.** Tüm yapı, std, araç, kayıt, pilot sınandı; dondurma önce değil sonra olur (pilot dilde eksik buldu mu O1 bekler). **Kapıdan önce hiçbir dil kelimesi eklenmez.**
**Giriş koşulu.** N bitti; açık dilde-eksik bulgu yok; son deney turu için sahibi hazır.

**Tasarım kararları.**
- O-K1 Dondurma = gramer (`DIL_V1.md` EBNF) + anlam + **kapalı kelime listesi (U12, ≈33 sözcük)** + sürüm numarası `1.0.0` + değişiklik kuralı (geri uyum: yeni kelime = minör, kaldırma = majör; std ayrı sürüm).
- O-K2 **Kapı ölçüleri** (hepsi komut çıktısı):

| Ölçü | Komut | v1 eşiği |
|---|---|---|
| Rust'ta Native adı | `cargo test -p uw_core native_names` (kaynakta `module_*` adı/Native kimliği tarar) | **0** |
| UW ataması Native aralığında | `cargo test -p uw_core slot_native_range` (A0) | **0** |
| Kapalı kelime listesi | `cargo test -p uw_core kit_vocab` | lex/parse = liste |
| `uw coverage` — **adlandırılan** (kitte adı olan işlem) | `uw coverage --all --json` | 1060/1060 (yazılamayana neden belgeli) |
| **indirilen** (UW'den kitle derlenen) | `uw coverage` | tüm yazılabilir işlemler derlenir |
| **altın kanıtlı** (altın test ya da `uw_sim`) | `uw coverage --golden` | rakam raporda; hedef ≥ %90 |
| **oyunda kanıtlı** (sınavda geçen) | `uw tries --done` | rakam raporda; bütün sınavların kullandığı işlemler; kalanı "kanıtsız" olarak **dürüst** yazılır |

  Dört rakam ayrı ayrı yazılır (adlandırılan ≥ indirilen ≥ altın ≥ oyunda); karıştırılmaz (E2/7 §2C). Rakamları **ezberden değil**, komuttan.
- O-K3 Sınav rakamı: `E2/8` tablosu ≈50 sınav; bölen = gerçek sayı (komut: `uw tries`), x/N.
- O-K4 Yayın: sürüm ikilisi, README, kurulum (`uw new` her şeyi bağlar), lisans, kişisel bilgi/yol taraması (`.gitignore`, `uw report` paketi dâhil).

**Adımlar** (kaba: 3 oturum + sahibi süresi).
- O1 `DIL_V1.md` → `docs/dil/CORE-v1.md` (gramer + anlam; `CORE-v0.md` arşive `git mv`; HARITA satırı aynı commit). Test: `tests/kit_vocab.rs` listeyi CORE-v1'deki tabloyla karşılaştırır.
- O2 Ölçü komutları: `uw coverage` dört rakamı basar (`crates/uw_cli/src/coverage.rs` genişler), `native_names` + `slot_native_range` testleri; hepsi yeşil. Test: kendisi.
- O3 Son büyük tarama: **bütün sınavlar tek deney turunda** (`uw tries` sırayla, sahibi oynar); bulgu = küçük o an, büyük = v1.0.x.
- O4 Yayın: `uw --version 1.0.0`, README (1 satır → MS görselleri), kurulum betiği, lisans, `cargo test --workspace` + `cargo clippy` uyarı sayısı, kişisel bilgi taraması.
- O5 `finalForm` sözleşmesi sahibinin onayıyla yenilenir (`.evrim/config.json`); VISION bitiş çizgisi işaretlenir; `KARAR: BITTI` yalnız ölçüler tabloya yazıldıktan sonra.

**Oyun sınavı.** O-1 (E2/8): tam tur — gerileme seti (A-1, A-2, A-3, C-1, D-1) + her durağın kendi sınavı tek turda; hepsi geçmeli; geçmeyenin kökü derleyicide aranır.
**Kayıt uyumu.** v1.0.0 `.lock` biçimi **dondurulur** (sürüm satırı `format = 1`); sonraki sürüm yalnız ekler. S1 adımı: v1.0.0 derlemesinin kaydı v1.0.1 ile açılır (M ile aynı fixture).
**Riskler.** Dondurmadan sonra bulunan tasarım hatası → minör sürümde kaldırma yok, `deprecated` uyarısı; ölçü rakamı şişirilir → dört rakam ayrı + komut çıktısı; sınav sayısı bölen kayar → `uw tries` tek kaynak.
**Bitti ölçüsü.** O2 komutları eşiği geçer; O-1 tam tur geçer; CORE-v1 yayınlanır; `cargo test --workspace` yeşil; `finalForm` yenilenir.
**Bilerek yapılmayan.** Multiplayer; WSE2 çekirdekte; kitin `process_*.py` yeniden yazımı; Native girdisi silme/mezar taşı; var olan modu toptan çevirip dağıtma.
