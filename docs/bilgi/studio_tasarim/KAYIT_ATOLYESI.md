# Kayıt Atölyesi — Tasarım (S05 · ONAY)

> **Görev:** S05 [T] P0 — Kayıt Atölyesi tasarımı (Morgh paritesi + UW artıları) (`UW_GOREV_BANKASI.md:95-108`).
> **Durum:** **ONAY bekleyen tasarım önerisi.** Yalnız tasarımdır: kod yazılmadı, hiçbir kaynak dosya değiştirilmedi, derleme/oyun denemesi yapılmadı. Onaydan sonra S06 (birlik), S07 (eşya), S08 (parti/fraksiyon/beceri/görev/sahne nesnesi), S09 (toplu düzenleme + karşılaştırma) yapım görevleri açılır (`UW_GOREV_BANKASI.md:109-126`).
> **Ölçü:** KARARNAMELER "Maksimum kapsam" (`.evrim/otonom/KARARNAMELER.md:357-358`) — olgun araçtaki her özellik ya bu tasarımda karşılanır ya "alınmadı / uyarlandı, nedeni" tablosunda gerekçelenir.
> **Kanıt biçimi:** `dosya:satır`; dış kaynaklarda kaynak adı + `birlik_esya.md` / `genel_yapi.md` satırı. Doğrulanamayan her şey açıkça **"doğrulanamadı"** diye işaretlidir. Tasarım kararları "öneri / karar" diye ayrılır; kanıt gibi yazılmaz.
> **Lisans:** Morgh ve Butter kapalı kaynak — yalnız davranış / alan listesi / iş akışı / yerleşim referansı, kod veya binary yok. Mutagen **GPL-3.0-only**, xEdit **MPL-2.0** — yalnız fikir düzeyinde yararlanılır, kod kopyalanmaz (`birlik_esya.md:5,20,265`; `ozet_ekosistem.md:10,33-35`; `mutagen.md`; `tes5edit.md`). `Module_system 1.171/` ve `kit-meta/` bu görevde salt okunurdu.

---

## 0. Karar özeti

1. **Tek atölye, üç sütun, tek yazma yolu.** Salt-okur "Karakter Stüdyosu" (`studio/src/panels/character/index.tsx:1-9,496-499`) ile ham "Tablo Editörü" (`studio/src/panels/tables/index.tsx:1-6`) **Kayıt Atölyesi**'nde birleşir: **solda filtreli liste, ortada türe özel form, sağda ilişkiler + önizleme rayı**; altta kaynak önizleme/fark ve uyarılar. `tables` motoru kanonik kalır (`table_project_records`, `table_save_record_fields`; `studio/src-tauri/src/lib.rs:92-93`), `character` ayrı dock paneli olmaktan çıkar (`genel_yapi.md:143` Karar A; `genel_yapi.md:133`).
2. **27 tablonun hepsi burada; hiçbiri erişimden düşmez.** Üst sekmeler: **Birlikler · Eşyalar · Parti Şablonları · Partiler · Fraksiyonlar · Beceriler · Sahne Nesneleri · Görevler · 27 Tablo (ham)**. Son sekme bugünkü 27 tablo erişimini korur; diğer 19 tablo da orada şema-güdümlü, gruplu, tipli formla açılır (§6).
3. **Formlar şemadan üretilir; elle alan listesi yazılmaz.** 27 şema `kit-meta/records/*.toml` dosyasından `include_str!` ile gömülüdür (`table_schemas.rs:13-41`). Backend DTO'su bugün yalnız `name/ty/optional/parts` taşır (`table_records.rs:633-658`); `id_prefix`, enum listeleri, bayrak adları, varsayılanlar ve `asset_kind` S06'da DTO'ya eklenir (§5.1, §7).
4. **Düzenlenen şey doğrudan `.uw` kaydıdır.** Mevcut `new … like …` / `override …` bildirimi byte aralığı splice'ı ile cerrahi yazılır: yorum ve dosyanın kendi yazımı korunur, aday yeniden ayrıştırılıp kayıt katmanına (`patch_new_record` / `patch_record_entry`) doğrulatılır, dosya diskte değiştiyse iptal edilir, atomik yazılır (`table_records.rs:856-862,1320-1403`; `commands.rs:3041-3043`). Yeni kayıt/override **oluşturma** bugünkü backend'de yoktur (`table_records.rs:1018-1027`; `lib.rs:92-93`); S06 bunu ekler (§5.1).
5. **Yeni kayıt = `new <tür> <id> like <Native taban>`**, istenirse `like none` (şemadan sıfırdan; zorunlu alanlar yazılmadıkça kayıt katmanı reddeder; `crates/uw_record_patch/src/lib.rs:251-295,391-403`). Native kaydını düzenlemek = `override <tür>.<id> { yazılan alanlar }` (`DIL_V1.md:373-394`). `like` tabanı kit atlasından çözülür (`uw_record_patch/src/lib.rs:338-355,425-472`); proje içindeki bir `new` kaydını `like` tabanı yapmak bugünkü katmanda yoktur → **Çoğalt**, kaynağın `like` tabanını ve yazılan alanlarını kopyalayan yeni bir taslak üretir (§5.2).
6. **Kilit ve kayıt uyumu uyarısı kaydetmeden önce görünür** (§5.3). Derleyici sözleşmesi (satır 9–12): yeni kayıt tablonun sonuna eklenir, yeri/numarası `slots.lock [new_<tablo>]` ile kilitlidir, mevcut numaralar değişmez → sessiz; kayıtlı kaydı silmek derlemede yer tutucu bırakır + uyarı verir; kaynakta sıralamayı değiştirmek numarayı değiştirmez (kilit kazanır); `override` id'yi korur, kit parmak izi değişince `native.lock` derlemeyi durdurur (`crates/uw_cli/tests/save_effect.rs:60-175,417-492`; `ARCHITECTURE.md:60`). Atölye kendi başına "kayıt güvenli" iddiası kurmaz; derlemenin kayıt etkisi raporunu (`save_break_sal_e04.rs:1-9`) ve CHECKUP oyun deneyini gösterir.
7. **UW artıları:** çoklu seçimle toplu düzenleme (Morgh "copy functions" + Butter "eşyayı tüm birliklerde değiştir"; `birlik_esya.md:16,20,63,82`), iki kaydı yan yana karşılaştırma (alan bazlı fark; xEdit LCS fikri `tes5edit.md:19`), geri al/yinele + kaydı geri al (Butter History, `birlik_esya.md:20`), Kodu Aç (`store.tsx:253`; `character/index.tsx:489`), klavye kısayolları, Türkçe etiket ve açıklamalar.
8. **Kapsam sınırı:** Diyalog/menü ağaç yazımı **Hikâye Atölyesi**'nin (S10), harita/sahne yerleşimi **Harita & Sahne**'nin, model/doku denetimi **Varlık**'ın, iskelet/animasyonla giydirme önizlemesi **S27**'nin işidir. Kayıt Atölyesi bu kayıtların kanonik alan düzenleyicisidir ve ilgili atölyeye "orada aç" bağlantısı verir (`genel_yapi.md:133,143-148`).

---

## 1. Kaynaklar, lisans ve doğrulama durumu

### 1.1 Kullanılan kaynaklar

| Kaynak | Ne için | Durum / lisans | Kanıt |
|---|---|---|---|
| `docs/bilgi/studio_denetim/birlik_esya.md` | Morgh özellik matrisi, iş akışı farkları, mevcut kod haritası, eksik listesi | Bu depoda canlı denetim (2026-12-19), salt okuma | `birlik_esya.md:1-5,39-266` |
| `docs/bilgi/studio_denetim/genel_yapi.md` | Panel envanteri, birleştirme kararları (A, C, E), kabuk/kısayol, topluluk araçları | Bu depoda canlı denetim; davranış iddiaları statik okuma | `genel_yapi.md:5,45-199` |
| `Morgh's Mount&Blade WB/WFAS Editor` v1.40 | Troop, Item, Parties, Party Templates, Faction editörlerinin alanları ve iş akışı | **Kapalı binary, lisans yok**; binary çalıştırılmadı, kaynak/disassemble yok. Yalnız davranış referansı | `birlik_esya.md:5,13-17`; `warband-tools.md` ("Ne yapar", "Lisans ve kod alınabilir mi") |
| `Butter Troops Editor` v1.1 | History + geri al, otomatik yedek, eşyayı tüm birliklerde değiştir/sil, OpenBRF önizleme | **Kapalı, lisans belirsiz**; yalnız özellik listesi | `birlik_esya.md:20,265` |
| `HokieBT Unofficial Troop Editor` v1.9 | TXT birlik alanları, yeni birliğin dosya sonuna eklenmesi, Ctrl+M tazeleme | Açık kaynak denmiş; lisans metni sayfada görülmedi → kod alınmaz | `birlik_esya.md:19` |
| `Prophesy of Pendor 3 Wiki — Morgh's Editor` | İş akışı (Update troop → Save changes), copy functions, yeni oyun uyarıları | Canlı viki sayfası | `birlik_esya.md:16,123` |
| `Steam rehberi alex — Troops` | Troop Editor yerleşimi: fraksiyon listesi, iki terfi kutusu, Items sağda, Skills ortada | Canlı rehber | `birlik_esya.md:17` |
| `Mutagen` raporu | Kayıt anahtarı, kazanan override/provenance, bağlantı önbelleği, overlay ↔ mutable, kopya mı ezme mi | **GPL-3.0-only** → yalnız kavram; kod/bağımlılık yok | `docs/acikkaynakarastirma/repolar/mutagen.md`; `ozet_ekosistem.md:10,33,91` |
| `TES5Edit (xEdit)` raporu | Kayıt farkı (LCS/Myers), satır kopyalama planı, çatışma durumları, günlük çözümleyici | **MPL-2.0** (+ `wbDiff` freeware şartı) → yalnız fikir/yerleşim | `docs/acikkaynakarastirma/repolar/tes5edit.md`; `ozet_ekosistem.md:10,33,90` |
| `Mr-Blondie/Warband-Tools` raporu | Morgh/TweakMB/SaveGame Editor arşivinin lisanssız olduğunun kanıtı; kaynak içermez | Lisanssız arşiv; binary çalıştırılmaz, kopyalanmaz | `docs/acikkaynakarastirma/repolar/warband-tools.md` |
| `docs/acikkaynakarastirma/ozet_ekosistem.md` | Lisans tablosu, iş akışı eşlemesi (fark, çakışma), ekosistem özeti | Sentez raporu | `ozet_ekosistem.md:10,30-35,169-171` |
| `docs/meclis/v2/DIL_V1.md` §12, §15 | `new`/`like`/`override`/`before`, kilit ailesi, kayıt etkisi, `none` | **Tek geçerli dil şartnamesi** | `DIL_V1.md:348-394,422-434` |
| `docs/ARCHITECTURE.md`, `docs/KNOWLEDGE.md` | `slots.lock` format 2, `native.lock`, taşıma/rename kuralı | Yaşayan bağlam belgeleri | `ARCHITECTURE.md:56,60,69-70`; `KNOWLEDGE.md:7` |
| `kit-meta/records/*.toml` (27 dosya) | Alanlar, tipler, parçalar, enum'lar, önekler, `asset_kind` | Salt okunur şema; bu belgede satırları 2026-12-19'da sayıldı | `table_schemas.rs:13-41`; §6 |
| `crates/uw_record_patch/src/lib.rs`, `crates/uw_cli/tests/save_effect.rs`, `save_break_sal_e04.rs` | `like` çözümleme, `like none`, kayıt etkisi satırları | Kayıt katmanı ve test sözleşmeleri | ilgili satırlar metinde |
| `examples/company/features/world.uw` vb. | `new troop … like …`, `new quest`, `new scene_prop`, `override menu` örnekleri | Derlenen örnek projeler | `world.uw:15-18`; `contracts.uw:306`; `alex/features/tree.uw:5`; `praven_start.uw:7` |

### 1.2 Lisans sınırı (bu belgeye ve yapıma bağlayıcı)

- **Morgh / Butter / HokieBT / WPS:** kapalı veya lisansı belirsiz araçlar. Bu belgede yalnız **alan adı, iş akışı, yerleşim, özellik varlığı** aktarılır; hiçbir kod, metin, ikon, çeviri dizgesi veya binary alınmaz. Kaynak kod yoktur; "temiz oda" davranış tarifi yeterlidir (`birlik_esya.md:5`; `warband-tools.md`).
- **Mutagen (GPL-3.0-only):** yalnız kavramlar bizim sözcüklerimizle kullanılır: kayıt kimliği, birden çok tanımın görünmesi, bağlantı indeksi, tembel okuma / açık düzenleme ayrımı, kopya ≠ ezme (`mutagen.md` "Lisans ve kod alınabilir mi", "Riskler ve tuzaklar"). C# kodu, NuGet paketi, satır satır çeviri yok.
- **xEdit (MPL-2.0 + `wbDiff` freeware):** yalnız "kayıt farkı görünümü, satır kopyalama planı, çatışma işaretleri, günlük çözümleyici" fikirleri; Pascal kodu yok (`tes5edit.md`; `ozet_ekosistem.md:10,90`).
- **VS Code (MIT) / Creation Kit (kapalı doküman):** yerleşim ilkeleri (katalog + filtre + önizleme, dock'lanabilir paneller, taban ↔ örnek ayrımı) yalnız `genel_yapi.md:120-122` üzerinden aktarılır; kod yok.
- **TaleWorlds kiti:** `Module_system 1.171/` salt okunur; bu belgede yalnız `header_troops.py:23-30` gibi sabit kanıtları okundu, hiçbir dosya değiştirilmedi.

### 1.3 Doğrulanamayanlar ve kaynak sınırları

| Konu | Durum | Kanıt / sonuç |
|---|---|---|
| Morgh binary'sinin ekranı ve çalışması | **Doğrulanamadı** — çalıştırılmadı, ekran görüntüleri incelenmedi (Nexus 0 görsel; Fandom görselleri tembel yükleme) | `birlik_esya.md:24,262-263` |
| Morgh'da 64 envanter yuvası, 42 beceri ızgarasının birebir yerleşimi, 6 garanti kutusunun adları | Web metinleriyle **doğrulanamadı**; yalnız sahibinin ekran görüntüsü + Belge/Rehber tarifi | `birlik_esya.md:24,263`. Kit `header_troops.py:23-30` **8** garanti bayrağı tanımlar (`armor, boots, gloves, helmet, horse, shield, ranged, polearm`; `kit-meta/easy/constants.json` içinde `tf_guarantee_*`). Atölye 8'inin hepsini gösterir. |
| Morgh'da ayrı **Beceri** editörü | **Doğrulanamadı** — resmî hızlı belge 5 editör sayıyor: Troop, Item, Faction, Parties, Party Templates | `birlik_esya.md:15,91`. |
| Morgh'da **Sahne Nesnesi** ve **Görev** editörü | **Doğrulanamadı** — adı geçen 5 editör arasında yok | `birlik_esya.md:15,91,233`. Bu üçünde ölçü şema alanları + genel tablo kalitesi + topluluk araçlarıdır. |
| Morgh'da kayıtlı kayıt **silme** | Forum #7'de "eklenecek" denmiş; son sürümde çalıştığı **doğrulanamadı** | `birlik_esya.md:50`. |
| Butter lisansı / kaynağı | Belirsiz; yalnız özellik listesi ModDB sayfasından | `birlik_esya.md:20,265` |
| "Warband Tweaks" adlı kayıt editörü | **Doğrulanamadı** — bu adla araç bulunamadı | `birlik_esya.md:22` |
| Bizim kodun gerçek Tauri penceresinde davranışı | Statik kod okumaya dayanır; uçtan uca pencere testi yapılmadı | `genel_yapi.md:5`; `birlik_esya.md:266` |
| `item_stats` parça sayısı | Denetim "18 parça" der (`birlik_esya.md:77`); `kit-meta/records/items.toml:73-168` bugün **15 parça** sayar (`head_armor … abundance`). Bu belge şemayı esas alır; sayı formda şemadan üretilir. | §6.1.2 |
| Eşyada **çoğul ad** | Morgh Belgesi "plural name" diyor (`birlik_esya.md:75`), bizim `items.toml:13-185` şemasında çoğul ad alanı **yok**; şema/kit atlas farkı doğrulanmalı. Formda çoğul ad kutusu açılmaz. | `birlik_esya.md:75` |
| `party_templates.stacks` | Şemada `raw` (`party_templates.toml:92-97`; `birlik_esya.md:89,233`). Kit yorumu `(troop, min, max[, member flags])` der, ama "records core'da tuple eleman türü yok" (`party_templates.toml:92-93`). Tipli üye düzenleyici **bugün açılamaz**; §6.1.3 ve §8. | `party_templates.toml:92-97` |
| Renk / ikon sayısal kodlamaları (`factions.faction_color`, `party_flags.icon`, `menus.flags.text_color`) | Kodlama biçimleri (ör. 0xRRGGBB) bu belgede **doğrulanamadı**; form sayısal değer + önizlemeyi ancak S08 kit verisiyle doğruladıktan sonra açar. | §6.1.4, §6.1.5, §6.2.13 |
| `uw rename` komutunun **kayıt kimliği** (troop/item id) taşıması | **Doğrulanamadı**; `ARCHITECTURE.md:56` modül adı taşımasını, `KNOWLEDGE.md:7` elle taşımanın kırılmasını anlatır. Atölye kayıt id'sini salt okur; değiştirmek isteyene Çoğalt önerir (§5.3). | §5.3 |
| `upgrade_1/2 = none` yazımının kayıt katmanındaki birebir karşılığı | `DIL_V1.md:401` `none` kullanır; temizleme düğmesinin üreteceği metin S06'da kayıt katmanının kabul ettiği biçimle doğrulanmalıdır. | §6.1.1 |
| Eski kayıtta yeni kaydın görünmesi | Motor davranışı; bu tasarımda oyun deneyi yapılmadı. Kayıt etkisi raporu yalnız kilit düzeyini söyler (`save_effect.rs:417-438`); oyun içi sonuç CHECKUP kuyruğuyla kanıtlanır. | §5.3 |

---

## 2. Bugünkü durum ve hedef (özet fark)

Ayrıntılı matris `birlik_esya.md:39-107` ve iş akışı farkları `birlik_esya.md:109-127`'dedir. Aşağısı tasarıma giren çekirdek farklardır.

| Konu | Bugün | Hedef (Kayıt Atölyesi) | Kanıt (bugün) |
|---|---|---|---|
| Panel | Karakter salt-okur önizleme; düzenleme ayrı ham Tablo panelinde; "Tabloda Düzenle" seçili kaydı taşımaz | Tek panel: sekmeler + üç sütun (liste / form / ilişkiler); 27 Tablo (ham) son sekme | `character/index.tsx:1-9,493-500`; `tables/index.tsx:1-6,133,283`; `birlik_esya.md:30-31,48` |
| Backend komutları | Yalnız `table_project_records`, `table_save_record_fields` (61 komutun 2'si) | + kayıt oluşturma, toplu/çok dosyalı işlem, kaydı geri alma (§5.1, §7) | `lib.rs:52-114,92-93`; `api.ts:432-445` |
| Okunan kayıtlar | Yalnız proje `.uw` dosyalarındaki `new … like …` ve kayıt `override` bildirimleri; `like` tabanı atlas'tan; atlas yoksa kalıtım gösterilemez | Aynı + oluşturma taslakları; çift tanım ve kırık referans ön-denetimi | `table_records.rs:600-851,715-780`; `birlik_esya.md:34,211-213` |
| Yazma | Var olan tek bildirime byte aralığı splice'ı; aday yeniden ayrıştırılır, kayıt katmanına doğrulatılır, TOCTOU, atomik; `records/` ve proje dışı reddedilir | Aynı garanti + seçili kayıt / tüm kirli kayıtlar / toplu işlem tek işlemde; her yazım öncesi önizleme ve kilit öngörüsü | `table_records.rs:953-1404`; `birlik_esya.md:34,124` |
| Oluşturma / çoğaltma / silme | Yok (yalnız var olan bildirime yazma) | `new … like …` (veya `like none`) ve `override …` taslağından kayıt oluştur; Çoğalt; yalnız kaydedilmemiş taslağı iptal; kayıtlı kayıt silinmez | `table_records.rs:1018-1027`; `birlik_esya.md:49-50` |
| Form | Tek tip ham form: `bits` parçaları düz sayı kutusu ızgarası, diğer her şey serbest metin; ham şema adları; tür etiketi ham `ty` | Şemadan üretilen tipli, gruplu, Türkçe form: onay kutuları, enum seçiciler, ref seçiciler, 64 yuvalı envanter, 42 hücreli beceri ızgarası, 7 yetkinlik, tür'e göre eşya istatistikleri | `tables/index.tsx:366-531,517-528`; `birlik_esya.md:51-59,72-90,245` |
| Arama / filtre / liste | Tablo'da yalnız `kind.id` araması, fraksiyon filtresi yok, listede 400 kayıt çizim tavanı | id + ad + çoğul + tür/etiket araması, fraksiyon/tür çipleri, sanallaştırılmış liste (çizim tavanı kalkar), `Tümü / Yazılanlar` korunur | `tables/index.tsx:29,202-205`; `character/index.tsx:27,214-221,392`; `birlik_esya.md:47,98,234` |
| Kaydetme | Yalnız seçili kaydın kirli alanları; başka kayıtta kaydedilmemiş taslak varken görünür uyarı yok; hatalar ancak kaydetmede | Seçili kaydı kaydet + tüm kirli kayıtları tek işlemde kaydet; kayıt sayacı, taslak noktaları, çıkış onayı; kaydetme öncesi kaynak farkı ve kilit öngörüsü | `tables/index.tsx:266-296,328-361,603-611,827-831`; `birlik_esya.md:62,123-126,235` |
| Kalıtım | `yazılan` / `kalıtım` etiketleri ve `Tümü / Yazılanlar` var (UW artısı) | Korunur + alan bazında "Kalıtıma döndür" ve "tabanla karşılaştır" | `tables/index.tsx:417-418,511,786-802`; `birlik_esya.md:99,212` |
| Bayat veri | Yalnız `Yenile` düğmesi; kaydettikten sonra diğer panel eski değeri gösterir | Kaydettikten sonra tüm atölye taze; F5; dış değişiklikte kaydetme öncesi uyarı (TOCTOU zaten var) | `character/index.tsx:199-201,357-365`; `tables/index.tsx:353,594-601`; `birlik_esya.md:104,125,236,246` |
| Toplu işlem / karşılaştırma / geri al | Yok | §5.4, §5.5, §5.6 | `birlik_esya.md:63,66,240-241,250-252` |
| Kısayol / komut | Panel içi yalnız satır seçimi; genel Ctrl+K, Ctrl+Shift+P, Ctrl+B, Ctrl+Shift+F, Ctrl+Shift+B; Tablo'da Ctrl+S bağlı değil | Panel kısayolları + komut kaydı (§4.6) | `App.tsx:377-392`; `birlik_esya.md:102,192,244` |

---

## 3. Olgun araçlardan alınan özellik listesi

### 3.1 Morgh — editör editör alan envanteri

Kanıtlar: `birlik_esya.md` §0–§2 (Belge = resmî hızlı belge Wayback kopyası; Rehber = Steam alex rehberi; Wiki = PoP3 Fandom; Forum = TaleWorlds konusu Wayback; SS = sahibinin ekran görüntüsü; Nexus sayfası). Satır numaraları `birlik_esya.md`'dedir.

**Troop Editor (`birlik_esya.md:43-66`)**

| Morgh alanı / özelliği | Kanıt | Kayıt Atölyesi karşılığı |
|---|---|---|
| Tüm birliklerin sol listesi, arama + fraksiyona göre filtre | Rehber, Forum #2; `:14,47` | Sol liste: ad/id/çoğul arama + fraksiyon filtresi (§4.2, §6.1.1) |
| ID, ad, çoğul ad ayrı alanlar | Belge; SS; `:15,51` | Kimlik grubu: id (salt okur), Tekil Ad, Çoğul Ad (§6.1.1) |
| 2 terfi yolu, adın sağında iki açılır kutu, `0. no upgrade` | Rehber; Belge; SS; `:17,52` | Terfi 1 / Terfi 2 aranabilir birlik seçici + `0 · yok`; kendine/döngüye terfi uyarısı; sağda terfi ağacı (§6.1.1) |
| Fraksiyon seçimi | Belge; SS; `:53` | Aranabilir fraksiyon seçici (renk noktası + ad) |
| INT/STR/AGI/CHA + seviye sayı alanları | Belge; SS; `:54` | Seviye, Güç, Çeviklik, Zekâ, Karizma: sayı + artır-azalt, 8-bit sınır; 3'ün katı önerisi uyarısı (`:143`) |
| 7 silah yetkinliği | Belge; SS; `:55` | 7 etiketli değer + çubuk (Tek El, İki El, Mızrak, Okçuluk, Arbalet, Atma, Ateşli), 10-bit sınır |
| Beceri menüsü (ortada, Proficiencies altında, Flags üstünde) | Rehber; Belge; SS; `:17,56` | 6×7 = 42 hücre; 24 adlı Türkçe etiket; 18 ayrılmış yuva katlanmış; 4-bit → 0–15 |
| Bayrak onay kutuları | Belge "Set the flags"; SS; `:57` | `troop_flags` içindeki `tf_*` bayrakları onay kutusu; cinsiyet radyosu (Erkek varsayılan / Kadın = `tf_female`; `header_troops.py:11` kanıtı `kit-meta/easy/constants.json`: `tf_female = 1`) |
| 6 garanti kutusu (zırh, kask, eldiven, çizme, at, kalkan) | SS; `:58,146` | Kit'teki **8** `tf_guarantee_*` bayrağı: zırh, kask, eldiven, çizme, at, kalkan, menzilli (`ranged`), mızrak (`polearm`) (`header_troops.py:23-30`). Envanterle tutarlılık uyarısı (`:146`) |
| Envanter: yuva listesi, yukarı/aşağı/sil, 64 yuva | SS; Rehber; `:24,59` | Sağ rayda "Envanter (n/64)" düzenleyicisi: ▲ yukarı, ▼ aşağı, ✕ sil, 👁 3B; her satırda sıra no, eşya adı/id, özet |
| "Available Items" filtresi + "Add selected item to inventory" | Rehber; Belge; SS; `:17,60` | "Eşya Ekle +" paleti: ad/id arama, tür çipleri, özet satırı, çift tık/Enter/Ctrl+Enter ile ekle |
| Yüz kodu 1–2 | Belge; SS; `:61` | Yüz 1 / Yüz 2 sayı alanları; "oyun içi Ctrl+E ile üretilir" yardımı (`:61,148`) |
| Update troop → Save changes; kaydetmeden kayıt değiştirince uyarı; yedek | Belge; Wiki; Rehber; `:15,62,66` | Tek adım: alan düzenlemesi anında taslak, `Kaydet (n)` / `Tümünü Kaydet`; kirli nokta + çıkış onayı + geri al; her yazım atomik (§5.1, §5.6) |
| Şablondan yeni birlik (Add + şablon) | Belge; Forum #1,#7; Wiki; `:49` | `+ Yeni` diyaloğu: `new troop.<id> like <Native taban>` veya `like none` (§5.2) |
| Copy functions: fraksiyon, stat, yetkinlik, beceri, eşya, bayrak, yüz; bir → çok birlik | Wiki; Forum #3; `:16,63` | Toplu düzenleme: kopyala / ayarla / bayrak / liste / referans değiştir (§5.4) |
| Silme | Forum #7'de "eklenecek", son sürüm **doğrulanamadı**; `:50` | Kayıtlı kayıt silinmez (kimlik = sıra; `DIL_V1.md:383`); yalnız kaydedilmemiş taslak iptal edilir (§5.3) |
| Klavye kısayolları | Belge'de geçmiyor; `:102` | UW önerisi: §4.6 (Morgh'ta doğrulanmış kısayol yok) |

**Item Editor (`birlik_esya.md:68-82`)**

| Morgh alanı / özelliği | Kanıt | Kayıt Atölyesi karşılığı |
|---|---|---|
| Ayrı Item Editor; şablondan yeni eşya; "mevcut yapıyı asla silme" kuralı | Belge; `:72-73` | Eşyalar sekmesi; `+ Yeni` (`like` / `like none`); kayıtlı kayıt silinmez (§6.1.2, §5.2) |
| ID, ad | Belge; `:74` | Kimlik grubu |
| Çoğul ad | Belge'de geçiyor; bizim `items.toml` şemasında **yok** (`:75`) | Gösterilmez; fark §1.3'te "doğrulanamadı / şema-kit farkı" olarak açık |
| Bayrak, yetenek (capabilities), modifier onay kutuları, type flag, `merchandise` uyarısı | Belge; `:76` | `item_flags` (tür seçici + kalan bit onay kutuları), `item_capabilities` (3 maskeli grup enum + tek bitler), `modifier_bits` onay kutuları; `itp_merchandise` uyarı bandı (bayrak adı kitte doğrulanır) |
| value, stats, abundance (tip'e göre değerler) | Belge; Butter; `:77` | Değer + `item_stats` 15 parça; tür'e göre öne çıkanlar + "Diğer alanlar" katlanmış bölüm; `abundance` = Bolluk |
| Mesh combo: ad değiştir + Update, mesh ekle/sil | Belge; `:78` | Mesh listesi satırları: ad metni + sayısal değer, ▲▼✕, BRF mesh seçici, 3B önizleme |
| Satıldığı fraksiyonlar (`sold_in`, "faction appearance") | Belge; Wiki; `:79` | Fraksiyon çipleri (ekle/çıkar), `list:ref:factions` |
| Item trigger'ları (çoklu trigger) | Forum v1.38 değişikliği; Belge; `:80` | `triggers` ham alan: gelişmiş kod kutusu + "Kodu Aç" |
| Model önizleme (Butter: OpenBRF ile) | ModDB; `:81` | Sağ ray "Önizleme": `BrfMeshScene` + "Varlık Atölyesi'nde Aç" |
| Bir eşyayı tüm birliklerde değiştir/sil (Butter) | ModDB; `:82` | Sağ ray "Bu eşyayı kullananlar": "Tüm birliklerde değiştir" (referans değiştir) / "Tüm envanterlerden çıkar" (§5.4) |

**Parties, Party Templates, Faction (`birlik_esya.md:84-90`)**

| Morgh alanı / özelliği | Kanıt | Kayıt Atölyesi karşılığı |
|---|---|---|
| **Parties:** ID, ad, fraksiyon, X/Y, bayraklar, ikon maskesi, hedef parti listesi | Belge; `:88` | Partiler sekmesi: kimlik, fraksiyon, `initial_coordinates` X/Y (milli) + "Haritada Seç", `party_flags` parçaları (ikon, bayraklar, carry_goods, carry_gold), `ai_behavior`, `ai_target`, `stacks`, `direction` (§6.1.4) |
| **Party Templates:** ID, ad, fraksiyon, kişilik (agresiflik/cesaret/…), üyeler (birlik + sayı), loot; yeni eklemek modül sistemi | Belge; `:15,89` | Parti Şablonları sekmesi: kimlik, `party_flags`, menü/fraksiyon, `personality` (cesaret, saldırganlık, haydutluk), `stacks` (şema engeli: `raw` → ham + şema önerisi; §6.1.3) |
| **Faction:** ID, ad, renk, ilişkiler; yeni eklemek modül sistemi | Belge; `:90` | Fraksiyonlar sekmesi: kimlik, bayraklar (`always_hide_label`, `max_player_rating`), `coherence`, `relations` (fraksiyon + milli değer satırları), `ranks`, `faction_color` (§6.1.5) |
| **Skill:** Morgh'da ayrı editör **doğrulanamadı** | `:91` | Beceriler sekmesi şema alanlarıyla: `name`, `description`, `maximum_level`, `skill_flags` (taban öznitelik enum'u + parti/pasif bitleri) (§6.1.6) |
| **Scene Prop / Quest:** Morgh'da editör **doğrulanamadı** | `:15,91` | Sahne Nesneleri (`scene_prop_flags` tür enum'u + bayraklar, `mesh_name`, `physics_object_name`, `triggers`) ve Görevler (`quest_name`, `quest_flags`, `description`) sekmeleri (§6.1.7, §6.1.8) |
| Morgh TXT modu: `troops.txt`, `factions.txt`, `parties.txt`, `party_template.txt`, `item_kinds1.txt`; Modül Sistemi modu: `module_items.py`, `module_troops.py`, `module_party_templates.py` | Nexus; `genel_yapi.md:105` | **Alınmaz:** UW yalnız `.uw` derler; üretilen `records/` salt okunurdur (`table_records.rs:998-1004`). Tek kaynak `.uw`'dir. |

### 3.2 Topluluk araçlarından ve IDE'lerden alınanlar

| Kaynak | Alınan özellik / fikir | Nerede | Kanıt |
|---|---|---|---|
| Butter Troops Editor (kapalı) | Eşyayı tüm birliklerde değiştir/sil; History + geri al; kayıt sonrası okunabilirlik doğrulaması; otomatik yedek; OpenBRF benzeri önizleme | §5.4 (referans değiştir), §5.6 (geri al/kaydı geri al), §5.1 (her kayıttan sonra tüm listeyi yeniden okuma + doğrulama zaten var: `tables/index.tsx:353`), §6.1.1-2 önizleme. Ayrı yedek dosyası **alınmaz**: atomik yazım + geri al + Team paneli git diff (`birlik_esya.md:66,104`) | `birlik_esya.md:20,82,241` |
| HokieBT Unofficial Troop Editor | Yeni birliğin dosya sonuna eklenmesi; Ctrl+M tazeleme notu | Yeni kayıt sona eklenir (UW kilidi zaten böyle: `save_effect.rs:417-438`); `F5` tazeleme | `birlik_esya.md:19,102` |
| PoP3 Wiki (Morgh iş akışı) | Update → Save tek formda; copy functions; "yeni oyun gerekir" tarzı topluluk notları | Tek adım taslak + Kaydet; copy functions → toplu düzenleme; kayıt uyumu iddiası **yalnız** derleme raporu + CHECKUP ile | `birlik_esya.md:16,123` |
| Mutagen raporu (GPL, yalnız kavram) | (1) Kayıt kimliği ve çok tanımlılık; (2) "kazanan sürüm" + kaynak/provenance; (3) `LinkCache` → bağlantı/ters-referans indeksi; (4) tembel salt-okunur inceleme ↔ açık düzenleme kipi; (5) kopya (yeni kimlik) ≠ ezme (aynı kimlik); (6) şemadan üretilen tipli kayıt modeli | §4.2 (kayıt anahtarı, çift tanım rozeti), §4.4 (ters ref indeksi, yazan/kalıtım), §5.1 (okuma kipi ↔ taslak), §5.2 (Çoğalt ≠ Native'i Ez), §0-3 (DTO şemadan) | `mutagen.md` "UW'ye somut kazanç" 1-6; `ozet_ekosistem.md:91` |
| xEdit/TES5Edit (MPL, yalnız fikir) | Kayıt farkı görünümü (LCS/Myers fikri), satır kopyalama planı, hücre başına çatışma/çift tanım işareti, günlük çözümleyici | §5.5 (alan + liste satırı farkı; "A'dan B'ye kopyala" planı), §4.2/§5.3 (çift tanım), §4.5 ("Derle ve Oyna" sonuç satırları) | `tes5edit.md` "Ne yapar" 1-4; `ozet_ekosistem.md:90` |
| VS Code (MIT) / Creation Kit (kapalı doküman) | Katalog + metin filtresi + önizleme; dock'lanabilir paneller; taban nesne ↔ örnek ayrımı | Sol liste + filtre; üç sütun + dock'a uyum; "taban (`like`) ↔ yazan kayıt" ayrımı | `genel_yapi.md:120-122,129-155` |
| `genel_yapi.md` Morgh dersi | "Tüm özellikler + bayraklar tek ekranda", kategori → kayıt → detay | Tek atölye + sekmeler + 3 sütun | `genel_yapi.md:105` |

### 3.3 Alınmayanlar / uyarlananlar (neden)

| Morgh / topluluk özelliği | Karar | Neden ve kanıt |
|---|---|---|
| TXT dosyalarını doğrudan düzenleme modu | **Alınmaz** | UW kaydı `.uw`'dir; `.txt` çıktısı derleme ürünüdür, `records/` yazma reddedilir (`table_records.rs:998-1004`). Derleyici doğrulaması + atomik yazım Morgh TXT modunda yok (`birlik_esya.md:101`) |
| 5 ayrı editör penceresi | **Uyarlanır:** tek atölye, üst sekmeler | `genel_yapi.md:143` Karar A; kullanıcı panel değiştirmez |
| Update + Save iki ayrı düğme | **Uyarlanır:** her alan anında taslak, tek `Kaydet (n)` | Taslak bellekte; kirli alan sayısı düğmede; kaydı değiştirince kaybolma riski yok (`tables/index.tsx:298-305,610`; `birlik_esya.md:62`) |
| Kayıtlı kaydı silme | **Alınmaz** (kayıtlı kayıt için) | UW'de kimlik = sıra; silinen kayıt derlemede yer tutucu bırakır + uyarı (`DIL_V1.md:383`; `save_effect.rs:441-465`); kayıtlı `new` kaydını silmek sonraki kayıtların kayıt dosyası uyumunu riske atar. Yalnız kaydedilmemiş taslak iptal edilir. Morgh silmesi zaten doğrulanamadı (`birlik_esya.md:50`) |
| Otomatik yedek dosyası / rotasyon | **Alınmaz** (ayrı tasarım konusu) | Atomik yazım + geri al/yinele + Team paneli git diff; ek yedek dosyası veri kaybı yüzeyini büyütür (`birlik_esya.md:66,104`) |
| Morgh'un TXT'te "yeni oyun şart" genel kuralı | **Alınmaz:** atölye kural koymaz | UW'de kilit düzeyi derleme raporundan gelir (`save_break_sal_e04.rs:1-9`); oyun içi sonuç CHECKUP deneyi ister (`birlik_esya.md:123`) |
| PoP Wiki'nin `autocalc=0` notu | **Alınmaz:** şemada böyle bir alan yok | Moda özgü topluluk notu; uydurulmuş alan eklenmez (Perspektif Anayasası; `birlik_esya.md:16,255`) |
| Morgh'un 6 garanti kutusu | **Genişletilir:** 8 kit bayrağı | `header_troops.py:23-30` 8 bayrak sayar; `birlik_esya.md:24,58,263` |
| Butter'ın otomatik yedeği / dosya doğrulaması | **Kısmen:** kayıt sonrası tüm kayıtları yeniden okuma + doğrulama; otomatik yedek yok | `tables/index.tsx:353`; `table_records.rs:1320-1403` zaten adayı doğrular |
| Mutagen `FormKey` / master / load-order kavramları | **Alınmaz:** Warband tek modül, sıra = tablo sırası + kilit | `mutagen.md` "Model farkı"; Pack/çok modlu birleştirme bu atölyenin kapsamı dışı |
| Büyük dokümanların satır satır kopyası | **Alınmaz:** yalnız Türkçe etiket + kısa yardım cümlesi | §4.3, §5.7 |

---

## 4. Kabuk ve ortak yerleşim

### 4.1 Ana yerleşim (ASCII kroki)

Yerleşim `genel_yapi.md:156-189` kabuğunun içinde yaşar: merkez dock sekmesi **Kayıt Atölyesi**; sağdaki "İlişkiler + Önizleme" rayı, kabuğun ikincil sağ inspector'ı olarak dock edilebilir (dar pencerede "Form | İlişkiler | Kaynak" sekmelerine katlanır). Her türün kendi krokisi §6'dadır; aşağıdaki ortak iskelettir.

```
+----------------------------------------------------------------------------------------------+
| KAYIT ATOLYESI                                                                               |
| [Birlikler] [Esyalar] [Parti Sablonlari] [Partiler] [Fraksiyonlar] [Beceriler]                |
| [Sahne Nesneleri] [Gorevler] [27 Tablo (ham) v]                                              |
| [Ara: ad / id / cogul ...] Fraksiyon:[Tumu v] Tur:[Tumu v] [Tumu|Yazilanlar]                 |
| [+ Yeni (sablondan)] [Cogalt] [Duzenle | Toplu Duzenle] [A | B Kiyasla]   * 3 taslak  ! 1     |
+-----------------------+------------------------------------------------+---------------------+
| LISTE (260-300px)     | FORM (esnek, kaydirilir)                       | ILISKILER (300-420) |
| [ara ...]             | kayit basligi: ad, kaynak dosya:satir, mod    |  Bu kaydi kullanan  |
| > kayit (secili)      | [Kodu Ac] [Kaydet (n)]                         |  Terfi agaci        |
|   Sv.26  override     | +-- Grup 1 --------------------------------+   |  Envanter          |
| o kayit 2             | | Alan [deger]                  (Yazilan)  |   |  Referanslar       |
|   ...                 | | Alan [deger]                  (Kalitim)  |   |  Kodda gecenler    |
|                       | +------------------------------------------+   |  Onizleme (3B)     |
| * taslak noktasi      | +-- Grup 2 --------------------------------+   |                     |
| (!) hata isareti      | | ...                                      |   |                     |
|                       | +------------------------------------------+   |                     |
+-----------------------+------------------------------------------------+---------------------+
| ALT SERIT: [Kaynak Onizleme / Fark] [Uyarilar (n)] [Kilit & Kayit Etkisi]   [Derle ve Oyna]  |
|   features/world.uw:15   +level 26 (kalitim 22)   -> Kaydet: yalniz bu 2 alan islenir         |
+----------------------------------------------------------------------------------------------+
| DURUM: kayit 142 * taslak 3 * secili: 2 kirli alan * atlas bagli * son derleme: sessiz      |
+----------------------------------------------------------------------------------------------+
```

**Yerleşim kuralları (öneri):**

- Sol liste daraltılabilir; 260–300 px. Orta form esnek; sağ ray 300–420 px (envanter paleti açıkken 420'ye kadar genişletilebilir). Pencere < 1100 px ise üç sütun alt alta sekmeye döner: `Form · İlişkiler · Kaynak`.
- Üst sekme çubuğu `birlik_esya.md:137` önerisini genişletir: **9 sekme** (8 özel + `27 Tablo (ham)`). Son sekme içinde 27 tablonun listesi ayrı bir seçici/bölmedir; özel sekmeler de aynı kayıt motorunu kullanır.
- Alt şerit yüksekliği hatırlanır; `genel_yapi.md:187` alt paneli (Sorunlar/Konsol/Test) bu şeridin altında yaşar; çakışmaz.

### 4.2 Sol liste (filtreli liste)

Amaç: Morgh'un "sol listede fraksiyon filtresi + arama" (`birlik_esya.md:14,47`) davranışını tüm tablolara genellemek.

- **Arama:** id, ad, çoğul ad, varsa tür etiketi; büyük/küçük harf duyarsız; Türkçe I/İ/ı/i katlaması. Eşyalarda tür adı da aranır (ör. "kılıç"). Gecikmeli filtre (debounce) ve sonuç sayısı.
- **Çipler / açılır filtreler (tabloya göre şemadan türetilir):** Birlik: fraksiyon, seviye aralığı, `yeni / override`. Eşya: tür (item type enum'u), fraksiyon (`sold_in`). Parti: fraksiyon, şablon, tür (`town/castle/village` — `table_schemas.rs:62-64` notu: `town/castle/village` `parties` tablosudur). Görev: `quest_flags` çipleri. Filtresi olmayan tablolarda yalnız arama kalır.
- **`Tümü / Yazılanlar` geçişi** korunur (`tables/index.tsx:786-802`): `Yazılanlar` yalnız bu projede `new`/`override` ile yazılmış kayıtları gösterir. `Kalıtım` değerleri yalnız seçili kaydın formunda görünür.
- **Satır içeriği:** ad (varsa) + id; sağda seviye/değer gibi tek kısa özet; alt satırda kaynak `dosya:satır` ve mod rozeti (`yeni`, `override`); kirli taslak noktası `*`; doğrulama hatası `!`; kilit/uyarı rozeti (ör. silinmiş sayılan yer tutucu). Bugünkü 400 satır çizim tavanı (`tables/index.tsx:29`; `character/index.tsx:27,392`) sanallaştırmayla kaldırılır.
- **Kayıt anahtarı (öneri):** `(tablo, mod, tür, id, dosya, satır)`. Aynı `(tür, id)` ikinci kez (aynı dosyada ya da başka dosyada) görünürse **"çift tanım"** kırmızı rozeti çıkar; formda "bu kimliği tanımlayan diğer bildirim: dosya:satır" bağlantısı verilir ve **kaydetme engellenir**. Bugünkü sunucu yalnız aynı dosyadaki çoklu bildirimi reddeder (`table_records.rs:1023-1026`); çapraz dosya denetimi S06'da eklenir (Mutagen'in "önceki override'ları görme" fikri; `mutagen.md` kazanç 3).
- **Seçim ve çoklu seçim:** tek tık seçer (orta form açılır). Üst çubuktaki **Duzenle | Toplu Duzenle** anahtarı ya da `Ctrl+Tık` / `Shift+Tık` / satır başındaki onay kutusu çoklu seçimi açar; seçili sayısı düğmede yazar (ör. `Toplu Düzenle (12)`).
- **Karşılaştırma için sabitleme:** satırın bağlam menüsü veya `B olarak sabitle` ile en çok iki kayıt **A** ve **B** olarak sabitlenir (aynı tablodan); üst çubuk `A | B Kiyasla` düğmesi §5.5'i açar.
- **Satır işlemleri (bağlam menüsü):** Kaydı Aç, Kodda Aç (`openEditor(dosya, satır)`), Çoğalt, Sabitle (A/B), Toplu Seçime Ekle, "Bu kaydı kullananlar" (varsa hedef tabloya atla). Kayıtlı kayıt için **Sil yoktur**; kaydedilmemiş taslak satırı için `Taslağı İptal Et`.
- **Klavye:** `↑/↓` gezinir, `Enter` formun ilk alanına odaklanır, `Ctrl+F` aramaya odaklanır, `F5` yeniler (§4.6).
- **Yükleme durumları:** proje değil / decompile klasörü (salt okur bandı; `table_records.rs:660-699`), atlas yok (`atlas_found=false`; `table_records.rs:611-631`), tarama sınırı (`truncated`; `:42-44,837-841`) açıkça yazılır; boş liste "kayıt yok — + Yeni ile başla" der.

### 4.3 Orta form

Form **şemadan üretilir**: her alan `kit-meta/records/<tablo>.toml` kaydındaki `ty`, `optional`, `default`, `parts`, `enums`, `asset_kind` bilgisinden bir denetime eşlenir. Bugünkü panelin ham tablosu (`tables/index.tsx:366-531`) ve ham şema adları (`birlik_esya.md:51,245`) yerine gruplu, Türkçe, doğrulamalı denetimler gelir.

**Alan satırı anatomisi:**

```
+-- GRUP ADI --------------------------------------------- (Yazilan: 3) --+
| Etiket                         [ denetim ]           (Yazilan) [↺]     |
|   kisa yardim / birim / aralik         kaynak: satir  (ipucu)           |
| ! alan hatasi (kayit katmani redderse kirmizi, engelleyici)             |
+-------------------------------------------------------------------------+
```

- **Yazılan / Kalıtım rozetleri:** `new` kayıtta yazılmayan alan `Kalıtım: <like tabanı>` (etkin değer atlas'tan); `override` kayıtta yazılmayan alan `Native (değişmemiş)`; yazılan alan `Yazılan`. Bugünkü `yazılan/kalıtım` etiketleri (`tables/index.tsx:417-418,511,786-802`; `table_records.rs:324-413,442-526`) korunur ve Türkçeleşir.
- **Kalıtıma döndür `↺`:** yazılan alanı bildirim gövdesinden kaldırır (yeni kayıtta `like` tabanına, override'da Native değerine döner). Bu bir taslak işlemidir; dosyaya `Kaydet` anında yansır. Kayıt katmanı, alanın gövdeden çıkarılmasını kabul ediyorsa uygulanır; kabul etmezse hata alan altında gösterilir (S06 sözleşmesi).
- **Kaydet / vazgeç:** Form başlığında kaydın kaynak konumu (`dosya:satır`, bugünkü `file:line` kullanımı `character/index.tsx:483-485`, `tables/index.tsx:803-805`), mod rozeti, `[Kodu Ac]`, `[Kaydet (n)]`. Taslaklar kayıt değiştirince silinmez (bugünkü davranış `birlik_esya.md:62`); kirli noktası ve sayaç görünür.
- **Ranges / doğrulama:** sayısal alanın sınırı tipten gelir: `bits` parçası genişliği `w` → `0..(2^w − 1)` (ör. 4-bit beceri 0–15; 10-bit yetkinlik 0–1023; 8-bit öznitelik 0–255; `skills.toml:20-30`; `troops.toml:77-421`). `number_milli` değerler kullanıcıya ondalıklı gösterilir (ham değer ×1000, `table_records.rs:1440` `record_milli`), hem ondalık hem ham sayı kabul edilir. Form doğrulaması **engelleyici**, kayıt katmanının vereceği hatayı önceden gösterir; iş kuralı uyarıları (§5.7) engellemez.
- **`raw` alanlar:** formda **Gelişmiş (ham metin)** başlığı altında mono yazı alanı + "Kodu Aç"; kayıt katmanı doğrulaması yine zorunlu. `raw` alanlara uydurma yapı denetimi konmaz; tipli düzenleyici yalnız şema tiplendikten sonra açılır (`party_templates.stacks` gibi; §1.3, §8).
- **`asset_kind` alanları:** şemada `kind = "asset"` / `asset_kind = "mesh" | "texture" | "audio" | "material"` işaretli alanlar (`items.toml:23-26`, `sounds.toml:33-37`, `menus.toml:41-44`, `skins.toml:22-92`, `music.toml:15-17`, `dialogs.toml:51-54`, `particle_systems.toml:21-24`, `map_icons.toml:21-23`, `scenes.toml:23-25`, `scene_props.toml:24-26`, `tableau_materials.toml:19-22`, `meshes.toml:22-24`) DTO'dan `asset_kind` taşındıktan sonra "Varlık seçici / 3B mesh önizleme / ses çal / Varlık Atölyesi'nde Aç" düğmesi alır. Bugün DTO bu bilgiyi taşımıyor (`table_records.rs:633-658`).
- **Şemada karşılığı olmayan alan adı yazılmaz:** `new`/`override` gövdesine bilinmeyen ad eklemek UW'de modcunun `var <tür>.<ad>` başlangıç değeridir (`DIL_V1.md:363-364`); bu kod düzenleyicinin işidir. Form bilinmeyen adları kayıt gövdesine eklemez; varsa uyarı gösterir.
- **Türkçe etiket + ham ad:** Birincil etiket Türkçe; alanın şema adı (`weapon_proficiencies.one_handed`) ve kaynak satırı yardım ipucunda/altlıkta görünür. Hata iletileri sade Türkçe özet + kayıt katmanının özgün iletisi (tırnak içinde, kırpılmadan) verir.

**Denetim sözlüğü (şema tipi → widget):**

| Şema tipi | Widget | Not / kanıt |
|---|---|---|
| `text` | Tek satır kutu; uzun açıklamalarda çok satır (`description`) | `skills.toml:38` vb. |
| `raw` | Gelişmiş mono metin + "Kodu Aç" | `items.toml:176-178` (triggers), `scenes.toml:71` |
| `number_raw` | Tam sayı kutusu + artır/azalt; 0 tabanlı, üst sınır varsa bit/schema bilgisi | `items.toml:65-66` |
| `number_milli` | Ondalıklı kutu (×1000 ham) + ham gösterimi | `factions.toml:38-40`; `table_records.rs:1440` |
| `bits` (parçalı) | Parça başına etiketli denetim; `(shift, width)` şemadan; `2^width` sınırı | `troops.toml:77-421` |
| `bits` parçası `ty = "flags:…"` | Onay kutusu listesi / enum seçici (24-bit bayrak kümesi dahil) | `animations.toml:24-36` (`flags` 24 bit `acf_`), `menus.toml:21-34` | 
| `flags:…` | Onay kutuları (prefix'teki adlar kitte aranır); `enums` varsa maske başına seçici (ör. `itp_type_`, `sf_base_att_`, `sokf_type_`) | `items.toml:33-63`; `skills.toml:20-30`; `scene_props.toml:18-20` |
| `ref:<tablo>` | Aranabilir hedef seçici: proje kayıtları ∪ atlas taban kayıtları; "yok/0" seçeneği şemanın `none`/`default` anlamına göre | `troops.toml:66-68,443-452`; `api.ts:399` `atlasTableEntries` |
| `list:ref:<tablo>` | Çip/rozet listesi + ekle/çıkar + sırala (sıra anlamlıysa) | `troops.toml:71-72`; `items.toml:184-187` |
| `list:tuple:…` | Satır tablosu: sütun başına tipli denetim + satır ekle/sil/sırala | `parties.toml:129-133`; `items.toml:23-30` |
| `tuple:…` | Yan yana tipli kutular (X, Y; renk anahtarı çifti; 3'lü vektör) | `parties.toml:123-127`; `particle_systems.toml:59-118` |
| `ref`/`lista` hedefi yok | "Bulunamadı" uyarısı; kayıt katmanı ne diyorsa o | §4.4 |

### 4.4 Sağ ray — ilişkiler ve önizleme

Sağ ray iki işi yapar: **İlişkiler** (görev metnindeki "bu birliği kim kullanıyor, terfi ağacı, envanter") ve **Önizleme** (mevcut statik 3B; S27 ile zenginleşir).

```
+-- ILISKILER -------------------------------+
| BU KAYDI KULLANANLAR (3)                   |
|  Birlikler (2)                             |
|   trp_swadian_militia  upgrade_1 [->]      |
|   trp_swadian_footman  upgrade_1 [->]      |
|  Partiler (1)                              |
|   p_town_1  stacks (x2)          [->]      |
|  Parti sablonlari: stacks ham metin --     |
|   tipli iliski uretilemez (!)              |
| BU KAYDIN REFERANSLARI                    |
|  faction -> fac_kingdom_1  [OK] [->]       |
|  inventory -> 11 esya, hepsi bulundu [OK]  |
| KODDA GECEN YERLER (4)  (metin aramasi)    |
|  features/army.uw:52 troop.swadian_knight  |
|  features/world.uw:15  like swadian_knight |
|  ...                                       |
+-- ONIZLEME --------------------------------+
| [ 3B statik mesh (BrfMeshScene) ]          |
| zirh + at + kalkan ilk mesh; iskelet/poz/  |
| yuz morfu yok (character/index.tsx:1-3)    |
| [Varlik Atolyesi'nde Ac]  (S27: tam giydirme)|
+--------------------------------------------+
```

**Kurallar:**

- **Ters referanslar (tipli):** Kayıtlar yüklendiğinde şema tipli ref alanlarından bir indeks kurulur: her `ref:X`, `list:ref:X`, `list:tuple:ref:X,…` alanındaki hedef kimlik `(X, hedef_id) → [(kaynak tablo, kaynak kayıt, alan)]` eşlenir. Bugünkü şemadan çıkan tipli ters bağlar (2026-12-19 sayımı; §6 katalog):
  - `troops ← troops.upgrade_1/upgrade_2` (terfi ağacı), `parties.stacks` (`troops.toml:443-452`; `parties.toml:129-133`)
  - `items ← troops.inventory`, `mission_templates.spawn_records` (`troops.toml:71-72`; `mission_templates.toml:36-40`)
  - `factions ← troops.faction`, `parties.faction`, `party_templates.faction`, `items.sold_in` (`troops.toml:66-68`; `parties.toml:73-75`; `party_templates.toml:63-65`; `items.toml:184-187`)
  - `menus ← parties.menu`, `party_templates.menu` (`parties.toml:56-58`; `party_templates.toml:56-58`)
  - `party_templates ← parties.party_template` (`parties.toml:66-68`)
  - `parties ← parties.ai_target` (`parties.toml:116-118`)
  - `meshes ← presentations.background_mesh` (`presentations.toml:21-26`)
  - `sounds ← map_icons.sound` (`map_icons.toml:33-36`)
  - `particle_systems ← skins.blood_particles_1/2` (`skins.toml:113-120`)
  - Diğer tabloların tipli ters ref'i **yoktur**; ray bunu açıkça "şemada tipli ters referans yok" diye yazar ve yalnız kod metni araması verir.
- **Ham alanlar:** `party_templates.stacks` şemada `raw` olduğu için ters referans **üretilmez**; kullanıcıya "ham metin — tipli ilişki çıkarılamıyor" denir (`party_templates.toml:92-97`). Yapımcının tahminle ayrıştırıp yanlış ilişki göstermesi yasaktır.
- **İleri referanslar:** Kaydın kendi ref alanları çözülür; hedef projede ya da atlas'ta yoksa `[!] bulunamadı` (kırık referans uyarısı) verilir. Bugün kırık hedef ancak kaydetmede sunucu hatası olarak görünür (`birlik_esya.md:52,242`).
- **Kodda geçen yerler:** `tables` kind sözcüğüyle `<tür>.<id>` ve düz `<id>` deseni proje `.uw` dosyalarında aranır (mevcut `references_search` komutu `api.ts:418` ya da aynı taramanın ön yüz indeksi). Bu **metin aramasıdır**, tipli değildir; "tipli değil" etiketi taşır. Sonuçlar tıklanınca `openEditor(dosya, satır)`.
- **Terfi ağacı:** Seçili birliğin ebeveynleri (`upgrade_1/2 = bu kayıt`) ve çocukları (`upgrade_1/upgrade_2`); iki yön ağaç olarak çizilir; düğüme tıkla seçer. Döngü/kendine terfi varsa ağaç kırmızı kenar + uyarı gösterir (`birlik_esya.md:141,146`).
- **Envanter (sağ ray, birlik):** Düzenleyici buradadır (§6.1.1): 64 yuvalık liste + ▲▼✕👁 + "Eşya Ekle +" paleti. Orta formda envanter tekrar edilmez; yalnız sağ rayda düzenlenir. Eşyada ise sağ ray "Bu eşyayı kullanan birlikler" listesini (birlik + yuva sırası) gösterir.
- **Önizleme:** Mevcut `BrfMeshScene` + `parseBrfSummary`/`parseBrfMesh` altyapısı kullanılır (`character/index.tsx:1-9,25,269,552`; `lib.rs` `parse_brf_summary`, `parse_brf_mesh`). Bugünkü önizleme envanterdeki eşyaların **yalnız ilk mesh'i**, statik; iskelet/poz/yüz morfu yok (`character/index.tsx:1-3,613`; `birlik_esya.md:64,243`). Tam giydirme S27 (`UW_GOREV_BANKASI.md:219-220`); model/doku tarayıcı denetimi Varlık Atölyesi (S23/S25). Kayıt Atölyesi önizleme kartında "Varlık Atölyesi'nde Aç" bağlantısı verir.
- **Seçim değişince:** ilişkiler ve önizleme seçili kaydın **taslak değerleriyle** güncellenir (ör. envantere yeni eşya eklenince 3B önizleme ve "bu eşyayı kullananlar" anında tazelenir); kaydedilmemiş taslaklar diskteki kayıtları kirletmez.

### 4.5 Alt şerit — kaynak önizleme, uyarılar, uygulama

- **Kaynak Önizleme / Fark:** Seçili kaydın `Kaydet` sonrası `.uw` dosyasındaki görünümü (değişen alanlar vurgulu) ve yalnız yazılan alanların işleneceği bilgisi (`birlik_esya.md:184,211`: "yalnız bu 3 fark .uw dosyasına işlenir"). Kaynak satırı `dosya:satır`; `[Kodu Ac]` mevcut `openEditor` ile o satıra gider (`store.tsx:253`; `character/index.tsx:489`). Değişiklik yoksa şerit "değişiklik yok" der.
- **Uyarılar (`! n`):** kayıt katmanı hataları, kırık referanslar, iş kuralı uyarıları, kilit/kayıt uyumu bilgileri; tıklayınca ilgili kayda/alana gider. Kaydetme başarısız olursa bugünkü `Kaydedilemedi:` bandı (`tables/index.tsx:827-831`) korunur, üstüne hata listesi eklenir; dosya değişmez (`table_records.rs:1320-1403`).
- **Kilit & Kayıt Etkisi:** §5.3'teki kart (öngörü + son derleme raporu).
- **Derle ve Oyna:** `[Derle]` mevcut `runBuild` (`store.tsx:978`; `Ctrl+Shift+B` `App.tsx:392`) çağırır; `[Derle ve Oyna]` önce tüm kirli kayıtları kaydeder (onaylı), sonra derler, sonra Oyna panelini açar (`genel_yapi.md:68`: `launchExe` + `rgl_log` izleme; `play/index.tsx:1-3`). Derleme kendiliğinden çalışmaz; bugünkü gibi kullanıcı kararı (`birlik_esya.md:124`). Derleme `KAYIT KIRAR` ya da `--save-break-ok` gerektiren bir rapor verirse atölye bunu Türkçe özet + derleme raporunun kendi satırlarıyla gösterir (`save_break_sal_e04.rs:1-9`).
- **Konsol:** Kaydet/derle olayları konsola satır düşürür (bugünkü gibi `birlik_esya.md:124`).

### 4.6 Kısayollar ve komut kaydı

Bugünkü genel kısayollar: `Ctrl+K` / `Ctrl+Shift+P` palet, `Ctrl+B` kenar çubuğu, `Ctrl+Shift+F` Referanslar, `Ctrl+Shift+B` derle (`App.tsx:377-392`; `birlik_esya.md:192`). Monaco'da `Ctrl+S` dosya kaydeder (`genel_yapi.md:89`); Tablo panelinde bağlı değildir (`birlik_esya.md:102`).

| Kısayol (öneri) | İş | Not |
|---|---|---|
| `Ctrl+S` | Seçili kaydı kaydet (`Kaydet (n)`) | Yalnız atölye odaklıyken; Monaco'da dosya kaydetmeyi bozmaz |
| `Ctrl+Shift+S` | Tüm kirli kayıtları kaydet (onaylı) | `birlik_esya.md:197` |
| `Ctrl+N` | Şablondan yeni kayıt (`+ Yeni`) | `birlik_esya.md:198` |
| `Ctrl+D` | Seçili kaydı çoğalt | `birlik_esya.md:199` |
| `Del` | Yalnız kaydedilmemiş taslağı iptal et (onaylı); kayıtlı kayıtta çalışmaz | `birlik_esya.md:200`'den uyarlanır (§5.3) |
| `Ctrl+F` | Sol liste aramasına odaklan | `birlik_esya.md:201` |
| `Alt+↑` / `Alt+↓` | Envanter/üye satırını yukarı/aşağı taşı | `birlik_esya.md:202` |
| `Ctrl+Enter` | Eşya paletindeki seçili eşyayı envantere ekle | `birlik_esya.md:203` |
| `Ctrl+←` / `Ctrl+→` | Sekmeler arasında geç | `birlik_esya.md:204` |
| `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) | Geri al / yinele | §5.6 |
| `F5` | Yenile (kayıtları diskten oku) | `birlik_esya.md:206` |
| `Enter` (listede) | Kaydı aç / ilk alana odaklan | `birlik_esya.md:207` |
| Bağlamsal komutlar | `Kaydet`, `Tümünü Kaydet`, `Yeni Kayıt (tür)`, `Kaydı Çoğalt`, `Toplu Düzenle`, `A ile Karşılaştır`, `Bu Kaydı Kullananlar` | S04 komut kaydı üzerinden palete ve TitleBar'a eklenir (`UW_GOREV_BANKASI.md:90-91`); kullanıcı kısayolları JSON'dan değiştirilebilir |

Kısayollar giriş kutularının içinde yazmayı engellemez (`Del`, `Ctrl+N`, `Ctrl+D` metin alanı odaklıyken çalışmaz; istisna `Ctrl+S`/`Esc`).

---

## 5. UW artıları (çalışma kuralları)

### 5.1 `.uw`'ye yazma

**Bugünkü okuma yolu (korunur):** `table_project_records` proje `.uw` dosyalarını derleyicinin dosya kümesi ve atlama kurallarıyla tarar (`table_records.rs:1-5,97-142`); ayrıştırıcı `uw_core::parse`; yalnız `Item::NewRecord` (`new … like …`) ve kayıt gövdeli `Item::Override` bildirimleri listeye girer (`:715-780`); her kaydın yazılan alanları ve etkin değerleri kayıt katmanı (`uw_record_patch`, `uw_patch::record`) ile çözülür; aday doğrulama derleyicinin kullandığı doğrulayıcıyla (`patch_new_record` / `patch_record_entry`) yapılır; atlas yoksa kalıtım değerleri gösterilmez ve yazma reddedilir (`table_records.rs:1-23,611-631,972-980`). Decompile klasörü salt okunurdur (`:660-699`). Sınırlar: 200 dosya / 8 MB / tablo başına 4.000 kayıt (`:42-44`).

**Bugünkü yazma yolu (korunur):** `table_save_record_fields` verilen dosya + mod (`new`/`override`) + tür + kayıt id için tek bildirim arar; yoksa ya da çoksa reddeder (`table_records.rs:1018-1027`); yalnız düzenlenen alanların byte aralıklarını splice'lar (yorum, tetik, dosyanın kendi yazımı korunur; `:856-862`); adayı yeniden ayrıştırır, kayıt katmanına doğrulatır (`:1320-1388`); dosya okunan hâlinden farklıysa iptal eder (`:1390-1401`); `commands::write_text_atomically` ile atomik yazar (`:1402`; `commands.rs:3041-3043`). Proje dışı yol, `ensure_write_allowed` ihlali, `records/` çıktısı, atlas yokluğu engellenir (`:972-1004`).

**Tasarım — taslak, kaydetme ve yeni backend sözleşmesi:**

1. **Taslaklar yalnız bellekte:** Her alan değişikliği, widget'ın ürettiği kayıt-dili metniyle (sayı, metin, bayrak listesi, tuple, `{parça …}` struct'ı) taslağa yazılır. Dosyaya hiçbir şey `Kaydet`'e kadar gitmez. Kayıt başına kirli alan sayısı (`Kaydet (n)`), liste satırında `*`, panel kapanışında toplam taslak sayan onay vardır (bugünkü çıkış koruyucusu `tables/index.tsx:266-296` korunur; panel kapanınca taslaklar kaybolur, kullanıcı uyarılır).
2. **Kaydetme kipleri:** `Kaydet (n)` seçili kaydın kirli alanlarını; `Tümünü Kaydet (k)` tüm kirli kayıtları **tek işlemde**; toplu düzenleme (§5.4) kendi işlemini tek adımda kaydeder. Her durumda sunucu, adayı yine yeniden ayrıştırır + kayıt katmanına doğrulatır + TOCTOU uygular + atomik yazar.
3. **Yeni backend komutları (öneri; adlar S06'da netleşir):**

| Komut (öneri) | Ne yapar | Güvenlik sözleşmesi |
|---|---|---|
| `table_create_record` | Hedef proje dosyasına `new <tür> <id> like <taban> { … }`, `new <tür> <id> { … }` (`like none`) ya da `override <tür>.<id> { … }` bildirimi ekler; hedef dosya yoksa "+ Yeni dosya" akışıyla önce yoksa oluşturulur | Mevcut dosyada/atlas'ta aynı kimlik çakışması reddi; aday ayrıştırılır, kayıt katmanına doğrulatılır (`patch_new_record` / `patch_record_entry`); atomik yazım; `ensure_write_allowed`, proje içi yol, `records/` reddi; atlas yoksa ret. Kullanıcı onayı: `+ Yeni` diyaloğunda `Oluştur` → taslağı oluşturur; dosyaya ilk yazım `Kaydet`'te mi yoksa `Oluştur`'da mı olacağı S06 kararı — varsayılan öneri: **ilk yazım `Kaydet`'te**. Boş taslak hiç dosyaya yazılmaz |
| `table_save_records` | Birden çok kaydı (aynı ya da farklı dosyalarda) tek işlemde kaydeder: dosya başına tüm splice'lar birleştirilir, her dosya için aday üretilir; **hepsi doğrulandıktan sonra** yazılır | Tüm adaylar önce ayrıştırma + kayıt katmanı doğrulaması + TOCTOU kontrolünden geçer; dosya başına `write_text_atomically`. Sonradan bir dosya yazımı başarısız olursa önce yazılan dosyalar orijinal içerikleriyle atomik geri yazılır; sonuç raporu hangi dosyaların yazıldığını/geri alındığını söyler. Tek kayıt için mevcut `table_save_record_fields` korunur (S06'da `table_save_records`'un tek kayıtlı hâline delege edebilir) |
| (Kaydı geri al için) aynı kaydetme yolu | Kaydetmeyi geri al = önceki dosya içeriğini geri yazmak (§5.6) | Ayrı bir "ham yaz" komutu açılmaz; geri alma da aynı doğrulama + TOCTOU + atomik yazım yolundan geçer (içerik zaten geçerli kaynak olduğu için doğrulanır) |

4. **DTO genişletmesi (S06):** `TableInfoOut`/`TableSchemaFieldOut` yanına: şema `table`, `kind`, `id_prefix`, `list`; alan başına `default`/`zero`/`none`, `enums: [{mask, prefix}]`, `asset_kind: Option<String>`, `doc`/kaynak notu; kayıt başına `file`, `line`, `mode`, `like`, `error` zaten var (`table_records.rs:633-658`; `dto.rs` `TableRecordOut`). Formlar bu DTO ile **tek kaynaktan** üretilir; kit `TOML`'ları değiştirilmez (salt okur).
5. **Kırık/askıda kalan yazım yok:** Kaydetme hatası alanı değiştirmez, taslaklar yerinde kalır (bugünkü davranış `birlik_esya.md:124`); kullanıcı hatayı düzeltip tekrar dener. Başarıda taslak temizlenir, tüm kayıtlar yeniden okunur (`tables/index.tsx:346-353`), ilişkiler/önizleme tazelenir (bugün Character'ın bayat kalması sorunu ortadan kalkar; `birlik_esya.md:125,236`).
6. **Okuma tazeliği:** Kaydetten sonra tüm atölye tazelenir; `F5` diskten yeniden okur. Dış bir araç dosyayı değiştirdiyse kaydetmede TOCTOU zaten iptal eder (`table_records.rs:1390-1401`); ayrıca pencere öne geldiğinde dosya özeti (boyut + değişim zamanı) karşılaştırılıp "dosya dışarıda değişmiş olabilir — yenile" bandı önerilir (yeni bağımlılık gerektirmeyen, öneri düzeyinde; S06'da `listFiles`/`readTextFile` ile yapılabilir).
7. **Sınırlar:** Backend tarama sınırları (200 dosya / 8 MB / 4.000 kayıt) korunur ve `truncated` uyarısı görünür yazılır (`table_records.rs:42-44,837-841`); çizim tavanı (400 satır) ön yüzde kalkar (§4.2). Çok büyük projelerde sınır artırımı S06'da performans ölçümüyle ayrıca ele alınır (bu belge sınır değiştirmez).

### 5.2 `like` ile Native'den kopyalama ve `override`

**`+ Yeni` diyaloğu (ASCII):**

```
+-- Yeni Kayit (Birlik) -------------------------------------------+
| Kayit turu : Birlik (troop)          [aktif sekmeden gelir]     |
| Olusturma   : (o) Native'den kopyala (like)                     |
|               ( ) Semadan bos baslat (like none)                |
|               ( ) Native kaydini ez (override)                  |
| Taban kayit : [ara: swadian_recruit            v]               |
|               Swadian Recruit - Sv.5 - Swadian Kralligi          |
|               (atlas'tan; like tabani kit kaydidir)             |
| Kimlik      : trp_[road_warden                  ]  (onek trp_)  |
| Ad          : [Road Warden                      ]              |
| Dosya       : [main.uw v]  [+ Yeni dosya...]                    |
|   * Bu kimlik projede/atlasta var: HAYIR (kontrol anlik)        |
|   * like none: semanin varsayilani olmayan zorunlu alanlar      |
|     yazilmadan kayit katmani reddeder (uw_record_patch:251-295) |
| [Iptal]                                           [Taslak Olustur]|
+-----------------------------------------------------------------+
```

**Kurallar (kanıtlı):**

- **Yeni kayıt iki şekilde:** `new <tür>.<id> like <taban> { … }` ya da `new <tür> <id> like <taban> { … }` (derlenen örnek `examples/company/features/world.uw:15-18`; dil şartnamesi `DIL_V1.md:350-370`); **şemadan sıfırdan** yazım ayrıştırıcıda `like none` ya da tabansız `new <tür>.<id> { … }` olarak aynı şeye indirgenir (`uw_record_patch/src/lib.rs:391-393`). Sıfırdan taban şema `default`'larından kurulur; **ne yazılmış ne de varsayılanı olan alan** kaydı adıyla reddettirir, ileti "bu alanı yaz ya da `like` ile kit kaydından kopyala" der (`uw_record_patch/src/lib.rs:251-295`). Atölye `like none` seçilince bu zorunlu alanları kaydetmeden önce kırmızı listeler.
- **`like` tabanı yalnız kit atlasından çözülür:** `patch_new_record(atlas, schemas, …, like_ref, …)` tabanı atlas tablosunda arar; ad ya da id (ör. `trp_*` id'si de kabul edilir), tekrarlı adlarda `ad#n` (1 tabanlı) kullanılır; belirsiz/olmayan taban hata verir (`uw_record_patch/src/lib.rs:338-355,425-472,729-741`). `like` taban seçici bu yüzden **atlas taban listesini** sunar (`atlas_table_entries`, `api.ts:399`), proje kayıtlarını değil.
- **Override:** Native kaydın id'si korunur; yalnız yazılan alanlar değişir; kayıt asla silinmez, kapatma `when false`'dır; koşulu olmayan tabloda (`item`, `troop`) `when` hatadır (`DIL_V1.md:383-384`). `override` hedefi kit atlasındaki kayıttır; projede zaten `override` varsa diyalog yeni kayıt açmaz, var olanı seçer (çift tanım olmaz). Yeni `override` yazımı `override <tür>.<id> { … }` (`DIL_V1.md:375`; örnek `examples/praven_start/praven_start.uw:7`).
- **Kalıtım görünümü:** `new` kayıtta tüm alanlar dolu gelir (atlas tabanı + yazan alanlar); yazılmayanlar `Kalıtım: <taban>` rozetiyle. `override`'da yazılmayanlar `Native (değişmemiş)` rozetiyle Native etkin değeriyle gelir. Böylece "seç → değiştir → kaydet" Morgh akışı tek formda çalışır (`birlik_esya.md:115-119`).
- **Çoğalt:** Kaynak `new` ise: yeni taslak, kaynağın `like` tabanı + kaynağın yazdığı alanlarla `new … like …`; kaynak `override` ise: yeni taslak, kaynağın Native id'sini `like` tabanı alıp kaynağın yazdığı farkları yazan `new` kaydı üretir (etkin değerler aynı kalır). Yeni id önerisi `<id>_copy`; çakışma denetimi zorunlu. Orijinal kayıt değişmez.
- **Kimlik kuralları:** `id` alanı mevcut kayıtta salt okunurdur (kayıt katmanı `id` alanını zaten reddeder; `birlik_esya.md:51`; `table_records.rs:374-376`). Yeni kayıtta önek şemadan önerilir (`id_prefix`; ör. `trp_`, `itm_`, `qst_`, `spr_`; `simple_triggers`/`triggers`/`dialogs`'ta boş `id_prefix` — §6 katalog). Kimlik boşluk/ayraç/geçersiz karakter kontrolü ve çakışma kontrolü (proje + atlas) yapılır; kurallar derleyicinin kabul ettiğiyle aynı olmalı (S06'da ayrıştırıcı + `uw_record_patch` ile doğrulanır).
- **Yazım biçimi:** Yeni bildirimler hedef dosyanın yazımına uyumlu, okunur çok satırlı biçimde eklenir (ör. `world.uw:15-18`'deki gibi `new troop <id> like <taban> {` + iki boşluk girintili `alan değer` satırları + `}`); `override` gövdesi yalnız yazılan alanları taşır. Satır sonları dosyanın mevcut biçimini (CRLF/LF) korur (splice zaten mevcut byte'lara dokunmaz; ekleme S06'da dosya satır sonuna uyar).
- **Hedef dosya:** Derleyicinin taradığı herhangi bir proje `.uw` yolu; **klasör dayatması yok** (`.evrim/otonom/KARARNAMELER.md:354-355`: `.uw` kökte, `ozellikler/` içinde ya da istenen derinlikte olabilir); keşif derleyiciyle aynı `project_scan::project_uw_files` üzerinden (`table_records.rs:103`). Varsayılan hedef: seçili kaydın dosyası; kayıt yoksa `main.uw` (varsa). "+ Yeni dosya" alanı proje köküne göreli yolu alır; `records/`, `target`, gizli klasörler gibi korumalı yerler yazma kapısından geçer (`table_records.rs:994-1004`).
- **Yeni kayıt listesi:** Taslak, kaydedilmeden önce listede `taslak` rozetiyle görünür (seçilebilir, düzenlenebilir, ilişkileri hesaplanır); ilk `Kaydet` ile dosyaya yazılır ve `line` kaynak satırından okunur. Taslak iptal edilirse diskte iz kalmaz. `slots.lock` güncellemesini atölye yapmaz: `[new_<tablo>]` kaydını **derleyici** ilk derlemede yazar (`lower/mod.rs:1765-1776`; `DIL_V1.md:369`). Atölye bunu "kayıt sıran ilk derlemede kilitlenir" diye bilgi olarak gösterir.

### 5.3 Kilit ve kayıt uyumu uyarısı

**Kilit ailesi ve atölyenin bakışı:**

| Kilit / mekanizma | Neyi korur (kanıt) | Atölyedeki görünüm |
|---|---|---|
| `slots.lock` — `[new_<tablo>]` | Yeni kaydın tablonun sonundaki yerini/numarasını; tablo yalnız büyür, kilit yalnız büyür; sıra kaynak sırası değil kilit sırasıdır (`lower/mod.rs:1765-1776`; `DIL_V1.md:369`; `slots.rs:1-30`; `save_effect.rs:417-438,467-486`) | Kayıt başlığında/alt şeritte "Yeni kayıt — tablo sonuna eklenir; sıra `slots.lock [new_<tablo>]` ile kilitli"; kilit varsa o kaydın kilitli sırası gösterilir. Liste sırası kilit sırasına göre okunur (dosya sırası farklı olsa da motor kilit sırasını kullanır) |
| `slots.lock` — `[modules]`, `[schema]`, `[base]`, `[scale]`, `[store]`, tür tabloları | Modül adı yolu (elle taşıma/rename kilit taşımaz: `ARCHITECTURE.md:56,69-70`; `KNOWLEDGE.md:7`), kayıtlı `var` alanı slot/ölçek/taban (`DIL_V1.md:422-434`; `slots.rs:1-60`) | Bu atölye **kayıt** düzenler; `var` alanı/global/liste/class eklemez. Kayıt silme/ID değiştirme kapalıdır (§aşağıda). Bilgi kartında "kayıt işlemleri `[new_<tablo>]` dışındaki kilitlere dokunmaz" denir. Kod dosyasını elle taşıma uyarısı Explorer'ın işi (`KNOWLEDGE.md:7`) |
| `native.lock` | Kit üzerine yazılan/ezilen hedeflerin parmak izi (`sha1(repr(entry))`); kit değişince parmak izi tutmazsa derleme durur, `uw build --relock <yol>` / `--relock all` ile onaylanır. Kilitli: ezilen betikler, **tüm kayıt ezmeleri (ref_tag'i olan her tablo)**, açılış bloğu değişen menüler. Kilitli değil: menü metni, seçenek düzenlemeleri, `native()` sarmaları, diyalog satırları (`ARCHITECTURE.md:60`; `DIL_V1.md:390-391`; `save_effect.rs:488-492`) | `override` kaydının başlığında **"Native ezme — `native.lock` parmak izi korumalı"** rozeti; öngörü kartında "id aynı kalır, yeni numara verilmez; kit güncellenince parmak izi uyuşmazsa `uw build` durur ve `--relock` ister; atölye otomatik yeniden kilitlemez". Derleme durursa mesajdaki `--relock` satırı kopyalanabilir gösterilir |
| `variables.lock`, `quick_strings.lock`, `flows.lock` | Global değişken, hızlı metin, `wait` akışı numaraları (`DIL_V1.md:427-429`) | Kayıt atölyesinin kapsamı dışı; yalnız bilgi kartında "bu kilitlere dokunulmaz" |
| Kilit yokken önceki derleme varsa | Sessiz yeniden numaralama yok, hata (`DIL_V1.md:429`) | Hata alt şeritte görünür |

**Kayıt işlemi → derleyici davranışı → atölye kuralı:**

| İşlem | Derleyici / kilit davranışı (kanıt) | Atölye'de |
|---|---|---|
| Yeni `new` kaydı | Tablonun sonuna eklenir; `[new_<tablo>]` sırasıyla numaralanır; mevcut kayıtların numarası değişmez; `save_effect.rs` satır 9 "sessiz" (`:417-438`; `DIL_V1.md:369`) | `Kaydet` açık; öngörü: "yeni kayıt sona eklenir — mevcut numaralar değişmez (sessiz)". Kilit dosyasına atölye yazmaz |
| Mevcut `new`/`override` kaydının alanını değiştirme | Alan değeri değişikliği sıra/numara üretmez; kayıt aynı id kalır (satır 9/12'nin mekanizması) | Normal kaydetme; kayıt başlığında sıra/numara bilgisi değişmez. Kayıt uyumu iddiası yine derleme raporu + CHECKUP'a bırakılır |
| Kayıtlı `new` kaydını silme | Kayıt derleyicide yer tutucu kalır; "no longer in the source / its place stays so the records after it keep their numbers in old saves" uyarısı; sonraki kayıtlar numaralarını korur (satır 10; `save_effect.rs:441-465`; `DIL_V1.md:383`) | **Kayıtlı kayıt için Sil yok.** `Taslağı İptal Et` yalnız hiç dosyaya yazılmamış taslakta. Kaynak dışarıdan silinmişse bir sonraki derleme uyarısı görünür; atölye yer tutucuyu kendisi yeniden yazmaz |
| Yeni kayıtların kaynakta sırasını değiştirme | Kilit kazanır; numaralar ve eklenme sırası değişmez, sessiz (satır 11; `save_effect.rs:467-486`) | Kayıtlar arasında sürükle-sırala **yok**; liste "kilit sırası" ile gösterilir. Dosya düzenleyicide kaynak sırası değişse bile atölye numarayı değiştirmez |
| `override` oluşturma / düzenleme | id aynı; yeni numara yok; kit parmak izi farkı = derleme hatası + `--relock` (`ARCHITECTURE.md:60`; `DIL_V1.md:390-391`; satır 12 `save_effect.rs:488-492`) | Başlıkta `native.lock` rozeti; öngörü kartında relock notu; S06'da yeni `override` oluşturma onay kutusu "Native kaydı ezeceksin; `native.lock` izleyecek" der |
| `before` ile Native aralığına ekleme | **KAYIT KIRAR** (`DIL_V1.md:367-368`) | `+ Yeni` diyaloğunda `before` seçeneği yoktur; iç içe ekleme (menü seçeneği, diyalog satırı) Hikâye Atölyesi'nin kapsamındadır (S10) |
| Kayıt kimliğini değiştirme (rename) | `uw rename` kilidi taşır (`ARCHITECTURE.md:56`; `DIL_V1.md:434`); `uw rename`'siz yeniden adlandırma şartnamede KAYIT KIRAR sayılır (`DIL_V1.md:430`). Bugünkü `save_effect.rs` satır 3 notu: sayısal alan rename'inde yalnız uyarı var, `KAYIT KIRAR` kapısı henüz yok (GAP K1: `:80-84,273-293`). `uw rename`'in kayıt kimliği taşıması **doğrulanamadı** (§1.3) | Mevcut kayıtta `id` **salt okunur**; "Kimliği değiştir" düğmesi yok. Kullanıcıya "Yeni kimlik için Çoğalt; eski kaydı silme (silinmez)" denir |
| Derleme kayıt etkisi raporu | Her derleme `record effect: silent|warning|KAYIT KIRAR`, kilit sayıları, sonuç satırı basar; `KAYIT KIRAR` varsayılan hata, `--save-break-ok` kabul eder; kilitli ölçek değişimi bayraksız da hata (`save_break_sal_e04.rs:1-9`) | Alt şeritteki **Kilit & Kayıt Etkisi** kartı: (a) öngörü (yukarıdaki tablo satırı, "derlemede kesinleşir" notuyla); (b) son derlemenin raporundan alınan satırlar (varsa), tıklanınca konsola gider. `KAYIT KIRAR` görünürse `Derle ve Oyna` düğmesi kırmızı çerçeve + "Kayıt kırar — `--save-break-ok` gerekir" uyarısı verir; atölye bayrağı kendiliğinden eklemez |
| Decompile klasörü / `records/` | Salt görüntüleme; kaydetme reddedilir (`table_records.rs:660-699,998-1004`; `tables/index.tsx:645-657`) | Üst bant: "Salt okur (decompile çıktısı) — düzenlemek için `main.uw` olan UW projesi açın"; `Kaydet` kapalı, form alanları salt okur |
| Atlas yok | Kalıtım gösterilemez; yazma reddedilir (`table_records.rs:611-631,972-980`) | Üst bant + `Kaydet` kapalı; "`uw setup` çalıştırın ya da `UW_ATLAS` ayarlayın" (mevcut iletiler `tables/index.tsx:577-591,827-836`; `birlik_esya.md:100,212`) |
| Çift bildirim / dosya değişmiş / proje dışı | Sunucu reddeder (`table_records.rs:994-1004,1023-1026,1390-1401`) | Kaydetmeden önce: çift tanım rozeti + `Kaydet` kapalı; dosya diskte değişmişse "[Yenile] / [Yine de dene]" uyarısı (sunucu yine TOCTOU ile reddeder); proje dışı hiç listelenmez |

**Öngörü kartı (ASCII):**

```
+-- KILIT & KAYIT ETKISI ---------------------------------------------------------+
| Islem : yeni kayit (new troop.trp_road_warden)                                   |
| Kural : derleyici satir 9 - yeni kayit sona eklenir; yer/numara                  |
|         slots.lock [new_troops] ile kilitlenir; mevcut numaralar degismez.       |
| Ongoru: sessiz  (kilit satirini derleyici ilk derlemede yazar)                   |
| Not   : Kesin sonuc uw build kayit etkisi raporunda cikar. Oyun ici davranis     |
|         CHECKUP oyun deneyiyle kanitlanir; atolye "kayit guvenli" demez.         |
| Son derleme: kayit yok (henuz derlenmedi) / sessiz / UYARI: 1 / KAYIT KIRAR     |
+----------------------------------------------------------------------------------+
```

### 5.4 Toplu düzenleme (çoklu seçim)

**Giriş:** Sol listede çoklu seçim (`Duzenle | Toplu Duzenle` anahtarı + onay kutuları / `Ctrl+Tık` / `Shift+Tık`); orta alan **Toplu Düzenleme — N kayıt** paneline döner; sağ ray seçili kümenin ortak ilişkilerini özetler ("12 kaydın 4'ü aynı fraksiyonda"). Eşya formunun sağ rayındaki "Tüm birliklerde değiştir" / "Tüm envanterlerden çıkar" düğmeleri de bu paneli etkilenen birlikler ön-seçili açarak açar (Butter eşyası; `birlik_esya.md:20,82`).

```
+-- TOPLU DUZENLEME - 12 birlik secili -------------------------------------------+
| Islem: (o) Kopyala (kaynaktan)   ( ) Ayarla   ( ) Bayrak ac/kapat               |
|        ( ) Listeye ekle/cikar    ( ) Referans degistir   ( ) Sayisal degistir   |
| Kaynak (Kopyala icin): [ara: trp_swadian_knight        v]                       |
| Alan gruplari: [x] Fraksiyon [x] Oznitelikler+Seviye [x] Yetkinlikler           |
|                [x] Beceriler [ ] Envanter [x] Bayraklar [ ] Yuz                 |
| Referans degistir:  [tablo: items v]  eski [itm_iron_sword v] -> yeni [ ... v]  |
| +-- ONIZLEME (12 kayit; 36 alan degisecek) ------------------------------------+|
| | Kayit              | Alan            | Once          | Sonra        | Durum   ||
| | trp_infantry       | Fraksiyon       | fac_kingdom_1 | fac_kingdom_1| ayni    ||
| | trp_infantry       | Seviye          | 12            | 26           | OK      ||
| | trp_sergeant       | Yetkinlik>Tek el| 110           | 140          | OK      ||
| | trp_archer         | Beceriler>Ticaret| 15           | 15           | sinir!  ||
| | ...                                                                          ||
| +------------------------------------------------------------------------------+|
| [!] 1 kayit sinirda kirpilacak (0-15). [ ] Sorunlu kayitlari atla               |
| [Iptal]                                              [Taslaga Uygula (12)]       |
+----------------------------------------------------------------------------------+
```

**İşlem matrisi:**

| İşlem | Morgh / topluluk kaynağı | Kapsanan alanlar | Kural |
|---|---|---|---|
| **Kopyala (kaynaktan)** | Morgh copy functions: fraksiyon, istatistik, yetkinlik, beceri, eşya, bayrak, yüz; bir → çok (Wiki; Forum #3; `birlik_esya.md:16,63`) | Kaynak kaydın seçilen gruplardaki **etkin** değerleri (kalıtımdan gelenler dahil) hedef kayıtlara yazılan alan olarak kopyalanır | Kaynak seçili kümenin içinde ya da dışında olabilir; hedefler listesi seçimden gelir. Envanter kopyalamak hedefin envanterini değiştirir (sıralı liste); uyarı gösterilir |
| **Ayarla (sabit değer)** | Morgh alan düzenlemenin çoğula uygulanması (UW genellemesi) | Metin, sayı, bayrak, ref, saat/ölçek alanları | Tek değer tüm seçili kayıtlara; ref alanlarda hedef seçici; tür farklıysa (farklı tablo seçimi yok, aynı sekme) aynı şema |
| **Bayrak aç / kapat** | Morgh bayrak onay kutuları (`birlik_esya.md:57`) | `flags:*` alanları (`troop_flags`, `item_flags`, `item_capabilities`, `modifier_bits`, `quest_flags`, `party_flags` türü sayıl vs.) | Her bayrak için üç durum: Dokunma / Aç / Kapat; `tf_female` gibi cinsiyet gibi bir-bit bayraklar dahil; `tf_guarantee_*` garanti bayrakları da seçilebilir |
| **Listeye ekle / çıkar** | Butter "eşyayı tüm birliklerde sil" (`birlik_esya.md:20,82`); Morgh envanter ekle/sil (`:60`) | `list:ref:*` alanları (`inventory`, `sold_in`), `list:text` alanları | Ekle: sona ekle (envanterde 64 uyarısı); Çıkar: tüm tekrarları çıkar; sıra korunur; varsa önizlemede satır satır fark |
| **Referans değiştir** | Butter "bir eşyayı tüm birliklerde değiştir"; xEdit satır kopyalama planı fikri (`tes5edit.md:16`) | `ref:X`, `list:ref:X`, `list:tuple:...ref:X...` alanları (tipli ref'ler) | `eski → yeni` hedef id; kapsam: seçili kayıtlar ya da "tüm proje"; yeni hedef proje/atlas'ta yoksa kırmızı uyarı (uygulanabilir ama kırık referans doğurur). `raw` alanlara (ör. `party_templates.stacks`) dokunulmaz — tipli değil |
| **Sayısal değiştir** (UW artısı) | Morgh'ta doğrudan karşılığı yok (öneri) | Sayısal alanlar ve `bits` parçaları | `ekle: +N`, `çıkar: −N`, `ayarla: =N`; bit sınırında kırpma **sessiz olmaz**: önizlemede `sinir!` + "kirpilarak" değeri; varsayılan kirpma onay ister ya da sorunlu kayıtlar atlanır |
| **Sil** | Morgh/Butter "sil" işlemleri yukarıdaki gibi uyarlanır | Kayıtlı kayıt silme yok | "Tüm birliklerden çıkar" = referans/liste çıkarma; kayıt silme değil (§5.3) |

**Güvenlik kuralları:**

- Toplu işlem **önce taslağa** uygulanır (`Taslağa Uygula`); diskte değişiklik olmaz. Taslaklar normal `Kaydet` / `Tümünü Kaydet` ile yazılır; istenirse `Uygula ve Kaydet` aynı doğrulanmış işlemi tek adımda yazar.
- Kaydetme yolu §5.1'deki `table_save_records`'tur: tüm kayıtlar/adaylar doğrulanır, TOCTOU, atomik; tek dosyada birden çok kayıt değişiyorsa dosya bir kez yazılır; çok dosyalı işlemde bir dosya yazılamazsa önce yazılanlar geri alınır.
- Toplu işlem **tek geri al adımıdır** (§5.6): `Ctrl+Z` 12 kaydın değişimini birlikte geri alır.
- Kaydetme öncesi kilit öngörüsü toplu işlem için de geçerlidir (ör. 12 yeni taslak → 12 yeni kayıt sona eklenir).

### 5.5 İki kaydı yan yana karşılaştırma

**Giriş:** Aynı tablodan iki kayıt sabitlenir (A, B); `A | B Kiyasla` ya da satır bağlam menüsü. Farklı tablolar seçilirse yalnız "ortak ad + tür taşıyan alanlar" karşılaştırılır ve bu açıkça yazılır; varsayılan akış aynı tablodur. Kaydedilmemiş taslaklar da karşılaştırmaya **taslak değerleriyle** girer (`taslak` etiketiyle).

```
+-- KARSILASTIR: A = trp_swadian_knight  |  B = trp_vaegir_knight -------------------------+
| [x] Yalniz farkli alanlar   [ ] Kalitimi gizle   [ ] Parcalari ac   Kaynak: [Kodu Ac]     |
| ALAN                          | A (Swadian Knight)        | B (Vaegir Knight)     | Islem |
| Ad                            | Swadian Knight            | Vaegir Knight         |       |
| Oznitelik > Seviye            | 26  (Yazilan)             | 24  (Kalitim: vaegir) | [A->B]|
| Beceriler > Binicilik         | 4                         | 5                     | [A->B]|
| Beceriler > Kalkan            | 4                         | 3                     | [B->A]|
| Envanter (11 / 9)             | 1 itm_sword 2 itm_shield  | 1 itm_sword 2 itm_axe |  [Fark]|
|   ~ 2                          | itm_shield                | itm_axe               |       |
|   - 3                          | itm_boots  (+2 satir)     | --                    |       |
| Bayraklar                      | Kahraman, Zirh garantisi  | --                    | [A->B]|
| ...                                                                                      |
+------------------------------------------------------------------------------------------+
| [A'nin tum farklarini B'ye kopyala] [B'nin tum farklarini A'ya kopyala]  [Duzenlemeye don]|
+------------------------------------------------------------------------------------------+
```

- **Hücre içeriği:** etkin değer + kaynak rozeti (`Yazılan`, `Kalıtım: <taban>`, `Native (değişmemiş)`, `Taslak`). Farklı hücreler vurgulanır; "Yalnız farklı alanlar" süzgeci yalnız farkı olan satırları bırakır. Alanlar şema sırasındadır.
- **Karşılaştırma tanesi:** `bits` alanları **parça düzeyinde** karşılaştırılır (ör. Beceriler > Binicilik 4 ↔ 5) ve parça farkı yoksa üst alan farklı gösterilmez; `list` alanları satır farkıyla (eklenen `+`, çıkan `−`, değişen `~`, sıra kayması) — xEdit'in LCS/Myers fikri yalnız bu liste satırı hizalamasının esinidir (`tes5edit.md:19`), kod alınmaz; `raw` alanlar satır bazlı metin farkı olarak gösterilir.
- **Kopyalama:** `[A->B]` / `[B->A]` satır düğmesi hedef kaydın ilgili alanını kaynak değerle **taslağa** yazar (dosyaya yazmaz); `[A'nin tum farklarini B'ye kopyala]` tüm farklı alanları tek bir toplu değişiklik (tek geri al adımı, tek kaydetme) olarak B'nin taslağına uygular; onay özeti "N alan değişecek" der. Morgh'un bir→çok kopyalamasının bir→bir hâlidir; N hedefe uygulamak için "Farkları toplu düzenlemeye gönder" düğmesi §5.4'ü açar.
- **Tabanla karşılaştır:** `new` kayıtta B yerine "like tabanı (Native)" seçilebilir — kaydın Native'den tam olarak neyi değiştirdiğini gösterir (kayıt DTO'sundaki `like` + efektif değerlerden; `table_records.rs:1-15,797-824`). `override`'da bu zaten "değişmemiş alanlar" gizlenince görülür.
- **"Düzenlemeye dön":** Karşılaştırma görünümü salt okunurdur; kopyalama dışında düzenleme yoktur. Kapatınca A/B sabitleri ve taslaklar korunur.
- **Kırık referans / uyarılar:** İki tarafta da kırık referans, çift tanım, kilit rozeti görünür; karşılaştırma bunları gizlemez.

### 5.6 Geri al / yinele

- **Komut yığını (öneri):** Atölyedeki her değişiklik tersinir bir komuttur: `alan_ayarla(kayıt, alan, eski, yeni)`, `liste_satiri_ekle/sil/taşı`, `bayrak_çevir`, `toplu_uygula(değişiklikler[])`, `taslak_oluştur / taslağı_iptal_et`, `kopyala(kaynak, hedefler, alanlar)`, `kaydet(kayıtlar, dosyalar, önceki_metinler, sonraki_metinler)`. Yığın çalışma alanı başındadır; ilgili kayıt başka sekmede olsa da `Ctrl+Z` onu etkiler ve seçim o kayda/sekme'ye döner.
- **Birleştirme (coalescing):** Aynı kayıt + aynı alanda art arda yazma (600 ms içinde ya da odak çıkana dek) tek adım; kaydırıcı sürükleme bırakılana dek tek adım; bir onay kutusunu açıp hemen kapatmak adım üretmez. Toplu düzenleme, "Tümünü Kaydet", "A'nın farklarını B'ye kopyala" **tek adım**.
- **Kaydetmenin geri alınması:** `Kaydet` da bir adımdır: geri alındığında dosya(lar)ın önceki içeriği geri yazılır. Bu yazım da güvenlik yolundan geçer: içerik kayıt katmanı/ayrıştırıcıdan geçirilir, TOCTOU kontrol edilir (dosya kaydettikten sonra dışarıda değiştiyse **geri alma reddedilir** — dış değişikliğin üstüne yazılmaz), atomik yazılır (§5.1 `table_save_records` yolu). Çok dosyalı kaydetmenin geri alınması tüm dosyaları tek adımda eski hâline döndürür. Geri alınan/ yinelenen kayıttan sonra o kayıtların taslakları temizlenmiş olur ve kayıtlar diskten yeniden okunur.
- **Yinele (redo):** Geri alınan adım `Ctrl+Y` / `Ctrl+Shift+Z` ile yeniden uygulanır (kaydetme adımında dosyalar yeniden `sonraki_metin` ile yazılır; aynı güvenlik kuralları). Yeni bir düzenleme yapılınca yinele kuyruğu temizlenir.
- **Dış yenileme / F5:** Diskte dış değişiklikten sonra `F5` taslakları korur (kayıt anahtarı eşleşirse) ve **kaydetme adımlarının geri alma kayıtlarını düşürür** (eski dosya metinlerine dönüp dış değişikliği ezmemek için); taslak düzenleme adımlarının geri alması oturumda kalır. Kaybolan bir kayda ait taslak varsa onay istenir.
- **Geçmiş paneli:** Form başlığındaki "Geçmiş" açılır listesi son adımları sırayla gösterir (`Alan ayarla · trp_infantry · Yetkinlikler > Tek el — 3 dk önce`; `Toplu düzenleme · 12 kayıt — Kaydedildi`; `Kaydı geri al · items.uw — 1 dk önce`); bir adıma tıklamak o adıma kadar geri alır (yineleme mümkün). Lister: "daha eski adımlar atıldı".
- **Sınırlar (öneri):** Oturum başına en çok 200 adım ya da 16 MB kaynak metin (hangisi önce dolarsa); kaydetme adımlarının önceki metinleri dosya başına saklanır. Kalıcı (diske yazılan) geçmiş yoktur: oturum kapanınca biter; kalıcı geçmiş için Team paneli git diff (`genel_yapi.md:74`; `birlik_esya.md:104`) kullanılır.
- **S28 uyumu:** `UW_GOREV_BANKASI.md:222-224` genel geri al/yinele altyapısını S28'e verir ("bütün atölyeler aynı komut yığınını kullanır; disk yazımı her adımda atomik"). Bu belge S06'da aynı sözleşmeyi (komut adları, tek adım kapsamları, kaydetme adımının geri alınması) yerel bir modülle karşılar; S28 gelince modül ortak pakete taşınır, davranış değişmez. S06 kabulünde `Ctrl+Z` alan/taslak/kaydetme adımlarında çalışmadan "geri al/yinele" maddesi kapanmaz.

### 5.7 Türkçe arayüz, uyarılar, erişilebilirlik

- **Dil:** Birincil etiketler ve iletiler sade Türkçe (ör. "Tekil Ad", "Çoğul Ad", "Terfi 1", "Güç", "Çeviklik", "Zekâ", "Karizma", "Seviye", "Tek El", "İki El", "Mızrak", "Okçuluk", "Arbalet", "Atma", "Ateşli", "Ticaret", "Liderlik", "Esir Yönetimi", "İkna", "Mühendislik", "İlk Yardım", "Cerrahi", "Yara Tedavisi", "Envanter Yönetimi", "Gözcülük", "Yol Bulma", "Taktik", "İz Sürme", "Eğitmen", "Talan", "Atlı Okçuluk", "Binicilik", "Atletizm", "Kalkan", "Silah Ustası", "Güçlü Çekiş", "Güçlü Atış", "Güçlü Vuruş", "Demir Beden"). Ham şema/bit adları yalnız yardım ipucunda ve "Gelişmiş" bölümünde.
- **Öneri uyarıları (engellemez, kayıt katmanı hatası değildir):** garanti açık ama envanterde o sınıf eşya yok; terfi kendine/döngüye; kırık referans; envanter > 64 uyarısı; öznitelikler için "3'ün katı önerilir", beceri için "taban öznitelik 3N" ipuçları (`birlik_esya.md:143,146`); eşyada `merchandise` değilse dükkân uyarısı (`birlik_esya.md:76`; bayrak adı kitte doğrulanır). Her uyarı "engellemez" tonunda ve hangi alanda olduğu tıklanabilir.
- **Erişilebilirlik:** Tüm denetimler klavyeyle gezilebilir (Tab sırası: liste → form → sağ ray → alt şerit); odak halkası görünür; onay kutuları `label` bağlı; ikon düğmelerinde (`▲▼✕👁`) erişilebilir ad (`aria-label`: "yukarı taşı", "aşağı taşı", "envanterden çıkar", "3B önizle") ve ipucu; renk tek başına anlam taşımaz (yazılı rozet + simge); dar pencerede sekmeli katlanma; WCAG 2.2 hedefi (odak görünürlüğü, hedef boyutu, kontrast, hareketi azaltma) S06'da UI kontrollerinde gözetilir.

---

## 6. 27 tablonun form düzeni

Her tablo aynı üç sütun iskeletini kullanır; özel sekmelerde orta form zenginleşir. Aşağıdaki 27 krokide alan adları ve satır numaraları `kit-meta/records/<tablo>.toml` dosyasından 2026-12-19'da sayılmıştır. **Parça** sayısı `bits` parçalarının toplamıdır; `flags`/enum'lar ayrıca yazılıdır.

**Ortak iskelet (bütün tablolarda geçerli):**

```
+------------------+----------------------------------------+---------------------------+
| LISTE            | FORM: <tur>                            | ILISKILER                 |
| [ara ...]        | kayit basligi + [Kodu Ac] [Kaydet (n)] |  Bu kaydi kullananlar     |
| filtre cipleri   | +-- GRUP ----------------------------+ |  Bu kaydin referanslari   |
| > secili kayit   | | Etiket [denetim]        (Yazilan)  | |  Kodda gecen yerler      |
| o ...            | +--------------------------------------+ |  Onizleme                 |
+------------------+----------------------------------------+---------------------------+
| ALT SERIT: [Kaynak Onizleme / Fark] [Uyarilar] [Kilit & Kayit Etkisi] [Derle ve Oyna] |
+----------------------------------------------------------------------------------------+
```

### 6.0 27 tablo kataloğu

| # | Tablo (`kind`, `id_prefix`) | Alan / parça | Tipli ters referans (kaynak alan → bu tablo) | Sekme · kroki |
|---|---|---|---|---|
| 1 | `animations` (`animation`, `anim_`, `list=true`) | 4 / 2 | — | 27 Tablo · §6.2.4 |
| 2 | `dialogs` (`dialog`, `""`, `list=true`) | 7 / 0 | — | 27 Tablo · §6.2.14 |
| 3 | `factions` (`faction`, `fac_`) | 7 / 2 | `troops.faction`, `parties.faction`, `party_templates.faction`, `items.sold_in` | Fraksiyonlar · §6.1.5 |
| 4 | `info_pages` (`info_page`, `ip_`) | 3 / 0 | — | 27 Tablo · §6.2.19 |
| 5 | `items` (`item`, `itm_`, `list=true`) | 10 / 15 | `troops.inventory`, `mission_templates.spawn_records` | Eşyalar · §6.1.2 |
| 6 | `map_icons` (`map_icon`, `icon_`) | 8 / 0 | — (`sound` giden ref) | 27 Tablo · §6.2.2 |
| 7 | `menus` (`menu`, `menu_`) | 6 / 2 | `parties.menu`, `party_templates.menu` | 27 Tablo · §6.2.13 |
| 8 | `meshes` (`mesh`, `mesh_`) | 12 / 0 | `presentations.background_mesh` | 27 Tablo · §6.2.3 |
| 9 | `mission_templates` (`mission_template`, `mst_`) | 6 / 0 | — (`spawn_records` içinde `ref:items`) | 27 Tablo · §6.2.12 |
| 10 | `music` (`track`, `track_`) | 4 / 0 | — | 27 Tablo · §6.2.7 |
| 11 | `particle_systems` (`particle_system`, `psys_`) | 24 / 0 | `skins.blood_particles_1`, `skins.blood_particles_2` | 27 Tablo · §6.2.8 |
| 12 | `parties` (`party`, `p_`) | 12 / 7 | `parties.ai_target` | Partiler · §6.1.4 |
| 13 | `party_templates` (`party_template`, `pt_`) | 7 / 7 | `parties.party_template` | Parti Şablonları · §6.1.3 |
| 14 | `postfx_params` (`postfx_param`, `pfx_`) | 6 / 0 | — | 27 Tablo · §6.2.9 |
| 15 | `presentations` (`presentation`, `prsnt_`) | 4 / 0 | — | 27 Tablo · §6.2.11 |
| 16 | `quests` (`quest`, `qst_`) | 4 / 0 | — | Görevler · §6.1.8 |
| 17 | `scene_props` (`scene_prop`, `spr_`) | 5 / 0 | — | Sahne Nesneleri · §6.1.7 |
| 18 | `scenes` (`scene`, `scn_`) | 11 / 0 | — | 27 Tablo · §6.2.1 |
| 19 | `scripts` (`script`, `script_`) | 2 / 0 | — | 27 Tablo · §6.2.17 |
| 20 | `simple_triggers` (`simple_trigger`, `""`) | 2 / 0 | — | 27 Tablo · §6.2.16 |
| 21 | `skills` (`skill`, `skl_`) | 5 / 0 | — | Beceriler · §6.1.6 |
| 22 | `skins` (`skin`, `""`) | 18 / 0 | — (`blood_particles_*` giden ref) | 27 Tablo · §6.2.5 |
| 23 | `sounds` (`sound`, `snd_`) | 3 / 0 | `map_icons.sound` | 27 Tablo · §6.2.6 |
| 24 | `strings` (`string`, `str_`) | 2 / 0 | — | 27 Tablo · §6.2.18 |
| 25 | `tableau_materials` (`tableau_material`, `tableau_`) | 10 / 0 | — | 27 Tablo · §6.2.10 |
| 26 | `triggers` (`trigger`, `""`) | 5 / 0 | — | 27 Tablo · §6.2.15 |
| 27 | `troops` (`troop`, `trp_`, `list=true`) | 16 / 56 | `troops.upgrade_1`, `troops.upgrade_2`, `parties.stacks` | Birlikler · §6.1.1 |

Notlar: (a) `id_prefix = ""` olan tablolarda kimlik öneki önerilmez (`dialogs`, `simple_triggers`, `skins`, `triggers`; `skins.toml:9` "atlas bu tabloya id_prefix vermez — `ID_skins.py` yok"). (b) `list = true` dört tabloda (animations, dialogs, items, troops) kayıt kimliği `id` alanının yanı sıra liste konumuyladır (`table_schemas.rs:13-41` şema başlıkları). (c) `party_templates.stacks` `raw` olduğu için `troops`'a ters ref üretmez (§5.3, §6.1.3). (d) `factions.relations` ilk bileşeni `text`'tir; tipli ters ref değildir (§6.1.5). (e) Tablo adları `table_schemas.rs:58-65` `table_for_kind` ile çözülür; `town`/`castle`/`village` `parties` tablosudur.

---

### 6.1 Özel sekmeler (8)

#### 6.1.1 Birlikler — `troops` (`trp_`, `list=true`; `troops.toml:7-452`)

**Morgh karşılığı:** Troop Editor'ün tamamı (§3.1, `birlik_esya.md:43-66`). Şema 16 alan / 56 parça: `id@13`, `name@18`, `plural_name@23`, `troop_flags@31`, `scene@41`, `reserved@61`, `faction@66`, `inventory@71`, `attributes@77`, `weapon_proficiencies@117`, `skills@167`, `face_code@424`, `face_code_2@429`, `troop_image@435`, `upgrade_1@443`, `upgrade_2@451`.

**Orta form (gruplar):**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik & Terfi | `id` salt okur; `name` "Tekil Ad"; `plural_name` "Çoğul Ad"; `upgrade_1`, `upgrade_2` → aranabilir hedef seçici (`ref:troops`, `default=0`) "0 · yok" seçeneğiyle; hedefte ad, seviye, fraksiyon görünür | Kendine terfi / döngü uyarısı; kırık hedef uyarısı; "yok" yazımı S06'da kayıt katmanından doğrulanır (`DIL_V1.md:401`: `none`) |
| Fraksiyon | `faction` (`ref:factions`) aranabilir seçici; satırda renk noktası + ad | Hedef yoksa "bulunamadı" uyarısı |
| Öznitelikler | `attributes@77` parçaları: `level@32/8` Seviye, `strength@0/8` Güç, `agility@8/8` Çeviklik, `intelligence@16/8` Zekâ, `charisma@24/8` Karizma → sayı + artır/azalt; 0–255 | Morgh sırası INT/STR/AGI/CHA + seviye (`birlik_esya.md:15,54`); "3'ün katı önerilir" ipucu uyarı (`birlik_esya.md:143`) |
| Silah yetkinlikleri | `weapon_proficiencies@117`: `one_handed@0/10` Tek El, `two_handed@10/10` İki El, `polearm@20/10` Mızrak, `archery@30/10` Okçuluk, `crossbow@40/10` Arbalet, `throwing@50/10` Atma, `firearm@60/10` Ateşli → sayı + çubuk; 10 bit → 0–1023 | Tipik oyun aralığı 0–1000 notu (`birlik_esya.md:169`) |
| Beceriler | `skills@167`: 42 parça, 4 bit → 0–15; 6×7 ızgara; 24 adlı hücre + 18 `reserved_*` hücre; `↑↓`/`Tab` ile gezinme | `reserved_*` hücreler "Ayrılmış yuvalar (18)" düğmesi altında katlanır; adlı hücreler aşağıdaki tabloda |
| Bayraklar | `troop_flags@32` (`flags:tf_…`, `default=0`): cinsiyet radyosu (Erkek = 0 / Kadın = `tf_female`), diğer `tf_*` onay kutuları | `tf_male` sıfır tabanıdır; aşağıdaki bayrak tablosu |
| Garanti | 8 onay kutusu: Zırh `tf_guarantee_armor`, Kask `tf_guarantee_helmet`, Eldiven `tf_guarantee_gloves`, Çizme `tf_guarantee_boots`, At `tf_guarantee_horse`, Kalkan `tf_guarantee_shield`, Menzilli `tf_guarantee_ranged`, Mızrak `tf_guarantee_polearm` | `header_troops.py:23-30`; `kit-meta/easy/constants.json`; envanterle tutarlılık uyarısı (`birlik_esya.md:146`) |
| Yüz | `face_code@424` "Yüz 1"; `face_code_2@429` "Yüz 2 (isteğe bağlı)" tam sayı; yardım: "oyun içi Ctrl+E ile üretilir" (`birlik_esya.md:61,148`) | Yüz önizlemesi/üreticisi yok (S27 dışı); alanlar ham sayı kabul eder |
| Gelişmiş | `scene@41` `bits`: `site@0/16` "Sahne (site)", `entry@16/8` "Giriş noktası (entry)"; `reserved@61` "Ayrılmış (kit)"; `troop_image@435` "Birlik görseli (isteğe bağlı)" metin | Katlanmış gelişmiş bölüm; `troop_image` varlık adı olarak metin kutusu (görsel seçici S06'da dosya taramasıyla eklenebilir; biçim doğrulanmadı) |

**Beceri hücreleri (şemadaki sıra; `troops.toml:167-421`):**

| Yuva | Şema adı | Türkçe etiket | Yuva | Şema adı | Türkçe etiket |
|---|---|---|---|---|---|
| 0 | `trade` | Ticaret | 17 | `trainer` | Eğitmen |
| 1 | `leadership` | Liderlik | 22 | `looting` | Talan |
| 2 | `prisoner_management` | Esir Yönetimi | 23 | `horse_archery` | Atlı Okçuluk |
| 3–6 | `reserved_1..4` | Ayrılmış 1–4 | 24 | `riding` | Binicilik |
| 7 | `persuasion` | İkna | 25 | `athletics` | Atletizm |
| 8 | `engineer` | Mühendislik | 26 | `shield` | Kalkan |
| 9 | `first_aid` | İlk Yardım | 27 | `weapon_master` | Silah Ustası |
| 10 | `surgery` | Cerrahi | 28–32 | `reserved_9..13` | Ayrılmış 9–13 |
| 11 | `wound_treatment` | Yara Tedavisi | 33 | `power_draw` | Güçlü Çekiş |
| 12 | `inventory_management` | Envanter Yönetimi | 34 | `power_throw` | Güçlü Atış |
| 13 | `spotting` | Gözcülük | 35 | `power_strike` | Güçlü Vuruş |
| 14 | `pathfinding` | Yol Bulma | 36 | `ironflesh` | Demir Beden |
| 15 | `tactics` | Taktik | 37–41 | `reserved_14..18` | Ayrılmış 14–18 |
| 16 | `tracking` | İz Sürme | 18–21 | `reserved_5..8` | Ayrılmış 5–8 |

**Bayraklar (`troops.toml:31-39`; `tf_` adları `kit-meta/easy/constants.json`):** `tf_female` Kadın (cinsiyet radyosu; `tf_male` = 0 taban), `tf_undead` Ölümsüz, `tf_hero` Kahraman, `tf_inactive` Pasif, `tf_unkillable` Öldürülemez, `tf_allways_fall_dead` Daima Ölür, `tf_no_capture_alive` Canlı Esir Alınamaz, `tf_mounted` Ata Biner, `tf_is_merchant` Tüccar, `tf_randomize_face` Yüzü Rastgele, `tf_unmoveable_in_party_window` Parti Penceresinde Taşınamaz. (`tf_guarantee_` önek bir bayrak değil, yukarıdaki 8 garanti bayrağının önekidir.)

**Sağ ray:** (1) **Bu birliği kim kullanıyor** — terfi ebeveynleri (`troops.upgrade_1/2`), `parties.stacks` satırları (parti adı + sayı), `party_templates.stacks` ham → "tipli ilişki üretilemez" notu, kodda geçen yerler. (2) **Terfi ağacı** — ebeveyn/çocuk düğümleri, döngü uyarısı, düğüme tıkla seç. (3) **Envanter (n/64)** — düzenleyici: 1 tabanlı sıra no, eşya adı/id, kısa özet; `▲ yukarı / ▼ aşağı / ✕ sil / 👁 3B`; altında **"Eşya Ekle +"** paleti: ad/id arama, tür çipleri (`item_flags` tür baytından), istatistik satırı, çift tık/Enter/Ctrl+Enter ile sona ekle; 64 yuva sayacı uyarı amaçlıdır (yuva sayısı sahibinin ekran görüntüsüne dayanır, `birlik_esya.md:24,59`; gerçek sınır kayıt katmanının verdiği sözle belirlenir). (4) **Önizleme (3B)** — `BrfMeshScene` ile statik ilk mesh'ler; S27 tam giydirme.

```
+-- KAYIT ATOLYESI > BIRLIKLER (142) ----------------------------------------------------+
| [Ara: ad / id / cogul] Fraksiyon:[Tumu v] [Tumu|Yazilanlar] [+ Yeni] [Cogalt] [Toplu]   |
+-----------------------+--------------------------------------------+---------------------+
| LISTE (142)           | swadian_knight  "Swadian Knight"           | BU BIRLIGI KIM      |
| > trp_swadian_knight  | troops.uw:41  override  [Kodu Ac] [Kaydet (2)] | KULLANIYOR      |
|   Sv.26  override     | +-- KIMLIK & TERFI ----------------------+ |  Terfi ebeveyni     |
| o trp_swadian_recruit | | id     swadian_knight  (salt okur)      | |   trp_swadian_militia|
|   Sv.5   yeni         | | Tekil  [Swadian Knight              ]   | |  Partiler (stacks)  |
| o trp_vaegir_knight   | | Cogul  [Swadian Knights             ]   | |   p_town_1  (x2)    |
|   Sv.24  override     | | Terfi1 [trp_swadian_knight_1_2     v]   | |  Parti sablonlari   |
| ...                   | | Terfi2 [0 - yok                    v]   | |   stacks ham metin  |
|                       | | Fraksiyon [O Swadian Kralligi      v]   | |   tipli iliski yok  |
| * 3 taslak  ! 1      | +-----------------------------------------+ |  Kodda (4)          |
|                       | +-- OZNITELIKLER (0-255) ----------------+ |                     |
|                       | | Seviye[26] Guclu[24] Cevik[14]          | | TERFI AGACI         |
|                       | | Zeka[9] Karizma[12]                     | |   swadian_militia   |
|                       | | ipucu: 3'un kati onerilir               | |        |            |
|                       | +-----------------------------------------+ |        v            |
|                       | +-- SILAH YETKINLIKLERI (0-1023) --------+ |  swadian_knight     |
|                       | | Tek El [140] Iki El [120] Mizrak [...]  | |   /           \     |
|                       | | Okculuk [...] Arbalet [...] Atma [...]   | | _knight_1_2   _1_3  |
|                       | | Atesli [...]                            | |                     |
|                       | +-----------------------------------------+ | ENVANTER (11/64)    |
|                       | +-- BECERILER (6x7, 0-15) ---------------+ | 1 itm_sword   ^vx@  |
|                       | | [Ticaret 0][Liderlik 0][Esir Y. 1] ...  | | 2 itm_shield  ^vx@  |
|                       | | 24 adli hucre; [Ayrilmis yuvalar (18) >]| | 3 itm_boots   ^vx@  |
|                       | +-----------------------------------------+ | ...                 |
|                       | +-- BAYRAKLAR & GARANTI -----------------+ | [Esiya Ekle +]      |
|                       | | Cinsiyet: (o) Erkek  ( ) Kadin          | | +-- Ara: ad/id ---+ |
|                       | | [x] Kahraman [ ] Olumsuz [ ] Pasif ...  | | | (Silah)(Zirh)   | |
|                       | | Garanti: [x] Zirh [ ] Kask [x] At ...   | | | itm_iron_sword  | |
|                       | +-----------------------------------------+ | | 35b kes - 1.5kg | |
|                       | +-- YUZ & GELISMIS ----------------------+ | +-----------------+ |
|                       | | Yuz 1 [   ] Yuz 2 [   ]  (Ctrl+E ile)   | | ONIZLEME (3B)       |
|                       | | > Sahne (site/entry), reserved, gorsel  | | [statik mesh]       |
|                       | +-----------------------------------------+ | [Varlik'a Ac]       |
+-----------------------+--------------------------------------------+---------------------+
| KAYNAK ONIZLEME  features/world.uw:15   [Fark]                 [Kaydet] [Derle ve Oyna] |
|  +level 26 (kalitim 22)   +inventory ...   -> yalniz yazilan alanlar islenir           |
+-----------------------------------------------------------------------------------------+
```

**Uyarılar:** garanti açık ama envanterde o sınıftan eşya yok; terfi döngüsü/kendine terfi; kırık terfi/fraksiyon/eşya hedefi; envanter 64'ü aşıyor; öznitelik/beceri ipuçları (engellemez; `birlik_esya.md:141,143,146`). **S06 kabulü:** bu gruplardaki her alan düzenlenebilir; 42 hücre + 8 garanti + 64 yuvalık envanter (ekle/çıkar/taşı/palet); `+ Yeni`/`Çoğalt`/kaydet/geri al; sağ ray 3 bölüm; kaynak önizleme + kilit öngörüsü.

#### 6.1.2 Eşyalar — `items` (`itm_`, `list=true`; `items.toml:7-187`)

**Morgh karşılığı:** Item Editor (§3.1, `birlik_esya.md:68-82`). Şema 10 alan / 15 parça: `id@13`, `name@18`, `meshes@23`, `item_flags@33`, `item_capabilities@48`, `value@65`, `item_stats@73`, `modifier_bits@170`, `triggers@176`, `sold_in@184`.

**Orta form (gruplar):**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik | `id` salt okur; `name` "Ad" | Çoğul ad şemada **yok** (§1.3) |
| Tür & bayraklar | `item_flags@33` (`flags:itp_`): **Tür** seçici (`enums`: maske 255, önek `itp_type_`; düşük bayt türdür `itp_type_* = 0x1..0x14`, 0'ı adlandıran kit sabiti yok, `items.toml:30-39`) + bağlantı eki seçici (`mask=itp_attachment_mask`, `prefix=itp_attach_armature`, `items.toml:42-43`) + kalan `itp_*` bayrakları onay kutusu | Tür 0/boşsa "tür seçilmedi" uyarısı; `merchandise` uyarısı (`birlik_esya.md:76`; bayrak adı kitte doğrulanır) |
| Yetenekler (capabilities) | `item_capabilities@48` (`flags:itcf_`): üç maskeli grup enum — `itcf_shoot_mask`/`itcf_shoot_`, `itcf_carry_mask`/`itcf_carry_`, `itcf_reload_mask`/`itcf_reload_` (`items.toml:48-63`) + kalan `itcf_*` onay kutuları | Grup enum'ları seçici, tek bitler onay kutusu |
| Modifier | `modifier_bits@170` (`flags:imodbit_`, `default=0`) | Onay kutuları |
| Değer & istatistikler | `value@65` "Değer" tam sayı; `item_stats@73-168` 15 parça (aşağıdaki tablo) | Türe göre öne çıkanlar üstte; ilgisiz parçalar katlanır **ama gizlenmez** (tür→istatistik eşlemesi S07'de kit yorumlarıyla doğrulanır) |
| Mesh listesi | `meshes@23` (`list:tuple:text,number_raw`, `default=[]`, `asset_kind=mesh`): satır = mesh adı metin + sayısal değer (anlamı S07'de doğrulanır, etiket "Değer") + `▲▼✕`; `[+ Mesh Seç (BRF)…]` | BRF mesh seçici `parse_brf_summary` ile çalışma alanı mesh'lerini listeler; seçili satır `BrfMeshScene` ile önizlenir |
| Trigger'lar | `triggers@176` (`raw`, `optional`): "Gelişmiş (ham metin)" + `[Kodu Ac]` | Kayıt katmanı doğrulaması zorunlu |
| Satıldığı fraksiyonlar | `sold_in@184` (`list:ref:factions`, `optional`, `default=[]`): fraksiyon çipleri ekle/çıkar | Renk noktası + ad |

**`item_stats` 15 parça (`items.toml:73-168`; genişlik `w` → üst sınır `2^w − 1`):**

| Parça | Türkçe | Bit | Parça | Türkçe | Bit |
|---|---|---|---|---|---|
| `head_armor` | Baş Zırhı | 0/8 | `thrust_damage_type` | Dürtme Hasar Türü | 68/2 |
| `body_armor` | Gövde Zırhı | 8/8 | `weapon_length` | Uzunluk | 70/10 |
| `leg_armor` | Bacak Zırhı | 16/8 | `speed_rating` | Hız | 80/8 |
| `weight` | Ağırlık | 24/8 | `shoot_speed` | Atış Hızı | 90/10 |
| `difficulty` | Güçlük | 32/8 | `max_ammo` | Mermi Kapasitesi | 100/8 |
| `hit_points` | Dayanıklılık | 40/16 | `abundance` | Bolluk | 110/8 |
| `swing_damage` | Kesme Hasarı | 50/8 | `thrust_damage` | Dürtme Hasarı | 60/8 |
| `swing_damage_type` | Kesme Hasar Türü | 58/2 | | | |

**Sağ ray:** (1) **Bu eşyayı kim kullanıyor** — birlikler (`troops.inventory` içindeki yuvalar; "12 birlik · 17 yuva"), şablonlar (`mission_templates.spawn_records`), kodda geçen yerler. (2) **Toplu işlemler** — `Tüm birliklerde değiştir` (referans değiştir: bu eşya → başka eşya, §5.4), `Tüm envanterlerden çıkar` (listeden çıkar, §5.4). (3) **Önizleme (3B)** — mesh listesinde seçili mesh `BrfMeshScene` ile; `[Varlık Atölyesi'nde Aç]`.

```
+-- KAYIT ATOLYESI > ESYALAR (312) ------------------------------------------------------+
| [Ara: ad/id/tur] Tur:[Tumu v] [Tumu|Yazilanlar] [+ Yeni] [Cogalt] [Toplu]  A|B Kiyasla  |
+-----------------------+--------------------------------------------+---------------------+
| LISTE (312)           | itm_iron_sword  "Iron Sword"               | BU ESYAYI KIM       |
| > itm_iron_sword      | items.uw:88  yeni  like practice_sword     | KULLANIYOR          |
|   Kilic 35b 1.5kg     | [Kodu Ac] [Kaydet (3)]                    |  Birlikler (12)     |
| o itm_iron_shield     | +-- KIMLIK ------------------------------+ |   trp_infantry (2)  |
|   Kalkan ...          | | id itm_iron_sword (salt okur)          | |   trp_sergeant (1)  |
| ...                   | | Ad [Iron Sword                      ]  | |   ... +10           |
|                       | +----------------------------------------+ |  Sablonlar (1)      |
| * 3 taslak  ! 1      | +-- TUR, BAYRAKLAR & YETENEKLER --------+ |   mst_arena         |
|                       | | Tur (itp_type_): (o)Kilic ( )Balta ... | | [Tum birliklerde    |
|                       | | Baglanti eki: [itp_attach_armature v]  | |  degistir]          |
|                       | | Bayraklar (itp_*): [x] merchandise ...  | | [Tum envanterlerden |
|                       | | Yetenekler: shoot_[...] carry_[...]     | |  cikar]             |
|                       | |             reload_[...] + tek bitler  | |                     |
|                       | | Modifier (imodbit_*): [ ] ... [ ] ...  | | ONIZLEME (3B)       |
|                       | +----------------------------------------+ | [mesh onizleme]     |
|                       | +-- DEGER & ISTATISTIKLER ---------------+ |  [Varlik'ta Ac]     |
|                       | | Deger [350]                            | |                     |
|                       | | One cikanlar (ture gore) +              | |                     |
|                       | | digerleri katlanmis 15 parca:          | |                     |
|                       | | Bas/Govde/Bacak Zirhi, Agirlik, ...    | |                     |
|                       | +----------------------------------------+ |                     |
|                       | +-- MESH LISTESI ------------------------+ |                     |
|                       | | 1 [iron_sword_01    ] [  1] ^ v x goz  | |                     |
|                       | | 2 [iron_sword_lod   ] [  1] ^ v x goz  | |                     |
|                       | | [+ Mesh Sec (BRF)...]                  | |                     |
|                       | +----------------------------------------+ |                     |
|                       | +-- TRIGGER'LAR (ham) -------------------+ |                     |
|                       | | (bos)                        [Kodu Ac]  | |                     |
|                       | +----------------------------------------+ |                     |
|                       | +-- SATILDIGI FRAKSIYONLAR --------------+ |                     |
|                       | | [O Swadia x] [O Vaegir x]  [+ Ekle v]  | |                     |
|                       | +----------------------------------------+ |                     |
+-----------------------+--------------------------------------------+---------------------+
| KAYNAK ONIZLEME  items.uw:88  [Fark]                      [Kaydet] [Derle ve Oyna]     |
+-----------------------------------------------------------------------------------------+
```

**Uyarılar:** tür 0; kırık fraksiyon (`sold_in`); `itp_merchandise` değil uyarısı (bayrak adı kitte doğrulanır); `meshes` boş. **S07 kabulü:** yukarıdaki tüm gruplar + `+ Yeni`/`Çoğalt`/kaydet/geri al; mesh ekle/sil/3B önizleme; sağ ray kullanan birlikler + toplu işlem bağlantıları; kaynak önizleme + kilit öngörüsü.

#### 6.1.3 Parti Şablonları — `party_templates` (`pt_`; `party_templates.toml:5-97`)

**Morgh karşılığı:** Party Templates editörü: ID, ad, fraksiyon, kişilik, üyeler (birlik + sayı), loot; yeni eklemek modül sistemiyle (`birlik_esya.md:15,89`). Şema 7 alan / 7 parça: `id@10`, `name@15`, `party_flags@23`, `menu@56`, `faction@63`, `personality@72`, `stacks@96`.

**Orta form:**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik | `id`, `name` "Ad" | |
| Aidiyet | `menu` (`ref:menus`, `default=0`) menü seçici; `faction` (`ref:factions`) fraksiyon seçici | `default=0` "yok/0" seçeneği; kırık ref uyarısı |
| Bayraklar | `party_flags@23` parçaları: `icon@0/8` "İkon (8 bit, 0–255)" sayı; `flags@8/19` "Bayraklar (19 bit)" sayı + ham; `carry_goods@48/8` "Erzak Taşır (0–255)" sayı; `carry_gold@56/8` "Altın Taşır (0–255)" sayı | `icon`'un `map_icons` kaydına birebir bağı **doğrulanamadı**; kitte doğrulanmadan otomatik bağ kurulmaz. Parametreli parçaların adlı alt bayrakları şemada yok |
| Kişilik | `personality@72` parçaları: `courage@0/4` "Cesaret (0–15)", `aggressiveness@4/4` "Saldırganlık (0–15)", `banditness@8/1` "Haydutluk" onay kutusu | |
| Üyeler & loot (`stacks`) | `stacks@96` `ty = "raw"` → **şema engeli** uyarı kutusu + "Gelişmiş (ham metin)" + `[Kodu Ac]` | Kit yorumu: "bir stack `(troop, min, max[, member flags])` demetidir; records core'da tuple eleman türü yok" (`party_templates.toml:92-93`). Tipli üye/loot düzenleyicisi S08'de şema/core tiplendirilince (ya da bu alan için kitteki yapıya göre ayrılmış doğrulayıcıyla) açılır; o güne dek **ham metin + doğrulama**; Morgh'un "loot" alanının bu demette nasıl durduğu kitle doğrulanmadan modellenmez |

```
+-- KAYIT ATOLYESI > PARTI SABLONLARI (64) ----------------------------------------------+
| [Ara: ad/id] Fraksiyon:[Tumu v] [Tumu|Yazilanlar] [+ Yeni] [Cogalt] [Toplu]            |
+-----------------------+--------------------------------------------+---------------------+
| LISTE (64)            | pt_looters  "Looters"                      | BU SABLONU KULLANAN |
| > pt_looters          | party_templates.uw:18  new like ...        | PARTILER (2)        |
|   pt_bandits_forest   | [Kodu Ac] [Kaydet (n)]                    |  p_bandits_1        |
| o pt_caravan          | +-- KIMLIK ------------------------------+ |  p_bandits_2        |
| ...                   | | id pt_looters (salt okur) [Ad .......] | | [p_bandits_1'de Ac] |
|                       | +----------------------------------------+ |                     |
|                       | +-- AIDIYET -----------------------------+ | REFERANSLAR         |
|                       | | Menu [menu_none v] Fraksiyon [fac_.. v] | |  menu -> menu_none  |
|                       | +----------------------------------------+ |  faction -> fac_... |
|                       | +-- BAYRAKLAR ---------------------------+ |  [OK] / [!] yok     |
|                       | | Ikon [ 0 ] (0-255)  Bayraklar [ 0 ]    | |                     |
|                       | | Erzak Tasir [0]  Altin Tasir [0]       | | UYELER (stacks)     |
|                       | +----------------------------------------+ |  HAM METIN          |
|                       | +-- KISILIK ------------------------------+ |  sema tiplenmemis   |
|                       | | Cesaret [0] (0-15)  Saldirganlik [0]   | |  -> tipli iliski   |
|                       | | [ ] Haydutluk                           | |     uretilemez      |
|                       | +----------------------------------------+ |                     |
|                       | +-- UYELER & LOOT (HAM) ------------------+ | KODDA GECENLER (2)  |
|                       | | [!] stacks semada raw; tipli editor     | |  features/x.uw:22   |
|                       | |     S08'de sema duzeltmesiyle acilir.   | |                     |
|                       | | [ (trp_looter 4 8) ...            ]     | |                     |
|                       | +----------------------------------------+ |                     |
+-----------------------+--------------------------------------------+---------------------+
```

**Uyarılar:** `stacks` ham uyarısı; kırık menü/fraksiyon ref'i. **S08 kabulü:** yukarıdaki gruplar; `stacks` için en az ham metin + doğrulama; tipli üye/loot düzenleyicisi ancak şema/core değişikliğiyle (§8).

#### 6.1.4 Partiler — `parties` (`p_`; `parties.toml:5-136`)

**Morgh karşılığı:** Parties editörü: ID, ad, fraksiyon, X/Y, bayraklar, ikon maskesi, hedef parti listesi (`birlik_esya.md:15,88`). Şema 12 alan / 7 parça: `id@10`, `name@15`, `party_flags@23`, `menu@56`, `party_template@66`, `faction@73`, `personality@82`, `ai_behavior@106`, `ai_target@116`, `initial_coordinates@123`, `stacks@129`, `direction@135`.

**Orta form:**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik | `id`, `name` "Ad" | |
| Aidiyet | `menu` (`ref:menus`, `default=0`), `party_template` (`ref:party_templates`, `default=0`), `faction` (`ref:factions`) → aranabilir seçiciler | `0 · yok` seçeneği; kırık ref uyarısı |
| Bayraklar | `party_flags@23`: `icon@0/8` "İkon (0–255)" sayı; `flags@8/19` "Bayraklar (19 bit)" sayı + ham; `carry_goods@48/8` "Erzak Taşır"; `carry_gold@56/8` "Altın Taşır" (0–255) | İkon ↔ `map_icons` bağı doğrulanmadı |
| Kişilik | `personality@82`: Cesaret (0–15), Saldırganlık (0–15), Haydutluk onay kutusu | |
| Yapay zekâ & konum | `ai_behavior@106` (`flags:ai_bhvr_`, `enums`: maske `0xFF`, önek `ai_bhvr_`, sıfır `ai_bhvr_hold`; 0–11 kit adları `parties.toml:104-111`) → seçici; `ai_target@116` (`ref:parties`, `default=0`) parti seçici; `initial_coordinates@123` X / Y ondalık (milli) + `[Haritada Seç]` (Harita Atölyesi'ne bağlanır; mevcut harita paneli parti konumu düzenler `genel_yapi.md:64`); `direction@135` ondalık (milli, isteğe bağlı) | Konum seçici bu atölyede harita çizmez; Harita Atölyesi'ne köprü |
| Birlikler (`stacks`) | `stacks@129` (`list:tuple:ref:troops,number_raw,flags:pmf_`, `default=[]`): satır tablosu — Birlik (aranabilir seçici) · Sayı (tam sayı) · `pmf_` bayrakları (kit sabitleriyle çipler/onay kutuları; değerler S08'de `pmf_` kümesinden) · satır ekle/sil/sırala | Satır sırası korunur; kırık birlik hedefi uyarısı |

```
+-- KAYIT ATOLYESI > PARTILER (86) ------------------------------------------------------+
| [Ara: ad/id] Fraksiyon:[Tumu v] Tur:[Tumu v] [Tumu|Yazilanlar] [+ Yeni] [Cogalt]       |
+-----------------------+--------------------------------------------+---------------------+
| LISTE (86)            | p_town_1  "Praven"                         | BU PARTIYI HEDEF    |
| > p_town_1            | parties.uw:12  override  [Kodu Ac] [Kaydet]| SECEN PARTILER (0)  |
|   Praven  Sv. town    | +-- KIMLIK & AIDIYET --------------------+ |  (yok)              |
| o p_bandits_1         | | id p_town_1 | Ad [Praven           ]  | | REFERANSLAR         |
|   ...                 | | Sablon [pt_town_faction v]  (0=yok)    | |  menu -> menu_town  |
|                       | | Fraksiyon [O Swadia v]  Menu [menu_.. v]| |  sablon -> pt_...   |
|                       | +----------------------------------------+ |  fraksiyon -> fac_  |
|                       | +-- BAYRAKLAR & KISILIK ------------------+ |  hedef -> (yok/0)   |
|                       | | Ikon [ 0 ] (0-255)  Bayraklar [ 0 ]    | |  [OK] / [!]         |
|                       | | Erzak [0]  Altin [0]                   | |                     |
|                       | | Cesaret [0] Saldirganlik [0] [ ]Haydut | | HARITADA GOSTER     |
|                       | +----------------------------------------+ |  X 12.500  Y 8.250  |
|                       | +-- YAPAY ZEKA & KONUM -------------------+ |  [Harita Atolyesi]  |
|                       | | Davranis [ai_bhvr_hold v]              | |                     |
|                       | | Hedef parti [0 - yok v]                | |                     |
|                       | | X [12.500] Y [8.250]  [Haritada Sec]   | |                     |
|                       | | Yon [    ] (istege bagli, milli)       | |                     |
|                       | +----------------------------------------+ |                     |
|                       | +-- BIRLIKLER (stacks) -------------------+ | KODDA GECENLER (3)  |
|                       | | 1 [trp_town_walker  v] [5] [pmf: ...] ^vx| |  features/a.uw:14   |
|                       | | 2 [trp_mercenary   v] [2] [pmf: ...] ^vx| |                     |
|                       | | [+ Satir Ekle]                          | |                     |
|                       | +----------------------------------------+ |                     |
+-----------------------+--------------------------------------------+---------------------+
```

**Uyarılar:** kırık ref'ler (menü, şablon, fraksiyon, hedef parti, `stacks` birlikleri); `ai_target` kendini gösterirse bilgi. **S08 kabulü:** tüm gruplar; `stacks` ekle/sil/sırala; sağ ray ters ref (`ai_target`) + ileri ref çözümü + Harita köprüsü.

#### 6.1.5 Fraksiyonlar — `factions` (`fac_`; `factions.toml:5-56`)

**Morgh karşılığı:** Faction editörü: ID, ad, renk, ilişkiler (`birlik_esya.md:15,90`). Şema 7 alan / 2 parça: `id@10`, `name@15`, `faction_flags@20`, `coherence@38`, `relations@43`, `ranks@49`, `faction_color@54`.

**Orta form:**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik & renk | `id`, `name` "Ad", `faction_color@54` (`number_raw`, isteğe bağlı): tam sayı + renk örneği + renk seçici | Kodlama (ör. 0xRRGGBB) **doğrulanamadı**; S08 kit verisiyle doğrulanana dek renk seçici kapalı, ham sayı + "biçim doğrulanmadı" notu |
| Bayraklar & uyum | `faction_flags@20` parçaları: `always_hide_label@0/1` onay kutusu "Etiketi her zaman gizle"; `max_player_rating@8/8` "Oyuncuya azami derece (0–255)" sayı; `coherence@38` (`number_milli`) "Uyum" ondalık | `factions.toml:22-35` |
| İlişkiler | `relations@43` (`list:tuple:text,number_milli`, `default=[]`): satır tablosu — Hedef fraksiyon (aranabilir seçici; şema tipi `text`, kitte hedef id metni beklenir; S08'de doğrulanır) · İlişki değeri (ondalık milli) · ekle/sil/sırala | Kırık hedef uyarısı |
| Rütbeler | `ranks@49` (`raw`): "Gelişmiş (ham metin)" + `[Kodu Ac]` | Kit yapısı bu belgede doğrulanmadı |

```
+-- KAYIT ATOLYESI > FRAKSIYONLAR (22) --------------------------------------------------+
| [Ara: ad/id] [Tumu|Yazilanlar] [+ Yeni] [Cogalt] [Toplu]                               |
+-----------------------+--------------------------------------------+---------------------+
| LISTE (22)            | fac_kingdom_1  "Kingdom of Swadia"         | BU FRAKSIYONUN       |
| > fac_kingdom_1       | factions.uw:8  override  [Kodu Ac] [Kaydet]|  Birlikleri (14)     |
|   [O] Swadia         | +-- KIMLIK & RENK -----------------------+ |   Sv.5-30, 14 kayit  |
| o fac_kingdom_2       | | id fac_kingdom_1  Ad [Kingdom of ... ]  | |  Partiler (9)        |
|   [O] Vaegirs        | | Renk [0x89B5D1]  [renk kutusu: dogrulanmadi]| |  Parti sablonlari (2)|
| ...                   | +----------------------------------------+ |  Satilan esyalar (6) |
|                       | +-- BAYRAKLAR & UYUM --------------------+ |   itm_iron_sword ... |
|                       | | [ ] Etiketi her zaman gizle             | |                     |
|                       | | Oyuncuya azami derece [ 0 ] (0-255)     | | ILISKILER (giden)    |
|                       | | Uyum [0.000] (milli)                    | |  fac_kingdom_2 -> .. |
|                       | +----------------------------------------+ |  fac_kingdom_3 -> .. |
|                       | +-- ILISKILER ---------------------------+ |  (gelen: tipli degil)|
|                       | | 1 [fac_kingdom_2      v] [  0.000] ^vx | |                     |
|                       | | 2 [fac_kingdom_3      v] [ 25.000] ^vx | | RENK ORNEGI         |
|                       | | [+ Satir Ekle]                         | |  [ #89B5D1 ] (dogrulanmadi)|
|                       | +----------------------------------------+ | KODDA GECENLER (5)  |
|                       | +-- RUTBELER (HAM) ----------------------+ |  features/a.uw:9    |
|                       | | ranks: (bos)                 [Kodu Ac]  | |                     |
|                       | +----------------------------------------+ |                     |
+-----------------------+--------------------------------------------+---------------------+
```

**Uyarılar:** kırık ilişki hedefi; `always_hide_label` + etiket görünürlüğü yalnız bilgi. **S08 kabulü:** tüm gruplar; sağ ray 4 ters ref listesi + ilişki özeti + renk örneği (kodlama doğrulanınca).

#### 6.1.6 Beceriler — `skills` (`skl_`; `skills.toml:5-40`)

**Morgh karşılığı:** Morgh'ta ayrı Beceri editörü **doğrulanamadı** (`birlik_esya.md:91`); form şema alanlarının tamamını karşılar. Şema 5 alan: `id@10`, `name@15`, `skill_flags@20`, `maximum_level@33`, `description@38`.

**Orta form:**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik | `id`, `name` "Ad" | |
| Bayraklar & taban öznitelik | `skill_flags@20` (`flags:sf_base_att_,sf_effects_party,sf_inactive`, `default=0`, `zero=sf_base_att_str`; `enums`: maske 3, önek `sf_base_att_`, `skills.toml:20-30`): "Taban öznitelik" seçici (Güç / Çeviklik / Zekâ / Karizma — `sf_base_att_*` sabitleri); "Partiye etki eder" (`sf_effects_party`) ve "Pasif" (`sf_inactive`) onay kutuları | İki bitlik enum maske 3; kalan bitler onay kutusu |
| Seviye & açıklama | `maximum_level@33` "Azami seviye" tam sayı; `description@38` "Açıklama" çok satırlı metin | Çeviri notu: metin alanları Çeviri Atölyesi'nde görünür |

```
+-- KAYIT ATOLYESI > BECERILER (42) -----------------------------------------------------+
| [Ara: ad/id] [Tumu|Yazilanlar] [+ Yeni] [Cogalt] [Toplu]                               |
+-----------------------+--------------------------------------------+---------------------+
| LISTE (42)            | skl_trade  "Trade"                         | BU BECERI           |
| > skl_trade           | skills.uw:5  override  [Kodu Ac] [Kaydet]  |  Yuva eslemesi:     |
|   Trade               | +-- KIMLIK -------------------------------+ |   42 parca sirasi   |
| o skl_leadership      | | id skl_trade (salt okur)                | |   atlas/kit         |
|   Leadership          | | Ad [Trade                             ] | |   sirasindan;       |
| ...                   | +-----------------------------------------+ |   esleme S08'de     |
|                       | +-- BAYRAKLAR & TABAN OZNITELIK ----------+ |   dogrulanmali      |
|                       | | Taban oznitelik (sf_base_att_):         | |   (dogrulanmadi)    |
|                       | |   (o)Guc  ( )Ceviklik  ( )Zeka ( )Karizma| |                     |
|                       | | [ ] Partiye etki eder (sf_effects_party)| | BIRLIK DAGILIMI     |
|                       | | [ ] Pasif (sf_inactive)                 | |  (dogrulaninca)     |
|                       | +-----------------------------------------+ |                     |
|                       | +-- SEVIYE & ACIKLAMA --------------------+ | KODDA GECENLER (7)  |
|                       | | Azami seviye [ 10 ]                     | |  features/a.uw:30   |
|                       | | Aciklama [ .............................. ]| |  ...              |
|                       | +-----------------------------------------+ |                     |
+-----------------------+--------------------------------------------+---------------------+
```

**Uyarılar:** `maximum_level` 0 ise bilgi; `name`/`description` boşsa bilgi. **S08 kabulü:** tüm alanlar; taban öznitelik enum'u + iki bayrak; yuva eşlemesi ancak doğrulanınca.

#### 6.1.7 Sahne Nesneleri — `scene_props` (`spr_`; `scene_props.toml:5-40`)

**Morgh karşılığı:** Morgh'ta ayrı Sahne Nesnesi editörü **doğrulanamadı** (`birlik_esya.md:15,91`); şema 5 alan: `id@10`, `scene_prop_flags@18`, `mesh_name@24`, `physics_object_name@31`, `triggers@36`.

**Orta form:**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik | `id` | |
| Tür & bayraklar | `scene_prop_flags@18` (`flags:sokf_`; `enums`: maske `sokf_type_mask`, önek `sokf_type_`): **Tür** seçici (`sokf_type_*`: container, ai_limiter, barrier, … — `scene_props.toml:14-20` kit yorumundan) + tek bit bayraklar (`sokf_add_fire` … `sokf_static_movement`, `header_scene_props.py:16-31` atfıyla `scene_props.toml:14-20`) onay kutuları | Düşük bayt tür değeri; diğer bitler bayrak |
| Görünüm & fizik | `mesh_name@24` (`asset_kind=mesh`) mesh seçici + "3B Önizle"; `physics_object_name@31` metin | Mesh seçici `parse_brf_summary`; dosyada yoksa "BRF'de bulunamadı" uyarısı |
| Tetikler | `triggers@36` (`raw`): gelişmiş mono metin + `[Kodu Ac]` | Kayıt katmanı doğrulaması zorunlu |

```
+-- KAYIT ATOLYESI > SAHNE NESNELERI (240) ------+----------------------------------------+
| [Ara: ad/id] [Tumu|Yazilanlar] [+ Yeni] ...   | spr_tavern_table  (mesh: ...)          |
| > spr_tavern_table                             | [Kodu Ac] [Kaydet (n)]                 |
| o spr_archery_target                           | +-- KIMLIK --------------------------+ |
| ...                                            | | id spr_tavern_table (salt okur)     | |
|                                                | +-------------------------------------+ |
|                                                | +-- TUR & BAYRAKLAR -----------------+ |
|                                                | | Tur (sokf_type_): [sokf_type_... v] | |
|                                                | | [ ] add_fire [ ] static_movement ...| |
|                                                | +-------------------------------------+ |
|                                                | +-- GORUNUM & FIZIK -----------------+ |
|                                                | | Mesh [table_a01          ] [3B]     | |
|                                                | | Fizik [table_a01_physics          ] | |
|                                                | +-------------------------------------+ |
|                                                | +-- TETIKLER (ham) ------------------+ |
|                                                | | (bos)                         [Kodu Ac]|
|                                                | +-------------------------------------+ |
+------------------------------------------------+----------------------------------------+
| Sag ray: ONIZLEME (3B mesh) | SAHNELERDE KULLANIM: semada tipli ters ref yok; .sco ikili|
| yerlesimi bu atolye cozmez (genel_yapi.md:71,148; S18/S19) -> [Harita & Sahne'de Ac]     |
| KODDA GECENLER (n)                                                                      |
+------------------------------------------------------------------------------------------+
```

**Uyarılar:** mesh BRF'de yok; `triggers` kayıt katmanınca reddedilirse hata. **S08 kabulü:** tüm alanlar; tür enum'u + bayraklar; mesh seçici + 3B; Harita & Sahne köprüsü.

#### 6.1.8 Görevler — `quests` (`qst_`; `quests.toml:4-28`)

**Morgh karşılığı:** Morgh'ta ayrı Görev editörü **doğrulanamadı** (`birlik_esya.md:15,91`); şema 4 alan: `id@9`, `quest_name@14`, `quest_flags@19`, `description@25`.

**Orta form:**

| Grup | Alanlar → denetim | Kural / not |
|---|---|---|
| Kimlik | `id`, `quest_name@14` "Görünen ad" | |
| Bayraklar | `quest_flags@19` (`flags:qf_`, `default=0`): `qf_*` onay kutuları (adlar kitteki `qf_` sabitlerinden; S08'de kitte doğrulanır) | Bilinmeyen bit kalırsa "ham değer" notu |
| Açıklama | `description@25` çok satırlı metin | Çeviri Atölyesi bağlantısı |

```
+-- KAYIT ATOLYESI > GOREVLER (38) --------------+----------------------------------------+
| [Ara: ad/id] [Tumu|Yazilanlar] [+ Yeni] ...   | qst_bandit_raid  "Bandit Raid"         |
| > qst_bandit_raid                              | quests.uw:31  new like qst_troublesome_..|
| o qst_escort_village                          | [Kodu Ac] [Kaydet (n)]                 |
| ...                                            | +-- KIMLIK --------------------------+ |
|                                                | | id qst_bandit_raid                  | |
|                                                | | Gorunen ad [Bandit Raid             ]| |
|                                                | +-------------------------------------+ |
|                                                | +-- BAYRAKLAR (qf_*) ----------------+ |
|                                                | | [ ] qf_...  [ ] qf_...  [ ] ...     | |
|                                                | +-------------------------------------+ |
|                                                | +-- ACIKLAMA ------------------------+ |
|                                                | | [Bandits have been raiding ...      ]| |
|                                                | +-------------------------------------+ |
+------------------------------------------------+----------------------------------------+
| Sag ray: KODDA GECEN YERLER (metin aramasi: quest.<id>; tipli ters ref yok)            |
|          [Hikaye Atolyesi'nde Ac]   Not: Morgh'ta ayri Gorev editoru dogrulanamadi       |
+------------------------------------------------------------------------------------------+
```

**Uyarılar:** kırık referans yok (tipli ref yok); kodda hiç geçmeyen yeni görev için "bu görevi başlatan kod yok — Hikâye Atölyesi'nden bağla" bilgi notu. **S08 kabulü:** tüm alanlar; `quest_flags` onay kutuları; `Hikâye Atölyesi'nde Aç` köprüsü.

---

### 6.2 Diğer 19 tablo (`27 Tablo (ham)` sekmesi; her biri kendi tipli ve gruplu formuyla)

Aşağıdaki 19 tablo da §6 ortak iskeletini kullanır: sol filtreli liste, orta gruplu form, sağ ilişkiler + varsa önizleme. `27 Tablo (ham)` sekmesindeki tablo seçici 27'sini de listeler; özel sekmesi olan 8 tabloya tıklanınca ilgili sekmeye geçilir (tek kayıt, tek form, iki kopya yok).

#### 6.2.1 Sahneler — `scenes` (`scn_`; `scenes.toml:5-73`, 11 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@10`; `scene_flags@17` (`flags:sf_`, `default=0`; kit yorumu: `sf_indoors`, `sf_force_skybox`, `sf_generate`, `sf_randomize`, `sf_auto_entry_points`, `sf_no_horses`, `sf_muddy_water` — `scenes.toml:14-17`) onay kutuları. *Arazi* — `mesh_name@23` (`asset mesh`) mesh seçici + 3B; `body_name@30` metin; `terrain_code@51` metin; `min_position@36` / `max_position@41` (`tuple:number_milli,number_milli`) X/Y ondalık; `water_level@46` ondalık (milli); `field_11@71` "Dış arazi (isteğe bağlı)" metin (kit adı yok, `scenes.toml:68-71`). *Geçişler & sandık birlikleri* — `passages@56` (`list:text`) ve `chest_troops@62` (`list:text`) satır listeleri (metin; tipli ref değil).
- **Sağ ray:** tipli ters ref yok; `passages`/`chest_troops` metin listesi; `.sco` ikili yerleşimi bu atölye çözmez (`genel_yapi.md:71,148`) → `[Harita & Sahne'de Aç]`; kodda geçenler.

```
+-- LISTE: scn_* --------+-- FORM: Sahne -----------------------+-- ILISKILER: scn_* ------+
| [ara] > scn_town_1     | id scn_town_1 (salt okur)             | Ters ref: yok (semada)  |
| o scn_town_2           | [x] indoors [ ] force_skybox ...      | [Harita & Sahne'de Ac]  |
| ...                    | Mesh [scn_town_1_mesh v] [3B]         | Kosullar: passages /    |
|                        | Govde [scn_town_1_body  ]             |  chest_troops metin     |
|                        | Terrain [town_1_terrain ]             | Kodda gecen (n)         |
|                        | Min X[0.000] Y[0.000] Max X[..] Y[..] |                         |
|                        | Su seviyesi [0.000]  Dis arazi [ ]    |                         |
|                        | Gecisler [+ Satir]  Sandik birlikleri |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.2 Harita İkonları — `map_icons` (`icon_`; `map_icons.toml:5-57`, 8 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@10`; `map_icon_flags@15` (`flags:mcn_`) onay kutuları. *Görünüm* — `mesh_name@21` (`asset mesh`) mesh seçici + 3B; `scale@28` ondalık (milli); `sound@33` (`ref:sounds`) ses seçici (hedef yoksa uyarı). *Kayma* — `offset_x@38`, `offset_y@44`, `offset_z@50` ondalık (milli, isteğe bağlı).
- **Sağ ray:** tipli ters ref yok (`map_icons.sound` giden ref); ses hedefi çözümü + dinlet; partilerin `party_flags.icon` alanı sayısaldır, bu tabloya tipli bağ **doğrulanamadı** → "kullanan partiler" gösterilmez; kodda geçenler; mesh önizleme.

```
+-- LISTE: icon_* -------+-- FORM: Harita Ikonu -----------------+-- ILISKILER: icon_* -----+
| [ara] > icon_player    | id icon_player (salt okur)            | Ters ref: yok           |
| o icon_lord_swadia     | Bayraklar (mcn_*): [ ] ... [ ] ...    | Ses (giden ref):        |
| ...                    | Mesh [icon_player_mesh v] [3B]        |  snd_ui_click [OK] ->   |
|                        | Olcek [ 1.000]                        | Kullanan partiler:      |
|                        | Ses [snd_ui_click      v]             |  party_flags.icon sayi; |
|                        | Kayma X[0.000] Y[0.000] Z[0.000]      |  esleme dogrulanmadi    |
|                        |                                       | Kodda gecen (n)         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.3 Mesh'ler — `meshes` (`mesh_`; `meshes.toml:5-71`, 12 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@10`; `mesh_flags@16` (`flags:render_order_plus_1`) onay kutuları + ham sayı. *Kaynak* — `resource_name@22` (`asset mesh`) metin + dosya/BRF'de bulundu mu + `[3B Önizle]` + `[Varlık Atölyesi'nde Aç]`. *Dönüşüm* — `translation_x@29 / y@34 / z@39`, `rotation_x@44 / y@49 / z@54`, `scale_x@59 / y@64 / z@69` ondalık (milli): üç sütun (Konum, Dönüş, Ölçek) X/Y/Z.
- **Sağ ray:** `presentations.background_mesh` tipli ters ref listesi; `asset_kind=mesh` alanları (`items.meshes`, `skins.*`, `menus.mesh_name`, `scenes.mesh_name`, `scene_props.mesh_name`, `map_icons.mesh_name`, `particle_systems.mesh_name`, `skins.hair_meshes` vb.) metin adı taşır — tipli değil, not olarak yazılır; `[Varlık Atölyesi'nde Aç]`; 3B önizleme.

```
+-- LISTE: mesh_* -------+-- FORM: Mesh -------------------------+-- ILISKILER: mesh_* -----+
| [ara] > mesh_table_a01 | id mesh_table_a01 (salt okur)         | Ters ref (tipli):       |
| o mesh_sword_01        | Bayraklar: [ ] ... [ ] ...  ham[0]    |  prsnt_game_start       |
| ...                    | Kaynak [table_a01                ]    |  background_mesh [OK]   |
|                        | [3B Onizle] [Varlik'ta Ac]            | Asset metin alanlari:   |
|                        | Konum  X[0.000] Y[0.000] Z[0.000]     |  items.meshes (tipli    |
|                        | Donus  X[0.000] Y[0.000] Z[0.000]     |  degil - metin adi)     |
|                        | Olcek  X[1.000] Y[1.000] Z[1.000]     | Kodda gecen (n)         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.4 Animasyonlar — `animations` (`anim_`, `list=true`; `animations.toml:6-45`, 4 alan / 2 parça)

- **Orta form:** *Kimlik* — `id@12`. *Bayraklar & uzunluk* — `animation_flags@17` `bits`: `flags@0/24` (`flags:acf_` 24 bit onay kutuları) + `animation_length@24/8` "Animasyon uzunluğu (0–255)" tam sayı; `animation_master_flags@36` (`flags:amf_`, `default=0`) onay kutuları. *Diziler* — `animation_sequences@43` (`raw`) "Gelişmiş (ham metin)" + `[Kodu Ac]`.
- **Sağ ray:** tipli ters ref yok; kodda geçenler; animasyon oynatma/önizleme yok (Varlık Atölyesi S26 işi; `UW_GOREV_BANKASI.md:215-217`).

```
+-- LISTE: anim_* -------+-- FORM: Animasyon --------------------+-- ILISKILER: anim_* -----+
| [ara] > anim_stand     | id anim_stand (salt okur)             | Ters ref: yok           |
| o anim_walk            | Bayraklar (acf_, 24 bit): [ ] ...     | Animasyon oynatma:      |
| ...                    | Uzunluk [ 0 ] (0-255)                 |  Varlik Atolyesi (S26)  |
|                        | Master bayraklar (amf_): [ ] ...      | Kodda gecen (n)         |
|                        | Diziler (animation_sequences, ham)    |                         |
|                        | [ ................................ ]  |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.5 Görünümler — `skins` (`""`; `skins.toml:5-126`, 18 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@11`; `skin_flags@16` (`flags:skf_`, `default=0`) onay kutuları. *Vücut parçaları* — `body_mesh@22`, `calf_mesh@29`, `hand_mesh@36`, `head_mesh@43` (`asset mesh`) mesh seçici + 3B. *Saç & sakal* — `hair_meshes@56`, `beard_meshes@64` (`list:text`, `asset mesh`) mesh adları listesi; `hair_textures@72`, `beard_textures@80` (`list:text`, `asset texture`) doku listesi. *Yüz verileri* — `face_keys@50` (`list:tuple:number_raw,number_raw,number_milli,number_milli,text`) 5 sütunlu satır tablosu; `face_textures@88` (`list:tuple:text,number_raw,list:text,list:number_raw`) açılır satır (doku + sayı + metin listesi + sayı listesi); `voices@96` (`list:tuple:number_raw,text`) satır tablosu; `face_key_constraints@124` (`raw`, isteğe bağlı) ham. *İskelet & ölçek* — `skeleton_name@102` metin; `scale@107` ondalık (milli). *Kan parçacıkları* — `blood_particles_1@113`, `blood_particles_2@118` (`ref:particle_systems`) seçiciler.
- **Sağ ray:** `blood_particles_1/2` hedef çözümü; tipli ters ref yok (görünüm seçimi kodda); mesh/doku varlık var-yok denetimi + Varlık Atölyesi bağlantısı; kodda geçenler.

```
+-- LISTE: skins -------+-- FORM: Gorunum (skin) ----------------+-- ILISKILER: skins ------+
| [ara] > human_body     | id human_body   Bayraklar (skf_): ...  | Kan parcaciklari:       |
| o horse_body           | Govde [body_m v] Baldir[Calf v] ...    |  blood_particles_1 ->   |
| ...                    | [3B Onizle]                            |  psys_blood [OK] / [!]  |
|                        | Sac mesh listesi [+ Ekle]              | Ters ref: yok           |
|                        | Sakal mesh/doku listeleri              | Varlik denetimi: 2 eksik|
|                        | Face keys (5 sutun) / Face textures /  | [Varlik'ta Ac]          |
|                        |  Voices tablolari                      | Kodda gecen (n)         |
|                        | Iskelet [skeleton_human] Olcek [1.000] |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.6 Sesler — `sounds` (`snd_`; `sounds.toml:6-38`, 3 alan)

- **Orta form:** kit bu tabloya alan adı vermiyor, alanlar `field_1/2/3` kalır (`sounds.toml:1-9`). *Alan 1* — `field_1@11` metin ("Alan 1 (ad/anahtar)"). *Bayraklar* — `field_2@16` (`flags:sf_2d,sf_looping,sf_start_at_random_pos,sf_stream_from_hd,sf_always_send_via_network`, `sounds.toml:16-31`): 5 onay kutusu + `enums`: öncelik (`sf_priority_15` / `sf_priority_`) ve ses düzeyi (`sf_vol_15` / `sf_vol_`) seçicileri. *Örnek dosyalar* — `field_3@33` (`list:text`, `asset audio`, `default=[]`) satır listesi: dosya yolu + var/yok + dinlet.
- **Sağ ray:** `map_icons.sound` tipli ters ref listesi ("bu sesi kullanan ikonlar"); örnek dosyaların varlık denetimi; kodda geçenler.

```
+-- LISTE: snd_* --------+-- FORM: Ses --------------------------+-- ILISKILER: snd_* ------+
| [ara] > snd_ui_click   | id snd_ui_click (salt okur)           | Bu sesi kullananlar:    |
| o snd_sword_hit        | Alan 1 (ad/anahtar) [ui_click      ]  |  map_icons (2):         |
| ...                    | Bayraklar: [x] 2d [ ] looping ...     |   icon_player [OK]      |
|                        | Oncelik [sf_priority_... v]           |   icon_lord [OK]        |
|                        | Ses duzeyi [sf_vol_... v]             | Ornek dosyalar: 2/2 var |
|                        | Ornekler: 1 [ui_click.wav] [OK] [>]  | Kodda gecen (n)         |
|                        |           [+ Dosya Ekle]              |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.7 Müzik — `music` (`track_`; `music.toml:5-34`, 4 alan)

- **Orta form:** *Kimlik* — `id@10`. *Dosya* — `track_file@15` (`asset audio`) metin + ses dosyası seçici + dinlet. *Bayraklar* — `track_flags@22` (`flags:mtf_`, `enums`: `mtf_culture_all` / `mtf_culture_` → kültür seçici) ve `continue_track_flags@31` (aynı yapı) için kültür seçici + kalan `mtf_` onay kutuları.
- **Sağ ray:** tipli ters ref yok; ses dosyası var mı; kodda geçenler; kültür seçicisinin kit adları kitte doğrulanır.

```
+-- LISTE: track_* ------+-- FORM: Muzik ------------------------+-- ILISKILER: track_* ----+
| [ara] > track_town_1   | id track_town_1 (salt okur)           | Ters ref: yok           |
| o track_battle_1       | Dosya [town_1.mp3             ] [>]   | Dosya denetimi:         |
| ...                    | Kutuphane: [ ] var [x] yok            |  battle_1.mp3 [OK]      |
|                        | Kulturel bayraklar: kult[.. v] + [ ]  | Kodda gecen (n)         |
|                        | Devam bayraklari:  kult[.. v] + [ ]  |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.8 Parçacık Sistemleri — `particle_systems` (`psys_`; `particle_systems.toml:5-134`, 24 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@10`; `particle_system_flags@15` (`flags:psf_`) onay kutuları. *Mesh* — `mesh_name@21` (`asset mesh`) mesh seçici + 3B. *Emisyon & hareket* — `number_particles_per_second@29` sayı; `particle_life@34`, `damping@39`, `gravity_strength@44`, `turbulance_size@49`, `turbulance_strength@54` ondalık (milli). *Renk/alfa/ölçek anahtarları* — `alpha_key_1@59` / `alpha_key_2@64`, `red_key_1@69` / `red_key_2@74`, `green_key_1@79` / `green_key_2@84`, `blue_key_1@89` / `blue_key_2@94`, `scale_key_1@99` / `scale_key_2@104` (`tuple:number_milli,number_milli`): her kanal iki nokta (ondalık çift) + mini gradyan çubuğu. *Kutu & hız* — `emit_box_size@109`, `emit_velocity@114` (`tuple:number_milli,number_milli,number_milli`) X/Y/Z ondalık; `emit_direction_randomness@120` ondalık. *Dönme* — `particle_rotation_speed@125`, `particle_rotation_damping@131` ondalık (isteğe bağlı).
- **Sağ ray:** `skins.blood_particles_1/2` tipli ters ref listesi; mesh hedefi; 3B/parçacık oynatma bu atölyede yok (not); kodda geçenler.

```
+-- LISTE: psys_* -------+-- FORM: Parcacik Sistemi --------------+-- ILISKILER: psys_* -----+
| [ara] > psys_blood     | id psys_blood   Bayraklar (psf_): ...  | Bu sistemi kullanan:    |
| o psys_smoke          | Mesh [psys_blood_mesh v] [3B]         |  skins (1): human_body  |
| ...                    | Saniyede [100] Yasam [2.500]          |  blood_particles_1 [OK] |
|                        | Sonumleme[..] Yercekimi[..] Turbulans  | Mesh hedefi: [OK]       |
|                        | Alfa [..]-[..]  Kirmizi [..]-[..] ... | Kodda gecen (n)         |
|                        | Yesil/Mavi/Olcek anahtar ciftleri |                         |
|                        | Kutu X[..]Y[..]Z[..]  Hiz X[..]Y[..]Z |                         |
|                        | Yon rastgeleligi[..] Donme hizi/sonum  |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.9 PostFX Parametreleri — `postfx_params` (`pfx_`; `postfx_params.toml:5-43`, 6 alan)

- **Orta form:** *Kimlik* — `id@10`. *Bayraklar* — `flags@15` (`flags:fxf_`) onay kutuları. *Ton eşleme* — `tonemap_operator_type@22` tam sayı. *Gölgelendirici parametreleri* — `shader_parameters1@27`, `shader_parameters2@33`, `shader_parameters3@39` (`list:number_milli`) üç ayrı ondalık (milli) satır listesi (ekle/sil/sırala).
- **Sağ ray:** tipli ters ref yok; kodda geçenler; görsel PostFX önizlemesi yok (not).

```
+-- LISTE: pfx_* --------+-- FORM: PostFX Parametresi ------------+-- ILISKILER: pfx_* ------+
| [ara] > pfx_film       | id pfx_film (salt okur)               | Ters ref: yok           |
| o pfx_night            | Bayraklar (fxf_): [ ] ... [ ] ...     | Kodda gecen (n)         |
| ...                    | Ton esleme operatoru [ 0 ]            | Gorsel onizleme: yok    |
|                        | Parametre 1: [0.000] [0.000] [+ Satir]|                         |
|                        | Parametre 2: ...                      |                         |
|                        | Parametre 3: ...                      |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.10 Tablo Materyalleri — `tableau_materials` (`tableau_`; `tableau_materials.toml:4-58`, 10 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@9`; `tableau_flags@14` tam sayı. *Malzeme & boyut* — `sample_material_name@19` (`asset material`) metin + varlık denetimi; `width@26`, `height@31` tam sayı. *Mesh sınırları* — `mesh_min_x@36`, `mesh_min_y@41`, `mesh_max_x@46`, `mesh_max_y@51` tam sayı. *İşlemler* — `operations@56` (`raw`) gelişmiş ham + `[Kodu Ac]`.
- **Sağ ray:** tipli ters ref yok; malzeme varlık denetimi; kodda geçenler.

```
+-- LISTE: tableau_* ----+-- FORM: Tablo Materyali --------------+-- ILISKILER: tableau_* --+
| [ara] > tableau_game_..| id tableau_game_party (salt okur)     | Ters ref: yok           |
| o tableau_kingdom      | Bayraklar [ 0 ]                       | Kodda gecen (n)         |
| ...                    | Malzeme [tableau_game] [OK]           | Varlik: malzeme var     |
|                        | Genislik [ 0 ]  Yukseklik [ 0 ]       |                         |
|                        | Mesh sinir: min X[..] Y[..] max X[..] |                         |
|                        | Islemler (ham): [ .................. ]|                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.11 Sunumlar — `presentations` (`prsnt_`; `presentations.toml:5-31`, 4 alan)

- **Orta form:** *Kimlik & bayraklar* — `id@10`; `presentation_flags@16` (`flags:prsntf_`, `default=0`: `prsntf_read_only`, `prsntf_manual_end_only` onay kutuları). *Arka plan* — `background_mesh@24` (`ref:meshes`) mesh seçici + 3B. *Tetikler* — `triggers@29` (`raw`) ham + `[Kodu Aç]`.
- **Sağ ray:** tipli ters ref yok (bu kayıt `meshes`'e giden ref taşır); mesh hedefi çözümü; HUD/sunum görsel tasarımı bu atölyede yok (not; WPS ölçüsü `genel_yapi.md:107`); kodda geçenler.

```
+-- LISTE: prsnt_* -----+-- FORM: Sunum -------------------------+-- ILISKILER: prsnt_* ----+
| [ara] > prsnt_game_...| id prsnt_game_start (salt okur)       | Ters ref: yok           |
| o prsnt_battle        | Bayraklar: [ ] read_only [ ] manual.. | Arka plan mesh hedefi:  |
| ...                   | Arka plan [mesh_load_window v] [3B]   |  mesh_load_window [OK]  |
|                       | Tetikler (ham): on load/run/...       | Gorsel tasarim: yok     |
|                       | [ .................................. ]| Kodda gecen (n)         |
+-----------------------+---------------------------------------+-------------------------+
```

#### 6.2.12 Sefer Şablonları — `mission_templates` (`mst_`; `mission_templates.toml:5-47`, 6 alan)

- **Orta form:** *Kimlik, bayraklar & tür* — `id@10`; `mission_template_flags@20` (`flags:mtf_arena_fight,mtf_team_fight,mtf_battle_mode,mtf_commit_casualties,mtf_no_blood,mtf_synch_inventory`, `default=0`) 6 onay kutusu; `mission_type@26` tam sayı; `description@31` metin. *Doğuş kayıtları (`spawn_records`)* — `spawn_records@36` (`list:tuple:number_raw,number_raw,number_raw,number_raw,number_raw,list:ref:items`, `default=[]`): satır tablosu; her satır 5 tam sayı + iç eşya listesi (çiplerle ekle/çıkar); satır ekle/sil/sırala; genişletilebilir satır kartı. *Tetikler* — `triggers@42` (`raw`) ham + `[Kodu Aç]`.
- **Sağ ray:** bu şablonun kullandığı eşyalar (`spawn_records` içi `ref:items`, "birleşik eşya listesi"); `troops`'a ters ref yok (`spawn_records` tür taşımaz — şemada birlik ref'i yok); kodda geçenler.

```
+-- LISTE: mst_* --------+-- FORM: Sefer Sablonu ----------------+-- ILISKILER: mst_* ------+
| [ara] > mst_bandit_... | id mst_bandit_lair (salt okur)        | Ters ref: yok           |
| o mst_arena            | Bayraklar: [ ] arena_fight [ ] ...    | Kullandigi esyalar:     |
| ...                    | Tur [ 2 ]  Aciklama [Bandit Lair     ]|  itm_iron_sword (satir 1)|
|                        | +-- Dogus kayitlari (spawn_records) -+|  itm_bolts ...          |
|                        | | #1 [0][0][0][0][0] [itm_x x] ^vx | || Kodda gecen (n)         |
|                        | | #2 ...                            | ||                         |
|                        | | [+ Satir Ekle]                    | ||                         |
|                        | Tetikler (ham): [ ................ ]  |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.13 Menüler — `menus` (`menu_`; `menus.toml:5-57`, 6 alan / 2 parça)

- **Orta form:** *Kimlik* — `id@10`. *Bayraklar & metin rengi* — `flags@18` `bits`: `menu_flags@0/32` (`flags:mnf_` onay kutuları) + `text_color@32/32` tam sayı (renk kodlaması **doğrulanamadı**; S08'de doğrulanana dek renk seçici kapalı, sayı + not). *Metin & arka plan* — `text@36` metin; `mesh_name@41` (`asset mesh`) mesh seçici + 3B. *İşlemler & seçenekler* — `operations@48`, `options@53` (`raw`) gelişmiş ham + `[Kodu Ac]`; "Seçenek/koşul/sonuç düğümlerini düzenlemek için `[Hikâye Atölyesi'nde Aç]`" (`genel_yapi.md:144`).
- **Sağ ray:** `parties.menu` ve `party_templates.menu` tipli ters ref listesi; mesh hedefi; Hikâye Atölyesi bağlantısı; kodda geçenler.

```
+-- LISTE: menu_* -------+-- FORM: Menu --------------------------+-- ILISKILER: menu_* -----+
| [ara] > menu_town      | id menu_town (salt okur)               | Bu menuyu kullananlar:  |
| o menu_start           | Bayraklar (mnf_*): [ ] ... [ ] ...     |  partiler (3): p_town_1 |
| ...                    | Metin rengi [ 0 ] (kodlama dogrulanmadi)|  sablonlar (1): pt_town |
|                        | Metin [You enter the town...       ]   | Arka plan mesh: [OK]    |
|                        | Arka plan [mesh_load_window v] [3B]    | [Hikaye Atolyesi'nde Ac]|
|                        | Islemler (ham): [ ................. ]  | Kodda gecen (n)         |
|                        | Secenekler (ham): [ ............... ]  |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.14 Diyaloglar — `dialogs` (`""`, `list=true`; `dialogs.toml:5-56`, 7 alan)

- **Orta form:** *Kayıt başlığı* — bu tabloda `id` alanı yoktur; satır "Diyalog #n · başlangıç: `<starting_dialog_state>`" ile etiketlenir; dildeki satır kimliği `dialog.<durum>[n]` kuralına dayanır (`DIL_V1.md:392-394`). *Konuşan & bayraklar* — `dialogue_partner@16` (`flags:plyr,party_tpl,auto_proceed,multi_line` + enum `anyone`; enum adı kitte doğrulanır) onay kutuları + seçici. *Durumlar & metin* — `starting_dialog_state@25` metin; `ending_dialog_state@40` metin; `dialog_text@35` çok satırlı metin. *Koşullar & sonuçlar* — `conditions_block@30`, `consequences_block@45` (`raw`) ham + `[Kodu Aç]`. *Ses* — `voice_over@51` (`raw`, isteğe bağlı; `asset_kind=audio`, `dialogs.toml:51-54`) dosya seçici + dinlet.
- **Sağ ray:** `ending_dialog_state` ↔ `starting_dialog_state` metin bağlantıları (durum adına göre ters/ileri liste — metin araması, tipli değil); `[Hikâye Atölyesi'nde Aç]` (diyalog grafiği/değiştirme orada, `genel_yapi.md:144`); kodda geçenler.

```
+-- LISTE: dialogs ------+-- FORM: Diyalog #412 ----------------+-- ILISKILER: dialog #412 -+
| [ara: durum/metin]     | Konusan: [x] plyr [ ] party_tpl ...   | Bu duruma giren/biten:  |
| > #412 start: town_1   | Baslangic durumu [town_1            ] |  start -> town_1 (3)    |
| o #413 close_window    | Kosullar (ham): [ .................. ]|  town_1 -> close (12)   |
| ...                    | Metin [Welcome, traveler.           ] | [Hikaye Atolyesi'nde Ac]|
|                        | Bitis durumu [close_window          ] | Ses: town_greet.mp3 [OK]|
|                        | Sonuclar (ham): [ .................. ]| Kodda gecen (n)         |
|                        | Ses [town_greet.mp3 v] [>]            |                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.15 Tetikler — `triggers` (`""`; `triggers.toml:4-31`, 5 alan)

- **Orta form:** *Kayıt başlığı* — `id` alanı yok; "Tetik #n" (adsız tablo, kimlik sıradır; `DIL_V1.md:393`). *Zamanlamalar* — `check_interval@9`, `delay_interval@14`, `rearm_interval@19` ondalık (milli). *Koşullar & sonuçlar* — `conditions_block@24`, `consequences_block@29` (`raw`) ham + `[Kodu Aç]`.
- **Sağ ray:** tipli ters ref yok; kodda geçenler; `triggers.lock` şartnamede `[DENEY 8]` sonucuna bağlı anılıyor (`DIL_V1.md:428-429`) — bu atölye tetik sayısını değiştirmez/silmez (yalnız alan düzenler); yeni tetik oluşturma bu tasarımda yoktur (not).

```
+-- LISTE: triggers -----+-- FORM: Tetik #7 ---------------------+-- ILISKILER: trigger #7 -+
| [ara] > #7             | Kontrol araligi [1.000] (milli)       | Ters ref: yok           |
| o #8                   | Gecikme [0.000]  Yeniden kurma[0.000] | Kodda gecen (n)         |
| ...                    | Kosullar (ham): [ .................. ]|                         |
|                        | Sonuclar (ham): [ .................. ]|                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.16 Basit Tetikler — `simple_triggers` (`""`; `simple_triggers.toml:4-16`, 2 alan)

- **Orta form:** *Kayıt başlığı* — "Basit tetik #n" (`id` yok). *Kontrol aralığı* — `check_interval@9` ondalık (milli). *İşlem bloğu* — `operation_block@14` (`raw`) ham + `[Kodu Aç]`.
- **Sağ ray:** tipli ters ref yok; kodda geçenler; adsız tablo.

```
+-- LISTE: simple_triggers +-- FORM: Basit tetik #12 ------------+-- ILISKILER: #12 --------+
| [ara] > #12            | Kontrol araligi [1.000] (milli)       | Ters ref: yok           |
| o #13                  | Islem blogu (ham):                    | Kodda gecen (n)         |
| ...                    | [ .................................. ]|                         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.17 Betikler — `scripts` (`script_`; `scripts.toml:4-16`, 2 alan)

- **Orta form:** *Kimlik* — `id@9` salt okur. *İşlem bloğu* — `operation_block@14` (`raw`) mono kod alanı + `[Kodu Aç]`; yardım: "Düz `.uw` dosyasında `[Kodu Aç]` ile düzenle; burada alan olarak düzenlenir ve kayıt katmanından doğrulanır." (Bu tablo ham UW kodu taşıyabilir; form yalnız `raw` metni ve kayıt katmanı doğrulamasını gösterir.)
- **Sağ ray:** tipli ters ref yok; kodda geçenler (`script.<id>` çağrıları); `native()` sarma/override ve `native.lock` kapsamı kod düzenleyicisinin işidir (not).

```
+-- LISTE: script_* -----+-- FORM: Betik -------------------------+-- ILISKILER: script_* ---+
| [ara] > script_game_.. | id script_game_start (salt okur)      | Ters ref: yok           |
| o script_uw_...        | Islem blogu (ham):                    | Kodda gecen (n)         |
| ...                    | [ .................................. ]| [Kodu Ac]               |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.18 Metinler — `strings` (`str_`; `strings.toml:4-16`, 2 alan)

- **Orta form:** `id` alanı yoktur; kayıt "Metin #n" başlığıyla açılır. *Alan 1* — `field_1@9` metin (kitte adı yok). *Alan 2* — `field_2@14` çok satırlı metin; `[Çeviri Atölyesi'nde Aç]`.
- **Sağ ray:** tipli ters ref yok; kodda geçenler (metin araması); Çeviri Atölyesi bağlantısı.

```
+-- LISTE: strings ------+-- FORM: Metin #31 --------------------+-- ILISKILER: string #31 -+
| [ara] > #31            | Alan 1 [ui_click                  ]   | Ters ref: yok           |
| o #32                  | Alan 2 [Click to continue...       ]  | [Ceviri Atolyesi'nde Ac]|
| ...                    |                                       | Kodda gecen (n)         |
+------------------------+---------------------------------------+-------------------------+
```

#### 6.2.19 Bilgi Sayfaları — `info_pages` (`ip_`; `info_pages.toml:4-22`, 3 alan)

- **Orta form:** *Kimlik* — `id@9` salt okur; `name@14` "Ad". *Metin* — `field_3@20` (`text`) "Metin (alan 3)" çok satırlı (kit bu alana ad vermiyor; anlamı kitte doğrulanır, uydurulmaz).
- **Sağ ray:** tipli ters ref yok; kodda geçenler; Çeviri bağlantısı.

```
+-- LISTE: ip_* ---------+-- FORM: Bilgi Sayfasi -----------------+-- ILISKILER: ip_* -------+
| [ara] > ip_credits     | id ip_credits (salt okur)             | Ters ref: yok           |
| o ip_about             | Ad [Credits                         ]  | Kodda gecen (n)         |
| ...                    | Metin (alan 3) [ .................. ] | [Ceviri Atolyesi'nde Ac]|
+------------------------+---------------------------------------+-------------------------+
```

---

## 7. Geçiş planı

### 7.1 Aşamalar ve görev eşlemesi

| Aşama / görev | Kapsam | Kullanıcı ne görür | Bitti sayılma ölçütü (test) |
|---|---|---|---|
| **S05 (bu belge)** | Tasarım; ONAY | Kod yok | Bu belge + `cargo test --test docs_map -p uw_cli -q` yeşil |
| **S06 (P0) — temel + kabuk + Birlikler** | (a) Backend: DTO şema metadata genişletmesi (`id_prefix`, `default/zero/none`, `enums`, `asset_kind`, `list`); `table_create_record`; `table_save_records` (çok dosyalı işlem, geri alma yolu); çapraz dosya çift tanım denetimi. (b) Ön yüz: yeni **Kayıt Atölyesi** paneli (üst sekmeler, sol liste + arama/filtre + çoklu seçim, orta şema-güdümlü form, sağ ilişkiler + önizleme rayı, alt kaynak/kilit şeridi); şema→widget dönüştürücü; ters ref indeksi; taslak/kaydet/geri al-yinele çekirdeği; "27 Tablo (ham)" sekmesi (bugünkü ham erişim korunur). (c) **Birlikler** formunun tamamı (§6.1.1). (d) `character` panelinin emekliliği + eski çağrıların yönlendirilmesi | Tek "Kayıt Atölyesi" paneli; eski Karakter Stüdyosu yerine Birlikler sekmesi; Tablo Editörü yerine aynı panelin son sekmesi | Rust birim testleri: oluşturma (like / like none / override) ret ve başarı yolları; çift tanım; atlas yok; TOCTOU; çok dosyalı kaydetmede hata → geri alma; geri al/yinele dosya baytları; mevcut `table_records.rs` testleri yeşil; gerçek Tauri penceresinde elle duman (rapor). Ön yüz test altyapısı bugün yok (`genel_yapi.md:20,43`) → widget/diff/undo saf fonksiyonları ayrılıp test edilir; pencere denemesi raporda işaretlenir |
| **S07 (P0) — Eşyalar** | §6.1.2 tamamı: tür/bayrak/yetenek/modifier denetimleri; 15 istatistik parçası; mesh listesi + BRF mesh seçici + 3B önizleme; satıldığı fraksiyonlar; kullanan birlikler rayı | Eşyalar sekmesi Morgh Item Editor + UW artıları | Birim + pencere denemesi; `+ Yeni`/`Çoğalt`/kaydet; mesh ekle/sil; kırık ref ön-denetimi |
| **S08 (P1) — Parti Şablonları, Partiler, Fraksiyonlar, Beceriler, Sahne Nesneleri, Görevler + kalan 19 tablo** | §6.1.3–§6.1.8 ve §6.2.1–§6.2.19'un tipli formları; `party_templates.stacks` için şema/core tiplendirmesi ya da kitteki yapıya dayalı ayrılmış doğrulayıcı (ilk iş); `27 Tablo (ham)` içinde 19 tablonun gruplu formu | 8 özel sekme dolu; `27 Tablo (ham)` 27'sini de tipli formla açar | Her tablo için en az bir kayıt okuma + kaydetme + ret testi; `stacks` ham/tipli geçiş testi; pencere denemesi |
| **S09 (P1) — Toplu düzenleme + karşılaştırma** | §5.4 işlem matrisi (kopyala, ayarla, bayrak, liste, referans değiştir, sayısal); §5.5 A/B + tabanla karşılaştır + kopyalama; ikisinin geri al/kaydet tek adım testleri | Çoklu seçimle toplu işlem; A\|B karşılaştırma ekranı | 12 kayda kopyala → tek geri al → dosya eski hâl; çok dosyalı toplu kaydetmede hata → geri alma; farkı B'ye kopyala → taslak doğru; pencere denemesi |
| **S28 (P1)** | Ortak geri al komut yığını bu atölyenin yerel yığınini devralır (`UW_GOREV_BANKASI.md:222-224`) | Davranış aynı | S06-S09 geri al testleri ortak yığınla yeşil |
| **S27 / S23 / S25** | Sağ ray önizleme kartı: iskelet/animasyonla giydirme (S27); Varlık Atölyesi mesh seçici ortak bileşeni (S23/S25) | Önizleme zenginleşir | S27/S25 kendi kabul testleri |

**S06 kapsamına dair açık not (onay istenir):** Bankada S06 "Kayıt Atölyesi yapımı: birlik formu" diye dardır (`UW_GOREV_BANKASI.md:109-121`). Bu tasarım, kabuğun ve motor komutlarının da S06'da yapılmasını şart koşar; aksi hâlde S07-S09 aynı iskeleti ikinci kez kuramaz. S08 kapsamına da **Partiler** (§6.1.4 — Morgh'un Parties editörü) ve kalan 19 tablonun tipli formları eklenmelidir; bankada S08 yalnız "parti şablonu, fraksiyon, beceri, görev, sahne nesnesi" diye sayar (`UW_GOREV_BANKASI.md:124`).

### 7.2 Eski panel kullanıcısı ne görür (geçiş davranışı)

| Eski yol | Yeni davranış |
|---|---|
| Karakter Stüdyosu paneli (`character`) | Panel kaydından kalkar; menü/palet "Kayıt Atölyesi" açar. `character`'ın "Tabloda Düzenle" düğmesi (`character/index.tsx:493-500`) yerine Kayıt Atölyesi `{ table: "troops", id }` parametresiyle açılır (yeni panel `params` okur; bugün `tables` parametre okumaz, `birlik_esya.md:117`). Salt okunur ekipman listesi + statik 3B önizleme sağ rayda yaşar |
| Tablo Editörü paneli (`tables`) | Panel kaydı "Kayıt Atölyesi" olur; açılış son sekme `27 Tablo (ham)` ya da son kullanılan sekme. Bugünkü ham görünüm, `Tümü/Yazılanlar`, `Kaydet (n)`, taslak çıkış onayı (`tables/index.tsx:266-296,328-361,603-611,786-802`) korunur; ham adlar yerine gruplu Türkçe form gelir |
| Diğer panellerden `openPanel("tables", …)` / `openPanel("character", …)` çağrıları | Tek panele yönlendirilir (`Kayıt Atölyesi` + istenirse tablo/kayıt parametresi); `genel_yapi.md` Karar A'daki "başka panel açar" bağlantıları aynı kalır |
| Proje dosyaları (`.uw`) | **Biçim değişmez, geçiş yok.** `new`/`override` bildirimleri aynı sözdizimiyle okunur/yazılır; kilit dosyalarını atölye elle düzenlemez (derleyici yazar) |
| Kaydedilmemiş taslaklar | Eski panel taslakları yalnız bellekteydi (`tables/index.tsx:298-305`); sürüm değişiminde korunmaz. Entegratör CHANGELOG'a "kaydedilmemiş taslaklar yeni panelle taşınmaz" notu düşer |
| Forge / çeviri `saveRecordText` yolu | Bu atölyenin kapsamı değil; `genel_yapi.md:145` Karar C uyarınca `forge` emekliye ayrılırken ayrı yazma yolu kanonik motora bağlanır. Kayıt Atölyesi Forge'u şart koşmaz |

### 7.3 Sıra ve risk azaltma

1. Önce motor sözleşmesi (S06 backend komutları + testleri), sonra kabuk; komutlar yeşil olmadan ön yüz kaydetmeye açılmaz.
2. Her yazma işlemi veri kaybı yüzeyidir (AGENTS kural 1): oluşturma, toplu kaydetme, toplu işlem, kaydetmeyi geri alma, toplu işlem geri alma testleri yazılmadan ön yüzde açılmaz.
3. "27 Tablo (ham)" sekmesi bugünkü erişimin sigortasıdır: yeni özel form bir tabloda eksik kalsa bile kayıt erişimden düşmez (kabul edilebilir ürün değildir; eksik hata sayılır — KARARNAMELER "Maksimum kapsam").
4. Gerçek Tauri penceresinde her aşamada elle duman: seç → düzenle → kaydet → `Kodu Aç` satır doğru → `Yenile` → taslak korunumu → çıkış onayı → `Kaydet → Derle` → Oyna paneli.
5. Oyun içi kanıt: S06 sonrası sahibi bir birlik kaydını (ör. `new troop … like …`) düzenleyip derler ve oyunda görür; motor davranışı CHECKUP kuyruğuyla kanıtlanır (`AGENTS.md` "Her değişiklikten sonra"; `birlik_esya.md:214`).

---

## 8. Riskler, açık sorular ve onay istenen kararlar

### 8.1 Riskler ve önlemler

| # | Risk / açık konu | Etki | Önlem / karar |
|---|---|---|---|
| R1 | `party_templates.stacks` şemada `raw`; records core'da tuple eleman türü yok (`party_templates.toml:92-97`) | Morgh'un "üyeler + loot" düzenleyicisi S08'de ham metin olarak kalır | S08 ilk işi: şema/core tiplendirmesi (kit yorumundaki `(troop, min, max[, member flags])` yapısı ve loot'un yeri kitte doğrulanarak) ya da alan için ayrılmış doğrulayıcı; o güne dek ham + doğrulama; sahte tipli ilişki yok |
| R2 | Ön yüz test altyapısı yok (`genel_yapi.md:20,43`; `studio/package.json` betikleri) | Form mantığı/undo/diff regresyonları pencere denemesi olmadan kaçar | S06'da widget/diff/undo saf modüllere ayrılır + birim testleri (gerekirse test koşucusu eklenir); Rust komut testleri zorunlu; pencere denemesi raporda |
| R3 | Çok dosyalı kaydetmede "hepsi ya da hiçbiri" | Yarım yazım veri kaybı/karışıklık doğurur | Tüm adaylar önce doğrulanır; dosya başına atomik yazım; sonradan hata olursa önce yazılanlar orijinal içerikle atomik geri yazılır; test bu senaryoyu kapsar (S06/S09) |
| R4 | Kaydetmeyi geri alma dış değişikliği ezebilir | Kullanıcının ayrı editörde yaptığı değişiklik kaybolur | Geri alma da TOCTOU + doğrulama + atomik yoldan geçer; dosya diskte farklıysa geri alma reddedilir, `F5` istenir; `F5` kaydetme adımlarının geri alma metinlerini düşürür (§5.6) |
| R5 | Kayıt id'si yeniden adlandırma / `uw rename`'in kayıt kimliğini kapsaması belirsiz | Kullanıcı id'yi elle değiştirip kayıt uyumunu bozabilir | Atölye id'yi salt okur; `Çoğalt` önerir; `uw rename` kapsamı ayrı araştırma (bu belgede doğrulanamadı) |
| R6 | `upgrade_1/2` "yok" (`none`) yazımı; `like none` zorunlu alanları; override'da alan çıkarma | Kayıt katmanının reddettiği metin üretilebilir | S06'da kayıt katmanı sözleşmesiyle test edilir (`uw_record_patch`; `DIL_V1.md:401`); reddedilen biçim formda hata olarak görünür, dosyaya yazılmaz |
| R7 | Renk/ikon sayısal kodlamaları, `item_stats` tür eşlemesi, `troop_image` biçimi, bazı kit alan adları (`field_1/2/3`) doğrulanmadı | Yanlış görsel önizleme / yanlış etiket | Doğrulanana dek sayısal alan + "biçim doğrulanmadı" notu; uydurma ad yok; kitte doğrulama S07/S08 işi |
| R8 | Backend tarama sınırları (200 dosya / 8 MB / 4.000 kayıt) ve 4.000+ kayıtlı projeler | Büyük modlarda eksik liste | Sınırlar korunur, `truncated` uyarısı görünür; gerekirse S06'da performans ölçümüyle artırılır (bu tasarım değiştirmez) |
| R9 | Gerçek Tauri penceresi ve oyun davranışı kanıtlanmadı | Tasarım kâğıt üstünde doğru, üründe sürtünme | S06-S09'da pencere duman testi; oyun içi CHECKUP; atölye "kayıt güvenli" deme yetkisini derleme raporuna bırakır |
| R10 | Sağ ray'ın kabuktaki ikincil inspector ile ilişkisi | İki sağ bölge karışıklığı | Kayıt Atölyesi açıkken ilişkiler rayı kabuğun ikincil sağ inspector'ının içeriğidir; başka panel öne gelince o panelin içeriği gösterilir (ortak bileşen; `genel_yapi.md:186`) |
| R11 | Morgh/Butter ekran ve davranışlarının bir kısmı doğrulanamadı | "Parite" iddiası şişebilir | §1.3 tablosu ve §3.3 "alınmayanlar" listesi açıkça durur; doğrulanmamış Morgh özelliği (ör. silme, ayrı Beceri editörü) varmış gibi yazılmaz |

### 8.2 Onay istenen kararlar

1. **Yerleşim:** 8 özel sekme + `27 Tablo (ham)`; solda filtreli/çoklu seçimli liste, ortada şema-güdümlü gruplu form, sağda ilişkiler + önizleme rayı (envanter düzenleyicisi birlikte sağ rayda); altta kaynak önizleme/fark + uyarılar + kilit & kayıt etkisi kartı + `Derle ve Oyna` (§4).
2. **Kayıtlı kayıt silinmez:** yalnız kaydedilmemiş taslak iptal edilir; kimlik alanı salt okurdur, yeni kimlik için Çoğalt (§5.2, §5.3). Morgh'un silmesi zaten doğrulanamadı.
3. **S06 kapsamı genişletilir:** motor komutları + atölye kabuğu + geri al çekirdeği + Birlikler formu birlikte S06'da yapılır; S08'e Partiler ve kalan 19 tablonun tipli formları, `party_templates.stacks` şema/doğrulayıcı işi eklenir (§7.1).
4. **Toplu düzenlemede Morgh kopyalama işlemlerine ek olarak "sayısal değiştir" (ekle/çıkar/ayarla, sınırda kırpma uyarılı) ve "bayrak aç/kapat" bulunur** (§5.4).
5. **Geri al kapsamı:** oturum içi; kaydetme ve toplu işlem dâhil tek adım; diske kalıcı geçmiş yazılmaz; S28 gelince ortak yığına taşınır (§5.6).
6. **Belirsizliklerde temkinli varsayılan:** doğrulanmamış kodlamalar (renk/ikon) ve ham alanlar (`party_templates.stacks`) için sayısal/ham düzenleyici + açık "doğrulanmadı / ham" notu; uydurma alan adı, renk önizlemesi veya tipli ilişki yok (§1.3, §6).
7. **Yeni kayıt akışı:** `+ Yeni` diyaloğu taslağı oluşturur; dosyaya ilk yazım `Kaydet`'te olur; `like` tabanı yalnız kit atlasından; `like none` zorunlu alanları kaydetmeden önce kırmızı listelenir (§5.2).

### 8.3 Bu görevde yapılmayanlar (tasarım sınırı)

- Kod, test, derleme, pencere veya oyun denemesi yok; `Module_system 1.171/`, `kit-meta/`, `examples/` değiştirilmedi.
- Diyalog/menü ağaç yazımı, harita/sahne yerleştirme, model/doku denetimi, iskelet/animasyonlu giydirme, sunum/HUD görsel editörü, çeviri paneli ayrı atölyelerin (S10, S14, S23, S26, S27, S12) işidir; bu belge yalnız kayıt alan formlarını ve köprüleri tanımlar.
- Sahibinin bu tasarım için oyunda denemesi gereken bir şey yoktur; oyun denemesi S06 yapımından sonra (birlik kaydı düzenle → derle → oyunda gör; CHECKUP kaydı) yapılır.

