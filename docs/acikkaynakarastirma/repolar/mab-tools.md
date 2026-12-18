# mab-tools (Swyter)

> **Özet:** M&B 1.011/Warband ikili biçimleri (BRF, SCO, DDS, sav, controls/options) için Unlicense lisanslı 010 Editor şablonları ve SCO sökme/yeniden paketleme Python araçları; BRF/SCO yazıcısı yazmak için en temiz format ve test-oracle kaynağı.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/Swyter/mab-tools> |
| Son commit | 2026-03-30, `eca28d9` (GitHub API `repos/Swyter/mab-tools`: `pushed_at=2026-03-30T00:59:27Z`; klon `git log -1`: 2026-03-30 02:59:27 +0200, "Readme: Fix the broken screenshots…") |
| Lisans | Unlicense — GitHub API `license.spdx_id=UNLICENSE`; kök `LICENSE:1-24` (kamu malı/Unlicense metni); README'de lisans kaydı yok. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/mab-tools/` — SHA `eca28d9bdbb9a42281e99cb6d6eb84c1935034d4` (`git rev-parse HEAD`) |
| Dil / boyut | 010 Editor `.bt` şablonları (2.520 satır: BRF 595, SCO 269+45, DDS 795, sav/controls/options 816), Python 3 stdlib SCO araçları (1.572 satır), HTML/JS yardımcıları (terrain 649, face 1.259), CMD/PS1; GitHub boyutu 445 KB |
| Öncelik | **P0** — `uw_asset`/Studio Assets-Scene-Model3d ve J durağı için BRF/SCO okuyucu-yazıcısının format şeması ve lisansı en temiz oracle'ı |

## Ne yapar (kanıtlı)

- **010 Editor şablonları** (README.md:2-18): BRF, SCO, `options.dat`, `controls.dat` ve `sg*.sav` için görsel inceleme/elle düzenleme şablonları. README amacı "başka programların okuyup yazmasına yardım" diye özetliyor (README.md:21). Bunlar 010 Editor (kapalı kaynak editör) içinde koşan betiklerdir; kendi başına çalışan kütüphane değildir.
- **BRF şablonu** `mab_brf_file.bt` (595 satır, Swyter, sürüm 2021.09.17): little-endian rgltag bölümleri; `rfver` (55), `texture` (66), `shader` (114), `material` (174), `mesh` (260; konum listesi, vertex/frame, ten rengi), `skel` (401), `skel_ani` (419) ve `body` (448; collision surface: composite/sphere/capsule vb.). Yorumlar 1.011↔Warband farkını (tangent'li vertex düzeni) ve Warband'ın yalnız sınırlı DX9 DDS alt kümesini desteklediğini not eder (`mab_brf_file.bt:12-30,66-72`).
- **SCO şablonları**: `mab_sco_file.bt` (269 satır, sürüm 2021.09.19) sahne başlığı, `mission_objects` (tipler: Prop, Entry, Item, Plant, Passage vb.; `mab_sco_file.bt:54-112`), `ai_mesh` (151-154) ve sürüm >3 ise opsiyonel terrain/paint katmanları (157-176) tanımlar. `mab_sco_file_old.bt` (45 satır) eski, yalnız nesneli SCO biçimidir.
- **SCO sökme** `mab_sco_unpack.py` (364 satır): `sco_unpack()` sihirli sayı `0xFFFFFD33` ve sürüm 2/3/4 kontrolü yapar (`:31-33`); `mission_objects.json` (`:94-99`), `ai_mesh.obj` (yüksek duyarlıklı float'larla; `:173-186`) ve terrain katmanlarını PFM/PPM olarak yazar (`:254-291`). README "güncel/orijinal" olmayan eski SCO'ların oyun içi editörde yeniden kaydedilmesini önerir.
- **SCO yeniden paketleme** `mab_sco_repack.py` (558 satır): `write_over_from()` (20-66) ve `sco_repack()` (71-486); çıktıyı `0xFFFFFD33` + sürüm 4 sihriyle yazar (`:91-93`), `mission_objects.json`'dan nesneleri (tipler prop/entry/item/unused/plant/passage; `:109-118`), `ai_mesh.obj`'den AI mesh'ini (kenar/face komşulukları, manifold uyarısı; `:177-241`), `layer_*.pfm/.ppm`'den terrain katmanlarını sıfır-run RLE ile paketler (`:331-484`). CLI yardımı bölümlerin ayrı ayrı `keep/empty/repack` veya başka bir donor SCO'dan alınabildiğini ve sıfırdan boş SCO üretilebildiğini belirtir (`:498-507`).
- **Yardımcı SCO araçları**: `mab_sco_unpacked_reindex.py` (414 satır; `sco_unpacked_reindex()` 216'da; `scene_props`/`flora_kinds`/`item_kinds1` listelerine göre yeniden adlandırma, eksik/yanlış tipli nesne tespiti ve remap; `:200-249`), `mab_sco_unpacked_raise_height.py` (236 satır; `sco_unpacked_raise_height()` 260'ta; terrain+prop+AI mesh'i birlikte kaldırır), toplu remap CMD/PS1 betikleri.
- **DDS şablonu** `dds.bt` (795 satır): başlık yazarı Aaron Cooper, sürüm 1.1 (2017-07-12), MSDN DDS başlık referansıyla legacy/DX10 başlık ve bazı BC bloklarını ayrıştırır (`dds.bt:1-19`). Depo Unlicense olsa da dosyanın telif/provenance kaydı ayrı yazılmalıdır.
- **Tarayıcı araçları**: `terrain.html` (649 satır) 48 haneli hex terrain kodu üretmek için terrain türü, veg/rug/val/hil, size x/y ve üç seed alanları sunar (`:221-256`); `face.html` (1.259 satır) yüz/skin alan düzenleyicisi. README'deki "dış sahne editörü" yalnız gelecek fikridir (README.md:33-37) — depoda GUI sahne editörü yoktur.

## Lisans ve kod alınabilir mi

- **Alınabilir (atıfla):** Depo kökü `LICENSE` Unlicense; API de `UNLICENSE` diyor. Unlicense izin verici olduğundan UW PolyForm-Noncommercial-1.0.0 ile uyumludur: şablonlar ve Python araçları Rust diline uyarlanabilir/kopyalanabilir; dosya başında veya commit'te kaynak + Unlicense bildirimi yazılmalıdır.
- **Hangi kısım ne için:** `.bt` dosyaları doğrudan çalışma zamanı bağımlılığı değildir (010 Editor gerekir); Rust tipleri/şeması için şartname, test fixture'ları için bağımsız oracle olarak kullanılır. Python scriptleri Python 2.7 kitine bağımlı değildir (stdlib Python 3); UW ürününe gömülmek yerine test/oracle betiği ya da Rust'a birebir davranış portu olarak kullanılmalıdır.
- **Dikkat:** `dds.bt` başka yazarın (Aaron Cooper) eseridir; depo Unlicense dosyası kapsıyor görünse de bu dosya için kaynak/atıf notu ayrı tutulmalı ve gerekirse hukuk teyidi alınmalıdır. README'de lisans metni yoktur; belirleyici olan `LICENSE` + GitHub metadata'sıdır. Depoda üçüncü taraf ikili yoktur.

## UW'ye somut kazanç

- **BRF yazıcısı (eksik olan parça):** Bugün `crates/uw_studio/src/brf.rs` yalnız okur; shader/body/skeleton/animation bölümlerini "parsed-and-skipped" yalnız ad düzeyinde tutar (`brf.rs:11-15,177-191`). `mab_brf_file.bt` mesh + çarpışma gövdesi + iskelet/animasyon + materyal/doku referanslarının tam alan düzenini verir; Rust BRF okuyucu-yazıcısını tamamlamak ve `Model3d`/Assets panellerinde düzenlemeyi açmak için birincil şema budur.
- **`.sco` okuyucu/yazıcı ve Scene paneli:** Bugün `.sco` yalnız `assets/scenes/<id>.sco` → `SceneObj/scn_<id>.sco` olarak kopyalanır; Studio `sceneprop` paneli sadece dosya adlarını listeler (`core_build_scenes.rs:5-36`, `studio/src/panels/sceneprop/index.tsx:207-243`). `mab_sco_unpack.py`/`mab_sco_repack.py` prop listesi (JSON), AI mesh (OBJ) ve terrain katmanları (PFM/PPM) için eksiksiz bir okuma/yeniden yazma davranışı sunar; ileride Rust `.sco` writer'ın golden round-trip oracle'ı, ayrıca reindex/raise-height iş kuralları için referans olur.
- **SCO/BRF doğrulama ve asset audit:** reindex scriptindeki "eksik prop, listede başka türde var, yanlış tip" kuralları (`mab_sco_unpacked_reindex.py:217-249`) `uw asset audit` ve scene validator bulgularına dönüştürülebilir.
- **Scene terrain kodu:** `terrain.html` alanları Studio Scene/Map panelinde terrain code üretici/doğrulayıcı için hazır kontrol listesidir (bit alanı kaynağı yine `mbmodwiki Terrain_code` / kit olmalıdır).
- **DDS başlık incelemesi:** `dds.bt` teşhis/audit için başlık ve DX10 alan listesi verir; asıl okuyucu-yazıcı için `image-dds` raporundaki `dds` crate'i tercih edilir.

## Maliyet (gün)

- **Bu kaynağı alıp bağlama:** ~1–2 gün — Unlicense atfı, şablonları Rust şartname notlarına/SCO oracle betiğine bağlama, küçük sentetik fixture üretme.
- **Asıl özellik (ayrı iş maddeleri):** BRF tam okuyucu+yazıcı (mesh, collision body, skeleton/animasyon, materyal) tahminen **3–5 gün**; SCO v2–v4 okuyucu+yazıcı (mission objects + AI mesh + RLE terrain katmanları, round-trip) tahminen **4–6 gün** + Studio UI ayrı. Gerekçe: Python oracle hazır olduğu için test beklentileri hızlı çıkar; asıl emek ikili biçim varyantları, hata sınırları ve güvenli round-trip testlerindedir.

## Riskler ve tuzaklar

- **010 Editor bağımlılığı:** `.bt` dosyaları UW'nin çalışma zamanında koşmaz; şablonu "kütüphane" sanıp doğrudan bağımlılık yapılamaz. Yalnız şema ve elle inceleme aracıdır.
- **Scriptlerin varsayımları:** `mab_sco_repack.py:1-16` üstünde sert kodlanmış örnek yollar vardır; `sco_unpack.py` yalnız sihirli sayısı `0xFFFFFD33` olan v2–v4 dosyaları okur, daha eski nesne-only SCO'ları reddeder (`:31-33`). Çıktı daima v4 yazar (`mab_sco_repack.py:92-93`).
- **Test yokluğu:** Depoda otomatik test/CI yoktur; oracle olarak kullanılacaksa önce sentetik/bilinen-kaynaklı fixture'larla script çıktısı sabitlenmelidir. Oyun içi yükleme yine `docs/CHECKUP.md` deneyi ister.
- **Yuvarlama / kayıpsızlık:** `ai_mesh.obj` float'ları metin olarak yazılır (`unpack:173-186`), terrain PFM/PPM dönüşümleri satır sırası/eksen çevirmesi içerir (`repack:331-357`). "Her düzenlenmemiş SCO byte-byte aynı döner" iddiası bizim testlerimizle kanıtlanmadan kesin sayılmamalıdır.
- **Veri kaybı:** Repack mevcut bir hedef dosyaya yazabilir; UW tarafında staging + yedek + `create_new`/atomik yazım kuralı uygulanmalıdır.
- **Provenance:** `dds.bt` farklı yazara ait; ayrıca `mab_sav_file.bt` README'de cmpxchg8b save dokümanına dayandırılıyor (README.md:17) — bu araştırmanın kapsamı dışında; kopyalama öncesi tek tek dosya kaydı tutulmalıdır.

## Öneri

**Al / uyarla (atıfla).** Unlicense bunu açıkça mümkün kılıyor ve BRF/SCO için lisansı temiz tek ciddi kaynak burasıdır. İlk somut adım: sentetik küçük bir SCO fixture'ı üretip `mab_sco_unpack.py` + `mab_sco_repack.py` çıktısını altın dosya yapmak; ikinci adım Rust `.sco` okuyucu/yazıcısını bu oracle'a karşı TDD ile yazmak. BRF tarafında ilk adım `mab_brf_file.bt`'deki mesh/body/skeleton alanlarını `uw_studio::brf` yazıcı taslağına eşlemek ve test fixture yazıcısını üretim yazıcısına dönüştürmektir.
