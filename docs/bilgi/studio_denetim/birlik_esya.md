# Studio denetimi — birlik / karakter / eşya / parti editörleri (Morgh's ölçüsü)

> Tarih: 2026-12-19 · Kapsam: `studio/src/panels/character`, `studio/src/panels/tables`, `studio/src-tauri` kayıt komutları.
> Ölçü: KARARNAMELER "Maksimum kapsam" (`.evrim/otonom/KARARNAMELER.md:357-358`) uyarınca **Morgh's Mount&Blade WB/WFAS Editor** ve diğer doğrulanmış topluluk araçları. "Eksik" = hata sayılır.
> Lisans notu: Morgh's Editor kapalı kaynak, kaynak kodu ve lisansı yayımlanmamış bir Windows binary'sidir (arşiv: `docs/acikkaynakarastirma/repolar/warband-tools.md:3,23`; Nexus sayfası 0 kaynak/0 görsel). UW PolyForm-Noncommercial-1.0.0'dır; bu incelemede yalnız **davranış / alan listesi / iş akışı / yerleşim** referansı alınır, kod veya binary kullanılmaz/çalıştırılmaz.

---

## 0. Kaynakların doğrulama durumu (2026-12-19)

| Kaynak | Durum | Kanıt |
|---|---|---|
| Nexus Mods — Morgh's Mount&Blade WB/WFAS Editor v1.40 (`https://www.nexusmods.com/mountandblade/mods/1798`) | **Canlı** | Modül sistemi editörleri `module_items.py`, `module_troops.py`, `module_party_templates.py`; TXT editörleri `troops.txt`, `factions.txt`, `parties.txt`, `party_template.txt`, `item_kinds1.txt`; son güncelleme 12 Ağu 2011; resmî ev ve forum bağlantıları. |
| TaleWorlds resmî forum konusu (`http://forums.taleworlds.com/index.php/topic,105928.0.html`) | Canlı URL **403** (bot koruması); **Wayback 2016 kopyası okundu** | `https://web.archive.org/web/20161021025827/http://forums.taleworlds.com/index.php/topic,105928.0.html` — başlık "Morgh's M&B WB/WFAS Editor v1.50", 114 sayfa, 551.305 görüntüleme; "Adding troops is now working… New troops can be used as upgrade path or in party_templates.txt" (yanıt #7, 10 Nis 2010); HokieBT yanıt #2: "filtering troops & items, adding new troops, and changing the faction colors"; Morgh yanıt #3: toplu kopyalama/şablon özellikleri. |
| Morgh resmî hızlı belge (`http://mountandblade.mircon.de/wp/morghs-mb-wbwfas-editor/quick-documentation-en/`) | Canlı alan adı **erişilemedi (499)**; **Wayback kopyası okundu** | `https://web.archive.org/web/2016id_/http://mountandblade.mircon.de/wp/morghs-mb-wbwfas-editor/quick-documentation-en/` — 5 editör (Troop, Item, Faction, Parties, Party Templates); birlik alanları (ID, ad, çoğul ad, terfi yolu, fraksiyon, INT/STR/AGI/CHA, beceriler, envanter, bayraklar, yüz kodu); "UPDATE button" zorunluluğu; eşya alanları, mesh combo + ekle/sil/güncelle; fraksiyon renk/ilişki; partiler X/Y, bayrak, ikon maskesi; parti şablonu üyeleri ve loot; "yeni fraksiyon/parti/parti şablonu eklemek için Taleworlds modül sistemi şart". Resmî ana sayfa canlı erişilemedi (404/499), arşiv kök sayfası `…/wp/morghs-mb-wbwfas-editor/` açıldı. |
| Prophesy of Pendor 3 Wiki — Morgh's Editor (`https://pop3.fandom.com/wiki/Morgh%27s_Editor`) | **Canlı** | İş akışı: "click on the troop… change… press update troop, and then save changes"; **Copy functions** (fraksiyon, istatistik, yetkinlik, beceri, eşya, bayraklar, yüzler; bir birlikten bir veya çok birliğe); yeni birliklerin autocalc=0 olduğu uyarısı; kayıt dosyasına uyumluluk listesi. |
| Steam rehberi alex — "Modding of Warband #2 - Troops" (`https://steamcommunity.com/sharedfiles/filedetails/?id=153099364`) | **Canlı** | Troop Editor yerleşimi: fraksiyon listesinden birlik seçme; terfi yolu adın hemen sağında iki açılır kutu (`0. no upgrade`); **Items menüsü en sağda**, altında **Available Items**, "Add selected item to inventory" / "Delete Item from inventory" düğmeleri; **Skills menüsü ortada**, Proficiencies altında ve Flags üstünde; "Save changes". |
| Mr-Blondie/Warband-Tools (`https://github.com/Mr-Blondie/Warband-Tools`) | **Canlı** (2026-12-19 çekildi) | 7 commit, 3 ZIP (`Morghs M&B WB-WFAS Editor.zip` dahil), README/lisans yok; yerel rapor `warband-tools.md:3,11,16,23` (ZIP içinde tek `Morghs M&B WB-WFAS Editor.exe`, 1.183.744 bayt; çalıştırılmadı). |
| HokieBT — Unofficial Troop Editor v1.9 (`https://www.nexusmods.com/mountandblade/mods/709?tab=description`) | **Canlı** | Diğer topluluk editörü (2008-2010, TXT): ad, öznitelik, yetkinlik, beceri, eşya, terfi yolu, bayrak, fraksiyon, yüz, ten, parti, parti şablonu; yeni birlik ancak dosya sonuna eklenebilir; Ctrl+M ile modül verisi tazeleme notu; kaynak kodu yayımlanmış (license metni sayfada görünmedi). |
| Butter Troops Editor v1.1 (`https://www.moddb.com/games/mount-blade-warband/downloads/butter-troops-editor`) | **Canlı** | ModDB'ye 8 Ara 2026 eklendi, 12 Ara 2026 güncellendi; TXT için troops/items/parties; başka kayıttan kopyala-yapıştır; **bir eşyayı tüm birliklerde değiştirme/silme**; **OpenBRF ile model önizleme**; **History sekmesi + geri alma**; otomatik yedek + kayıt sonrası okunabilirlik doğrulaması; dosya doğrulama. Kapalı Windows aracı (kaynak repo bulunamadı). |
| VS Code "M&B: Warband API" (`https://marketplace.visualstudio.com/items?itemName=Azremen.mbap`) | **Canlı** | Yalnız sözdizimi/snippet yardımcısı (265 kurulum); kayıt editörü değil. Modül sistemi Python 3 portu (`kcolcy/mb_warband_module_system_1174_for_-python3`) ve `mb_ext_script` da derleyici/sozdizimi tarafı; kayıt editörü değil. |
| "Warband Tweaks" adlı araç | **Doğrulanamadı** (bu adla bir kayıt editörü bulunamadı) | Bulunanlar: TweakMB (ayrı ince ayar aracı; Mr-Blondie arşivinde, `warband-tools.md:11`), VC Tweaks Tool (Viking Conquest mod atfı). |

**Sahibinin ekran görüntüsü (görev brifingi)** Morgh Troop Editor için şunları veriyor: ad/tekil/çoğul, 2 terfi yolu, stat + seviye, silah yetkinlikleri, 42 beceri ızgarası, bayraklar + garanti (zırh/at/kask/kalkan/eldiven/çizme), envanter (64 yuva, yukarı/aşağı/sil), filtreli eşya listesinden ekleme, yüz kodu 1-2, sol listede filtreli tüm birlikler, Kaydet/Güncelle. Web belgeleri bunların çoğunu (beceri menüsü, iki terfi açılır kutusu, envanter ekle/sil, mevcut eşya kutusu, yüz kodu, update/save) doğruluyor; **64 yuva ve 42 ızgara sayıları ile 6 garantinin birebir listesi web metinlerinde doğrulanamadı**, sahibinin ekran görüntüsüne dayanıyor.

---

## 1. Bizdeki mevcut yapı (kod haritası)

- **Karakter Stüdyosu** (`studio/src/panels/character/index.tsx`) — başlık yorumu açık: "Editing lives in the Table Editor — this panel is preview + inspection" (`:8-9`); 3B önizleme "static BRF overlay — no skinning or posing, and no face morphs" (`:1-3`). Veriyi `api.tableProjectRecords(workspace)` ile çeker (`:188`), yalnız açılışta/klasör değişince ve **Yenile** düğmesiyle (`:199-201, 357-365`), başka paneldeki kayıttan haberdar olmaz (workspaceEvents aboneliği yok).
- **Tablo Editörü** (`studio/src/panels/tables/index.tsx`) — 27 kayıt şeması üzerinde **tek tip, şema-güdümlü ham form**: solda `kind.id` aramalı kayıt listesi (`:202-205, 681-751`), sağda `bits` alanları için düz sayı kutusu ızgarası (`:401-477`), diğer tüm alanlar serbest metin kutusu (`:366-394, 480-531`). Tek kayıt için **Kaydet (n)** (`:328-361, 603-611`). Kayıt oluşturma/silme/çoğaltma düğmesi yok.
- **Tauri komutları** — yalnız `table_project_records` ve `table_save_record_fields` kayıtlıdır (`studio/src-tauri/src/lib.rs:92-93`; sarmalayıcılar `workspace_tools.rs:512,544`; TS köprüsü `studio/src/api.ts:432-445`). Okuma `table_records.rs:600-851`; yazma `table_records.rs:953-1404`.
- **Şemalar** — 27 `kit-meta/records/*.toml` `include_str!` ile gömülü (`table_schemas.rs:16-55`). Birlik alanları `troops.toml`: `id`, `name`, `plural_name`, `troop_flags` (flags), `scene` (bits: site/entry), `reserved`, `faction` (ref), `inventory` (`list:ref:items`), `attributes` (bits: 5), `weapon_proficiencies` (bits: 7), `skills` (bits: **42** parça; 24 adlı + `reserved_1..18`), `face_code`, `face_code_2`, `troop_image`, `upgrade_1`, `upgrade_2` (`:12-452`). Eşya alanları `items.toml:13-185` (25 alan; `meshes` `list:tuple:text,number_raw`, `item_flags`, `item_capabilities`, `modifier_bits`, `item_stats` 18 parça, `sold_in` `list:ref:factions`, `triggers` raw). Parti/şablon/fraksiyon/beceri: `parties.toml:10-136`, `party_templates.toml:10-97`, `factions.toml:10-19`, `skills.toml:8-22`.
- **Koruma/doğrulama** — yazma yalnız **var olan bildirime** byte-aralığı splice'ı yapar (`find_declarations`, `table_records.rs:1018-1027`; yoksa/çoksa hata), aday metni yeniden ayrıştırıp kayıt katmanına doğrulatır (`patch_new_record`/`patch_record_entry`, `:1322-1388`), dosya diskte değiştiyse iptal eder (TOCTOU, `:1390-1401`), atomik yazar (`:1402`; `commands.rs:3041`). Atlas yoksa yazmayı reddeder (`:972-980`). Proje dışı yol (`:994-995`), `ensure_write_allowed` (`:997`), `records/` çıktısı (`:998-1004`) engellidir. Yorum/tesisat korunur (`:856-862`).
- **Sınırlar** — tarama: 200 dosya / 8 MB / tablo başına 4.000 kayıt (`table_records.rs:42-44, 119-139, 789-793`); listede 400 kayıt çizimi (`tables/index.tsx:29, 690`; `character/index.tsx:27, 392`). Decompile klasörü salt okunur (`table_records.rs:660-699`; `tables/index.tsx:330, 645-657`).

---

## 2. Özellik matrisi

İşaretler: **Var** = eksiksiz kullanılabilir · **Yarım** = teknik olarak mümkün ama Morgh seviyesinde olmayan ham/eksik biçim · **Yok** = hiç yok. Morgh sütunundaki kanıtlar §0'daki kaynaklara (resmî Wayback belgesi "Belge", Steam rehberi "Rehber", Fandom "Wiki", forum "Forum", Nexus "Nexus", ModDB "ModDB") ve sahibinin ekran görüntüsüne ("SS") dayanır.

### 2.1 Birlik (Troop) editörü

| Özellik | Morgh'da | Bizde (durum, dosya:satır) | Not |
|---|---|---|---|
| Birlik listesi (tüm birlikler), ad/ID araması | Var — sol liste, fraksiyona göre filtre + arama (Rehber; Forum #2) | **Var (sınırlı)** — Character: ad veya ID ile filtre (`character/index.tsx:214-221`), 400 satır (`:27, 392-453`), seviye rozeti + id (`:427-444`); Tablo: yalnız `kind.id` araması (`tables/index.tsx:202-205`) | Fraksiyon filtresi yok; Tablo adı aramaz |
| Tek panelde düzenleme | Var — seç, değiştir, Güncelle | **Yok** — Character salt inceleme/önizleme (`character/index.tsx:1-9`); düzenleme ayrı Tablo panelinde ham alanlarda (`tables/index.tsx:366-532`); "Tabloda Düzenle" seçimi taşımaz (`character/index.tsx:493-500`, `tables/index.tsx:133,283`) | Panel bölünmüşlüğü KARARNAMELER'in birleştirme maddesine aykırı |
| Şablondan yeni birlik ekleme (`Add` + şablon birlik) | Var — seçili birlikten kopya, ID/ad/çoğul; listeye sona ekler (Belge; Forum #1,#7; Wiki) | **Yok** — yalnız var olan bildirime yazma (`table_records.rs:1018-1027`); oluşturma komutu yok (`lib.rs:92-93`; `api.ts:432-445`) | UW'de karşılığı `new troop x like <şablon>` olurdu |
| Birlik silme / çoğaltma | Ekleme var; silme Forum #7'de "eklenecek" (son sürümde çalıştığı doğrulanamadı) | **Yok** | — |
| ID, ad, çoğul ad | Var — ayrı alanlar (Belge; SS) | **Yarım** — `name`/`plural_name` serbest metin kutusu (`tables/index.tsx:380-393`; `troops.toml:17-24`); `id` kutusu da çizilir ama kayıt katmanı `id` alanını reddeder (`table_records.rs:374-376`) | Alan etiketleri ham şema adı (`name`, `plural_name`), Türkçe yok |
| Terfi yolu 1–2 (hedef birlik seçimi) | Var — adın sağında 2 açılır kutu, `0. no upgrade` (Rehber; Belge; SS) | **Yok** — yalnız `upgrade_1`/`upgrade_2` serbest metin (ref) kutusu (`tables/index.tsx:380-393`; `troops.toml:442-452`); hedef listesi/doğrulama/`none` gösterimi yok | Kırık hedef uyarısı yalnız sunucu doğrulama hatası olarak kaydetmede |
| Fraksiyon seçimi | Var — fraksiyon listesi/kutusu (Belge; SS) | **Yarım** — serbest metin `faction` alanı (`troops.toml:65-67`); seçici yok | — |
| Öznitelik + seviye (Güç/Çeviklik/Zekâ/Karizma/Seviye) | Var — INT/STR/AGI/CHA + seviye sayı alanları (Belge; SS) | **Yarım** — Tablo'da `attributes` bits'inin 5 parçası düz sayı kutusu (`tables/index.tsx:401-477`; `troops.toml:76-109`); Character'da salt okunur çipler (`character/index.tsx:309-318, 504-547`) | Aralık/uyarı/artır-azalt yok; değerler ham metin |
| Silah yetkinlikleri (7 alan) | Var (Belge; SS) | **Yarım** — `weapon_proficiencies` bits'inin 7 parçası düz sayı kutusu (`tables/index.tsx:401-477`; `troops.toml:116-…`) | Tek el, iki el, mızrak, okçuluk, arbalet, atma, ateşli — çubuk/etiket yok |
| 42 beceri ızgarası | Var — ortada, Proficiencies altında / Flags üstünde beceri menüsü (Rehber; SS; Belge) | **Yarım (ham)** — `skills` bits'inin **42 parçası** tek düz ızgarada ardışık sayı kutusu (`tables/index.tsx:401-477`; `troops.toml:160-422`); 24 adlı + `reserved_1..18` ayrı ayrı görünür | 4 bit → 0–15 sınırı ipucu yok; beceri açıklaması, gruplama, gizli ayrılmış yuvalar yok |
| Bayraklar (onay kutuları) | Var — bayrak onay kutuları (Belge "Set the flags"; SS) | **Yok (UI)** — `troop_flags` serbest metin kutusu (`tables/index.tsx:380-393`); tür etiketi yalnız "flags" yazısı (`:528`); şema `flags:tf_…` (`troops.toml:30-38`) | Tek bayrak için bile bayrak adı elle yazılmalı |
| Garanti bayrakları (zırh/kask/eldiven/çizme/at/kalkan) | Var — 6 onay kutusu (SS; "envanterde varsa otomatik kuşanır" — YouTube transkripti `u70394HGWzE`) | **Yok** — `troop_flags` içinde `tf_guarantee_` öneki serbest metin (`troops.toml:32`), uyarı yok | "At bayrağı var ama at yok" gibi tutarsızlıklar sessiz |
| Envanter (64 yuva) | Var — yuva listesi, yukarı/aşağı/sil (SS; Rehber "Items menüsü") | **Yok** — Tablo'da tek serbest metin satırı: `inventory` (`list:ref:items`, `tables/index.tsx:389`; `troops.toml:70-72`); Character'da salt okunur 2 sütunlu liste (`character/index.tsx:562-638`) | Sıra değiştirme, silme, yuva sayısı yok |
| Filtreli eşya listesinden envantere ekleme | Var — "Available Items" kutusu + "Add selected item to inventory" (Rehber; Belge; SS) | **Yok** — eşya paleti/seçici yok | — |
| Yüz kodu 1–2 | Var — face code(s) (Belge; SS) | **Yarım (ham)** — `face_code` ve `face_code_2` serbest metin kutusu (`troops.toml:423-430`); Character'da gösterilmez | Oyun içi Ctrl+E üretimi/önizleme yardımı yok |
| Güncelle + Kaydet | Var — önce **Update troop**, sonra **Save changes**; kaydetmeden önce başka kayda geçince uyarı; yedek (Belge; Wiki; Rehber) | **Var (farklı)** — alan taslakları bellekte (`tables/index.tsx:298-305`), Kaydet yalnız seçili kaydın farklarını yazar (`:328-361, 603-611`), sonra tüm kayıtları yeniden yükler (`:353`); panel kapanışında onay (`:286-296`) | Çok kayıtlı toplu kaydetme yok; kayıtlar arasında taslak korunur ama uyarı çıkmaz |
| Copy functions / toplu kopyalama | Var — fraksiyon, stat, yetkinlik, beceri, eşya, bayrak, yüz; bir→çok birlik (Wiki; Forum #3) | **Yok** | — |
| 3B / model önizleme | Morgh'da yok (kapalı binary; belgede geçmiyor) | **Var (kısıtlı)** — Character'da eşyanın **yalnız ilk mesh'i** için statik BRF overlay (`character/index.tsx:1-3, 248-297, 549-554, 613-630`) | UW artısı; skin/poz/yüz ve tam kuşanmış birlik sahnesi yok |
| Kaydedilmemiş değişiklik koruması | Var — Update edilmemişse kayıt değişince kaybolur uyarısı (Belge) | **Var** — panel kapatma onayı, tüm tablolardaki taslakları sayar (`tables/index.tsx:266-296`) | Character tarafında taslak yok |
| Sil/geri al/geçmiş | Morgh: kaydetme yedeği (Belge); Butter: History + geri al + otomatik yedek (ModDB) | **Yok** — geri al, değişiklik geçmişi, dosya yedeği, kaydet öncesi diff yok | Yalnız atomik yazma + TOCTOU (`table_records.rs:1390-1402`) |

### 2.2 Eşya (Item) editörü

| Özellik | Morgh'da | Bizde (durum, dosya:satır) | Not |
|---|---|---|---|
| Ayrı eşya editörü | Var — Item Editor (Belge: eşya alanları, mesh'ler, güncelle) | **Yok** — eşyalar yalnız Tablo Editörü'nün `items` tablosunda ham alan (`tables/index.tsx:543-560, 838-856`; `api.ts:432`) | 27 tablonun hepsi aynı form |
| Şablondan yeni eşya / silme | Ekleme var (şablon eşyadan; Belge); "mevcut yapıyı asla silme" kuralı (Belge) | **Yok** — kayıt oluşturma/silme yok (`table_records.rs:1018-1027`) | UW'de `new item x like <şablon>` |
| ID, ad | Var (Belge) | **Yarım** — serbest metin (`items.toml:13-19`); `id` kutusu kayıt katmanınca reddedilir (`table_records.rs:374-376`) | — |
| Çoğul ad | Belgede "plural name" geçiyor (Belge) | **Yok** — `items.toml` alan listesinde çoğul ad yok (`items.toml:13-185`) | Şema/kit atlas farkı; doğrulanmalı |
| Bayrak, yetenek (capabilities), modifier onay kutuları | Var — flags/caps/modifiers/values + type flag; `merchandise` uyarısı (Belge) | **Yok (UI)** — `item_flags`, `item_capabilities`, `modifier_bits` serbest metin (`tables/index.tsx:380-393`; `items.toml:33-64, 170-173`) | "Dükkânda görünür" ipucu yok |
| Eşya istatistikleri (tip'e göre değerler) | Var — value, stats, abundance vb. (Belge); Butter/oyun içi tip'e göre anlamlı | **Yarım** — `item_stats` 18 parça düz sayı kutusu (`tables/index.tsx:401-477`; `items.toml:73-169`); Character'da ilk 8 sıfır-dışı parça tek satır (`character/index.tsx:320-331`) | Eşya tipine göre gizleme/etiket yok; ağırlık/hasar vb. ham Ada |
| Mesh listesi: adı düzenle, mesh ekle/sil, combo | Var — mesh combo, ad değiştir + Update, ekle/sil (Belge) | **Yok** — `meshes` serbest metin (`tables/index.tsx:389`; `items.toml:23-30`); BRF mesh seçici/önizleme yok | Character yalnız envanterdeki eşyanın ilk mesh'ini bulup 3B açar (`character/index.tsx:130-151, 613`) |
| Eşyaya satıldığı fraksiyonlar (`sold_in`) | Belgede "faction appearance" (Wiki kayıt uyumluluğu listesi) | **Yarım** — serbest metin liste (`tables/index.tsx:389`; `items.toml:184-185`) | Seçici yok |
| Item trigger'ları | Belgede item trigger alanı geçiyor (Forum v1.38 değişikliği; çoklu trigger) | **Yarım** — `triggers` raw serbest metin (`items.toml:176-177`); "Kodu Aç" tüm dosyayı açar, alana götürmez (`tables/index.tsx:806-818`) | — |
| Eşya model önizlemesi (OpenBRF benzeri) | Butter: OpenBRF ile önizleme (ModDB) | **Yok** (Tablo'da); Character'da yalnız envanter üzerinden sınırlı 3B | Model3D paneli ayrı (`App.tsx:80`) ama eşya editörüne bağlı değil |
| Bir eşyayı tüm birliklerde değiştir/sil | Butter: var (ModDB) | **Yok** — Character envanteri salt listeler (`character/index.tsx:585-633`) | — |

### 2.3 Parti, parti şablonu, fraksiyon, beceri

| Özellik | Morgh'da | Bizde (durum, dosya:satır) | Not |
|---|---|---|---|
| Partiler (Parties) editörü | Var — ID, ad, fraksiyon, X/Y, bayraklar, ikon maskesi, hedef parti listesi (Belge) | **Yok (özel)** — yalnız Tablo'nun `parties` tablosu: `name`, `party_flags` bits (icon/flags/carry_goods/carry_gold, 4 sayı kutusu), `menu`, `party_template`, `faction`, `personality` (3 parça), `ai_behavior`, `ai_target`, `initial_coordinates` (`tuple:number_milli,number_milli`), `stacks`, `direction` serbest metin (`parties.toml:10-136`; `tables/index.tsx:401-477`) | X/Y için serbest tuple metni; ikon seçici yok; bayrak onay kutuları yok |
| Parti şablonu (Party Templates) editörü | Var — ID, ad, fraksiyon, kişilik (agresiflik/cesaret/…), üyeler (birlik + sayı), loot; yeni eklemek modül sistemi (Belge) | **Yok (özel)** — Tablo'da `party_templates`: `party_flags` bits, `menu`, `faction`, `personality`, **`stacks` `ty = "raw"`** (`party_templates.toml:10-97`); üye birlik+sayı düzenleyicisi yok | `stacks` raw olduğu için bits/tuple çözümlemesi bile yok; düz metin |
| Fraksiyon editörü | Var — ID, ad, renk, ilişkiler; yeni eklemek modül sistemi (Belge) | **Yok (özel)** — Tablo'da `factions`: `faction_flags` bits (2 parça), `coherence` milli sayı, `relations` `list:tuple:text,number_milli` serbest metin, `ranks` raw, `faction_color` sayı (`factions.toml:10-19`; `tables/index.tsx:366-532`) | Renk seçici, ilişki çifti listesi yok |
| Beceri (Skill) kayıt editörü | **Doğrulanamadı** — Morgh resmî belgesi 5 editör sayıyor (Troop, Item, Faction, Parties, Party Templates); ayrı beceri editörü geçmiyor (Belge; Nexus) | **Yok (özel)** — Tablo'da `skills`: `name`, `skill_flags` (flags serbest metin, 2-bit taban özniteliği enum'u), `maximum_level`, `description` (`skills.toml:8-22`) | Morgh tarafı doğrulanamadığı için ölçü burada genel tablo kalitesi |

### 2.4 Ortak / genel kabuk

| Özellik | Morgh'da | Bizde (durum, dosya:satır) | Not |
|---|---|---|---|
| Kayıt türü sekmeleri / editör seçimi | Ana menüde 5 editör | **Var** — tek `SearchSelect` ile 27 tablo adı + sayı (`tables/index.tsx:543-560`; `table_schemas.rs:16-42`) | Hepsi aynı ham form; tür'e özel görünüm yok |
| Kayıt arama | Birlik ve eşya listelerinde filtre (Forum #2) | **Yarım** — Tablo: yalnız `kind.id` (`tables/index.tsx:202-205`); Character: id/ad (`character/index.tsx:214-221`) | Ad, etiket, fraksiyon, tür ile arama yok |
| `yazılan` / `kalıtım` ayrımı ve `Tümü`/`Yazılanlar` | Morgh'da yok (TXT modunda kalıtım kavramı yok) | **Var** — etiketler (`tables/index.tsx:417-418, 511`), geçiş (`:786-802`); backend atlas tabanı + yazan alanları birleştirir (`table_records.rs:324-413, 442-526`) | UW artısı; tasarımda korunmalı |
| Atlas yok / proje değil / decompile uyarıları | — | **Var** — `Atlas bağlı/yok` (`tables/index.tsx:577-591`), uyarılar (`:660-677`), decompile salt okuma (`:645-657`; `table_records.rs:660-699`), kayıt reddi (`:972-980`) | — |
| Kaydetme doğrulaması | Morgh TXT'te yapı denetimi yok; hatalı kayıt oyunu bozabilir (Belge "start slow") | **Var** — kayıt katmanı doğrulaması + atomik yazma + TOCTOU (`table_records.rs:1322-1402`) | Güçlü UW artısı |
| Klavye kısayolları (kaydet, ara, yeni, sil) | Morgh belgede geçmiyor (form + Update/Save) | **Yok** — panel içi yalnız Enter/Space ile satır seçimi (`character/index.tsx:406-411`; `tables/index.tsx:705-711`); global kısayol `Ctrl+K`, `Ctrl+B`, `Ctrl+Shift+F`, `Ctrl+Shift+B` (`App.tsx:421-443`), `Ctrl+S` bağlı değil | — |
| Değişiklik geçmişi / geri al / diff | Butter: var (ModDB); Morgh: yedek (Belge) | **Yok** | — |
| Dosya değişince otomatik tazeleme | Harici (uygulama dışı) | **Yok** — yalnız `Yenile` düğmesi (`tables/index.tsx:594-601`; `character/index.tsx:357-365`); Character Tablo kaydını da ancak Yenile ile görür | Bayat veri riski |
| Derle + oyunda dene | Morgh: yeni oyun şart; Ctrl+M (HokieBT notu) | **Ayrı paneller** — Derle `Ctrl+Shift+B` (`TitleBar.tsx:416`; `App.tsx:436-438`), Oyna paneli exe başlatır + `rgl_log` izler (`play/index.tsx:1-3`) | Panelden tek akış yok |

---

## 3. İş akışı farkları

### 3.1 Bir birliği düzenlemek: kaç tık?

| Akış | Adımlar | Tık (yazma hariç) |
|---|---|---|
| **Morgh** (Belge; Wiki; Rehber) | Troop Editor seç → (istenirse fraksiyon filtresi) → sol listeden birlik → alanı değiştir → **Update troop** → **Save changes** | ≈ **5 tık** (seçim + alan + Update + Save); birden çok birlikte her birlik için Update, en sonda tek Save. Kaydedilmiş ambar: Update'siz başka kayda geçmek değişikliği siler, belge uyarır. |
| **Biz — Tablo Editörü'nden** | Tablo Editörü'nü aç → tablo açılır kutusu → `troops` seç → arama kutusu → birlik id'sini yaz → satıra tıkla → alan kutusuna tıkla → değeri yaz → **Kaydet (n)** | ≥ **7 tık** (ilk açılışta tablo alfabetik ilk kayıtlı tabloya düşer, `tables/index.tsx:178-185`; `troops` elle seçilir). Çok kayıt için her kayıtta ayrı Kaydet. |
| **Biz — Karakter Stüdyosu'ndan** | Karakter'i aç → soldan birlik → **Tabloda Düzenle** → tabloyu `troops` yap → arama → satır → alan → değer → Kaydet → geri dön → **Yenile** | ≥ **9 tık + 2 tık geri dönüş**. "Tabloda Düzenle" `{ title: "Tablo Editörü" }` ile açılır, seçili birlik/parametre geçmez (`character/index.tsx:493-500`); Tablo paneli `params` okumaz (`tables/index.tsx:133, 283`). |

Özet: Morgh'da "seç → değiştir → güncelle → kaydet" tek formdur; bizde bir birlik istatistiği değiştirmek için iki panel, tablo seçimi, id araması ve serbest metin alanlarından geçilir. Character panelinin tek "+" tarafı 3B statik önizleme (`character/index.tsx:549-554`) ve ekipmanın eşya adı/özetini göstermesidir (`:591-611`).

### 3.2 Kaydetme, yenileme, uygulama

- **Morgh:** Formu bellekteki değişkenlere `Update` yazar; `Save changes` tüm değişen kayıtları TXT/py dosyasına basar (Belge; Wiki; Gekokujo ModDB tanıtımı "her işlemden sonra Update troop… sonra save changes"). Kayıt öncesi yedek seçeneği vardır (Belge). Kayıt sonrası oyunda görmek için çoğu değişiklikte **yeni oyun** gerekir (Belge kural 1; Wiki uyumluluk listesi).
- **Biz — Tablo Editörü:** Her alan değişikliği anında taslak sözlüğüne yazılır (`tables/index.tsx:298-305`); `Kaydet` **yalnız seçili kaydın** kirli alanlarını `table_save_record_fields`'a gönderir (`:328-345`). Sunucu: var olan bildirimi bulur (`table_records.rs:1018-1027`) → byte splice'ları uygular → yeniden ayrıştırır → kayıt katmanına doğrulatır → TOCTOU → atomik yazar (`:1320-1403`). Başarıda taslak silinir, konsola satır düşer, gezgin tazelenir, **tüm kayıtlar yeniden okunur** (`tables/index.tsx:346-353`). Hata olursa dosya değişmez, `Kaydedilemedi:` bandı çıkar (`:827-831`). Tüm proje derlemesi kendiliğinden çalışmaz; kullanıcı `Ctrl+Shift+B` veya Oyna ile devam eder.
- **Biz — Karakter Stüdyosu:** Hiçbir şey kaydetmez; veriyi yalnız açılışta çeker ve `Yenile` ile tazeler (`character/index.tsx:199-201, 357-365`). Tablo panelinde kaydettikten sonra Character açık kalmışsa **eski değerleri gösterir** (workspaceEvents aboneliği yok; `tables/index.tsx:352` yalnız gezgini tazeler).
- **Taslak koruması:** Tablo paneli kapanırken tüm tablolardaki kirli alanları sayar ve onay sorar (`tables/index.tsx:266-296`). Kayıtlar arasında geçerken taslaklar bellekte kalır (silinmez) ama Kaydet yalnız seçilide çalıştığı için kullanıcı ikinci kaydı kaydetmeyi unutabilir; uyarı yoktur. Panel içinde geri al/diff/geçmiş yoktur.
- **Uygulama (oyunda):** Studio'da Derle (`uw build`, `TitleBar.tsx:416`; `App.tsx:436-438`) ve Oyna paneli (exe başlatma + `rgl_log` canlı izleme, `play/index.tsx:1-3`) ayrı ayrıdır; kayıt sonrası "kaydet → derle → oyunu aç" tek düğme değildir. Motor davranışı CHECKUP kuyruğuyla doğrulanır.

---

## 4. "Karakter + Tablo" birleşirse: tek panel tasarım önerisi

Öneri: **Karakter Stüdyosu + Tablo Editörü'nün varlık kısımları tek "Atölye" panelinde birleşir**; Tablo Editörü'nün 27 tabloyu ham gösteren hali panelin son sekmesi **"27 Tablo (ham)"** olarak korunur. Panel, `table_project_records` verisini ve şemayı kullanır; düzenlenen şey doğrudan `.uw` kaydıdır.

### 4.1 Varlık sekmeleri ve alanlar

Üst sekme çubuğu: **Birlikler · Eşyalar · Parti Şablonları · Partiler · Fraksiyonlar · Beceriler · 27 Tablo (ham)**.

**Birlikler sekmesi alanları** (tümü `troops.toml` şemasından; tip'e özel denetim şemadan üretilir):
- Kimlik: `id` (salt okunur; yeni kayıtta benzersizlik denetimli), `name`, `plural_name`, `troop_image` (isteğe bağlı).
- Terfi yolu: `upgrade_1`, `upgrade_2` — aranabilir birlik seçici (hedefin adı, seviyesi, fraksiyonu; `0 · yok`); kendine/döngüye terfi uyarısı.
- Fraksiyon: `faction` — aranabilir seçici (`fac_*`), "· yok/bağımsız" seçeneği.
- Öznitelikler: Seviye, Güç, Çeviklik, Zekâ, Karizma — sayı kutusu + kaydırıcı/artır-azalt; şema bit genişliğinden sınır; Morgh belgesindeki oyun içi ipuçları (öznitelikler 3'ün katı önerilir; beceri N için taban öznitelik 3N kuralı) **uyarı** olarak (engelleme değil).
- Silah yetkinlikleri: 7 çubuk + sayı (Tek el, İki el, Uzun mızrak, Okçuluk, Arbalet, Atma, Ateşli).
- Beceriler: **6×7 = 42 yuvalık ızgara**; 24 adlı beceri Türkçe etiket + sayı (4 bit → 0–15); `reserved_1..18` varsayılan **katlanmış** "Ayrılmış yuvalar" düğmesi altında; hücre içi ↑↓/Tab gezme.
- Bayraklar: `troop_flags` şemasındaki `flags:tf_*` adaylarından **onay kutuları** (kadın, ölümsüz, kahraman, pasif, öldürülemez, ata biner, tüccar, yüz randomize vb.) + **Garanti** kutusu (zırh, kask, eldiven, çizme, at, kalkan). Tutarlılık uyarıları: garanti açık ama envanterde o sınıfta eşya yok; "at" bayrağı açık ama envanterde at yok.
- Envanter: **64 yuva** (1 tabanlı numaralı liste; 8×8 ızgara veya 2 sütun): her satırda sıra no, eşya adı/id, özet istatistik (kısa), **▲ yukarı / ▼ aşağı / ✕ sil**, göz (3B). Altında **"Eşya Ekle +"** paleti: arama (ad/id), tür çipleri (Silah, Zırh, At, Kalkan, Eldiven, Çizme, Diğer), eşya istatistik satırı, çift tık/Enter ile ekle.
- Yüz: `face_code`, `face_code_2` ayrı kutular + "oyun içi Ctrl+E ile üretilir" yardımı; uygunsa yüz önizlemesi.
- 3B sahne: mevcut `BrfMeshScene` üzerine birlik önizlemesi (zırh + at + kalkan; statik mesh birleşimi; iskelet/poz yok).

**Eşyalar sekmesi:** `id`, `name`, `meshes` (ekle/sil/sırala + BRF mesh seçici + ölçek), `item_flags` tür radyosu (`itp_type_*`) + bayrak/eklenti onay kutuları, `item_capabilities`, `modifier_bits`, `value`, `item_stats` (eşya türüne göre anlamlı 18 alan: zırh baş/gövde/bacak, ağırlık, zorluk, can, kesme/dürtme hasar + tür, boy, hız, atış hızı, mermi, bolluk), `triggers` (kod önizleme + "Kodu Aç"), `sold_in` (fraksiyon çipleri). "Hangi birlikler kullanıyor?" listesi (ters referans) ve "tüm birliklerde değiştir" (Butter parity) P1.

**Parti Şablonları:** `name`, `party_flags` (ikon seçici + bayrak kutuları + carry), `menu`, `faction`, `personality` (cesaret/agresiflik/banditlik), `stacks` (**üye listesi**: birlik seçici + min/max sayı + pmf bayrakları; satır ekle/sil). **Partiler:** aynı + `initial_coordinates` (X/Y sayı + haritadan seç), `ai_behavior`, `ai_target`, `stacks`, `direction`. **Fraksiyonlar:** renk seçici (`faction_color`), `relations` (fraksiyon + milli değer çiftleri), `ranks`, `coherence`, bayraklar. **Beceriler:** 42 yuvalık tabloda beceri kaydı alanları (`name`, `description`, `maximum_level`, `skill_flags` taban özniteliği seçimi).

### 4.2 Yerleşim krokisi (ASCII)

```
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│ ATÖLYE  [Birlikler] [Eşyalar] [Parti Şablonları] [Partiler] [Fraksiyonlar] [Beceriler] [27 Tablo]│
│ [Ara: ad / id / etiket…] Fraksiyon:[Tümü▾]  [+ Yeni (şablondan)] [Çoğalt] [Sil]  ● 3 taslak  ⚠ 1 │
├────────────────────┬──────────────────────────────────────────────────────┬───────────────────┤
│ BİRLİKLER (142)    │ swadian_knight  “Swadian Knight” / “Swadian Knights”  │ BAYRAKLAR         │
│ ● trp_knight_1_1   │ troops.uw:41 · override · [Kodu Aç] [Kaydet (2)]     │ ☑ kahraman        │
│   Sv.26  like      │ ┌────────────────────┬─────────────────────────────┐ │ ☐ kadın ☐ ölümsüz │
│ ○ trp_recruit      │ │ KİMLİK & TERFİ     │ ÖZNİTELİKLER                │ │ ☑ ata biner      │
│   Sv.5   override  │ │ id  swadian_knight │ Sv.[26] Gç[24] Çv[14]       │ │ ☐ tüccar …        │
│ ○ trp_swadian_mil  │ │ ad  Swadian Knight │ Zk[9]   Kr[12]              │ │ GARANTİ           │
│   Sv.12  yeni      │ │ çoğul Swadian Kni… │  (ipucu: 3’ün katı önerilir)│ │ ☑ zırh ☐ kask     │
│ …                  │ │ Terfi 1 [trp_knight_1_2 ▾] │ YETKİNLİKLER (0–1000)       │ │ ☐ eldiven ☐ çizme │
│                    │ │ Terfi 2 [0 · yok ▾]        │ Tek el[140] İki el[120] …   │ │ ☑ at    ☐ kalkan  │
│                    │ │ Fraksiyon [fac_kingdom_1▾] │                             │ │                   │
│                    │ └────────────────────┴─────────────────────────────┘ │ ENVANTER (11 / 64)│
│                    │ ┌─────────────────────────────────────────────────┐ │ 1 itm_sword  ▲▼✕👁│
│                    │ │ BECERİLER (42 = 24 + 18 ayrılmış ▸)              │ │ 2 itm_shield ▲▼✕👁│
│                    │ │ [Ticaret 0][Liderlik 0][Esir Yön. 1][…]          │ │ 3 itm_boots  ▲▼✕👁│
│                    │ │ 6×7 ızgara; hücre 0–15; ↑↓/Tab ile gez          │ │ …                 │
│                    │ └─────────────────────────────────────────────────┘ │ [Eşya Ekle +]     │
│                    │ ┌─────────────────────────────────────────────────┐ │ ┌───────────────┐ │
│                    │ │ 3B ÖNİZLEME (zırh + at + kalkan; mevcut sahne)  │ │ │ Ara: ad/id…   │ │
│                    │ │                                                 │ │ │ (Silah)(Zırh) │ │
│                    │ └─────────────────────────────────────────────────┘ │ │ itm_iron_sword│ │
│                    │                                                       │ │ 35b kes · 1.5kg│ │
├────────────────────┴──────────────────────────────────────────────────────┴───────────────────┤
│ KAYNAK ÖNİZLEME  troops.uw:41  [Kalıtım: swadian_knight (atlas)]  [Yazılanlar (3)]            │
│   new troop knight_1 like swadian_knight {   +level 26 (kalıtım 22)  ~skills  +inventory      │
│   }   → Kaydet: yalnız bu 3 fark .uw dosyasına işlenir        [Derle ve Oyna ▸] [Farkı Kapat] │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 4.3 Kısayollar (mevcut global kısayollarla çakışmasız)

Mevcut global: `Ctrl+K` / `Ctrl+Shift+P` palet, `Ctrl+B` kenar çubuğu, `Ctrl+Shift+F` Referanslar, `Ctrl+Shift+B` Derle (`App.tsx:421-443`). Panel içi öneri:

| Kısayol | İş |
|---|---|
| `Ctrl+S` | Seçili kaydı kaydet (Kaydet) |
| `Ctrl+Shift+S` | Tüm kirli taslakları kaydet (onaylı) |
| `Ctrl+N` | Şablondan yeni kayıt (`like` seçici) |
| `Ctrl+D` | Seçili kaydı çoğalt |
| `Del` | Kaydı sil (onay diyaloğu; yalnız UW projesinde) |
| `Ctrl+F` | Sol listeye odaklan / ara |
| `Alt+↑` / `Alt+↓` | Envanter/üye satırını yukarı/aşağı taşı |
| `Ctrl+Enter` | Eşya paletindeki seçili eşyayı envantere ekle |
| `Ctrl+←` / `Ctrl+→` | Varlık sekmeleri arasında geç |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Geri al / ileri al (oturum içi taslak) |
| `F5` | Yenile |
| `Enter` (listede) | Kaydı aç / ilk alana odaklan |

### 4.4 UW'ye özgü artılar (tasarıma gömülür)

1. **Kayıt `.uw`'ye cerrahi yazılır:** Yorum, işleyici ve dosyanın kendi yazımı korunur (`table_records.rs:856-862`); aday metin yeniden ayrıştırılıp kayıt katmanına doğrulatılır (`:1322-1388`), dosya diskte değiştiyse yazma iptal edilir (`:1390-1401`), atomik yazılır (`:1402`). Panel, Kaydet'ten önce **Kaynak Önizleme / Fark** gösterir (hangi satır, hangi alan; `file:line` mevcut `character/index.tsx:483-485`, `tables/index.tsx:803-805`).
2. **`like` Native kopyası ve kalıtım:** `new troop x like <şablon>` / `new item x like <şablon>` atlas tabanından tüm alanları devralır; panel "yazılan" ile "kalıtım"ı ayırır (`tables/index.tsx:417-418, 511, 786-802`; `table_records.rs:442-496`). Yeni kayıt diyaloğu `like` için atlas taban listesi sunar; `override` için hedef bildirimin dosyasını gösterir. Atlas yoksa değerler boş kalır, kayıt reddedilir (`table_records.rs:972-980`) — panel bunu kaydetmeden önce söyler (`tables/index.tsx:577-591, 832-836`).
3. **Çakışma / kilit uyarısı:** Aynı dosyada aynı bildirim birden çoksa sunucu reddeder (`table_records.rs:1023-1026`); proje dışı yol (`:994-995`), `ensure_write_allowed` (`:997`), `records/` çıktısı (`:998-1004`) engellidir. Panel şunları **kaydetmeden önce** uyarı bandı/diyalog olarak göstermeli: aynı id başka dosyada da tanımlı (yükleme listesi ikisini de gösterir, `:825-834`), kırık referans (terfi hedefi/envanter eşyası/fraksiyon yok), dosya diskte değişmiş (yeniden yükle), decompile klasörü salt okunur (`:660-699`; `tables/index.tsx:330, 645-657`). Bugün bunlar yalnız kaydetmeden sonra `Kaydedilemedi:` bandı olarak görünür (`tables/index.tsx:827-831`).
4. **Oyunda önizleme:** Mevcut `runBuild` (`Ctrl+Shift+B`, `TitleBar.tsx:416`; `App.tsx:436-438`) ve Oyna paneli (`play/index.tsx:1-3`) tek **"Kaydet → Derle → Oyna"** akışına bağlanır (`Ctrl+Shift+S` kısayolu + Kaynak Önizleme'de "Derle ve Oyna"); panel içinde önce mevcut `BrfMeshScene` ile anlık statik 3B önizleme (`character/index.tsx:549-554`), motor davranışı ise CHECKUP kuyruğuyla oyunda kanıtlanır.
5. **Şema-güdümlü 27 tablo:** `kit-meta/records/*.toml` gömülü şemaları (`table_schemas.rs:16-55`) hem tipli denetimleri (flags/bits/ref/list/tuple) üretir hem de "27 Tablo (ham)" sekmesinde bugünkü ham düzenlemeyi korur; böylece hiçbir tablo erişimden düşmez, kullanıcı elle gelişmiş alan da düzenleyebilir.
6. **Türkçe, alan açıklamalı arayüz:** Şema adları (`weapon_proficiencies.one_handed` yerine "Silah Yetkinliği · Tek El") ve tür etiketi (`tables/index.tsx:517-528` ham `ty` basıyor) Türkçe etiketlere eşlenir; "Tümü / Yazılanlar" geçişi korunur (`:786-802`).

---

## 5. Eksik listesi (öncelikli)

Her madde "maksimum kapsam" ölçüsünde bir eksiktir; P0 olmadan panel Morgh'un birlik/eşya editörü sayılamaz.

### P0 — çekirdek yetenek (Morgh'un yaptığı işi yapamıyoruz)

1. **Karakter paneli salt okunur; düzenleme ayrı ham Tablo panelinde.** Birlik önizlemesi ile düzenleme ayrı; "Tabloda Düzenle" seçili kaydı taşımıyor (`character/index.tsx:1-9, 493-500`; `tables/index.tsx:283`). → Tek panelde düzenleme (KARARNAMELER birleştirme maddesi).
2. **Kayıt oluşturma / çoğaltma / silme yok (tüm tablolar).** Backend yalnız var olan bildirime splice yapar; bildirim yoksa hata (`table_records.rs:1018-1027`). Morgh: şablondan yeni birlik/eşya ekleme (Belge; Forum #1,#7). → `new … like <şablon>` oluşturma, çoğaltma, onaylı silme uçları + arayüz.
3. **Bayrak ve garanti onay kutuları yok.** `troop_flags` serbest metin (`tables/index.tsx:380-393, 528`); Morgh bayraklar + 6 garanti kutusu (SS; Belge). → `flags:` şemasından onay kutusu; garanti ile envanter tutarlılık uyarısı.
4. **Envanter yönetimi yok.** Ekleme (filtreli eşya listesinden), silme, yukarı/aşağı sıralama, 64 yuva gösterimi yok; yalnız serbest metin + salt liste (`tables/index.tsx:389`; `character/index.tsx:562-638`). Morgh'un en merkezî iş akışı (Rehber; SS; Belge).
5. **42 beceri ızgarası ve 7 silah yetkinliği ham sayı kutuları.** `bits` parçaları tek düz ızgarada, 18 `reserved_*` dahil; etiket, sınır (4 bit→0–15), Türkçe ad, açıklama yok (`tables/index.tsx:401-477`; `troops.toml:160-422`). Morgh: beceri menüsü (Rehber; Belge; SS).
6. **Öznitelik/seviye, terfi yolu (2), fraksiyon, yüz kodu için tipli denetim yok.** Düz metin/ref kutuları; birlik/fraksiyon seçicisi, `none` (`0 · yok`) gösterimi, hedef doğrulama, yüz kodu 1–2 ayrı alanı/önizlemesi yok (`tables/index.tsx:380-393`; `troops.toml:65-67, 423-430, 442-452`; `character/index.tsx` yalnız 5 çip gösterir `:309-318, 504-547`).
7. **Eşya editörü yok.** Mesh listesi ekle/sil/adı değiştir/BRF seçici yok (`meshes` serbest metin, `items.toml:23-30`); tür/bayrak/yetenek/modifier onay kutuları yok (`:33-64, 170-173`; `tables/index.tsx:380-393`); eşya tipine göre istatistik düzeni, `sold_in` seçici, model önizleme yok. Morgh Item Editor (Belge) ve Butter (ModDB) bu kapsamdadır.
8. **Parti / parti şablonu / fraksiyon özel editörü yok.** `party_templates.stacks` şemada `raw` (`party_templates.toml:96-97`) — üye birlik+sayı düzenleyicisi hiç yok; `parties.initial_coordinates`/`stacks` ve `factions.relations`/renk serbest metin (`tables/index.tsx:366-532`). Morgh'un 5 editöründen 3'ü burada yalnız ham tablo; ayrıca beceri kayıtları için de özel görünüm yok (`skills.toml:8-22`).
9. **Arama/navigasyon zayıf.** Tablo araması yalnız `kind.id` (`tables/index.tsx:202-205`); Character araması id/ad (`character/index.tsx:214-221`), fraksiyon filtresi yok (Morgh sol listede fraksiyon filtresi — Rehber; Forum #2); 400 satır tavanı (`tables/index.tsx:29, 690`; `character/index.tsx:27, 392`).
10. **Toplu kaydetme ve kayıt taslağı uyarısı yok.** `Kaydet` yalnız seçili kaydı yazar (`tables/index.tsx:328-361, 603-611`); başka kayıtta kaydedilmemiş taslak varken panelden çıkılmazsa görünür uyarı yok (yalnız kapanış onayı `:286-296`); Morgh'da Update+Save tüm değişiklikleri basar (Belge; Wiki).
11. **Character, Tablo kaydından sonra bayat kalıyor.** Otomatik tazeleme/abonelik yok (`character/index.tsx:199-201, 357-365`; `tables/index.tsx:352`).

### P1 — olgunluk / Morgh ve Butter parity

12. **Kopyala-yapıştır / toplu kopyalama ("copy functions") yok:** fraksiyon, stat, yetkinlik, beceri, eşya, bayrak, yüz bir→çok (Wiki; Forum #3); Butter'ın "eşyayı tüm birliklerde değiştir/sil" işlemi (ModDB) yok.
13. **Geri al / değişiklik geçmişi / kayıt öncesi diff / yedek yok:** Butter History + otomatik yedek + okuma doğrulaması (ModDB); Morgh kaydetme yedeği (Belge); Morgh Update'siz geçiş uyarısı (Belge). Bizde yalnız atomik yazma + TOCTOU var (`table_records.rs:1390-1402`).
14. **Kaydetmeden önce çakışma/kırık referans denetimi yok:** aynı id'nin iki dosyada olması, silinmiş terfi hedefi, envanterde olmayan eşya, garanti/at tutarsızlığı, dosyanın diskte değişmesi ancak kaydetmede hata olarak görünür (`tables/index.tsx:827-831`; `table_records.rs:1322-1401`,`1023-1026`).
15. **Birlik tam 3B önizlemesi yok:** yalnız eşyanın ilk mesh'i statik overlay (`character/index.tsx:1-3, 613`; `BrfMeshScene` `:552`); zırh+at+bayrak iskelet/poz/yüz morph istemiyor (mevcut panel yorumu `:1-3`). Eşya mesh önizlemesi/OpenBRF benzeri görünüm Tablo tarafında yok.
16. **Klavye kısayolları ve komut paleti entegrasyonu yok:** `Ctrl+S` bağlı değil (`App.tsx:421-443`); satırlarda yalnız Enter/Space (`tables/index.tsx:705-711`; `character/index.tsx:406-411`).
17. **Türkçe etiket / alan gruplama / yardım metni yok:** başlıklar ham şema adı, tür etiketi ham `ty` (`tables/index.tsx:414, 494-528`); alanlar anlam grubuna göre değil şema sırasına göre dizilir (`:838-856`); Typescript tarafında enum/ref hedef bilgisi DTO'ya hiç taşınmıyor (`table_records.rs:633-658`).
18. **Dış dosya değişikliği izleyici yok:** yalnız `Yenile` düğmesi (`tables/index.tsx:594-601`; `character/index.tsx:357-365`); harici düzenleyici/derleme sonrası bayat veri.

### P2 — konfor ve ileri seviye

19. **Listede satır içi hızlı düzenleme, çoklu seçim, toplu işlem (satır kopyala/taşı, tablolar arası karşılaştırma) yok.**
20. **Kayıtları sabitleme/çoklu sekme/yer imi yok** (ör. iki birliği yan yana karşılaştırma; birlik ağacı görünümü yok).
21. **Yüz kodu üretici/oyun içi Ctrl+E köprüsü yok** (Belge: yüz kodu oyunda Ctrl+E ile üretilir); otomatik yüz denemesi/önizleme yok.
22. **Panelden "Derle ve Oyna" tek akışı yok:** Derle (`TitleBar.tsx:416`; `App.tsx:436-438`) ve Oyna (`play/index.tsx:1-3`) ayrı panellerde.
23. **Değişiklik geçmişi dosyası / yedek sürüm rotasyonu / dışa aktarma (JSON, diff patch) yok.**
24. **Birlik istatistiğinden türetilmiş özet ya da otomatik denge uyarıları yok** (ör. Morgh Wiki'nin autocalc=0 uyarısı gibi mod-özgü notlar; oyun içi kural ipuçları).
25. **"Warband Tweaks"/TweakMB tarzı oyun ayarı düzenleme bu panelin kapsamı dışı** (ayrı iş; bu denetimde yalnız doğrulama notu).

---

## 6. Doğrulanamayanlar ve kaynak sınırları

- `mircon.de` canlı siteleri (resmî ana sayfa/hızlı belge) bu oturumda erişilemedi (HTTP 404/499); içerik Wayback 2016 kopyasından okundu. Resmî forum konusu canlıda HTTP 403 veriyor; Wayback 2016 kopyası okundu. Nexus sayfası ve Mr-Blondie deposu canlı doğrulandı.
- Morgh binary'leri çalıştırılmadı (kapalı kaynak, lisans yok; `warband-tools.md:3`); ekran görüntüleri incelenmedi (Nexus 0 görsel, Fandom görselleri tembel yüklenen placeholder). Bu yüzden **64 envanter yuvası**, **42 beceri ızgarasının tam yerleşimi**, **6 garanti kutusunun birebir adları** ve **Morgh'da ayrı beceri editörü olup olmadığı** web metinleriyle birebir doğrulanamadı; sahibinin ekran görüntüsü ve Belge/Rehber tarifi esas alındı.
- "Warband Tweaks" adlı araç doğrulanamadı; TweakMB'nin kayıt editörü olduğuna dair kanıt yok (ayrı ince ayar aracı olarak anılıyor).
- Butter Troops Editor'ün lisansı/kaynağı ModDB sayfasında belirtilmemiş; yalnız özellik listesi (davranış referansı) kullanıldı, kod/uygulama incelenmedi.
- Bizim kodda her iddia dosya:satır ile verildi; test/derleme çalıştırılmadı (görev kuralı: cargo yok, yalnız okuma).
