# Devir (`2026-11-28` akşam, tur 15 + /loop)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. **Sahibinin sözü (2026-11-28):** "testleri
> değil derleyiciyi fixliyoruz" — bir sınav programı eksik gösterirse eksik dile **genel kural** olarak eklenir, sınava
> özel kod yazılmaz. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0, `cekirdek/KARAR.md`).

## Çalışma düzeni

- Kodu yalnız Claude yazar. Ölçü = dil sınavı (UW ile yazılıp oyunda çalışan program). Bağlam ~250k'yı geçince yeni oturum.
- Sahibi bu akşam `/loop` ile 5 saatlik pencerenin %85'ine kadar çalışmaya izin verdi (haftalık tempo kancası uyarı verdi;
  sahibinin açık sözü geçerli sayıldı). Haftalık kullanım akşam itibarıyla ~%26.
- PATH'teki `uw` artık kendini güncelliyor (`crates/uw_cli/src/self_update.rs`: kaynak exe'den yeniyse
  `target/uw-self-update`'e kurar, takas eder, eskiyi geri koyabilir). Sahibine `cargo install` söyleme.

## Bugün dile giren genel yapı taşları (hepsi testli, push edildi)

| Yapı | Örnek | Not |
|---|---|---|
| Türlü değerler | `a.hit_points` (a: agent) | özellik türe göre çözülür |
| Tür üzerinden `for` | `for a in agent where …`, `for t in troop`, `for i in 0..10` | kitin `try_for_*` adından |
| Liste | `var cells: list[16]`, `list[4] of ui`, `cells[i]`, `.length` | `slots.lock`'ta blok, kayıtla saklanır |
| Ekran | `screen s { background_mesh = … on load {…} on event_state_change(o) {…} }`, `s.start()` | presentation; HUD bekler |
| Konum | `b.position = (0.5, 0.3)` | kitin her konum parametresi |
| Görev olayları | `on mission.agent_hit(a: agent) when … {}` | bütün `ti_on_*`; `when` tetik koşulu |
| Standart kütüphane | `ui.panel(x1, y1, x2, y2)` | `crates/uw_core/std/*.uw`, UW ile yazılı |
| Tek nesne | `player.stamina`, `player.gold`, `player.name` | beden/birlik/parti; çakışmada hata |
| Sonuç türü | `a.troop_id.name`, `player.stack_get_troop_id(i)` | `<tür>_id` kelimesinden |
| Canlı ad | üst düzey `let gold = player.gold` | her okunuşta yeniden |
| Türkçe öneri | "did you mean `agent.hit_points`? (Karakterin can puanını okur…)" | `kit-meta/aciklama` |

Ölçü: `uw coverage` **1013/1060 (%95,6)** erişilebilir işlem (sabah 927); testler **617 geçti, 0 hata** (son commit 1f28887).

## Sınav programları (`examples/alex/features/`, hepsi gerçek kitle derlendi)

headcount (oyunda geçti) · sort (J) · calc (K) · sheet (U, sahibinin seçtiği tuş) · phone (P) · killfeed · roster (R) ·
stealth (eğilince görülme mesafesi düşer).
Oyun deneyi adımları `docs/CHECKUP.md` "Elle bakılacak" en üstte. **Önemli deney:** ekran açıkken Esc'nin oyunun
duraklatma menüsünü açmadan yalnız ekranı kapatıp kapatmadığı (`ti_escape_pressed` [HİPOTEZ], `docs/KNOWLEDGE.md`).

## VS Code eklentisi (2026-11-28 gece, 0.2.0, sahibinin VS Code'una kuruldu)

`editors/vscode/`: tamamlama ve hover `uw words --core`'dan (derleyicinin sözlüğü + `kit-meta/aciklama` Türkçe notları), hata
kaydedince `uw check` (artık çekirdek projeyi denetliyor), yeni renklendirme, kalıplar. Test: `node editors/vscode/test/core.test.js`
(`UW_BIN` ile). Paket: `python editors/vscode/pack.py`, kurulum: `code --install-extension editors/vscode/uw-lang-0.2.0.vsix --force`.
Sahibi deneyip görüş verecek; eksikler: hover kit varlık adlarını (`party.town_6`) bilmiyor (atlas gerekir), tür çıkarımı metinden.

## Sıradaki (önem sırasıyla)

-1. **ÖNCE: ekran yazıları karışıyor** (sahibinin telefon denemesi, `docs/CHECKUP.md` > Bilinen hatalar en üst; ekran
   görüntüsü sohbette). Metin taşıma yolu (string register halkası / quick string kimlikleri) kökten incelenip düzeltilecek;
   hesap makinesi/Excel/envanter de aynı yolu kullandığı için hepsini etkiler. Telefon sınavında düzeltme yapılmaz.

0. **HATA (veri kaybı türü, önce bu):** `crates/uw_cli/src/core_build.rs` yalnız `features/` klasörünün kendisini okuyor;
   alt klasördeki `.uw` dosyası **hiçbir uyarı vermeden derlenmiyor** (CORE-v0 `features/**` diyor). En az: alt klasörde
   dosya varsa hata ver. Asıl çözüm aşağıdaki `import` tasarımıyla birlikte.
0b. **`import` ve dosya modeli (sahibinin fikri, `NOTLAR.md` 2026-11-28; nihai değil, tartılacak):** dosyalar kütüphane gibi;
   modcu klasörünü kendi düzenler (`sistemler/stamina.uw`); `import sistemler.stamina` zincirlenir, tekrar eden import
   zararsız. Bugün her dosya kendiliğinden etkin ve `main.uw` hiçbir şeyi kullanmıyor. Ad alanı (`stamina.MAX`) klasör
   yoluna göre olmalı. Kısa meclis: import edilmeyen dosya ne olur (hata mı, etkisiz mi), etkinlik `import` ile mi gelir.
0c. **Sınavlar kütüphane gibi yazılsın:** `stealth.uw` bugün "her görevde, oyuncu ve düşmanlar için" sabit. Doğrusu:
   `fn sees(watcher: agent, target: agent)` gibi işlevler; ne zaman/kim için kullanılacağına modcunun senaryosu karar verir
   (gizlice girilen sahne, yoldaşlarla saklambaç). Bugün dilde yapılabiliyor (değişken + `if` + `on mission.*` koşulu,
   `game.current_scene`); eksik: yoldaşla konuşma için diyalog yazımı çekirdek dilde yok (VN sınavıyla birlikte).

1. **Sahibinin deney sonuçlarını işle** (CHECKUP): Esc, arka plan, X, sıralama, Excel kaydı, telefon, envanter.
   Bir şey çalışmazsa kök nedeni derleyicide bul (sınavı yamama).
2. **Metin değeri (dilim 4) — önce karar:** ölçüm: Native `module_*.py` s0..s67'nin neredeyse hepsini kullanıyor (yalnız
   s27-29, s36-37 boş). Kalıcı metin için seçenekler: nesne adları (`troop_set_name` kayıtla saklanır) üzerinde gizli
   depo, oturumluk register halkası, ya da ikisi. Kısa meclis (KARAR S2) gerekir; sonra `var title: text`, metin
   parametresi, `==`.
3. **`kit-meta/aciklama` daha çok kullanılsın:** şimdilik yalnız hata önerisinde. Sıradakiler: `uw words`/editör ipucunda
   Türkçe açıklama; olay parametrelerinin anlamı (bound türü otomatik), Native görünümünde açıklama.
4. **Olayın nereye bağlandığı kitten gelsin (ağaç kesme sınavından önce, genel hata riski):** `on mission.<olay>` bugün her
   `ti_on_*`'ı görev tetiğine çeviriyor; ama `header_triggers.py` yorumu `ti_on_scene_prop_hit` vb. için "can only be used
   in module_scene_props triggers", `ti_on_weapon_attack` vb. için "module_items" diyor. Bu yorum atlas'a/`kit-meta`'ya
   taşınmamış (`constants.json` doc yalnız `ad = değer (dosya:satır)`). Yapılacak: sözlük üreticisi sabitin satırındaki
   `#…` yorumunu da alsın; `on mission.*` yalnız görev şablonu olaylarını kabul etsin; sahne nesnesi olayları
   `on scene_prop.<ad>.hit(...)` ile o kaydın tetiklerine (core_build `module_scene_props` yaması) gitsin. Sonra ağaç kesme.
5. **Sahibinin mekanik sınavları** (ROADMAP "SINAV LİSTESİ", 1/11): gizlilik, ağaç kesme, kamp, bina, VN diyalog,
   sinematik, at yarışı… Her biri yalnız UW ile yazılır; eksik çıkan şey genel kural olarak eklenir.
6. Küçük açıklar: `player.X` önerisi `agent.X` diye yazıyor (`player.X` göstermeli); `uw coverage` kit kelime sayısı
   621 → 610 düştü (method → değer kuralı sonrası 11 kelime atlanıyor; erişilebilir işlem değişmedi, bakılmalı).

## Haftanın Tuzakları

- `crates/uw_core/src/lower/*.rs` içinde yorumda bile `"speed_modifier"`, `"troop_set_name"`, `"get_player_agent_no"`,
  `"key_is_down"`, `"trp_player"` geçemez (`lower_core.rs` bekçi testi).
- Sayılar binde birlik (`×1000`); **nesne tutan değer id'yi olduğu gibi taşır** (`Scaled::Engine`). Yeni değer kaynağı
  eklerken hangisi olduğunu test et (`call_kind`, `getter_kind`, `expr_kind`).
- Motor aynı anda tek presentation gösterir; görev tetiklerinde koşul ve gövde ayrı çalışır (her biri tetik değerini
  kendisi okur).
- Std dosyası her derlemeye girer; kullanılmayan fonksiyon atılır, kitin kuramadığı std fonksiyonu yalnız çağrılırsa hata.
- PowerShell here-string ile Rust düzenlerken satır sonu kaybolabiliyor (bir kez `///` yorumu koda yapıştı): derle, bak.
- Warband `.sav` uyumu için `slots.lock` numaraları asla küçülmez; liste blokları yalnız boş slota büyür.
