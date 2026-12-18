# Studio varlık denetimi — BRF / model / doku / ses (S4)

> **Kapsam:** UW Studio'nun varlık tarafı: `studio/src/panels/model3d/index.tsx`,
> `studio/src/panels/forge/index.tsx`, `studio/src/panels/assets/index.tsx`,
> `studio/src/panels/photo/index.tsx`, `studio/src/panels/audit/index.tsx` (denetim
> paneli de varlık işidir, gerekçe §4), `studio/src/lib/brfThree.ts`,
> `studio/src/lib/panels.ts`, `studio/src/api.ts`,
> `studio/src-tauri/src/{brf.rs,image_dds.rs,commands.rs,lib.rs,platform.rs,dto.rs}`,
> `crates/uw_studio/src/brf.rs`, `crates/uw_cli/src/assets.rs`.
> **Ölçü:** "maksimum kapsam" (`.evrim/otonom/KARARNAMELER.md` son kaydı,
> 2026-12-18): en olgun topluluk aracı OpenBRF (ve doku/ses için olgun araçlar);
> her eksik hata sayılır. **Tarih:** 2026-12-19. **Yöntem:** yalnız kaynak okuma +
> web sayfası doğrulaması; `cargo`/uygulama/oyun koşturulmadı, `docs_map` koşturulmadı.
> **Lisans notu:** UW **PolyForm-Noncommercial-1.0.0**'dur. OpenBRF / OpenBRF Redux
> **GPL-2.0**'dır; Blender çekirdeği GPL, libimagequant GPL-3.0, Symphonia MPL-2.0.
> Bu kaynaklardan **kod alınmaz**; yalnız özellik listesi, iş akışı, yerleşim ve
> davranış referansı alınır (Web'deki sayfalar yalnız bu amaçla okundu). BRF biçim
> şeması için tek temiz kaynak Unlicense `mab-tools` şablonlarıdır
> (`docs/acikkaynakarastirma/repolar/mab-tools.md:3`, `crates/uw_studio/src/brf.rs:4-7`).

---

## 1. Web doğrulaması (bugün, 2026-12-19)

| Kaynak | Sonuç | Ne diyor (kanıt) |
|---|---|---|
| <https://github.com/Swyter/openbrf-redux> | **Açıldı (HTTP 200)** | "De-rusted version of Marco Tarini's OpenBRF tool for modding Mount&Blade 1.011 and Warband, with a browsable version history." GPL-2.0; 15 yıldız, 252 commit; "Precompiled and signed versions" releases/tag/redux; README'de forum bağlantısı `forum.taleworlds.com/?threads/462517`; dosya ağacında `brfMesh.cpp`, `brfBody.cpp`, `brfAnimation.cpp`, `brfSkeleton.cpp`, `guipanel.ui`, `datapanel.ui`, `askLodOptionsDialog.ui`, `askUnrefTextureDialog.ui`, `main_ImpExp.cpp`, `iniData.cpp` görünüyor. |
| <https://github.com/cfcohen/openbrf> | **Açıldı (HTTP 200)** | "Linux port of OpenBRF by Marco Tarini". README: "A modding tool used to view, edit and convert the proprietary *Binary Resource files* (BRFs) loaded by … Mount&Blade … Warband"; kaynak ZIP `taleworlds.com/index.php?topic=72279.0`'dan alınıp Linux'ta derlenecek şekilde değiştirilmiş; lisans "GNU General Public License, according to the forum"; 12 yıldız, 13 commit. Git ağacında `ioOBJ.cpp`, `ioSMD.cpp`, `ioMD3.cpp`, `ioMB.cpp` vb. görünüyor. |
| <https://mbmodwiki.github.io/OpenBRF.html> | **Açıldı** | Ayrıntılı özellik envanteri (meshes, collision objects, textures, materials, shaders, skeletons, skeletal-animations, OBJ/PLY/DXF/DAE/OFF, SMD, MD3, vertex anim, LOD hesabı, ambient occlusion, tangent, collision auto-quadrangulation, material/texture araçları, "Texture data" — çözünürlük/mipmap/sıkıştırma/boyut, "Used-by" menüsü, verify-module, search, scanning of txt, "Show unreferenced DDS tool", `--dump` CLI). Sayfa son değişiklik: 8 May 2015; lisansı Public Domain wiki metni (araç lisansı değil). |
| `https://forum.taleworlds.com/?threads/462517` (README bağlantısı) | **Doğrulanamadı** | İstek 404 döndü; içerik okunamadı. |
| `https://forums.taleworlds.com/index.php?threads/...72279/` (orijinal duyuru) | **Doğrulanamadı** | İstek 403 döndü; doğrudan okunamadı. Arama sonuçlarında NexusMods / ModDB / M&B Repository / wiki sayfaları "meshes, animations, skeletons, materials, textures, rigged meshes, collision bodies, hit-boxes", "LOD, normals, quadrangulation" diyor; bu satırlar yalnız arama özeti, sayfalar tek tek açılmadı. |
| Yerel klonlar (`_yerel/acikkaynakarastirma/repolar/`) | **Okundu (salt okunur)** | `openbrf-redux/` mevcut. Kanıt satırları §2 tablosunda. Klon SHA/commit bilgisi `docs/acikkaynakarastirma/repolar/openbrf-redux.md:8-10` ve `openbrf.md:8-10`'da. |

GitHub dışındaki forum sayfaları doğrudan erişilemediği için OpenBRF özellik
listesinin birincil kanıtı wiki + yaşayan iki GitHub deposu + yerel klondur.

---

## 2. Özellik matrisi (OpenBRF / olgun araç — bizde durum)

Durum kısaltmaları: **VAR** = çalışan yol kaynakta kanıtlı; **YARIM** = sınırlı
bir dilim var, beklenen kapsam yok; **YOK** = hiç yok. "Olgun araç" sütunundaki
OpenBRF iddiaları wiki (URL §1) veya klon satırıdır; klon satırları GPL referans
olarak yalnız okundu.

### 2.1 BRF çekirdeği, 3B görüntüleme, düzenleme

| Özellik | OpenBRF / olgun araç (kanıt) | Bizde var/yarım/yok (dosya:satır) | Not |
|---|---|---|---|
| BRF bölümlerini okuma | Wiki: meshes (vertex-animated, rigged), collision objects, textures/materials/shaders, skeletons/skeletal-animations yüklenir; `brfData.cpp` yedi bölüm + `rfver`/`end`; klon `brfMesh.cpp:2969`, `brfAnimation.cpp:704`, `brfSkeleton.cpp:300-408`, `brfBody.cpp:470-830` | **YARIM** — `crates/uw_studio/src/brf.rs:648-718` `parse_brf` bölümleri okur ama shader/body/skeleton/skeleton_anim "parsed-and-skipped": yalnız ad/bayrak (`:11-15`, `:353-374`, `:547-644`); `BrfFile` `:176-191`; `BrfMesh` base frame + `extra_frames`/`bone_groups` yalnız sayı (`:97-117`, `:428-447`) | Tauri yalnız `parse_brf_summary` + `parse_brf_mesh` sunar (`studio/src-tauri/src/lib.rs:112-113`, `studio/src-tauri/src/brf.rs:476,661`). `brf.rs` DTO'su (api.ts:223-268) base frame'den ibaret. |
| BRF yazma / kaydetme | Wiki: "Loads and saves all contents of BRF files"; klon `main_ImpExp.cpp:508` `exportBrf` | **YOK** — `docs/bilgi/brf-formati.md:129` "Yazma (BRF üretimi) bu fazda yok"; test yazıcısı yalnız `#[cfg(test)]` (`crates/uw_studio/src/brf.rs:1024-1053`); `studio/src-tauri/src/lib.rs:112-113`'te yazma komutu yok; model3d uyarısı "bu panel salt görüntüler (BRF yazma yok)" (`studio/src/panels/model3d/index.tsx:320`) | BRF düzenleyicisinin özü yok: düzeltme, yeni nesne, dışa aktarma imkânsız. |
| Tüm mesh'leri/nesneleri 3B görüntüleme | Wiki: "Meshes, Collision objects, Skeletons, Skel-animations, Texture and Material: Shown in 3D view"; "side-to-side" / "combined" çoklu seçim | **YARIM** — model3d three.js sahnesi kurar (`studio/src/panels/model3d/index.tsx:354-479`), **yalnız seçili tek mesh**in taban karesini çizer (`:521-597`, `studio/src/lib/brfThree.ts:67-138`); `detail` tipi tek mesh (`studio/src/api.ts:249-268`); çoklu seçim/karşılaştırma yok | Mesh listesi + arama + "LOD gizle" var (`model3d:841-935`, regex `\.lod\d+$` `:877`). |
| Ek kareler (vertex animasyon/morph) | Wiki: "Vertex Anim.", "frames:", "time:", MD3 içe/dışa aktarma, frame stacking; `guipanel.ui:430,318,343` | **YOK** — parser `extra_frames` yalnız sayar (`brf.rs:438-447`); özet `extraFrames` (`api.ts:196`); detay yalnız taban kare (`studio/src-tauri/src/brf.rs:767-795`) | Sayı görünür, veri görünmez. |
| İskelet / rigging / skin | Wiki: skeleton/skeletal animation görüntüleme, "Skin:" seçici, "Skinning Color", "Transfer rigging", "Reskeletonize", "Normalize rigging"; `guipanel.ui:581,597,683,979,1018`; klon `brfMesh.cpp:649,1160,2214` | **YOK** — `bone_groups` yalnız sayı (`brf.rs:428-436`); özet iskelet/anim ad listesi (`api.ts:233-235`); model3d "İskelet: Var/Yok" satırı ve ad kuyruğu (`model3d:1082,1154,1171-1186`) | Görüntüleme, oynatma, düzenleme yok. |
| Animasyon oynatma / zaman çizelgesi | Wiki: "Animation:", oynat/duraklat/adım (`guipanel.ui:979-1198`); klon `brfAnimation.cpp:704/726` | **YOK** — adlar `summary.skeletonAnims` (`api.ts:234`), model3d bunları göstermez | — |
| Çarpışma gövdeleri (composite/sphere/capsule/face/manifold) | Wiki: 3B X-ray görüntüleme; primitif import/export; mesh'ten body üretme; auto-quadrangulation; transform/merge; `guipanel.ui:1057` "Hit-Boxes"; klon `brfMesh.cpp:649` `AddToBody`, `main_ImpExp.cpp:440,667,706` | **YOK** — parser tipleri tanır ama yalnız atlar (`brf.rs:547-644`); özet `bodies` ad listesi (`api.ts:235`); model3d göstermez/çizmez | Sayı/ad özette var, veri ve görsel yok. |
| Shader/teknik/opsiyon içeriği | `brfShader.cpp:24-89`; wiki: shader'a modül gezinmesi | **YOK** — ad + bayrak; teknik/opsiyonlar atlanır (`brf.rs:353-374`) | Inspector yalnız malzemenin `shaderName`'ini gösterir (`model3d:1106`). |
| Malzeme görüntüleme | Wiki: tüm nesnelerin tüm öznitelikleri GUI'de; "Editing of multiple materials/meshes", "Direct flag editing" | **YARIM** — malzeme tam okunur (5 slot + coeff + RGB, `brf.rs:376-409`); model3d sağ çekmecede yalnız seçili mesh'in malzemesinden shader, diffuseA, bump, specular (`model3d:1104-1115`), malzeme listesi kartı yok; düzenleme yok | `diffuseB`, `environ`, `specularCoeff`, `specularColor` okunur ama UI'da gösterilmez (`api.ts:210-221`). |
| Malzeme/doku/ışıklandırma önizleme modları | Wiki: Texture, BumpMap, SpecMap, Transp., WireFrame, Lighting, Vertex Color, Skinning Color; `guipanel.ui:629-782` | **YARIM** — yalnız `diffuseA` haritası `MeshStandardMaterial` üstüne (`model3d:539-582`; `brfThree.ts:128-135`); bump/spec/alpha/transparency/wireframe/normals/tangent/ışık kipi yok; `Colors` köşe rengi THREE'ye veriliyor (`brfThree.ts:94-109`) ama UI kipi yok | `flipUvV` düğmesi var (`model3d:1053-1058`). |
| Doku kanal görünümü (RGB / Alfa) | `guipanel.ui:1224,1243,1259` "RGB", "Alpha Transparency", "Alpha" | **YOK** | — |
| Texture çözümleme yolu (modül + ortak klasör + module.ini) | `iniData.cpp:285` `readModuleTxts` modül/`.ini` tarar; `mainwindow.cpp:835-836` `reference.brf`; wiki: modül/common klasör + "Mini-can't find texture diagnostics" + checkerboard | **YARIM** — yalnız `<brf>/../Textures`, `<brf>/Textures`, `<brf>/<ad>.dds` (`studio/src-tauri/src/brf.rs:624-641`); malzeme kardeş `.brf` dosyalarından taranır (en fazla 64 dosya, `:125-169`, `:301-387`); `module.ini`/CommonRes yolu yok | Doku bulunamazsa düz renk + rozet (`model3d:292-307`); texture `flags` okunur ama kullanılmaz. |
| "Used-by" ve modül referans grafiği (mesh→materyal→doku/shader; kayıt→varlık) | Wiki: "Module navigation" Ctrl+sol/sağ; "Used-by" alt menüsü (txt kullanımları dahil); "Scanning of txt" | **YOK** — Studio tarafında referans grafiği yok; panel haberleşmesi yalnız `openPanel`/`openPhoto` navigasyonu (`assets:394-404`). Ayrı `audit` paneli yalnız "kayıtların istediği mesh/doku/ses var mı" kontrolü yapar (`audit/index.tsx:1-8,114-115,160`) | En kritik iş akışı eksiği: dosya↔nesne↔kayıt zıplanamıyor. |
| Kullanılmayanları bulma | Wiki: "Show unreferenced DDS tool"; `mainwindow.cpp:4687` `showUnrefTextures`, `:1299` `RemoveUnreferenced()` | **YOK** — ne Studio'da ne `uw_studio`'da kullanılmayan nesne/doku raporu var | `crates/uw_cli/src/assets.rs` yalnız `assets/` klasörü uzantı+boyut tarar (`:1-15,109,229-231`), Studio'dan çağrılmaz (api.ts invoke listesinde assets komutu yok). |
| Modül doğrulama (eksik doku, bilinmeyen malzeme, Yinelenen item, module.ini sırası) | Wiki: "Verify-module tool"; `iniData.cpp:981` "uses unknown", `:987` "appears later in module.ini"; klon `openbrf-redux.md:20` | **YARIM** — yalnız tek BRF'nin parser uyarıları: bayrak kuralı, `rfver`≠1, `end` yok, dosyada olmayan malzeme (`brf.rs:152-173,443-474,671-716`); modül geneli tarama yok. `audit` paneli varlık varlığını kontrol eder ama ayrı panel ve sınırlı (`audit:1-8`) | `module.ini` hiç okunmuyor. |
| Nesne düzenleme (sil, yeniden adlandır, kopyala/çoğalt, sırala, çoklu grup düzenleme, kes/yapıştır) | Wiki: "Cut, copy and paste objects…", "Remove, rename, duplicate…", "Group edits: multiple-select…" | **YOK** — model3d salt görüntüleyici (`model3d:320`); BRF yazıcısı yok | — |
| İçe/dışa aktarma (OBJ, PLY, DXF, DAE, OFF, SMD, MD3, MA; collision body OBJ) | Wiki "Importing & exporting"; klon `main_ImpExp.cpp:128-1081` (`exportMeshGroup`, `exportSkinnedMesh`, `exportSkeletonAndSkin`, `exportAnimation`, `exportCollisionBody`, `exportStaticMesh`, `importStaticMesh`, `importSkinnedMesh`, `importSkeleton`, `importAnimation`, `exportBrf`, `importBrf` vb.); `main_ImpExp.cpp:372-377` obj/ply/dae filtreleri; klon dosyaları `ioOBJ.cpp`, `ioSMD.cpp`, `ioMD3.cpp`, `ioMB.cpp`; sürükle-bırak `mainwindow.cpp:4055,4064` | **YOK** — model3d dosya seçici yalnız `.brf` (`model3d:604-606`); "Dışarıda aç" yalnız `opener.open` (`model3d:613-630`); assets panelindeki `.obj/.gltf/.glb` uzantıları listelenir (`assets:27`) ama tıklanınca model3d "yalnız .brf açar" der (`model3d:796-801`) | `assets`'in `.obj/.gltf/.glb` gruplaması yanıltıcı: açılamıyor. |
| Mesh araçları (normalleri/tangent'lerı yeniden hesaplama, birleştirme, backface, renk/HSB, ambient occlusion, aynala, ölçekle, UV dönüşümü, LOD hesaplama, düzeltme, "feminization") | Wiki "Tools for 3D meshes"; klon `brfMesh.cpp:869` `ComputeNormals`, `:875` `ComputeTangents`, `:678` `MakeSingleQuad`, `:1642` `FixTextcoord`, `:2228` `AnalyzeName`, `:2426` `TransformUv`, `:3230` `MergeMirror`, `:2436` `AdaptToRes`; `askHueSatBriDialog.ui`, `askUvTransformDialog.ui`, `askLodOptionsDialog.ui`, `askCreaseDialog.ui`, `askSkelPairDialog.ui` | **YOK** — model3d salt gösterim; `brfThree.ts` yalnız geometri kurar | — |
| LOD | Wiki "LoDs computation" (otomatik azaltma, ayarlar); `brfMesh.cpp:2257` `IsNamedAsLOD`, `mainwindow.cpp:3431-3445` LOD eşleştirme, `:5775` `optionLodSettings` | **YARIM** — yalnız `.lodN` adlı mesh'leri listeden gizleme/gösterme (`model3d:179,676-682,877`) | LOD üretme/karşılaştırma/düzenleme yok. |
| Ölçüm / cetvel / prob / karşılaştırma / referans deri gizleme | Wiki "Ruler tool"; `guipanel.ui:549` "Compare with mesh (M)", `:597` `[space]` referans deri, `:855-944` Ruler + Floating Probe XYZ; `glwidgets.cpp:3057` WASD gezinme | **YOK** — OrbitControls + `frameCamera` otomatik çerçeveleme (`model3d:481-517`), sabit ızgara (`:404-405`), WASD/karşılaştırma/cetvel/prob yok | — |
| Klavye kısayolları (3B) | `guipanel.ui:718` Ctrl+T doku; `:549` M karşılaştır; `:597` Space referans gizle; klon `glwidgets.cpp:3057-3077` W/S/A/D/oklar+Shift, R/F; wiki Ctrl+sol/sağ, Ctrl+C/Ctrl+V, Ctrl+R (`mainwindow.cpp:1941,5059`) | **YOK** — model3d'de klavye kısayolu tanımı yok; yalnız fare OrbitControls ve düğmeler | `model3d:1053-1058` UV düğmesi fareyle. |
| Arama | Wiki "Search"; `mainwindow.cpp` modül nesne arama | **YARIM** — model3d yalnız açık dosyanın mesh adında filtre (`model3d:178,842-848,875-880`); assets paneli yalnız dosya adı/yolunda arama (`assets:306-321`); nesne/materyal/doku genel arama yok | — |
| Referans BRF/modül içi hızlı tarama | `mainwindow.cpp:835-836` `reference.brf` bulur; `iniData.cpp` hızlı ini taraması (`openbrf-redux.md:20,21`) | **YARIM** — model3d çalışma alanını `api.listFiles` ile tarayıp `.brf` listeler (`model3d:173-206`); `list_files` derinlik 16 / 100.000 kayıt sınırı (`platform.rs:9-11`; `commands.rs:265-328`), `module.ini` yok | Dosya listesi her açılışta taranır; BRF özeti önbelleği Tauri `AppState` içinde (`brf.rs:48-116`). |
| Komut satırı dökümü (`OpenBRF.exe --dump <modul> <txt>`) | Wiki "Dump module content from prompt" | **YOK** (Studio'da); `uw` CLI'nin `assets` taraması var (`crates/uw_cli/src/assets.rs`) ama BRF ad dökümü ve otomatik tamamlama beslemesi Studio'ya bağlı değil | — |

### 2.2 Doku / DDS (Photo + `image_dds.rs`)

| Özellik | OpenBRF / olgun araç (kanıt) | Bizde var/yarım/yok (dosya:satır) | Not |
|---|---|---|---|
| DDS okuma (DXT1/3/5) | OpenBRF ddsData (klon `ddsData.h:10-15`: mipmap, ortalama renk); `image-dds` raporu: 70+ biçim, BC1–BC5/BC7 çözme | **VAR (dar)** — `image` crate `dds` feature (`studio/src-tauri/Cargo.toml:31`); `decode_image_bytes` `image::load_from_memory` (`image_dds.rs:69-86`); sıkıştırılmamış 16/24/32-bit mask tabanlı fallback (`:347-423`); 25 MB sınırı (`:64,36-40`) | BC4/BC5 (normal map), BC7, float, DX10 başlıkları, cubemap/array desteklenmez (rapordaki `image.md:64` notuyla aynı). TGA ayrıca açık formatla denenir (`image_dds.rs:76-80`). |
| DDS yazma | Wiki "Texture data" + modül doku hattı; `image-dds` BC1/BC2/BC3/BC4/BC5/BC7 + sıkıştırılmamış encode; `texpresso` BC1–BC5 | **YARIM** — yalnız PNG→DDS **BC1/DXT1**, klasik D3D9 başlığı, tam mip zinciri (`image_dds.rs:145-163,298-345`); karışık blokta 1-bit alfa (`:189-223`); biçim yalnız `"png" \| "dds"` (`:147-160`) | Photo'da seçenek yalnız "PNG olarak kaydet" / "DDS olarak kaydet (BC1 + mipmap)" (`photo/index.tsx:1766-1810,2776-2780`); DXT3/DXT5 (alfa), BC5 (normal map), sıkıştırılmamış, kalite/hata metriği (PSNR/RMSE), başlık seçimi yok. |
| DDS başlık/mip/biçim denetimi | Wiki "Texture data: … resolution, mipmap level, compression mode, disk size, location"; klon `ddsData.h:10` mipmap; DirectXTex `texdiag info/analyze/dumpdds` (rapor) | **YOK** — başlık yalnız encode sırasında yazılır (`image_dds.rs:322-340`); okuma/denetim raporu yok; UI'da boyut/biçim/mip/bayrak gösterilmez | "Doku ne kadar yer kaplıyor, kaç mip, hangi sıkıştırma?" sorusu cevapsız. |
| Resim formatı okuma (PNG/JPG/TGA/BMP/WebP/GIF) | OpenBRF doku dosyaları; `image` raporu MIT/Apache P1: feature genişletme önerir | **YARIM** — seçici `png,jpg,jpeg,dds,tga,bmp,webp,gif` listeler (`photo:1480,1733`); WebP/GIF doğrudan `<img>` data URL ile (`photo:207-212`; `image_dds.rs:20-39` `read_image_data_url` mime listesi); backend PNG çevirimi `image` feature'ları `png,jpeg,bmp,tga,dds` olduğu için WebP/GIF'i çözemez (`Cargo.toml:31`; `image_dds.rs:20-39,96-111`) | Rapor `image.md:40` aynı tutarsızlığı yazmış; "seçicide açılıyor, editör yolunda hata" riski. TIFF/ICO/PNM/QOI/HDR/EXR/AVIF yok. |
| Doku dışa aktarma (JPEG/WebP/BMP/TGA) | — | **YOK** — yazma yalnız PNG bayt passthrough veya BC1 DDS (`image_dds.rs:147-160`; `photo:1766-1810`) | — |
| Görsel düzenleyici (katman, fırça, şekil, metin, filtre, geri al) | OpenBRF doku görüntüler; Photo (fabric.js) Photoshop tarzı | **VAR (ayrı panel)** — `photo/index.tsx:27-70` özellik listesi (katmanlar, fırça, dikdörtgen/elips/metin/görsel, taşı/ölçekle/döndür, opaklık, 6 görsel filtre, geri al/yinele, kırp, döndür/çevir, silgi, damla); PNG/DDS kaydetme `:1766-1810`; dış Photocraft exe köprüsü `:1554-1560`, `commands.rs:3378,3569` | BRF'yle bağlantısı yok: hangi malzeme yuvası/doku olduğunu bilmez, 3B önizleme kaydı canlı yenilemez. Eksik listesi kendi başlık yorumunda (`photo:44-70`). |
| DDS kalite/hız karşılaştırması (PSNR, yan yana, hata haritası) | ISPCTextureCompressor (arşivli) ölçüm envanteri: RGB+alfa PSNR, hata görüntüsü, süre/hız; `bc7enc_rdo` RDO/ERT; DirectXTex `texdiag compare/diff` | **YOK** | P2: içerik/kalite ölçümü; oyun hattı BC1/DXT5 için ileride. |
| PNG optimizasyonu (kayıpsız küçültme, metadata strip) | `oxipng` MIT P1: `optimize_from_memory`, `--dry-run`, `--strip safe`, `-o 2` | **YOK** — PNG data URL baytları aynen yazılır (`image_dds.rs:145-159`) | Rapor `oxipng.md:56`: isteğe bağlı alt süreç, geçici dosya + atomik rename şart (kaynak `lib.rs:247-268` doğrudan üstüne yazar). |
| Paletli PNG / pngquant kalitesi | `libimagequant` GPL-3.0 → **kod alınamaz** (rapor `libimagequant.md`) | **YOK** | Gerekirse `image` `color_quant` (MIT/Apache) yolu; rapor `libimagequant.md:40,49`; P2. |
| SVG raster/önizleme | `resvg`/`tiny-skia` MIT/Apache + BSD-3 P1: `usvg` → `tiny_skia::Pixmap` → PNG; güvenlik sınırları (1M öğe, 1 GiB SVGZ) | **YOK** — varlık/doku listesinde `.svg` yok; `read_image_data_url` mime listesinde yok (`image_dds.rs:20-39`) | Rapor `resvg.md:34,37`: doku/varlık önizlemesi ve J hattı için doğrudan aday; `default-features=false` önerilir. |

### 2.3 Ses (hiç yok)

| Özellik | OpenBRF / olgun araç (kanıt) | Bizde var/yarım/yok (dosya:satır) | Not |
|---|---|---|---|
| Ses dosyası listeleme | Forge `sounds`/`music` tabloları (`forge:49-50`); assets paneli ses grubu | **VAR (liste)** — `AUDIO_EXTS = ["ogg","wav","mp3","snd"]` (`assets:30,51`) | Yalnız dosya kartı; boyut/süre/örnekleme yok. |
| Uygulama içi çalma (play/pause/seek/volume/speed) | `rodio` MIT/Apache P1: `Player` play/pause/try_seek/set_volume/set_speed/get_pos/len (`rodio.md:20`); `kira` P2: mikser/efekt/spatial/clock (`kira.md:17-21`); `symphonia` MPL-2.0 P1 **yalnız referans** (`symphonia.md:26-28`) | **YOK** — assets'te tıklama `openExternal` (`assets:400-401`); `studio/src-tauri/Cargo.toml`'da ses bağımlılığı yok; `rodio`/`symphonia`/`cpal` eşleşmesi yalnız `assets:51` etiketi | Rapor `rodio.md:3,33`: bugün yalnız dış uygulamada açılıyor; ilk sürüm `Decoder` + `Player` + `try_seek`/`get_pos`/`len`/`set_volume`. |
| Ses metadata / dalga formu / ön izleme | `symphonia` raporu `symphonia.md:33-34`: başlık/örnekleme/kanal/süre, PCM'den peak/RMS dalga özeti, `probe→track→decoder` hata modeli | **YOK** | — |
| `.snd` (Warband kendi biçimi) desteği | `rodio.md:34,51`: Rodio `.snd` çözmez; ayrı format incelemesi gerekir | **YOK** — uzantı listede (`assets:30`) ama açma/çözme yok | `.snd` yalnız harici uygulamaya gidiyor; format doğrulanmadı. |
| Ses dönüştürme / WAV yazma / kayıt | `rodio` `wav_output` bayrağı, `recording`/`microphone.rs` (`rodio.md:18,22,36`) | **YOK** | — |
| Ses tablosu ↔ dosya bağlama | Forge tablo detayı | **YOK** — forge yalnız `sounds`/`music` başlık/açıklamasını tanır (`forge:49-50,59`); kayıttan dosya açma/çalma yok. `audit` seslerin varlığını ayrı panelde kontrol eder (`audit:1-8`) | Müzik/ses dosya adları tabloda yaşıyor, oynatıcı yok. |
| Marker/loop/kanal/şiddet düzenleme | — | **YOK** | `uw_cli/src/core_build_sounds.rs` derleme tarafı; Studio tarafı yok. |

### 2.4 Forge kayıt bağlama ve panele yollama

| Özellik | OpenBRF / olgun araç (kanıt) | Bizde var/yarım/yok (dosya:satır) | Not |
|---|---|---|---|
| Tablo gezgini (okuma, arama, tipli alan) | — | **VAR** — forge üç bölgeli kayıt/tablo gezgini (`forge:1-8,705-759`); decompile `listRecords` (`:923`) veya UW projesi `tableProjectRecords` (`:785-790`); tipli kayıt (`:722-724,995-997`); satırlarda insan özeti/arama (`:155-261,946-965`); `ROW_CAP=250` (`:15`) | `sounds`/`music` tabloları dahil tüm tablolar (`forge:25-60`). |
| UW kaynağında alan düzenleme | — | **YARIM** — `isUwSource` iken metin alanları düzenlenir ve `api.saveRecordText` ile yazılır (`forge:742,999-1001,1031`); tek uçuş izni (`:1019-1024`); decompile/.txt modunda düzenleme yok (salt-okur v1, `forge:1`) | Kayıt ekle/sil/çoğalt yok; yalnız metin token'ı alanları. |
| Kayıttan varlığa atlama (item→mesh/doku, troop→sahne, sound→dosya) | OpenBRF modül bütünlüğünde kullanım zinciri (`iniData.cpp:285`; wiki "Used-by") | **YOK** — forge kayıt detayında `mesh`/`texture`/`brf`/`sound` bağlantısı yok; grep bu kelimeleri yalnız tablo başlıklarında buluyor (`forge:49-50,59`). `audit` paneli yalnız "eksik var mı" der (`audit:1-8`) | Kayıt ↔ varlık çift yönlü zıplama sıfır. |
| Varlıktan kayda atlama ("bu mesh'i hangi item kullanıyor") | Wiki "Used-by": mesh'ten txt kullanımları | **YOK** — model3d/assets/photo hiç Forge tablolarını okumaz; `api.ts` varlık panelleri yalnız `parseBrf*`, `listFiles`, görsel komutlarını çağırır (`api.ts:295-346,534-540`) | `xrefs_for` komutu var (`api.ts:281-283`) ama BRF nesne adıyla tablo kullanımını birleştiren yol yok. |
| Panele yollama | — | **YARIM** — assets: model→`openPanel("model3d", {path})` (`assets:396-397`), görsel→`openPhoto` (`:398-399`), ses→harici (`:400-401`), diğer→harici; model3d: görselse "Fotoğraf tezgâhında aç" düğmesi (`model3d:803-814`); forge'den varlığa yol yok | Tüm yönlendirme ham dosya yolu ile; nesne seçimi (mesh/malzeme/doku) taşınmıyor. `photo` tam ekran tezgâh (`panels.ts:161-171`). |
| Varlık denetim paneli | Wiki "Verify-module tool" tek çatıda | **VAR (ayrı panel)** — `audit/index.tsx:1-8`: item/scene-prop `meshes`/`mesh` alanları çalışma alanı BRF mesh'lerine karşı, dokular BRF özetlerinin çözülememiş malzeme dokularına karşı, sesler `sounds` tablosu örnek listesinin klasör ses dosyalarına karşı; `BRF_SCAN_CAP=200` (`:25`); çağrılar `tableProjectRecords`/`listFiles`/`parseBrfSummary` (`:114-115,160`) | Panel ayrı (`panels.ts:152-160`, "overflow" ray); sonucu model3d/forge/photo'ya zıplatmaz; module.ini sırası, kullanılmayanlar, bayrak/eksik malzeme modül taraması yok. |

---

## 3. İş akışı farkı

### OpenBRF (olgun akış)
1. **Modülü aç:** `module.ini`'yi hızlı tara (`iniData.cpp:285`; wiki "Fast ini loading"),
   modüldeki tüm BRF'leri ve txt kullanımlarını belleğe al; `reference.brf` bulunur
   (`mainwindow.cpp:835-836`).
2. **Nesne ağacında gez:** meshes / materials / textures / shaders / skeletons /
   animations / collision bodies tek listede; arama ve txt kullanımına göre renk/rozet
   (wiki "Search", "Scanning of txt").
3. **3B önizle (tek panel):** seçili nesne sağdaki "Data" / "View" sekmeli denetçide
   (`guipanel.ui:44,510`), ortadaki GL görünümünde doku, tel kafes, normaller/kemik
   renklendirme, referans iskelet/animasyon, hit-box, cetvel, prob ve karşılaştırma
   (M) ile incelenir; Ctrl+T doku, Space referans gizle, WASD gezinme.
4. **Zinciri takip et:** mesh→materyal→doku/shader Ctrl+sol/sağ veya etiket
   tıklamasıyla; "Used-by" ile ters yön (hangi nesne/txt kullanıyor).
5. **Düzenle veya araç çalıştır:** bayrak/ad alanlarını değiştir; normalleri/tangent'leri
   hesapla, LOD üret, body'yi mesh'ten kur, auto-quad, rigging transfer/reskeletonize,
   UV dönüştür, renk/HSB, OBJ/PLY/DAE/SMD/MD3/MA içe-dışa aktar; çoklu seçimle grup
   düzenle; kes/kopyala/yapıştır ile BRF'ler arası nesne taşı.
6. **Doğrula ve kaydet:** "Verify-module" eksik doku/çift item/bilinmeyen malzeme/
   module.ini sıra hatasını raporlar; "Show unreferenced DDS" kullanılmayan dosyaları
   gösterir; BRF dosyası yerinde kaydedilir (`exportBrf`).

### UW Studio (bugünkü akış — dört ayrı, birbirini tanımayan panel)
1. **Varlıklar** (`assets`) düz bir dosya kartı listesidir: uzantıya göre Model / Doku /
   Ses / Diğer grupları, ad+yol araması (`assets:27-30,87-98,306-321`). Kart tıklaması
   yalnız dosya yolunu taşır: BRF→model3d, görsel→photo, ses→işletim sistemi
   (`assets:394-404`). Küçük resim, özet, kullanım sayısı, sağ tık eylemi yok.
2. **3B Model** (`model3d`) tek `.brf`'yi açar, **tek mesh**i taban karesiyle çizer
   (`model3d:521-597`). Doku adı malzemenin `diffuseA`'sından türetilir ve yalnız üç
   sabit yol taranır (`brf.rs:624-641`); doku yoksa düz renk + rozet (`model3d:292-307`).
   "Bilgi" çekmecesi varsayılan kapalıdır (`:180`), LOD gizleme yalnız listedir.
   Düzenleme, kaydetme, içe/dışa aktarma, iskelet/anim/body/collision yok; dosya
   bulunamazsa kullanıcı OpenBRF/Blender'a yönlendirilir (`model3d:626,817-818`).
3. **Fotoğraf** (`photo`) ayrı tam ekran tezgâhtır (`panels.ts:161-171`): fabric.js
   katmanlı düzenleme (`photo:27-70`), PNG veya **yalnız BC1** DDS kaydı
   (`:1766-1810,2776-2780`), Photocraft'ı ayrı pencerede açma (`:1554-1560`). Hangi
   BRF/malzeme için açıldığını bilmez; kaydedince 3B önizleme kendiliğinden tazelenmez
   (model3d dokuyu yalnız `detail`/`sceneReady`/`flipUvV` değişince yükler,
   `model3d:521-597`).
4. **Forge** (`forge`) tablo gezginidir (`forge:1-8,705-759`): decompile veya UW
   kaynağından kayıtları okur, UW alanlarını düzenler (`:1031`). `sounds`/`music`/
   `items`/`scenes` kayıtları varlık dosyalarına bağlanmaz; bir item'dan mesh'ine veya
   bir sound'dan dosyasına atlama yoktur.
5. **Varlık Denetimi** (`audit`) ayrı panelde yalnız varlık varlığını kontrol eder
   (`audit:1-8`); çıkan eksiği tıklayıp ilgili kayda/nesneye götürmez.

**Fark özeti:** OpenBRF'de varlık bir **graf düğümüdür** (modül → BRF → nesne →
materyal → doku/shader; kayıt metni → kullanım) ve tek pencerede görüntülenir,
düzenlenir, araçlarla işlenir, doğrulanır ve kaydedilir. Bizde varlık bir **dosya
kartıdır**; dört panel ham yol dışında hiçbir şey paylaşmaz, BRF'ye yazılamaz, modül
bütünlüğü hesaplanmaz ve ses/doku denetimi ayrı ayrı yerlerde kalmıştır. Sonuç:
kullanıcı bir item'ın neden görünmediğini bulmak için dosyaları elle gezmek, OpenBRF
veya harici editöre çıkmak zorundadır; "maksimum kapsam" ölçüsünde bu dört panelin
mevcut hâli eksik sayılır.

---

## 4. Tam kapsam tasarım önerisi — "Varlık Atölyesi"

### 4.1 Hangi paneller birleşmeli?

| Panel | Karar | Gerekçe |
|---|---|---|
| `assets` + `model3d` + `audit` | **Tek panelde birleşir: "Varlıklar" (Varlık Atölyesi)** | Üçü de aynı sorunun parçası: "bu modülde ne var, nasıl görünür, neye bağlı, neyi bozuk?" (`assets` dosya listesi, `model3d` teknesne önizleme, `audit` var-yok kontrolü). `panels.ts:130-160` üçünü zaten aynı `assets` kategorisine koyuyor; ayrılık kullanıcıya gereksiz sekme ve bağlamsız zıplama getiriyor. |
| `photo` | **Ayrı üst düzey panel olmaktan çıkar; Varlık Atölyesi içinde "Doku" sekmesinin "Düzenle" tam ekran yüzeyi olur** (mevcut fabric tuvali korunur, dış Photocraft köprüsü düğme olarak kalır) | Doku düzenleme, doku görüntüleme/denetleme işinin bir alt kipidir. Böylece açarken "hangi doku, hangi malzeme yuvası, hangi mesh" bağlamı taşınır; kaydetme sonrası 3B önizleme tazelenir; BC1/DDS uyarısı ve format seçimi malzeme bağlamında gösterilir. Mevcut tam ekran foto tezgâhı doğrudan dosya açma için `openPhoto` kısayolu olarak kalır. |
| `forge` | **Tablo editörü olarak kalır (çözülmez), ama çift yönlü bağlanır:** kayıt detayında "Bağlı varlıklar" şeridi (item→mesh/doku minik 3B+görsel; sound/music→dalga+oynat; scene→sahne prop mesh'leri) ve her öğede "Varlık Atölyesi'nde aç"; Atölye'de "Used by" listesinden Forge kaydına tıkla | Forge tüm tabloların (30+) kayıt editörüdür, varlık görüntüleyicisi değil; onu yutmak tablo editörünü zayıflatır. Ancak `sounds`/`music`/`items`/`scenes` kayıtları varlıklara isimle bağlıdır ve `audit` bu bağı zaten kaba biçimde kuruyor (`audit:1-8`); tek ortak **referans dizini** (asset ↔ record) iki panelce paylaşılır. |

Yani nihai yapı: **1 çatı panel = Varlık Atölyesi (`assets`+`model3d`+`audit`+`photo` düzenleme yüzeyi)**,
**Forge = kayıt paneli (ortak referans dizinini kullanan bağlantılı komşu)**, `photo`
tam ekran stand-alone kısayolu korunur. Varlık Atölyesi dock'ta tek sekmedir; içinde
sekmeler + ortak durum çubuğu vardır.

### 4.2 Modlar / sekmeler (üst şerit)

| Sekme | İçerik | Kaynak panel |
|---|---|---|
| **1. Gezgin** | Modül ağacı: `module.ini` sırası → BRF dosyaları → nesne türleri (Mesh'ler, Materyaller, Dokular, Shader'lar, İskeletler, Animasyonlar, Çarpışmalar, Hit-box'lar) + modül dışı klasörler (Textures/CommonRes/Resource/Sounds/Music); sanal liste (10k+ nesne için); arama tüm alanlarda; "kullanılıyor / kullanılmıyor / eksik / fazla" filtreleri; sürükle-bırak | assets + audit + OpenBRF "module" |
| **2. 3B** | Sol: sahne ağacı (seçili BRF veya modül; çoklu seçim, göz/gizle, kilit, sırala). Orta: three.js viewport (gerçek zamanlı doku, alpha/cutout, bump/spec yaklaşığı, wireframe, normaller, teğetler, köşe rengi, iskelet çizgileri, skin ağırlık renklendirmesi, LOD seçici, vertex-anim kare oynatıcı, referans animasyon/skin, hit-box/body X-ray overlay, cetvel, prob XYZ, ızgara/zemin, ortam ışığı). Sağ: Data + View denetçisi (nesne alanları düzenlenebilir form: bayraklar, ad, malzeme, doku yuvaları, sayılar). Alt: çizgi/zaman çizelgesi (animasyon oynatma, kare adım). | model3d + OpenBRF |
| **3. Doku** | Galeri/ızgara: küçük resim + ad + çözünürlük + biçim + mip + disk boyutu + son kullanım (hangi materyal/mesh). Seçince: büyük önizleme, kanal düğmeleri (RGB / Alfa / iki yana karşılaştırma), mip seçici, piksel inceleme (x,y,renk), DDS başlık/denetim paneli, "Düzenle" (Photo fabric tam ekran) / "Photocraft'ta aç" / "Dışarıda aç", "DDS olarak kaydet" format+kalite seçenekli sihirbaz, "PNG olarak dışa aktar". SVG/WebP/GIF/TIFF/ICO okuma önizlemesi. | photo + image_dds + OpenBRF "Texture data" |
| **4. Materyal & Gölgelendirici** | Malzeme tablosu (ad, shader, 5 slot: diffuseA, diffuseB, bump, environ, specular; coeff, specular RGB, bayraklar) + küçük doku önizlemeleri + otomatik tamamlama (doku adları, modüldeki dosyalar); shader listesi (ad, bayrak, teknik, alternatifler, opsiyonlar salt/ileride düzenleme); "bu malzemeyi kullanan mesh'ler"; malzeme düzenleme formu + anında 3B önizleme | model3d eksikleri + OpenBRF |
| **5. İskelet & Animasyon** | İskelet ağacı (kemik hiyerarşisi, matris/konum), animasyon listesi (kare sayısı, süre), zaman çizelgesi oynatıcı (oynat/duraklat/adım/döngü/hız), referans skin seçici, kemik ağırlığı denetimi; ileri araçlar (reskeletonize, rigging transfer, animasyon bölme/timing aktarımı) | OpenBRF |
| **6. Çarpışma** | Body ağacı (composite/sphere/capsule/face/manifold), X-ray overlay 3B'de, primitif ekle/düzenle/sil, mesh'ten body üret, auto-quad, ölçek/döndür/taşı/aynala/birleştir, OBJ içe-dışa aktar | OpenBRF |
| **7. Ses** | Ses & müzik dosyaları listesi (oynatıcı durumu, süre, örnekleme/kanal/biçim, dosya boyutu, bağlı `sounds`/`music` kayıtları), dalga formu (peak/RMS), oynat/duraklat/seek/oynatma hızı/ses seviyesi/döngü, dosya değiştir/dışa aktar (WAV), `.snd` için net "desteklenmiyor/biçim doğrulanmadı" mesajı veya ayrı çözücü | yeni (rodio + uygun lisanslı decoder; §5 P1) |
| **8. Tanılama** | Tek tıkla "Modülü doğrula": eksik doku (checkerboard + hangi dosya arandı), bilinmeyen malzeme, kırık mesh indeksi, bayrak dışı değerler, `module.ini` sıra hatası (`uses X, which appears later`), çift item/nesne, kullanılmayan DDS/BRF nesnesi, boş/kullanılmayan malzeme yuvası, ses dosyası eksikliği, DDS başlık/biçim uyumsuzluğu. Her satır tıklanınca ilgili sekmeye/nesneye/kayda zıplar; "Tümünü seç", "CSV kopyala", "Yalnız bu dosya" filtreleri. | audit + OpenBRF verify + unref DDS |
| **9. İçe / Dışa Aktar** | Sihirbaz: kaynak/hedef (statik mesh, iskeletli mesh, iskelet, animasyon, vertex anim, çarpışma gövdesi, BRF, tüm sahne); biçim seçimi (OBJ, PLY, DXF, DAE, OFF, SMD, MD3, MA, collision OBJ; Blender dış süreç köprüsüyle GLB/GLTF); seçenekler (eksen/ölçek, malzeme/dokular, otomatik normal/merge, kopyalanan dosyalar, hedef BRF); sürükle-bırak da aynı sihirbazı açar; ilerleme/iş kuyruğu (UI donmaz). | OpenBRF import/export + Blender köprüsü |

### 4.3 Kısayollar (OpenBRF + modern editör alışkanlığı)

| Kısayol | Eylem | Not |
|---|---|---|
| `F` | Seçili nesneye odakla / çerçevele | model3d'deki `frameCamera` (`model3d:481-517`) düğmeye bağlanır |
| `W A S D` (+`Shift` hız) | 3B içinde serbest gezinme | OpenBRF `glwidgets.cpp:3057-3064`; OrbitControls yanında kip |
| `G` / `T` / `N` | Tel kafes / doku / normaller kipi | OpenBRF View düğmeleri (`guipanel.ui:699,715`) |
| `M` | Seçiliyle karşılaştır (yan yana veya birleşik) | OpenBRF `guipanel.ui:549` |
| `Space` | Referans skin/animasyonu gizle-göster | OpenBRF `guipanel.ui:597` |
| `Ctrl+T` | Doku kanalı döngüsü (RGB → Alfa → ikisi) | OpenBRF `guipanel.ui:718` |
| `Ctrl+Sol` / `Ctrl+Sağ` (veya `Alt+Sol/Sağ`) | Kullanım zincirinde geri / ileri (mesh↔materyal↔doku↔kayıt) | OpenBRF module navigation |
| `P` / `,` `.` | Animasyon oynat-duraklat / önceki-sonraki kare | — |
| `L` | LOD seçici (varsa `.lod0..N`) | mevcut "LOD gizle" düğmesi kısayola bağlanır |
| `Ctrl+S` | Kaydet (önce doğrula + otomatik yedek + atomik yazma) | OpenBRF kaydı; UW'de yedek zorunlu |
| `Ctrl+Z` / `Ctrl+Y` | Geri al / yinele (nesne düzenlemeleri + doku düzenleme ayrı yığın) | — |
| `Ctrl+C` / `Ctrl+V` / `Ctrl+X` | Nesne kopyala / yapıştır / kes (BRF'ler arası panoya taşı) | OpenBRF cut/copy/paste |
| `Ctrl+Shift+V` | Rigging yapıştır (örnek mesh'ten hedefe) | OpenBRF "paste rigging" |
| `F2` | Yeniden adlandır | dosya ağacı standardı |
| `Ctrl+F` / `/` | Gezgin/nesne arama | OpenBRF Search |
| `F5` | Tanılamayı yenile (modül doğrula) | `Ctrl+Shift+V` rigging yapıştırmada kalır |
| `Ctrl+1..9` | Sekme geçişi (Gezgin, 3B, Doku, Materyal, İskelet, Çarpışma, Ses, Tanılama, Aktar) | — |
| `1/2/3/4` (sahne üzerinde) | Doku yokken düz / doku / tel kafes / normaller hızlı geçişi | öneri; OpenBRF düğme karşılıklarıyla uyumlu |

### 4.4 Önizleme davranışı

- **Tek doğruluk kaynağı önbellek:** Açık modülün tüm BRF özetleri (nesne, malzeme,
  doku, kullanım grafiği, parser uyarıları) bir kez taranır; dosya değişince (mtime+boyut)
  yalnız ilgili BRF yeniden okunur. Mevcut Tauri `brf_origin_cache` / kardeş malzeme
  önbelleği (`studio/src-tauri/src/brf.rs:48-169`) bu katmanın temelidir.
- **Görüntü türü göstergeleri:** Her nesne satırında durum noktası/rozet — kullanılıyor
  (yeşil), kullanılmıyor (soluk), eksik doku (sarı checkerboard), bozuk (kırmızı).
  Doku bulunamazsa 3B'de düz renk değil **damalı doku** + nedeni (hangi yollar arandı)
  (OpenBRF mini-diagnostic).
- **Senkron seçim:** Gezgin'de bir doku seçilince 3B'de onu kullanan mesh vurgulanır;
  materyal seçilince 3B'de o materyalli mesh'ler yanıp söner; Forge kaydı seçilince
  Atölye "Bağlı varlıklar" çekmecesi açılır. Kaydetmeden önce etkilenen nesne sayısı ve
  değişiklik özeti ("3 nesne, 1 dosya") onay kutusunda gösterilir.
- **Doku düzenleme entegrasyonu:** Photo sekmeye gömülü tam ekran açılır; üstte
  "düzenlenen doku: `<ad>.dds` · malzeme `<M>` · yuvası `diffuseA` · 3B'ye dön" şeridi.
  Kaydetmede hedef DDS biçimi (DXT1 / DXT5 / BC5 / sıkıştırılmamış / mip sayısı) ve
  "kaydet + 3B önizlemeyi tazele" varsayılanı vardır; kayıp uyarısı (BC1 1-bit alfa,
  DXT1 alfa kaybı) mevcut dürüstlük bildirimi (`photo:533-542,2593-2620`) korunarak
  format seçimine bağlanır. Altta "Önceki hâli geri yükle" (otomatik yedek) ve
  "orijinalle karşılaştır" (yan yana/alfa farkı) vardır.
- **Ses önizleme:** Kart üstünde dalga (PCM'den peak/RMS), büyük görünümde zaman
  çizelgesi + oynat/duraklat/seek/ses/hız. `.snd` için ya çözücü ya açık "bu biçim
  henüz çözülemiyor" mesajı; yanlış "çalınabilir" izlenimi verilmez.
- **Atomik kaydetme düzeni (kural 1):** Her BRF/doku yazması `*.tmp` → yeniden
  ayrıştırıp doğrula → değişen dosyanın zaman damgalı yedeği → atomik `rename`.
  Yazma sırası OpenBRF yazma sırasıyla aynıdır (bölüm sırası `brfData.cpp:239-251`:
  `rfver 1` ise, texture→shader→material→mesh→skeleton→anim→body→`end`; bu sıra
  yalnız *davranış referansıdır*, kod GPL'dir). Yazıcı `mab-tools` Unlicense şeması +
  kendi sentetik fixture'larımızla sıfırdan Rust yazılır (`openbrf-redux.md:27,53`;
  `openbrf.md:27,53`).

### 4.5 ASCII yerleşim krokisi — Varlık Atölyesi (tek panel)

```
┌────────────────────────────────────────────────────────────────────────────────────┐
│  [Varlıklar]  Proje: my_mod   ▼ modül: my_mod/module.ini   🔍 nesne ara…   ▶Doğrula │
│  Gezgin │ 3B │ Doku │ Materyal │ İskelet │ Çarpışma │ Ses │ Tanılama │ Aktar         │
├──────────────┬───────────────────────────────────────────────┬─────────────────────┤
│ MODÜL /     │                                               │  DENETÇİ (Data)      │
│ NESNELER    │                3B GÖRÜNÜM (viewer)             │  [Data] [View]       │
│ ▼ Resource/ │                                               │  Ad:  sword_mesh      │
│   ▼ weapons │           3B model / çoklu seçim              │  Bayrak: 0x20000     │
│     mesh    │                                               │  Materyal: sword_mat  │
│      ⚔ lod0 │        ┌──────────────────────┐               │  Doku yuvaları        │
│      ⚔ lod1 │        │                      │               │   diffuseA [🖼][▶]   │
│      ⚔ lod2 │        │                      │               │   bump    [🖼]       │
│     material│        └──────────────────────┘               │   specular[🖼]       │
│     texture │             (Wireframe/Doku/Normall)           │                       │
│     shader  │                                               │  İstatistik           │
│ ▼ bodies    │   ┌─ araç çubuğu: [Kip▾][LOD▾][UV][⚙]┐         │  üçgen/köşe/bbox     │
│ ▼ skeletons │   │ [▶‖ ⏮ ⏭]  kare 12/40  ───●────  │         │  Kullanılıyor: 3 use │
│ ▼ anims     │   └──────────────────────────────────┘         │  Uyarılar (2)        │
│ ⟶ Used by   │                                               │  [Varlık Atölyesi'nde│
│ (kullanım   │   tanılama şeridi: ⚠ eksik doku / kullanılmayan │   aç] [Dışarıda aç]  │
│  zinciri)   │                                               │                     │
├──────────────┴───────────────────────────────────────────────┴─────────────────────┤
│ ALT ŞERİT (bağlamsal): Doku: [küçük resim][çözünürlük/biçim/mip/boyut][Düzenle✎]        │
│  veya Ses: [dalga formu][▶ ‖ 0:12/1:04][ses ──●──][hız 1.0x][kayıt: snd_swing]        │
│  durum: son kayıt 14:02 · değişiklik: 0 · ⚠ 4 tanılama · kaydet Ctrl+S            │
└────────────────────────────────────────────────────────────────────────────────────┘
```

Not: Doku düzenleme kipi açıldığında (Photo fabric) alt şerit üstteki bağlam şeridine
dönüşür ("`<ad>.dds` · malzeme `<M>` · yuva `diffuseA` — [3B'ye dön] [DDS olarak kaydet ▾]");
Photocraft dış penceresi ayrı düğmedir. Forge ekranında ise kayıt detayının sağ sütununda
"Bağlı varlıklar" mini şeridi (mesh küçük 3B + doku küçük resmi + "Atölye'de aç") durur.

---

## 5. Eksik listesi (öncelikli) — hepsi hata sayılır

### P0 (varlık aracı bunlar olmadan OpenBRF'in temel işini yapamaz)

| # | Eksik | Neden P0 (kanıt) |
|---|---|---|
| P0-1 | **BRF yazıcı + güvenli kaydetme** (düzenleme, ad/bayrak/malzeme/yuva değişikliği, yeni/sil/kopyala-taşı, geri al; atomik yazma + yedek + yaz-sonra-oku doğrulama) | Bugün hiçbir BRF yazma yolu yok (`docs/bilgi/brf-formati.md:129`; `studio/src-tauri/src/lib.rs:112-113` yalnız iki okuma komutu; `model3d:320` "BRF yazma yok"). OpenBRF'in varlık nedeni düzenleyip kaydetmektir (wiki "Loading & saving"). `mab-tools` Unlicense şeması `docs/acikkaynakarastirma/repolar/mab-tools.md` mevcut. |
| P0-2 | **Tam BRF veri modeli:** ek kareler (vertex anim/morph), deri ağırlıkları + kemikler, iskelet/animasyon gerçek verisi, çarpışma geometrisi (composite/sphere/capsule/face/manifold), shader teknik/opsiyonları | Parser bunları "parsed-and-skipped" (`crates/uw_studio/src/brf.rs:11-15,353-374,428-447,547-644`); DTO base frame'den ibaret (`api.ts:249-268`; `studio/src-tauri/src/brf.rs:767-795`). Veri okunmadan ne görüntüleme, ne araç, ne de kayıpsız yazma olur. |
| P0-3 | **Tek Varlık Atölyesi + modül referans grafiği:** `assets`+`model3d`+`audit` birleşmesi; `module.ini` taraması (sıra/eksik/çift), `Used-by`, kullanılmayan DDS/nesne, tanılama satırından zıplama; kayıt ↔ varlık ortak dizini | Bugün dört panel ham yol dışında bağsız (`assets:394-404`; `model3d` salt tek dosya; `audit:1-8` ayrı; `forge` varlık kelimelerini yalnız başlıkta bilir `forge:49-50`). `module.ini` hiç okunmuyor; `uw_cli/src/assets.rs` Studio'dan çağrılmıyor. OpenBRF'in en ayırt edici iş akışı (wiki "Module management", "Used-by", "Verify-module", "Show unreferenced DDS") tamamen eksik. |
| P0-4 | **Doku/DDS tam hattı + doku denetçisi:** BC1'in yanında DXT3/DXT5 (alfa), BC5 (normal map), sıkıştırılmamış, mip seçimi, klasik D3D9 başlık güvencesi; okuma/başlık/mip/biçim/boyut raporu; DX10 uyarısı; doku galerisi + kanal/RGB-Alfa görünümü + mip seçici; WebP/GIF/TIFF/ICO okuma tutarlılığı | Yazma yalnız PNG→BC1 (`image_dds.rs:145-163,298-345`), okuma `image` DXT1/3/5 + dar fallback (`:69-86,347-423`; `Cargo.toml:31`); başlık/mip/disk boyutu raporu yok. Rapor `image-dds.md` P0 saf Rust `dds` crate (`intel_tex_2` bağımlılığı yok, `image_dds.rs:166-172` gerekçesi bu adı karıştırıyor: `image-dds.md:47`), BC1/BC2/BC3/BC4/BC5/BC7 + mip + başlık API'si. Photo seçici WebP/GIF gösterir ama backend çözemez (`image.md:40,65`; `image_dds.rs:20-39,96-111`). |
| P0-5 | **3B görüntüleyici OpenBRF paritesine çıkarma:** seçili tek mesh yerine tüm sahne/çoklu seçim/yan yana karşılaştırma; görüntüleme kipleri (wireframe, normaller, teğet, köşe rengi, iskelet çizgileri, rigging renklendirmesi, alpha/cutout, bump/spec, LOD seçme); animasyon/kare oynatıcı; referans skin/animasyon; hit-box/body X-ray; cetvel/prob; ışık/zemin; düz renk yerine damalı "doku yok" + nedeni | Bugün tek mesh taban kare, yalnız `diffuseA` (`model3d:521-597`; `brfThree.ts:67-138`); LOD yalnız liste filtresi (`model3d:877`); animasyon/iskelet/body hiç çizilmez; kısayol yok. OpenBRF wiki "Viewing" + `guipanel.ui` (Data/View sekmeleri, `:44,510`, kısayollar `:549,597,718`). |
| P0-6 | **Malzeme/doku çözümleme ve malzeme düzenleme:** `module.ini` + CommonRes/Resource ortak klasörleri; 5 yuvanın (diffuseA/B, bump, environ, specular) çözülüp denetlenmesi; doku adı otomatik tamamlama; malzeme formu + shader/opsiyon görünümü; kullanılmayan malzeme/bilinmeyen shader | Çözümleme yalnız 3 sabit yol + aynı klasör kardeş taraması (`studio/src-tauri/src/brf.rs:125-169,624-641`), yalnız `diffuseA` kullanılıyor (`:572-590`; `model3d:542-582`); `diffuseB/environ/specularCoeff/specularColor` DTO'da var ama UI'da yok (`api.ts:210-221`, `model3d:1104-1115`); shader içeriği hiç okunmuyor (`brf.rs:353-374`). Doku `flags` okunup atılıyor (`brf.rs:342-351`). |

### P1 (olgun araçta var; maksimum kapsam için en kısa sürede)

| # | Eksik | Neden P1 |
|---|---|---|
| P1-1 | **Mesh işlemleri + nesne işlemleri + geri al/yinele:** normaller/teğetler hesapla, birleştir (normalleri renormalize), hard-edge, backface aç/kapa, köşe rengi/HSB, ambient occlusion, aynala/ölçekle/döndür, UV dönüşümü, LOD üretimi, adapt-to-res; çoklu seçim grup düzenle; BRF'ler arası kes/kopyala/yapıştır; ekle/sil/çoğalt/sırala | OpenBRF'in "Tools for 3D meshes" ve "Basic editing" seti (`brfMesh.cpp:869,875,678,1642,2228,2426,2436,3230`; `ask*Dialog.ui`). P0-1/P0-2'nin üzerine oturur; olmadan düzenleyici yalnız ham alan editörü olur. |
| P1-2 | **İçe/dışa aktarma matrisi + Blender köprüsü:** OBJ/PLY/DXF/DAE/OFF statik mesh; SMD iskelet/rigged mesh/animasyon; MD3/ayrık kare vertex anim; MA/MB; çarpışma OBJ; tüm BRF içe/dışa; sürükle-bırak; seçenekli içe aktarma (normal/merge, ölçek/eksen, malzeme); Blender'ı kullanıcının kurulu yolundan `--background --factory-startup --python` dış süreçle GLB/GLTF üretme (iş kuyruğu, timeout, log) | OpenBRF wiki "Importing & exporting"; `main_ImpExp.cpp:128-1081`; klon `ioOBJ.cpp`, `ioSMD.cpp`, `ioMD3.cpp`, `ioMB.cpp`. Blender P1 raporu (`blender.md:36-46,61`): paketlenmez, dış süreç; GPL kodu alınmaz. Model3d seçicisi yalnız `.brf` (`model3d:604-606`). |
| P1-3 | **Ses sekmesi (gerçek oynatma + analiz):** uygulama içi play/pause/seek/ses/hız/konum/süre, PCM dalga formu (peak/RMS), format/örnekleme/kanal/başlık bilgisi, `sounds`/`music` kaydıyla bağ, WAV dışa aktarma; `.snd` için ayrı çözücü veya açık "henüz yok" mesajı. Bağımlılık seçimi: `rodio` MIT/Apache + lisansı netleştirilmiş decoder seti (`default-features=false` + hound/minimp3/claxon/lewton ile Symphonia MPL'siz seçenek, `rodio.md:17,28,56`); Symphonia MPL-2.0 yalnız referans/ayrı lisans kararı (`symphonia.md:26-28,55`); `kira` P2 | Bugün hiç yok: tıklama harici uygulama (`assets:400-401`); Cargo'da ses bağımlılığı yok. Rapor `rodio.md:3,33,56` P1; `symphonia.md:33-35` P1 yetenek listesi; `kira.md:12,53` P2. Forge `sounds`/`music` tabloları (`forge:49-50`) varlığa bağsız. |
| P1-4 | **Photo'yu Varlık Atölyesi'ne bağlama:** Doku sekmesinden "Düzenle" ile bağlamlı açılış, malzeme/yuva bilgisi, kaydet+DDS biçim seçimi (DXT1/BC5/sıkıştırılmamış/mip), kaydettikten sonra 3B önizlemeyi tazeleme, otomatik yedek + "orijinalle karşılaştır"/geri yükle, PNG/JPEG/WebP/TGA dışa aktarma | Photo bugün bağımsız tam ekran (`panels.ts:161-171`), yalnız PNG/BC1 DDS yazıyor (`image_dds.rs:145-163`), 3B'yi tazelemiyor (`model3d:521-597` bağımlılıkları). Kullanıcı doku düzenleme ile model önizlemeyi elle döngüye sokuyor; rapor `image.md:41,46` ve `oxipng.md` (isteğe bağlı "kazanç X bayt" optimizasyonu P2 olarak). |
| P1-5 | **Forge ↔ varlık çift yönlü bağlantı:** kayıt detayında "Bağlı varlıklar" (item→mesh+doku; scene→prop; sound/music→dosya+dalga+oynat; troop→sahne/kıyafet), "Atölye'de aç"; Atölye'de "Used by" listesinden kayda tıkla; Forge'da asset alanları için otomatik tamamlama (mevcut `sounds`/`music`/`scenes` kayıtları) | `forge` kayıtları varlık kelimelerini yalnız başlıkta biliyor (`forge:49-50`); `audit` bağı kuruyor ama zıplamıyor ve `BRF_SCAN_CAP=200` (`audit:1-8,25`). OpenBRF "Used-by" txt kullanımlarını da gösterir (wiki). |
| P1-6 | **Çarpışma düzenleyicisi:** body ağacı, primitifler, X-ray overlay, mesh'ten body üretme, auto-quadrangulation, transform/merge, OBJ içe-dışa | Parser body'yi yalnız atlıyor (`brf.rs:547-644`); model3d hiç göstermiyor. OpenBRF wiki "Tools for Collision Objects"; klon `brfMesh.cpp:649` `AddToBody`, `brfBody.cpp`. |
| P1-7 | **İskelet & animasyon araçları:** kemik ağacı + konum/matris görüntüleme, animasyon zaman çizelgesi, ağırlık denetimi, rigging transfer, reskeletonize, animasyon bölme/timing aktarımı, skin/referans model | Veri okunmuyor (P0-2); OpenBRF wiki "Tools for skeletons/rigging/skeletal-animation"; klon `brfMesh.cpp:1160,2214`, `main_ImpExp.cpp:348-366`. |
| P1-8 | **Görsel biçim kapsamı ve güvenli çözme:** SVG önizlemesi (`resvg`/`tiny-skia`, `default-features=false` + öğe/derinlik/boyut sınırı), `image` feature genişletme (webp/gif/tiff/ico/pnm/qoi), `limits` + `catch_unwind` + çözülmüş piksel sınırı, EXIF yönü, thumbnail tek sarmalayıcı | `image.md:40-48,60-65` (P1); `image` raporu "decoders will panic on malicious input" uyarısı; `resvg.md:34,36-37,56` (P1); `tiny-skia.md:57`. SVG şu an hiç yok. |

### P2 (ileri seviye / ikincil; maksimum kapsam tamamlayıcıları)

| # | Eksik | Neden P2 |
|---|---|---|
| P2-1 | Doku sıkıştırma kalite laboratuvarı: PSNR (RGB/alfa), yan yana/hata haritası, hız, kalite ön ayarları, RDO/ERT paket boyu, BC7 yalnız içerik/önizleme; DirectXTex `texdiag` gönderen golden oracle; `bc7enc_rdo`/ISPCTextureCompressor referansları | Raporlar: `ispctexturecompressor.md:33-36,41` (arşivli P2), `bc7enc-rdo.md:38-41,61` (P2), `directxtex.md:30-32,50` (P0 yalnız oracle ama ürün işi değil), `intel-tex-rs.md:36,38,60` (P2). Oyun hattı DX9 BC1/BC3 öncelikli; P0-4 sonrası. |
| P2-2 | PNG optimizasyonu (`oxipng` alt süreç veya opsiyonel kütüphane, `--dry-run` kazanç raporu, `--strip safe`, `-o` seviyesi, geçici dosya + atomik rename) | Rapor `oxipng.md:33-41,46-48,56` P1 (iş önceliği varlık çekirdeği sonrası P2 diye sınıflandı). `libimagequant` GPL-3.0 olduğu için **alınmaz** (`libimagequant.md:3,30-33,65`). |
| P2-3 | Paletli PNG (istenirse `image` `color_quant` + `png` tRNS; pngquant kalitesi iddia edilmez, ölçülür) | `libimagequant.md:40,49`; `image.md:17` `color_quant`. |
| P2-4 | `uw assets` / `assets.lock` entegrasyonu: Studio'dan varlık adı/içerik kilidi denetimi, BRF ad dökümü CLI (`--dump` eşdeğeri) ve otomatik tamamlama beslemesi; paketleme raporunda varlık özeti | `crates/uw_cli/src/assets.rs:1-15,109,229-231` yalnız CLI/seam; `openbrf-redux.md` "Dump module content from prompt"; `mab-tools` P0 format oracle. |
| P2-5 | Ses/müzik ileri araçları: mikser/efekt/spatial/time çizelgesi (kira P2), kayıt, ses dönüştürme/peak-normalize; ses için `uw_sim` entegrasyonu | `kira.md:12,33,53` P2; `rodio.md:36` kapsam listesi (`recording`, `microphone`, `spatial`). |
| P2-6 | Blender glTF dışa aktarma seçenek envanteri tam kapsam (GLB/ayrık/gömülü, `export_apply`, `export_yup`, materyal/doku, animasyon/skin/morph, kamera/ışık, Draco/meshopt/KTX) ve iş kuyruğu programlı görevler | `blender.md:20-21,38-39,46,61` P1 seviyesinde referans; P1-2'deki köprünün genişletmesi. |
| P2-7 | Photo parite eksikleri (seçim araçları, adjustment layer'lar, katman maskeleri, blend mode'lar, 71 aracın kalanı, tipografi, filtre galerisi, Export As) | `photo/index.tsx:44-70` kendi EKSİK listesi; varlık/BRF hattından bağımsız genel görsel düzenleyici olgunluğu. |

---

## 6. Kanıt sınırları / doğrulanamayanlar

- **Forum sayfaları:** `forum.taleworlds.com/?threads/462517` 404;
  `forums.taleworlds.com/...72279` 403 — OpenBRF'in orijinal duyuru metni bu oturumda
  doğrudan okunamadı; özellik listesi yaşayan GitHub README'leri, wiki sayfası ve yerel
  klonla kanıtlandı.
- **Klon içerikleri:** `openbrf-redux` klonundan yalnız davranış/özellik envanteri ve
  satır referansı alındı; GPL-2.0 kodu/snippet/UI dosyası UW'ye taşınmadı. Klonun
  derlenip çalıştığı, LOD/collision çıktılarının doğruluğu bu denetimde denenmedi.
- **Bizim tarafta davranış:** Uygulama/oyun çalıştırılmadı; tüm "VAR/YARIM/YOK"
  hükümleri `grep` + kaynak okuma kanıtıdır (dosya:satır). Örneğin "3B'de doku
  yükleniyor", "DDS BC1 yazılıyor", "ses harici açılıyor" kaynak akışından çıkarıldı,
  ekran görüntüsü/oyun deneyiyle doğrulanmadı.
- **`.snd` biçimi:** Warband'ın kendi ses uzantısı listeleniyor (`assets:30`) ama
  çözücü yok; biçimin ayrıntısı bu denetimde incelenmedi ("ayrı format incelemesi
  gerekir", `rodio.md:51`).
- **Raporlardaki sayılar:** `envanter`/repo raporlarındaki yıldız, commit, test
  sayıları yeniden koşulmadı; yalnız ilgili raporun hükmü aktarıldı ve web'de iki
  OpenBRF deposunun yaşadığı doğrulandı.
- **Kural uyumu:** Başka hiçbir dosya düzenlenmedi; HARITA satırı, PROGRESS, README,
  kod, kit-meta, `.evrim`, `.gitignore` değişmedi; commit/push yok; `cargo`/`docs_map`
  koşturulmadı; `Module_system 1.171/` okunmadı.
