# Varlık Atölyesi — Tasarım Önerisi (OpenBRF Paritesi)

> **Görev:** **S23 [T] P0 — Varlık Atölyesi tasarımı (OpenBRF paritesi)**, ALAN: `tasarim-varlik`, **ONAY** bekleyen tasarım önerisi. Bu belge kod yazmaz, yapım görevine geçmez; hiçbir kod/ayar/kit dosyası değiştirilmedi, uygulama/oyun çalıştırılmadı. Yapım: **S25** (ÖNCE: S23 onayı + S21), **S24** (DDS, tamamlandı), **S26/S27** (3B paritesi/giydirme), **S28** (genel geri al/yinele).
> **Tarih:** 2026-12-19. **Kaynaklar (kanıt):** `docs/bilgi/studio_denetim/varlik.md` (P0-1…P0-6, özellik matrisi, §4), `genel_yapi.md`, `sahne.md` (SCO/BRF sınırı), `docs/bilgi/studio_tasarim/YERLESIM.md` (§5.3), `BRF_BICIMI.md` (S20, tam biçim), `bitti/S20.md`, `bitti/S24.md`, `docs/acikkaynakarastirma/ozet_studio_varlik.md`, `ozet_ekosistem.md`, `repolar/{openbrf,openbrf-redux,mab-tools,image-dds,rodio,symphonia,blender,resvg,oxipng,three-js,fabric-js}.md`, mevcut Studio/`uw_studio` kodu (salt okuma).
> **Kanıt kuralı:** Davranış iddiaları `dosya:satır` ya da denetim/rapor satırıyla verilir; doğrulanamayan açıkça **doğrulanamadı** yazılır. Denetim belgeleri statik kod okumasıdır; gerçek Tauri penceresinde uçtan uca test edilmemiştir (`genel_yapi.md:5`).
> **Anlık görüntü notu:** Bu belge yazılırken çalışma ağacında S01/S03/S04/S21/S24 gibi eşzamanlı işlerin değişiklikleri vardı (`git status`: `studio/src/panels/assets/index.tsx`, `image_dds.rs`, `store.tsx` vb.). Aşağıdaki "bugün" ölçümleri bu anlık görüntüye aittir (2026-12-19); çelişkide kodun kendisi esastır. S01 (panel kaydı + `photo` erişimi) ve S24 (DDS hattı) `bitti/` içinde tamamlandı; S21 `alindi/` içinde sürüyor; S22 henüz alınmadı.
> **Lisans sınırı:** UW **PolyForm-Noncommercial-1.0.0**. OpenBRF / OpenBRF Redux **GPL-2.0** (orijinal OpenBRF: GPL, depoda LICENSE yok) — **tek satır kod/snippet/UI dosyası kopyalanmaz**; yalnız fikir, özellik listesi, iş akışı, yerleşim ve davranış referansı (`openbrf-redux.md:26-28,45`; `openbrf.md:26-28,45`). Lisanssız (cartographer, warband-l10n) ve MPL/GPL araçlardan (Symphonia MPL-2.0, Blender çekirdeği GPL-3.0, Weblate GPL, TES5Edit MPL) kod alınmaz; MIT/Apache/BSD/Unlicense kodu **atıfla** ve `THIRD_PARTY_NOTICES.md` kaydıyla alınır (`ozet_ekosistem.md:28-35`; `mab-tools.md:27-29`). Bu belge yalnız tasarımdır; yeni bir bağımlılık eklenmedi.

---

## 0. Karar özeti (sahibi için kısa)

1. **Dört panel tek çatıda birleşir:** `assets` + `model3d` + `audit` + `photo` → **Varlık Atölyesi** (`kind: "assets"`, YERLESIM §4.2). Sol **kalıcı katalog ağacı**, orta **görüntüleyici sekmeleri**, sağ **Data / View + Kullananlar** inspector'ı, altta bağlamsal doku/ses şeridi (`YERLESIM.md:340-370`).
2. **Sekmeler (8 görüntüleyici kipi):** `3B · Doku · Materyal · İskelet · Çarpışma · Ses · Tanılama · Aktar`. `varlik.md:188-200`'deki 9. sekme "Gezgin", YERLESIM kararı gereği **sekmeye sıkıştırılmaz**: sol katalog sütunu + `Kullananlar/Used by` olarak her sekmede kalıcıdır (çelişki gerekçesi §2.2).
3. **Modül referans grafiği (P0-3) atölyenin belkemiğidir:** `module.ini` → BRF dosyaları → mesh/material/texture/shader/skeleton/animation/body ↔ `.uw` kayıtları (item, scene_prop, scene, sounds, music) tek grafikte taranır; **eksik**, **kullanılmayan** ve **çift** varlıklar tek "Tanılama" sekmesinde satır satır listelenir, her satır ilgili sekmeye/nesneye/Forge-kayıt atölyesine zıplar. `audit`'in `BRF_SCAN_CAP = 200` sınırı kalkar (`audit/index.tsx:23,148-150`).
4. **Malzeme düzenleme (P0-6) S21 yazıcısına hazır tasarlanır:** 5 doku yuvası (`diffuseA/B, bump, environ, specular`), `shader`, bayraklar (ham + çözülmüş), `coeff`, specular RGB; boş yuva daima `"none"` (asla uzunluk 0 `specular`; `BRF_BICIMI.md:167-172,382`), ad değişiminde başvuru güncelleme veya açık uyarı (R14), anında 3B önizleme.
5. **Doku denetçisi S24'ün üstüne oturur:** S24 klasik D3D9 başlıklı DXT1/DXT3/DXT5/BC5/RGBA8 yazma, mip seçimli okuma ve `inspect_dds` denetimini getirdi (`bitti/S24.md:5-14`). Atölye bunu galeri + kanal görünümü (RGB/Alfa), mip seçici, piksel probu, modül geneli **kullanılmayan/bozuk/uyumsuz DDS** taraması ve Photo'nun bağlamlı "Düzenle" yüzeyiyle tamamlar.
6. **Düzenleme yapan her şey güvenli kayıttan geçer:** bellekte derle → geri okuyup doğrula → aynı klasörde geçici dosya + fsync → zaman damgalı yedek → atomik ad değiştirme → önbellek/3B tazeleme. Dış değişiklik (TOCTOU) varsa kayıt reddedilir. Kaydetmemiş taslak için ayrı **nesne undo** yığını, doku tuvali için ayrı **Photo/fabric undo** yığını.
7. **BRF yazma S21'e, tam veri S22'ye bağımlıdır:** S21 gelene kadar düğmeler açıkça "BRF yazıcı gelince" devre dışıdır (sahte düzenleme yok); S21 gelince **Dalga 1** (kabuk + grafik + malzeme/doku + ad/bayrak/sil/kopyala), S22 gelince **Dalga 2** (ek kareler, deri/isvelet/animasyon, çarpışma, shader içeriği, `S26` 3B paritesi), ardından **Dalga 3** (içe/dışa aktarma, LOD, mesh araçları, ses oynatıcı).
8. **LOD bugün yalnız liste filtresidir** (`model3d/index.tsx:877`); hedef: `.lodN` adından gruplama, seçici, karşılaştırma; otomatik LOD üretimi P1'dir ve GPL algoritma kopyalanmaz.

---

## 1. Bugünkü gerçek (kanıt) ve S20/S24 sonrası tablo

| Panel / yetenek | Denetimdeki durum (2026-12-19 sabahı) | Bu oturumdaki anlık görüntü | Kanıt |
|---|---|---|---|
| `assets` | 788 satır; düz dosya kartları; model→model3d, görsel→`openPhoto` (denetimde ölü), ses→OS; DDS inceleme yok | **1.335 satır** (S24 ile `DdsInspector.tsx` eklendi); `.dds` kartı DDS İnceleme açar; Görsel→DDS çubuğu (DXT1/DXT3/DXT5/BC5/RGBA8 + mip); "Proje varlıkları (assets/)" bölümü; `openPhoto` artık çalışır (S01) | `varlik.md:110`; `studio/src/panels/assets/index.tsx:24,251,350,471-477,854-859`; `bitti/S01.md`; `bitti/S24.md:11-14` |
| `model3d` | 1.214 satır; tek BRF, tek mesh taban karesi; yalnız `diffuseA`; LOD yalnız gizleme; düzenleme/kaydetme yok | **1.145 satır**; aynı davranış: `parseBrfSummary`/`parseBrfMesh`, LOD filtresi `/\.lod\d+$/i`, `frameCamera`, `flipUvV`; S01 ile Photo düğmesi görünür | `varlik.md:52,59,305`; `studio/src/panels/model3d/index.tsx:22-23,481,530-537,803,877,1053-1058` |
| `audit` | 438 satır; kayıtların `meshes/mesh` alanlarını BRF mesh'lerine, dokuları BRF malzemelerinin çözülemeyen yuvalarına, sesleri klasör seslerine bakar; `BRF_SCAN_CAP=200`; zıplama yok | **415 satır**; aynı akış (`api.tableProjectRecords`, `api.listFiles`, `api.parseBrfSummary`; `BRF_SCAN_CAP=200` satır 23, 148-150) | `varlik.md:111`; `studio/src/panels/audit/index.tsx:23,114-115,148-160,180-218` |
| `photo` | 3.434 satır; `PHOTO_PANEL_HIDDEN=true` ile gizli; fabric + Photocraft köprüsü; PNG/DDS BC1 | **3.277 satır**; S01 ile **erişilebilir** (`panels.ts:69` `PHOTO_PANEL_HIDDEN = false`, `openPhoto` çalışır); S24 backend'inde format seçimi var; Photo hâlâ BRF/malzeme bağlamı bilmez | `varlik.md:84,149-154`; `studio/src/lib/panels.ts:69`; `studio/src/store.tsx:631`; `studio/src/panels/photo/index.tsx:27-70`; `bitti/S01.md`; `bitti/S24.md:9` |
| `forge` (komşu) | 1.889 satır; tablo gezgini; varlık bağlantısı yok | **1.807 satır**; varlık bağlantısı yok (kayıt→varlık ortak dizinle çözülecek) | `varlik.md:106-110`; `studio/src/panels/forge/index.tsx` |
| BRF okuyucu | `parse_brf` tümüyle okur ama shader/body/skeleton/animasyonu atlar; deri/ek kare yalnız sayı; yazıcı yok; UTF-8 kayıplı; bölüm sırası kaybolur | S21 sürüyor; S22 yok | `BRF_BICIMI.md:396-425`; `crates/uw_studio/src/brf.rs:45-191,353-409,428-447,547-644,648-718` |
| BRF yazıcı / S21 | Yok | **S21 alındı, bitmedi** (`UW_GOREV/alindi/S21.md` var, `bitti/S21.md` yok) | `Get-ChildItem UW_GOREV/{alindi,bitti}` |
| DDS / S24 | Yalnız BC1 yazma; DXT1/3/5 + dar fallback okuma; başlık denetimi yok | **S24 tamamlandı:** `dds =0.2.0`; DXT1/3/5/BC5/RGBA8 + mip; `inspect_dds`; mip seçimli PNG; DDS İnceleme | `bitti/S24.md:3-14`; `studio/src-tauri/Cargo.toml:30-34`; `studio/src-tauri/src/image_dds.rs:517-575` |
| `uw_cli/src/assets.rs` | `assets/` klasörünü uzantı+boyut tarar; `assets.lock` üretir; Studio'dan çağrılmaz | Değişmedi; Studio'da karşılığı yok | `varlik.md:63,328`; `crates/uw_cli/src/assets.rs:109,322,615` |

**Panellerin satır sayıları (bu oturumda `Get-ChildItem ... | Measure-Object -Line`):** `assets` 1.335 (1335 = `index.tsx` + `DdsInspector.tsx`), `audit` 415, `model3d` 1.145, `photo` 3.277, `forge` 1.807 (denetimdeki eski ölçüler: 788 / 438 / 1.214 / 3.434 / 1.889; `genel_yapi.md:52-65`).

**Bugünün en kritik dört boşluğu (S23 kapsamı):**
- Modül geneli **referans grafiği, eksik/kullanılmayan/çift varlık raporu ve zıplama** yok (`varlik.md:62-64,303`).
- **BRF yazma ve düzenleme** yok; S21 bitince bu belgedeki güvenli kayıt sözleşmesiyle açılır (`varlik.md:51,301`).
- **Malzeme düzenleme ve shader içeriği** yok; yalnız seçili mesh'in `diffuseA`'sı çizilir, `diffuseB/environ/specularCoeff/specularColor` DTO'da var, UI'da yok (`varlik.md:57-59,306`; `studio/src/api.ts:210-221`).
- **3B parite** ve **içe/dışa aktarma** yok (`varlik.md:52-56,65-68,305,312-313`).

---

## 2. Hedef yapı: tek Varlık Atölyesi

### 2.1 Bölgeler ve sözleşmeler

| Bölge | İçerik | Kaynak / karar |
|---|---|---|
| **Sol katalog (240–280 px)** | `module.ini` sırası → BRF dosyaları → nesne türleri (Mesh'ler, Materyaller, Dokular, Shader'lar, İskeletler, Animasyonlar, Çarpışmalar) + modül dışı klasörler (`Textures/`, `CommonRes/`, `Resource/`, `Sounds/`, `Music/`). Sanal liste (10.000+ satır için), tüm alanlarda arama, filtre çipleri: **Tümü · Kullanılıyor · Kullanılmıyor · Eksik · Çift · Bozuk**. Satır durumu nokta/rozet: yeşil kullanılıyor, soluk kullanılmıyor, sarı eksik doku, kırmızı bozuk, mor çift. | `YERLESIM.md:352-369`; `varlik.md:192,231-233`; OpenBRF "module navigation" davranışı (`varlik.md:62`) |
| **Orta: sekme şeridi** | `3B · Doku · Materyal · İskelet · Çarpışma · Ses · Tanılama · Aktar`; sekme içi sol araç şeridi (gerekince 40–44 px), orta tuval/galeri/form. | `YERLESIM.md:349,369` (`varlik.md:188-200` ile uyum: "Gezgin" sol sütun oldu) |
| **Sağ inspector (360–480 px, sürüklenebilir)** | `[Data] [View]` + `Kullananlar (Used-by)` + `Uyarılar (n)` + `[Kayıtta aç]` (Kayıt Atölyesi/Forge) + `[Dışarıda aç]`. Data = seçili nesnenin alanları/düzenlenebilir form; View = görünüm kipleri, malzeme/doku yuvaları, istatistik, LOD seçici, cetvel/prob. | `YERLESIM.md:369`; `varlik.md:193,256-266,374-381` |
| **Alt bağlamsal şerit** | Doku seçiliyse: küçük resim + çözünürlük/biçim/mip/disk boyutu + `[Düzenle]`; ses seçiliyse dalga formu + oynatıcı + kayıt bağı; 3B'de kare/zaman çizelgesi. | `varlik.md:281-284`; `YERLESIM.md:359-365` |
| **Durum çubuğu (atölye altı)** | Son kayıt saati, kirli taslak sayısı, `⚠ n tanılama`, hedef dosya/çalışma modu, `Kaydet Ctrl+S`. | `varlik.md:284`; `YERLESIM.md:94,111` |
| **Sağ tık bağlam menüsü & komutlar** | Tüm eylemler `lib/commands.ts` kaydındaki komut kimlikleriyle (S04) üretilir; eski adlar (`Varlıklar`, `3B Model`, `Varlık Denetimi`, `Fotoğraf`) arama takma adıdır. | `YERLESIM.md:549-581`; `genel_yapi.md:193-195` |

### 2.2 Çelişki ve uyum notu: 9 sekme mi 8 sekme mi?

- `varlik.md:188-200` 9 sekme sayar: **Gezgin**, 3B, Doku, Materyal, İskelet, Çarpışma, Ses, Tanılama, Aktar.
- `YERLESIM.md:349,369` (onay bekleyen S02 kararı) "Gezgin"i **sol katalog sütunu** yapar ve 8 görüntüleyici kipi bırakır; ayrıca `Ctrl+1..8` önerir (`YERLESIM.md:623`).
- **Bu belge YERLESIM'i bağlar:** Gezgin ayrı bir sekme olmaz, sol sütun + `Kullananlar` olur; böylece katalog her sekmede görünür kalır, sekmeler arasında bağlam kaybolmaz. `Ctrl+1..8` sırası: `1` 3B, `2` Doku, `3` Materyal, `4` İskelet, `5` Çarpışma, `6` Ses, `7` Tanılama, `8` Aktar. (Eski `Ctrl+1..9` metni `varlik.md:222` bu belgeyle güncellenmiş sayılır; ayrı belge değiştirilmez.)
- **Photo:** S01 ile bugün erişilebilir tek başına tezgâh (`store.tsx:631`, `panels.ts:69`). YERLESIM kararı gereği asıl yüzey **Doku > Düzenle** içinde bağlamlı tam yüzey olur; `openPhoto(path)` **bağımsız kısayol** olarak kalır (dosya tıklaması / eski kullanıcı alışkanlığı), düzenleme kaydı 3B'yi de tazeler (`YERLESIM.md:370,398`; `varlik.md:239-245`). Bağımsız Photo yalnız dosya yoluyla açılır; malzeme/yuva bağlamı varsa Doku > Düzenle'ye yönlendirilir.
- **SCO/BRF sınırı:** `.sco` sahne dosyaları, AI mesh/terrain katmanları ve sahne yerleşimi **bu atölyenin değil Harita/Sahne Atölyesi'nin** işidir (`sahne.md:13-34`; `YERLESIM.md:450`). Varlık Atölyesi yalnız `.sco`'ların başvurduğu BRF mesh/material/doku ve `scene_props`/`scenes` kayıtlarının varlık bağını gösterir (ör. sahne prop mesh'i eksik mi). `.sco` okuma/yazma S18/S19 kapsamında kalır.

### 2.3 Genel ASCII kroki (Varlık profili, geniş düzen)

```text
+----+------------------+--------------------------------------------------------------------------+----------------------+
| A  | DOSYALAR         | VARLIK ATOLYESI                                                          | INSPECTOR            |
| K  | v Resource       | [3B] [Doku] [Materyal] [Iskelet] [Carpisma] [Ses] [Tanilama*] [Aktar]    | [Data] [View]        |
| T  |   sword.brf      | [Ara: nesne / doku / kayit...]  modul: my_mod/module.ini   [Dogrula F5]  | Ad: sword_mesh       |
| I  | v Textures       | [Tumu][Kull.][Kullanim disi][Eksik][Cift][Bozuk]     3 dugum 2 uyari     | Bayrak: 0x20000 ham  |
| V  |   sword.dds      |--------------------------------------------------------------------------| Materyal: sword_mat  |
| I  | v Sounds         | KATALOG (240-280px)   |  GORUNTULEYICI (3B / tab)         | Doku yuvalari        |
| T  |   hit.wav        | v Resource/           |  +---------------------------------+  |  diffuseA [x][>]     |
| E  |                  |   v weapons/          |  |   three.js viewport             |  |  diffuseB [none]     |
| 44 |                  |     mesh  lod0  (kull)|  |   Orbit + WASD; doku/tel kafes  |  |  bump     [ ]        |
| px |                  |     mesh  lod1  (kull)|  |   normaller / anim / X-ray      |  |  environ  [none]     |
|    |                  |     mat   sword_mat   |  +---------------------------------+  |  specular [x]        |
|    |                  |     tex   sword.dds   |  [<][>] kare 12/40 [play/duraklat] |  coeff 8.0  rgb ...  |
|    |                  | v bodies/ v skeletons |  ------ alt serit: doku/ses ------  | flag'ler (cozulmus)  |
|    |                  | v anims/              |  [kucuk resim] 1024x1024 DXT1 mip10 | Kullananlar (Used-by)|
|    |                  | > Kullananlar         |  [Duzenle] [Disarida ac] [DDS ▾]    | 3 kayit -> Kayitta ac|
|    |                  |   (kullanim zinciri)  |                                     | Uyarilar (2)         |
|    |                  | Filtre: [x] kullanilmiyor                                                   | [Kaydet Ctrl+S] (S21)|
+----+------------------+--------------------------------------------------------------------------+----------------------+
| ALT: Doku: [kucuk resim] 1024x1024 DXT1 mip 10 (5.4 MB) [Duzenle] [DDS Incele]  | durum: son kayit 14:02 · kirli 0 · ⚠ 4 |
+-------------------------------------------------------------------------------------------------------------+
```

### 2.4 Üst araç çubuğu ve komut düğmeleri

| Grup | Düğmeler | Davranış / kaynak |
|---|---|---|
| **Araç çubuğu (3B)** | `Kip ▾` (Doku · Tel kafes · Normaller · Köşe rengi · İskelet çizgileri · Rigging renkleri · Çarpışma X-ray), `LOD ▾` (`Hepsi · lod0 · lod1… · Otomatik`), `Karşılaştır (M)`, `Referans gizle (Space)`, `Cetvel`, `Prob XYZ`, `Izgara/Zemin`, `UV çevir` | `varlik.md:202-224,256-266`; bugünkü `flipUvV` (`model3d:1053-1058`) korunur; S26 kapsamı |
| **Düzenleme (sekme bağlamı)** | `[+] Yeni/Yapıştır`, `[Kopyala Ctrl+C]`, `[Kes Ctrl+X]`, `[Çoğalt Ctrl+D]`, `[Sil Del]`, `[Yeniden adlandır F2]`, `[Geri al Ctrl+Z]`, `[Yinele Ctrl+Y]` | S21 gelince ad/bayrak/malzeme/nesne düzeyinde; tam nesne türleri S22 sonrası; onay diyaloğu ve yedek zorunlu (§8) |
| **Kaydet / doğrula** | `[Doğrula F5]`, `[Kaydet Ctrl+S]` (kirli sayısı rozetli), `[Yedekler…]` | `Ctrl+S` yalnız etkin düzenleme bağlamını kaydeder (YERLESIM §7.1); değişiklik yoksa pasif; S21 yoksa neden açıklamalı devre dışı |
| **Dosya** | `[Module.ini seç ▾]`, `[Yenile]`, `[Dışarıda aç]`, `[Kaynak / Kayda git]` | Çalışma alanı kökünde `module.ini` yoksa kullanıcı seçer / "modül kökü belirlenemedi" açık mesajı; kurallar uydurulmaz |

### 2.5 Sekme ASCII krokileri

**(a) 3B sekmesi** (S26 paritesi hedefi):

```text
+---------------------------------------------------------------------------------------------+
| [3B] Doku Materyal Iskelet Carpisma Ses Tanilama Aktar      [LOD▾ lod0] [Kip▾ Doku] [M]     |
+-------------------------+-------------------------------------------------+-----------------+
| SAHNE AGACI             |                                                 | [Data][View]    |
| v sword.brf             |              three.js viewport                   | Secili: sword_0 |
|   [x] sword_0 (mesh)    |       +-----------------------------------+       | - ucgen 2.480   |
|   [x] sword_lod1        |       |   doku kapli / tel kafes / norm.  |       | - kose 1.420    |
|   [ ] sheath_0          |       |   [WASD gezin] [F odakla]         |       | - bbox 0.8x0.1  |
| v iskelet               |       +-----------------------------------+       | - LOD: lod1     |
|   [ ] skel_human        |   +- cetvel/prob: X 0.12 Y -0.04 Z 0.08 --+       | - malz: sword_m|
| v animasyon             |   | kutu: 0.00 .. 1.00 m                   |       | [Karsilastir M] |
|   [ ] walk / attack     |   +----------------------------------------+       |                 |
| [ ] carpisma X-ray      |   ----- zaman cizelgesi: [play/duraklat] <> ---   | Kullananlar     |
| (>= coklu secim; M ile  |   kare 12/40   hiz 1.0x   dongu [x]              | items: itm_sword|
|  yan yana/birlesik)     |   uyari seridi: ⚠ doku yok: 3 yol denendi        | [Kayitta ac]    |
+-------------------------+-------------------------------------------------+-----------------+
```

- **Doku yokluğu:** düz renk değil damalı (checkerboard) doku + "hangi yollar arandı" mini tanısı (OpenBRF mini-diagnostic davranışı; `varlik.md:61,233`).
- **Köşe rengi:** dosyadaki `u32` ham korunur; `api.ts:244` "R,G,B,A" der, `BRF_BICIMI.md:247,381` (R4) OpenBRF'in `B,G,R,A` (D3DCOLOR) gibi işlediğini ve oyun deneyinin gerekli olduğunu söyler. Görüntüleyicide "renk kanalı: dosya sırası (varsayılan) / BGRA (deneysel)" test anahtarı olur, varsayılan ham sıradır; oyun kanıtı olmadan bir kural kesinleşmez.
- **Animasyon / ek kareler:** S22 veri modeli gelene kadar sekme iskelet/animasyon listelerini ve uyarıları gösterir, oynatıcı "veri modeli S22 gelince" der (sahte oynatma yok).

**(b) Doku sekmesi (galeri + denetçi; S24 üstü):**

```text
+---------------------------------------------------------------------------------------------+
| 3B [Doku] Materyal Iskelet Carpisma Ses Tanilama Aktar      [Ara: doku...] [Tumu▾][Gorunum▾] |
+------------------------------------------+--------------------------------------------------+
| GALERI (sanal izgara)                    | secili: plate_diffuse.dds                        |
| +--------+ +--------+ +--------+         | +----------------------------------------------+ |
| | thumb  | | thumb  | | thumb  |         | | [RGB] [Alfa] [Ikisi]   mip [0 v] 1:1 [Lupe]  | |
| |1000.dds| |plate   | |sword   |         | |              doku onizleme                   | |
| |1024x1024| |DXT5** | |DXT1    |         | +----------------------------------------------+ |
| |kull. 3 | |kull. 0 | |kull. 2 |         | piks (x,y): (124, 309) RGBA(180, 92, 40, 255)     |
| +--------+ +--------+ +--------+         | Bicim: DXT5 (BC3)  Boyut: 1024x1024  Mip: 10/10   |
| (rozet: kullanim / eksik / bozuk /       | Disk: 1.398.272 bayt  DX10: hayir  Warband: uyumlu|
|  Warband uyumsuz / cift ad)              | Dosya: Textures/plate_diffuse.dds                |
|                                          | Kullanan: mat plate_armor (diffuseA)  [>]        |
| [Gorsel -> DDS: dosya sec | bicim v | mip] | [Duzenle (Photo)] [DDS->PNG] [PNG/JPEG/TGA disa] |
|                                          | Uyarilar: (0)                                    |
+------------------------------------------+--------------------------------------------------+
```

- **DDS İnceleme S24'ten gelir:** biçim/boyut/mip/bayt/dx10/warbandCompatible/warnings; mip seçici; seçili mipi DDS→PNG aktarma (`DdsInspector.tsx:27-40`; `bitti/S24.md:8-12`). **Kanal görünümü (RGB / Alfa / ikisi), piksel probu, modül geneli başlık denetimi** bu tasarımda eklenir.
- **Biçim okuma genişliği:** S24 `dds::Decoder` ile DXT1/3/5, BC5, sıkıştırılmamış, DX10 tek-2B biçimleri okur; küp/hacim/dizi reddedilir (`bitti/S24.md:7`). PNG/JPG/BMP/TGA/DDS `image` ile; WebP/GIF seçicide görünse de backend tutarlılığı `image` feature genişletmesiyle (webp/gif/tiff/ico) kapanır (`varlik.md:82,319`; `image.md:40` raporu üzerinden).

**(c) Doku > Düzenle (Photo gömülü tam yüzey):**

```text
+---------------------------------------------------------------------------------------------+
| plate_diffuse.dds · malzeme plate_armor · yuva diffuseA · 1024x1024 DXT5   [3B'ye don] [Kaydet ▾]|
+----------------------+---------------------------------------------------+--------------------+
| [Katmanlar][Araclar] |  fabric.js tuvali (mevcut Photo paneli korunur)   | OZELLIKLER         |
| Katman listesi       |  firça/sekiz/duzenle/filtre/crop/dondur...        | opaklik, filtre    |
| + / sil / goz / kilit|                                                   | ------------------ |
| ____________________ |                                                   | KAYDETME           |
|                      |                                                   | bicim [DXT5 v]     |
|                      |                                                   | mip [x] tam zincir |
|                      |                                                   | [x] kaydet + 3B    |
|                      |                                                   | tazele             |
|                      |                                                   | [Onceki hali geri] |
|                      |                                                   | [Orijinalle        |
|                      |                                                   |  karsilastir]      |
|                      |                                                   | [Photocraft'ta ac] |
+----------------------+---------------------------------------------------+--------------------+
```

- Üst bağlam şeridi: "`<ad>.dds` · malzeme `<M>` · yuva `<diffuseA>`" — kullanıcı hangi dosyayı, hangi malzemenin hangi yuvası için düzenlediğini görür (`varlik.md:239-245,288-290`).
- **Kaydetme sihirbazı:** DXT1 / DXT3 / DXT5 / BC5 / RGBA8 + mip zinciri; kayıpsız/lossy uyarısı (DXT1 1-bit alfa, BC5 iki kanal vb. mevcut dürüstlük bildiriminden gelir, `varlik.md:242-243`). Kaydet öncesi atomik yedek; kaydet sonrası 3B önizleme kendiliğinden tazelenir (bugünkü `detail`/`sceneReady`/`flipUvV` bağımlılığı kırılır, `varlik.md:152-154`). Photocraft ayrı penceredir, gömülmez (`photo/index.tsx:17-21`).

**(d) Materyal & Gölgelendirici sekmesi:**

```text
+---------------------------------------------------------------------------------------------+
| 3B Doku [Materyal] Iskelet Carpisma Ses Tanilama Aktar   [Ara: malzeme...]  [+ Yeni] [Kopyala]|
+--------------------------------------+------------------------------------------------------+
| MALZEME LISTESI (sanal)              | mat: plate_armor        [Kaydet Ctrl+S] [Geri al]    |
| > plate_armor   shader: std_mapped   | +--------------------------------------------------+ |
|   sword_metal   shader: specular     | | Ad [plate_armor]   Shader [std_mapped v]         | |
|   horse_hair    shader: std_lin      | | Bayraklar: 0x00000030  [x] no_fog [ ] no_lighting| |
|                                      | | [x] specular_enable ... (ham bayrak [0x...])     | |
| GOLGELENDIRICI (salt-okur + S22)     | | Karisim: 0 opaque v   Alfa test: 0 yok v         | |
| shader | bayrak | teknik | secenek    | | Render sirasi: 0  [ ] invert_bumpmap              | |
|                                      | +--------------------------------------------------+ |
| KULLANILAN MESH'LER                  | Doku yuvalari (doku adi otomatik tamamlar)           |
| plate_armor_1, plate_armor_2 [>]     |  diffuseA [plate_diffuse.dds     v] [x] [onizle]     |
|                                      |  diffuseB [none                  v] [ ]               |
|                                      |  bump     [plate_normal.dds      v] [x]               |
|                                      |  environ  [none                  v] [ ]               |
|                                      |  specular [plate_spec.dds        v] [x]               |
|                                      |  coeff [8.0]  RGB [0.80] [0.80] [0.80]  [Renk sec]   |
|                                      | [Aninda 3B onizleme]                                 |
+--------------------------------------+------------------------------------------------------+
```

- Düzenlenen alanlar `BRF_BICIMI.md §5` ile birebir: `name, flags, shader, diffuse_a, diffuse_b, bump, environ, specular, coeff, spec_rgb` (`BRF_BICIMI.md:125-140`). Boşaltılan yuva **`"none"`** yazılır; `specular` asla 0 uzunlukta yazılmaz (`BRF_BICIMI.md:167-171,382`). Düzenlenmemiş string'ler birebir korunur (büyük/küçük harf, `.dds`, `none`).
- **Bayrak gösterimi:** bilinen bitler etiketli kutudur (`no_fog`, `no_lighting`, `dont_block_light`, `no_z_write`, `no_depth_test`, `specular_enable`, `uniform_lighting`, `transparency` 3 bit, `auto_normalize_normals`, `alpha_test` 2 bit, `render_first`, `origin_at_camera`, `combine_meshes`, `warband_combine_low_poly_meshes`, `render_order` 4 bit işaretli, `invert_bumpmap`); **gizli/tanınmayan bitler ham sayı kutusunda korunur** ve kaydederken sıfırlanmaz (`BRF_BICIMI.md:142-165,390`). Gizli bit 7 (15 malzemede) gibi gerçek veriler silinmez.
- **Ad değişimi:** malzeme adı değişince bu malzemeyi kullanan mesh'lerin `material_name` alanları tek işlemde güncellenir; çakışan yeni ad varsa reddedilir veya "birleştir/uyarı" sorulur (R14, `BRF_BICIMI.md:391`). Aynı adlı iki malzeme varsa çift-varlık uyarısı verilir; ilk girenin kazandığı hızlı tarayıcı (`BRF_BICIMI.md:172`) yüzünden kullanıcıya hangi bölümün/kaydın etkin olduğu açıkça yazılır.
- **Shader:** S22'ye kadar yalnız okuma (ad, bayrak, `requirements`, `technique`, alternatifler, 16 baytlık seçenekler; `BRF_BICIMI.md:93-121`). Yeni shader varsayılanı `requirements=0, technique=ad, bayrak=0, tek seçenek map=0,color_op=2,alpha_op=1,flags=0` (`BRF_BICIMI.md:120`). Düzenleme P2; önce okuma/denetim.
- **Önizleme:** malzeme formu değişince 3B'deki ilgili mesh'ler anında güncellenir (henüz kaydetmeden taslak önizlemesi); kaydetmeden ayrılınca taslak korunur, "Kaydetmeden çık?" sorulur.

**(e) Tanılama sekmesi:**

```text
+---------------------------------------------------------------------------------------------+
| 3B Doku Materyal Iskelet Carpisma Ses [Tanilama] Aktar   [Dogrula F5] [Tumu][Yalniz bu dosya] |
+---------------------------------------------------------------------------------------------+
| 87 bulgu: 12 hata · 28 uyari · 47 bilgi        [Tumunu sec] [CSV kopyala] [Filtrele: .....]  |
|---------------------------------------------------------------------------------------------|
| ! HATA  eksik doku      plate_diffuse.dds   mat plate_armor/diffuseA   Textures/ aradi: 3 yol|
|         -> [Doku'da ara] [Nelere bakildi]                                       [Kayitta ac]|
| ! HATA  eksik mesh      itm_sword_mesh      items: itm_sword (items.uw:41)        -> [Kayitta ac]|
| ! HATA  bilinmeyen      mat ghost_mat       Resource/old.brf mesh old_0             -> [3B]    |
| u UYARI kullanilmayan   old_sword_lod2      Resource/old.brf; hicbir kayit/malzeme kullanmiyor|
| u UYARI cift nesne      swordsman           Resource/a.brf + Resource/b.brf (ilk: a.brf)   |
| u UYARI module.ini sira x_pack.brf, uses y_pack (y sonra geliyor; kural kit/Native'den)     |
| i BILGI dds uyumsuz     legacy_ui.dds       DX10 basligi; Warband DX9 kullanmaz            |
| i BILGI kullanilmayan   unused_icon.dds     Textures/unused_icon.dds; not: UI/script kullanabilir|
+---------------------------------------------------------------------------------------------+
```

- **Tarama kapsamı ve tavan:** `BRF_SCAN_CAP = 200` kaldırılır; büyük modüller için ilerleme çubuğu, iptal, dosya başına özet önbelleği (mtime+boyut) ve sonuçların artımlı gösterimi. `list_files` derinlik 16 / 100.000 kayıt sınırı (`varlik.md:72`) aşan klasörlerde açık "tarama sınırı" notu görünür.
- **Zıplama:** her satır hedef bağlamı taşır (`{tab, path, mesh/material/texture, record}`); `Kayıtta aç` Kayıt Atölyesi/Forge'a `{table, id, file, line}` ile gider (`YERLESIM.md:63`); eksik doku satırında "aranan yollar" listesi vardır (OpenBRF mini-diagnostic karşılığı; `varlik.md:61,233`).

**(f) Ses sekmesi (P1):**

```text
+---------------------------------------------------------------------------------------------+
| 3B Doku Materyal Iskelet Carpisma [Ses] Tanilama Aktar     [Ara: ses...] [Tumu: ses|muzik]  |
+-------------------------------------+-------------------------------------------------------+
| SES & MUZIK DOSYALARI               | hit_sword.wav   [Oynat ▶] [Duraklat] [Dongu x]        |
| > hit_sword.wav  0:00 / 0:04  WAV   | [=========================================] 0:01 / 0:04 |
|   battle_music.ogg 1:42  OGG       | dalga formu: peak/RMS cizimi                          |
|   ambient_wind.wav  0:22  WAV      | Ses [----o----]  Hiz [--o-----] 1.00x                  |
|                                     | Bicim: PCM 16-bit 44100 Hz mono  Disk: 352 KB         |
| BAGLI KAYITLAR                     | Kullanan: sounds snd_sword_hit [Kayitta ac]            |
| sounds: snd_sword_hit [Kayitta ac] | [WAV disa aktar] [Dosyayi degistir] [Disarida ac]     |
|                                     | Not: .snd bicimi henuz cozulemiyor (dogrulanmadi)     |
+-------------------------------------+-------------------------------------------------------+
```

- Bugün ses yalnız dosya kartıdır ve dış uygulamada açılır (`varlik.md:94-100`). Hedef: uygulama içi oynat/duraklat/seek/ses/hız/döngü + PCM'den peak/RMS dalga formu + format/örnekleme/kanal/süre (`rodio.md` raporu P1; `varlik.md:314`). `.snd` için ya ayrı çözücü (biçim doğrulanmadı, `varlik.md:348-350`) ya da açık "henüz çözülemiyor" mesajı; yanlış "çalınamaz/çalar" izlenimi verilmez.
- **Lisans:** `rodio` MIT/Apache; varsayılan decode yolu Symphonia (MPL-2.0) olduğundan `default-features = false` + izinli decoder seti (ör. hound/wav, minimp3/mp3, claxon/ogg; her biri lisans denetiminden geçer) seçilir; Symphonia MPL kural gereği bağımlılık yapılmaz (`ozet_studio_varlik.md:68-69`; `varlik.md:314`). Lisans kararı ve `THIRD_PARTY_NOTICES.md` kaydı S25'te bağımlılık eklenmeden önce verilir.

**(g) İskelet & Çarpışma & Aktar sekmeleri (özet krokiler):**

```text
ISKElet                            CARPISMA                            AKTAR
+----------------------------+     +----------------------------+     +----------------------------+
| Iskelet: skel_human (20)   |     | Body: bo_sword_0           |     | Yukle / Kaydet             |
| v kok (-1)                 |     | v composite (2)            |     |  Kaynak: [secilen mesh v]  |
|   v pelvis                 |     |   manifold: 18 kose, 12    |     |  Hedef:  [obj ▾] [BRF ▾]   |
|     v abdomen              |     |     poligon (ori -1/+1)    |     |  Eksen: [Y yukari v]       |
|       > chest              |     |   capsule: r 0.04          |     |  Olcek: [1.0]  [x] normal  |
| Animasyonlar: walk, attack |     | [X-ray 3B'de] [Duzenle]    |     |  [x] dokulari kopyala      |
| [play ▶] [<] kare 3/24 [>] |     | [Mesh'ten body uret (P1)]  |     |  [x] uv/teget (Warband)    |
| Agirlik denetimi: 4/4      |     | [OBJ ice/disa (P1)]        |     |  [ ] var olani ez (onayli) |
| (S22 veri modeli gerekir)  |     | (S22 veri modeli gerekir)  |     | [Onizle] [Uygula] [Gecmis] |
+----------------------------+     +----------------------------+     +----------------------------+
```

- **İskelet:** kemik ağacı, ebeveyn/dinlenme konumu, animasyon listesi + zaman çizelgesi; rigging transfer/reskeletonize/normalize P1-P2 (`varlik.md:318`; S22 + S26/S27).
- **Çarpışma:** `composite/sphere/capsule/face/manifold` ağacı, poligon yönü `ori` (-1/+1) ve bayraklar ham; X-ray overlay; primitif ekle/düzenle/sil, mesh'ten body üretme, auto-quadrangulation, transform/merge, OBJ içe-dışa P1 (`varlik.md:317`; `BRF_BICIMI.md §7`). `bf_barrier_*`, `bf_no_collision` vb. bit etiketleri `BRF_BICIMI.md:311-327` tablosundan gelir; hitbox üst baytları korunur.
- **Aktar:** matris §7'de; her işlem "kaynak → hedef → seçenekler → önizleme → uygula" ve iş kuyruğu (UI donmaz); hedef dosya varsa üzerine yazma onayı + yedek.

---

## 3. Modül referans grafiği (P0-3)

### 3.1 Düğümler ve kenarlar

| Düğüm türü | Kaynak | Kimlik / not |
|---|---|---|
| Modül | `module.ini` (çalışma alanı kökünde, yoksa kullanıcının seçtiği) | Satır sırası; yorum ve satır sonu yorumu Viking Conquest vakası gibi gerçek dosyalarda görüldü (`openbrf-redux.md:20`) → parser yorum/satır sonu toleranslı, bilinmeyen anahtar **korunur/hata vermez**. Anahtar adları kitten/Native `module.ini`'den okunur; bu tasarımda uydurulmaz. |
| BRF dosyası | `Resource/**/*.brf` + modül klasöründeki diğer BRF'ler | Dosya yolu, boyut, mtime, rfver, bölüm sayıları, uyarılar; `module.ini` sırası (yüklenen dosyalar) + "listede olmayan BRF" bilgisi |
| Nesne | `crates/uw_studio/src/brf.rs` bölümleri → tam model S22 sonrası | `Mesh`, `Material`, `Texture` (BRF `texture` bölümü), `TextureFile` (.dds/png dosyası), `Shader`, `Skeleton`, `Animation`, `Body` |
| Kayıt | `.uw` projesi (`table_project_records`) — items, scene_props, scenes, sounds, music, troops | `{table, id, file, line}`; aynı dizin Kayıt Atölyesi/Forge ile paylaşılır (`varlik.md:181`; `YERLESIM.md:62`) |
| Dosya | `Textures/`, `CommonRes/`, `Resource/`, `Sounds/`, `Music/` | Uzantı + boyut + mtime; doku için başlık özeti (S24 `inspect_dds` sonucu önbelleklenir) |

| Kenar | Kaynak alan → hedef | Örnek |
|---|---|---|
| `mesh → material` | `BrfMesh.material_name` → aynı BRF'de malzeme, yoksa kardeş BRF'de (mevcut `resolve_brf_sibling_materials`, `studio/src-tauri/src/brf.rs:282-387`) | `sword_0 → sword_mat` |
| `material → shader` | `BrfMaterial.shader` → shader kaydı | `sword_mat → std_mapped` |
| `material → texture slot` | `diffuse_a / diffuse_b / bump / environ / specular` (`"none"` boş sayılır) → doku çözümü | `sword_mat.diffuseA → sword.dds` |
| `brf texture → dosya` | `texture` bölümü adı → dosya çözümü | `reference.brf texture "plate.dds" → Textures/plate.dds` |
| `mesh → skeleton` | Deri grupları `bone_id` + aynı/kardeş BRF iskeleti (S22 sonrası) | `body_armor → skel_human` |
| `record → mesh/texture/sound/body` | `items.meshes`, `scene_props.mesh_name`, `scenes.mesh_name/body_name`, `sounds`/`music` örnek listeleri | `itm_sword → sword_0` |
| `record → record` | Örn. item mesh listesi, scene chest_troops, sounds→records | Kayıt grafiği Kayıt Atölyesi'yle ortak |

- **Doku çözümleme sırası (hedef):** birden çok aday yol denenir (BRF'in yanındaki `<ad>`, `<brf>/../Textures/<ad>`, `<brf>/Textures/<ad>` — bugünkü üç yol, `studio/src-tauri/src/brf.rs:624-641`; buna ek modül kökü `Textures/`, `CommonRes/`, `module.ini`'nin bildirdiği klasörler). Her denemede aday yol + bulundu/bulunmadı kaydı tutulur; "eksik doku" satırında kullanıcıya **aranan tüm yollar** gösterilir. Warband'ın kesin arama sırası ve `module.ini` doku anahtarları bu incelemede **doğrulanamadı**; S25'te Native/kit `module.ini` + oyun deneyiyle sabitlenir, o zamana kadar sıra "bilinen yollar + kullanıcıya açık liste" olarak sunulur.
- **Kardeş BRF malzeme çözümü** bugünkü haliyle korunur: aynı klasördeki diğer BRF'lerden en fazla 64 dosya (`varlik.md:61`); hedef tüm modül genelini tek grafikte çözmek, çözülemeyeni "eksik/bilinmiyor" diye işaretlemektir.

### 3.2 Bulgu türleri (tek `Diagnostic` şeması)

| Kod | Önem | Anlam | Zıplama |
|---|---|---|---|
| `record.missing_mesh` / `missing_texture` / `missing_sound` | hata | Kayıt bir varlığı istiyor, hiçbir BRF'de/klasörde yok (mevcut `audit` kontrolü genişletilir; `audit/index.tsx:32-39,180-218`) | Kayıt satırı → Kayıt Atölyesi / varlık → sekme |
| `brf.missing_material` | hata/uyarı | Mesh'in malzemesi aynı veya kardeş BRF'de yok (`brf.rs:440-474`) | 3B mesh |
| `brf.missing_texture_file` | hata | Malzemenin dolu yuvalarından biri diskte bulunamadı; hangi malzeme/yuva + aranan yollar | Doku / Materyal |
| `brf.unknown_shader` | uyarı | Malzemenin shader adı tanımlı değil | Materyal |
| `brf.mesh_index` / `brf.section` / `brf.rgltag` | hata | Ayrıştırma hatası (S20 hata türleri; `BRF_BICIMI.md §6-10`); dosya 3B'de açılmaz, satır tıklanınca bayt konumu gösterilir | 3B hata kartı |
| `brf.flag_anomaly` | uyarı | Standart dışı mesh/malzeme bayrağı, `rfver != 1`, eksik `end`, boş `specular` (mini.brf), `requirements != 0` gibi bilgi notları (ham korunur; `BRF_BICIMI.md:374-392`) | nesne Data |
| `graph.unused_object` | bilgi/uyarı | Mesh/material/texture/shader/skeleton/anim/body hiçbir kayıttan veya kullanılan nesneden erişilemiyor | nesne → 3B/Materyal |
| `graph.unused_dds` / `unused_brf` | bilgi | Doku dosyası hiçbir malzeme yuvasında yok; BRF hiçbir kayıt/malzeme tarafından çözülmüyor. **Not:** UI/script/menu dosyaları da kullanabilir; otomatik silme yoktur (`varlik.md:63`) | Doku / 3B |
| `graph.duplicate_object` | uyarı | Aynı adlı nesne birden çok BRF'de veya aynı BRF'de yinelenen bölümde; hangi tanımın etkin olduğu yazılır | İlk/son tanım karşılaştır |
| `graph.duplicate_texture_file` | uyarı | Aynı adlı doku farklı arama yollarında (biri diğerini gölgeler) | Doku |
| `graph.duplicate_record` | uyarı/hata | Aynı id'li kayıt (ör. çift item) | Kayıt Atölyesi |
| `module.order` | uyarı | `module.ini` sırasına bağlı kullanım (OpenBRF "uses X, which appears later" davranışı; `varlik.md:64,199`) | `module.ini` satırı |
| `dds.compat` | bilgi/uyarı | DX10 başlığı, NPOT (2'nin kuvveti değil), tek/eksik mip, klasik olmayan biçim, Warband DX9 uyumu (S24 `inspect_dds` uyarıları; `bitti/S24.md:8`) | Doku DDS İnceleme |

- **"Çift varlık" tanımı:** (a) aynı adla iki BRF nesnesi (mesh/material/texture/shader/skeleton/anim/body), (b) aynı adla iki dosya (doku/ses), (c) aynı id ile iki kayıt. Aynı adlı iki malzeme hızlı tarayıcıda ilk girenin kazandığı yerdir (`BRF_BICIMI.md:172`); grafik hangisinin etkin olduğunu ve diğerini açıkça gösterir.
- **Temizlik eylemi yoktur:** kullanılmayanları "Temizle" P2'dir; dosya silme yalnız açık onayla ve **Geri Dönüşüm Kutusu'na** (görev bankası kuralı); BRF içi silme yedekli atomik kayıttan geçer.
- **Tek backend sözleşmesi (öneri):** `assets_graph_scan(workspace, module_ini?) -> AssetGraph`; `assets_graph_query(node_id, direction: "used_by"|"uses", depth)`; `assets_validate(workspace, scope)`; sonuçlar `workspace` + dosya parmak izi anahtarıyla paylaşılan store'da tutulur; bir panelde kaydedince grafik/diğer paneller bayat kalmaz (`YERLESIM.md:68`).

### 3.3 "Neden görünmüyor?" yardımcısı

Kullanıcı bir item'ın oyunda görünmediğini sorduğunda Tanılama satırından tek tıkla şu zincir gösterilir:
`kayıt (items.uw:41, itm_sword) → meshes[0] "sword_0" → BRF Resource/weapons.brf (bulundu) → malzeme sword_mat (bulundu) → diffuseA "sword.dds" → Textures/ arandı (yok) → 3 aday yol denendi → öneri: dosyayı ekle veya yuvayı düzelt`.
Bu zincir hem "Kullananlar" sekmesinin tersi (Used-by) hem de Tanılama'nın zıplama kaynağıdır.

---

## 4. 3B görüntüleyici ve düzenleme (P0-5; S26 + S25)

| Özellik | Hedef | Aşama / not |
|---|---|---|
| Sahne ağacı, çoklu seçim, göz/gizle, kilit, sırala | Seçili BRF veya modülün mesh/is peers/skeleton/anim/body düğümleri; çoklu seçim yan yana/birleşik karşılaştırma (`M`) | S26; `varlik.md:193,305` |
| Görünüm kipleri | Doku, tel kafes (`G`), normaller (`N`), teğetler, köşe rengi, iskelet çizgileri, skin ağırlık renklendirmesi, alpha/cutout, bump/spec yaklaşığı, ışık/zemin, ızgara | S26; `varlik.md:305`; three.js zaten bağımlılık (MIT, `studio/package.json`) |
| PBR/gerçek shading sınırı | three.js `MeshStandardMaterial` ile yaklaşık görüntüleme; Warband'ın DX9 shader/teknik anlamı birebir taklit edilemez | **doğrulanamadı**; oyun içi görünüm oyun deneyiyle kıyaslanır |
| Doku bulunamazsa | Checkerboard + "aranan yollar" tanısı | `varlik.md:233`; S26 |
| LOD | `.lodN` gruplama, `L▾` seçici, karşılaştırma; bugünkü `LOD gizle` davranışı seçenek olarak kalır | `model3d:877`; S26 |
| Animasyon / ek kare | Zaman çizelgesi, oynat/duraklat/adım/döngü/hız; vertex-anim kare oynatıcı | S22 verisi gerekir; S26 |
| İskelet / rigging | Kemik çizgileri, referans skin (`Space`), ağırlık renklendirmesi | S22 + S26/S27 (giydirme S27) |
| Çarpışma / hit-box | X-ray overlay, parça seçimi | S22 + S26 |
| Cetvel / prob / kamera | `F` odakla çerçevele (mevcut `frameCamera`), `WASD` (+`Shift`) serbest gezinme, OrbitControls, cetvel (iki nokta arası mesafe), prob XYZ | `model3d:481-517`; `varlik.md:206-208`; S26 |
| Düzenleme araçları | Normalleri/teğetleri yeniden hesapla, birleştir, yüz çevir/backface, köşe rengi/HSB, ambient occlusion, aynala/ölçekle/döndür, UV dönüşümü, adapt-to-res, "feminization" → **P1/P2** | `varlik.md:312`; GPL kod kopyalanmaz, formüller/uygulama kendi kodumuz; S25 sonrası ayrı iş |

- Bugünkü `model3d` yalnız tek mesh taban karesini çizer ve `brfThree.ts` doku olarak `diffuseA`yı `MeshStandardMaterial` üstüne koyar (`varlik.md:52,59`; `studio/src/lib/brfThree.ts:67-138`). S26 bunu yukarıdaki tabloya çıkarır; S25 atölye kabuğu/veri bağı S26'dan önce gelirse 3B sekmesi bugünkü yetenekle açılır, parite adım adım eklenir.

---

## 5. Doku denetçisi ve düzenleme (P0-4; S24 üstü)

### 5.1 S24'ün teslim ettikleri (yeniden yazılmaz, üstüne eklenir)

- `dds =0.2.0` (MIT OR Apache-2.0) eklendi; `default-features=false` (`studio/src-tauri/Cargo.toml:30-34`; `bitti/S24.md:4`).
- Klasik D3D9 başlıklı yazma: DXT1/BC1, DXT3/BC2, DXT5/BC3, BC5/ATI2, RGBA8; tam mip veya `:nomip`; eski `"dds"` çağrısı bayt-eşit DXT1 (`bitti/S24.md:6,10`).
- Okuma: `dds::Decoder` tek-2B biçimleri (DX10 dahil), seçilen mip RGBA8; küp/hacim/dizi reddi (`bitti/S24.md:7`).
- `inspect_dds`: `width/height/format/fourcc/dx10/flags/caps/declaredMipCount/mipCount/levels/dataBytes/fileBytes/expectedMaxMips/warbandCompatible/canPreview/warnings` (`studio/src/panels/assets/DdsInspector.tsx:15-40`; `studio/src-tauri/src/image_dds.rs:517-575`; `bitti/S24.md:8`).
- `convert_image_to_png_data_url` isteğe bağlı `mip`/`info`; `write_image_file` biçimleri; atomik yazım (`bitti/S24.md:9-10`).
- `assets` paneli DDS İnceleme + Görsel→DDS çubuğu (`assets/index.tsx:350,854-859`; `bitti/S24.md:11-14`).

### 5.2 Atölyenin ekleyecekleri

| Özellik | Ayrıntı | Öncelik |
|---|---|---|
| Doku galerisi | Sanal ızgara; küçük resim (arka planda/basamaklı üretim, önbellek), ad, çözünürlük, biçim, mip sayısı, disk boyutu, kullanım sayısı rozeti; arama/tür/biçim/durum filtresi | P0 (S25) |
| Kanal görünümü | RGB · Alfa · İkisi (OpenBRF `RGB` / `Alpha` / `Alpha Transparency` karşılığı; `varlik.md:60,199`); alfa maskeleme önizlemesi | P0 (S25) |
| Mip seçici + piksel probu | Mip seviyesi seçimi ve büyütmeli önizleme (S24 mip okuması hazır); imleç altında `(x,y)` ve `RGBA` değeri | P0 (S25) |
| Doku başlık denetimi | S24 `inspect_dds` raporu Doku sekmesi + Tanılama `dds.compat` satırları | P0 (S25) |
| Modül geneli doku taraması | Kullanılmayan DDS, aynı adlı gölge dosyalar, Warband uyumsuz başlık, boş/0 bayt dosya, kayıp doku (malzeme yuvaları) | P0 (S25) |
| Düzenle (Photo gömme) | `Doku > Düzenle` bağlamlı tam yüzey; kaydet biçim seçimi S24 backend'ine bağlanır; kaydet sonrası yedek + 3B tazeleme + "orijinalle karşılaştır" | P0 (S25) |
| Dışa aktarma | DDS→PNG (S24), ayrıca PNG/JPEG/WebP/TGA dışa aktarma; hedef seçici | P1 |
| Görsel okuma genişliği | `image` feature: webp/gif (seçicide var, backend'de yok tutarsızlığı; `varlik.md:82`), TIFF/ICO/PNM/QOI; SVG için `resvg`/`tiny-skia` (Apache/MIT/BSD, güvenlik sınırları: 1M öğe/1 GiB SVGZ; `resvg.md:34,37`) | P1 |
| PNG optimizasyonu | `oxipng` (MIT) isteğe bağlı alt süreç/opsiyon, `--dry-run` kazanç, `--strip safe`, geçici dosya + atomik ad değiştirme (`oxipng.md:33-41,56`) | P2 |
| Kalite laboratuvarı | PSNR (RGB/alfa), yan yana/hata haritası, hız; DirectXTex `texdiag` yalnız golden oracle (MIT, `varlik.md:325`) | P2 |
| `THIRD_PARTY_NOTICES.md` | S24 raporunda açık kalan: `dds 0.2.0` + transitif `astc-decode`/`glam`/`resize`/`rgb` satırları bildirim dosyalarına eklenmeli (DOSYALAR dışıydı; `bitti/S24.md:30`). Bu tasarım görevi başka dosyaya yazmadı; S25/CI lisans işi bunu kapatmalı | Açık |

---

## 6. BRF/model/doku/ses içe-dışa aktarma ve LOD matrisi

| Veri / işlem | Biçimler | Aşama | Not / lisans |
|---|---|---|---|
| Statik mesh dışa/içe | OBJ, PLY, DXF, DAE, OFF | P1 (OBJ önce), DXF/OFF P2 | Kendi yazıcı/okuyucu (clean-room); OpenBRF yalnız davranış referansı (`openbrf-redux.md:19,33`; `varlik.md:313`) |
| Derili mesh + iskelet + animasyon | SMD, MA/MB (eski) | P1 (SMD dışa; içe P1-P2), MA/MB P2 | SMD ölçek/eksen davranışı kendi sentetik fixture ile doğrulanır; S22 verisi gerekir |
| Vertex animasyon | MD3, MD3 paketleri | P2 | S22 ek kareler |
| Çarpışma gövdesi | OBJ (collision), body ağacı | P1 | `varlik.md:317` |
| BRF | İçe: nesne içe aktar; dışa: seçili/yeni BRF | P1 (S21 sonrası) | S21 yazıcı + kanonik sıra; giriş BRF'nin ham bölümleri korunur (`BRF_BICIMI.md:439-445`) |
| Blender köprüsü | Kullanıcının kurulu Blender'ı dış süreçle `--background --factory-startup --python` → GLB/GLTF | P1 | Blender GPL kodu paketlenmez/kopyalanmaz; yalnız kullanıcı kurulumu çalıştırılır (`varlik.md:313`; `ozet_studio_varlik.md:90`) |
| Doku | DDS→PNG (S24 hazır), PNG/JPEG/WebP/TGA dışa; DDS yazma (S24) | P0/P1 | Bkz §5 |
| Ses | WAV dışa aktarma; dosya değiştirme | P1 | rodio + izinli decoder; `.snd` çözücü doğrulanmadı |
| Sürükle-bırak | Dosya → ilgili Atölye (BRF/OBJ vb. → Aktar sihirbazı veya 3B) | P1 | `openbrf-redux.md:19` davranışı; hedef üzerine yazma onayı |

**LOD tasarımı:**
- **Bugün:** yalnız `LOD gizle` onay kutusu `.lodN` adlı mesh'leri listeden gizler (`model3d/index.tsx:877`).
- **P0 (S26):** ad kuralı `/^(.*)\.lod(\d+)$/i` ile gruplama; base mesh + lod1..N; `L▾` seçici; LOD karşılaştırma (yan yana + üçgen sayısı/fark); "Hepsi" kipi. Ad kuralı OpenBRF'te `IsNamedAsLOD` davranışıdır (`openbrf-redux.md:18`), bizim adlandırma kuralımız da aynı sözleşmeyi kullanır.
- **P1 (üretim):** seçili mesh için hedef oran/üçgen sayısı, koru sınırı, hata ölçütü (ör. quadric tabanlı sadeleştirme — algoritma seçimi ve kalite ölçümü S25'te ayrı iş; GPL `brfMesh.cpp` LOD kodu **kullanılmaz**); çıktı yeni mesh `ad.lodN` olarak eklenir, kaynak mesh değişmez, işlem geri alınabilir. Oyunun LOD seçimini nasıl yaptığı (mesafe/bütçe) bu incelemede **doğrulanamadı**; oyun deneyi CHECKUP'a yazılır.

---

## 7. Kısayollar, komutlar ve çakışma kuralları

YERLESIM §7.2 Varlık satırı temel alınır (`YERLESIM.md:623`); aşağıdaki tablo Varlık Atölyesi'nin kesin önerisidir. Tüm kısayollar `when(ctx)` ile bağlama duyarlıdır (metin girdisi > Monaco > etkin sekme > kabuk; `YERLESIM.md:627-631`).

| Kısayol | Eylem | Bağlam / not |
|---|---|---|
| `Ctrl+1…8` | Sekme: 3B, Doku, Materyal, İskelet, Çarpışma, Ses, Tanılama, Aktar | Atölye odağındayken; eski `Ctrl+1..9` yerine (§2.2) |
| `Ctrl+F` / `/` | Katalog/nesne aramasına odaklan | Metin girdisinde değilken; `/` yalnız odak katalogdayken |
| `F5` | Tanılamayı / kataloğu yenile (yeniden tara) | Kaydet değil (`YERLESIM.md:613`) |
| `Ctrl+S` | Kirli taslağı kaydet (BRF/doku) | Yalnız düzenleme açıksa; değişiklik yoksa pasif |
| `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) | Nesne düzenlemelerinde geri/yinele | Doku tuvalinde fabric'in kendi yığını; ayrı yığın (`varlik.md:216`) |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Nesne kopyala / kes / yapıştır (BRF'ler arası pano) | S21 sonrası; yapıştırmada ad çakışması sorulur |
| `Ctrl+D` | Seçili nesneyi çoğalt | `F2`/`Del` ile birlikte dosya ağacı standardı |
| `Ctrl+Shift+V` | Rigging yapıştır (örnek mesh'ten hedefe) | P1/P2 (S22); global değil (`varlik.md:218`) |
| `F2` / `Delete` | Yeniden adlandır / sil (onaylı) | Katalogda dosya adı; tuvalde nesne; silme daima onay + yedek |
| `Ctrl+Sol` / `Ctrl+Sağ` (veya `Alt+Sol/Sağ`) | Kullanım zincirinde geri/ileri (mesh↔materyal↔doku↔kayıt) | OpenBRF "module navigation" davranışı; tarayıcı geri tuşlarıyla karışmaması için `Ctrl+Alt+Sol/Sağ` yedeği de atanabilir |
| `F` | Seçili nesneye odakla / çerçevele | Mevcut `frameCamera` |
| `W A S D` (+`Shift` hız) | 3B'de serbest gezinme | Tuval odağındayken; metin kutusunda çalışmaz |
| `G` / `T` / `N` | Tel kafes / doku / normaller kipi | Tuval odağında |
| `M` | Seçiliyle karşılaştır (yan yana/birleşik) | S26 |
| `Space` | Referans skin/animasyonu gizle-göster | S22/S26 |
| `Ctrl+T` | Doku kanalı döngüsü (RGB → Alfa → ikisi) | Doku sekmesi/tuval; OpenBRF davranışı (`varlik.md:211`) |
| `P` / `,` `.` | Animasyon oynat-duraklat / önceki-sonraki kare | S22/S26 |
| `L` | LOD seçici (varsa) | S26; bugünkü `LOD gizle` düğmesi seçeneğe dönüşür |
| `Esc` | Düzenlemeyi/seçimi iptal; Doku > Düzenle'den 3B'ye dön | Photo'dan koda dönüş alışkanlığıyla uyumlu |
| `F12` / `Ctrl+K` / `Ctrl+Shift+P` / `Ctrl+B` / `Alt+1..7` / `Ctrl+`` | Kabuk kısayolları (kaydet hariç Varlık'ta çalmaz) | `F12` Monaco'da kalır (`YERLESIM.md:630`) |

**Komut paleti girişleri (öneri kimlikler):** `assets.open`, `assets.tab.3d/doku/materyal/iskelet/carpisma/ses/tanilama/aktar`, `assets.validate`, `assets.showUnused`, `assets.showMissing`, `assets.showDuplicates`, `assets.openInRecord`, `assets.save`, `assets.reloadFromBackup`, `assets.editTexture`, `assets.exportTexture`, `assets.importModel`, `assets.lod.generate`, `assets.object.delete/duplicate/rename`. Eski adlar (`Varlıklar`, `3B Model`, `Varlık Denetimi`, `Fotoğraf`) `keywords` içinde kalır (`YERLESIM.md:570`).

---

## 8. Veri modeli ve güvenli kayıt / yedek / geri al

### 8.1 Öneri veri modeli (şema; kod değil)

```text
// Rust (uw_studio / Tauri DTO) — öneri
RawName        { bytes: Vec<u8>, display: String }                 // ham bayt korunur (Latin-1 0xE9; BRF_BICIMI R2)
SourceLoc      = ModuleIni{line} | Brf{file, section_idx, item_idx} | File{path} | Record{table, id, file, line}
AssetNodeId    { kind: NodeKind, scope: PathBuf, index: u32, name_raw: Vec<u8> }
NodeKind       = Module | BrfFile | Mesh | Material | TextureRef | TextureFile | Shader | Skeleton | Animation | Body | Record
AssetNode      { id, kind, name_raw, display, source: SourceLoc, status: UsageStatus, flags_raw: u32,
                 extra: NodeExtra /* MeshInfo | MaterialInfo | DdsInfo | ... */ }
AssetEdge      { from: AssetNodeId, to: AssetNodeId, kind: EdgeKind, field: String, resolved: bool, tried: Vec<PathBuf> }
UsageStatus    = Used | Unused | Missing | Duplicate | Broken
Diagnostic     { code: String, severity: Error|Warning|Info, message: String, node: Option<AssetNodeId>,
                 file: Option<PathBuf>, line: Option<u32>, jump: JumpTarget, tried: Vec<String> }
AssetGraph     { workspace, module_ini: Option<ModuleIni>, nodes: Vec<AssetNode>, edges: Vec<AssetEdge>,
                 diagnostics: Vec<Diagnostic>, generation_ms: u64, complete: bool, scan_notes: Vec<String> }
MaterialEdit   { node: AssetNodeId, op: SetMaterialField{ field, value_raw } }   // ad/shader/5 yuva/flags/coeff/rgb
BrfEditOp      = RenameObject{...} | SetFlags{...} | SetMaterial(MaterialEdit) | DeleteObject{...}
               | DuplicateObject{...} | PasteObject{...} | UpdateMeshRef{...}    // S21/S22 yeteneklerine göre açılır
EditDraft      { target: PathBuf, base_fingerprint: {size, mtime_ms, sha256}, ops: Vec<BrfEditOp>, dirty: bool }
SaveReport     { path, bytes_written, backup_path: Option<PathBuf>, verified: bool, warnings: Vec<String> }
FileFingerprint{ size: u64, mtime_ms: u128, sha256: String }   // yazma öncesi TOCTOU ve önbellek anahtarı
TextureSaveReq { path, png_data_url, format: "dds:dxt1|dxt3|dxt5|bc5|rgba8|png" + ":nomip"?, base_fingerprint }
```

```text
// TypeScript (studio/src/panels/assets/*) — öneri
type AssetTab = "3b" | "doku" | "materyal" | "iskelet" | "carpisma" | "ses" | "tanilama" | "aktar";
interface AssetParams { tab?: AssetTab; path?: string; mesh?: string; material?: string; texture?: string;
                        slot?: "diffuseA"|"diffuseB"|"bump"|"environ"|"specular"; edit?: boolean; diagCode?: string; nodeId?: string }
interface AssetSelection { primary: AssetNodeId | null; secondary: AssetNodeId[]; compareWith: AssetNodeId | null }
interface AssetStoreState { graph: AssetGraph | null; scanState: "idle"|"scanning"|"ready"|"partial";
  activeTab: AssetTab; selection: AssetSelection; drafts: Map<string, EditDraft>; undo: Map<string, BrfEditOp[]>;
  redo: Map<string, BrfEditOp[]>; photoContext: { path: string; material?: string; slot?: string } | null;
  backups: BackupEntry[]; toasts: Toast[] }
```

- **Neden bu ayrım:** BRF okuma/yazma modeli S21/S22'nin ham korumalı ağacıdır (`BrfFile.sections` sırası + `name_raw`; `BRF_BICIMI.md:437-448,453-487`). Atölye **kendi** tam-veri modelini ayrı tutmaz; S22 modelini görüntüler, S21 yazıcısına **yalnız değişen alanın/nesnenin** işlemini gönderir. Böylece dokunulmayan bölümlerin ham baytları korunur (bayt-eşit round-trip güvencesi).
- **S21'den beklenen komut yüzeyi (öneri):** `brf_read_full/bölüm`, `brf_apply_edits(path, fingerprint, ops) -> SaveReport`, `brf_backup_list(path)`, `brf_restore_backup(path, backup_id)`. S21'in gerçek API adları farklıysa S25 bunlara uyarlar; bu belge S21 kodunun yerini almaz.
- **Önbellek:** her BRF özeti/tam modeli `(size, mtime_ms)` ile; yazma sonrası `sha256` ile güncellenir; doku küçük resimleri diskte `.uw-studio/cache/textures/<sha1>` altında (silinebilir önbellek; proje dosyası değil). `assets/` klasörüne ve `Module_system 1.171/`'e asla yazılmaz.

### 8.2 Güvenli kayıt akışı (BRF ve doku için ortak iskelet)

1. **Ön doğrulama:** taslak işlemleri kapatılır (`dirty`); etkilenen dosya/nesne sayısı, değişiklik özeti ("3 nesne, 1 dosya") ve uyarılar onay kutusunda/şeritte gösterilir (`YERLESIM.md:237`). S21 yoksa kaydet düğmesi devre dışıdır ve nedeni yazılır.
2. **TOCTOU denetimi:** diskin güncel `size/mtime_ms/sha256` değeri taslağın `base_fingerprint`'iyle karşılaştırılır; farklıysa **kayıt reddedilir**, "dosya dışarıda değişti — yeniden yükle / farkı gör / yeni dosyaya kaydet" seçenekleri çıkar (kayıt dosyası ezilmez). (Mevcut `table_records.rs` yazımının TOCTOU yaklaşımıyla aynı ilke; `YERLESIM.md:62`.)
3. **Bellekte üret:** değişen bölüm/nesne S21 yazıcısıyla yeniden serileştirilir; değişmeyen bölümlerin ham baytları aynen kopyalanır. Yeni BRF kanonik sırası `rfver 1 → texture → shader → material → mesh → skeleton → skeleton_anim → body → end` (`BRF_BICIMI.md:442-446`).
4. **Geri okuyup doğrula (yazmadan önce):** üretilen baytlar tam okuyucuyla bellekte ayrıştırılır; beklenen değişiklik dışındaki nesne adları/sayıları/ham bölümleri eşit olmalı; `end` tam ve son bayt; boş `specular` yazılmadı; `any` bilinmeyen bölüm hata verir (`BRF_BICIMI.md:374-392,441-448`). Doğrulama başarısızsa **hiçbir dosyaya yazılmaz**.
5. **Yedek:** orijinal dosya önce zaman damgalı yedeğe kopyalanır: `<workspace>/.uw-studio/yedek/<YYYYMMDD-HHMMSS>/<göreli yol>` (varsayılan saklama: dosya başına son 20 yedek + "Yedekler" listesinden elle silme; yedekler çalışma alanından dışarı yazılmaz). Yedek yazılamıyorsa kayıt durur (yedeksiz yazma yok).
6. **Atomik yazım:** aynı klasörde geçici dosya (`create_new`) → tümünü yaz → `sync_all` → hedefle atomik değiştirme. Windows'ta hedef varsa doğru bayrak/API (`ReplaceFileW`/`MoveFileExW(REPLACE_EXISTING|WRITE_THROUGH)`) kullanılmalı ve gerçek dosya üzerinde test edilmeli; mevcut `write_bytes_with_parents` (S24) geçici + fsync + rename yolunu kullanır (`bitti/S24.md:10`) — hedef-varken davranışı S25'te ayrıca test edilir, **doğrulanamadı**. Hata/çökme durumunda geçici dosya temizlenir ve orijinal bozulmaz.
7. **Sonrası:** dosya parmak izi güncellenir, ilgili BRF özeti/tam model önbelleği tazelenir, grafik/doku küçük resmi güncellenir, 3B ve açık Photo bağlamı `asset-saved` olayıyla yenilenir, konsola tek satır (`kayıt + yedek + doğrulandı`) yazılır, taslak temizlenir.
8. **Doku kaydı aynı iskeletle:** doku tokenize edilir (S24 backend); başlık `inspect_dds` ile doğrulanır; seçilen mip çözülüp boyut/alfa uyarıları hesaplanır; orijinal yedeklenir; geçici + atomik değiştirme; parmak izi/önbellek tazelenir; 3B'de doku yeniden yüklenir. Kayıpsız PNG dışa aktarma ile kayıplı DDS yazmanın farkı kullanıcıya açıkça yazılır.
9. **Yedekten geri yükleme:** `Yedekler` listesinden seçilen yedeği geri yükleme de aynı güvenli yazımdan geçer (mevcut hâl yine yedeklenir; geri dönüş mümkün kalır).

### 8.3 Geri al / yinele kapsamı

| Katman | Kapsam | Nerede |
|---|---|---|
| **BRF nesne taslağı (undo/redo)** | Henüz kaydedilmemiş `BrfEditOp`'lar (ad, bayrak, malzeme alanı, doku yuvası, kopyala/kes/yapıştır, sil); ad değişimiyle başvuru güncellemeleri tek işlemdir | Atölye store'unda hedef dosya başına yığın; kaydedince "son kayıt" noktası işaretlenir; S28 global komut yığınına aynı `AssetCommand` arayüzüyle bağlanır (`YERLESIM.md:612`) |
| **Doku tuvali (Photo/fabric)** | Katman, fırça, filtre, kırpma vb. | Photo'nun kendi `Ctrl+Z/Y` yığını (dokunulmadan korunur; `varlik.md:84`) — ayrı yığın (`varlik.md:216`) |
| **Kaydedilmiş dosya** | Otomatik geri al yoktur; her kayıt yedekli atomik yazımdır. "Önceki hâli geri yükle" yedek listesinden açık onayla yapılır | `.uw-studio/yedek/...` |
| **Çıkış koruyucusu** | Kirli taslak varken sekme kapatma/profil değiştirme/uygulama kapanışı `confirm` ister ("kaydet / vazgeç / iptal"); S28/App.tsx koruyucusuyla bütünleşir | `YERLESIM.md:671` duman senaryosu |

---

## 9. Geçiş planı (S24 ve S21 hazır olunca)

**Sıra kuralı:** her dalga yeşil `npx tsc --noEmit` + gerçek Tauri penceresinde elle duman (Studio'da ön yüz test betiği yok; `genel_yapi.md:20,43`) + hedefli Rust testleri (`cargo test -p uw-studio ...`, `cargo test -p uw_studio ...`) ile kapanır; büyük patlama yapılmaz, eski panel/komut adları bir sürüm boyunca takma ad olarak kalır (`YERLESIM.md:654-664`).

| Dalga | Ön koşul | Kapsam | Eski kullanıcı ne görür | Geri dönüş |
|---|---|---|---|---|
| **0. DDS hattı (S24 — tamamlandı)** | — | DDS backend + `assets` içinde DDS İnceleme + Görsel→DDS | Varlıklar panelinde `.dds` kartı detay açar; DDS'ye dönüştürme çubuğu | Kod geri alınabilir; veri atomik yazılır |
| **1. Atölye kabuğu + grafik + Doku + Tanılama (S25 ilk teslim)** | S23 onayı; S21 yazıcı (ad/bayrak/malzeme değiştirme). S21'in malzeme yazımı tamamlanmadan **malzeme düzenleme düğmeleri kapalı** başlar | `panels/assets/` altında: sol katalog + 8 sekme + inspector `[Data][View]`; `AssetGraph` taraması; Tanılama (`audit` motoru genişletilir, cap kalkar); Doku galeri/DDS İnceleme/kanal/mip/pbp; Materyal listesi+form+doku autocomplete; yedek/undo/safe save iskeleti; S24 DDS arayüzü bu sekmelere taşınır | `Mod > Varlıklar` → Varlık > 3B/Katalog; `Mod > Varlık Denetimi` → Varlık > Tanılama (satıra tıkla zıplar); gizli/bağımsız `photo` → Varlık > Doku > Düzenle (bağlamlı) + Photo kısayolu; `.dds` kartı aynı DDS İnceleme | Eski `assets`/`audit` bileşenleri silinmez; `assets` kind'ı korunur; dosya yazımı S21 yedekli yolundan; geri dönüş = yedekten yükleme |
| **2. 3B parite + tam veri (S26; S22 sonrası)** | S22 tam modeli (ek kareler, deri/kemik/anim, body, shader seçenekleri); Dalga 1 | 3B sahne ağacı, çoklu seçim/karşılaştırma, kipler, LOD seçici, animasyon/vertex-anim zaman çizelgesi, iskelet/rigging görünümü, çarpışma X-ray + Çarpışma sekmesi, İskelet sekmesi, shader içeriği okuma, `ld`/vertex-anim düzenleme yalnız S22'nin izin verdiği ölçüde | 3B Model'in tüm eski davranışı (aynı `.brf`/mesh, `flipUvV`, LOD gizle, bilgi çekmecesi) + yeni yetenekler; salt-okur uyarısı yalnız gerçekten yazılamayan alanlarda kalır | `model3d` bileşeni temizliğe kadar durur; yazma yolları S21 |
| **3. Aktar + LOD üretimi + ses + mesh araçları (S25 devamı/P1-P2)** | Dalga 1–2; lisans kararları (rodio decoder seti, THIRD_PARTY_NOTICES) | Aktar sihirbazı (OBJ önce), Blender köprüsü, LOD üretimi, ses sekmesi + oynatıcı, mesh araçları (normaller/teğetler/AO/UV/aynala), resvg/oxipng | Varlık > Aktar/Ses; eski dış uygulamada açma korunur | Her araç komut kaydında; kapalıysa `disabledReason` |
| **4. Emeklilik/temizlik** | Dalga 1–3 dumanları yeşil | Eski `model3d`/`audit` bileşenleri, ölü `openPhoto` çağrıları yoksa alias, `stripPhotoDockPanels` kalanları, kullanılmayan DTO'lar temizliği; `PHOTO_PANEL_HIDDEN` bayrağı emekli | Kullanıcı yalnız yeni yüzeyleri/eski ad takma adlarını görür | Git geçmişi; veri etkilenmez |

**Dalga 1 kabul/duman senaryoları (elle, Tauri):**
1. Modül açılır (`module.ini` var/yok), katalog `module.ini` sırasıyla dolar; 200+ BRF'li bir modda tarama ilerlemesi ve iptal görünür, tavan uyarısı yok.
2. Bir item'ın mesh'i eksikken Tanılama `record.missing_mesh` gösterir; satıra tıkla → Kayıt Atölyesi'nde `itm_...` açılır; "Kullananlar"dan geri dönülür.
3. `sword.dds` silinmişken 3B'de damalı doku + aranan yollar; Doku malzeme formunda `diffuseA` sarı; dosya geri konunca F5 ile yeşil.
4. Materyale dokunmadan `Ctrl+S` pasif; `diffuseA` değiştir → 3B anında güncellenir → kaydet → yedek oluşur, `.brf` geri okunur, design dışı baytlar korunur (S21 round-trip testi), yeniden açınca değişiklik durur.
5. Kayıt sırasında dosya dışarıdan değiştirilirse (test: dosyayı arka planda değiştir) kayıt reddedilir, dosya ezilmez.
6. Doku > Düzenle: `plate_diffuse.dds` · `plate_armor` · `diffuseA` bağlamı görünür; DXT5+mip kaydet → yedek + 3B tazeleme; "Önceki hâli geri yükle" çalışır; DXT1 alfa uyarısı görünür.
7. `.dds` İnceleme (S24) ve Görsel→DDS aynı sekmelerde çalışmaya devam eder (regresyon yok); `npx tsc --noEmit` 0 hata.
8. Kirli taslakla sekme kapatma/`Esc`/profil değiştirme guard'ı sorar; yedek listesi boş ya da dolu doğru görünür.

---

## 10. Lisans ve bağımlılık tablosu (bu tasarım için)

| Kaynak / aday | Lisans | Ne alınır / ne alınmaz | Atıf / not |
|---|---|---|---|
| OpenBRF / OpenBRF Redux | GPL-2.0 / GPL | **Kod, snippet, `.ui`, `.pro`, asset alınmaz**; yalnız özellik listesi, iş akışı, davranış referansı (`openbrf-redux.md:26-28`; `openbrf.md:26-28`) | Atıf gerekmez (kod yok); bu belgedeki davranış notları kendi sözcüklerimizle |
| `mab-tools` (`mab_brf_file.bt`, `dds.bt`) | Unlicense (dds.bt ayrı yazar notu) | Format şeması/test oracle'ı olarak alınabilir; S20/S21 zaten kullanıyor | `mab-tools.md:27-29`; `dds.bt` provenance notu ayrı |
| `dds` 0.2.0 (S24) + transitif `astc-decode`, `glam`, `resize`, `rgb` | MIT OR Apache-2.0 / Apache-2.0 / MIT | Cargo bağımlılığı; S24 ekledi | `studio/THIRD_PARTY_NOTICES.md` ve kök bildirim güncellenmeli (**açık**; `bitti/S24.md:30`) |
| `image` 0.25 (mevcut) | MIT OR Apache-2.0 | Feature genişletme (webp/gif/tiff/ico) | Mevcut bağımlılık; lisans kaydı zaten olmalı |
| `three` 0.187 (mevcut) | MIT | 3B görüntüleyici | `ozet_studio_varlik.md:45` |
| `fabric` 6.9 (mevcut) | MIT | Doku düzenleme tuvali | `ozet_studio_varlik.md:42` |
| `rodio` (aday, ses) | MIT OR Apache-2.0 | Uygulama içi oynatma; `default-features=false` + izinli decoder seti | Symphonia MPL-2.0 varsayılanı kullanılmaz (`ozet_studio_varlik.md:68-69`); lisans incelemesi S25 öncesi |
| `resvg` / `tiny-skia` (aday, SVG) | Apache-2.0 OR MIT / BSD-3-Clause | Önizleme; güvenlik sınırları | `ozet_studio_varlik.md:65-66` |
| `oxipng` (aday, PNG) | MIT | İsteğe bağlı optimizasyon | `ozet_studio_varlik.md:67`; geçici+atomik |
| Blender (dış süreç) | GPL-3.0-or-later | Kullanıcının kurulu exe'si dış süreçle çağrılır; kod paketlenmez | `ozet_studio_varlik.md:90` |
| DirectXTex `texdiag` | MIT | Yalnız test/golden oracle; ürün bağımlılığı değil | `ozet_studio_varlik.md:56` |
| `libimagequant` | GPL-3.0 | **Alınmaz** | `varlik.md:87,326` |
| Cartographer / warband-l10n / WPS | lisanssız | Kod alınmaz; yalnız davranış fikri | `ozet_ekosistem.md:34` |

---

## 11. Riskler ve önlemler

| # | Risk | Kanıt | Önlem |
|---|---|---|---|
| R1 | **GPL bulaşması** (OpenBRF kodu/algoritması/UI'ı kopyalama cazibesi) | `openbrf-redux.md:26-28,45`; `openbrf.md:26-28` | Yalnız davranış notu; kod yazan herkes bu belgeyi ve `BRF_BICIMI.md` lisans sınırını okur; Cargo/npm bağımlılık kapısı (B03) + inceleme |
| R2 | **Veri kaybı / bayt bozulması** (yeniden serileştirme, `from_utf8_lossy`, boş specular, bayrak normalizasyonu, bölüm sırası) | `BRF_BICIMI.md:374-392` R2,R5,R6,R7,R9-R11 | Ham ağaç modeli (S22), yalnız değişen alanı yaz (S21), bellekte geri okuma, bayt-eşit round-trip korpus testleri, yedek + atomik + TOCTOU; dosya yazımı test edilmeden açılmaz |
| R3 | **Kilitli/yanlış dosyayı ezmek** (oyun açıkken `.brf`/`.dds`, `Module_system` / `kit-meta`) | Görev bankası kural 4; kural 1 | Modül/kit klasörleri yazma hedefi olamaz; yazma hatası orijinali bozmaz; hedef dışı `.uw-studio` yazılmaz; Windows hedef-varken atomik değiştirme testi |
| R4 | **Doku yolu / renk kanalı oyunla uyuşmazlığı** | `BRF_BICIMI.md:247,381` (R4); `varlik.md:61` | Ham `u32` renk + deneysel kipler; aranan yolları açık göster; oyun CHECKUP deneyi (aşağıda) |
| R5 | **Büyük modül performansı** (yüzlerce BRF, 10k+ nesne; her açılışta tarama) | `varlik.md:72` (`list_files` 16/100.000); korpus en büyük BRF 45 MB (`BRF_BICIMI.md:24`) | mtime+boyut önbelleği, artımlı/arka plan tarama, sanal listeler, ilerleme/iptal; tam model yalnız seçili BRF için yüklenir |
| R6 | **`module.ini` / `CommonRes` kurallarının bilinmemesi** | `openbrf-redux.md:20,47`; `varlik.md:61,64` | Anahtar adı uydurma yok; parser toleranslı; Native/kit `module.ini` + oyun testiyle S25'te sabitleme; bilinmeyen kural "doğrulanamadı" diye etiketlenir |
| R7 | **S21/S22 gecikmesi / API uyumsuzluğu** | S21 sürüyor, S22 yok | Dalga 0/1 S21'in teslim ettiği alanlarla sınırlı; tam olmayan düğmeler nedenli kapalı; S25 sözleşmeyi S21 gerçek API'sine uyarlar; öneri tipler bu belgede |
| R8 | **Undo beklentisi yanlış anlaşılması** (kaydedilmiş dosyada Ctrl+Z) | `varlik.md:216`; `YERLESIM.md:612` | Taslak undo + yedekten geri yükleme açıkça ayrı; kullanıcıya "kaydedildi, yedek: ..." bildirimi; S28 global yığın aynı komut arayüzü |
| R9 | **Photo gömme regresyonu** | S01 photo'yu açtı; S24 DDS backend'ini değiştirdi; `photo/index.tsx` 3.277 satır | Tuval bileşeni dokunulmadan sarmalanır; bağlam şeridi + kaydet formatı adaptörü; S24 `write_image_file` eski çağrı uyumu (`bitti/S24.md:9,31`); duman: Doku > Düzenle → kaydet → Photo bağımsız açılış |
| R10 | **Ses bağımlılığı lisansı** (Symphonia MPL varsayılanı) | `ozet_studio_varlik.md:68-69`; `varlik.md:314` | `default-features=false` + izinli decoder seti; lisans kaydı olmadan bağımlılık eklenmez |
| R11 | **LOD/mesh araç kalitesi ve oyun davranışı** | OpenBRF'te bile otomatik test yok (`openbrf-redux.md:22,46`) | Kalite ölçütü + oyun CHECKUP; kullanıcı onayı olmadan otomatik uygulama yok; GPL algoritma kullanılmaz |
| R12 | **Bildirim/lisans borcu** (S24 `THIRD_PARTY_NOTICES` güncellenmedi) | `bitti/S24.md:30` | S25/CI lisans işi (B03) kapatır; bu görev DOSYALAR dışına yazmadı |
| R13 | **Ön yüz otomatik testi yok** | `genel_yapi.md:20,43`; `YERLESIM.md:681` | Her dalga elle Tauri duman listesi; S5-M (Vitest/Playwright) öncelikli aday |
| R14 | **WSE2 `physics_material` / bilinmeyen bölüm** | `BRF_BICIMI.md:378` (R1) | Tanılamada açık hata "bilinmeyen bölüm `physics_material` (WSE2) — desteklenmiyor"; sessiz atlama yok |

---

## 12. Eksik listesi (P0 / P1 / P2) — sahiplik ve durum

> Durum: **S24 ✅** = tamamlandı (`bitti/S24.md`); **S21 ⏳** = alındı/bitmedi; **S25/S26 hedef** = bu tasarımdan sonra açılacak yapım.

### P0 (Varlık Atölyesi bunlar olmadan OpenBRF'in temel işini yapamaz)

| # | Eksik | Durum / hedef |
|---|---|---|
| P0-1 | **BRF yazıcı + güvenli kaydetme** (ad/bayrak/malzeme/yuva değişikliği, yeni/sil/kopyala, atomik + yedek + geri okuma + TOCTOU, undo) | **S21 ⏳** (yazıcı) + **S25** (atölye kaydet/undo/yedek UI'ı, §8) |
| P0-2 | **Tam BRF veri modeli:** ek kareler, deri ağırlıkları, kemikler, iskelet/animasyon, çarpışma geometrisi, shader teknik/seçenekleri | **S22 henüz yok**; veri yüzeyleri S22 sonrası (Dalga 2, S26) |
| P0-3 | **Tek Varlık Atölyesi + modül referans grafiği:** `assets`+`model3d`+`audit`+`photo` birleşmesi; `module.ini` taraması; eksik/kullanılmayan/çift; Used-by; zıplama; `BRF_SCAN_CAP` kalkması; kayıt↔varlık ortak dizini | **S25** (Dalga 1); bu belge §2-§3 |
| P0-4 | **Doku/DDS tam hattı + doku denetçisi:** biçimler, mip, başlık raporu, DX10 uyarısı | **Backend + DDS İnceleme S24 ✅**; atölye galeri/kanal/pbp/modül geneli denetim/Photo bağlamlı kaydet **S25** |
| P0-5 | **3B görüntüleyici OpenBRF paritesi:** çoklu seçim/karşılaştırma, kipler, LOD seçici, animasyon/vertex anim, iskelet/rigging, body X-ray, cetvel/prob, damalı eksik doku | **S26** (ön koşul S22); bugünkü `model3d` temeli korunur |
| P0-6 | **Malzeme/doku çözümleme ve malzeme düzenleme:** 5 yuva, shader/opsiyon görünümü, doku autocomplete, modül geneli çözümleme, bayrak düzenleme, shader bilinmeyen uyarısı | **S25** (düzenleme S21'in malzeme yazımıyla; okuma/çözümleme hemen) |

### P1

| # | Eksik | Hedef |
|---|---|---|
| P1-1 | **Mesh/nesne işlemleri:** normaller/teğetler, birleştir, backface, köşe rengi/HSB, AO, aynala/ölçekle/döndür, UV dönüşümü, adapt-to-res; çoklu seçim grup düzenle; BRF'ler arası kes/kopyala/yapıştır; ekle/sil/çoğalt/sırala | S25 devamı (Dalga 3); S22 sonrası |
| P1-2 | **İçe/dışa aktarma matrisi + Blender köprüsü:** OBJ/PLY/DXF/DAE/OFF, SMD, MD3, MA/MB, collision OBJ, tüm BRF içe/dışa, sürükle-bırak, iş kuyruğu | S25 (Dalga 3); §6 |
| P1-3 | **Ses sekmesi:** oynat/duraklat/seek/ses/hız/döngü, PCM dalga formu, format/örnekleme/kanal, `sounds`/`music` kaydı bağı, WAV dışa aktarma; `.snd` için açık mesaj/çözücü | S25 (Dalga 3); lisans kararı rodio |
| P1-4 | **Photo'yu Varlık Atölyesi'ne bağlama:** Doku > Düzenle bağlamlı açılış, malzeme/yuva bilgisi, kaydet+DDS biçim seçimi, 3B tazeleme, otomatik yedek + karşılaştır/geri yükle, PNG/JPEG/WebP/TGA dışa aktarma | S25 (Dalga 1) |
| P1-5 | **Forge/Kayıt ↔ varlık çift yönlü bağlantı:** kayıt detayında "Bağlı varlıklar", Used-by'dan kayda tıkla, otomatik tamamlama | S25 + Kayıt Atölyesi; ortak `AssetGraph` dizini |
| P1-6 | **Çarpışma düzenleyicisi:** body ağacı, primitifler, X-ray, mesh'ten body üretme, auto-quad, transform/merge, OBJ içe-dışa | S25/S26 sonrası (S22 verisi) |
| P1-7 | **İskelet & animasyon araçları:** kemik ağacı, zaman çizelgesi, ağırlık denetimi, rigging transfer, reskeletonize, animasyon bölme/timing | S26/S27 sonrası (S22) |
| P1-8 | **Görsel biçim kapsamı ve güvenli çözme:** SVG (`resvg`/`tiny-skia`), `image` feature genişletme (webp/gif/tiff/ico/pnm/qoi), `limits` + `catch_unwind` + çözülmüş piksel sınırı, EXIF yönü, tek küçük resim sarmalayıcı | S25 (Dalga 3) |
| P1-9 | **LOD üretimi** (adlandırma, oran/hedef, kalite ölçümü, geri alınabilir yeni mesh `ad.lodN`) | S25 (Dalga 3) |

### P2

| # | Eksik | Not |
|---|---|---|
| P2-1 | Doku sıkıştırma kalite laboratuvarı: PSNR (RGB/alfa), yan yana/hata haritası, hız, ön ayarlar, RDO/ERT; DirectXTex yalnız golden oracle; `bc7enc_rdo`/ISPCTextureCompressor referansları | `varlik.md:325` |
| P2-2 | PNG optimizasyonu (`oxipng` dry-run kazanç, `--strip safe`, geçici+atomik) | `varlik.md:326` |
| P2-3 | Paletli PNG (`image` `color_quant` + tRNS; pngquant kalitesi iddia edilmez) | `varlik.md:327` |
| P2-4 | `uw assets` / `assets.lock` entegrasyonu: Studio'dan varlık adı/içerik kilidi denetimi, BRF ad dökümü (`--dump` eşdeğeri), paketleme raporunda varlık özeti | `varlik.md:328`; `crates/uw_cli/src/assets.rs:322,615` |
| P2-5 | Ses/müzik ileri araçları (mikser/efekt/spatial, kayıt, normalize; `kira` adayı), `uw_sim` entegrasyonu | `varlik.md:329` |
| P2-6 | Blender glTF dışa aktarma seçenek envanteri tam kapsam (GLB gömülü/ayrık, `export_apply`, `export_yup`, materyal/doku, animasyon/skin/morph, kamera/ışık, Draco/meshopt/KTX) ve iş kuyruğu programlı görevler | `varlik.md:330` |
| P2-7 | Photo parite eksikleri (seçim araçları, adjustment layer, katman maskeleri, blend mode, 71 aracın kalanı, tipografi, filtre galerisi, Export As) | `varlik.md:331`; `photo/index.tsx:44-70` |
| P2-8 | Shader seçenek/teknik düzenleme ve yeni shader üretimi; `module.ini` yükleme sırası otomatik düzeltme önerisi | S22 sonrası; riskli, açık onay |

---

## 13. Doğrulanamayanlar ve onay için açık sorular

**Doğrulanamayanlar (bu incelemede kanıt yok):**
- OpenBRF/Redux GUI'sinin gerçek çalışma anı ve LOD/collision çıktılarının doğruluğu denenmedi; depoda otomatik test yok (`openbrf-redux.md:22,46`; `varlik.md:341-343`).
- `module.ini` / `CommonRes` / `Textures` doku arama sırası ve `uses X, which appears later in module.ini` kuralının kesin anahtar sözcükleri bu oturumda Native/kit dosyasından okunmadı; **doğrulanamadı** (kit/Native `module.ini` + oyun deneyi gerekir).
- Köşe rengi kanal sırası (`R,G,B,A` vs `B,G,R,A`) oyun deneyi olmadan kesinleşmedi (`BRF_BICIMI.md:247,381`).
- Yeni DXT3/DXT5/BC5/RGBA8 başlıklarının ve yazılan BRF'lerin Warband 1.174'te yüklenmesi denenmedi (`bitti/S24.md:32`).
- `.snd` biçimi çözülemedi; ayrı format incelemesi gerekir (`varlik.md:348-350`).
- Studio'nun gerçek Tauri penceresindeki davranışı (bugünkü tüm "şöyle çalışır" iddiaları statik okuma) denenmedi; bu tasarım da pencere açmadı.

**Onay için sorular (Claude/sahibi):**
1. **Sekme düzeni:** YERLESIM'e uyup "Gezgin"i sol katalog + `Kullananlar` yapmak (8 sekme, `Ctrl+1..8`) onaylanıyor mu; yoksa `varlik.md`'deki 9 sekme mi istenir? (Öneri: YERLESIM.)
2. **`photo` yeri:** Doku > Düzenle bağlamlı yüzey + bağımsız `openPhoto` kısayolu korunuyor mu (S01 sonrası bugünkü erişim de korunur)? (Öneri: evet; `YERLESIM §11-1` ile aynı karar.)
3. **Yedek konumu/saklama:** `.uw-studio/yedek/<zaman>/<göreli yol>`, dosya başına varsayılan son 20 yedek + "Yedekler" listesinden elle temizlik uygun mu? Alternatif: yedekleri uygulama verisi klasöründe tutmak (proje klasörünü hiç kirletmez ama taşınabilir değil).
4. **`BRF_SCAN_CAP` kaldırılsın mı:** büyük modüllerde ilk tarama birkaç saniye sürebilir; ilerleme + iptal + arka plan tarama yeterli mi?
5. **S21'i beklemeden Dalga 1'in salt-okur kısmı** (kabuk + katalog + grafik + Tanılama + Doku galeri/denetim) ayrı bir yapım görevi olarak S21'den önce başlatılsın mı? (Öneri: S25'i iki parçaya bölmek; yazma düğmeleri S21'in gerçek API'siyle açılır.)
6. **`THIRD_PARTY_NOTICES.md` S24 borcu** (dds + transitifler) bu S25 işiyle aynı dalgada kapatılsın mı? (Öneri: evet; B03 lisans kapısı da aynı anda.)
7. **Ses için decoder seti** (rodio + hound/minimp3/claxon) lisans incelemesi S25'te ayrı küçük bir karar mı olsun? (Öneri: evet; Symphonia MPL kullanılmaz.)
