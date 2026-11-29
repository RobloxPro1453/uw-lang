# E1 Tema 12+14: Araçlar ve saha sonuçları (kanıt toplama)

Tarih 2026-11-29. Her satır okunan dosya:satır ya da koşulan komuttur. Bu dosya dışında hiçbir şey yazılmadı.

## Kısım A: araçlar

### A1. CLI komutları (`crates/uw_cli/src/main.rs:112-133` dağıtım; `uw help` koşuldu)
Çekirdek-dil farkındalığı: `core_build::is_core_project` = `main.uw` var ve içinde `mod ` satırı yok (`core_build.rs:39-44`).
Yalnız `check` (`check.rs:53`), `build` (`main.rs:339`) ve `words --core` (`words.rs:66,136`) çekirdek dili bilir; `coverage` `uw_core` kapsamını ölçer. Diğerleri eski ön yüz (atlas/kayıt tabloları) ya da Native keşfi.

| Komut | Ne yapar | Çekirdek-dil? |
|---|---|---|
| `create <ad>` | Native'in tamamını UW metni olarak klasöre yazar | eski ön yüz |
| `check [klasör] [--json]` | ayrıştır+denetle, derlemeden | EVET (çekirdek) + eski |
| `build [klasör] [--debug] [--no-install]` | kitle derler, kurar | EVET (`core_build::run`) ya da eski `build::run`; `--debug` çekirdekte yok sayılır |
| `graph` | menü akışı ağacı/Mermaid/HTML | Native verisi |
| `browse` | Native'de pencere içi arama | Native verisi |
| `explain <şey>` | ad/global/işlem açıklaması | Native + kit |
| `words [--json] [--core]` | yazılabilir adlar (editör tamamlama) | `--core` EVET, öbürü eski |
| `easy` | kitten kolay söz dağarcığı üretir (`kit-meta/easy`) | çekirdeğin girdisi |
| `roundtrip` | Native işlem bloklarını UW'ye çevir, geri derle, karşılaştır | eski/ölçü |
| `new <dir> --from native`, `new --check` | Native kayıtlarını klasöre dışa aktarır/okur | eski ön yüz |
| `build-project` | proje tablolarını kitle derler | eski ön yüz |
| `rename`, `find` | kayıt/metin yeniden adlandır/ara (+csv çeviri) | eski ön yüz |
| `coverage [--all --json]` | altın testle MS kapsamı | çekirdek |
| `corpus <mods>` | gerçek modların Python'unu metin olarak sayar | bağımsız araştırma |
| `view` | dağıtımda var (`main.rs:126`), yardım metninde YOK | bkz. ROADMAP |
| `--version` | `uw 0.0.1` | - |

Bilinmeyen argüman yardımı basar (`main.rs:134-138`); ayrı `--help` kolu yok ama aynı yola düşer.

### A2. Hata mesajı kalitesi
- `crates/uw_diag/src/lib.rs` (293 satır): `Span`, `SourceFile`, `render` (satır/sütun + kaynak satırı), `suggest` Levenshtein "did you mean" (`lib.rs:135,180-190`), kod kataloğu `E0001`; altı birim test (`lib.rs:265-291`).
- Çekirdek dil çıktısı tek satır `dosya:satır: mesaj`. Koşuldu: `uw check examples/steve` verdi `error: ...steve\features/sprint.uw:6: 'agent.speed' cannot be written` (sütun yok, kaynak satırı yok, öneri yok).
- Öneri çekirdekte yalnız özellik yolunda: `uw_core/src/lower/mod.rs:2849-2850` ("did you mean `path`?"), Levenshtein `mod.rs:3883`. Genel bilinmeyen ad için öneri doğrulanmadı.
- `check --json` var; VS Code onu kullanıyor.
- `uw check examples/alex`: `ok: no errors` + bir `slots.lock` uyarısı (`agent.tired` artık bildirilmemiş).

### A3. Editör / LSP
- `editors/vscode/` VAR: `extension.js`, `syntaxes`, `snippets`, `language-configuration.json`, `pack.py`, `uw-lang-0.2.0.vsix`. README hâlâ `uw-lang-0.1.0.vsix` diyor (belge-kod uyuşmazlığı).
- README'ye göre: renklendirme, tanılama (`uw check --json`, açış/kayıtta), tamamlama (`uw words --json`), hover. LSP SUNUCUSU YOK (komut çağıran eklenti). Kökte `vscode*` ve `tools` klasörü yok.
- Eklenti `uw words --json` (eski ön yüz) çağırıyor; `words --core` kullanıp kullanmadığı doğrulanmadı (`extension.js` okunmadı).

### A4. rgl_log okuyucusu, `--debug`
- `grep rgl_log crates --include=*.rs`: sıfır sonuç. Okuyucu YOK. ROADMAP A6.1 `uw log` açık (`docs/ROADMAP.md:105`), A6.3 test açık (`:109`). `log` komutu dağıtımda yok.
- `--debug`: `main.rs:313-314` ayrıştırır; `grep debug crates/uw_cli/src/core_build.rs` sonuçsuz: çekirdek projede bayrak SESSİZCE yok sayılıyor. Eski yolda "uw: menu-start-phase-2" (CHECKUP:140, "oyunda denenecek", kapanmamış). KNOWLEDGE:18: oyunda `display_message` içinde `_` boşluk görünüyor.

### A5. Çekirdekte `override/disable` yok
`core_build.rs:249`: `lowered.overrides` doluysa hata "`disable`/`override` of Native entries is not built yet (D4b)". Sahibinin 1. sonucuyla ilgili (aşağıda).

## Kısım B: saha / sınavlar

### B1. Test
`cargo test --workspace` tam koşu: 100 test paketi, 646 geçti, 0 başarısız, 1 yok sayılan (`cargo test --workspace 2>&1 | grep "^test result"` satırlarının toplamı).
PROGRESS'teki sayılar (578 test, `uw coverage` 1013/1060 %95,6, sınav 1/11) belge iddiasıdır; bu turda `coverage` koşulmadı.

### B2. Proje örnekleri: `uw check` (koşuldu)
| Klasör | Sonuç | Not |
|---|---|---|
| `examples/alex` | `ok: no errors` + 1 uyarı | çekirdek dil, 20 özellik dosyası + `main.uw` |
| `examples/steve` | HATA `features/sprint.uw:6: 'agent.speed' cannot be written` | çekirdek, eski; kırık |
| `examples/menu_demo`, `praven_start`, `sahibindenemesi` | çıkış 0, çıktı YOK | eski `mod` söz dizimi; çekirdek `check` ne "ok" ne hata basıyor; geçerli mi belirsiz |

### B3. Alex sınavları: derleme / oyunda / sahibi problemi
`alex` bütün olarak `check` geçti (kit koşusu ve kurulum yapılmadı; PROGRESS'in "kitten 32 dosya çıktı" iddiası doğrulanmadı). Oyun durumu CHECKUP.md'den:

| Sınav (`features/`) | check | Oyunda | Sahibi problemi |
|---|---|---|---|
| stamina | ok | geçti (KNOWLEDGE:7); D5 canlı etiket sayısı BEKLİYOR (CHECKUP:34) | yok |
| sprint | ok | geçti (KNOWLEDGE:53) | steve kopyası derlenmez |
| goldcounter (commitsiz) | ok | GEÇTİ 2026-11-28 (CHECKUP:11) | yok |
| headcount | ok | GEÇTİ (CHECKUP:32) | ilk denemede PATH'teki eski uw |
| stealth | ok | BAŞARISIZ 2026-11-29 | "seen" her yerde (#4) |
| race | ok | BAŞARISIZ kısmen | bayrak yere oturmuyor (#2) |
| mill | ok | BAŞARISIZ | seçenek görünmüyor (#3) |
| calc | ok | bekliyor (CHECKUP:26) | - |
| sort | ok | bekliyor (:29) | - |
| sheet (Excel) | ok | bekliyor (:23) | - |
| roster (envanter) | ok | bekliyor (:14) | - |
| phone | ok | bekliyor (:20); karışma düzeltildi (:97) | arka plan/X/Esc eksik bildirildi (:16) |
| notes | ok | bekliyor (:102-104) | - |
| camp | ok | bekliyor (:105) | - |
| cinema | ok | bekliyor (:111) | - |
| guards | ok | bekliyor (:114) | - |
| friend | ok | bekliyor (:116) | - |
| story | ok | bekliyor (:119) | - |
| tree | ok | bekliyor (:125) | - |
| killfeed | ok | CHECKUP'ta satır YOK | - |
| `main.uw` başlangıç atlama | ok | BAŞARISIZ | #1 |

Özet: 20 özellikten oyunda onaylı 4 (goldcounter, headcount, stamina, sprint), başarısız 3, 12 bekliyor/kayıtsız, ayrıca `main.uw` başarısız. Eski ön yüz kuyruğu (`dialog first_meeting` :40, `area/on enter` :50) hâlâ açık.

### B4. Sahibinin 5 saha sonucu (CHECKUP.md:75-90, 2026-11-29, `alex`)
1. "Praven'de başlamıyor: isim/stat ekranı ve yüz editörü yine çıkıyor. `main.uw` `start_game_0`'ı 'hemen dönerek' atlamayı varsayıyor; çalışmıyor." Kanıt: `main.uw` `on menu.start_game_0.enter { screen.return() }`. Native `start_game_0` menüsünün açılış bloğu boş (`[]`), seçenek "Continue..." `jump_to_menu mnu_start_game_1` yapar (`module_game_menus.py:39-47`); yani akış oyuncunun düğmesine bağlı, `screen.return()` bunu atlatmaz. `docs/bilgi/baslangic-akisi.md` zaten kitte atlatan işlem olmadığını söylüyor (grep bu turda satır satır okunmadı). Sistemsel: çekirdekte Native menüyü ezen `override/disable` kurulu değil (`core_build.rs:249`); `start_phase_2` de Native'in kendi blokları (`module_game_menus.py:55-89`) ile birlikte çalışıyor.
2. "Yarış bayrakları yere oturmuyor." `race.uw:32-35`: `pos.move_y(p, 3000)` sonra `pos.spawn = p`; z yere indirilmiyor, `pos.z_to_ground_level` hiç geçmiyor (grep'te yalnız `pos.move_y`). Mod kodu hatası; dilde engel yok.
3. "Build a mill görünmüyor." `mill.uw:20`: koşul `player.gold >= 500 and has_mill(global.current_town) == 0`. Native `village` menü init'i `$current_town := $g_encountered_party` atar (`module_game_menus.py:7344`), yani değer dolu olmalı. Kök neden KANITLANAMADI (seçenek sayısı sınırı hipotezi CHECKUP:84, `menus.txt` bakılmadı). Rgl_log okuyucu ve "neden görünmüyor" aracı olmadığından teşhis elle.
4. "You have been seen her yerde." `stealth.uw:18`: `for a in agent where a.is_alive and a.is_human and not a.is_ally`; kasaba halkı da müttefik değil, sahne/görev koşulu yok. Mod tasarım hatası.
5. "C ekranıyla isim değiştirilebiliyor." Native davranışı olasılığı yüksek; kod kanıtı aranmadı, doğrulanmadı.

## Özet (a)(b)(c)(d)
**(a) Var:** 17 komut, `check --json`, `words --core`, `coverage`, `explain/graph/browse`, `uw_diag` (satır/sütun+öneri, çekirdekte kullanılmıyor), VS Code eklentisi 0.2.0 (tanılama, tamamlama, hover), Alex/Steve örnekleri, CHECKUP oyun deneyi kuyruğu.
**(b) Belge-kod uyuşmazlığı:** VS Code README 0.1.0 der, dosya 0.2.0; `--debug` yardımı çekirdekte işlemez; `view` yardımda yok; PROGRESS sayıları (578 test) bu turda ölçülenle karşılaştırılmalı.
**(c) Yanlış/yarım:** `uw log` yok; çekirdek hataları tek satır; `override/disable` yok (#1); steve derlenmez; eski `mod` örnekleri `check`te sessiz; yetim slot uyarısı; sınavların çoğu oyunda denenmedi.
**(d) v1 ihtiyaç:** `uw log` (rgl_log -> dosya:satır); çekirdekte `--debug` kimlikleri; çekirdek hatalarına `uw_diag` biçimi; başlangıç akışı kesme/ezme; "seçenek neden yok" teşhisi (koşul değerlerini basan hata ayıklama kipi); oyun deneyi sonuçlarını dosyaya yazan geri bildirim yolu.
