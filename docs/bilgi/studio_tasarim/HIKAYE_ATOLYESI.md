# Hikâye Atölyesi Tasarımı — Diyalog + Menü + Akış

> **Görev:** S10 [T] P0 — Hikâye Atölyesi tasarımı (diyalog + menü + akış) · **Alan:** tasarim-hikaye · **Durum:** ONAY bekleyen tasarım önerisi (2026-12-19)
> **Kural:** Bu belge yalnız tasarımdır; hiçbir kod, komut, şema veya mevcut panel değiştirilmedi. Uygulama S11 (ONAY sonrası) işidir.
> **Yöntem:** Salt okuma: `studio/src/panels/dialog`, `studio/src/panels/flow`, `studio/src-tauri`, `crates/uw_core`, `crates/uw_cli`, `crates/uw_sim`, `kit-meta`, `docs/`, `Module_system 1.171/` (salt okunur). Kanıtlar `dosya:satır`; kitten/atlastan doğrulanamayan her şey açıkça **doğrulanamadı** yazıldı. Bu belgedeki yeni dosya/komut adları öneridir, henüz yoktur.
> **Perspektif Anayasası:** Tasarım derleyiciye yeni mekanik kelime eklemez. Diyalog/menü zaten `uw_core` dilinde vardır (`talk`, `reply`, `menu`, `extend`, `new menu.…`, `override menu.…`, `override dialog.…`); Hikâye Atölyesi bu dilin **kaynak yazımını** görselleştirir ve güvenli biçimde yazar.

---

## 0. Kısa hüküm

- **Bugün diyalog yazmak minimaldir, menü yazmak yoktur** (`docs/bilgi/studio_denetim/genel_yapi.md:16,227`):
  - `Diyalog Grafı` (`studio/src/panels/dialog/index.tsx`, **970 satır**) yalnız proje `talk`/`reply` satırının **metnini** değiştirir (`:461` → `talkLineSave`); düğüm/satır ekle-sil-sırala, `next_topic`/hedef durum, `when`, sonuç gövdesi, menü seçeneği, Native kancası ve önizleme yoktur.
  - `Flow` (`studio/src/panels/flow/index.tsx`, **1887 satır**) yalnız **decompile edilmiş** modun menü akışını çizer (`flowFromMod`, `:1261`); proje `.uw` dosyalarıyla doğrudan çalışmaz (`:1231-1261, 1637-1666`).
  - `studio/src/panels/menu` klasörü **yoktur**; 61 Tauri komutundan hikâyeye dair yalnız `graph_flow_json` ve `talk_line_save` vardır (`studio/src-tauri/src/lib.rs:52-114`).
- **Dil tarafı büyük ölçüde hazırdır; eksik olan yazma arayüzü ve okuma modelidir.**
  - Menü: yeni menü (`menu AD { … }`), `extend menu.<m>`, `new menu.<m>.<o> before|after …`, `override menu.<m>`, `override menu.<m>.<seçenek>`, `on menu.<m>.enter`, `flags`/`text_color`/`mesh_name`, açılışta `game.background_mesh = mesh.<ad>` — hepsi mevcut dildedir.
  - Diyalog: `talk`/`reply <durum> -> <hedef> "metin" when … { … }` (kitin aynı durumdaki satırlarının **önüne** girer), `override dialog.<durum>[n] "metin" when … { … }` / `when false` mevcuttur; `new dialog.<id>` kaydı ise kayıt katmanında ham `conditions_block`/`consequences_block` metinleriyle yazılır (tipli değil).
- **Hedef:** Tek **Hikâye Atölyesi** paneli: sekmeler **Diyalog · Menü · Akış · Önizleme**, sağda bağlama duyarlı inspector; kaynak her zaman `.uw` metnidir; yazma kapsamlı doğrulama + atomik kayıt + yedek + dış değişiklik koruyucusuyla yapılır.
- **S11'de kapatılacak en önemli okuma boşluğu:** bugünkü `uw graph --project --json` yalnız UW'nin yazdığı/ezdiği diyalog durumlarını içerir; **Native diyalog durumları ve satırları proje akış belgesinde yoktur** (`crates/uw_cli/src/flow_json.rs:416-484, 835-931`). Native'e kanca atmak için atlastan beslenen bir **Native diyalog kataloğu** (mevcut `uw view dialogs` / `uw view dialog.<durum>` verisinin yapılandırılmış hâli) gerekir (`crates/uw_cli/src/view.rs:553-620`).

---

## 1. Bugünkü durum (kanıtlı envanter)

### 1.1 Studio panelleri ve komutlar

| Alan | Durum | Kanıt (dosya:satır) | Not / eksik |
|---|---|---|---|
| Proje diyalog grafı | **Var (salt okur graf)** | `studio/src/panels/dialog/index.tsx:1-8, 292` (`api.graphFlowJson(workspace)`); `commands.rs` değil `workspace_tools.rs:566-608` `graph_flow_json` → `uw graph --project <root> --json <temp>`; `api.ts:450-451` | `uw-flow/1` belgesi xyflow'a dönüşür; BFS katman yerleşimi, ulaşılamayan düğümler ayrı blokta (`dialog/index.tsx:179-238, 335-380`). |
| Diyalog satır metni düzenleme | **Yarım (tek alan)** | `dialog/index.tsx:423-474, 756-839`; `api.ts:304-314`; `commands.rs:3152-3285` `talk_line_save_inner` | Yalnız hedef satır `talk`/`reply` ise, durum çifti ve konuşan (`player`) eşleşiyorsa ilk tırnaklı metni değiştirir; aday `uw_core::parse` ile yeniden ayrıştırılır, atomik yazılır (`commands.rs:3204-3265`). Ekle/sil/sırala, `to` durum, `when`, sonuç gövdesi, menü, Native kancası yoktur. |
| `dialog` başlık yorumu | **Bayat** | `dialog/index.tsx:6-8` `table_save_record_fields`'ten söz eder; gerçek çağrı `:461` `talkLineSave` | Denetim bulgusu `genel_yapi.md:59`. |
| Menü yazma | **Yok** | `studio/src/panels/menu` klasörü yok; `lib.rs:52-114` komut listesinde menü yazma komutu yok | Genel kayıt yazıcısı `table_save_record_fields` (`lib.rs:93`, `workspace_tools.rs:540-564`) 27 şemayı okur (`table_schemas.rs:15,20`), ama `menus.toml` içinde `operations`/`options` **raw** (`kit-meta/records/menus.toml:47-54`), `dialogs.toml` içinde `conditions_block`/`consequences_block` **raw** (`kit-meta/records/dialogs.toml:29-47`) → grafik düzenleme değildir. |
| Menü görselleştirme | **Var ama ayrı panel + farklı veri kaynağı** | `flow/index.tsx:1231-1283`; `api.ts:288-294`; `commands.rs:213-226` (`flow_from_mod` → `uw_studio::data::flow_from_rawops`, `flow_demo`) | Küme genel bakışı (`LARGE_GRAPH=60`, `:64`), komşuya odak (1/2 adım) (`:1364-1389`), arama (`:1392-1405`), kesikli koşul kenarı açıklaması (`:1707-1721`), çift tık → Decompile bloğu (`:1693-1695`) vardır. **Decompile edilmiş mod olmadan boştur** (`:1231, 1250-1258, 1637-1666`); `.uw` proje düğümlerini okuyamaz. |
| Akış görselleştirme (proje) | **Yarım** | `dialog/index.tsx:382-403` (kenar yoğunluk sınırı 150, seçili düğüm kenarları), `:520-579` (arama, tür çipleri, kenar aç/gizle, yenile), `:603-668` (sol düğüm listesi 250 kayıt + xyflow + sağ detay) | Küme modu, odak komşuluğu, sürüklenen konum koruma, çift tık Decompile bağlantısı, Native/UW/değişmiş ayrımı yoktur. |
| Önizleme | **Yok** | `dialog/index.tsx` ve `flow/index.tsx` içinde önizleme yolu yok | Alt panelde `sim` (`crates/uw_cli/src/sim.rs`; `crates/uw_sim`) yalnız `fn` betiği koşar; `uw_sim` durumu `current_menu`/`menu_tableau_*` tutar (`crates/uw_sim/src/lib.rs:667-679`), `jump_to_menu`/`change_screen_return` desteklenir (`ops.rs:2458-2486`); **diyalog durum makinesi simülasyonu `crates/uw_sim/src` içinde bulunamadı** (yalnız işlem yorumlarındaki `module_dialogs` atıfları: `ops.rs:1384, 1454`). |
| Studio ön yüz testi | **Yok** | `studio/package.json:6-11` yalnız `dev/build/preview/tauri`; `genel_yapi.md:20,43` | S11'de en az `tsc --noEmit` + Rust hedefli testleri; Vitest/Playwright ayrı iş (S5-M). |
| Masaüstü test kapsamı | **Var (hedefli)** | `commands.rs:3645-3705` `talk_line_save_inner` testleri; `crates/uw_cli/tests/flow_json.rs`; `crates/uw_core/tests/menus.rs` | Mevcut testler yalnız metin düzenleme, menü dili ve akış belgesi üretimini kapsar; grafik yazma/önizleme testi yoktur. |

### 1.2 Dil ve derleyicide hikâye yüzeyi (bugün)

| Özellik | Durum | Kanıt | Tasarım için anlamı |
|---|---|---|---|
| `menu AD { text = … flags = … mesh_name = … on enter { … } option … }` | **Var** | `crates/uw_core/src/parse.rs:1378-1453`; `lower/items.rs:284-431`; `examples/menu_demo/main.uw:11-31`; kılavuz `docs/kilavuz/UW_KILAVUZU.md:560-583`; test `crates/uw_core/tests/menus.rs:14-57` | Yeni menü, seçenek, koşul, açılış kodu, bayrak/renk tek blokta yazılabilir. Üretilen kayıt adı `uw_<feature>_<ad>` (`items.rs:423`), graf kimliği `mnu_uw_<feature>_<ad>` (`flow_json.rs:752`). |
| `flags`: `mnf.*` + `text_color(#RRGGBB)` | **Var** | `lower/items.rs:294-365`; kit bayrakları `Module_system 1.171/header_game_menus.py:14-21`; örnek `examples/alex/features/map_locations.uw:6` | UI onay kutuları + renk seçici bu iki parçaya karşılık gelir; bilinmeyen bayrak derleme hatasıdır (`menus.rs:79-87`). |
| `mesh_name` alanı | **Var ama kit "kullanılmıyor" diyor** | `kit-meta/records/menus.toml:40-45`; `Module_system 1.171/module_game_menus.py:21` ("Not currently used. Must be the string \"none\""); `lower/items.rs:366-380`; `docs/CHECKUP.md:29-36` | Arka plan resmi **bu alan değildir**; varsayılan `"none"` olmalı, UI'da gelişmiş/uyarılı alan olarak kalmalı. |
| Menü arka plan resmi | **Var (işlemle)** | `game.background_mesh = mesh.pic_camp` → `set_background_mesh` (`kit-meta/easy/ops.json:11116-11130`; `header_operations.py:1075`); örnek `examples/alex/features/map_locations.uw:8-10`; oyunda doğrulandı `docs/CHECKUP.md:34-36`; Native kullanımı `module_game_menus.py:3003` (`mesh_pic_camp`) | UI "Arka Plan" seçici menünün açılış bloğuna `game.background_mesh = mesh.<ad>` yazar; Native menüde `on menu.<m>.enter` sona eklenir (koşullu Native arka planlarını ezme riski için §3.3). |
| `menu.<m>.<o>` / `extend` / `new menu.<m>.<o>` seçenek ekleme | **Var** | `ast.rs:124-132, 207-232`; `parse.rs:1454-1500, 1694-1806`; `lower/items.rs:481-511`; `examples/menu_demo/main.uw:17-31`; `crates/uw_core/tests/menus.rs:60-71` | `new menu.<m>.<o> before|after <çapa> when … { text = "…"; on pick { … } }`; `extend menu.<m> { option … }`; üretilen seçenek kimliği `mno_uw_<feature>_<id>` (`lower/items.rs:513-515`). UI seçenek sırasını ve çapayı bu yazımla değiştirir. |
| Native menü/seçenek ezme | **Var** | `parse.rs:2697-2728, 2831-2849`; `lower/items.rs:3814-3990`; `docs/kilavuz/UW_KILAVUZU.md:689-694`; testler `crates/uw_core/tests/overrides.rs` | `override menu.<m> ("metin")? (when k)? { … }` (giriş kodu; `{ native(); … }` sarması), `override menu.<m>.<o> ("metin")? (when k)? { … }` (`when false` gizler). `native.lock` açılış bloğu değişen menüleri kilitler; metin/seçenek/diyalog satırı kilitlenmez (`UW_KILAVUZU.md:696-698`). |
| `on menu.<m>.enter { … }` | **Var** | `lower/items.rs:2153-2186`; `crates/uw_core/tests/start_flow.rs:63-66`; örnekler `examples/company/features/contracts.uw:366` | Native menünün açılış kodu **sonuna** ekler (Native kendi kodu önce çalışır). `override menu.<m>` ise yerine geçer/sarar. |
| `talk` / `reply <from> -> <to> "metin" when … { … }` | **Var** | `parse.rs:2147-2177`; `lower/items.rs:433-479`; `lib.rs:184-196`; `core_build.rs:2130-2150`; kılavuz `UW_KILAVUZU.md:606-619`; örnek `examples/alex/features/friend.uw:13` | Satır kitin aynı durumdaki satırlarının **önüne** girer; `talk` → konuşan `anyone`, `reply` → `anyone|plyr` (`core_build.rs:2134`). Koşul ve gövde tipli UW kodudur. Kaynak sırası aynı durum içinde korunur (`core_build.rs:2130-2145`). |
| `override dialog.<durum>[n]` | **Var** | `parse.rs:2703-2728`; `lower/items.rs:3865-3879, 4356-4388`; testler `crates/uw_core/tests/overrides.rs:252-263`; örnek `crates/uw_cli/tests/override_tables.rs:77-84` | `n`, Native satırının kit sırasındaki 0'dan başlayan yeridir (hazırlık satırları dâhil); metin, koşul, gövde değiştirilir; `when false` satırı kapatır (`override dialog.<state>[0] …` hedefi atlastan doğrulanır, `items.rs:4356-4388`). |
| `new dialog.<id> like … { … }` | **Var (ham kayıt)** | Testler `crates/uw_cli/tests/new_all_tables.rs:63`; `crates/uw_core/tests/golden/empty_new_g1/input.uw:73`; alanlar `dialogs.toml:15-56` | Koşul/sonuç blokları `raw` metindir; `flow_json.rs` `new_records` içinden diyalog düğümü üretmez (yalnız `dialog_lines` ve `native_edits`: `flow_json.rs:835-931`). Bu yüzden yeni diyalog kaydı ayrı kayıt işi; P0'da Tablo Editörü'ne bağlantı + salt okur kart. |
| `uw graph --project --json` | **Var** | `flow_json.rs:520-1084`; `main.rs:147-148, 675-676`; `workspace_tools.rs:566-608`; testler `crates/uw_cli/tests/flow_json.rs:29+` | `uw-flow/1` belgesi; `core`, `reachable`, `unreachable`, diyalog `lines` (origin/from/to/player/condition/does) alanları eklenmiştir (`flow_json.rs:520-525, 879-931`); şema yalnız alan **eklemeye** izin verir (`crates/uw_studio/data/uw-flow-1.schema.json:5`). |
| Native diyalog envanteri | **Var (CLI okuma)** | `view.rs:553-569` `render_dialog_states` (`uw view dialogs`); `view.rs:571-620` `render_dialog` (`uw view dialog.<durum>`, `[n]`); `view.rs:968-980`; kılavuz `UW_KILAVUZU.md:731-737` | Native durumları ve satır sayıları kitten gelir; hazırlık satırları da 0'dan sayılır (`view.rs:572-573`). Studio'nun yapılandırılmış (JSON) katalog ucu yoktur; öneri §4.1. |
| Derleme/oyun gerçeği | **Var (kit + deney)** | `Module_system 1.171/module_dialogs.py:16-37` (tarama sırası, aktif durum, başlangıç durumları); `header_dialogs.py:7-30` (`plyr`, `party_tpl`, `auto_proceed`, `multi_line`, `repeat_for_*`); `kit-meta/records/dialogs.toml:15-56`; `Module_system 1.171/module_game_menus.py:11-32`; `docs/bilgi/anlam/diyaloglar.md:10-36, 125-135`; `docs/bilgi/anlam/menuler.md:6-16, 42-46` | Motor davranışına dayanan her şey (ör. `auto_proceed`, `{!}`/`^` biçimlendirmesi, önizleme görünümü) **oyun deneyi ister**; bunlar CHECKUP'a yazılır. |

### 1.3 Not edilen sınırlar ve doğrulanamayanlar

- `uw_sim`'de diyalog durumu/akışı simülasyonu, menü koşul değerlendirme motoru ve önizleme verisi yoktur (bkz. §1.1); "oyun içi önizleme" bu yüzden **statik taklit** olarak tasarlanır (§3.5), gerçek koşul yürütme vaat etmez.
- Metin işaretleri `^` (satır sonu), `{!}`, `{sN}`/`{regN}` (kit metin biçimlendirmesi) için kitin yorumu yoktur; `^` ve `{!}` anlamı şemada/kullanımda vardır, oyun deneyiyle doğrulanmamıştır (`docs/bilgi/anlam/menuler.md:98-99`; `docs/bilgi/anlam/diyaloglar.md:106-108`).
- Warband'ın oyun içi menü/diyalog yazı tipi, kutu konumu, renk ve arka plan ölçüleri bu incelemede **ölçülmedi / doğrulanamadı**; önizleme "taklit" etiketi taşır (§3.5).
- Üçüncü taraf Warband görsel diyalog/menü editörü bu taramada doğrulanamadı (`genel_yapi.md:114, 277`); tasarım özgün ölçüdür. Morgh eşya/asker/parti editörüdür, diyalog/menü editörü değildir (`genel_yapi.md:105`).
- Studio Tauri penceresi bu görevde açılmadı; davranış iddiaları statik kod okumasıdır (aynı sınır `genel_yapi.md:5, 278`).

---

## 2. Hedef tasarım — Hikâye Atölyesi

### 2.1 Tasarım ilkeleri

1. **Tek panel, dört sekme:** Diyalog + Menü + Akış birleşir (S02 birleştirme haritası `genel_yapi.md:144`); **Akış** sekmesi tek xyflow tuvalidir, **Diyalog** ve **Menü** sekmesi aynı tuvalin liste/form odaklı yüzleridir; **Önizleme** oyun içi görünüm taklididir.
2. **Tek okuma kaynağı:** Proje modunda `graph_flow_json` (`uw graph --project --json`) + Native diyalog kataloğu + `uw check --json` tanıları; Decompile modunda `flowFromMod` (eski Flow paritesi korunur, §3.4). `flow` panelinin ayrı `uw_studio::data` modeli yalnız Decompile görünümü için yaşar.
3. **Kaynak `.uw` metnidir:** Form her kaydettiğinde `.uw` kaynağına **deyimsel, okunaklı, elle yazılmış gibi** UW yazar (yeni anahtar kelime uydurulmaz; mevcut `talk`/`reply`/`menu`/`override`/`new menu.…` biçimleri). UI kendi ikili/JSON kayıt deposu tutmaz.
4. **Native salt okunur, değişiklik `override`/`new` ile:** Native satır/seçeneği asla yerinde düzenlenmez; değişiklik yalnız UW `override`/`talk`/`reply`/`new menu.…` kaynağına yazılır ve derleyici patch'ine gider. Native'i "sil" yoktur; yalnız `when false` ile gizleme vardır.
5. **Güvenli yazma:** Geçici dosya + `sync_all` + atomik ad değişimi; yazmadan önce dönüşen yedek; dış değişiklik çakışması (mtime + içerik özeti) → yazmayı reddet; aday metin yeniden ayrıştırılır + lowering/`uw check` doğrulanır; yazılan hedef yalnız çalışma alanındaki `.uw` dosyasıdır (`ensure_write_allowed` deseni, `commands.rs:3123, 3190-3191`). Veri kaybı en ağır hatadır (`AGENTS.md` Kural 1).
6. **Dürüst önizleme:** "Taklit" ve "koşullar değerlendirilmedi" etiketi görünür; çalışmayan simülasyon çalışıyor gibi gösterilmez.
7. **Mevcut Studio tasarım dili:** Renkler yalnız `studio/src/index.css` jetonları (`--bg`, `--surface`, `--border`, `--text`, `--muted`, `--accent`, `--success`, `--warning`, `--error`, `--link`), `uw-toolbar`, `uw-split`, `uw-pane-list`, `uw-scroll`, `uw-pill`, `uw-btn` sınıfları; yeni tema/hex uydurulmaz (`docs/bilgi/UW_STUDIO_TEMEL.md`).

### 2.2 Yerleşim ve sekmeler

```
+------------------------------------------------------------------------------------------------------+
| Hikâye Atölyesi — [Diyalog] [Menü] [Akış] [Önizleme]      [Proje | Decompile]   [Ara...] [↻ Yenile]   |
+----------------------+-----------------------------------------------+-------------------------------+
| SOL LİSTE (260px)    | ORTA: TUVAL / LİSTE                           | SAĞ INSPECTOR (300–360px)     |
|  Arama kutusu        |                                               |  - seçili satır/seçenek/düğüm |
|  [Tümü][Native][UW]  |  (seçili sekmeye göre)                        |  - konuşan / metin            |
|  [Değişen][Ulaşılamz]|                                               |  - when (kod) / gövde (kod)   |
|  ------------------  |                                               |  - hedef durum / sıra / çapa  |
|  Durum ağacı:        |                                               |  - Native ise: özgün satır,   |
|   ▾ dialog:start (4) |                                               |    kaynak, "Native'i ez"      |
|     start -> lord... |                                               |  - [Kaydet] [Geri Al]         |
|   ▾ dialog:lord_talk |                                               |  - tanı/uyarı satırı          |
|   ▾ menu:camp        |                                               |                               |
|  [Yeni satır] [Yeni   |                                               |  (Önizleme açıksa inspector    |
|   seçenek] [Yeni menü]|                                               |   yerini Önizleme'ye bırakır)  |
+----------------------+-----------------------------------------------+-------------------------------+
| ALT: SORUNLAR / KONSOL (mevcut dockview alt paneli)   ·  durum çubuğu: kaydedilmemiş taslak sayısı   |
+------------------------------------------------------------------------------------------------------+
```

**Sekme sorumlulukları:**

| Sekme | Sol liste | Orta alan | Sağ inspector | Kimin için |
|---|---|---|---|---|
| **Diyalog** | Diyalog durumları (Native katalog + proje durumları; satır sayıları, ulaşılamaz/gölgeleme işareti) ve seçili durumun satır sırası | Durumun **okuma sırası listesi** (NPC satırları `talk`, oyuncu seçenekleri `reply`; her satırın koşulu, sonuç atlaması, durum hedefi; "Native satırları" katlanır bölümü) | Satır/ekleme formu: konuşan (`talk`/`reply`), hedef durum, metin, `when`, gövde, kaynak `dosya:satır`; Native satırda diff + ez/kapat/sarmala | Yazar, senarist |
| **Menü** | Menü listesi (Native + UW; `mnu_` adı, metin özeti, seçenek sayısı, kaynak/rozet) | Seçili menünün **seçenek tablosu** (sıra, id, metin, koşul özeti, sonuç atlaması, tür: Native/UW/ezik/gizli, çapa) + üstte **Arka Plan** şeridi ve bayrak/renk özeti | Seçenek formu, menü başlığı/metni, bayraklar, renk, arka plan mesh seçici, "yeni seçenek ekle" çapası | Modcu, tasarımcı |
| **Akış** | Düğüm türü filtreleri + arama sonuçları (tüm düğümler; tıklayınca fitView — `dialog/index.tsx:483-491` davranışı korunur) | Tek xyflow tuvali: diyalog durumları, menüler, betikler, ekranlar, taslak düğümler; katman yerleşimi + istenirse küme genel bakışı; kesikli koşul kenarları; ulaşılamayan/ezik/değişmiş rozetleri | Seçili düğümün özeti + **kaynağa aç**; "Diyalog/Menü sekmesinde aç"; Decompile modunda "Decompile bloğunda aç" | Gezen, hata ayıklayan |
| **Önizleme** | Önizlenecek durum/menü seçimi + adım geçmişi (breadcrumb) | Oyun içi görünüm taklidi: menü kartı veya diyalog konuşma çerçevesi (§3.5) | Koşul varsayım anahtarları ("bu önizlemede doğru/yanlış varsay"), metin delikleri listesi, "taklit" notu | Yazar, testçi |

**Önizleme yerleşimi:** Önizleme varsayılan olarak **ayrı sekme**dir; `Ctrl+Shift+V` (öneri) veya üstteki "Önizleme" düğmesiyle **sağ panel olarak sabitlenebilir** (dar pencere önceliği). Grafik + inspector + önizleme aynı anda geniş ekranda görülebilir; 1366×768'de sekmeler ve katlanabilir paneller kullanılır.

### 2.3 Akış tuvali krokisi (Akış sekmesi)

```
+------------------------------------------------------------------------------------------------------+
| [Proje ▾] [Ara: "lord"]   [Tüm türler ▾]  [☑ Native] [☐ Yalnız ulaşılamayan] [☐ Değişenler]  [Sığdır] |
+------------------------------------------------------------------------------------------------------+
|  (küme modu düğmesi: [Genel bakış (kümeler)] [Tüm düğümler])     kenarlar: ── sonuç  ┄┄ koşul       |
|                                                                                                      |
|   ┌───────────────────┐        talk/reply        ┌────────────────────┐    jump_to_menu               |
|   │ DİYALOG  start   │ ─────────────────────────► │ DİYALOG lord_talk  │ ───────────────►  ┌──────────┐ |
|   │ 4 UW · 12 Native  │ ◄───────────────────────── │ 0 UW · 74 Native   │                   │ MENÜ camp│ |
|   │ ⚠ NPC ilk-eşleşme │        reply              │ (Native)           │                   └──────────┘ |
|   │ ── satır listesi  │                           └────────────────────┘                        │     |
|   └───────────────────┘                                  ┄┄┄┄┄ call_script (koşuldan)            │     |
|    [ulaşılamaz kırmızı çerçeve] [taslak noktalı] [ezik turuncu rozet]                           │     |
+------------------------------------------------------------------------------------------------------+
| Seçili: dialog:start · kaynak features/story.uw:12 · tanı: 0 hata, 1 uyarı (Native 11228 gölgeleme) |
+------------------------------------------------------------------------------------------------------+
```

- **Küme genel bakışı:** Flow panelindeki `LARGE_GRAPH = 60` eşiği (`flow/index.tsx:64`) ve küme kartı etkileşimi (tıkla aç/kapa, `:1683-1692`) korunur; proje akışında küme bilgisi backend'den gelmiyorsa düğüm türü + durum öneki (`dialog:*`, `mnu_*`, `script_*`) gruplarıyla istemcide türetilir (Flow panelindeki "arka uç yoksa türet" deseni, `flow/index.tsx:213-260, 402-416`).
- **Odak modu:** Seçili düğümün komşuları 1 veya 2 adım parlak, gerisi soluk (`flow/index.tsx:1364-1389, 1772-1785`); `Esc` odaktan çıkar (öneri).
- **Kenarlar:** `uw-flow/1` `via_condition` alanı kesikli çizgiyi belirler (`flow_json.rs:14-19`; `flow/index.tsx:1707-1721`); aynı kaynak-hedef arasında birden çok işlem varsa küme modunda sayaçla tekilleştirilir, tek düğüm modunda işlem etiketiyle ayrı çizilir. Yoğun grafikte (`>150` kenar) seçili düğüm dışı kenarlar gizlenir (mevcut davranış `dialog/index.tsx:384-392`, korunur).
- **Düğüm rozetleri:** `Native` (atlas kaynaklı), `UW` (kaynak `features/…:satır`), `Ezildi/Değişti` (Native + UW edit), `Gizli` (`when false`), `Koşullu`, `Ulaşılamaz` (`reachable == false`, `flow_json.rs:1035-1077`), `Taslak` (`stub == true`), `Tanı var` (`uw check --json`).
- **Kaynağa aç / Decompile:** Düğüm kaynağı `dosya:satır` ise tıkla editörde aç; Decompile modunda veya `store.mod` yüklüyken ikinci eylem "Decompile bloğunda aç" (eski Flow davranışı `flow/index.tsx:1599, 1693-1695`; Dialog'da kaynak `source`/`origin` gösterimi `dialog/index.tsx:717-721, 840-844`).
- **Decompile görünümü:** Çalışma alanı core proje değilse veya kullanıcı "Decompile" çipini seçerse aynı tuval `flowFromMod`/`flowDemo` belgesini okur; küme/odak/arama/Decompile bağlantısı birebir korunur. Böylece eski Flow kullanıcısı hiçbir özellik kaybetmez.

---

## 3. Kapsam tasarımları

### 3.1 Düğüm grafiği: durumlar, koşullar, sonuçlar

**Düğüm ve kenar modeli (okuma):**

| Öğe | Kaynak alanı | Kart/satırda gösterim | Kenarlar |
|---|---|---|---|
| Diyalog durumu (`dialog:<durum>`) | `uw-flow/1` `kind:"dialog"`, `lines[]` (`flow_json.rs:885-931`) + Native katalog (§4.1) | Durum adı; `UW n · Native m` satır sayısı; ilk defa görülen kaynak; uyarılar (NPC gölgeleme, ulaşılamaz, ezik satır var) | `talk`/`reply` kenarı satırın çıkış durumuna (`flow_json.rs:901-908`); satırın koşul/sonuç bloğundaki `jump_to_menu`, `call_script`, `change_screen_*` vb. kenarları (`flow_json.rs:898-911`) |
| Menü (`mnu_<ad>` / `menu_<ad>`) | `kind:"menu"`, `text`, `options[]`, `on_enter_*` (`flow_json.rs:411-468, 698-725, 750-833`) | Menü metni (kısaltılmış), seçenek sayısı, bayrak/renk özeti, arka plan mesh'i (varsa), Native/UW/ezik | Seçenek koşul/sonuç kenarları (`via_option`, `option_index`, `via_condition`); açılış bloğu kenarları (`on_enter_goes_to`) |
| Betik / ekran / görev / sahne / taslak | `kind:"script"`, `screen:…`, `presentation`, `mission_template`, `scene`, stub | Küçük kart; taslakta yalnız ad | `call_script`, `start_presentation`, `set_jump_mission`, `jump_to_scene`, `change_screen_*` (`flow_json.rs:53-56, 629-645`) |
| Kenar | `edges[]`: `from`, `to`, `op`, `via_option`, `option_index`, `via_condition` (`flow_json.rs` `edge_json`; `api.ts:708-715`) | Düz = sonuç/açılış/otomatik; kesikli = koşuldan; seçili satır/seçenek vurgulanır | — |

**Satır ayrıntısı (Diyalog sekmesi + inspector):**

```
┌ dialog:start ──────────────────────────────────────────────────────────────┐
│ Okuma sırası: yukarıdan aşağı; NPC'de İLK eşleşen satır konuşulur,        │
│ oyuncu (reply) satırlarında eşleşenlerin hepsi seçenek olur.               │
│                                                                            │
│ 1  UW  NPC  talk  start → lord_pretalk        [koşullu]  features/x.uw:12  │
│    "Ah, {player.name}, my friend! …"                                       │
│    when: is_lord(global.g_talk_troop) == 1 and relation(...) > 10          │
│    sonuç: —                                  [Düzenle] [Sil] [Kopyala]      │
│ 2  NATIVE  NPC  talk  start → lord_pretalk    module_dialogs.py:5982        │
│    "I don't believe we've met…"               [Ez / Gizle] [Kaynağı aç]     │
│ 3  UW  OYUNCU  reply  start → close_window    features/x.uw:15             │
│    "Goodbye."                                                              │
└────────────────────────────────────────────────────────────────────────────┘
```

- **Koşullar ve sonuçlar:** `uw-flow/1` her satır/seçenek için `conditional`, `condition[]` ve `does[]` **ifade dizisi** verir (`flow_json.rs:600-614, 707-724, 912-919`); inspector bunları "Koşul / Sonuç" özet listesi olarak okur (ham işlem + Türkçe kısa açıklama `text_tr`) ve **UW kaynak kodu** olarak düzenletir (`when …`, gövde `{ … }`). Düzenleme sırasında özet, kaydedilen aday metinden yeniden üretilen grafla tazelenir; kullanıcı ham işlem yazmaz.
- **Native satırlarda:** metin, koşul, gövde ve `when false` yalnız `override dialog.<durum>[n] …` kaynağına yazılır (§3.2); ekranda Native özgün metni ile UW sonucu yan yana diff olarak gösterilir. Hazırlık satırları dâhil `n` kit sırasıdır (`view.rs:572-573`; `lower/items.rs:4356-4388`); kaynak `module_dialogs.py:satır` atlastan gelir.
- **Yeni hedef durum:** Inspector'da hedef durum açılır kutusu kitten/atlastan gelen bilinen durumları + `close_window` + projede tanımlı UW hedeflerini listeler. Listede olmayan bir ad yazılırsa "yeni durum: önce bir satırın hedefi (`-> ad`) olarak doğar; yalnız `from` kalırsa kit derlemesi hata verir (`process_dialogs.py:94-106`; `docs/bilgi/anlam/diyaloglar.md:37-39`)" uyarısı çıkar.
- **Ulaşılamayan / kırık:** `unreachable` dizisi (`flow_json.rs:1069-1082`) ve `uw check --json` tanıları düğüm/satıra bağlanır; durum seçenek hedefi bulunmayan `talk`/`reply` (derleme/kite hazırlık hatası) Sorunlar'a ve satır üstüne düşer.
- **Menü seçenekleri:** Aynı özet/sonuç mantığı `options[]` üzerinde çalışır; Native seçenekte özgün metin/koşul/sonuç diff ile, UW seçenekte doğrudan form ile düzenlenir.
- **Yeni diyalog kaydı (`new dialog.<id>`):** `flow_json.rs` bunları graf düğümü yapmadığı için P0'da Akış/Diyalog listesinde "UW diyalog kaydı (ham)" kartı olarak `tableProjectRecords`/`tableSaveRecordFields` bağlantısıyla gösterilir; tipli graf düzenlemesi P1'dir.

### 3.2 Native diyaloglarına kanca

**Native katalog:** Mevcut `uw view dialogs` / `uw view dialog.<durum>` çıktısının yapılandırılmış hâli (§4.1) sağ inspector'ın "Native'i ez / kanca at" akışını besler. Kullanıcı `start`, `lord_pretalk`, `tavernkeeper_talk`, `town_dweller_talk` gibi bir Native durumu seçer; o durumun Native satırları `dialog.<durum>[0..N]` anahtarlarıyla, hazırlık satırları dahil listelenir (`view.rs:571-575`; `UW_KILAVUZU.md:734-737`). Başlangıç durumları (`start`, `party_relieved`, `prisoner_liberated`, `enemy_defeated`, `event_triggered`, …) kitten gelir (`module_dialogs.py:32-37`; `docs/bilgi/anlam/diyaloglar.md:30-36`; `process_dialogs.py:68`): yazılımda ad uydurulmaz, backend kitin listesini taşır.

**Üç kanca eylemi:**

| UI eylemi | Üretilen UW kaynağı | Ne yapar / kural | Kanıt |
|---|---|---|---|
| **Bu duruma UW satırı ekle** (NPC `talk` / oyuncu `reply`) | `talk <durum> -> <hedef> "metin" when <koşul> { <gövde> }` veya `reply …` | Kitin aynı durumdaki satırlarının **önüne** girer; aynı durumdaki UW satırları kaynak sırasını korur. `talk` konuşanı `anyone`, `reply` `anyone|plyr` olur. Gövde boş olabilir. | `lower/items.rs:433-479`; `core_build.rs:2130-2150`; `UW_KILAVUZU.md:606-619` |
| **Native satırını düzenle / ez** | `override dialog.<durum>[n] "yeni metin" when <koşul> { <gövde> }` | `n` Native satır sırası (0 tabanlı, `dialog.<durum>[n]`). Yalnız metin, yalnız koşul, yalnız gövde değiştirilebilir; `native()` yazılırsa Native gövdesi çalışmaya devam eder (sarma). | `parse.rs:2703-2728`; `lower/items.rs:3814-3990, 4356-4388`; `overrides.rs:252-263`; `override_tables.rs:77-84` |
| **Native satırını gizle** | `override dialog.<durum>[n] when false` | Satırın koşulu `(eq, 1, 0)` olur; kit tanımı gereği satır hiç aday olmaz. | `lower/items.rs:3818-3820`; `overrides.rs:262`; `docs/bilgi/anlam/menuler.md:78-79` (menü karşılığı) |

**Kritik uyarı — NPC gölgeleme:** Motor diyalog satırlarını yukarıdan aşağı tarar; oyuncu (`plyr`) satırlarında eşleşenlerin hepsi seçenek olur, NPC satırlarında **en üstteki ilk eşleşen** seçilir (`module_dialogs.py:16-18`). UW `talk` satırı `anyone` konuşanıyla Native satırlarının **önüne** girdiği için (`core_build.rs:2130-2150`; `UW_KILAVUZU.md:616-617`), yeterince dar olmayan bir koşul o durumdaki Native NPC satırlarını gölgeler. Tasarım:
- `talk` ekleme formunda kırmızı-turuncu bilgi kutusu: "Bu satır `<durum>` durumunda Native satırlarının önüne girer; koşulu tutan ilk NPC satırı bu olur."
- Satır kartında **gölgeleme sayacı**: "Bu durumda senden sonra `k` Native NPC satırı var; koşulun dar olmalı." (Native satırları salt okur listeden sayılır.)
- Önizlemede sıra görünür (§3.5); koşul boşken `talk` ekleme "koşulsuz tüm konuşmaları gölgeler" onayı ister (kaydetmeden önce).
- `reply` eklemede böyle bir gölgeleme yoktur; oyuncuya ek seçenek olur — yine de koşul önerilir.

**Yeni diyalog durumu:** P0'da "sıfırdan yeni durum düğmesi" yerine hedef alanına yeni ad yazma + kit kuralı uyarısı vardır; kullanıcı bir satırın `-> yeni_durum` hedefi ve sonraki satırın `from`u ile zincir kurar. `new dialog.<id>` ham kayıt yolu ayrıdır (§3.1).

### 3.3 Menü seçenekleri ve arka plan resmi

**Menü eylemleri → UW kaynağı:**

| UI eylemi | Üretilen UW kaynağı | Not / kural | Kanıt |
|---|---|---|---|
| **Yeni menü** | `menu <ad> { text = "…" flags = (mnf.…, text_color(#RRGGBB)) on enter { … } option <id> "…" when … { … } }` | Ad ASCII/İngilizce; metin zorunlu; `flags` isteğe bağlı (`mnf.*` + tek renk). | `parse.rs:1378-1453`; `lower/items.rs:284-431`; `menus.rs:14-97`; `UW_KILAVUZU.md:560-583` |
| **Mevcut UW menüsünde seçenek / metin / koşul / gövde düzenle** | Aynı `menu` bloğu içindeki ilgili `option` / `text` / `when` / gövde satırları; sıra değişince `option` blokları kaynak sırasına göre yeniden yazılır | Kaynak span'i tazeden okunur; hedef blok bulunamazsa yazma reddedilir. | `ast.rs:115-132, 207-232`; `dialog`'ın `talk_line_save` drift koruması deseni `commands.rs:3204-3265` |
| **Native menüye seçenek ekle (çapalı)** | `new menu.<m>.<yeni> before|after <çapa> when <koşul> { text = "…"; on pick { … } }` (örnek: `new menu.start_phase_2.uw_rich after menu.start_phase_2.town_1 …`, `examples/menu_demo/main.uw:17-31`) veya `extend menu.<m> { option … }` | Çapa yoksa sona eklenir; `before`/`after` sıralamayı belirler (`ast.rs:222-232`). Seçenek kimliği yazılırken `mno_` öneki kullanılmaz; derleyici `mno_uw_<feature>_<id>` üretir (`lower/items.rs:513-515`). | `ast.rs:124-132, 207-232`; `parse.rs:1694-1806`; `flow_json.rs:779-809`; `menus.rs:60-71` |
| **Native seçeneği değiştir** | `override menu.<m>.<o> ("metin")? (when k)? { … }` | `when false` seçeneği gizler (Native seçenek silinmez). `native()` sarması Native sonuç kodunu korur. | `lower/items.rs:3816-3820, 3845-3864`; `UW_KILAVUZU.md:690-691`; `override_menu_probe` (`UW_KILAVUZU.md:694`) |
| **Native menü başlığı / açılış kodu** | Metin: `override menu.<m> "metin"`; açılış kodu: `override menu.<m> { …; native(); … }` veya eklemek için `on menu.<m>.enter { … }` | `override menu` giriş bloğunu değiştirir → `native.lock` kilitler; `on menu.<m>.enter` sona ekler. | `lower/items.rs:2153-2186, 3840-3843`; `UW_KILAVUZU.md:690, 696-698`; `start_flow.rs:63-66` |
| **Menüyü sil** | Yok | Native menü silinmez; UW menüsü silinirse `slots.lock` `[new_menus]` kaydı yer tutucu olarak kalır (`slots.lock` ilkesi, `UW_KILAVUZU.md:637` benzeri). Silme yalnız açık onay + yedek ile; P0'da "sil" Native'de gizleme, UW'de arşiv/bağlantı kaldırma olarak sunulur. | `KARARNAMELER.md` "Madde 2: ID'li tablolarda Native girdisi silinmez"; `slots.lock` |
| **Arka plan resmi** | Yeni/UW menüde `on enter { game.background_mesh = mesh.<ad> }` satırı; Native menüde `on menu.<m>.enter { game.background_mesh = mesh.<ad> }` ekleme | Gerçek arka planı çizen işlem `set_background_mesh`'tir (`game.background_mesh`); `mesh_name` alanı kitçe kullanılmıyor (`"none"`) — UI'da "Gelişmiş" altında, varsayılan `none`, uyarılı. | `kit-meta/easy/ops.json:11116-11130`; `examples/alex/features/map_locations.uw:8-10`; `docs/CHECKUP.md:29-36`; `module_game_menus.py:21, 3003` |
| **Bayraklar / metin rengi** | `flags = (mnf.<ad>, …, text_color(#RRGGBB))` | Bayraklar: `mnf.join_battle`, `mnf.auto_enter`, `mnf.enable_hot_keys`, `mnf.disable_all_keys`, `mnf.scale_picture` (`header_game_menus.py:14-18`); renk `menu_text_color` üst 32 bit (`:20-21`). Studio kolay adları UI'da gösterir, bilinmeyen bayrak/renk derleme hatasıdır. | `lower/items.rs:294-365`; `menus.rs:74-87` |

**Arka plan seçici ayrıntıları:**
- **Değer tespiti:** Menünün `on_enter_does` işlem dizisinde `set_background_mesh` (veya düşük seviye `game.background_mesh`) taranır; birden çok koşullu atama varsa (Native'de örnekler `module_game_menus.py:3893-3931` çete türüne göre koşullu arka planlar) "koşullu arka planlar; tek mesh yazmak hepsini ezer" uyarısı çıkar ve varsayılan değiştirilmez. Bulunamazsa "Native / tanımsız" gösterilir.
- **Mesh seçici:** Kit mesh listesi (`mesh.*`, ör. `mesh.pic_camp`, `mesh.pic_cattle`) atlastan gelir; seçilen mesh için `mesh.pic_camp` gibi referans yazılır. `set_background_mesh` işlemi bir mesh kaynağı bekler (`kit-meta/anlam/islemler/ops-05.json` `set_background_mesh` kaydı: `mesh_id`); kitin hangi mesh'lerinin gerçekten arka plan resmi olduğu oyun görüntüsü olmadan **doğrulanamaz** — listede tüm mesh'ler aranabilir, yanlış mesh'te oyun `get_object failed for mesh: …` uyarısı basar (`docs/CHECKUP.md:29-36` deneyi), Studio da seçili mesh BRF'de bulunamazsa kaydetmeden önce "bu mesh projede/kit atlasta çözülemedi" uyarısı verir.
- **Önizleme resmi:** Studio'nun mevcut BRF/DDS→PNG yolu (`parseBrfSummary`/`parseBrfMesh`, `convertImageToPngDataUrl`; `genel_yapi.md:65`; `model3d/index.tsx:545`) ile mesh'in dokusu çözülebilirse önizleme arka planında gösterilir; çözülemezse koyu yer tutucu + mesh adı + "bulunamadı" rozeti.
- **`mesh_name` farkı:** UI "Gelişmiş → kayıt `mesh_name` alanı" olarak ayrı ve varsayılan kapalı sunar; açıklama: "Kit bu alanı kullanmıyor; `none` olmalı. Arka plan için Arka Plan seçicisini kullanın." (`module_game_menus.py:21`; `menus.toml:41-45`).

### 3.4 Akış görselleştirme

- **Tek tuval, iki kaynak:** `Proje` modu `uw graph --project --json` (`graph_flow_json`), `Decompile` modu `flowFromMod`/`flowDemo` (`commands.rs:213-226`). Çalışma alanı core proje ise varsayılan Proje; değilse ve `store.mod` yüklüyse Decompile. İki mod arasında düğüm kimlikleri (`dialog:<durum>`, `mnu_<ad>`, `script_…`, `screen:…`) ortak olduğundan seçim ve arama çubuğu aynı kalır (`flow_json.rs:616-625, 698-704, 885-931`).
- **Flow panelinden taşınan özellik listesi (parite kapısı):** (1) küme genel bakışı + eşik 60, (2) kümeyi aç/kapa + başlık kartı, (3) komşuya odak + 1/2 adım + tümünü göster, (4) Türkçe küçük harf duyarlı arama + ilk eşleşmeye git, (5) sığdır, (6) kesikli koşul kenarı açıklaması, (7) sürüklenen konumları oturum boyunca koruma, (8) düğüm çift tık / inspector "Decompile bloğunda aç" (`flow/index.tsx:64, 1364-1405, 1551-1595, 1611-1635, 1683-1721, 1772-1795`). Bu liste S11 kabulündedir; parite tamamlanmadan eski `flow` kaydı kaldırılmaz.
- **Dialog panelinden taşınanlar:** tür çipleri + arama + kenar aç/gizle + yenile (`dialog/index.tsx:520-579`), sol düğüm listesi (şimdilik 250 sınırı → sanallaştırma veya arama ile), sağ detay formu (`:603-956`), ulaşılamayan uyarısı (`:709-713`), kaynak/`origin` gösterimi (`:717-721`), düğüm tıklayınca hedefe fitView (`:483-491`), ağır grafikte kenar seyreltme (`:384-392`).
- **Yeni ayırt ediciler:** Native/UW/değişen/taslak/ulaşılamaz filtreleri ve rozetleri (§3.1); düğüm türü simgeleri (diyalog, menü, betik, ekran); Diyalog sekmesindeki seçimle çift yönlü senkron (tuvalde seçili durum → Diyalog listesinde seçili; tersi de).
- **Performans:** Native menülerin tamamı zaten `flow(atlas)` içinde düğümdür (`flow_json.rs:416-468`); Native diyalog durumları ise grafa **toplu eklenmez** — arama/seçimle veya "Native diyalogları göster" filtresiyle istek üzerine eklenir (katalog ayrı, §4.1). Görünmeyen düğümler `onlyRenderVisibleElements` ile çizilir (`dialog/index.tsx:658`; `flow/index.tsx:1678`).

### 3.5 Önizleme (oyun içi görünüm taklidi)

**Konum:** Önizleme sekmesi; sağ panelde sabitlenebilir. Seçili düğüm/satır/menü değişince otomatik güncellenir, kaydedilmemiş form taslağı da "taslak" rozetiyle önizlenir (kaynak metne yazılmadan). Başlıkta her zaman **"Önizleme — taklit; koşullar değerlendirilmedi"** ve `uw_sim` bağlı değilse "statik" etiketi bulunur.

**Ortak çerçeve (16:9 koyu alan, Studio jetonları):**

```
+--------------------------------------------------------------------------------+
| Önizleme · [Menü: camp ▾] / [Durum: dialog:start ▾]      [☑ Koşulları yok say] |
+--------------------------------------------------------------------------------+
|                                                                                |
|   (arka plan katmanı: mesh çözüldüyse doku; değilse koyu yer tutucu + mesh adı)|
|                                                                                |
|                  "You make camp. Night falls."        ← menü metni / ^ satır  |
|                                                                                |
|                    > Camp options                    ← seçenek 1 (koşullu)    |
|                    > Leave area                      ← seçenek 2             |
|                                                                                |
|   [bayrak rozetleri: mnf_scale_picture · yazı rengi #000000]                   |
+--------------------------------------------------------------------------------+
| Dosya: features/x.uw:10 · Kaynak: UW menü · Tanı: 0 hata                      |
+--------------------------------------------------------------------------------+
```

```
+--------------------------------------------------------------------------------+
| Önizleme · Durum: dialog:start             Sıra: UW satırları → Native satırları|
+--------------------------------------------------------------------------------+
|  KARŞI TARAF (talk)                                       candidate #1 (UW)     |
|  "Ah, {player.name}, my friend! It is good to see you."   [koşullu ✓ varsayıldı]|
|                                                                                |
|  ─ cevap seçenekleri (reply) ─                                                 |
|  ▸ "Goodbye."                                             (close_window)        |
|  ▸ "What news from the roads?"                             (→ lord_pretalk)     |
|                                                                                |
|  Sıradaki adaylar:  • [NATIVE] "I don't believe we've met…"  (bu satır gölgelendi)|
|  [Devam ▸]     (kapanışta: "Konuşma biter — close_window")                       |
+--------------------------------------------------------------------------------+
```

**Veri ve davranış:**
- **Menü önizlemesi:** Metin `menu.text`; `^` yeni satır olarak çizilir (kit yorumu yok, `menuler.md:98-99` → `^` işareti ipucunda "satır sonu varsayımı" diye işaretlenir). `{sN}`/`{regN}`/`{…}` delikleri **çözülmez**; renkli jeton (`[s10]`, `[reg4]`) olarak gösterilir, altta "metin delikleri" listesi ve hesaplayan işlem özeti (`on enter` / seçenek koşulu) bulunur. Seçenekler sırayla listelenir; `conditional` olanlar "koşullu" rozeti taşır. Seçenek tıklanınca graph üzerinde `goes_to` hedefi varsa önizleme o düğüme geçer (statik gezinme; gerçek işlem çalıştırma değildir; "statik: işlemler çalıştırılmaz" notu kalır).
- **Diyalog önizlemesi:** Durumun aday satırları gerçek sırayla düzenlenir: UW `talk`/`reply` satırları önce (kaynak sırası), Native satırları sonra (`core_build.rs:2130-2150`). NPC (`talk`) satırlarında motorun ilk-eşleşen kuralı nedeniyle "aday #1, #2…" listesi ve hangi Native satırın gölgelendiği; oyuncu (`reply`) satırlarında seçenek listesi gösterilir. Konuşan etiketi: `talk` için "Karşı taraf", `reply` için "Oyuncu"; Native satırda atlastaki konuşan bayrağından (`anyone`, `party_tpl`, `plyr`, troop) türetilir (`header_dialogs.py:15-30`; `dialogs.toml:10-22`); troop adı atlasta varsa gösterilir, yoksa "Native konuşan: <değer>" yazılır — **ad uydurulmaz**.
- **Koşul varsayımı:** Statik önizleme koşul çalıştırmaz. Inspector'daki "Koşul varsayımları" listesinden her koşul satırı için `Doğru varsay / Yanlış varsay / Değerlendirilmedi` seçilir; varsayım yalnız önizleme durumunu değiştirir, kaynağa yazılmaz ve "kullanıcı varsayımı" etiketiyle görünür. Bu, yazarın dalları görmesini sağlarken motor doğruluğu iddiası taşımaz.
- **Bağlantı hedefiyle gezinme:** `talk`/`reply` seçilince hedef durum (`dialog:<hedef>`) önizlemesine geçer; `close_window` → "Konuşma biter (`close_window`)" kartı (`process_dialogs.py:68`; `docs/bilgi/anlam/diyaloglar.md:81-85`). Menü seçeneği `jump_to_menu`/`screen.*` hedefi varsa grafik seçimiyle eşlenir; diğer işlemler yalnız sonuç özeti olarak listelenir.
- **Arka plan resmi:** Menüde §3.3'teki mesh seçimi; diyalogda **arka plan alanı yoktur** (`dialogs.toml:15-56` yalnız 7 alan) → nötr koyu yarı saydam zemin + "diyalog arka planı taklit" etiketi. Gerçek diyalog ekranı arka planı/sunumu oyun deneyiyle doğrulanmadan iddia edilmez.
- **Yazı tipi/ölçü:** Studio'nun gömülü Inter/Cascadia fontları kullanılır (`UW_STUDIO_TEMEL.md:55`); Warband yazı tipi/kutusu birebir değildir, "taklit" etiketi bunu söyler. Kalibrasyon (oyun ekran görüntüsüyle ölçü) istenirse CHECKUP maddesi olur; bu belgede ölçü iddiası yoktur.
- **Gelecek (bu görevin dışı):** `uw_sim`'e diyalog durum makinesi + menü koşul değerlendirme eklenince "Adım adım dene" düğmesi gerçek değişkenlerle çalışabilir; bugün bu düğme **yoktur** ve pasif "yakında: uw_sim diyalog desteği gerekli" ipucuyla gösterilir (mevcut `uw_sim` yalnız menü ekranı işaretini tutar, `crates/uw_sim/src/lib.rs:667-679`).

### 3.6 Kısayollar ve erişilebilirlik (öneri)

Mevcut küresel kısayollar korunur: `Ctrl+K` / `Ctrl+Shift+P` palet, `Ctrl+B` kenar çubuğu, `Ctrl+Shift+F` Referanslar, `Ctrl+Shift+B` derle, `Ctrl+S` Monaco kaydet, `F12` Monaco tanıma git, `Ctrl+Shift+O` anahat, `Esc` fotoğraftan koda (`App.tsx:420-449`; `genel_yapi.md:197-215`). Hikâye Atölyesi'ne **öneri** kısayollar (metin girdisi odaktayken çalışmaz; girdiler `onKeyDown` ile yutulur ve panel içi dinleyici metin alanlarında erken döner):

| Kısayol | İş | Not |
|---|---|---|
| `Ctrl+F` | Tuvalde/durum listesinde düğüm, satır, seçenek metni ara | Monaco dışında panel içi; arama kutusuna odaklanır |
| `F5` | Önizlemeyi tazele (seçili düğüm/taslakla) | Derleme/oyun başlatma değildir; yalnız Studio içi yeniden çizim |
| `Ctrl+Enter` | Inspector'daki satır/seçenek/menü formunu kaydet | Form içindeyken; kaydetme yolu `Kaydet` düğmesiyle aynı |
| `Esc` | Önizleme tam ekranını kapat / odak modundan çık / düzenlemeyi iptal et | Mevcut `Esc` davranışıyla çakışmazsa; form taslağı varsa "Vazgeç" onayı |
| `Delete` | Seçili **UW** satır/seçeneği sil (onay + yedek); Native'de yalnız "Gizle" önerilir | Native düğümde silme yok; girdi odaklıyken çalışmaz |
| `Ctrl+D` | Seçili UW satırını/seçeneğini çoğalt (taslak) | Kaydetmeden önce formda açılır |
| `Alt+↑` / `Alt+↓` | Seçili UW satırını/seçeneğini okuma sırasında yukarı/aşağı taşı | Native seçenekte çapa `before`/`after` seçimi önerir; sıra uyarısı çıkar |
| `Ctrl+0` | Tuvali sığdır (fitView) | Flow panelindeki "Sığdır" düğmesinin karşılığı |
| `1` / `2` | Odak derinliği 1 / 2 adım | Tuval odaklıyken; Flow panelindeki düğme eşdeğeri |
| `Ctrl+Shift+V` | Önizlemeyi sağ panel olarak aç/kapa | Sekme değiştirmeden yazar–önizleme yan yana |

**Erişilebilirlik:** Tüm düğme/çipler `aria-pressed`/`aria-label` taşır (mevcut `uw-pill` deseni `dialog/index.tsx:546-548`); sol liste ve tuval klavyeyle gezilebilir (`Enter`/`Space` seçim, akış düğümlerinde `onSelectionChange` ile detay güncelleme deseni `flow/index.tsx:1697-1701`); odak halkası görünür; grafik bilgisinin tamamı sağ inspector ve sekmeli listelerde metin olarak da bulunur (renk tek başına bilgi taşımaz: "koşullu", "ulaşılamaz", "Native/UW" etiketleri yazıyla vardır); Studio'nun üç temasında (`index.css` değişkenleri) kontrast korunur.

---

## 4. Veri modeli

### 4.1 Okuma modeli (S11'de genişletilecek)

**A) Proje akış belgesi — `uw-flow/1`, yalnız alan ekleme** (`uw-flow-1.schema.json:5`: alanlar yalnız eklenir, ad değişmez/silinmez). Mevcut alanlar korunur; öneri alanlar yorumdaki `öneri:` işaretiyle belirtilir:

```jsonc
// node (özet) — mevcut: id, kind, index, text, source, stub, core, reachable,
//                   on_enter_goes_to, on_enter_does, options, lines
{
  "id": "dialog:start", "kind": "dialog", "text": "", "source": "features/story.uw:12",
  "stub": false, "core": true, "reachable": true,
  "origin": "features/story.uw:12",           // öneri: ilk/kaynak tanım (düğüm için)
  "native": false, "edited": true,            // öneri: Native taban / UW değişikliği var
  "flags": { "mnf": ["mnf_scale_picture"], "text_color": "#000000" }, // öneri (menü)
  "background_mesh": "mesh_pic_camp",         // öneri: set_background_mesh'ten çözülmüş
  "diagnostics": [{ "code": "W0xxx", "line": 12, "message": "…" }],   // öneri: uw check özeti
  "lines": [{
    "index": 0, "id": "dlga_start_0", "player": false,
    "from": "start", "to": "lord_pretalk", "text": "…",
    "conditional": true,
    "condition": [{ "op": "is_lord", "args": ["global.g_talk_troop"], "not": false, "or_next": false, "text_tr": "…" }],
    "does": [],
    "origin": "features/story.uw:12",         // mevcut (core_build DialogLine.origin)
    "kind": "uw",                             // öneri: "uw" | "native" | "override"
    "native_index": null, "editable": true   // öneri: override için dialog.<state>[n]
  }],
  "options": [{
    "index": 0, "id": "mno_town_1", "text": "…", "conditional": false,
    "goes_to": [{ "op": "jump_to_menu", "to": "mnu_town" }],
    "condition": [], "does": [],
    "origin": "module_game_menus.py:9900",     // öneri: Native/UW kaynağı
    "kind": "native", "place": { "kind": "end" } // öneri: "native" | "uw" | "override"; çapa
  }]
}
```

- **Neden `origin`/`kind` gerçekten gerekli:** Bugün `uw-flow/1` `lines[].origin` ve `from/to/player` taşır (`flow_json.rs:912-919`), fakat `options[]` içinde kaynak/konum yoktur (`flow_json.rs:707-724`; `api.ts:681-690`). Menü seçeneğini güvenli düzenlemek için hangi `.uw` satırından geldiği veya Native'de hangi seçenek olduğu (`menu.<m>.<o>`) bilinmelidir. `menu` düğümünde `mnu_<ad>` kimliği Native adı (`mnu_camp` → `camp`) ile eşlenir (`flow_json.rs:616-625, 698-704, 751-752`).
- **Deterministik sıra:** `lines[]` ve `options[]` gerçek motor sırasıdır (`flow_json.rs:879-931, 755-761, 789-808`); UI bu sırayı değiştirmez, yalnız gösterir; sıralama değişikliği kaynak yazımıyla yapılır.
- **Değişiklik tespiti:** `kind`/`native`/`edited` alanları `native_edits` ve `new_records` ile karşılaştırılarak `uw_cli` tarafında hesaplanır; UI tahmin etmez.
- **`uw check --json` tanıları:** `file`, `line`, `column`, `end_line`, `end_column`, `severity`, `code`, `message`, `help` (`check.rs:13-15, 190-205`); aynı dosya:satır düğüm/satıra bağlanır. Büyük projede her tuval yenilemesinde `uw check` çağrılmaz; kaydetme sonrası ve "Yenile"de çağrılır.

**B) Native diyalog kataloğu (yeni, yalnız okuma):** `uw view dialogs`'ın yapılandırılmış hâli. Öneri: yeni Tauri komutu `story_native_dialogs(root, state?)` ya da `graph_flow_json`'a ek `native_dialogs` bölümü (tembel yükleme). Şekil:

```jsonc
{
  "states": [{
    "state": "start", "line_count": 123, "is_initial": true, // kit listesi (process_dialogs.py:68)
    "lines": [{
      "native_index": 0, "key": "dialog.start[0]",
      "speaker": { "flags": ["anyone"], "troop": null },      // dialogs.toml:10-22
      "text": "…", "to": "lord_pretalk",
      "condition": [/* statements */], "does": [/* statements */],
      "source": "module_dialogs.py:5982"
    }]
  }]
}
```

- Durumlar ve satır sayıları `dialogs` tablosundan kitten çıkarılır (`view.rs:553-569`; `dialogs.toml:15-56`); işlem blokları mevcut `statements()` yardımcısıyla ifade dizisine çözülür (`flow_json.rs:599-614`); hazırlık satırları da listelenir ve 0'dan sayılır (`view.rs:571-573`). Native `override` hedefleri `dialog.<durum>[n]` tam olarak bu katalogla doğrulanır.
- **Grafa toplu girmez:** katalog ayrı gelir; Akış tuvali Native diyalog durumlarını yalnız istek üzerine (arama/filtre) düğüm olarak ekler. Böylece mevcut `flow_json` belgesi küçük kalır ve Decompile modu etkilenmez.

**C) Grafik istek/yanıt sözleşmesi:** Mevcut `graph_flow_json(root)` (`workspace_tools.rs:566-608`) korunur; geçici dosya + `uw graph --project --json` çağrısıyla aynı kalır. Yeni `story_native_dialogs` ve yazma komutları `lib.rs` `generate_handler!` listesine eklenir (bugün 61 komut; `lib.rs:52-114`).

### 4.2 Yazma modeli — `StoryEdit` (öneri)

Tek bir genel komut `story_apply(root, edits: StoryEdit[], expected?: ExpectedFileState)` düşünülür; eski `talk_line_save` geçiş süresince korunur, UI geçince kaldırılabilir (komut listesinde geriye uyumluluk notu). Her düzenleme ya `origin` (dosya + satır + beklenen tür) ya da yeni öğe için hedef dosya + çapa taşır; backend tazeden okur, span doğrular, aday metni üretir, doğrular ve atomik yazar.

```ts
type StoryEdit =
  | { kind: "dialog.add_line"; file: string; from: string; to: string; player: boolean;
      text: string; when?: string; body?: string; afterOrigin?: string }        // talk/reply; sıra: kaynak sırası
  | { kind: "dialog.edit_line"; origin: Origin; text?: string; to?: string;
      when?: string | null; body?: string }                                     // mevcut UW satırı
  | { kind: "dialog.delete_line"; origin: Origin; expected: { from: string; to: string; player: boolean } }
  | { kind: "dialog.override_native"; file: string; state: string; index: number;
      mode: "edit" | "disable" | "wrap"; text?: string; when?: string | null;
      body?: string }                                                           // override dialog.<state>[n] …
  | { kind: "menu.create"; file: string; name: string; text: string;
      flags?: string[]; textColor?: string; backgroundMesh?: string;
      options?: MenuOptionDraft[] }
  | { kind: "menu.edit_text"; target: MenuTarget; text: string }                // menu / override menu.<m>
  | { kind: "menu.edit_flags"; target: MenuTarget; flags: string[]; textColor?: string }
  | { kind: "menu.set_background"; target: MenuTarget; mesh: string | null }    // on enter / on menu.<m>.enter
  | { kind: "menu.add_option"; target: MenuTarget; optionId: string; text: string;
      when?: string; body?: string; place?: { kind: "before" | "after"; anchor: string } }
  | { kind: "menu.edit_option"; origin: Origin; text?: string; when?: string | null;
      body?: string; place?: { kind: "before" | "after"; anchor: string } }
  | { kind: "menu.delete_option"; origin: Origin; expected: { menu: string; optionId: string } }
  | { kind: "menu.override_native_option"; file: string; menu: string; optionId: string;
      mode: "edit" | "disable" | "wrap"; text?: string; when?: string | null; body?: string }
  | { kind: "menu.set_enter"; target: MenuTarget; mode: "append" | "replace" | "wrap"; body: string };

type Origin = { file: string; line: number; text?: string; from?: string; to?: string }; // bayat satır koruması
type MenuTarget = { scope: "project"; origin: Origin } | { scope: "native"; menu: string }; // UW menüsü | Native menü
```

**Yazma kuralları (S11 kabulü):**

| Kural | Ayrıntı | Dayanak |
|---|---|---|
| Kapsam | Yalnız çalışma alanı kökü altındaki `.uw` dosyaları; kök dışı/sembolik kaçış/`records/`/decompile çıktısı/kit yazılamaz | `table_records.rs:994-1004` (`genel_yapi.md:112`); `commands.rs:3173-3191` |
| Bayat satır / çakışma | UI'nin gördüğü dosyanın `mtime` + içerik özeti (`sha256`) `expected` içinde gelir; diskte değişmişse veya `origin` satırı beklenen `talk`/`reply`/`menu`/`override` değilse **hiçbir dosya yazılmadan** hata | `talk_line_save_inner` ilkesi (`commands.rs:3204-3226`); dış değişiklik koruyucusu |
| Önizleme + doğrulama | Backend aday metni yeniden ayrıştırır (`uw_core::parse`) ve projeyi düşürür/doğrular (`lower_project` + gerekirse `uw check --json` hızlı mod); yeni hata/uyarı varsa yazmaz, tanıları satır/sütunla döndürür | `commands.rs:3253-3263`; `flow_json.rs:527-539` |
| Atomik yazma + yedek | Her dosya için: tazeden oku → aday üret → geçici dosya (`sync_all`) → mevcut dosyanın dönüşen yedeği (`.be/` veya geri dönüşüm/backups klasörü; yol önerisi) → atomik ad değişimi. Hata olursa yarım dosya silinir; yedekten geri alma denenir. | `AGENTS.md` Kural 1; `core_build_scenes.rs:263-277` atomik deseni; S11'de yol/geri alma testi zorunlu |
| Çoklu dosya | Tek kayıt birden çok dosyaya düzenleme yazacaksa (ör. `talk` satırı + yeni menü ayrı dosyada) önce tüm adaylar üretilip doğrulanır, sonra sırayla yazılır; ikinci yazma başarısızsa birinci geri alınır (journal/yedek) ve kullanıcıya açık hata verilir. P0 tek dosya tek düzenleme önerir; çok dosya P1'de bu sözleşmeyle açılır. | Veri kaybı kuralı |
| Native güvenliği | Native satır/seçenek silinmez; `when false` yazılır. Aynı Native hedef için ikinci `override` yazılmaz; mevcut UW `override` bildirimi `native_edits`/kaynak tanımından bulunup güncellenir; bulunamazsa "zaten tanımlı" hatası. | `KARARNAMELER.md` "Meclis kuralları" madde 2; `lower/items.rs:3865-3879, 4356-4388`; `overrides.rs` |
| Yorum/çeviri uyarısı | Bir duruma satır ekleme/silme/sıralama, kitin `dlga_<giriş>:<çıkış>.<N>` kimliklerinin `.N` sırasını kaydırabilir → mevcut çeviri dosyaları yanlış satıra yapışabilir. Onay uyarısı + Çeviri paneliyle eşleşme kontrolü (S12/S13 işi) önerilir. | `docs/bilgi/diyaloglar-ve-ceviri.md:4-7, 11` |
| Eski `talk_line_save` | Metin düzenleme yolunun testleri (`commands.rs:3645-3705`) yeni komuta taşınır/uyum için tutulur; yeni UI satır metnini `dialog.edit_line` ile yazar. `dialog` başlığındaki bayat `table_save_record_fields` yorumu düzeltilir. | `genel_yapi.md:59` |

### 4.3 UI durum modeli (öneri)

- **Seçim:** `selection = { tab: "dialog" | "menu" | "flow" | "preview"; nodeId: string | null; lineKey: string | null; optionKey: string | null; previewMode: "menu" | "dialog" }`; sekmeler arası seçim senkronu tek store dilimi/kanal üzerinden (panel, başka panele doğrudan dokunmaz).
- **Taslaklar:** `drafts: Map<draftId, { edit: StoryEdit; baseHash: string; status: "clean" | "dirty" | "saving" | "error" }>`; sekme/kayıt değişiminde terk uyarısı; kaydedilmemiş taslak varsa panel kapanışında engel (`tables` çıkış koruyucusu deseni, `genel_yapi.md:73`). Geri al/yinele geçici olarak taslak yığınıyla sınırlıdır; küresel geri al/yinele S28 altyapısına devredilir.
- **Önizleme durumu:** `previewAssumptions: Map<conditionKey, true | false>` (yalnız oturum içi, kaynağa yazılmaz); seçili düğüm değişince sıfırlanır veya kullanıcı sabitleyebilir.
- **Kalıcılık:** açık sekme, filtre, önizleme sağ panel açık/kapalı durumu `localStorage` (mevcut dockview düzen anahtarına dokunmadan); kaynak veri asla localStorage'a yazılmaz.

### 4.4 Dil/derleyici tarafında eksik kalanlar (S11 kapsamı)

| Konu | Durum | Karar önerisi |
|---|---|---|
| `uw-flow/1` ek alanları (`origin`/`kind`/`flags`/`background_mesh`) | Yok | `uw_cli/src/flow_json.rs` içinde additive alanlar; mevcut testler (`flow_json.rs` testleri, `uw-flow-1` şema kuralı) alan eklemeyi kabul eder. |
| Native diyalog kataloğu JSON | Yok (yalnız metin `uw view`) | `view.rs` verisini paylaşan yapılandırılmış çıkış / Tauri komutu (`story_native_dialogs`); CLI `uw view dialogs` çıktısı değişmez. |
| `talk`/`reply` ve `override dialog.<state>[n]` derleyici doğrulaması | Var (lower + kit derlemesi) | Değişiklik gerekmez; bilinmeyen durum adında kit hatası `process_dialogs.py:94-106`; UI önceden uyarır. |
| `new dialog.<id>` kayıtlarının graf düğümü olması | Yok | P0'da ham kayıt kartı + Tablo Editörü bağlantısı; tipli düzenleme P1. |
| Önizleme koşul/komut yürütme | Yok | Statik önizleme + kullanıcı varsayımları; gerçek yürütme `uw_sim` diyalog/menü desteği sonrası (ayrı iş). |

---

## 5. Geçiş planı

| Aşama | İş | Kabul / test | Eski panel kullanıcısı ne görür |
|---|---|---|---|
| **0 — Onay (bu belge)** | Sahibi/Claude tasarımı onaylar veya düzeltir | Bu belge; `docs_map` yeşil | Değişiklik yok |
| **1 — Okuma modeli (Rust)** | `flow_json.rs` additive alanlar: düğüm/satır/seçenek `origin`, `kind`, Native/ezik/değişik; menü `flags`/`background_mesh`; `story_native_dialogs` JSON kataloğu; `uw check --json` tanı eşleme yardımcı verisi | Hedefli: `cargo test -p uw_cli flow_json` + yeni testler (temp proje); `cargo test -p uw_cli view_dialog`; `uw graph --project --json` mevcut alanları değişmemiş (golden/şema) | Diyalog paneli aynı; Flow aynı |
| **2 — Yazma katmanı (Rust)** | `StoryEdit` span tabanlı kaynak yaması + aday parse/lower doğrulama + atomik yazma + yedek + dış değişiklik koruması; `story_apply` komutu; `talk_line_save` uyumu | Hedefli `cargo test -p uw-studio story_...` (temp proje): her edit türü yuvarlak yazma→okuma, bayat satır reddi, dış değişiklik reddi, Native silme yok, yedekten geri alma, çoklu dosya rollback | Diyalog metin düzenleme çalışmaya devam eder |
| **3 — Kabuk birleşmesi (Studio)** | Yeni `Hikâye Atölyesi` paneli (`studio/src/panels/story/*` öneri): Diyalog + Menü + Akış + Önizleme sekmeleri; `dialog` eski PanelKind'ı bu bileşene yönlenir (kayıtlı dockview düzenleri çalışmaya devam eder); `flow` paneli özellikleri Akış sekmesine taşınır, parite listesi (§3.4) geçince eski panel emekli edilir; Decompile modu korunur | `npx tsc --noEmit`; Studio'da (gerçek Tauri penceresi, S11 sonu) açılış/kayıt/geri açma dumanı | **Diyalog Grafı** → Hikâye Atölyesi/Diyalog: graf + mevcut metin düzenleme + yeni sekmeler; **Flow** → Hikâye Atölyesi/Akış: küme, odak, arama, Decompile bağlantısı aynı; Decompile modu çipi ile eski görünüm |
| **4 — Tam düzenleme** | Satır/seçenek ekle-sil-sırala, `when`/gövde/`to` formu, Native satır ez/gizle/sarmala, menü başlığı/bayrak/renk/seçenek/arka plan editörü, yeni menü sihirbazı | `npx tsc --noEmit`; Rust hedefli testler; temp projede `uw check` yeşil; `examples/menu_demo` ve `examples/alex` benzeri örneklerde okuma/yazma kabul testi (S11'de kod örnek dosyaları değiştirilmez; temp kopyada) | Menü paneli ilk kez yazabilir; Diyalog'da tüm satır alanları düzenlenir |
| **5 — Önizleme + cila** | Statik menü/diyalog önizlemesi, koşul varsayımları, delik jetonları, arka plan mesh dokusu (varsa), kısayollar, erişilebilirlik, boş/hata durumları | `npx tsc --noEmit`; önizleme birim/manuel kontrol listesi; kısa klavye testi | Önizleme sekmesi gelir; "taklit / koşullar değerlendirilmedi" etiketi görünür |
| **6 — Oyunda kanıt (CHECKUP)** | Sahibi 2 dakikalık tek adım deneyler: (a) Studio'da `start` durumuna koşullu `reply` ekle → derle → oyunda yeni seçenek görünsün; (b) bir Native seçeneği `when false` yap → oyunda kaybolsun; (c) yeni/UW menüye arka plan mesh'i yaz → resim görünsün (ör. `mesh.pic_camp`; `docs/CHECKUP.md:34-36` kanıtı) | Sonuçlar `docs/CHECKUP.md` kuyruğuna; motor davranışına dayanan her iddia sonuç gelene dek `[DENEY GEREK]` | — |

**Bağımlılık notu:** S11 (yapım) için S02 (yerleşim) ve S04 (komut paleti/kısayol omurgası) kararları yönlendiricidir; S11 kendi içinde çalışır bir panel sunmalıdır. S12/S13 (çeviri) ile `.N` anahtar kayması uyarısı ortak iş olarak ele alınır. S28 (küresel geri al/yinele) gelince yerel taslak yığını ona bağlanır. Bu belge kod yazmaz; S11 ayrı görevdir.

---

## 6. Riskler ve açık noktalar

| Risk | Kanıt / neden | Önlem / karar |
|---|---|---|
| **NPC `talk` satırı Native satırları gölgeler** | Tarama yukarıdan aşağı; NPC'de ilk eşleşen kazanır (`module_dialogs.py:16-18`). UW satırları Native'in önüne girer ve `anyone` konuşanıyla eklenir (`core_build.rs:2130-2150`; `UW_KILAVUZU.md:616-617`). | UI'da gölgeleme sayacı + koşulsuz `talk` eklemede onay; önizlemede aday sırası; `reply` teşvik edilir. |
| **Çeviri anahtarlarının `.N` sırası kayması** | `dlga_<giriş>:<çıkış>.<N>` sıraya bağlıdır; sıra değişince çeviri yanlış satıra yapışır (`docs/bilgi/diyaloglar-ve-ceviri.md:4-7, 11`). | Satır ekle/sil/sıralamada açık uyarı; yedek; Çeviri paneli/CSV kontrolü S12-S13 ile. |
| **`override dialog.<durum>[n]` indeks kırılganlığı** | `n` kitin Native satır sırasıdır (hazırlık satırları dahil, `view.rs:572-573`); kit sürümü/başka mod sırayı değiştirebilir; derleyici aralık/hedef dışı hatayı verir (`lower/items.rs:4356-4388`). | UI katalogdan `dialog.<durum>[n]` seçtirir, serbest `n` yazdırmaz; özgün metin diff'i; kit değişince yeniden doğrulama (`uw check`). |
| **Satır bazlı metin değiştirme kırılganlığı (mevcut `talk_line_save`)** | Yalnız ilk tırnaklı metni değiştirir; satır kaymışsa reddeder (`commands.rs:3204-3250`). Tam yazma için satır değiştirme yetmez. | S11'de span tabanlı `StoryEdit` + aday parse/lower + atomik yazma + yedek; eski komut uyumu; drift testleri. |
| **Çoklu dosya yazımında yarım kalma** | Tek `story_apply` birden çok dosyaya yazarsa disk hatası yarım bırakabilir. | P0 tek dosya; çok dosyada önce tüm adayları doğrula, yedek + journal + rollback; test. |
| **`new dialog` kaydı tipli değil / grafta yok** | `conditions_block`/`consequences_block` raw (`dialogs.toml:29-47`); `flow_json` `new_records` diyalog düğümü üretmez (`flow_json.rs:835-931`). | P0: salt okur kart + "Tablo Editörü'nde aç"; tipli destek P1 (ayrı tasarım). Kullanıcıya sınır açıkça yazılır. |
| **Native menü arka planını ezme** | `on menu.<m>.enter` açılış kodu sonuna eklenir (`lower/items.rs:2153-2186`); Native menüde koşullu arka planlar var (`module_game_menus.py:3893-3931`). | Birden çok/koşullu arka plan tespitinde uyarı ve varsayılan değiştirmeme; "bilinçli ez" onayı; `override menu.<m>` kullanımı `native.lock` kilidine yol açar (`UW_KILAVUZU.md:696-698`). |
| **`mesh_name` alanıyla arka plan sanma** | Kit "Not currently used, must be none" der (`module_game_menus.py:21`); gerçek arka plan `game.background_mesh` (`CHECKUP.md:34-36`). | UI arka planı yalnız `game.background_mesh`'e yazar; `mesh_name` gelişmiş/uyarılı, varsayılan `none`. |
| **Önizleme gerçeği yansıtmıyor sanılabilir** | Yazı tipi/konum/renk ölçülmedi; koşullar çalıştırılmaz; `uw_sim` diyalog durumu yok (`uw_sim/src/lib.rs:667-679`, `ops.rs:2458-2486`); `{sN}`/`{regN}` çözülmez; `^`/`{!}` anlamı oyun deneyiyle kanıtlı değil (`menuler.md:98-99`). | Her önizlemede "taklit / koşullar değerlendirilmedi" etiketi; delikler jeton; koşul varsayımları "kullanıcı varsayımı"; gerçek yürütme vaat edilmez; oyun kanıtı CHECKUP. |
| **Büyük Native diyalog verisi** | Native'de tek durumda onlarca satır (ör. `lord_talk` 74 kez geçiyor, `docs/bilgi/diyaloglar-ve-ceviri.md:15`); toplam durum/satır sayısı bu belgede ölçülmedi (`uw view dialogs` kitten verir, `view.rs:553-569`). | Katalog ayrı ve tembel yüklenir; grafa toplu eklenmez; sanal liste + arama; durum başına satır listesi. |
| **Studio ön yüz testi yok** | `package.json:6-11` test betiği yok; `genel_yapi.md:20, 239`. | S11'de `npx tsc --noEmit` + gerçek Tauri penceresinde manuel duman + Rust hedefli testler; Vitest/Playwright S5-M kapsamında. |
| **Küresel geri al/yinele yok** | `genel_yapi.md:246` (S28). | Yerel taslak yığını + "Kaydet" öncesi iptal; S28 gelince bağlanır; yedek dosya geri alma güvencesi. |
| **Kit/atlas okuma ve lisans** | Kit salt okunur; Native adları kitten (`AGENTS.md` Kural 4); topluluk editörü doğrulanamadı (`genel_yapi.md:114`). | Tüm durum/mesh/bayrak adları atlastan; kit klasörüne yazma yok; üçüncü taraf kodu yok. |

**Açık sorular (S11 öncesi yanıtlanmalı):**
1. `StoryEdit` / `story_apply` adı ve komut sözleşmesi onaylanıyor mu; eski `talk_line_save` ne zaman kaldırılsın?
2. Native diyalog kataloğu ayrı komut (`story_native_dialogs`) mu, `graph_flow_json` içinde ek alan mı? (Öneri: ayrı komut, tembel yükleme.)
3. UW menüsü silme P0'da "arşivle / `disable` benzeri kaldır" ile mi sınırlı, yoksa onaylı silme mi? (Öneri: Native silme yok; UW menüsü silme onay + yedek ile, `slots.lock` yer tutucusu korunur.)
4. Önizlemede arka plan dokusu kit/atlas BRF'lerinden okunacak mı (S11'de mevcut `parseBrfSummary` ile), yoksa yalnız proje varlıkları mı?
5. Yeni diyalog durumu oluşturma akışı (`-> yeni` + zincir) P0'da yeterli mi, yoksa `new dialog` tipli kayıt P0'a mı alınmalı? (Öneri: P0'da zincir + ham kayıt kartı; tipli kayıt P1.)

---

## 7. Kanıt dizini (başlıca dosyalar)

- **Denetim:** `docs/bilgi/studio_denetim/genel_yapi.md` (#3 `:16, 227`; birleştirme `:144`; ölçüler `:56-78`; doğrulanamayanlar `:272-280`), `docs/bilgi/studio_denetim/sahne.md` (yalnız biçim/kanıt yöntemi; kapsam dışı), `docs/bilgi/studio_denetim/birlik_esya.md` (kayıt/panel yazma dersleri; diyalog/menü kapsamı yok).
- **Studio:** `studio/src/panels/dialog/index.tsx` (970 satır), `studio/src/panels/flow/index.tsx` (1887 satır), `studio/src/api.ts` (graf/satır/kayıt komutları), `studio/src-tauri/src/lib.rs` (61 komut), `commands.rs` (`flow_from_mod`, `flow_demo`, `talk_line_save`), `workspace_tools.rs` (`graph_flow_json`, `table_save_record_fields`), `table_schemas.rs` (27 şema).
- **Dil/derleyici:** `crates/uw_core/src/ast.rs` (`Menu`, `Extend`, `Talk`, `Override`, `MenuOption`), `parse.rs` (`menu_item`, `extend_item`, `new_menu_option_item`, `talk_item`, `override_item`), `lower/items.rs` (`menu_item`, `talk_item`, `extend_item`, `override_entry`, `override_layouts`, `native_line`), `lower/mod.rs` (`Lowered`), `lib.rs` (`Menu`, `MenuOpt`, `DialogLine`, `NativeEdit`), `crates/uw_cli/src/flow_json.rs` (`flow`, `flow_from_lowered`), `view.rs` (`render_dialog_states`, `render_dialog`), `core_build.rs` (`Action::NewDialog` üretimi `:2130-2150`), `crates/uw_core/tests/menus.rs`, `overrides.rs`; `crates/uw_cli/tests/flow_json.rs`, `override_tables.rs`, `new_all_tables.rs`.
- **Kit/kayıt şemaları:** `kit-meta/records/dialogs.toml`, `menus.toml`; `kit-meta/easy/ops.json` (`set_background_mesh`); `kit-meta/anlam/islemler/ops-05.json`; `Module_system 1.171/module_dialogs.py:16-37`, `header_dialogs.py:7-30`, `module_game_menus.py:11-32, 3003, 3893-3931`, `header_game_menus.py:14-21`, `process_dialogs.py:66-106`.
- **Bilgi/deney:** `docs/bilgi/diyaloglar-ve-ceviri.md:4-20`; `docs/bilgi/anlam/diyaloglar.md`; `docs/bilgi/anlam/menuler.md`; `docs/bilgi/UW_STUDIO_TEMEL.md`; `docs/kilavuz/UW_KILAVUZU.md:560-694, 720-764`; `docs/CHECKUP.md:29-36` (menü arka planı oyunda doğrulandı, 2026-12-18); `docs/bilgi/VIZYON_YOL_HARITASI_V2.md:85-94` (UW Flow çift yönlü vizyon); `docs/acikkaynakarastirma/ozet_ekosistem.md` (dış araçlar: Morgh diyalog/menü editörü değil; WPS deneysel).
- **Schemas:** `crates/uw_studio/data/uw-flow-1.schema.json:5`; `studio/src/api.ts:681-715` (`FlowGraphDoc`/`Option`/`Line`).
