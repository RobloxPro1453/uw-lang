# blender/blender

> **Özet:** Blender'ın resmî GitHub aynası (çekirdek **GPL-3.0-or-later**), ancak içindeki resmî glTF 2.0 eklentisi `io_scene_gltf2` dosyaları **Apache-2.0** SPDX başlıklıdır. UW Forge/Model3d için "kullanıcının kurduğu Blender'ı arka planda dış süreç + glTF/GLB ara formatıyla çalıştırma" iş akışının ve dışa aktarma seçenekleri envanterinin referansıdır; GPL çekirdek koduna dokunulmaz, Blender UW'ye paketlenmez.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/blender/blender> (API açıklaması: "Official mirror of Blender") |
| Son commit | 2026-12-18, `0a76934` (`git log -1`: `2026-12-18 19:23:40 +0100` = `18:23:40Z`; `commits/main.atom` `2026-12-18T18:23:40Z`; canlı `git ls-remote` HEAD aynı; GitHub API `pushed_at=2026-12-18T18:56:51Z`, `archived=false`, `stars=23948`; erişim 2026-12-18) |
| Lisans | GitHub API `NOASSERTION` ("Other") — çünkü çok bileşenli. `COPYING`: "Blender uses the GNU General Public License… doc/license/GPL-license.txt"; `README.md:35`: "Blender as a whole is licensed under the GNU General Public License, Version 3. Individual files may have a different but compatible license."; `release/license/license.md:17`: **GPL-3.0-or-later**. Buna karşılık `scripts/addons_core/io_scene_gltf2` altındaki **132/132 `.py` dosyası** `# SPDX-License-Identifier: Apache-2.0` başlıklıdır (`io_scene_gltf2/__init__.py:1-3`). FBX ve BVH eklentileri GPL-2.0-or-later (`io_scene_fbx/__init__.py:1-3`, `io_anim_bvh/__init__.py:1-3`). |
| Klon | `_yerel/acikkaynakarastirma/repolar/blender/` — SHA `0a76934e1aa2a3797e8d82d40f9eed91bb4a166a` (`git log -1`; **kısmi/sparse klon**: `git clone --depth 1 --filter=blob:none --sparse`, sonra `git sparse-checkout set scripts/addons_core/io_scene_gltf2 scripts/addons_core/io_scene_fbx scripts/addons_core/io_anim_bvh release/license doc/license scripts/templates_py`; tam C++ ağacı indirilmedi) |
| Dil / boyut | Ağırlıklı C++ (API `language=C++`, depo boyutu ~1,49 GB); klonda yalnız seçili Python eklentileri var: `io_scene_gltf2` 132 `.py` / 30.501 satır (~1,6 MB), `io_scene_fbx` 10 `.py` / 10.103 satır, `io_anim_bvh` 3 `.py` / 1.210 satır. `io_scene_gltf2` = `blender/exp` 75 dosya 18.251 satır + `blender/imp` 23 dosya 6.060 satır + `io/exp` 8 dosya 734 satır + `io/imp` 6 dosya 642 satır. |
| Öncelik | **P1** — Forge/Model3d'un dış araç iş akışı ve glTF dışa aktarma seçenek envanteri için referans; GPL çekirdek kodu alınamaz, glTF eklentisi Apache-2.0 olsa da `bpy`'ye bağımlı Python olduğu için Rust tarafında doğrudan kullanılmaz. |

## Ne yapar (kanıtlı)

- Depo Blender'ın resmî aynasıdır (API açıklaması); README.md:10-14 3B hattının tamamını (modelleme, rigging, animasyon, simülasyon, render, compositing, motion tracking, video düzenleme) tarif eder. GitHub API `archived=false`, `fork=false`, `default_branch=main`.
- **Arka planda komut satırı otomasyonu:** `scripts/templates_py/background_job.py:1-20` başlığı doğrudan `blender --background --factory-startup --python $HOME/background_job.py -- --text=… --render=… --save=…` kullanımını ve `--` sonrası argüman ayrıştırmayı belgeler; aynı klasörde `batch_export.py` şablonu da vardır (10 şablon dosyası).
- **Resmî glTF 2.0 eklentisi** (`scripts/addons_core/io_scene_gltf2/__init__.py:5-18`, `bl_info` sürüm `(5, 4, 25)`, hedef Blender `(5, 3, 0)`, "support: OFFICIAL"):
  - Operatörler: `export_scene.gltf` (`__init__.py:1972`), `import_scene.gltf` (`__init__.py:1987`); formatlar `GLB`, `GLTF_SEPARATE`, `GLTF_EMBEDDED` (`__init__.py:139-150`).
  - Dışa aktarma seçenek yüzeyi (`__init__.py`): `export_format` (:325), `export_copyright` (:345), `export_gn_mesh` (:458), `export_materials` (:544), `export_cameras` (:640), `export_yup` (:718), `export_apply` (:724), `export_animations` (:737), `export_skins` (:965), `export_morph` (:984), `export_lights` (:1017) ve daha fazlası; `ExportGLTF2_Base` :208, `execute` :1166.
  - Uygulama: `blender/exp/export.py` (`save`, `__export`), `io/exp/` modülleri `binary_data.py`, `buffer.py`, `draco.py`, `image_data.py`, `ktx.py`, `meshopt.py`, `user_extensions.py` — yani sıkıştırma (Draco/meshopt/KTX) ve uzantı kancaları da mevcut; animasyon (`blender/exp/animation` 34 dosya / 7.000 satır) ve materyal (`blender/exp/material` 21 dosya / 4.769 satır) ayrı alt paketler; içe aktarma `blender/imp/` (`mesh.py` 955, `pbrMetallicRoughness.py` 892, `animation_pointer.py` 715 satır vb.).
- **FBX eklentisi** (`scripts/addons_core/io_scene_fbx/`): 10 `.py` / 10.103 satır; `import_scene.fbx` (`__init__.py:53`), `export_scene.fbx` (`__init__.py:315`), `parse_fbx.py`, `export_fbx_bin.py`, `import_fbx.py`, `fbx2json.py`/`json2fbx.py`.
- **BVH eklentisi** (`scripts/addons_core/io_anim_bvh/`): 3 `.py` / 1.210 satır.
- OBJ dışa/içe aktarıcısı Python eklentisi değil C++ tarafındadır (`git ls-tree`: `source/blender/io/wavefront_obj/exporter/obj_export_mesh.cc` vb.; bu klasör sparse klonda indirilmedi).
- Lisans envanteri: `release/license/license.md` (28 dosyalık `release/license/` klasörü; SPDX metinleri `release/license/spdx/` altında) ve `doc/license/` (GPL, LGPL, Apache2, MIT, BSD, MPL2, Zlib vb. metinleri).

## Lisans ve kod alınabilir mi

- **Çekirdek Blender: GPL-3.0-or-later → kod kopyalanamaz, UW'ye paketlenemez.** Yalnız fikir, iş akışı, CLI sözleşmesi ve seçenek/özellik listesi referansı alınır. `COPYING` ve `README.md:35-38` tek bir dosyanın farklı uyumlu lisans taşıyabileceğini söyler; GitHub API `NOASSERTION` döner, bu yüzden dosya bazlı SPDX başlığı okunmadan hiçbir dosya alınmaz.
- **İstisna: `scripts/addons_core/io_scene_gltf2` dosyaları Apache-2.0** (132/132 `.py` dosyasında `SPDX-License-Identifier: Apache-2.0`). Bu dosyaların kodu atıf + lisans metni + değişiklik bildirimiyle alınabilir; ancak hepsi `bpy` API'sine ve Blender'ın `bl_info`/operatör kayıt modeline bağımlı Python'dur — UW Rust çekirdeğinde doğrudan çalışmaz. Pratikte buradan alınacak şey **ayar adları/varsayılanları ve dışa aktarma akışı** olur; kod taşınacaksa asıl upstream olan KhronosGroup/glTF-Blender-IO deposu ve lisansı bu incelemede doğrulanmadı, ayrıca kontrol edilmelidir.
- **FBX, BVH ve geri kalan GPL-2.0-or-later / GPL-3.0-or-later dosyalar → yalnız fikir/iş akışı.**
- **Blender'ı UW ile çalıştırma hukuku:** Kullanıcının kendi kurduğu Blender'ı yalnız komut satırından dış süreç olarak çağırmak kod kopyalamak değildir; ancak Blender'ı UW kurulumuna gömüp dağıtmak GPL kaynak yükümlülüğü doğurur. UW yalnız kullanıcının kurulu Blender yolunu ayar olarak kullanmalı; dağıtım/hukuk yönü ayrıca lisans incelemesine götürülmelidir (notlar/15-media.md:50 de bunu not eder).

## UW'ye somut kazanç

- **UW Forge + Model3d (Studio):** `studio/src/panels/forge/index.tsx` tablo editörü, `studio/src/panels/model3d/index.tsx:1` mevcut BRF görüntüleyicidir (Three.js). Uzun vadeli kurguda (VIZYON_YOL_HARITASI_V2.md §Faz 3B "Blender Köprüsü") "3B önizleyici + Blender'dan tek tıkla `.brf`/`.dds` paketleme" hedeflenir. Blender'ın kendisi BRF yazamaz; kazanç, **Blender'ı harici üretici araç olarak sürdürülebilir biçimde çalıştıran iş akışıdır**:
  - Forge'da "Dış araç işi" (external job) kavramı: kullanıcının seçtiği `blender` yolu, `--background --factory-startup --python <job.py> --` ile GLB/GLTF dışa aktarma, iş klasörü/çıktı yolu, stdin'siz süreç, stdout/stderr toplama, zaman aşımı ve iş kuyruğu (UI donmadan async); `scripts/templates_py/background_job.py` bu çağrının kanıtlı örneğidir.
  - Rust tarafında (`uw_core`/yeni `uw_forge` yardımcısı) glTF/GLB okuyup BRF'e dönüştürme ayrı bir iştir; Blender köprüsü bu adımın öncesini standartlaştırır. Ara format olarak **glTF 2.0** (glTF-Transform/Three.js ekosistemiyle uyumlu, RAPOR.md:356-357) seçilirse Forge'un dışa aktarma seçenekleri paneli için eksiksiz alan listesi `ExportGLTF2_Base`'ten çıkarılabilir: format (GLB/ayrık/embedded), seçili nesneler, `export_apply` (modifier uygulama), `export_yup`, materyaller, dokular, animasyonlar, iskelet/skin, morph, kameralar, ışıklar, Draco/meshopt/KTX sıkıştırma, kopya hakkı vb.
  - "Maksimum kapsam" ilkesine göre bu seçenek listesi Forge'un Blender iş sihirbazında eksik bırakılmamalıdır; her biri elde hangi çıktıyı değiştirdiğiyle eşlenir.
- **Doğrudan alınmayacak:** Blender çekirdeği veya GPL eklentiler (FBX/BVH) kodu; `bpy`'yi UW'ye gömme; `io_scene_gltf2` kodunu Rust'a çevirme (bpy'siz çalışmaz).

## Maliyet (gün)

- **Yalnız referans + tasarım notu: 0,5-1 gün** — Forge "dış araç işi" sözleşmesini (komut, argüman, çalışma klasörü, timeout, log, çıktı yolu) ve glTF dışa aktarma seçenek envanterini çıkarmak; Blender kurulu değilse bu adım da yalnız belge kalır.
- **Çalışan Blender→GLB dış süreç köprüsü: 2-4 gün** — Blender yolunu ayarlardan okuma/kurulumu algılama, 30-60 satırlık arka plan job şablonu (`--background --factory-startup --python`), süreç timeout'u + stdout/stderr yakalama, ilerleme/hata gösterimi, geçici iş klasörü temizliği ve testleri (Blender yoksa anlamlı hata).
- **glTF/GLB → BRF dönüştürücü: bu deponun kapsamı dışında, ayrı ve büyük iş** (RAPOR.md:528: lisansı uygun bağımsız BRF parser'ı/Blender BRF eklentisi bulunamadı; kendi yazacağımız parça).
- **Blender'ı paketleme/`bpy` gömme: önerilmez** (GPL + yüzlerce MB dağıtım + sürüm uyumu).

## Riskler ve tuzaklar

- **Lisans karışıklığı:** GitHub API `NOASSERTION` döndüğü için otomatik araçlar "lisanssız/belirsiz" sanabilir; asıl metin GPL-3.0-or-later, glTF eklentisi ise dosya başlığıyla Apache-2.0'dır. Çekirdeğin GPL'si glTF eklentisine karıştırılmamalı; her alınacak dosyanın SPDX başlığına bakılmalı.
- **Dağıtım yanılgısı:** Blender'ı ayrı süreç olarak çağırmak kod kopyalamaz, fakat UW kurulum paketine koymak GPL kaynak/duyuru yükümlülüğü getirir. UW yalnız kullanıcının kendi kurduğu Blender'ı kullanmalı; hukuki plan ayrıca incelenmeli.
- **Sürüm uyumu:** `io_scene_gltf2` `bl_info` hedefi `(5, 3, 0)` ve sürüm `(5, 4, 25)`; kullanıcıdaki Blender eski/yeniyse operatör adları (`export_scene.gltf`), seçenek adları veya dosya yolları değişebilir. `--factory-startup` kullanılmazsa kullanıcının eklentileri/tercihleri işi bozabilir. Testler gerçek kurulu Blender sürümüyle sabitlenmeli, "hangi Blender sürümleri destekleniyor" açık yazılmalı.
- **Başlatma gecikmesi ve UI:** Blender'ın arka plan açılışı saniyeler sürer; ana iş parçacığında çalıştırılırsa Studio donar, iptal edilemez süreç ağacı kalır (alt süreç öldürme, geçici dosya temizliği gerekir).
- **Yanlış hedef beklentisi:** Blender glTF/OBJ/FBX yazar; BRF yazmaz. "Blender'dan tek tıkla BRF" ancak UW'nin kendi dönüştürücüsü tamamlanınca mümkündür; bu depo o dönüştürücüyü sağlamaz.
- **Depo boyutu ve bakım:** Tam klon ~1,49 GB ve günde onlarca commit alan bir ayna; inceleme sparse klonla yapıldı, C++ ağacı ve `source/blender/io/wavefront_obj` içeriği indirilmedi (varlığı `git ls-tree` ile doğrulandı, kod satırı sayılmadı).
- **Doğrulanamayan:** glTF-Blender-IO'nun bağımsız upstream deposunun lisansı ve Blender'ın bu depo dışındaki resmî ikili dağıtım/sürüm notları bu incelemede doğrulanmadı.

## Öneri

**P1 — yalnız referans + ince bir dış süreç köprüsü; kod kopyalama yok.** İlk somut adım: (1) Forge için tek sayfalık "Blender dış araç işi" tasarım notu çıkar (ayarlarda Blender yolu, `--background --factory-startup --python <job.py> -- --glb <çıktı>`, timeout, log, geçici klasör); (2) `ExportGLTF2_Base` seçeneklerinden glTF/GLB dışa aktarma alan listesini Forge sihirbazı taslağına aktar; (3) kullanıcının makinesinde kurulu Blender yoksa anlamlı hata veren, varsa küçük bir sahneyi GLB'ye aktarıp çıktı dosyasını denetleyen elle bir duman testi çalıştır (cihazda Blender kurulu değilse bu adım "doğrulanamadı" olarak CHECKUP'a düşer; otomatik test Blender'a bağımlı olmamalı). GlTF→BRF dönüştürücüsü ayrı ROADMAP maddesi olarak planlanır.
