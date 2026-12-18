# openbrf (cfcohen/openbrf)

> **Özet:** OpenBRF'nin Qt/C++ kaynak ağacının Linux derleme portu ve örnek `reference.brf` dosyasını içeren eski depo; BRF bölüm/alan davranışı ve içe/dışa aktarma yetenekleri için yararlı bir **GPL-izole okuma referansı**, ancak lisanssız metadata + GPL başlıkları nedeniyle kodu kesinlikle UW'ye alınamaz.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/cfcohen/openbrf> (erişim: 2026-12-18) |
| Son commit | 2023-11-14, `fddada6` (GitHub API `repos/cfcohen/openbrf`: `pushed_at=2023-11-14T02:22:23Z`, 12 yıldız, 13 commit; klon `git log -1`: `2023-11-13 21:22:22 -0500`, "Merge pull request #7 from pbsds/fix-build") |
| Lisans | **GPL (sürüm belirtilmemiş) / GitHub metadata boş** — README `README.md:12-16` "GNU General Public License, according to the forum" der; tüm `.cpp/.h` başlıkları "OpenBRF -- by marco tarini. Provided under GNU General Public License" (`askBoneDialog.cpp:1` vb., `openBrf.pro:2`); ancak klonda `LICENSE`/`COPYING` dosyası yok, API `license.spdx_id=null`, `commits?path=LICENSE` 0 sonuç. *Forum teyidi bu incelemede açılmadı.* Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/openbrf/` — SHA `fddada609014ae4eba1e98474fa1cfa225dd6e61` (`git log -1`) |
| Dil / boyut | C++ / Qt5 (OpenGL, XML) + qmake `.pro`; 146 dosya (`.git` hariç), ~3,85 MB yerel, GitHub boyutu 1.664 KB; `.cpp/.h` toplamı 25.784 satır (en büyükleri `mainwindow.cpp` ~162 KB, `brfMesh.cpp` ~91 KB, `glwidgets.cpp` ~77 KB, `main_create.cpp` ~53 KB, `iniData.cpp` ~46 KB) |
| Öncelik | **P1** — BRF ikili davranışı, mesh/rig/LOD/collision ve OBJ/SMD/MD3 içe-dışa aktarma için değerli tasarım/format referansı; GPL olduğu için kod P0 olamaz |

## Ne yapar (kanıtlı)

- **Kimlik:** README `README.md:1-10`: "OpenBRF by Marco Tarini", Mount&Blade/Warband'ın Binary Resource (BRF) dosyalarını görüntüleyen/düzenleyen/dönüştüren modlama aracı; depo Taleworlds forumundaki kaynak ZIP'inden alınıp **Linux'ta derlenmek için değiştirilmiş** bir porttur. Orijinal araç değil, eski bir Linux portudur; 2023'ten sonra push yoktur.
- **BRF oku/yaz çekirdeği:** `brfData.cpp:8-16` bölüm adlarını `mesh`, `texture`, `shader`, `material`, `skeleton`, `skeleton_anim`, `body` diye listeler; `BrfData::Load` (`brfData.cpp:319-352`) `rfver `, bu yedi bölüm ve `end` token'larını sırayla okur, bilinmeyen token'da hata verir. `BrfData::Save` (`brfData.cpp:240-253`) `rfver` (sürüm 1 ise), bölümleri ve `end` yazar; `brfData.h` sınıfı her bölüm için `std::vector` tutar. Bölüm bazlı `Load`/`Save` çiftleri: mesh `brfMesh.cpp:2969/2320`, texture `brfTexture.cpp:20/27`, shader `brfShader.cpp:24-89`, material `brfMaterial.cpp:160/178`, skeleton `brfSkeleton.cpp:300-408`, animasyon `brfAnimation.cpp:704/726`, collision body `brfBody.cpp:470-830`. Bu, UW'nin mevcut salt-okuyucu `crates/uw_studio/src/brf.rs`'ine (2309 satır; shader/body/skeleton/animasyon bölümlerini ad düzeyinde atlar, `brf.rs:11-15`) karşılaştırma için tam davranış haritası verir.
- **Mesh yetenekleri:** `brfMesh.cpp` içinde 124 `BrfMesh::` üye işlevi vardır; normaller/tangent'ler (`ComputeNormals`, `ComputeTangents` vb.), LOD adlandırma/tespiti (`IsNamedAsLOD` satır 2258, `AnalyzeName` 2229), rigging dönüşümleri (`Reskeletonize`, `Unskeletonize`, `NormalizeRigging`), collision gövdesine ekleme (`AddToBody` 650), quad/vertex birleştirme, UV/kopyalama işlemleri görülür. `main_ImpExp.cpp:38` `meshComputeLod` ve `128-1042` arasındaki `exportMeshGroup`, `exportSkinnedMesh`, `exportSkeletonAndSkin`, `exportAnimation`, `exportBodyGroupManyFiles`, `exportCollisionBody`, `importBrf`, `importStaticMesh`, `importMovingMesh`, `importSkinnedMesh`, `importSkeleton`, `importAnimation` işlevleri import/export akışını gösterir.
- **Diğer formatlar ve araçlar:** OBJ (`ioOBJ.cpp`), SMD (`ioSMD.cpp`; iskelet/skinned mesh/animasyon için `SCALE = 10.0f` çevrimi, `ioSMD.cpp:10-15`), MD3 vertex animasyonu (`ioMD3.cpp`), eski `.mab`/rigging metin dışa aktarımı (`ioMB.cpp:313-767` `ioMB_exportRigging`, `ioMB_exportSkeleton`, `ioMB_exportMesh` vb.), hitbox XML oku/yaz (`brfHitBox.cpp:168/245`), `module.ini` okuma ve sıralama denetimi (`iniData.cpp:258` `readModuleTxts`, `iniData.cpp:765` "uses X, which appears later in module.ini" hatası), `GetAllObjectNamesAsSceneProps` ile `scene_props` biçiminde ad listesi üretimi (`brfData.cpp:42-77`).
- **İki derleme hedefi:** `openBrf.pro` tam Qt5 GUI (`QT += opengl`, `QT += xml`, `QMAKE_CXXFLAGS += -std=c++0x`, dış `VCGLIB = /home/cory/Source/VCGLib`), `brfMinimal.pro` Qt'siz konsol aracı `brfMinimal` (saveLoad, brfMesh, brfData, brf* ve ioSMD/ioMD3; `mainBrfMinimal.cpp` LBS ağırlık çözümleme/polynomial minimizer denemeleri içerir). `brfMinimal.pro` içinde Windows'a özgü `INCLUDEPATH` satırları ve VCGLib/lib3ds yolları vardır; VCGLib deposu bu repoda yoktur.
- **Örnek dosya ve test:** Kökte 985.194 baytlık ikili `reference.brf` vardır; `reference.brf`'in üreticisi/lisansı README'de açıklanmaz. Depoda otomatik test, CI veya test klasörü yoktur.
- **Doğrulanamayan:** Projenin bu depodan derlenip çalıştığı denenmedi; GUI akışları ve BRF çıktılarının byte-byte doğruluğu bu incelemede test edilmedi.

## Lisans ve kod alınabilir mi

- **Kod kopyalanamaz.** README GPL dediğini forum tartışmasına dayandırır (`README.md:12-16`), her kaynak dosya başlığı "GNU General Public License" der; GitHub API lisans alanı boş ve depoda `LICENSE`/`COPYING` yoktur. Hem GPL copyleft hem de belirsiz metadata UW PolyForm-Noncommercial-1.0.0 ile kod alımını yasaklar: kaynak, snippet, yapı taşıyan türev veya `reference.brf` gibi varlık UW koduna/testine kopyalanmaz.
- **Alınabilir olan:** Yalnız fikir, davranış gözlemi, format alan listesi, UX/özellik envanteri ve iş akışı. UW deposunda bu bilgiler kendi sözcüklerinizle şartname/test senaryosuna dönüştürülür; kod satırı taşınmaz. Temiz oda için `crates/uw_studio/src/brf.rs:1-8` zaten "no GPL OpenBRF code copied" notuyla Unlicense `mab-tools` şablonunu temel aldığını söyler; bu sınır korunmalıdır.
- **Örnek dosya:** `reference.brf` GPL başlıkları taşıyan repoda bulunsa da asset provenance'ı belirsizdir; test fixture olarak kopyalanmaması güvenlidir.

## UW'ye somut kazanç

- **BRF ayrıştırıcı/doğrulayıcı kenar durumları:** `brfData.cpp:319-352` token akışı, bilinmeyen token hatası ve `Save` sıralaması; `uw_studio/src/brf.rs`'nin genişletilmesinde (mesh dışı bölümlerin doğrulanması, yazıcı tasarımı) "hangi bölüm hangi başlıkla, hangi sırayla" kontrol listesi olur. Kod alınmaz; testler kendi üretilen sentetik fixture'larla yazılır.
- **Studio Model3d / Assets paneli özellik kapsamı:** LOD adından türetme (`brfMesh.cpp:2258`), mesh → collision body üretme (`brfBody.cpp:251` `ImportOBJ`, `MakeQuadDominant`), `scene_props` biçiminde ad listesi üretme (`brfData.cpp:42-77`), hitbox XML aktarımı (`brfHitBox.cpp:168/245`) ve `module.ini` yükleme sırası uyarısı (`iniData.cpp:765`) gerekli özelliklerin "en olgun araç ne yapıyor" envanteridir. Kabul testi senaryoları bu davranışlara göre yazılır.
- **İçe/dışa aktarma yolları:** OBJ, SMD, MD3 ve eski `.mab` formatlarının varlığı, Studio import/export menüsünün kapsam planı için (hangi format hangi veri türünü taşır: statik mesh, skinned mesh, iskelet, animasyon, vertex animasyonu) kanıttır.
- **Hangi eksik kapanır:** `uw_studio::brf` ve asset audit/Model3d panellerinin yol haritası ile kabul ölçütleri için davranış referansı; doğrudan kod kazancı yoktur.

## Maliyet (gün)

- **~0,5–1 gün (izole okuma):** Belirli bölümlerin (`brfData.cpp`, `brfMesh.cpp`, `ioSMD.cpp`, `iniData.cpp`) davranış notlarını çıkarmak ve `uw_studio` test senaryolarına eşlemek. Derleme denenmeyecekse VCGLib/Qt5 kurulumu gerekmez.
- **Özellik yazımı ayrı iştir:** Bu depodan bağımsız olarak UW tarafında BRF yazıcısı/tam ayrıştırıcı ve Studio panelleri tahminen **3–5 gün** (Unlicense `mab-tools` şablonu ve kendi sentetik fixture'larıyla); GPL kod kullanılmadığı için "uyarlama" maliyeti yok, sıfırdan Rust yazımı geçerlidir.

## Riskler ve tuzaklar

- **Lisans tuzağı (en kritik):** Dosya başlıkları GPL derken GitHub API `null` ve lisans dosyası yok; kaynak kopyalamak hem GPL bulaşması hem lisans belirsizliği doğurur. README'nin dayandığı forum tartışması doğrudan doğrulanmadı; her durumda kod alınmaz.
- **Kaza eseri kod sızması:** "Sadece bir fonksiyonu çeviririm" cazibesi GPL türevi doğurur. Unlicense `mab-tools` şablonu + `brf.rs` temiz-oda notu korunmalı; inceleme notları kopyala-yapıştır kod içermemelidir.
- **Eski Linux portu:** 2023'ten beri push yok; Windows'ta kullanılmak üzere değiştirilmiş değildir, `openBrf.pro` içinde `/home/cory/...` VCGLIB yolu ve `brfMinimal.pro`'da Windows yolları karışıktır. Güncel davranış için `Swyter/openbrf-redux` (ayrı P0 referansı) esastır; bu depo tarihsel/legacy referanstır.
- **Test yokluğu ve örnek dosya:** Otomatik test/CI yok; `reference.brf`'in kökeni ve oyun sürümü README'de yazmaz. "OpenBRF'in yaptığı her şey doğru" varsayımı yapılmamalı; oyun içi yükleme `docs/CHECKUP.md` deneyi ister.
- **Dil/derleme:** Qt5 + OpenGL + harici VCGLib bağımlılığı; UW Rust/Tauri tarafına doğrudan bağımlılık olarak giremez.

## Öneri

**Yalnız referans (GPL-izole okuma); kod, snippet veya asset alma.** İlk somut adım: `brfData.cpp` bölüm sırası, `ioSMD.cpp`/`ioOBJ.cpp` dönüşüm kuralları ve `iniData.cpp` `module.ini` sıralama uyarısını kendi cümlelerinizle "BRF davranış notu / kabul senaryosu" listesine çıkarıp `uw_studio::brf` ve Studio Model3d/Assets tasarım girdisi yapmak; uygulama ve testleri yalnızca Unlicense `mab-tools` şeması ve kendi sentetik fixture'larıyla yazmak. Bu depodan kaynak/asset kopyalanmaz.
