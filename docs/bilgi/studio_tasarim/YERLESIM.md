# UW Studio Yeni Yerleşim Tasarımı — Birleştirme Haritası (S02)

> **Durum:** ONAY bekleyen tasarım önerisi (görev S02 [T] P0). Bu belge yalnız tasarım/öneridir; hiçbir kod, Tauri komutu, panel ya da ayar değiştirilmedi, uygulama/oyun çalıştırılmadı. Uygulama işleri görev bankasındaki ayrı yapım görevleridir (S01, S04, S06–S09, S11, S13, S15–S16, S25, S28 …).
> **Tarih:** 2026-12-19. **Alan:** tasarim-studio. **Kaynaklar:** `docs/bilgi/studio_denetim/` (genel_yapi, birlik_esya, harita, sahne, varlik), `docs/acikkaynakarastirma/ozet_studio_varlik.md`, `ozet_ekosistem.md`, `repolar/{dockview,cmdk,rc-dock,golden-layout}.md`, `studio/src/` kodu (salt okuma).
> **Kanıt kuralı:** Aşağıdaki her davranış iddiası `dosya:satır`, denetim belgesi satırı ya da URL ile verilir; doğrulanamayanlar açıkça **doğrulanamadı** diye işaretlidir. Denetim belgelerindeki Studio davranışları statik kod okumasına dayanır; gerçek Tauri penceresinde uçtan uca test edilmediği için bu belge de onları "gerçek pencerede kanıtlanmış" saymaz (`genel_yapi.md:5,278`).

---

## 0. Karar özeti (sahibi için kısa)

1. **27 panel klasörü tek bir kabukta toplanır:** 13 üst düzey merkez sekmesi + 3 birincil kenar çubuğu görünümü + 3 alt panel sekmesi + bağlama duyarlı tek sağ denetçi. Sayım ve eşleme §4'tedir (`genel_yapi.md:30-34`; hedef sayı bu belgenin önerisidir).
2. **Dört atölye birleşir:**
   - **Kayıt Atölyesi** ← `character` + `tables` + `forge` (kanonik kayıt motoru `tables`, yani `table_project_records` / `table_save_record_fields`; `birlik_esya.md:30-35`, `genel_yapi.md:73,145`).
   - **Hikâye Atölyesi** ← `dialog` + `flow` + yeni menü yazımı (tek graf, sekmeler Diyalog · Menü · Betik/Sahne; `genel_yapi.md:59,62,144`).
   - **Varlık Atölyesi** ← `model3d` + `assets` + `audit` + `photo` (katalog + görüntüleyici + denetim + doku düzenleme yüzeyi; `genel_yapi.md:52,54,65,67,147`, `varlik.md:175-186`).
   - **Harita Atölyesi** ← `map` + `sceneprop` (`.sco` ve Sahne/SCO 3B editörü S18/S19 onayından sonra aynı çatının "Sahneler" çalışma yüzeyi olur; `genel_yapi.md:64,71,148`, `harita.md:7-13`, `sahne.md:30-34`).
3. **Kabuk VS Code düzenini izler:** TitleBar (34px) + gerçekten çizilen **Aktivite Çubuğu** (44px) + sekmeli **Birincil Kenar Çubuğu** (Dosyalar · Ara · Ekip Notları) + **Merkez** (Dockview sekmeleri) + **Sağ Inspector** (280–360px, bağlama duyarlı) + **Alt Panel** (Sorunlar · Konsol · Test/VM) + **Durum Çubuğu** (`genel_yapi.md:83-93,156-189`; VS Code altı ana alan: <https://code.visualstudio.com/docs/getting-started/userinterface>).
4. **Tek komut kaydı:** `TitleBar` menüleri, `ActivityBar`, komut paleti, kısayol yardımı, Başlangıç kartları ve hızlı aç aynı kayıttan üretilir; ölü `panels.ts` + `domains.ts` ikiliği ve üç ayrı panel listesi kalkar (`genel_yapi.md:13,35-38,85-88,153,193-196`).
5. **Komut paleti + hızlı aç:** `Ctrl+Shift+P` / `Ctrl+K` komutları, `Ctrl+P` dosya + kayıt + varlık hızlı açmayı açar; mevcut 21 araç ve eski panel adları arama takma adı olarak korunur (`genel_yapi.md:86-88,193-215`; `cmdk.md:31-33`).
6. **Yedi çalışma profili:** Kod (Alt+1), Veri (Alt+2), Akış (Alt+3), Varlık (Alt+4), Harita (Alt+5), Çeviri (Alt+6), Yayın (Alt+7); yerleşim çalışma alanına bağlı ve sürümlü saklanır, eski `uw-dock-layout-v3` göç ettirilir ve bozuk kayıt onarılır (`genel_yapi.md:91,189`; `dockview.md:34,43,52`).
7. **Geçiş büyük patlama değildir:** her aşamada eski panel bileşeni ve eski komut adı bir süre yaşar; kullanıcı eski panelde ne görüyorsa yeni atölyede aynı veriyi/aksiyonu bulur (§9).

---

## 1. Kaynaklar, kanıt durumu ve sınırlar

| Kaynak | Ne veriyor | Durum / sınır |
|---|---|---|
| `docs/bilgi/studio_denetim/genel_yapi.md` | 27 panelin satır/bağ envanteri, üçe bölünmüş kayıt, ölü `ActivityBar`/`panels.ts`, `photo` gizemi, birleştirme haritası A–L, önerilen ASCII yerleşim, komut paleti/kısayol düzeni, 61 Tauri komutu | Statik kod okuması; Tauri penceresi açılmadı (`genel_yapi.md:5,272-280`). Satır sayıları ham dosya satırıdır (`:279`). |
| `docs/bilgi/studio_denetim/birlik_esya.md` | Morgh karşılaştırması, Birlik/Eşya/Parti/Fraksiyon/Beceri alanları, Kayıt/Karakter birleşim önerisi, ASCII atölye yerleşimi, kısayollar, P0–P2 eksikleri | Morgh binary'si çalıştırılmadı; 64 yuva, 42 beceri ızgarası, 6 garanti kutusu web metinleriyle birebir doğrulanamadı, sahibinin ekran görüntüsüne dayanır (`birlik_esya.md:24,262-266`). |
| `docs/bilgi/studio_denetim/harita.md` | TME/cartographer/Bloodpass özellikleri, Studio harita paneli gerçek durumu, `map.txt` güvenlik sözleşmesi, ASCII 2.0 yerleşimi, kısayollar | TME ikilisi çalıştırılmadı; canlı forum 403, Wayback okundu (`harita.md:34`). Sahibinin iki ekran görüntüsü bu alt oturumda görülmedi (`:34f`). |
| `docs/bilgi/studio_denetim/sahne.md` | Oyun içi Edit Mode 6 sekmesi, `.sco` biçim özeti, `Sahne / Prop` panelinin gerçek durumu, hibrit "Studio birincil + Edit Mode köprü" kararı, SCO riskleri | Edit Mode oyunda bizim tarafımızdan denenmedi; BladeEd/WarbandToolset sayfaları 403/önizleme (`,:94,97`). |
| `docs/bilgi/studio_denetim/varlik.md` | OpenBRF (GPL, yalnız davranış referansı), 4 ayrı varlık paneli, "Varlık Atölyesi" 9 sekme önerisi, P0-1…P0-6 | OpenBRF klonu yalnız davranış envanteri için okundu, kod alınmadı (`varlik.md:14-19,335-356`). |
| `docs/acikkaynakarastirma/ozet_studio_varlik.md` | Studio yığını sürümleri (`monaco-editor 0.52.2`, `dockview 4.2`, `cmdk ^1.0.4`, `fabric 6.9`, `three 0.187`), LSP durumu, BRF/SCO/DDS/`map.txt` gerçekleri, `monaco-languageclient` sürüm kilidi | Cargo/npm koşturulmadı (`ozet_studio_varlik.md:3`). Sürümler `studio/package.json:12-26`'dan da doğrulandı. |
| `docs/acikkaynakarastirma/repolar/dockview.md`, `cmdk.md`, `rc-dock.md`, `golden-layout.md` | Düzen motoru, palet ve yan sütun/Popout yetenek listeleri; lisans ayrımı (dockview MIT + enterprise ticari; rc-dock Apache-2.0; golden-layout MIT) | Klonlar salt okundu; testler çalıştırılmadı (`dockview.md:21,51`; `cmdk.md:20,34`; `rc-dock.md:25,52`; `golden-layout.md:47-49`). |
| VS Code / JetBrains / Creation Kit sayfaları (`genel_yapi.md:120-122`) | Altı alan, `Ctrl+P`, `Ctrl+B`, ikincil kenar çubuğu, panel; tool window kısayolları (`Alt+1`, `Alt+F12`, `F12`); Object Window/Cell View/Render Window, taban nesne ↔ referans ayrımı | Sayfa erişimleri `genel_yapi.md:120-122`'de kayıtlı; CK'nın bazı eski wiki sayfaları 403 (`genel_yapi.md:274`). |
| `studio/package.json`, `studio/src/App.tsx`, `store.tsx`, `components/*`, `lib/*` | Mevcut kabuk, kısayol, palet, panel kaydı, sürümler | Bu belge için salt okundu; `studio/package.json:6-11` yalnız `dev/build/preview/tauri` betikleri içerir, ön yüz test betiği yoktur (`genel_yapi.md:20,43`). |

**Bu belgede doğrulanamayanlar:** (a) Studio'nun gerçek Tauri penceresindeki davranışı (tüm "bugün böyle" cümleleri statik koddan); (b) Morgh v1.50 ayrıntıları ve "Warband Tweaks" adlı araç (`birlik_esya.md:13,22,262-266`); (c) Warband için doğrulanmış görsel diyalog/menü editörü **bulunamadı** — bu yokluğun kanıtı değildir, yalnız bu taramanın sınırıdır (`genel_yapi.md:114,277`); (d) Warband Presentation Studio (WPS) yalnız ModDB duyurusu/özellik listesiyle anılır, lisansı yoktur, hiçbir iddiası oyunda doğrulanmadı (`genel_yapi.md:275`); (e) dockview 4.2.0 → 8.11.1 kırıcı değişiklik envanteri ve Tauri'de popout çalışması denenmedi (`dockview.md:22,53,55`).

---

## 2. Bugünkü kabuk ve tasarımın dayandığı ilkeler

### 2.1 Bugün (kanıt)

| Konu | Bugünkü gerçek | Kanıt |
|---|---|---|
| Kabuk | `TitleBar` (34px) + `SideBar` (yalnız Explorer; 180–520px, çökünce 30px ray) + `DockviewReact` + alt `StatusBar`; **ayrı sağ inspector yok** | `App.tsx:632-706`; `SideBar.tsx:1-12`; `genel_yapi.md:83,91` |
| Açılan panel nereye gider? | `openPanel` yeni paneli hep merkez gruba (`CENTER_PREFERENCE` çapasına göre) ekler; alt panel yalnız `console`, `problems` (`BOTTOM_KINDS`) | `store.tsx:288-350,692-770`; `genel_yapi.md:83,91` |
| Panel kaydı | Üç ayrı liste: `panels.ts` (24 tür, ölü), `domains.ts` (21 araç), `TitleBar`'ın elle yazdığı 5 menü (`Dosya, Kod, Mod, Çalıştır, Ayarlar`); `CommandPalette` ayrıca kendi JSX gruplarını yazar | `genel_yapi.md:13,35-38,85,193`; `TitleBar.tsx:354-442`; `domains.ts:22-63`; `CommandPalette.tsx:104-164` |
| Aktivite çubuğu | `ActivityBar.tsx` (474 satır) hiçbir yerden içe alınmaz; `panels.ts` (332 satır) yalnız ona bağlı | `genel_yapi.md:13,35`; `App.tsx:13-18` |
| Kısayollar | `Ctrl+K` / `Ctrl+Shift+P` palet, `Ctrl+B` kenar çubuğu, `Ctrl+Shift+F` Referanslar paneli açar, `Ctrl+Shift+B` derle, `Esc` fotoğraftan koda; Monaco `Ctrl+S`, `F12`, `Ctrl+Shift+O`; Gezgin `F2/Delete/Enter`; `Alt+F4` çıkış | `App.tsx:421-446`; `editor/index.tsx:726-727,749-752`; `explorer/index.tsx:4,1045-1060`; `TitleBar.tsx:365`; `genel_yapi.md:201-215` |
| Yerleşim kalıcılığı | Tek `localStorage` anahtarı `uw-dock-layout-v3` (`v2` yedeği); alt yükseklik `uw-bottom-panel-height`; isimli profil / çalışma alanına bağlı düzen yok | `App.tsx:519-526,578-598`; `store.tsx:293-314`; `genel_yapi.md:91` |
| Gizli `photo` | `PHOTO_PANEL_HIDDEN = true` (`store.tsx:63`); `openPhoto` çağrısı yalnız konsola "şimdilik gizli" yazar (`store.tsx:678-688`); `assets` ve `explorer` resme tıklayınca hâlâ `openPhoto` çağırır (`assets/index.tsx:399`, `explorer/index.tsx:1030`) | `genel_yapi.md:14,67,226` |
| Ön yüz testi | `studio/package.json` yalnız `dev/build/preview/tauri`; `store.tsx:99` "şu an vitest yoktur" | `genel_yapi.md:20,43`; `studio/package.json:6-11` |
| Yığın | React 19, dockview + dockview-react `^4.2.0`, `@xyflow/react ^12.3.6`, `cmdk ^1.0.4`, `monaco-editor ^0.52.2`, `three ^0.187.0`, `fabric ^6.9.1` | `studio/package.json:12-26`; `ozet_studio_varlik.md:7` |

### 2.2 Tasarım ilkeleri (bağlayıcı öneri)

1. **Tek kayıt, tek gerçek:** Panel/komut kaydı `studio/src/lib/commands.ts` (öneri yolu; S04 DOSYALAR kısıtı için §11 madde 8) olur; `panels.ts` ve `domains.ts` burada erir. Her yeni panel yalnız kayıt + bileşen kaydı ister (`genel_yapi.md:153,193`).
2. **Tek yazma yolu:** Kayıt düzenlemenin kanonik motoru `tables`'ın şema-tipli `table_project_records` / `table_save_record_fields` yoludur; `forge` ve `translate`'in ayrı `saveRecordText` yolu yeni atölyede kullanılmaz (`genel_yapi.md:133,145`; `birlik_esya.md:32-35,101`). Hikâye/Varlık/Harita yazımları da atomik, doğrulamalı, gerekiyorsa yedekli olur (kural 1: veri kaybı en ağır hatadır).
3. **Bağlam taşınır:** `openPanel(kind, { params, title })` yalnız başlık değil `{ table, file, mode, kind, id }`, `{ path, mesh }`, `{ nodeId, table, file }`, `{ partyId }`, `{ recordId }` taşır. Bugünkü "Tabloda Düzenle" bağlamı kaybediyor (`character/index.tsx:493-500`; `sceneprop/index.tsx:344-350`; `tables/index.tsx:133-184` `props`'u kullanmıyor — `birlik_esya.md:48,117`; `sahne.md:129`). Yeni atölyeler `params`'ı okur.
4. **Sağ inspector ortaktır:** Panellerin içine gömülü sağ sütunlar (Karakter 646 satır, Model3D 1.214, Denetim 438, Diyalog 970, `PartyInspectorCard` 1.347 satır) tek sağ bölgede "bağlam sağlayıcı" olarak yaşar; sekmeler arasında geçmeden bağlam görünür (`genel_yapi.md:186`). Atölye içi düzenler bu bölgeyle çakışmayacak biçimde sol liste + orta tuval/form olur (§5).
5. **Eski yollar kaybolmaz:** Decompile/compiled çalışma alanlarının salt-okur inceleme yolu korunur; eski komut adları palet arama takma adı olarak en az bir sürüm kalır; eski panel bileşeni parite duman testi geçene kadar koddan silinmez (§9).
6. **Tasarım dili korunur:** Mevcut Studio teması/CSS değişkenleri/dil kullanılır; yeni görsel dil uydurulmaz — 2026-12-14 sahibi kararı: "var olan Studio tasarım temasını/dilini bozma; yeni tasarım uydurma" (`.evrim/otonom/KARARNAMELER.md:49-51`). Türkçe arayüz metni sade kalır.
7. **Klavye öncelikli ve erişilebilirlik:** `cmdk`'nin `role=combobox/listbox/option`, `aria-activedescendant`, `aria-disabled` altyapısı (`cmdk.md:19`), dockview MIT'in ARIA/odak/klavye navigasyonu (`dockview.md:19`), her eylemin paletten ve kısayoldan erişilebilir olması (`genel_yapi.md:232`).
8. **Tek doğruluk kaynağı önbellek:** Varlık kataloğu/BRF özeti, kayıt listesi ve graf verisi panel başına ayrı ayrı değil ortak servis/state'ten okunur; bir panelde kaydedince açık diğer panel bayat kalmaz (`birlik_esya.md:104,125`; `varlik.md:227-230`).

---

## 3. Hedef kabuk: bölgeler, sekmeler, durum çubuğu

### 3.1 Genel ASCII kroki (masaüstü geniş düzen)

```text
+------------------------------------------------------------------------------------------------------+
| TitleBar (34px): [Logo] | Dosya  Kod  Mod  Gorunum  Calistir  Ayarlar  Yardim | [Komut Merkezi Ctrl+K] |
|                                                                       Kontrol   Derle   Decompile    |
+----+-----------------------+----------------------------------------------------+---------------------+
| A  | BIRINCIL KENAR CUBUGU | MERKEZ (Dockview sekmeleri + bolmeler)              | SAG INSPECTOR       |
| K  |  (180-520px, Ray 30px) |                                                    | (280-360px;         |
| T  |  [Dosyalar][Ara][Ekip] |  [Editor] [Kayit] [Hikaye] [Varlik] [Harita] ...   |  Veri/Varlik/Harita |
| I  |  --------------------- |                                                    |  profillerinde      |
| V  |  Explorer agaci        |   Etkin atolyenin seqme/bolme icerigi:             |  360-480px'e kadar  |
| I  |  veya                  |   sol liste + orta form/tuval/3B + alt kaynak      |  suruklenebilir)    |
| T  |  Arama/Referanslar     |   seridi (atolyeye ozel)                           |                     |
| E  |  veya                  |                                                    |  [Baglam] [Atlas]   |
| 44 |  Ekip notlari          |                                                    |  Data/View, Dugum,  |
| px |                        |                                                    |  Katmanlar, 3B ...  |
+----+-----------------------+----------------------------------------------------+---------------------+
| ALT PANEL (Dockview, yukseklik hatirlanir, Ctrl+`):  [Sorunlar (n)] [Konsol] [Test/VM]            |
+------------------------------------------------------------------------------------------------------+
| StatusBar (22px): calisma alani / mod | Kontrol: temiz/3 hata (tikla->Sorunlar) | is | Ceviri % |
|                   Watch otomatik izleme [ ] | tema | sagda: dil / eksik ceviri                         |
+------------------------------------------------------------------------------------------------------+
```

(Kroki `genel_yapi.md:158-189`'daki önerinin ve VS Code'un altı alanının bu göreve uyarlanmış halidir; `TitleBar` menü adları ve bölge ölçüleri öneridir.)

### 3.2 Bölge sözleşmeleri

| Bölge | İçerik / davranış | Kanıt / gerekçe |
|---|---|---|
| **TitleBar (34px)** | Logo; registry'den üretilen menüler: **Dosya, Kod, Mod, Görünüm, Çalıştır, Ayarlar, Yardım** (mevcut 5 ad korunur, `Görünüm` ve `Yardım` eklenir); sağda mevcut `Kontrol / Derle / Decompile` düğmeleri ve `Ctrl+K` Komut Merkezi. Menüde olmayan komutlar yalnız palet/bağlamdadır. | Mevcut 5 menü `TitleBar.tsx:354-442`; registry'den üretim `genel_yapi.md:153,193`; sağ düğmeler `TitleBar.tsx:634-661` (`genel_yapi.md:121`). |
| **Aktivite Çubuğu (44px)** | Üstte **Dosyalar, Ara, Ekip**; altta **Sorunlar** (hata rozeti), **Konsol**, **Ayarlar**. Tıklama ilgili kenar çubuğu görünümünü açar; etkin görünüme tekrar tıklama ray+açar/kapatır. `panels.ts:320-331`'deki `rail`/kategori fikri burada gerçekten çizilir. | `ActivityBar.tsx` bugün ölü (`genel_yapi.md:13,35,183`); VS Code Activity Bar + JetBrains tool window çizgileri (`genel_yapi.md:120-121`). |
| **Birincil Kenar Çubuğu (180–520px)** | Sekmeli görünümler: **Dosyalar** (`explorer` — ağaç, yeni dosya/klasör, F2, Delete → Geri Dönüşüm Kutusu, bağlam menüsü), **Ara** (`references` — `referencesSearch`, tüm sözcük/parça), **Ekip Notları** (`team`'in `.uw-studio/notlar.md` görünümü). Explorer'ın mevcut değeri korunur (`SideBar.tsx:1-12,162`; `genel_yapi.md:61,70,184`). Durum: 30px ray + genişlik hatırlanır; `Ctrl+B` açar/kapatır; `Ctrl+Shift+F` **Ara** görünümüne odaklanır (artık ayrı panel açmaz). | `SideBar.tsx:1-12`; `genel_yapi.md:61,70,184,204`; `App.tsx:434-436` bugünkü davranış. |
| **Merkez (Dockview)** | Üst düzey sekmeler: **Başlangıç** (içinde Akademi sekmesi), **Editör**, **Kayıt Atölyesi**, **Hikâye Atölyesi**, **Varlık Atölyesi**, **Harita Atölyesi**, **Çeviri**, **Atlas**, **Decompile** (gelişmiş/compiled ana görünüm), **Oyna**, **Yayın** (`package` kind), **Ekip**, **Kapsam** (yalnız geliştirici/gelişmiş bayrağı). Kullanıcı sekmeleri bölebilir/sürükleyebilir; yerleşim profillere kaydedilir. | `genel_yapi.md:185`; dockview sekmeli/bölünebilir (`App.tsx:679-685`; `dockview.md:16-19`). |
| **Sağ Inspector (280–360px)** | Tek bağlama duyarlı bölge. Etkin atölye + seçime göre içerik sağlayıcıları: Kayıt (3B / Envanter / İlişkiler), Hikâye (Düğüm-Seçenek / Önizleme), Varlık (Data/View + tanılama), Harita (Katmanlar / Özellikler), Editör (Atlas sembol kartı + hover `explainWord` karşılığı). Sekme başlığında sağlayıcı adı; `Ctrl+Alt+2` odak/gizle; genişlik profil başına hatırlanır; Veri/Varlık/Harita profillerinde 360–480px'e kadar sürüklenebilir (öneri). | `genel_yapi.md:186,189`; gömülü sağ sütunlar `character 646`, `model3d 1.214`, `audit 438`, `dialog 970`, `PartyInspectorCard 1.347` (`genel_yapi.md:186`). |
| **Alt Panel** | Dockview alt grubu: **Sorunlar** (`problems`), **Konsol** (`console`), **Test/VM** (`sim` — yalnız UW çalışma alanında). `BOTTOM_KINDS` `{console, problems, sim}` olur; alt yükseklik `uw-bottom-panel-height` ile hatırlanır; `Ctrl+` `` ` `` aç/kapat; Sorunlar sekmesi hata sayısı rozetini taşır. | `store.tsx:292,722-770`; `genel_yapi.md:187`; sim bölge taşıma `genel_yapi.md:149,187`. |
| **Durum Çubuğu** | Mevcut `StatusBar.tsx` (202 satır): çalışma alanı/mod, kontrol durumu (tıkla → Sorunlar), iş etiketi, git vb. **Eklenenler:** Watch otomatik izleme anahtarı (eski `watch` paneli bunun için küçülür; yalnız `workspaceMode === "uw"` iken etkin, 2 sn anlık görüntü + 900 ms debounce mantığı korunur), çeviri doluluk %'si, tema. | `StatusBar.tsx`; `App.tsx:698`; `genel_yapi.md:90,188`; `watch/index.tsx:1-16,54-66`; `genel_yapi.md:76`. |
| **Komut Paleti / Hızlı Aç** | Overlay, merkez üstte; `ctrl/cmd` bağlamı: `Ctrl+Shift+P` ve `Ctrl+K` komut paleti, `Ctrl+P` hızlı aç. Ayrıntı §6. | `App.tsx:425-430,699-703`; `genel_yapi.md:193-215`; `cmdk.md:31-33`. |

**Odak halkası ve durum:** Sekme sırası: TitleBar → ActivityBar → Sidebar → Merkez → Sağ Inspector → Alt Panel → StatusBar. Her kısayol `data-kbd-scope`/context ile çalışır (metin girdisi > Monaco > etkin atölye > kabuk) — çakışma kuralı §7.3.

### 3.3 Çalışma profilleri (öneri)

| Profil | Kısayol | Merkez (açılış) | Birincil kenar çubuğu | Sağ inspector (varsayılan sekme) | Alt panel |
|---|---|---|---|---|---|
| **Kod** | `Alt+1` | Editör; decompile çalışma alanında Decompile | Dosyalar | Atlas sembol kartı | Sorunlar / Konsol |
| **Veri** | `Alt+2` | Kayıt Atölyesi (Birlikler) | Dosyalar | 3B (seçili kayıt) | Sorunlar |
| **Akış** | `Alt+3` | Hikâye Atölyesi (Diyalog) | Dosyalar | Düğüm/Seçenek | Test/VM |
| **Varlık** | `Alt+4` | Varlık Atölyesi (Katalog + 3B) | Dosyalar | Data/View | Sorunlar / Konsol |
| **Harita** | `Alt+5` | Harita Atölyesi (Arazi & Yerleşim, 2B) | Dosyalar | Katmanlar | Konsol |
| **Çeviri** | `Alt+6` | Çeviri | Dosyalar | Bağlam / Terim (S12 tasarımı) | Sorunlar (çeviri uyarıları) |
| **Yayın** | `Alt+7` | Yayın + Oyna sekmeleri | Dosyalar | (yok / özet; gizli) | Konsol |

- Roller `genel_yapi.md:189`'daki öneriden alınır (lead/scripter, içerik sanatçısı, yazar/çevirmen, denge/testçi, yayıncı; `MODCU_EKIBI_IHTIYACLARI.md:34`).
- Profil = `{ ad, kısayol, merkez dockview yerleşimi, sidebar görünümü+genişliği, inspector sekmeleri+genişliği, alt panel görünürlüğü+yüksekliği }`. Kullanıcı profili "mevcut düzeni bu profile kaydet" ile güncelleyebilir, "Varsayılana dön" ile sıfırlar; profiller dışa/içe aktarılabilir JSON'dur.
- **Kalıcılık:** Uygulama verisi deposunda (Tauri store; tarayıcı geliştirmesinde `localStorage` yedeği) çalışma alanı yolu anahtarıyla saklanır: `uw-layout-v4`. Eski `uw-dock-layout-v3`/`v2` okunur, panel türleri haritayla yeni türlere/tab parametrelerine çevrilir; tanınmayan/emekli türler güvenle atılır ve kullanıcıya "Yerleşim onarıldı: X taşındı, Y kaldırıldı — Varsayılan düzene dön" bildirimi verilir; taşımadan önce v3 kopyası bir süre yedek anahtarda tutulur (`dockview.md:34,43,52`; `genel_yapi.md:91,240`).
- **Dockview sürümü:** Mevcut `^4.2.0` ile devam edilir; 8.11.1 yükseltmesi ayrı P1 iş/duman kapısıdır, `dockview-enterprise` kullanılmaz (`dockview.md:3,22,27,36,42,59`; `ozet_studio_varlik.md:28`). rc-dock/golden-layout yalnız özellik kıyası ve test senaryosu kaynağıdır, bağımlılık değiştirilmez (`rc-dock.md:3,40,57`; `golden-layout.md:3,47,56`).
- **`onDidLayoutChange` nedenine göre kayıt:** `geometry`, `structure`, `activePanel`, `panelTitle`, `panelParameters` (`dockview.md:18,35`); sürükleme sırasındaki geometry fırtınası debounce edilir, yapısal değişim anında kaydedilir.

**Olgun araçtan alınan düzen özellikleri (kayıtlı liste):**

| Araç / kaynak | Alınan özellik | Bizde kullanım | Kanıt |
|---|---|---|---|
| VS Code | Altı alan (Editor, Primary/Secondary Side Bar, Status Bar, Activity Bar, Panel); `Ctrl+P`, `Ctrl+B`, `Ctrl+Shift+P`, `Ctrl+Shift+O`, `Ctrl+G`, `Ctrl+\`, `Ctrl+Enter` yana aç, zen modu, panel taşıma; açılışta önceki klasör/düzen/dosyalar | Kabuk iskeleti, kısayollar, profiller | `genel_yapi.md:120`; <https://code.visualstudio.com/docs/getting-started/userinterface> (200) |
| JetBrains | Yan/alt tool window çizgileri, `Alt+1…`, `Alt+F12`, tool window kısayolları; status bar widget'ları (satır/kolon, hata); non-modal ayarlar; popup menüler | Aktivite/kenar çubuğu ikonları, profil kısayolları, durum çubuğu | `genel_yapi.md:121`; <https://www.jetbrains.com/help/idea/user-interface.html> (200) |
| Dockview (MIT) | Sekmeler/gruplar/grid/split, `toJSON`/`fromJSON`, tam durum, `onDidLayoutChange` reasons, kenar grupları, yüzen gruplar, popout, kilitli panel/grup, başlık eylem yuvaları, tema CSS değişkenleri, ARIA/klavye odak navigasyonu | Merkez + alt panel + profiller; yüzen/popout P2 adayı (Tauri'de gerçek pencere testi şart) | `dockview.md:16-20,35,53` |
| Dockview enterprise (ticari) | Gelişmiş taşma, çok satırlı/sabitlenmiş sekmeler, DnD pusulası, akıllı kılavuzlar, otomatik gizlenen kenar grupları, yerleşim geri al/yinele | **Kod alınmaz/kurulmaz**; gerekirse ayrı temiz oda tasarımı (undo/redo S28'de komut yığını olarak) | `dockview.md:20,27,45,49` |
| rc-dock (Apache-2.0) | `saveLayout`/`loadLayout`, tab registry (`{id}` + `loadTab`), `saveTab`/`afterPanelSaved`, bilinmeyen sekme atlama, `sideColumns` (collapsible/accordion/padding, durum kaydı), `floatAnchor`, panel yetenek politikası (`closable`, `group`, `panelLock`), eski kayıtta eksik kutuyu onarma | Profil şeması kabul ölçütleri; daraltılabilir ray; yüzen panel uç durumları; Playwright senaryo envanteri | `rc-dock.md:16-25,36-39` |
| golden-layout (MIT) | Ham `LayoutConfig` → `ResolvedLayoutConfig` (varsayılan doldurma), `saveLayout`/`loadLayout`/`toConfig`, popout temizliği (`closeAllOpenPopouts`), EventHub sınırı, VirtualLayout | Yerleşim şeması sürümleme/göç kontrol listesi; popout düşünülürse tuzak listesi | `golden-layout.md:16-20,33-36` |
| cmdk (MIT) | `Command`/`Dialog`/`Input`/`List`/`Group`/`Item`/`Empty`/`Loading`, `keywords`, `forceMount`, `shouldFilter={false}`, `loop`, `aria-*` rolleri, bulanık puanlama, ~2.000–3.000 item'a kadar iyi performans (sanallaştırma yok) | Komut paleti + hızlı aç + seçiciler; Türkçe `İ/ı` için özel filtre | `cmdk.md:16-19,32,46-47` |

---

## 4. Panel birleştirme ve emeklilik haritası (27 → hedef)

### 4.1 Eski 27 klasörün kaderi

| Eski klasör / kind | Bugünkü rol (kanıt) | Karar | Hedef yüzey |
|---|---|---|---|
| `academy` (347) | Statik dersler, `localStorage` ilerleme (`genel_yapi.md:51`) | **Katlanır** | Başlangıç (`welcome`) içinde "Akademi" sekmesi |
| `assets` (788) | Mod klasörü liste grupları; model→`model3d`, görsel→ölü `openPhoto`, ses→OS (`genel_yapi.md:52`) | **Birleşir (kind korunur)** | Varlık Atölyesi (`assets`) > Katalog |
| `atlas` (1.161) | `atlasWords`, `viewNativeRecord`, `scaffoldNativeOverride` (`genel_yapi.md:53`) | **Kalır** | Merkez "Atlas" + Editör sağ inspector sembol kartı |
| `audit` (438) | Eksik mesh/doku/ses taraması; `BRF_SCAN_CAP=200` (`genel_yapi.md:54`; `varlik.md:111`) | **Birleşir** | Varlık Atölyesi > Tanılama |
| `character` (646) | Salt-okur 3B önizleme; "Tabloda Düzenle" bağlam taşımıyor (`genel_yapi.md:55`; `birlik_esya.md:48,117`) | **Birleşir** | Kayıt Atölyesi > Birlikler + sağ inspector 3B |
| `console` (378) | Alt panel konsol (`genel_yapi.md:56,42`) | **Kalır** | Alt Panel > Konsol |
| `coverage` (367) | `uw coverage --json`; bugün modcu menüsünde (`genel_yapi.md:57`) | **Kalır, gelişmiş bayrağa alınır** | Merkez "Kapsam" (yalnız geliştirici/gelişmiş) |
| `decompile` (1.835) | Blok/kayıt ağacı, `CodeView`, "Bu ne?", xref; salt-okur (`genel_yapi.md:58`) | **Kalır** | Merkez "Decompile" (compiled/decompile ana görünümü; Forge'un salt-okur inceleme rolünü üstlenir) |
| `dialog` (970) | `graphFlowJson` xyflow grafı; yalnız `talkLineSave` (`genel_yapi.md:59`) | **Birleşir** | Hikâye Atölyesi (`story`) > Diyalog |
| `editor` (1.285 + `monacoSetup` 1.553) | Monaco; el yapımı 5 sağlayıcı; LSP yok (`genel_yapi.md:60`) | **Kalır** | Merkez "Editör" (S03 LSP bağlar) |
| `explorer` (1.816) | Kenar çubuğu dosya ağacı; en olgun kabuk parçası; ham `invoke` 2 komut (`genel_yapi.md:61`) | **Kenar çubuğu görünümü olur** | Birincil Kenar Çubuğu > Dosyalar |
| `flow` (1.887) | Decompile menü akış grafı; `flowFromMod`; odak modu, küme kartları (`genel_yapi.md:62`) | **Birleşir** | Hikâye Atölyesi > Menü (decompile'da salt-okur; özellikler korunur) |
| `forge` (1.889) | Kayıt gezgini; `saveRecordText`; başlığı "salt-okur v1" ama yazıyor (`genel_yapi.md:63`; `birlik_esya.md:5`) | **Emekli** | Kayıt Atölyesi (27 Tablo ham + kayıt arama) + Decompile (salt-okur inceleme) |
| `map` (5.414) | 2B/3B arazi, parti, bölge, override/new/delete; 15 bağ (`genel_yapi.md:64`) | **Kalır (kind korunur)** | Harita Atölyesi (`map`) > Arazi & Yerleşim |
| `model3d` (1.214) | Tek BRF, tek mesh taban kare; doku yoksa düz renk (`genel_yapi.md:65`; `varlik.md:52,143-148`) | **Birleşir** | Varlık Atölyesi > 3B |
| `package` (363) | 4 maddelik yayın kontrolü, `module.ini` sürüm, `packageZip` (`genel_yapi.md:66`) | **Kalır, "Yayın" adıyla büyür** | Merkez "Yayın" (`package` kind) |
| `photo` (3.434) | Gizli fabric/Photocraft doku editörü; `PHOTO_PANEL_HIDDEN=true`, erişilemez (`genel_yapi.md:14,67`) | **Birleşir (öneri; sahibi onayı §11-1)** | Varlık Atölyesi > Doku > "Düzenle" tam yüzeyi |
| `play` (1.528) | Oyunu başlat, `rgl_log` kuyruğu, ön uçuş, log tanısı (`genel_yapi.md:68`) | **Kalır** | Merkez "Oyna" |
| `problems` (394) | Alt panel Sorunlar; satıra tıkla → `openEditor` (`genel_yapi.md:69`) | **Kalır** | Alt Panel > Sorunlar |
| `references` (262) | `.uw` + CSV metin araması (`genel_yapi.md:70`) | **Kenar çubuğu görünümü olur** | Birincil Kenar Çubuğu > Ara |
| `sceneprop` (409) | Salt-okur `scene_props`/`scenes` + `.sco` ad listesi (`genel_yapi.md:71`; `sahne.md:12-16`) | **Birleşir** | Harita Atölyesi > Sahneler & Proplar (.sco) |
| `sim` (404) | Başsız `uw_sim` tek koşu (`genel_yapi.md:72`) | **Alt panele taşınır** | Alt Panel > Test/VM |
| `tables` (866) | 27 şemanın tipini kullanan kayıt düzenleyici; kanonik motor (`genel_yapi.md:73`) | **Birleşir (motor olur)** | Kayıt Atölyesi (`records`) — tüm sekmeler + 27 Tablo (ham) |
| `team` (1.331) | `git status`/diff + `.uw-studio/notlar.md` (`genel_yapi.md:74`) | **Kalır** | Merkez "Ekip" + kenar çubuğu "Ekip Notları" |
| `translate` (1.663) | Tablo metni düzenleyici; yerelleştirme değil (`genel_yapi.md:75`) | **Kalır, S12/S13 ile yeniden çerçevelenir** | Merkez "Çeviri" (`translate` kind) |
| `watch` (248) | 2 sn anlık görüntü + debounce `uw check`/`uw build` (`genel_yapi.md:76`) | **Durum çubuğu anahtarı olur** | StatusBar "Watch" anahtarı + Sorunlar göstergesi |
| `welcome` (523) | Klasör aç, son açılanlar, boş taban iskelesi (`genel_yapi.md:77`) | **Kalır, Akademi'yi alır** | Merkez "Başlangıç" (`welcome`) |

**Sayım:** 13 merkez kind'i (welcome, editor, decompile, records, story, assets, map, translate, atlas, play, package, team, coverage), 3 kenar çubuğu görünümü (files, search, team-notes; dockview kind'ı değildir), 3 alt panel sekmesi (problems, console, sim). Emekli olan/başka yüzeye katan eski kind'lar (14): academy, audit, character, dialog, explorer, flow, forge, model3d, photo, references, sceneprop, sim (merkez kind'ı olarak), tables, watch.

### 4.2 Hedef kind tablosu (tek kayıt sözleşmesi)

| Hedef kind | Görünen ad | Bileşen / köken | `params` sözleşmesi (öneri) | Eski komut takma adları (arama) |
|---|---|---|---|---|
| `welcome` | Başlangıç | `welcome` + `academy` sekmesi | `{ tab?: "basla" \| "akademi" }` | "Akademi", "Yeni Proje" |
| `editor` | Editör | `editor` | `{ path?, line?, column? }` | — |
| `decompile` | Decompile | `decompile` | `{ select?, block? }` | — |
| `records` | Kayıt Atölyesi | `tables` motoru + `character` önizleme + `forge` gezgini (yeni `panels/records/`) | `{ table?, tab?, id?, file?, mode?, kind? }` | "Tablo Editörü", "Karakter Stüdyosu", "Forge" |
| `story` | Hikâye Atölyesi | `dialog` + `flow` (yeni `panels/story/`) | `{ tab?: "diyalog" \| "menu" \| "betik", nodeId?, file? }` | "Diyalog Grafı", "Flow", "Menü Akışı" |
| `assets` | Varlık Atölyesi | `assets` + `model3d` + `audit` + `photo` (yeni `panels/assets/` altında) | `{ tab?, path?, mesh?, texture?, material?, slot?, edit? }` | "Varlıklar", "Dosya Tarayıcı", "3B Model", "Varlık Denetimi", "Fotoğraf" |
| `map` | Harita Atölyesi | `map` + `sceneprop` (yeni `panels/map/` alt bileşenleri) | `{ tab?: "arazi" \| "sahneler", sceneId?, propId?, partyId? }` | "Harita Editörü", "Sahne / Prop" |
| `translate` | Çeviri | `translate` (S12/S13 yeniler) | `{ table?, id?, field?, lang? }` | "Çeviri" |
| `atlas` | Atlas | `atlas` | `{ query?, word? }` | "Sözlük" |
| `play` | Oyna | `play` | `{ sceneId?, autoLaunch? }` (öneri) | "Oyna" |
| `package` | Yayın | `package` | `{ tab? }` (öneri) | "Paketleme", "Paketle" |
| `team` | Ekip | `team` | `{ tab?: "git" \| "notlar" }` | "Ekip", "Ekip Notları" |
| `coverage` | Kapsam | `coverage` (gelişmiş bayrak) | `{ tab? }` (öneri) | "Kapsam" |
| Alt: `problems` | Sorunlar | `problems` | `{ filter?, file? }` | — |
| Alt: `console` | Konsol | `console` | — | — |
| Alt: `sim` | Test/VM | `sim` (alt panel bileşeni) | `{ fn?, args? }` (öneri) | "Simülasyon" |
| Kenar: `files` | Dosyalar | `explorer` | — | "Dosya Gezgini" |
| Kenar: `search` | Ara | `references` | `{ query? }` | "Referanslar", "Projede Ara" |
| Kenar: `team-notes` | Ekip Notları | `team` not defteri görünümü | — | — |

> **Not:** Parametre adları öneridir; yapım görevleri tek bir `lib/panelParams.ts` (veya `commands.ts` içi tip) üzerinden anlaşır. Eski `openPanel("tables", { title })` çağrıları geçiş süresince `records`'a yönlendirilir (§9).

---

## 5. Atölye tasarımları (ASCII kroki · olgun araç özellikleri · geçiş)

### 5.1 Kayıt Atölyesi (`records`) — karakter + tablo + forge

**Amaç ve kanonik motor:** 27 gömülü TOML şeması (`table_schemas.rs:16-55`; `birlik_esya.md:33`) üzerinde tek düzenleme motoru: `table_project_records` (okuma) + `table_save_record_fields` (şema-tipli yazma). Yazma zaten var olan bildirime bayt-splice'ı yapıp aday metni yeniden ayrıştırır, kayıt katmanına doğrulatır, TOCTOU kontrolü yapar ve atomik yazar (`birlik_esya.md:34,124`; `table_records.rs:1018-1027,1322-1403`). `character` bunun salt-okur önizlemesiydi ve "Tabloda Düzenle" seçimi taşımıyordu (`character/index.tsx:493-500`; `birlik_esya.md:48,117`); `forge` aynı işi kopyalıyordu (`forge:25-53,1031`; `genel_yapi.md:63`). Atölye bunları tek yerde birleştirir; **ayrıntılı alan tasarımı S05'in konusudur**, aşağıdaki kroki S02 yerleşim kararıdır.

**ASCII kroki (Veri profili, geniş düzen):**

```text
+----+------------------+----------------------------------------------------------------+---------------------+
| A  | DOSYALAR         | KAYIT ATOLYESI                                                  | INSPECTOR            |
| K  | v features       | [Birlikler][Esyalar][Parti Sablonlari][Partiler][Fraksiyonlar]  | [3B] [Envanter(11)] |
| T  |   v birlikler.uw | [Beceriler][27 Tablo (ham)]                                     | [Iliskiler]          |
| I  |     main.uw      | ----------------------------------------------------------------------------------- |
| V  | v assets         | [Ara: ad/id/etiket...] Fraksiyon:[Tumu v] [+ Yeni (sablondan)]   |  +----------------+ |
| I  |                  | [Cogalt] [Sil]   * 3 taslak   (!) 1 uyari   [Kaydet (2) Ctrl+S] |  |                | |
| T  |                  | ----------------------------------------------------------------------------------- |  |  3B ONIZLEME   | |
| E  |                  | BIRLIKLER (142)  | swadian_knight  "Swadian Knight"  troops.uw:41   |  |  zirh + at +   | |
| 44 |                  | > trp_knight_1_1 | [Kodu Ac] [Kaydet (2)]                          |  |  kalkan (statik)| |
| px |                  |   Sv.26 like     | +--------------------------+----------------------+ |  |  [tam]         | |
|    |                  | o trp_recruit    | | KIMLIK & TERFI           | | OZNITELIKLER         | |  +----------------+ |
|    |                  |   Sv.5 override  | | id  swadian_knight       | | Sv.[26] Gc[24] Cv[14]| |  ENVANTER (11/64)   |
|    |                  | o trp_swadian_m  | | ad  Swadian Knight       | | Zk[9]  Kr[12]        | |  1 itm_sword  ^ v x |
|    |                  | ... (sanal liste)| | cogul Swadian Knights    | | (ipucu: 3'un kati)   | |  2 itm_shield ^ v x |
|    |                  |                  | | Terfi 1 [trp_knight_1_2] | +----------------------+ |  3 itm_boots  ^ v x |
|    |                  |                  | | Terfi 2 [0 - yok v]      | | SILAH YETKINLIKLERI  | |  ...                |
|    |                  |                  | | Fraksiyon [fac_kingdom_1]| | Tek el[140] Iki el[120]| |  [+ Esya Ekle]      |
|    |                  |                  | +--------------------------+ +----------------------+ |  (arama + tur cipleri|
|    |                  |                  | +------------------------------------------------+ |  |   + esya karti)    |
|    |                  |                  | | BECERILER 6x7 = 42 (24 adli + 18 ayrilmis >)  | |  |                    | |
|    |                  |                  | | [Ticaret 0][Liderlik 0][Esir Yon. 1][...]     | |  [>> Iliskiler]     |
|    |                  |                  | +------------------------------------------------+ |  Bu birikimi kim    |
|    |                  |                  | | BAYRAKLAR & GARANTI  (kutular; tutarlilik uy.)| |  kullaniyor, terfi  | |
|    |                  |                  +----------------------------------------------------+ |  agaci, karsilastir | |
|    |                  | ----------------------------------------------------------------------------------- |  (S09)               |
|    |                  | KAYNAK ONIZLEME  troops.uw:41  [Kalitim: swadian_knight]  [Yazilanlar (3)]         |                      |
|    |                  |  new troop knight_1 like swadian_knight { +level 26 ~skills +inventory }            |                      |
|    |                  |  -> Kaydet yalniz 3 farki .uw'ye isler   [Derle ve Oyna >]                         |                      |
+----+------------------+----------------------------------------------------------------+---------------------+
```

- **Yerleşim kararı:** Sol kayıt listesi + orta form **merkezdedir** (birlikte `birlik_esya.md:157-187`'deki 3 sütunlu kroki merkeze sıkıştırılmaz); Bayraklar & Garanti formun alt kartıdır; **Envanter, 3B ve İlişkiler sağ inspector sekmeleridir**. Eski `character`'ın 646 satırlık 3B önizlemesi ve `tables`'ın formu bu düzene taşınır. Dar ekranda inspector kapanır (Envanter sekmesi tam genişlik çekmece olur). Envanterde "Eşya Ekle" paleti `cmdk` tabanlı aranabilir seçicidir; 64 yuva (sahibinin ekran görüntüsüne dayanan sayı, `birlik_esya.md:24,263`) 1 tabanlı listelenir.
- **Sekmeler:** **Birlikler · Eşyalar · Parti Şablonları · Partiler · Fraksiyonlar · Beceriler · 27 Tablo (ham)** (`birlik_esya.md:137`). "27 Tablo (ham)" bugünkü `tables` davranışının eksiksiz devamıdır: 27 şema, `bits`/`flags` ham düzenleme, "Tümü / Yazılanlar" geçişi (`tables/index.tsx:417-418,511,786-802`), taslak/çıkış koruyucusu (`:266-296`), decompile salt-okuma (`:330,645-657`; `birlik_esya.md:99-101`). Hiçbir tablo erişimden düşmez (`birlik_esya.md:215`).

**Olgun araçtan alınan özellik listesi:**

| Kaynak | Özellik / iş akışı | Studio karşılığı (hedef) |
|---|---|---|
| Morgh's Editor v1.40 (Nexus 1798, kapalı; yalnız davranış) | 5 editör: Troop, Item, Faction, Parties, Party Templates (`birlik_esya.md:13,15,105`); tek ekranda kategori→kayıt→detay, "tüm özellikler + bayraklar" | 6 varlık sekmesi + 27 Tablo (ham); Birlik/Eşya/Parti/Fraksiyon/Beceri özel formları |
| Morgh Troop Editor | ID, ad, çoğul ad; 2 terfi yolu (`0. no upgrade`); fraksiyon; INT/STR/AGI/CHA + seviye; 7 silah yetkinliği; beceri menüsü; bayraklar; garanti; envanter (filtreli "Available Items", ekle/sil/yukarı-aşağı); yüz kodu 1–2; Update + Save changes | Birlikler sekmesi + sağ 3B/Envanter/İlişkiler; "Kaydet" seçili kaydı yazar, `Ctrl+Shift+S` tüm kirli taslaklar (onaylı) — öneri (`birlik_esya.md:45-66,137-153`) |
| Morgh Item Editor | tür, bayraklar, yetenekler (capabilities), modifier'lar, değer, istatistikler, mesh combo ekle/sil/adlandır, satıldığı fraksiyonlar, trigger'lar | Eşyalar sekmesi; mesh seçici + 3B önizleme; `sold_in` çipleri; trigger kod önizleme + "Kodu Aç" (`birlik_esya.md:70-82,151`) |
| Morgh Parti/Fraksiyon | Partiler: X/Y, bayrak, ikon maskesi, hedef parti; Parti Şablonu: üyeler (birlik+sayı), loot; Fraksiyon: renk, ilişkiler | Partiler/Parti Şablonları/Fraksiyonlar özel formları; `stacks` üye listesi, renk seçici, ilişki çiftleri (`birlik_esya.md:88-91,153`) |
| Morgh Copy functions / toplu kopyalama (Fandom, forum #3) | fraksiyon, stat, yetkinlik, beceri, eşya, bayrak, yüz; bir→çok birlik | S09: çoklu seçim + "Kopyala/Yapıştır", "Şu alanı seçili kayıtlara uygula" (`birlik_esya.md:16,63,240`) |
| Butter Troops Editor (ModDB, kapalı) | History + geri al; otomatik yedek + kayıt sonrası okunabilirlik doğrulaması; bir eşyayı tüm birliklerde değiştir/sil; OpenBRF model önizleme | Geri al/yinele (S28 global komut yığını; oturum içi taslak); otomatik yedek + doğrulama kayıt yolunda; "tüm birliklerde değiştir" ters referans listesinden P1; 3B önizleme (`birlik_esya.md:20,82,241,243`) |
| UW artıları | `.uw`'ye cerrahi yazım (yorum/işleyici korunur), `like` Native kopyası ve kalıtım "yazılan/kalıtım" ayrımı, çakışma/kilit öncesi uyarı, atomik yazma + TOCTOU, Türkçe alan etiketleri, "Kaydet → Derle → Oyna" | Kaynak önizleme/fark şeridi; `like` seçici; kaydetmeden önce kırık referans/çift id/disk değişimi uyarısı; `Derle ve Oyna` düğmesi (`birlik_esya.md:184-187,209-216`) |

**Kısayollar (Kayıt bağlamı):** `Ctrl+S` seçili kaydı kaydet · `Ctrl+Shift+S` tüm kirli taslakları kaydet · `Ctrl+N` şablondan yeni kayıt (`like`) · `Ctrl+D` çoğalt · `Del` sil (onaylı, yalnız UW projesinde) · `Ctrl+F` liste aramasına odak · `Alt+↑/↓` envanter/üye satırı taşı · `Ctrl+Enter` seçili eşyayı envantere ekle · `Ctrl+←/→` varlık sekmeleri · `Ctrl+Z`/`Ctrl+Shift+Z` taslak geri/yinele · `F5` yenile · `Enter` kaydı aç (`birlik_esya.md:192-207`). Çakışma kuralı §7.3.

**Geçiş planı (eski kullanıcı ne görür):**

| Eski yol | Yeni davranış |
|---|---|
| `Mod > Tablo Editörü` / palette "Tablolar" | **Kayıt Atölyesi** açılır; seçtiği tablo korunursa ilgili tipli sekme (ör. `troops` → Birlikler), değilse **27 Tablo (ham)** ve aynı tablo filtresi seçili gelir. Ham alanlar, `bits`/`flags`, "Tümü/Yazılanlar", taslak ve kapatma guard'ı aynen çalışır. |
| `Mod > Karakter Stüdyosu` | **Kayıt Atölyesi > Birlikler** açılır, eski seçim varsa `params.id` ile taşınır; 3B önizleme sağ inspector "3B" sekmesindedir. Eski "Tabloda Düzenle" düğmesi kalkar çünkü form aynı ekrandadır. Kaydettikten sonra 3B'nin bayat kalması sorunu ortadan kalkar (ortak kayıt state'i). |
| `Mod > Forge` | **Kayıt Atölyesi** açılır (kayıt arama/özet + 27 Tablo ham; metin alanı düzenleme kanonik `table_save_record_fields` yolundan). Salt-okur inceleme için **Decompile** korunur. Forge'un yanlış "salt-okur v1" başlığı ve kopya `TABLE_INFO`'su emekliye ayrılır (`genel_yapi.md:63,145`). |
| Eski yerleşimde `tables`/`character`/`forge` paneli | `records` kind'ına eşlenir; kayıtlı sekme/parametre yoksa Birlikler açılır ve "Kayıt Atölyesi'nde açıldı" bildirimi gösterilir. |

**Veri güvenliği:** İlk aşamada yeni kayıt oluşturma/silme/`like` önizleme UI'ı gelene kadar (S05/S06) form yalnız var olan kayıtları günceller; kırık referans/çift id uyarıları Kaydet'ten önce gösterilir (sunucu reddi hâlâ son kapıdır, `birlik_esya.md:213`). `character` kaldırılmadan önce `forge`/`character` tüm giriş noktaları envanteri çıkarılır (`genel_yapi.md:258`).

---

### 5.2 Hikâye Atölyesi (`story`) — diyalog + menü + akış

**Amaç ve gerçek durum:** Bugün `dialog` (970 satır) `uw graph --project --json` (`graphFlowJson`) üzerinde xyflow grafı çizer; yalnız mevcut `talk`/`reply` satırının metnini `talkLineSave` ile değiştirir; düğüm/seçenek ekle-sil-sırala, `next_topic`, koşul, sonuç bloğu, menü seçeneği düzenleme yoktur (`genel_yapi.md:59,227`). `flow` (1.887 satır) ayrı bir xyflow grafıdır, decompile verisinden `flowFromMod` ile beslenir, katmanlı yerleşim/küme kartları/odak modu ve düğümden Decompile bloğuna atlama sunar; `.uw` projesinde doğrudan çalışmaz (`genel_yapi.md:62,144`). Menü yazma bugün hiç yoktur (`genel_yapi.md:16,227`).

**ASCII kroki (Akış profili):**

```text
+----+------------------+----------------------------------------------------------------+---------------------+
| A  | DOSYALAR         | HIKAYE ATOLYESI                                                 | INSPECTOR            |
| K  | v features       | [Diyalog] [Menu] [Betik/Sahne]   37 dugum  2 uyari  [Ara: ........]| [Dugum/Secenek] [Onizleme] |
| T  |   sohbet.uw      | ----------------------------------------------------------------------------------- |
| I  |   menu.uw        | +--- Katman / kume seridi (flow'un ozellikleri korunur) ---------+ |  Konusan  [actor v] |
| V  |                  | | [Konusan: Tumu v] [Baslangic durumu: Tumu v]  [Odak modu]     | |  Konu     [topic...] |
| I  |                  | +----------------------------------------------------------------+ |  Metin    [........] |
| T  |                  |                                                                    | |  Sonraki  [next_topic]|
| E  |                  |        +----------------+        +----------------+            | |  Kosul    [when ...] |
| 44 |                  |        | dlga_...       |------->| dlga_...       |            | |  Sonuc    [jump/call]|
| px |                  |        | "Konusan: ..." |        | "Konusan: ..." |            | |  repeat_for_* [ ]   |
|    |                  |        | [metal] [kosul]|        | [sonuc]        |            | |  [ ] auto_proceed   |
|    |                  |        +----------------+        +----------------+            | |  [Kaydet] [Kaynakta ac]|
|    |                  |             |                                                      | |  ----                |
|    |                  |             v              [mini harita]  [+] [-]                | |  UYARILAR (2)       |
|    |                  |        +----------------+                                          | |  - erisilemeyen dugum|
|    |                  |        | menu          |  [Menu] -> secenekler, arka plan resmi  | |  - bos konusan     |
|    |                  |        +----------------+  [Betik/Sahne] -> betik/sahne dugumleri| |                     |
|    |                  | ----------------------------------------------------------------------------------- |  Oyun ici onizleme  |
|    |                  | KAYNAK: sohbet.uw:12-28   |  [Kaydet ve Kontrol Et]  [Derle ve Oyna >]                 |  (S10: metin kutusu) |
+----+------------------+----------------------------------------------------------------+---------------------+
```

- **Yerleşim kararı:** Merkez = tek xyflow tuvali (sekmeler: **Diyalog · Menü · Betik/Sahne**, `genel_yapi.md:144`); sol dikey grafik araçları (seç, kaydır, ekle, bağla) + katman/küme şeridi; sağ inspector = seçili düğüm/kenarın **Düzenleme formu** + **Önizleme** sekmesi (oyun içi görünüm taklidi S10'un kapsamıdır). Sol kenar çubuğu Explorer olarak kalır.
- **Tek graf motoru, tek veri kaynağı:** Sekmeler aynı `@xyflow/react` bileşenini kullanır (`genel_yapi.md:144`); veri UW projesinde `uw graph --project --json` (`graphFlowJson`), decompile/compiled çalışma alanında **salt-okur** `flowFromMod`'dur (eski Flow davranışı), `menu` sekmesinde okuma + oyun içi önizleme. Yazma yalnız UW projesinde, atomik dosya yazımı + `uw check` doğrulaması + oyunda diyalog/menü denemesi (CHECKUP) ile açılır (`genel_yapi.md:227,256`). `flowDemo` örnek verisi korunur (`genel_yapi.md:62`).
- **Graf özellikleri (eski `flow`'dan korunur):** katmanlı otomatik yerleşim, küme kartları, odak modu, mini harita, zoom/fit, düğümden kaynağa git; "Düğüm→Decompile blok" bağlantısı inspector'daki **"Kaynakta aç"** düğmesi olur (Decompile'da ilgili bloğu seçerek açar, `genel_yapi.md:144`). `dialog`'un `readTextFile` ile satır bağlamı okuma davranışı kaynak şeridine taşınır (`genel_yapi.md:59`).
- **Menü (yeni yazma — S10/S11):** menü seçenekleri, koşul (`when`), sonuç (jump/call), arka plan resmi; başlangıç durumları (`start`, `member_chat`, `party_relieved`, `enemy_defeated`, `prisoner_liberated`, `event_triggered`), bayraklar (`plyr`, `other(troop)`, `auto_proceed`, `repeat_for_factions/parties/troops/100/1000`), `close_window` bitişi, `next_topic` ve `talk`/`reply` satırları (`genel_yapi.md:113`). Native diyaloglarının içine kanca ekleme S10'un kapsamındadır.

**Olgun araçtan alınan özellik listesi:**

| Kaynak | Özellik / veri | Not / doğrulama |
|---|---|---|
| M&B Modding Wiki — Conversation (<https://mbmodwiki.github.io/Conversation>, Public Domain sayfa; `genel_yapi.md:113`) | `module_dialogs.py` demeti: `[actor\|plyr, "topic", [(koşul…)], "metin", "next_topic", [(sonuç…)], …]`; başlangıç durumları `start`, `member_chat`, `party_relieved`, `enemy_defeated`, `prisoner_liberated`, `event_triggered`; bayraklar `plyr`, `other(troop)`, `auto_proceed`, `repeat_for_factions/parties/troops/100/1000`; koşul ve sonuç blokları; `close_window` | Diyalog/menü editörünün **veri modeli** bu olmalı; bugün Studio yalnız "metin" hücresini düzenliyor (`genel_yapi.md:113`) |
| M&B Modding Wiki — module_menus veri modeli (menü seçenekleri, arka plan resmi) | Menü kaydı seçenek + koşul + sonuç + arka plan resmi | Menü yazma bugün yok (`genel_yapi.md:136,144`); alan eşlemesi S10'da kit şemasından doğrulanır (`kit-meta/records/*.toml`); bu belgede ayrıntı iddia edilmez |
| Mevcut `flow` paneli (Studio içi taban) | Katmanlı yerleşim, küme kartları, odak modu, düğüm→Decompile blok, `flowDemo` | `genel_yapi.md:62` |
| `@xyflow/react` araştırması (MIT) | AST/IR ile kayıpsız çift yönlü senkron, alt akış, mini-map, klavye erişilebilirliği | `ozet_studio_varlik.md:32` |
| Warband Presentation Studio (ModDB, kapalı/lisanssız; yalnız özellik/UX ölçüsü) | 3B asker, Design/Play modu, kesme noktası/adımlama (deneysel); diyalog/menü için **henüz yol haritası vaadi** | Lisans yok, deneysel, bizim tarafımızdan oyunda doğrulanmadı (`genel_yapi.md:107,275`). Diyalog/menü için ölçü **alınmaz**; yalnız genel IDE/önizleme fikri |
| Görsel diyalog/menü editörü arama sonucu | Warband için doğrulanmış başka görsel editör **bulunamadı** | Yokluğun kanıtı değil; tarama sınırı (`genel_yapi.md:114,277`). Bu yüzden "olgun araç paritesi" için veri modeli + mevcut Flow tabanı esas alınır |

**Geçiş planı (eski kullanıcı ne görür):**

| Eski yol | Yeni davranış |
|---|---|
| `Mod > Diyalog Grafı` / palette "Diyalog" | **Hikâye Atölyesi > Diyalog** açılır; aynı `graphFlowJson` verisi ve xyflow etkileşimi. Mevcut satır metni düzenleme (`talkLineSave`) inspector'daki Metin kutusu + Kaydet ile aynı backend'e gider/generalize edilir; bu geçişte veri kaybı yoktur. Bağlam `params.nodeId` ile taşınır. |
| `Mod > Menü Akışı (Flow)` | **Hikâye Atölyesi > Menü** açılır; UW projesinde menü grafı, decompile/compiled çalışma alanında eski `flowFromMod` salt-okur graf aynı katman/küme/odak özellikleriyle. "Düğüm→Decompile blok" artık inspector'da **Kaynakta aç**. Eski `flow` kind'ı emekli olur. |
| Eski yerleşimde `dialog`/`flow` paneli | `story` kind'ına eşlenir (`tab: "diyalog"` / `"menu"`), bildirim gösterilir. |
| Yazma açıldığında (S11) | Kaydet → dosyaya atomik yazım + `uw check`; hata varsa dosya değişmez; konsol satırı ve gezgin tazelenir. Eski kullanıcı ilk kez düğüm/seçenek/koşul/sonuç düzenleyebilir; oyunda diyalog denemesi CHECKUP'a yazılır (kural 5). |

---

### 5.3 Varlık Atölyesi (`assets`) — model3d + assets + audit + photo

**Amaç ve gerçek durum:** Bugün dört ayrı, birbirini tanımayan yüzey var (`genel_yapi.md:52,54,65,67,147`; `varlik.md:138-169`): `assets` (788 satır) düz dosya kartı listesi; `model3d` (1.214 satır) tek `.brf` içinde tek mesh'in taban karesini çizer; `audit` (438 satır) ayrı panelde eksik mesh/doku/ses kontrolü (`BRF_SCAN_CAP=200`); `photo` (3.434 satır) `PHOTO_PANEL_HIDDEN=true` ile erişilemez, `assets`/`explorer` resme tıklayınca yalnız konsola "şimdilik gizli" satırı düşer (`genel_yapi.md:14,67,226`). BRF yazma yoktur, DDS yalnız BC1 yazılır (`varlik.md:51,80`; `ozet_studio_varlik.md:10-11`).

**ASCII kroki (Varlık profili):**

```text
+----+------------------+----------------------------------------------------------------+---------------------+
| A  | DOSYALAR         | VARLIK ATOLYESI                                                 | INSPECTOR            |
| K  | v Resource       | [Katalog/3B] [Doku] [Materyal] [Iskelet] [Carpisma] [Ses] [Tani] [Aktar] | [Data] [View]       |
| T  |   sword.brf      | [Ara: nesne / doku / kayit...]   modul: my_mod/module.ini  [Dogrula] |  Ad: sword_mesh      |
| I  |   shield.brf     | ----------------------------------------------------------------------------------- |  Bayrak: 0x20000     |
| V  | v Textures       | KATALOG (modul.ini sirasi)     |  GORUNTULEYICI (3B)                     |  Materyal: sword_mat |
| I  |   sword.dds      | v Resource/                    |  +---------------------------------+    |  Doku yuvalari       |
| T  | v Sounds         |   v weapons                    |  |                                 |    |   diffuseA [x][>]   |
| E  |                  |     mesh  lod0 (kull.)         |  |   three.js viewport             |    |   bump     [ ]      |
| 44 |                  |     mesh  lod1 (kull.)         |  |   Orbit + WASD; doku / tel kafes |    |   specular [ ]      |
| px |                  |     mat   sword_mat            |  |   normaller / anim / X-ray      |    |  Istatistik          |
|    |                  |     tex   sword.dds (kull.)    |  +---------------------------------+    |   ucgen/kose/bbox    |
|    |                  | v bodies/  v skeletons/        |  [<] [>]  kare 12/40  [play/duraklat]   |  Kullananlar (Used-by)|
|    |                  | v anims/                       |  ---- alt serit: Doku | Ses ----       |   3 kayit -> Kayitta |
|    |                  | > Used by  (kullanim zinciri)  |  [kucuk resim] 1024x1024 DXT1 mip 10   |  ac (Kayit Atolyesi) |
|    |                  | Filtreler: [x] kullanilmiyor   |  [Duzenle] [Disarida ac]                |  Uyarilar (2)        |
|    |                  |            [x] eksik           |                                         |  [!] eksik doku      |
|    |                  |            [x] bozuk           |                                         |  [Kaydet: henuz yok] |
|    |                  |                                |                                         |  (S21 BRF yazici)    |
+----+------------------+----------------------------------------------------------------+---------------------+
```

- **Yerleşim kararı:** Varlık Atölyesi merkezde **sol katalog ağacı (240–280px) + orta görüntüleyici** olur; üstte görüntüleyici mod sekmeleri: **3B · Doku · Materyal · İskelet · Çarpışma · Ses · Tanılama · Aktar** (varlik.md'nin 9 sekmesindeki "Gezgin" katalog sütunudur; tam liste `varlik.md:188-200`). Sağ inspector = OpenBRF'in **Data/View** sekmesi karşılığı: seçili nesnenin alanları, malzeme/doku yuvaları, kullanım sayısı, uyarılar ve "Kayıtta aç" (`varlik.md:193,265`). Seçili doku/ses için bağlamsal şerit (küçük resim + çözünürlük/biçim/mip/boyut/Düzenle veya dalga formu + oynatıcı) görüntüleyicinin altındadır (`varlik.md:281-284`).
- **Doku düzenleme (photo gömme):** **Doku** sekmesinde bir doku seçilip **Düzenle** denince mevcut fabric tabanlı `photo` tuvali merkezin tamamını kaplar; üstte bağlam şeridi: "`<ad>.dds` · malzeme `<M>` · yuva `diffuseA` — [3B'ye dön] [DDS olarak kaydet ▾]"; Photocraft dış penceresi ayrı düğme kalır (`varlik.md:180,239-245,288-290`). Kaydetten sonra 3B önizleme tazelenir (bugün `model3d` yalnız `detail`/`sceneReady`/`flipUvV` değişince dokuyu yeniden yükler, `varlik.md:152-154`). DDS biçim seçimi (DXT1/DXT3/DXT5/BC5/sıkıştırılmamış + mip) S24'e bağlıdır (`ozet_studio_varlik.md:11`; `varlik.md:304`). `PHOTO_PANEL_HIDDEN`, ayrı `workMode === "photo"` tam ekran kipi ve `stripHiddenPhotoPanels` özel temizliği emekli olur; `assets`/`explorer` resim tıklamaları **Varlık > Doku > Düzenle/Önizle** açar (ölü konsol satırı kalkar, `genel_yapi.md:14,226`).

**Olgun araçtan alınan özellik listesi (OpenBRF — GPL-2.0, yalnız davranış referansı; `varlik.md:14-19,27-36,48-73,202-255`):**

| Alan | OpenBRF / olgun araç özelliği | Bizde hedef / not |
|---|---|---|
| Modül yönetimi | `module.ini` hızlı tarama; tüm BRF'lerin + txt kullanımlarının belleğe alınması; `reference.brf` | Katalog ağacı `module.ini` sırasıyla; ortak referans grafiği (P0) |
| Gezinme | "Used-by" alt menüsü (txt kullanımları dahil), Ctrl+sol/sağ zincir zıplama, Search, txt taraması | Inspector "Kullananlar" + Ctrl+sol/sağ/Alt+ok zincir; arama tüm alanlarda |
| 3B görüntüleme | Tüm nesneler (mesh, collision, skeleton, anim, texture/material) 3B'de; çoklu seçim, yan yana/birleşik karşılaştırma (M); Texture/Bump/Spec/Transp/WireFrame/Lighting/Vertex Color/Skinning Color kipleri; referans deri (Space) | 3B sekmesi; S26 OpenBRF paritesi (çoklu seçim, yan yana, tel kafes, normaller, kemikler, animasyon) |
| Data/View | Sağ denetçide Data + View sekmeleri, tüm öznitelikler, doğrudan bayrak düzenleme, çoklu malzeme/mesh düzenleme | Sağ inspector [Data][View] |
| Doku denetimi | "Texture data": çözünürlük, mipmap, sıkıştırma, disk boyutu, konum; RGB/Alfa kanal görünümü; mip seçici; "Show unreferenced DDS"; eksik dokuda damalı doku + mini tanı ("hangi yollar arandı") | Doku sekmesi galeri + kanal/mip/piksel + DDS başlık raporu; Tanılama'da kullanılmayan/eksik doku |
| Malzeme/gölgelendirici | 5 doku yuvası (diffuseA/B, bump, environ, specular), katsayı/renk, shader/teknik/opsiyon; düzenleme | Materyal sekmesi + malzeme formu (P0-6); otomatik tamamlama doku adları |
| Doğrulama | "Verify-module": eksik doku, bilinmeyen malzeme, çift item, `module.ini` sıra hatası; kullanılmayan nesne | Tanılama sekmesi; `audit`'in mesh/doku/ses kontrolü + `module.ini` taraması; satıra tıkla → ilgili sekmeye/kayda zıpla |
| İskelet/animasyon | İskelet ağacı, animasyon oynatıcı/zaman çizelgesi, ağırlık denetimi, referans skin | S22 veri modeli sonrası İskelet sekmesi (P1) |
| Çarpışma | Body ağacı (composite/sphere/capsule/face/manifold), X-ray, primitif düzenleme, OBJ içe/dışa | S22/S26 sonrası Çarpışma sekmesi (P1) |
| İçe/dışa aktarma | OBJ, PLY, DXF, DAE, OFF, SMD, MD3, MA; collision OBJ; sürükle-bırak; `--dump` CLI | Aktar sekmesi (P1; Blender dış süreç köprüsü) |
| Kısayollar | `F` odak, WASD gezinme, `G/T/N` tel kafes/doku/normaller, `M` karşılaştır, `Space` referans gizle, `Ctrl+T` doku kanalı, `Ctrl+Sol/Sağ` gezinme çubuğu, `P`/`,` `.` animasyon, `L` LOD, `Ctrl+S` kaydet, `Ctrl+Z/Y`, `Ctrl+C/V/X`, `Ctrl+1..9` sekmeler | §7 tablosunda Varlık bağlamı olarak listelenir |
| Fotoğraf/fabric (mevcut panel) | Katmanlar, fırça, şekil, metin, taşı/ölçekle/döndür, opaklık, 6 filtre, geri al/yinele, kırp, döndür/çevir, silgi, damla; PNG/DDS BC1 kaydetme | Doku > Düzenle tam yüzeyi; DDS hattı S24 ile DXT3/DXT5/BC5/sıkıştırılmamış + mip seçimi (`varlik.md:80,84`; `ozet_studio_varlik.md:11`) |

> Derin OpenBRF özellik matrisi, P0-1…P0-6 eksikleri ve ayrıntılı tasarım S23 `VARLIK_ATOLYESI.md` ve `varlik.md` §4–§5'tedir; bu belge yerleşim ve göç kararını bağlar.

**Geçiş planı (eski kullanıcı ne görür):**

| Eski yol | Yeni davranış |
|---|---|
| `Mod > Varlık Tarayıcı` / "Varlıklar" | **Varlık Atölyesi** açılır; katalog ağacı + arama. Model dosyasına tıklama 3B sekmesine, dokuyaya tıklama Doku sekmesi/önizlemeye gider. `.obj/.gltf` gruplaması korunur ama açılamıyorsa kart açıkça "yalnız .brf" der (bugünkü yanıltıcı gruplama `varlik.md:66` düzeltilir). |
| `Mod > 3B Model (BRF)` | **Varlık Atölyesi > 3B** açılır, aynı `.brf` ve `mesh` seçili gelir (`params.path`, `mesh`). Eski `flipUvV`, "Bilgi" çekmecesi, LOD gizleme davranışları korunur; salt-okur uyarısı BRF yazıcı (S21) gelene kadar geçerlidir. |
| `Mod > Varlık Denetimi` | **Varlık Atölyesi > Tanılama** açılır; sonuç satırına tıklama ilgili doku/mesh/kayda zıplar. |
| Gizli `photo` / "Fotoğraf tezgâhında aç" | **Varlık Atölyesi > Doku > Düzenle** açılır; bağlam (doku yolu + malzeme + yuva) taşınır. Bugünkü ölü resim tıklamaları çalışır hale gelir. Eski `PHOTO_PANEL_HIDDEN` dalı kaldırılır. |
| Eski yerleşimde `model3d`/`audit`/`photo` | `assets` kind'ına ilgili `tab` ile eşlenir; tanınmayan `photo` paneli `assets` > Doku'ya çevrilir. |

---

### 5.4 Harita Atölyesi (`map`) — harita + sahne/prop (+ SCO sınırı)

**Amaç ve gerçek durum:** `map` (5.414 satır, 4 dosya) en olgun modlama panelidir: gerçek `map.txt` 2B hillshade + 3B mesh görüntüsü, parti seçme/sürükleme/kaydetme, Native "Projede Ez" (`override party`), `new party` ekleme/silme, bölge/rota çizimi (`.uw-studio/map_zones.json` + `std.geo` UW üretimi), 4 sekmeli `PartyInspectorCard` (`genel_yapi.md:64`; `harita.md:7-13,86-96`). Eksikler: arazi düzenleme yok (`map.txt` salt okuma), parti döndürme (`direction` okunmuyor/yazılmıyor), 3B'de taşıma yok, haritada gerçek `map_icon` görseli yok, mini harita/undo yok, `main.uw` panel açılışında otomatik değişebiliyor (`harita.md:7-13,108-138`). `sceneprop` (409 satır) salt-okur `scene_props`/`scenes` listesi + `.sco` **ad listesi**; `.sco` içeriği hiç çözülmez (`genel_yapi.md:71`; `sahne.md:12-16`). "Tabloda Düzenle" bağlam taşımıyor (`sahne.md:129`).

**ASCII kroki (Harita profili — Arazi & Yerleşim):**

```text
+----+------------------+----------------------------------------------------------------+---------------------+
| A  | DOSYALAR         | HARITA ATOLYESI   [Arazi & Yerlesim] [Sahneler & Proplar (.sco)]| INSPECTOR            |
| K  | v features       | ----------------------------------------------------------------------------------- | [Katmanlar] [Ozellikler] |
| T  |   harita.uw      | [Kalradya > map.txt]  [Ara: sehir, parti, bolge...]  [2B | 3B]   |  v Arazi             |
| I  | v assets/map     |       48 Native - 12 proje - 3 bolge   [Kaydet (3) Ctrl+S] [Geri Al][Yinele]|    [x] Yukseklik    |
| V  |                  | ----------------------------------------------------------------------------------- |    [x] Doku+Varyant |
| I  |                  | ARAÇ  | Gorunum seridi: [Tel kafes W][Karisim F4][Su kilidi F3][Agac F12]        |  v Su / Deniz        |
| T  |                  |  V Sec| +------------------------------------------------------------------+     |  v Bolge/Rotalar    |
| E  |                  |  H Yuk| |                                                                  |     |  v Proje Yerlesim   |
| 44 |                  |  T Dk | |                2B / 3B ANA SAHNE (map.txt)                       |     |  v Kalradya (Native) |
| px |                  |  F Dld| |      Orbit/pan/zoom - firca - secim - surukle                   |     |    [x] Sehirler     |
|    |                  |  S Yms| |                            +--------------------------+      |     |    [x] Kaleler     |
|    |                  |  N Yer| |                            | MINI HARITA [Space]      |      |     |    [x] Koyler      |
|    |                  |  P Pol| |                            | dokulu/dokusuz kucuk..  |      |     |  v Izgara/Sinir     |
|    |                  |  C Daire|                          +--------------------------+      |     |  v Ice Aktarilan   |
|    |                  |  R Rota|                                                                  |     |                     |
|    |                  |        +------------------------------------------------------------------+     |  SECILI: trp_...    |
|    |                  | FIRCA: Boyut [----o----] 45  Hassasiyet [--o-----] 0.35  Mod [Yukselt/Incel v]|  Ad / Krallik / X-Y |
|    |                  | X 12.40  Y -45.60  Z 3.82 | Yuzey: Cayir (3) | Hedef: proje/map.txt    |  [PartyInspector 4 sekme]|
|    |                  |        20.791 kose - 41.387 ucgen | [Ice Al] [Disa Ver] [UW Uret] |  [Ez ve Tasi] [Sil] |
+----+------------------+----------------------------------------------------------------+---------------------+
```

**Sahneler & Proplar sekmesi (aynı atölye, ikinci çalışma yüzeyi — kısa kroki):**

```text
+----+------------------+----------------------------------------------------------------+---------------------+
|    | DOSYALAR         | HARITA ATOLYESI   [Arazi & Yerlesim] [* Sahneler & Proplar]    | INSPECTOR            |
|    |                  | [Sahneler (n)] [Proplar (n)] [.sco Dosyalari (n)]  [Ara: ........]| [Kayit Ozeti]        |
|    |                  | ----------------------------------------------------------------------------------- |  scn_... new / like  |
|    |                  | v j5_yard  new  - .sco v4 - 12 nesne - AI var - 3 zemin katmani  |  terrain_code / bayr.|
|    |                  |   (dosya yoksa: "kayit var, dosya yok - derleme hata verir")    |  mesh_name / body    |
|    |                  | > spr_...  mesh: ...  bayraklar: ...                            |  water_level, sinirlar|
|    |                  |   .sco: assets/scenes/j5_yard.sco  [Sahneyi 3B Ac] (S19)       |  passage/chest liste |
|    |                  |   [Kodu Ac] [Tabloda Duzenle -> Kayit Atolyesi, baglamli]      |  [Kayit Atolyesinde Ac]|
|    |                  |   [Oyunda Dene (Edit Mode) - Ctrl+E kilavuzu]                  |  (truncated uyarisi) |
+----+------------------+----------------------------------------------------------------+---------------------+
```

- **Yerleşim kararı:** Üstte iki atölye sekmesi: **Arazi & Yerleşim** (mevcut `map`) ve **Sahneler & Proplar** (eski `sceneprop`). `Arazi & Yerleşim` içinde sol dikey araç çubuğu (40–44px), orta 2B/3B tuval, sağ inspector sekmeleri **Katmanlar** (eski `MapLayersPanel`) ve **Özellikler** (eski `PartyInspectorCard` + bölge analitiği). Alt durum çubuğu fırça, X/Y/Z, hedef dosya (`source_path` artık görünür), köşe/yüz sayaçları. `Sahneler & Proplar` içinde sol kaynak listesi (Sahneler/Proplar/`.sco`), orta seçili sahne/prop özeti + (S19 SCO 3B editörü gelince) 3B sahne görüntüleyici; "Tabloda Düzenle" bağlamı `{ table, file, mode, kind, id }` ile Kayıt Atölyesi'ni açar (`harita.md:225-256`; `sahne.md:197-237`).
- **Sahne/SCO sınırı:** S18 (`.sco` biçim araştırması) ve S19 (Sahne Atölyesi tasarımı) onaylanırsa Studio'nun tam 3B SCO editörü (nesneler, zemin dokusu/rengi/yükseltme, AI mesh, hava önizleme, terrain code, yedekli atomik kayıt, Edit Mode köprüsü) **aynı atölye çatısı altında** "Sahneler & Proplar" sekmesindeki bir sahnenin düzenleme belgesi olarak açılır; ayrı bir üst düzey nav öğesi açılmaz. Tasarım kararı sahibinin onayına sunulur (§11-3). Bugünkü gerçek: `.sco` salt ad listesi + "oyunda dene" yönlendirmesi (`sahne.md:153-156,170`).
- **Arazi düzenleme:** TME paritesi (yükseklik fırçası, doku boyama, doldurma, statik su, blending, tel kafes, mini harita, geri al) S14 tasarımının ve S15/S16 yapımının konusudur; bu belge yerleşimi bağlar. `map.txt` yazımı S16'da önce bayt-bayt gidiş-dönüş testi ve `harita.md:208-217`'deki güvenlik sözleşmesiyle yapılır.

**Olgun araçtan alınan özellik listesi:**

| Kaynak | Özellik | Studio hedefi / not |
|---|---|---|
| Thorgrim's Map Editor (TME; kapalı, eski; yalnız davranış; `harita.md:21-27,40-60`) | 7 mod: Height (3 tip), Terrain (1–9 doku boyama), Terrain Fill, Selection (kasaba/spawn taşı, ad, ikon, sınır düzlemleri), Vertex, Smooth, Face Edit; fırça boyutu (+/-), hassasiyet (Shift+/-), 30 boy; seviye tavanı F5–F7; tel kafes W, sınır B, blending F4, ağaç F12, gölgeleme P, statik su F3, kasaba gizle T; mini harita (4 boy, 2 mod, Space); Ctrl-Z/Ctrl-Shift-Z (`MaxUndos=10`); heightmap BMP / `-c.bmp` / OBJ içe-dışa; boş şablon; Ctrl-F/Ctrl-S/Ctrl-T; `ForestWarning` >4990 | Yerleşim ve kısayol tabanı; P0: kayıpsız `map.txt` yazıcı + yükseklik/doku/statik su + döndürme + 3B taşıma + mini harita + yedek/undo; P1: vertex/face, BMP/OBJ, gerçek doku/blending, sınır/`module.ini`, kısayol özelleştirme; P2: prosedürel harita (`harita.md:317-341`) |
| cartographer (Swyter; lisanssız → kod alınamaz; `harita.md:30,64`) | 3B görüntüleme, sağ tık seç, `G` taşı, `R` döndür, `F5` `map.txt` kaydet, `F7/F8` OBJ içe/dışa, `F9/F10` partileri kaydet/yükle, `Tab` faceted/smooth, WSE2 `terrain + 256*variant`, `.OLD-…` yedeği | 3B taşıma, `direction` döndürme (`[` `]` + tutamaç; `R` rota aracı çakışması nedeniyle), `F5` kaydet, `F7/F8`, varyant desteği, `source_path` + `.OLD-` yedek/geri yükleme |
| Bloodpass (kapalı alpha; `harita.md:31,65`) | Yerleşim konum/yön/ad/ikon; temel kara/su boyama; 3 render modu; gölge/yerleşim/tel kafes gizle-göster | İkonun haritada gerçek görünmesi, gizle-göster katmanları |
| Oyun içi Edit Mode (`sahne.md:48-86`) | 6 sekme: Ground Texture Paint, Ground Color Paint, Edit AI Mesh (vertex/edge/face; Create Face/Weld/Connect/Fill/Subdivide/Remove), Ground Elevate (Up/Down/Smooth/Level; radius, sağ tık, orta tık temizle), Edit Objects (5 tür; `G/T/X/Y/Z/U/R/B`, varyasyon no, rastgele dönüş/ölçek, Pos/Scale sayısal), Edit Weather (yalnız önizleme); kısayollar WASD/C/E/H, `Space` ekle, listede çift tık odakla | S19 SCO editörü için ölçü; Edit Mode'un undo yok / yalnız çıkışta kayıt / gerçek filtre yok sınırları Studio'da aşılır (`sahne.md:84,165-176`) |
| `mab-tools` (Unlicense; `sahne.md:92`) | SCO v2–v4 sök/repack (`mab_sco_unpack.py`, `mab_sco_repack.py`, reindex, raise_height), `mab_sco_file.bt`, terrain şablonu | SCO çekirdeği için format şeması ve test oracle'ı (kod alınırsa atıf); S18/S19'un girdisi |
| Studio'nun özgün güçleri | Bölge poligon/daire/rota çizimi + JSON + `map_zones.uw` (`std.geo`), analitik, `new/override/delete party`, özel `map_icon`/`menu`/`scene` iskeletleri, `main.uw` import eşitleme | Korunur ve yeni atölyede öne çıkar (`harita.md:127-132,311-313`) |

**Geçiş planı (eski kullanıcı ne görür):**

| Eski yol | Yeni davranış |
|---|---|
| `Mod > Harita Editörü` | **Harita Atölyesi > Arazi & Yerleşim** açılır; varsayılan 2B görünüm ve mevcut araç kısayolları `V/N/P/C/R`, `Enter/Esc/Backspace` aynen kalır (`harita.md:89,278`). `MapLayersPanel` sağ inspector "Katmanlar" sekmesine, `PartyInspectorCard` "Özellikler" sekmesine taşınır; işlev ve 4 alt sekme (Genel/İkon/Menü/Sahne) korunur. |
| `Mod > Sahne / Prop` | **Harita Atölyesi > Sahneler & Proplar** açılır; eski Proplar/Sahneler/`.sco` listeleri sekmeler olarak aynı veriyi gösterir; `.sco` satırları artık tıklanabilir, sürüm/boyut/nesne sayısı ve `truncated` uyarısı görünür (`sahne.md:126-127,370`). |
| "Tabloda Düzenle" | **Kayıt Atölyesi** ilgili tablo/kayıt seçili açılır (bağlam taşınır). |
| Eski yerleşimde `sceneprop` | `map` kind'ına `{ tab: "sahneler" }` ile eşlenir; eski Harita paneli `{ tab: "arazi" }`. |
| Aşamalı yazma güvenliği | İlk aşamada mevcut yazma yolları korunur; `harita.md:208-217` sözleşmesi (yedek, TOCTOU, atomik, kaydet özeti, `main.uw`'nun açık eyleme alınması, bozuk JSON'u ezmeme) S15/S16 ile devreye girer; kullanıcı Kaydet'te yedek/özet diyaloğu görmeye başlar (kayıpsız, geri dönüşlü). |

---

### 5.5 Editör (`editor`) — VS Code düzeni ve LSP

```text
+----+------------------+----------------------------------------------------------------+---------------------+
| A  | [Dosyalar][Ara]  | Editör: [main.uw x] [sohbet.uw x] [oyun.uw x]  [bol]          | INSPECTOR: Atlas     |
| K  | v features       | main.uw > features > sohbet.uw:34                             |  sembol karti        |
| T  |   main.uw        | +------------------------------------------------------------+ |  `wait`              |
| I  |   features       | |  1  on game.start {                                        | |  aciklama / ornek   |
| V  |     sohbet.uw    | |  2    ...                                                   | |  [Atlas'ta ac]      |
| E  |                  | | 34  ->   ...  (LSP: hover, tamamlama, F12, rename, codeAction)| |  Hover `explainWord` |
| 44 |                  | |                                                            | |  karsiligi (S03)    |
| px |                  | +------------------------------------------------------------+ |                     |
|    |                  | ALT PANEL: [Sorunlar (3)] [Konsol] [Test/VM]                 |                     |
|    |                  |  main.uw:34:5  hata  ...        (tikla -> satira git)        |                     |
+----+------------------+----------------------------------------------------------------+---------------------+
```

- **Özellik listesi (olgun araç: VS Code + `uw lsp`):** VS Code altı alan ve kısayolları (`genel_yapi.md:120`); Monaco `Ctrl+S`, `F12` / `Ctrl+Tık`, `Ctrl+Shift+O` (`genel_yapi.md:207-208`; `editor/index.tsx:726-727,749-752`); `uw lsp` yetenekleri: hover, completion, signatureHelp, semanticTokens, definition, documentSymbol, references, rename, workspace/symbol, codeAction, diagnostics (`ozet_studio_varlik.md:112`; `crates/uw_cli/src/lsp.rs:2822-2843`); S03 el yapımı 5 sağlayıcıyı silip `monaco-languageclient` (veya ince Rust köprüsü) ile LSP'ye bağlar, `uw` PATH'te yoksa açık uyarı verir; `monacoSetup.ts` el sağlayıcıları (`:886,1031,1217,1236,1345`; `genel_yapi.md:17`) kalkar, renklendirme `studio/src/generated/uwTokens.json`'dan gelir (görev bankası S03). Model URI'si (`monaco.Uri.file`) zorunludur (`ozet_studio_varlik.md:110,124`).
- **Geçiş:** Editör merkezde kalır; `Ctrl+Shift+F` artık Referanslar paneli açmaz, kenar çubuğu **Ara** görünümüne odaklanır (aynı `referencesSearch` backend'i); `Ctrl+P` hızlı aç eklenir; tek tanı kaynağı LSP olur (`uw-check` marker'ları ile `publishDiagnostics` çakışması `ozet_studio_varlik.md:126,137`). Sağ inspector'da imleçteki/hover'daki sembol için Atlas kartı (`explainWord` aynı kaynak).

---

### 5.6 Çeviri (`translate`) — ayrı atölye, S12/S13

```text
+----+------------------+----------------------------------------------------------------+---------------------+
| A  | DOSYALAR         | CEVIRI   Dil: [Turkce v]  Kaynak: [Native/en v]   Eksik: %18     | INSPECTOR: Baglam/Terim |
| K  | v languages/tr   | [Tumu] [Cevrilmemis] [Bozuk {s0}] [Turev]  [Ara: ......]       |  kayit / alan /      |
| T  |   ui.csv ...     | ----------------------------------------------------------------------------------- |  konusan; sozluk     |
| I  |                  | Tablo | Anahtar | Kaynak metin | Hedef metin | Durum            |  terim onerisi      |
| V  |                  | troops| trp_... | Swadian ...  | Svadyali... | cevrildi / eski  |  [Sozluge ekle]      |
| E  |                  | ...  (sanal liste; kaydetme Kayit Atolyesi kanonik yolundan)   |  [CSV ice/disa]      |
+----+------------------+----------------------------------------------------------------+---------------------+
```

- Yerleşim: merkez tek geniş tablo (kaynak | hedef | durum + eksik % üst şeritte), sol kenar çubuğu dosyalar, sağ inspector **Bağlam/Terim** (Tolgee bağlamsal editör + sözlük fikri; `genel_yapi.md:125,189`). Ayrıntılı tasarım S12 `CEVIRI.md` ve S13 yapımıdır; eski kullanıcı aynı `translate` panelini açmaya devam eder (kind korunur), düzenlenen metinler kanonik kayıt yolundan yazılır. Bugünkü durum "yerelleştirme değil, tablo metni düzenleyicisi" (`genel_yapi.md:17,75,228`).

---

### 5.7 Diğer merkez sekmeleri (kısa krokiler + kader)

| Panel / kind | ASCII kroki (özet) | Olgun araç / hedef notu | Geçiş |
|---|---|---|---|
| **Oyna** (`play`) | `[Exe: ... (otomatik bul / elle)] [Ön uçuş: exe ✓ module.ini ✓ uw check ✓] [Oyunu Başlat]` üstte; ortada `rgl_log` canlı kuyruğu (son 300 satır, 1,5 sn); altta Türkçe tanı kartı + "Edit Mode: Ctrl+E" ipucu | Oyunu detached başlatır, log kuyruğu, ön uçuş, birkaç desen tanısı (`genel_yapi.md:68`). Geliştirme: exe'yi Registry/Steam'den otomatik bul; `uw log` sourcemap ↔ `.uw` satırı; xEdit log çözümleyici fikri (`genel_yapi.md:236,262`). WPS/WVR deneysel, oyunda doğrulanmadı (`genel_yapi.md:107,275`) | Aynı kind ve panel; yalnız sağ inspector yok/kapalı; Yayın profili Oyna+Yayın sekmelerini açar |
| **Yayın** (`package`) | `Sürüm [0.3.1] [Artır] · module.ini ✓ · .txt çıktısı ✓ · zip kökü ✓` + `[Değişiklik Günlüğü] [Manifest] [Save Guard] [Zip Üret]` | Bugün 4 maddelik kontrol + `packageZip` (`genel_yapi.md:66`). Hedef: sürüm/changelog/manifest/platform klasörü/eski kayıt uyumu (`genel_yapi.md:237,263`) | Başlık "Yayın" olur, kind `package` kalır; "Paketle/Paketleme" arama takma adı |
| **Ekip** (`team`) | `[Git: 3 değişiklik] [Not Defteri]` üst sekmeler; solda dosya listesi, ortada satır bazlı diff; not defteri `.uw-studio/notlar.md` | Bugün `git status` + diff + not defteri (`genel_yapi.md:74`). Hedef: `slots.lock`/Native kilit raporu, xEdit tarzı çakışma durumları (rapor ≠ otomatik birleştirme), Monaco diff (`genel_yapi.md:151,242,268`) | Aynı kind; not defteri ayrıca kenar çubuğu "Ekip Notları" görünümü olur |
| **Decompile** (`decompile`) | `Sol: blok/kayıt ağacı · Orta: seçili blok metni (CodeView) + "Bu ne?" + xref · Sağ inspector: [Atlas]` | Bugün çalışır salt-okur (`genel_yapi.md:58`). Forge emekli olunca salt-okur kayıt inceleme burada; compiled/decompile çalışma alanının ana görünümü | Aynı kind; ilgili `params.select/block` ile açılır (Hikâye/Varlık/Kayıt "Kaynakta aç" hedefi) |
| **Atlas** (`atlas`) | `[Ara: kelime / kayıt...]` → sonuç listesi (tanım, örnek, Native kaydı); sağda seçili kayıt için `[UW olarak gör] [Override iskelesi]` | Bugün dolu (`genel_yapi.md:53`): `atlasWords`, `viewNativeRecord`, `scaffoldNativeOverride`; Editör sağ inspector'ında sembol kartı aynı kaynaktan beslenir (`genel_yapi.md:150,186`) | Aynı kind; sağ inspector kartı eklenir |
| **Başlangıç** (`welcome` + `academy`) | `[Başla] [Akademi]` sekmeleri; Başla: Klasör Aç, son açılanlar, yeni proje iskelesi, öğretici kartları; Akademi: ders listesi + ilerleme, "Atölyede aç" bağlantıları | Bugün `welcome` 523 + `academy` 347 (`genel_yapi.md:51,77`); Akademi statik dersler + `localStorage` ilerleme | `academy` üst düzey panel olmaktan çıkar, `welcome` içinde sekme; "Akademi" komutu `welcome`'i `tab:"akademi"` açar |
| **Kapsam** (`coverage`) | `[uw coverage --json] [Yenile]` → kapsam hücreleri; üstte "geliştirici ölçüsü" rozeti | Bugün çalışır (`genel_yapi.md:57`); modcu menüsünden çıkar, gelişmiş/geliştirici bayrağı açıkken menü/palette görünür (`genel_yapi.md:150,242`) | Kind kalır; varsayılan menüden gizlenir, gelişmiş ayarda görünür |

---

### 5.8 Kenar çubuğu görünümleri, alt panel ve durum çubuğu

```text
SOL KENAR CUBUGU (180-520px)                         ALT PANEL (yukseklik hatirlanir)
+--------------------------------------+             +----------------------------------------------------+
| [Dosyalar] [Ara] [Ekip Notlari]      |             | [Sorunlar (3)] [Konsol] [Test/VM]                  |
| [Ara: ............]  [Aa] [ab] [.*]  |             |  main.uw:34:5 hata ...   (tikla -> satira odak)   |
| v features                           |             |  Test/VM: fn sec [v] argüman [....] [Calistir]     |
|   > sohbet.uw      M                 |             |  cikti: mesaj/log/global/menu/sahne/adim ...       |
| v assets                             |             +----------------------------------------------------+
| > .uw-studio/notlar.md               |
+--------------------------------------+
```

- **Ara (eski Referanslar):** `referencesSearch` aynı backend (`references/index.tsx:66`; `genel_yapi.md:70`); `Ctrl+Shift+F` bu görünüme odaklanır; sonuç satırına tıklama editörde satırı açar. Bugünkü ayrı panel "Referanslar" komutu arama takma adı olarak bu görünümü açar.
- **Test/VM (eski Simülasyon):** `simProject`/`simRun` (`sim/index.tsx:1-5`; `genel_yapi.md:72`); alt panelde `BOTTOM_KINDS`'e `sim` eklenir; kesme noktası/adımlama/çağrı yığını ileride bu sekmenin içidir (WPS/WVR yalnız davranış fikri, `genel_yapi.md:72,241,265`).
- **Watch:** Durum çubuğunda anahtar + Sorunlar göstergesi (`watch/index.tsx:1-16,54-66`; `genel_yapi.md:76,149)`; "Watch" araması bu anahtarı açar; panel emekli olur.

---

## 6. Komut paleti ve hızlı aç (`lib/commands.ts` + `cmdk`)

### 6.1 Tek komut kaydı (öneri şeması)

```ts
// studio/src/lib/commands.ts — öneri; tüm yüzeyler buradan üretilir.
export interface CommandDef {
  id: string;                       // "records.open", "story.save", "view.profile.data"
  title: string;                    // Türkçe görünen ad (sade dil)
  category: "proje" | "dosya" | "gorunum" | "veri" | "varlik" | "ceviri" | "calistir" | "yayin" | "ayarlar" | "yardim";
  keywords: string[];               // TR + EN eşanlamlılar + eski panel adları
  icon?: string;
  keybinding?: string;              // varsayılan tuş; kullanıcı ezmesi keybindings.ts'te
  when?: (ctx: CommandContext) => boolean;   // workspaceMode, activePanelKind, selection, workMode
  disabledReason?: (ctx: CommandContext) => string; // palet "neden kapalı" açıklar
  run: (ctx: CommandContext, args?: unknown) => void | Promise<void>;
}
```

- **Üreticiler:** TitleBar menüleri, gerçek ActivityBar, CommandPalette, "Klavye Kısayolları" yardımı, Başlangıç kartları, Hızlı Aç komut modu ve bağlam menüleri aynı listeden beslenir (`genel_yapi.md:153,193`). Yeni panel = kayıt + bileşen kaydı; `TitleBar`/`domains.ts`/`panels.ts`'e ayrı satır eklemek yok (`genel_yapi.md:59-60,193`).
- **Kategoriler ve örnek komutlar** (`genel_yapi.md:195`'teki öneri): **Proje** (Klasör Aç, Yeni Proje, Kontrol Et, Derle, Decompile Et, Kur ve Oyna) · **Dosya** (Hızlı Aç `Ctrl+P`, Kaydet `Ctrl+S`, Kaydet ve Kapat, Tümünü Kapat, Son Kapatılanı Aç, Yeni Dosya/Klasör) · **Görünüm** (Profiller `Alt+1..7`, Panel Aç, Kenar Çubuğu `Ctrl+B`, Sağ Inspector, Alt Panel `` Ctrl+` ``, Tam Ekran Zen, Varsayılan Düzene Dön, Yerleşimi Dışa/İçe Aktar) · **Veri** (Kayıt Atölyesi'nin aç, Tabloya Git, Kayda Git, Yeni Kayıt [tür], Diyalog Durumuna Git, Harita Partisine Git, `like` şablonuyla yeni kayıt) · **Varlık** (Varlık Atölyesi'ni Aç, Mesh'i 3B'de Aç, Dokuyu Düzenle, Tanılamayı Çalıştır, Kullanılmayanları Göster) · **Çeviri** (Çeviri'yi Aç, Dile Git, Eksikleri Filtrele, CSV İçe/Dışa Aktar) · **Çalıştır** (Oyunu Başlat, Günlüğü İzle, Watch Otomatik İzleme, Simülasyonda Koş) · **Yayın** (Sürümü Artır, Değişiklik Günlüğü, Manifest, Save Guard, Zip Üret) · **Ayarlar/Tema** (Ayarlar ve Tema, 4 tema, Kısayolları Özelleştir, Gelişmiş/Geliştirici Modu) · **Yardım** (Başlangıç, Akademi, Klavye Kısayolları, UW Studio Hakkında, Tanılama) (`genel_yapi.md:195`; mevcut palet `CommandPalette.tsx:104-164`).
- **Eski adlar takma ad:** `keywords` alanına "Tablo Editörü", "Karakter Stüdyosu", "Forge", "Diyalog Grafı", "Flow", "3B Model", "Varlık Denetimi", "Referanslar", "Simülasyon", "Watch", "Paketleme", "Akademi", "Fotoğraf" gibi eski adlar eklenir; kullanıcı eski adı yazınca tek hedef sonuç çıkar (`genel_yapi.md:86-88`; `package.json`/`TitleBar.tsx:393-408`).

### 6.2 Üç kip (tek `cmdk` bileşeni, ayrı filtre/kaynak)

| Kip | Açma | Kaynak | Davranış |
|---|---|---|---|
| **Komut Paleti** | `Ctrl+Shift+P` (VS Code) veya `Ctrl+K` (mevcut) | `commands.ts` kayıtları | `>` öneki isteğe bağlı; gruplar kategori başlığıyla; `keywords` TR/EN; `enabled(ctx)` false ise `aria-disabled` + `disabledReason` satırı ("yalnız UW projesinde", "seçili kayıt yok"); `forceMount` ile son kullanılanlar/sık kullanılanlar; `cmdk` varsayılan puanlaması + Türkçe `İ/ı` için özel `filter` (`cmdk.md:32,46-47`). Argümanlı komutlar (ör. "Kayda Git" yazınca kayıt seçici) ikinci adım açar. |
| **Hızlı Aç** | `Ctrl+P` | Dosyalar (`listFiles`/gezgin) + kayıt kimlikleri (`id_prefix` şemadan: `trp_`, `itm_`, `fac_`, `scn_`, `spr_` … `kit-meta/records/*.toml`) + BRF nesne/dokuları | Varsayılan dosya adı/yolu bulanık arama; `>` yazılınca komut kipine, `@` yazılınca çalışma alanı sembollerine (LSP `workspace/symbol`, `ozet_studio_varlik.md:112`), `:` satır numarasına gider; kayıt kimliği/BRF nesne adı eşleşirse "Kayıt Atölyesi'nde aç" / "Varlık Atölyesi'nde aç" satırı üstte çıkar (S04 DOSYALAR'ı `CommandPalette.tsx` + `keybindings.ts` + `App.tsx`; kayıt/varlık araması S06+ ile beslenir, başlangıçta dosya+komut yeterli). |
| **Satıra Git** | `Ctrl+G` (Monaco odaklıyken) | Monaco `gotoLine` | Editör içinde satır:kolon; VS Code alışkanlığı (`genel_yapi.md:120`). |

- **Palet görüntüsü (ASCII):** `+-- Komut Paleti [Ctrl+Shift+P / Ctrl+K] -- Ara: "kayd" -----+ | Proje | ... | Görünüm: Profil: Veri (Alt+2) | Veri: Kayda Git… | Veri: Kayıt Atölyesi'ni Aç (eski "Tablo Editörü") | ... | ↑↓ gez · Enter çalıştır · Esc kapat`. `cmdk` 1.0.4 → 1.1.1 yükseltmesi önerilir (`keywords`, `forceMount`, `Loading`, `loop` için; duman testi `tsc` + elle palet; `cmdk.md:3,32,38,53`); 2.000+ item'da `shouldFilter={false}` + kendi sıralama/sanallaştırma (`cmdk.md:17,46`).
- **Hiyerarşik olmayan erişim:** Her panelin eylemleri komuttur; sağ tık bağlam menüleri aynı komut kimliklerini çağırır; klavye kısayolu yardımı etkin kullanıcı bağlamalarını gösterir (`genel_yapi.md:195`).

---

## 7. Kısayollar (VS Code düzeni) ve özelleştirme

### 7.1 Varsayılan şema (mevcutlar korunur + öneriler)

| Kısayol | İş | Bağlam | Durum / kanıt |
|---|---|---|---|
| `Ctrl+K` / `Ctrl+Shift+P` | Komut paleti aç/kapa | Kabuk | **Var** (`App.tsx:425-430`); VS Code `Ctrl+Shift+P` (`genel_yapi.md:201`) |
| `Ctrl+P` | Hızlı aç (dosya / `>` komut / `@` sembol / `:` satır / kayıt-varlık) | Kabuk | **Yok → öneri**; VS Code standardı (`genel_yapi.md:120,202`; `cmdk.md:31`) |
| `Ctrl+B` | Birincil kenar çubuğu aç/kapa | Kabuk | **Var** (`App.tsx:431-433`; `genel_yapi.md:203`) |
| `Ctrl+Shift+F` | Kenar çubuğu **Ara** görünümüne odaklan | Kabuk | **Var** (bugün Referanslar paneli açar, `App.tsx:434-436`; `genel_yapi.md:204`); hedef görünüm |
| `Ctrl+Shift+B` | Derle (`uw build`) | Kabuk | **Var** (`App.tsx:437-439`; `genel_yapi.md:205`) |
| `Ctrl+S` | Etkin bağlamı kaydet (Editör: dosya; Kayıt: seçili kayıt; Hikâye: düğüm; Harita: parti/bölge; Varlık: yazma açıksa) | Editör / atölye | **Var (Monaco)** (`editor/index.tsx:726-727`; `genel_yapi.md:206`); genelleştirme öneri (`birlik_esya.md:196`) |
| `Ctrl+Shift+S` | Tüm kirli taslakları kaydet (onay diyaloğu) | Kayıt / genel | **Yok → öneri** (`birlik_esya.md:197`) |
| `Ctrl+W` | Etkin sekmeyi kapat (kirliyse guard onayı) | Kabuk | **Yok → öneri**; VS Code; webview pencere kapatması `preventDefault` ile engellenir, elle Tauri testi şart |
| `Ctrl+Tab` / `Ctrl+PageUp/Down` | Sonraki/önceki sekme | Kabuk | **Yok → öneri**; VS Code alışkanlığı |
| `` Ctrl+` `` | Alt paneli aç/kapa | Kabuk | **Yok → öneri**; VS Code panel (`genel_yapi.md:210`) |
| `Ctrl+Shift+`` ` `` | Editör ⇄ son kullanılan tool window/panel | Kabuk | **Yok → öneri**; JetBrains F12 "son tool window" deseni (`genel_yapi.md:213`) |
| `Ctrl+Alt+1/2/3` | Odak: birincil kenar çubuğu / sağ inspector / alt panel | Kabuk | **Yok → öneri**; JetBrains tool window çizgileri (`genel_yapi.md:212`) |
| `Alt+1 … Alt+7` | Profiller: Kod, Veri, Akış, Varlık, Harita, Çeviri, Yayın | Kabuk | **Yok → öneri**; JetBrains `Alt+1` deseni (`genel_yapi.md:211`) |
| `F12` / `Ctrl+Tık` | Tanıma git (Monaco) | Editör | **Var** (`editor/index.tsx:749-752`; `monacoSetup.ts:4`; `genel_yapi.md:207`); JetBrains F12 çakışması nedeniyle Monaco'da kalır |
| `Ctrl+Shift+O` | Sembol / anahat | Editör | **Var** (`genel_yapi.md:208`); LSP documentSymbol (S03) |
| `F2` | Bağlama göre: Gezgin'de dosya adlandır; Editör'de sembolü yeniden adlandır (LSP rename) | Gezgin / Editör | **Var (Gezgin)** (`explorer/index.tsx:4,1045-1060`); LSP rename S03 ile |
| `Delete` / `Enter` | Gezgin: sil (onay + Geri Dönüşüm Kutusu) / aç; atölyelerde bağlamsal sil/onay | Gezgin / liste | **Var** (`genel_yapi.md:209`); Kayıt'ta `Del` onaylı sil (`birlik_esya.md:200`) |
| `Alt+F4` | Çıkış (kaydedilmemiş iş koruyucusu) | Kabuk | **Var** (`TitleBar.tsx:365`; `App.tsx:454-509`; `genel_yapi.md:215`) |
| `F1` | Komut paletini bağlamsal yardımla aç | Kabuk | **Yok → isteğe bağlı öneri** (`genel_yapi.md:214`) |
| `Ctrl+,` | Ayarlar ve Tema | Kabuk | **Yok → öneri**; VS Code alışkanlığı |
| `Ctrl+F` | Gezgin/kayıt listesi/atölye içi arama; Monaco'da bul | Bağlam | Gezgin'de `Ctrl+F` / Kayıt'ta liste araması (`birlik_esya.md:201`); Monaco kendi `Ctrl+F`'ini korur |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Geri al / yinele (oturum içi taslak; S28 global komut yığını) | Atölye / Editör | **Kısmi** (Monaco var; tablolarda yok, `birlik_esya.md:66,241`) |
| `F5` | Yenile (atölye verisi; kaydet değil) | Atölye | **Yok → öneri** (`birlik_esya.md:206`); Harita'da `F6` map.txt yeniden yükle ayrı (`harita.md:284`) |
| `Ctrl+\` | Editörü yana böl | Editör | **Yok → öneri**; VS Code (`genel_yapi.md:120`) |

### 7.2 Atölye bağlamı kısayolları (çakışmasız, mevcut alışkanlık korunur)

| Atölye | Kısayollar | Kaynak |
|---|---|---|
| **Editör** | `Ctrl+S`, `F12`, `Ctrl+Shift+O`, `Ctrl+G`, `Ctrl+F/H`, `F2` rename (S03), `Shift+Alt+F` biçimlendirme (S03/L07 kararı) | `genel_yapi.md:120,206-208`; `editor/index.tsx:726-727,749-752` |
| **Kayıt** | `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N` (şablondan yeni), `Ctrl+D` çoğalt, `Del` sil, `Ctrl+F`, `Alt+↑/↓` satır taşı, `Ctrl+Enter` envantere ekle, `Ctrl+←/→` sekmeler, `Ctrl+Z/Ctrl+Shift+Z`, `F5`, `Enter` kaydı aç | `birlik_esya.md:192-207` |
| **Hikâye** | `Ctrl+Z/Ctrl+Shift+Z` graf geri/yinele, `Ctrl+F` düğüm ara, `Enter` düğümü seç/aç, `Space` tuval kaydırma, `+`/`-` zoom, `Esc` bağlantı/seçim iptali, `Ctrl+Enter` Kaydet ve Kontrol Et (öneri) | `@xyflow/react` klavye erişilebilirliği (`ozet_studio_varlik.md:32`); S10'da kesinleşir |
| **Varlık** | `F` odakla, `WASD` (+`Shift`) gezinme, `G/T/N` tel kafes/doku/normaller, `M` karşılaştır, `Space` referans gizle, `Ctrl+T` doku kanalı (RGB→Alfa→ikisi), `Ctrl+Sol/Sağ` (veya `Alt+Sol/Sağ`) kullanım zincirinde geri/ileri, `P` oynat-duraklat, `,` `.` kare, `L` LOD, `Ctrl+S` kaydet (yedekli), `Ctrl+Z/Y`, `Ctrl+C/V/X`, `Ctrl+1..8` mod sekmeleri | `varlik.md:202-223` (OpenBRF davranışı; GPL kod alınmaz) |
| **Harita** | `V` Seç · `H` Yükseklik · `T` Doku · `F` Doldur · `S` Yumuşat · `N` Yerleşim · `P` Poligon · `C` Daire · `R` Rota · `B` Vertex · `E` Face · `1–9` doku türü · `+/-` fırça boyutu / seçili ikon · `Shift+/-` hassasiyet · `Ctrl+Z/Ctrl+Shift+Z` · `Ctrl+S` / `F5` kaydet · `F6` map.txt yeniden yükle · `F7/F8` OBJ içe/dışa · `F9/F10` parti/bölge kaydet/yükle · `W/B/F4/F12/P/F3/T` görünüm · `Space` mini harita · `Z` konum kopyala · `[`/`]` partiyi 15° döndür (Shift 1°) · `G` imlece taşı · `Enter/Esc/Backspace/TAB` | `harita.md:258-293` (TME/cartographer + mevcut Studio V/N/P/C/R; `R` rota çakışması `[` `]` ile çözülür) |
| **Çeviri** | `Ctrl+S` hedef satırı kaydet, `Ctrl+Enter` onayla/sonraki, `Ctrl+Shift+F` filtreye odak, `Alt+←/→` dil değiştir | S12'de kesinleşir; mevcut `translate` kısayolu yok |

### 7.3 Çakışma kuralları

1. **Bağlam önceliği:** metin girdisi (palet/arama/dialog) > Monaco > etkin atölye > kabuk. Örnek: `Ctrl+F` Monaco'da bul, listede arama; `F2` Explorer'da dosya, Editör'de sembol; `Delete` Explorer'da dosya, Kayıt envanterinde satır (onaylı), tuvalde seçili öğe; `R` Harita'da rota aracı, Hikâye tuvalinde seçimi sıfırlama (öneri) — çakışmalar `when(ctx)` ile çözülür (`harita.md:270-272`; `sahne.md:294`).
2. **Dolu tuşlar korunur:** `F12` Monaco tanıma git (JetBrains'in "son panele dön"ü `Ctrl+Shift+`` ` ``); `Ctrl+Shift+V` Varlık'ta rigging yapıştırma adayıdır (global kısayol yapılmaz, `varlik.md:218`); `Alt+F4` çıkış; `Ctrl+K`/`Ctrl+Shift+P` palet.
3. **Fare:** Hikâye'de sol tık seç / sürükle kaydır / teker zoom; Harita'da mevcut 2B davranışı (sol tık seç-sürükle, orta/Alt+sol kaydır, teker yakınlaştır) ve 3B OrbitControls korunur (`harita.md:106,108`); Sahne SCO (S19) varsayılan "Edit Mode uyumlu" şemayı seçer (`sahne.md:257`).

### 7.4 Özelleştirme (S04 `studio/src/keybindings.ts`)

- Kullanıcı her komut için kısayolu **Ayarlar > Klavye Kısayolları** veya paletten "Kısayolu Değiştir" ile atayabilir; atama JSON'a kaydedilir (S04 görev tanımı: "Kısayollar ayarlardan değiştirilebilir ve JSON'a kaydedilir"). Öneri konum: çalışma alanı `.uw-studio/keybindings.json` + uygulama düzeyi varsayılan; dosya biçimi `{ "version": 1, "bindings": { "records.save": "Ctrl+S", ... } }`; bilinmeyen komut kimliği/çakışma kayıtta uyarı verir, çözümlenmiş etkin şema `resolveKeybinding(combo, ctx)` ile tek yerden okunur.
- **Çakışma denetimi:** aynı `(combo, when)` iki komuta atanırsa kaydetmeden önce ikinci atama için "Değiştir / İptal" sorulur; `Esc` ve rezerve sistem kısayolları (`Alt+F4`) atanamaz; sıfırlama "Varsayılanlara Dön".
- **Klavye Kısayolları yardımı** (`TitleBar.tsx:438` bugünkü `setHelpDialog("shortcuts")`) registry + etkin kullanıcı bağlamalarından üretilir; kategoriye göre aranabilir (`genel_yapi.md:195`).
- **Olgun araç referansı:** VS Code'un `when` bağlamlı tuş atama editörü ve tuş çakışması uyarısı; JetBrains tool window `Alt+sayı` şeması (`genel_yapi.md:120-121`); TME'nin `Ctrl+harf` atama fikri kullanıcı bağlamasına karşılık gelir (`harita.md:58,137`).

---

## 8. Yerleşim kalıcılığı, göç ve onarım

1. **Şema:** `uw-layout-v4 = { schemaVersion: 4, workspaceKey, activeProfile, profiles: { [ad]: { center: SerializedDockview, bottom?: SerializedDockview, sidebarView, sidebarWidth, inspector: { visible, width, activeProvider }, bottomHeight, updatedAt } }, backups?: ... }` (öneri). İçerik React düğümü değil yalnız `kind` + `params` + başlık referansı taşır; okuma sırasında whitelist ile doğrulanır (`rc-dock.md:36`; `dockview.md:52`).
2. **Göç (`v3/v2 → v4`):** Eski `api.toJSON()` okunur; kind eşlemesi §4.2 tablosuna göre yapılır (`tables/character/forge` → `records`, `dialog/flow` → `story`, `model3d/audit/photo` → `assets`, `sceneprop` → `map` + `{tab:"sahneler"}`, `references` → sidebar `search`, `sim` → bottom `sim`, `watch/academy` → kaldırılır/`welcome` tab). Bilinmeyen tür/bozuk JSON/eksik panel: kalan sağlam paneller açılır, yapılamayan için "Yerleşim onarıldı — Varsayılan düzene dön" bildirimi; hiçbiri çözülemezse aktif profil varsayılanı açılır (`dockview.md:34,52`). Göç öncesi v3 JSON'u yedek anahtarda saklanır; kullanıcı "Varsayılan düzene dön" deyince temizlenir.
3. **Çalışma alanına bağlılık:** Aynı makinede farklı proje klasörleri kendi son profillerini/panellerini hatırlar; global varsayılan profiller her projede hazırdır. Dışa/içe aktarma JSON komutları "Görünüm" kategorisindedir (`dockview.md:34`).
4. **Kayıt zamanı:** `onDidLayoutChange` `reasons` süzgeci; `beforeunload` + sekme kapanışı; geometry debounce; hata durumunda yazmadan vazgeç + konsola bir satır (`dockview.md:18,35`).
5. **Boyutlar:** Sidebar 180–520px (default 260), collapse rayı 30px (`SideBar.tsx:8-12`; `genel_yapi.md:83`); sağ inspector 280–360px (Veri/Varlık/Harita 360–480), kapalıyken içerik tam genişlik; alt panel yükseklik `uw-bottom-panel-height` (`store.tsx:293-314`).

---

## 9. Geçiş planı (dalga dalga, geri dönüşlü)

**İlkeler:** (1) Büyük patlama yok; her dalga bağımsız teslim edilebilir ve yeşil `tsc --noEmit` + gerçek Tauri penceresi duman testiyle kapanır (Studio'da ön yüz testi altyapısı yok, `genel_yapi.md:20,43`; bu yüzden elle duman zorunlu). (2) Her dalgada eski panel bileşeni koddan **hemen silinmez**; eski komut adı arama takma adı olarak ve gerekirse "eski paneli aç" gelişmiş komutu olarak bir sürüm kalır; parite dumanı geçince temizlik dalgasında silinir. (3) Veri dosyalarının biçimi/yolu değişmez; yazma yolları kanonik backend'e bağlanır, atomik/doğrulamalı/korumalı kalır. (4) Commit/push yapım görevlerinin işidir; bu S02 belgesi hiçbir kod değiştirmez.

| Dalga | Ön koşul | Kapsam | Eski kullanıcı ne görür | Geri dönüş |
|---|---|---|---|---|
| **0. Kabuk + kayıt (S01 + S04)** | S01/S04 başlayabilir | `lib/commands.ts` tek kaydı; gerçek ActivityBar; kenar çubuğu sekmeleri (Dosyalar/Ara/Ekip Notları); sağ inspector kabı (boş/Atlas kartı); alt panel `sim`; hızlı aç `Ctrl+P`; kısayol motoru + `keybindings.ts` + yardım; `uw-layout-v4` + göç/onarım; TitleBar menüleri registry'den (Görünüm/Yardım eklenir) | Mevcut paneller ve kısayollar aynı (`Ctrl+Shift+P`, `Ctrl+B`, `Ctrl+Shift+B`, `Ctrl+S`, `F12`); `Ctrl+Shift+F` artık kenar çubuğu Ara görünümünü açar; eski yerleşim otomatik taşınır; bilinmeyen panel varsa "onarıldı" bildirimi | Eski `ActivityBar`/`panels.ts` silinmediyse kod geri alınabilir; yerleşim yedeği v3 anahtarında durur |
| **1. Kayıt Atölyesi (S05 onayı → S06–S09)** | Dalga 0 | `panels/records/` altında Birlikler/Eşyalar/Parti/Fraksiyon/Beceri + 27 Tablo (ham); `params` bağlamı; sağ inspector 3B/Envanter/İlişkiler; `character`/`forge`/`tables` kind'ları `records`'a eşlenir; tek yazma yolu | "Tablo Editörü" → Kayıt Atölyesi (aynı tablo/alanlar), "Karakter Stüdyosu" → Kayıt Atölyesi > Birlikler (3B inspector'da), "Forge" → Kayıt Atölyesi (salt-okur inceleme Decompile'de); eski aramalar çalışır | Eski bileşenler silinene kadar gelişmiş "eski paneli aç" komutu; veri yolu değişmediği için dosya geri dönüşü gerekmez |
| **2. Hikâye Atölyesi (S10 onayı → S11)** | Dalga 0 (yazma için S11 backend'i) | `panels/story/` tek xyflow tuvali; Diyalog (mevcut graf + satır metni), Menü (UW grafiği + decompile salt-okur `flowFromMod`), Betik/Sahne; sağ inspector düğüm/seçenek/önizleme; "Kaynakta aç"; yeni düğüm/seçenek/koşul/sonuç yazımı S11 ile | "Diyalog Grafı" → Hikâye Atölyesi > Diyalog (aynı graf); "Flow" → Hikâye Atölyesi > Menü (decompile'da salt-okur, katman/küme/odak korunur; düğüm→Decompile artık "Kaynakta aç"); `talkLineSave` davranışı korunur | `flowFromMod` yolu ve `dialog` bileşeni silinene kadar korunur; yazma yalnız UW projesinde ve atomik olduğu için decompile dosyalarına dokunulmaz |
| **3. Varlık Atölyesi (S23 onayı → S24/S25/S26; S21/S22 BRF)** | Dalga 0; BRF yazma/veri modeli işleri S21/S22 | `panels/assets/` altında Katalog + 3B/Doku/Materyal/İskelet/Çarpışma/Ses/Tanılama/Aktar; `audit` tanılamaya, `photo` Doku > Düzenle'ye gömülür; `PHOTO_PANEL_HIDDEN`/`openPhoto`/ölü tıklamalar temizlenir; DDS hattı S24 | "Varlıklar" → Varlık > Katalog; "3B Model" → Varlık > 3B (aynı dosya/mesh); "Varlık Denetimi" → Varlık > Tanılama; gizli photo → Varlık > Doku > Düzenle (resim tıklamaları artık açılır) | `model3d`/`audit` bileşenleri ve eski `photo` workMode dalı temizliğe kadar; doku yazımı atomik + yedekli (S24/S25) |
| **4. Harita Atölyesi (S14–S17; S18 → S19)** | Dalga 0 | `map` üst sekmeleri Arazi & Yerleşim / Sahneler & Proplar; `MapLayersPanel` → inspector Katmanlar, `PartyInspectorCard` → Özellikler; `sceneprop` gömülür; "Tabloda Düzenle" bağlamlı; `.sco` tıklanabilir/sürüm; `harita.md:208-217` güvenlik sözleşmesi; S19 SCO düzenleme yüzeyi aynı çatıda | "Harita Editörü" aynı 2B görünüm ve `V/N/P/C/R` kısayollarıyla açılır; "Sahne / Prop" → Harita > Sahneler & Proplar; `.sco` ad listesi artık detaylı ve tıklanabilir; Kaydet'te yedek/özet diyaloğu | Harita yazımları atomik + yedek/TOCTOU ile güçlenir (geri dönüş = yedekten yükleme); `sceneprop` bileşeni temizliğe kadar |
| **5. Çeviri + yardımcı yerleşim (S12 → S13 ve küçük taşımalar)** | Dalga 0 | Çeviri paneli S12/S13 ile bağlam/terim inspector'lı yerleşim; `references` → kenar çubuğu Ara; `sim` → alt panel; `watch` → durum çubuğu; `academy` → Başlangıç sekmesi; `coverage` gelişmiş bayrak; `atlas` sağ inspector kartı; `package` başlığı "Yayın" | Arama sonuçları kenar çubuğunda; Simülasyon alt panelde; Watch durum çubuğunda; Akademi Başlangıç içinde; Kapsam gelişmiş ayarda | Her biri küçük ve ayrı geri alınabilir; eski komut adları korunur |
| **6. Temizlik** | Tüm dalgaların dumanları yeşil | Emekli kind'lar, ölü `ActivityBar`/`panels.ts`/`domains.ts` kalıntıları, eski panel bileşenleri, `PHOTO_PANEL_HIDDEN` gibi geçiş bayrakları, kullanılmayan CSS; `docs/HARITA.md`/PROGRESS güncellemeleri yapım görevlerinde | Kullanıcı yalnız yeni yüzeyleri ve arama takma adlarını görür | Git geçmişi; veri etkilenmez |

**Dalga başına kabul / duman senaryoları (gerçek Tauri penceresi, elle; S5-M gelince otomatik):**
1. Soğuk açılış: son çalışma alanı + son profil + açık sekmeler geri gelir; bozuk `uw-layout-v4` → onarım bildirimi + varsayılan.
2. Eski `uw-dock-layout-v3` (içinde `tables`, `dialog`, `model3d`, `photo`, `sceneprop` olan) → `records`/`story`/`assets`/`map` eşlemesi; kaybolan panel yok, kullanıcı bilgilendirilir.
3. `Ctrl+Shift+P`/`Ctrl+K` palet; `Ctrl+P` hızlı aç (dosya, `>` komut, kayıt kimliği); eski panel adıyla arama hedefe götürür; kapalı komut nedenini gösterir.
4. `Ctrl+B`, `Ctrl+Shift+F`, `Ctrl+Shift+B`, `Ctrl+S`, `F12`, `F2` (Explorer/Editör), `Alt+1..7`, `Ctrl+Alt+1/2/3`, `` Ctrl+` `` bağlam doğru; Monaco içinde yazarken kabuk kısayolu çalmaz.
5. Her atölye: aç → seç → düzenle → `Ctrl+S` → dosya diske doğru yazılır (atomik; hata varsa dosya değişmez) → sekme kapatma guard'ı; taslak varken profil değiştirince taslak korunur.
6. Gizli `photo` sızıntısı yok: eski `photo` kind'lı yerleşim `assets` > Doku'ya çözülür; `assets`/`explorer` resim tıklaması çalışır; model3d "Doku düzenle" bağlamlı açılır.
7. Alt panel yüksekliği hatırlanır; Sorunlar satırına tıkla → editör satırı; Konsol/Tanel log akışı kesilmez; Watch anahtarı yalnız UW projesinde çalışır.
8. Erişilebilirlik: klavye ile tüm bölgeler gezilebilir, odak halkası görünür, `aria-*` rollerı palet/listelerde doğru.

**Riskler ve önlemler:**

| Risk | Kanıt | Önlem |
|---|---|---|
| Kayıt yazımının `tables` kanonik yoluna bağlanması sırasında veri kaybı / davranış sapması | `saveRecordText` ayrı yol (`genel_yapi.md:15,145`; `birlik_esya.md:126-127`); yalnız atomik + TOCTOU yolu test edilmiş | Kayıt biçimi/yolu değişmez; mevcut `table_save_record_fields` aynen kullanılır; Kaydet öncesi fark/uyarı; gerçek dosya + `uw check` ile duman; oyunda CHECKUP (kural 1, 5) |
| Ön yüz otomatik testi yok | `studio/package.json:6-11`; `genel_yapi.md:20,43`; `store.tsx:99` | Her dalga elle Tauri duman listesi; S5-M (Vitest/Playwright) öncelikli aday; tsc --noEmit |
| Dockview 4.2 API sınırları / sürüm uçurumu | `dockview.md:22,45,50`; enterprise özellikleri ticari (`:20,27`) | 4.2 ile devam; yükseltme ayrı spike; enterprise koduna dokunma; `toJSON` şeması whitelist/onarım |
| Kısayol çakışmaları (Monaco vs kabuk vs atölye) | Bugün `F12`, `Ctrl+Shift+F`, `Ctrl+K` bağlamları farklı yerlerde (`App.tsx:421-446`; `editor/index.tsx:726-727,749-752`) | `when(ctx)` + bağlam önceliği + çakışma uyarısı + klavye yardımı; elle duman |
| Büyük listeler / performans | tablo 4.000 kayıt / 400 satır çizimi (`birlik_esya.md:35`), BRF taraması 200 (`varlik.md:111`), `listFiles` 4.000 giriş (`sahne.md:125`), cmdk sanallaştırması yok (`cmdk.md:17,46`) | Sanal liste, arama/filtre, `shouldFilter={false}` + kendi sıralama, sayfalama/uyarı; tarama tavanları görünür |
| `photo` kararı / kapsam kayması | `genel_yapi.md:14,67,226`; S24 DDS işi | Sahibi onayı (§11-1); Doku > Düzenle yalnız mevcut fabric + tek tuval; DDS biçimleri S24'te |
| WPS/doğrulanmamış özellik beklentisi | `genel_yapi.md:107,275` | WPS yalnız ilham; her yeni yetenek önce mevcut araç denetimi/S-tasarımı + oyun kanıtı (CHECKUP) |

---

## 10. Bu görevin sınırı ve doğrulanması

- Bu belge yalnız tasarım önerisidir; hiçbir kod dosyası, `studio/`, `crates/`, `kit-meta/`, `Module_system 1.171/`, `examples/` değiştirilmedi.
- Belge `docs/bilgi/studio_tasarim/` klasörü ilk kez bu görevle oluştuğu için `docs/HARITA.md`'ye tek satır (klasör satırı) eklendi; bu, görevin DOSYALAR kısıtına eklenen tek istisnadır ve bitti raporunda ayrıca belirtilir.
- Belge değişikliği sonrası `cargo test --test docs_map -p uw_cli -q` koşulur; sonuç bitti raporundadır. Kod/uygulama/oyun testi bu görevde yoktur.

---

## 11. Onay için açık sorular (sahibi / Claude)

1. **`photo` paneli:** Varlık Atölyesi > Doku > "Düzenle" olarak gömülmesi (öneri; 3.434 satırı ve DDS hattını kurtarır) mi, yoksa koddan tamamen kaldırılması mı? Onaylanmazsa Doku sekmesi yalnız görüntüleme/denetim + "Dışarıda aç" ile kalır, `photo` çağrıları güvenli önizlemeye çevrilir (`genel_yapi.md:14,255`).
2. **Sağ inspector sınırı:** Tek paylaşılan sağ bölge + atölye başına bağlam sağlayıcı sekmeleri; Veri/Varlık/Harita profillerinde 360–480px'e kadar sürüklenebilir olması onaylanıyor mu? (Alternatif: her atölye kendi iç sağ sütununu korusun — daha az ortaklık, daha çok tekrar.)
3. **Sahne/SCO yeri:** S18/S19 onaylanırsa 3B SCO editörü Harita Atölyesi > Sahneler & Proplar içinde düzenlenebilir belge olarak mı açılsın, yoksa ayrı bir üst düzey "Sahne" sekmesi mi olsun? (Öneri: aynı atölye çatısı; `genel_yapi.md:148`, `sahne.md:193-206`.)
4. **Hikâye sekme adları:** "Diyalog · Menü · Betik/Sahne" (genel_yapi önerisi) onaylanıyor mu; eski "Flow"un adı Menü sekmesinde yaşasın mı?
5. **Profiller ve kısayollar:** 7 profil / `Alt+1..7`, `Ctrl+P`, `Ctrl+\\``, `Ctrl+Alt+1/2/3`, `Ctrl+Shift+`` ` `` varsayılanları uygun mu? Kullanıcı JSON'dan değiştirebilir.
6. **Yerleşim deposu:** `uw-layout-v4` uygulama verisi deposunda (çalışma alanı yolu anahtarı) + dışa/içe aktarma JSON'u mu, yoksa çalışma alanı içinde `.uw-studio/layout.json` mu? (Öneri: uygulama deposu; proje klasörünü kirletmez.)
7. **TitleBar menüleri:** Mevcut 5 menü + `Görünüm` + `Yardım` (registry'den) onaylanıyor mu?
8. **S04 DOSYALAR kısıtı:** Komut kaydı `studio/src/lib/commands.ts` öneriliyor; S04'ün DOSYALAR satırı bu dosyayı saymıyor (`CommandPalette.tsx`, `keybindings.ts`, `App.tsx`). Uygulayıcı ya bu dosya için kısıt genişletmesi istemeli ya da kaydı `keybindings.ts` içinde tutup bileşenleri oradan beslemeli — karar Claude'da.
9. **Dockview yükseltmesi:** 4.2'de kalıp yükseltmeyi ayrı P1 iş yapmak (öneri) onaylanıyor mu? (`dockview.md:42,59`.)
