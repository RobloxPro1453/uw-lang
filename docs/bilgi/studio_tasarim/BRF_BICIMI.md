# BRF (Binary Resource File) — tam biçim spesifikasyonu

> Görev: **S20 [A] P0** (19 Aralık 2026). Amaç: **S21** (BRF yazıcı + güvenli kaydetme) ve **S22** (tam veri modeli) için alan alan, kanıtlı, uygulanabilir tek şartname.
> Bu belge `docs/bilgi/brf-formati.md`'nin yerini almaz: o, Studio görüntüleyicisinin kısa temiz-oda notudur; bu belge yazıcı/veri modeli için tam spesifikasyondur.
>
> **Lisans sınırı:** `_yerel/acikkaynakarastirma/repolar/openbrf-redux/` (GPL-2.0) ve `openbrf/` (GPL) yalnız **biçim bilgisi, alan sırası, alan adı ve davranış gözlemi** için okundu; tek satır kod/snippet kopyalanmadı. Birincil alan şablonu Swyter'ın Unlicense `mab-tools/mab_brf_file.bt` dosyasıdır (`docs/acikkaynakarastirma/repolar/mab-tools.md:16-17,27`, `openbrf-redux.md:17,26-27`). Bu belgedeki şema/öneriler kendi sözcüklerimizdir. Kod alınmadığı için `THIRD_PARTY_NOTICES.md` değişikliği gerekmez.
>
> **Ölçüm notu:** Aşağıdaki "ölçüldü" sayıları 19 Aralık 2026'da çalışma alanındaki tüm `.brf` dosyaları üzerinde salt-okunur, geçici bir Python tarayıcıyla alındı (depoya yazılmadı). 298 dosyanın **289'u** gerçek Warband/1.011 BRF'si olarak tam ayrıştı (644.317.549 bayt); 8'i WSE2/WFaS `core_physics_materials.brf` kopyası (`physics_material` bölümü), 1'i kendi sentetik fikstürümüz `crates/uw_emit/tests/brf_names_golden/mini.brf`. `Native` kurulumu bu taramada yoktu; "Native" ölçümleri yalnız `crates/uw_studio/src/brf.rs:35-41` yorumundaki 2026-12-11 kaydından alınmıştır.

---

## 1. Taşıyıcı düzen (ortak kurallar)

> Kısaltmalar: `bt:` = `_yerel/acikkaynakarastirma/repolar/mab-tools/mab_brf_file.bt` (Unlicense); `brfData.cpp`, `brfMesh.cpp`, `glwidgets.cpp` vb. = `_yerel/acikkaynakarastirma/repolar/openbrf-redux/` (GPL-2.0, yalnız davranış/alan bilgisi); `brf.rs` = `crates/uw_studio/src/brf.rs`; `brf_names.rs` = `crates/uw_emit/src/brf_names.rs`; `brf.rs` dışındaki Tauri yolu açıkça yazılır.

- **Bayt sırası:** küçük uç (little-endian). `f32` IEEE-754; tam sayılar `u32`/`i32` (kullanımına göre; ikisi de 4 bayt).
- **Hizalama / dolgu yoktur.** Hiçbir alan 4 bayta hizalanmaz; teğetli köşedeki 1 baytlık el baytı (`u8`) sonraki `u` değerini 1 bayt kaydırır. Okuma/yazma daima sıralı (imleç) olmalıdır.
- **Dosya başlığı / sihirli sayı yoktur.** Dosya art arda **bölüm**lerden oluşur; her bölüm bir **rgltag** (bölüm adı) + ada göre gövde. Bölümün bayt uzunluğu **yoktur** (`mab_brf_file.bt:35-40,533-549`; `openbrf-redux/brfData.cpp:318-349`; `crates/uw_studio/src/brf.rs:6-9`).
- **rgltag:** `u32 uzunluk` + `uzunluk` kadar ham bayt. Sonlandırıcı NUL yoktur; uzunluk bayt cinsindendir. Uzunluk kalan bayttan büyükse kesik dosyadır.
- **Metin kodlaması:** rgltag baytları **UTF-8 garantili değildir**. Gerçek korpusta adların %99,9'u ASCII'dir; ancak `_yerel/.../persistent-kingdoms/.../Resource/cm_terrain_borders.brf` içinde iki mesh adı `outer_terrain_pe\xE9iscola` ve `.1` (0xE9 = Latin-1 `é`) baytını taşır; UTF-8 çözümü başarısız olur. Bizim okuyucular `String::from_utf8_lossy` kullanır (`crates/uw_studio/src/brf.rs:276-287`, `crates/uw_emit/src/brf_names.rs:21-22,160-170`) → bu adlar **U+FFFD'ye dönüşür ve bayt bayt geri yazılamaz**. Yazıcı/veri modeli adları **ham bayt** (`Vec<u8>` veya kayıpsız sarmalayıcı) tutmalıdır.
- **OpenBRF metin sınırları:** `LoadString` uzunluk ≥ 256 ise hata verir (`openbrf-redux/saveLoad.cpp:107-115`; tüm `char` alanları 255 baytlık `char name[255]`, ör. `brfMesh.h:106-108`). `SaveStringNotempty` boş adı yedek sabitle yazar (kemikte `"noname"`, malzeme specular'ında `"none"`, `brfSkeleton.cpp:326-337`, `brfMaterial.cpp:178-188`). `LoadStringMaybe` yalnız `1..=98` uzunluğu geçerli sayar; aksi hâlde 4 bayt uzunluğu **geri sarar** (`saveLoad.cpp:96-105`) — bkz. §5 specular tuzağı ve §8 eski kemik uyumu.
- **Ölçülen ad uzunlukları:** en uzun rgltag 57 bayt; `rfver` dışındaki bölüm etiketleri dolgusuz küçük harf; `end` her zaman tam `end` (289/289); `rfver` bölümü olan 81 dosyanın hepsinde etiket `rfver ` (sonu tek boşluk). `mini.brf` dışındaki tüm gerçek dosyalarda `end` var; `end` sonrası bayt yok.
- **Bölüm uzunluğu yok → bilinmeyen bölüm atlanamaz.** Bilinmeyen etiket bayt konumuyla hata olmalıdır (`brf.rs:706-710`; `brfData.cpp:340-345`). Ölçülen tek istisna WSE2 uzantısıdır: 8 dosyada `physics_material` bölümü vardır (§11 R1).
- **Boyut sınırı:** bizim okuyucu `MAX_BRF_BYTES = 256 MB` (`brf.rs:25-27`); korpustaki en büyük dosya 45.190.893 bayt (`_yerel/.../tldmod/Resource/aaa_new_assets.brf`). Yazıcı da aynı sınırı ve her sayacı kalan bayta/`usize` taşmasına karşı denetlemelidir (`brf.rs:315-335`).

### 1.1 Bölümler, sıra ve çokluk

| Bölüm etiketi (kanonik) | Gövde | Bu belgede |
|---|---|---|
| `rfver ` (boşluklu!) | `u32 sürüm` (=1) | §2 |
| `texture` | `u32 adet` + öğeler | §3 |
| `shader` | `u32 adet` + öğeler | §4 |
| `material` | `u32 adet` + öğeler | §5 |
| `mesh` | `u32 adet` + öğeler | §6 |
| `skeleton` | `u32 adet` + öğeler | §8 |
| `skeleton_anim` | `u32 adet` + öğeler | §9 |
| `body` | `u32 adet` + öğeler | §7 |
| `end` | gövde yok | §10 |

- **Yeni dosya için kanonik sıra (OpenBRF `BrfData::Save`, `brfData.cpp:239-251`):** `rfver ` → `texture` → `shader` → `material` → `mesh` → `skeleton` → `skeleton_anim` → `body` → `end`; OpenBRF boş bölümleri hiç yazmaz (`SaveAll`, `brfData.cpp:217-224`).
- **Gerçek dosyalarda sıra değişkendir:** 289 dosyada 29 farklı sıra görüldü (ör. 83 dosya yalnız `mesh, end`; 28 dosya `texture, material, mesh, end`; bazıları `material, mesh, skeleton_anim, body, end`). Aynı etiketli birden çok bölüm olabilir ve okuyucular bunları sırayla ekler (ör. `brf.rs:689-696`; test fikstürü iki `mesh`, iki `material` bölümü kullanır `brf.rs:2049-2179`). **S21 bayt-eşit gidiş-dönüş için bölüm örneklerinin sırasını, sınırlarını ve çokluğunu korumak zorundadır**; `BrfFile` düz `Vec`'leri bunu kaybeder (bkz. §12).
- **`rfver` konumu:** `rfver` bir `mesh` bölümünden sonra gelirse bizim okuyucu o mesh için 1.011 düzeni varsayar (`brf.rs:690`). Gerçek korpusta `rfver` daima ilk bölümdür. Yeni dosyada daima ilk yazılır.

---

## 2. Sürüm: `rfver`

| Alan | Tip | Açıklama | Kanıt |
|---|---|---|---|
| rgltag | etiket | Gerçek dosyalarda **`rfver `** (6 bayt, sonu boşluk) | `mab_brf_file.bt:53-64`; `brfData.cpp:241,329`; ölçüm: 81/81 |
| değer | `u32` | Warband = **1**. 0 yoktur; değer yoksa dosya 1.011 sayılır. | `mab_brf_file.bt:57-63` |

- Ölçüm (289 dosya): 81 dosyada `rfver ` var ve hepsi `1`; 208 dosyada hiç yok. OpenBRF `version=0`'ı 1.011, `version=1`'i Warband sayar (`brfData.cpp:318-349`; `globVersion`).
- Bizim okuyucu `rfver`'i `Option<u32>` tutar (`brf.rs:178-179`), `trim_end` + büyük/küçük harf duyarsız karşılaştırır (`brf.rs:668-670`), ikinci `rfver`'de ve değer ≠ 1'de uyarı üretir (`brf.rs:671-682`). OpenBRF etiketleri **tam, büyük/küçük harf duyarlı** `strcmp` ile karşılaştırır (`brfData.cpp:329-333`).
- `rfver` değeri köşe kaydı düzenini belirler (§6.3). Yazıcı: mevcut dosyanın `rfver` varlığını/değerini aynen korur; yeni Warband dosyasında `rfver ` + `1` ilk bölüm olarak yazılır.
- OpenBRF `globVersion == 1` iken yazar (`brfData.cpp:241`); dosya içinde teğetsiz Warband mesh'i gördüğünde `globVersion`'i 2'ye çekebilir (`brfMesh.cpp:2327-2329`) — bu OpenBRF'in kendi yazma tuhaflığıdır, biçim gerçeği değildir; bizim yazıcı taklit etmez.

---

## 3. `texture` bölümü — doku referansları

Gövde: `u32 adet`; her öğe `rgltag ad` + `u32 bayrak` (değişken öğe, toplam 8 bayttan büyük). Doku verisi `.brf` içinde **değildir**; bu tablo yalnız malzeme → `Modules/<mod>/Textures/<ad>` arası bağdır (`mab_brf_file.bt:66-112`).

| Alan | Tip | Açıklama |
|---|---|---|
| ad | rgltag | Doku dosya adı/yolu. Ölçülen 4570 dokunun 4561'i `.dds` ile biter (9'u uzantısız); malzeme yuvaları bu adı birebir kullanır. |
| bayrak | `u32` | Aşağıdaki bit tablosu (`mab_brf_file.bt:76-110`; OpenBRF yalnız `NFrames` için bits 24-27'yi kullanır, `brfTexture.cpp:37-43`). |

| Bit | Maske | Ad (şablon) | Not / ölçüm |
|---|---|---|---|
| 0 | `0x00000001` | `unk` | Anlamı doğrulanmadı; korpusta 232 dokuda açık. |
| 1 | `0x00000002` | `force_hi_res` | 94 dokuda. |
| 2 | `0x00000004` | `unk` | Adlandırılmamış; 826 dokuda açık — seyrek değil, korunmalı. |
| 3 | `0x00000008` | `language_dependent` | 1 dokuda. |
| 4 | `0x00000010` | `hdr_only` | 35 dokuda. |
| 5 | `0x00000020` | `no_hdr` | 69 dokuda. |
| 6 | `0x00000040` | (gizli, kullanılmıyor) | Korpus: 0. |
| 7 | `0x00000080` | `unk` | 246 dokuda açık. |
| 8-11 | `0x00000F00` | (gizli, kullanılmıyor) | Korpus: 0. |
| 12-15 | `0x0000F000` | `size_u` (enum `TSF_default`=0 … `TSF_32K`=15) | Ölçülen en yaygın: 10 (`TSF_1024`). |
| 16-19 | `0x000F0000` | `size_v` (aynı enum) | Ölçülen en yaygın: 10. |
| 20 | `0x00100000` | `clamp_u` | 11 dokuda. |
| 21 | `0x00200000` | `clamp_v` | 14 dokuda. |
| 22-23 | `0x00C00000` | (gizli) | Korpus: 0. |
| 24-27 | `0x0F000000` | `animation_frames` (nibble; OpenBRF `NFrames = nibble * 4`) | 3 dokuda nibble değeri 5 (20 kare) görüldü. Şablon: kareler ayrı `..._<k>.dds` dosyaları (`bt:101-104`); OpenBRF `FrameName` `name_i.dds` türetir (`brfTexture.cpp:45-50`) — ad `.dds` içeriyorsa davranış doğrulanmadı. |
| 28-31 | `0xF0000000` | (gizli) | Korpus: 0. |

- OpenBRF yeni doku için adın sonuna `.dds` ekler ve bayrağı `0` yapar (`brfTexture.cpp:30-35`).
- **Ortak `rgltag` kullanımı:** okuma/yazma `texture` alanları için `brf.rs:342-351`; OpenBRF `brfTexture.cpp:20-28`.

---

## 4. `shader` bölümü

Gövde: `u32 adet`; her öğe:

| # | Alan | Tip | Açıklama / kanıt |
|---|---|---|---|
| 1 | ad | rgltag | Shader adı; malzeme `shader` alanı buna adla başvurur. |
| 2 | bayrak | `u32` | Bit tablosu aşağıda (`bt:114-161`). |
| 3 | `unk_zero` / `requirements` | `u32` | Şablon adı `unk_zero`; OpenBRF `requirements` der (`brfShader.cpp:72-78`). **Ölçüm: 349 shader'ın 66'sında sıfır değil** — "hep 0" varsayılmaz, ham korunur. |
| 4 | `technique` | rgltag | HLSL teknik adı; sonradan `GLShaders/techniques.xml` bağlaması (`bt:163`). |
| 5 | `alt_count` | `u32` | Alternatif/fallback ad sayısı. OpenBRF `assert(k<=1)` ve tek `fallback` string tutar (`brfShader.cpp:80-84,97-102`). **Ölçüm: 349 shader'da yalnız 0 veya 1; >1 görülmedi.** Yeni shader'da 0 veya 1 yazılmalı. |
| 6 | `alt[alt_count]` | `alt_count` × rgltag | Fallback shader adları (eski `.pp` dosyaları). |
| 7 | `option_count` | `u32` | Aşağıdaki 16 baytlık kayıtların sayısı. |
| 8 | `option[option_count]` | `option_count` × 16 bayt | `i32 map` + `u32 color_op` + `u32 alpha_op` + `u32 flags` (`bt:166-170`; `brfShader.cpp:24-39`). **Ölçüm: 349 shader'da toplam 523 seçenek.** |

**Shader bayrakları** (`bt:124-160`; adlar şablondan):

| Maske | Ad | Maske | Ad |
|---|---|---|---|
| `0x00000020` | `specular_enable` | `0x00002000` | `uses_instancing` |
| `0x00000080` | `static_lighting` | `0x00008000` | `biased` |
| `0x00000100` | `uses_envmap` | `0x10000000` | `uses_pixel_shader` |
| `0x00001000` | `preshaded` | `0x20000000` | `uses_hlsl` |
| `0x40000000` | `uses_normal_map` | `0x80000000` | `uses_skinning` |

Diğer bitler şablonda `maybe_unused`; OpenBRF ham `flags` yazar. Korpus dağılımı (349 shader): `0x20000080` (70), `0x20000000` (40), `0x00000080` (37), `0x60000080` (25), `0` (25), `0x20001080` (21), `0xE0000020` (16) vb. — **tüm bitler ham korunur.**

- OpenBRF yeni shader varsayılanı (`brfShader.cpp:42-57`): `requirements=0`, `technique=ad`, fallback boş (dosyaya `0` yazılır), bayrak `0`, tek seçenek `map=0, color_op=2, alpha_op=1, flags=0`.
- Bizim okuyucu `shader` bölümünü ayrıştırıp atlar: yalnız `ad` + `bayrak` saklar (`brf.rs:57-62,353-374,746-765`).

---

## 5. `material` bölümü

Gövde: `u32 adet`; her öğe (tam 44 bayt + rgltag'ler; `bt:174-258`; `brfMaterial.cpp:160-190`; bizim okuyucu `brf.rs:376-409`):

| # | Alan | Tip | Not |
|---|---|---|---|
| 1 | ad | rgltag | Malzeme adı; mesh `material` alanı buna adla başvurur. |
| 2 | bayrak | `u32` | Bit tablosu aşağıda. |
| 3 | `shader` | rgltag | Shader adı (shader bölümündeki kayda başvuru). Ölçülen 4451 malzemenin hepsinde ad dolu. |
| 4 | `diffuse_a` | rgltag | Ana doku adı (doku bölümü). Ölçüm: 4415 ad + 36 `"none"`. |
| 5 | `diffuse_b` | rgltag | İkinci ana doku. Ölçüm: 495 ad + 3956 `"none"`. |
| 6 | `bump` | rgltag | Normal/bump doku. Ölçüm: 1839 ad + 2612 `"none"`. |
| 7 | `environ` | rgltag | Ortam doku. Ölçüm: 109 ad + 4342 `"none"`. |
| 8 | `specular` | rgltag | Specular doku. Ölçüm: 1180 ad + 3271 `"none"`; **boş (uzunluk 0) yok** — aşağıdaki tuzağa dikkat. |
| 9 | `coeff` | `f32` | Specular katsayısı (`specular` adı `brfMaterial.cpp:170`). |
| 10 | `spec_r,g,b` | 3 × f32 | Specular renk bileşenleri (`r,g,b`; `brfMaterial.cpp:171-174`). |

**Malzeme bayrakları** (`bt:180-245`; OpenBRF yardımcıları `brfMaterial.cpp:86-139`):

| Bit | Maske | Ad / anlam | Not |
|---|---|---|---|
| 0 | `0x1` | `no_fog` | |
| 1 | `0x2` | `no_lighting` | Korpus: hiç açık değil. |
| 2 | `0x4` | `dont_block_light` | |
| 3 | `0x8` | `no_z_write` | OpenBRF `FlagNoZWrite`. |
| 4 | `0x10` | `no_depth_test` | OpenBRF `FlagNoDepthTest`. |
| 5 | `0x20` | `specular_enable` | En yaygın bit (1386 malzeme). |
| 6 | `0x40` | `uniform_lighting` | |
| 7 | `0x80` | (şablonda gizli) | Korpus: 15 malzemede açık — korunmalı. |
| 8-10 | `0x700` | `transparency` (karışım kipi, 3 bit) | 0 opaque; 1 blend alpha; 2 additive alpha; 3 multiply; 4 additive no alpha; 5-6 tanımsız; 7 otomatik (`mat.a<1` ise blend). `bt:193-203`. |
| 11 | `0x800` | `auto_normalize_normals` | |
| 12-13 | `0x3000` | `alpha_test` (2 bit) | 0 yok; 1 large margin (<8/256); 2 normal (<136/256); 3 tight (<251/256). `bt:205-211`. |
| 14-15 | `0xC000` | (gizli) | Korpus: 0. |
| 16 | `0x10000` | `render_first` | |
| 17 | `0x20000` | `origin_at_camera` | |
| 18 | `0x40000` | `combine_meshes` | |
| 19 | `0x80000` | `warband_combine_low_poly_meshes` | |
| 20-23 | `0x00F00000` | (gizli) | Korpus: 0. |
| 24-27 | `0x0F000000` | `render_order` (4 bit, işaretli -8..+7) | Şablon eşlemesi `bt:222-240`; OpenBRF `(flags>>24)&15`, >7 ise -16 (`brfMaterial.cpp:117-124`). Ölçüm: 498 malzemede 0'dan farklı. |
| 28 | `0x10000000` | `invert_bumpmap` | Korpus: hiç açık değil. |
| 29-31 | `0xE0000000` | (gizli) | Korpus: 0. |

**Kritik tuza­klar:**

1. **Boş specular (`uzunluk=0`) OpenBRF'i kaydırır.** OpenBRF `specular` alanını `LoadStringMaybe(...,"none")` ile okur (`brfMaterial.cpp:169`): uzunluk 0 ise 4 baytı geri sarar ve akış bozulur. Bu yüzden OpenBRF yazarken boş `spec` yerine `"none"` yazar (`SaveStringNotempty`, `brfMaterial.cpp:187`). Gerçek korpusta 4451 malzemenin tamamında specular doludur (3271 `"none"`, 1180 ad); yalnız bizim sentetik `mini.brf` fikstüründe iki malzemede uzunluk 0 vardır. **S21: boş specular asla uzunluk 0 yazılmamalı; `"none"` yazılmalı.** Bizim okuyucu normal rgltag okur ve 0 uzunluğu kabul eder (`brf.rs:388`).
2. **Boş yuva kuralı `"none"`'dır, `""` değil.** Gerçek korpusta dört yuvada da boş string yoktur; kullanılmayan yuva `"none"` taşır. Yazıcı düzenlenmemiş string'leri birebir korumalı; `""` ↔ `"none"` normalizasyonu bayt eşitliğini bozar.
3. **Adlar birebir korunur:** büyük/küçük harf, `.dds` son eki, boşluklar dahil. Başvurular adladır (indeks değil); mesh'in `material` alanı boş/eksik olabilir (bizim okuyucu uyarı üretir, `studio/src-tauri/src/brf.rs:440-474`).
4. Bizim `parse_brf_materials_fast` (`brf.rs:964-1018`) yalnız malzeme haritasını döndürür; aynı adlı malzemelerde ilk giren kazanır (`brf.rs:991-999`).

---

## 6. `mesh` bölümü

Gövde: `u32 adet`; her öğe aşağıdaki **sabit sırada** alanlardan oluşur (`bt:260-399`; `brfMesh.cpp:2319-2341,2968-3010`; bizim okuyucu `brf.rs:411-541`):

```
rgltag mesh_name
u32    bayrak
rgltag material_name
u32    pos_cnt ; pos_cnt × (f32 x, f32 y, f32 z)
u32    bone_group_cnt ; her grup: u32 bone_id, u32 entry_cnt, entry_cnt × (i32 vertex_idx, f32 weight)
u32    extra_frame_cnt ; her kare: i32/u32 time, u32 pos_cnt + pos[], u32 nrm_cnt + nrm[]
u32    vtx_cnt ; vtx_cnt × köşe kaydı (düzen §6.4'e göre 28/36/41 bayt)
i32    tri_cnt ; tri_cnt × (i32 a, i32 b, i32 c)
```

Dikkat: deri grupları ve ek kareler **köşelerden önce** gelir.

### 6.1 Mesh bayrakları

| Maske | Şablon adı (`bt:266-311`) | Ölçüm / not |
|---|---|---|
| `0x00000001` | `unk_props` | 388 mesh; standart taban 0 veya 1. |
| `0x00000002` | `unk_particles` | 22 |
| `0x00000004` | `unk_plants` | 52 |
| `0x00000008` | `unk_particles_b` | 24 |
| `0x00000010` | (gizli) | 2 meshte görüldü. |
| `0x00000020` | `unk_hair_and_body_parts` | 56 |
| `0x00000040`, `0x00000080` | (gizli) | 0 |
| `0x00000100` | `unk_particles` (ikinci) | 80 |
| `0x00000200` | `unk_screen_space` | 4 |
| `0x00000400`, `0x00000800` | (gizli) | 2'şer |
| `0x00001000`, `0x00004000`, `0x00008000` | (gizli) | 0 |
| `0x00002000` | (gizli) | 3 meshte açık |
| **`0x00010000`** | **`reserved_warband_tangent_space`** | Köşede teğet alanı var (41 bayt); 3158 mesh. |
| **`0x00020000`** | **`reserved_warband_model_format`** | Warband köşe düzeni işareti; 4956 mesh. |
| `0x00080000`..`0x00200000` | (gizli; 3 bit) | 2'şer |
| `0x01000000` | `pre_exponentiate_colors` | 22 |
| `0x02000000` | (gizli) | 2 |
| `0x04000000` | `unk_particles_c` | 24 |
| `0x10000000`, `0x20000000` | (gizli) | 2'şer |

- Ölçüm (22.793 mesh): en yaygın ham değerler `0` (17.685), `0x30000` (2.806), `0x20000` (1.779), `0x30001` (292), `1` (81), `32=0x20` (54), `0x30104` (52). Biçim bitleri (`0x30000`) temizlendiğinde taban **0 veya 1 olmayan 137 mesh** vardır (ör. `0x20`, `0x104`, `0x0500010A` vb.). Yani "standart bayrak yalnız 0/1" kuralı **uyarı** olarak kalmalı, okuma/yazmayı reddetmemeli; `brf.rs:35-41,158-173` yalnız uyarı üretir.
- **Yazıcı bayrağı ham korumalıdır.** OpenBRF yazarken 1.011 dosyasında `~(3<<16)` ile iki Warband bitini siler, Warband dosyasında `| (2<<16)` ile 0x20000'i zorlar (`brfMesh.cpp:2323-2327`). Bu normalizasyon bayt eşit gidiş-dönüşte bozulmaya yol açar; yalnız *yeni* mesh'te kanonik değer seçilir (Warband teğetli: `0x30000` + kullanıcı bitleri; teğetsiz: `0x20000`; 1.011: kullanıcı bitleri).

### 6.2 Konumlar ve `pos_idx`

- `pos_cnt` × `3×f32` tekil konum listesi. `pos_idx` bu listeye 0 tabanlı indekstir; aynı konumu paylaşan birden çok köşe aynı `pos_idx`'i kullanır.
- Bizim okuyucu `pos_idx < 0` veya `>= pos_cnt` görünce bayt konumuyla hata verir (`brf.rs:467-474`); `pos_cnt = 0` ve `vtx_cnt = 0` geçerlidir (ölçüm: 159 mesh'te 0 köşe, 159 mesh'te 0 üçgen; test `brf.rs:1795-1809`).
- BBox yalnız konum listesinden hesaplanır (`brf.rs:119-135`).

### 6.3 Köşe kayıtları — üç düzen

| Düzen | Koşul (OpenBRF okuma kuralı) | Baytlar | Toplam |
|---|---|---|---|
| **1.011** | Dosyada `rfver` yok (`globVersion == 0`) | `i32 pos_idx` + `u32 color` + `3×f32 normal` + `2×f32 uv` + `2×f32 uv2` | **36** |
| **Warband teğetli** | `rfver` var ve `bayrak & 0x10000` | `i32 pos_idx` + `u32 color` + `3×f32 normal` + `3×f32 tangent` + `u8 handedness` + `2×f32 uv` | **41** |
| **Warband teğetsiz** | `rfver` var ve `bayrak & 0x10000` yok (normalde `0x20000` var) | `i32 pos_idx` + `u32 color` + `3×f32 normal` + `2×f32 uv` | **28** |

Kanıt: şablon `bt:361-390`; OpenBRF `BrfVert::Load/Save` `brfMesh.cpp:2781-2839` ve `BrfMesh::Load` bayrak geçişi `brfMesh.cpp:2975-2985`; bizim okuyucu `brf.rs:449-500`.

**Düzen kuralı farkı (önemli):**
- OpenBRF'te `rfver` varsa (`globVersion != 0`) köşe düzeni yalnız **`0x10000`** bitine bakar: varsa 41, yoksa 28 bayt. `0x20000` bitine bakmaz (`brfMesh.cpp:2975-2985`).
- Bizim okuyucu `warband_file && (flags & 0x20000) != 0` şartını koyar (`brf.rs:449-454`); `0x20000` yoksa 1.011 (36 bayt) okur.
- **Ölçüm:** 22.793 gerçek mesh'te iki kural **sıfır ayrışma** verdi: `rfver`'lı 81 dosyada 3.048 teğetli (`0x30000`), 1.798 teğetsiz (`0x20000`); `rfver`'sız 208 dosyada 17.837 düz 1.011 + 110 mesh bayrağı `0x30000` olmasına rağmen 1.011 düzeni (bizim kural da OpenBRF kuralı da 36 bayt okur; OpenBRF `globVersion=0` olduğu için bayrağa bakmaz).
- Tek ayrışma **kendi sentetik fikstürümüz** `mini.brf` içindeki `uw_gamma_1011` meshindedir: `rfver 1`, bayrak `0`, ama 1.011 (36 bayt) kayıtlar. Bizim okuyucu kuralıyla ayrışıyor; OpenBRF kuralıyla 28 bayt okunup kayardı. S21/S22 ya OpenBRF kuralını benimsemeli ya da fikstür düzeltilmeli (S20 kapsamı dışı; raporlandı).

**Köşe alanlarının anlamı:**

| Alan | Not |
|---|---|
| `pos_idx` | 0 tabanlı konum indeksi; sınır denetimi zorunlu. |
| `color` | Ham `u32`. **Kanal sırası çelişkili:** şablon dosya baytlarını `ubyte r,g,b,a` diye etiketler (`bt:366-372`); OpenBRF `uint col` yükleyip ekrana `glColor3ub(c[2],c[1],c[0])` ile basar (`glwidgets.cpp:1857-1858,1942-1943`) ve kendi dönüşümünde `0xAARRGGBB` düzenini kullanır (`brfMesh.cpp:3448-3455`). Buna göre dosya baytları (LE) `B,G,R,A` olur (D3DCOLOR). Hangi sıranın oyunda doğru olduğu bu incelemede **oyun deneyiyle doğrulanamadı**; beyaz `0xFFFFFFFF` dışındaki renkler çoğunlukla gri tonlar olduğu için korpustan ayırt edilemedi. **Yazıcı/veri modeli ham `u32`'yi korusun; UI/3B dönüşümü ayrı test edilsin.** |
| `normal` | `3×f32`; taban kare normali. Kalıcılık için ham `f32` bitleri korunmalı (normalleştirme yuvarlamayı değiştirir). |
| `tangent`, `handedness` | Yalnız Warband teğetli düzende. `3×f32` teğet + `u8`: OpenBRF başlıkta `0 = sağ el (right-handed), 1 = sol el` der (`brfMesh.h:32-33`) ve yazarken `255` değerini `0`'a çevirir (`brfMesh.cpp:2819-2823`); şablon "flip/handedness?" der (`bt:385`). `u8` ham korunmalı; yeni teğet üretiminde anlam oyun testiyle doğrulanmalı. |
| `uv`, `uv2` | Dosyada ham `u,v` (ve 1.011'de ikinci çift `u2,v2`). OpenBRF yüklerken `v → 1-v` yapar ve yazarken geri çevirir (`brfMesh.cpp:2787,2794,2798,2817,2825,2836`); bizim okuyucu ham tutar (`brf.rs:477-491`; `docs/bilgi/brf-formati.md:109-114`). 1.011 ikinci çifti OpenBRF kopyalar; korpus dışı önemsiz. Yazıcı dosya UV'sini ham yazmalı, `v` çevirisi yapmamalı. |

### 6.4 Üçgenler

- `i32 tri_cnt` (negatifse hata; `brf.rs:502-509`), ardından `tri_cnt × 3×i32` köşe indeksi (0 tabanlı, `vtx` dizisine; her indeks `[0, vtx_cnt)` aralığında olmalı; `brf.rs:510-526`). Ölçüm: 289 dosyada toplam 8.903.627 üçgen; `vtx_cnt=0` veya `tri_cnt=0` geçerli mesh'ler var. OpenBRF de üç indeksli `i32` dizi okur/yazar (`BrfFace::Load/Save`, `brfMesh.cpp:2841-2853`).

### 6.5 Deri ağırlıkları / kemik etkileri (`bone_group`)

Köşe listesinden **önce** gelir; `u32 bone_group_cnt`; her grup:

| Alan | Tip | Anlam |
|---|---|---|
| `bone_id` | `u32` | İskelet kemik indeksi (0 tabanlı). Şablonda `uint bone_id` (`bt:328`), OpenBRF `int bindex` (`brfMesh.cpp:2019-2040`). |
| `entry_cnt` | `u32` | Bu kemiğin etkilediği köşe kaydı sayısı. |
| `entry[entry_cnt]` | `i32 vertex_idx` + `f32 weight` | `vertex_idx`: **köşe** dizisi (`vtx`) indeksi (konum değil); `weight`: ham ağırlık. Şablon `uint idx + float weight` (`bt:329-333`); OpenBRF `int vindex + float weight` (`brfMesh.cpp:2003-2017`). |

- **Anlam:** seyrek, kemik başına ters-dizin listesi. Bir köşe birden fazla kemikten etki alabilir; yüklenirken köşe başına ağırlıklar toplanır (`TmpRigging2Rigging`, `brfMesh.cpp:2188-2215`). OpenBRF bellekte köşe başına en çok **4** kemik tutar (`BrfSkinning::boneIndex[4]`, `brfMesh.h:55-66`); 5. etki gelince en düşük ağırlıklı yuvayı atıp normalleştirir (`BrfSkinning::Add`, `brfMesh.cpp:2125-2136`). Şablon yorumu da en çok 4 kemik ve ağırlık toplamı ≈1 der (`bt:322-324`).
- **Ölçüm (289 dosya, 6.094 derili mesh, 82.594 grup, 3.496.132 etki kaydı):**
  - Kemik grupları **6.094/6.094 mesh'te artan `bone_id` sırasında** ve tekrarsız (OpenBRF yazıcısı da `bindex` 0..200 taramasıyla artan sırada üretir, `brfMesh.cpp:2070-2100`). Yeni yazıcı da artan sırada yazmalı.
  - Köşe başına etki sayısı (2.543.493 köşe): 0 → 839.089; 1 → 589.929; 2 → 579.977; 3 → 391.743; 4 → 142.755. **Korpusta 4'ten fazla etki yok.** Etkisiz (0) köşe geçerlidir (kullanılmayan konumlar).
  - Ağırlık aralığı: en küçük **-0,07**, en büyük **1,07**; 3.245 negatif, 3.190 >1 ağırlık var (`_yerel/.../tldmod/Resource/animals.brf`, `wargs.brf` gibi modlarda hafif negatif/telafi ağırlıklar). Toplam ağırlık etkilenen köşelerde ≈1,000 (0,999999–1,001000); etkisiz köşelerde 0. **Okuma/yazma ağırlıkları kırpmamalı, normalleştirmemeli; ham `f32` bitlerini korumalı.**
  - Derili mesh'lerin 65'inin bulunduğu dosyada hiç `skeleton` bölümü yoktur; iskelet başka BRF'de olabilir. Yazıcı aynı dosyada iskelet şartı koymamalı; `bone_id` çözümlemesi modül/BRF geneli yapılır.
- Bizim okuyucu bu grupları yalnız sayar ve atlar (`brf.rs:428-436`; `BrfMesh::bone_groups` sadece `u32` sayaç `brf.rs:108-109,535-536`). Hızlı tarayıcı da aynı boyutlarla atlar (`brf.rs:781-787`).

### 6.6 Ek kareler (vertex animasyon / morph hedefleri)

Köşe listesinden **önce** gelir; `u32 extra_frame_cnt` (OpenBRF yazarken `int frame.size()-1`, `brfMesh.cpp:2339-2341`); her ek kare:

| Alan | Tip | Anlam |
|---|---|---|
| `time` | `i32` (şablon `u32`) | Zaman çizelgesi değeri; oyunun kullandığı sayı (`bt:343`). OpenBRF `int time` okur/yazar (`brfMesh.cpp:2856-2882`). |
| `pos_cnt` | `u32` | Bu kareye özgü kaydırılmış tekil konum sayısı. |
| `pos[pos_cnt]` | `pos_cnt × 3×f32` | Taban `pos` listesindeki indekslerle eşleşen kaydırılmış konumlar. |
| `nrm_cnt` | `u32` | Bu kareye özgü köşe normali sayısı. |
| `nrm[nrm_cnt]` | `nrm_cnt × 3×f32` | Köşe kayıtlarındaki indislerle eşleşen normaller (taban karede normaller köşe kaydının içindedir). |

- **Anlam:** taban kare konumu `mesh.pos[]`, taban normali köşe kaydındaki `normal`'dir; her ek kare aynı topoloji için yalnız konum + normal taşır. Kareye özgü UV/renk/üçgen yoktur (`bt:336-339`; `BrfFrame` yorumu `brfMesh.h:73-80`: `pos.size = pos.size`, `norm.size = vert.size`). OpenBRF yüklerken taban kare için `time=0` sentetik kare üretir ve normalleri köşelerden doldurur (`brfMesh.cpp:2972-3003`).
- **Ölçüm (2.611 mesh, 9.110 ek kare):** 9.110/9.110 karede `pos_cnt == taban pos_cnt` ve `nrm_cnt == taban köşe sayısı` (istisna yok). Bu iki eşitlik S22 doğrulaması ve S21 yeni kare üretimi için güvenli varsayımdır; ancak okuyucu yine de ayrı sayıları okumalıdır.
- **`time` değerleri düzensiz olabilir:** en sık 10 (2209), 0 (1913), 20, 30, 100…; ilk ek karenin zamanı çoğunlukla 0 (1900 mesh), 10 (550), 1 (96), 30 (41); 14 mesh'te zaman dizisi monoton değil; tek tük çok büyük değerler var (ör. 2.268.678 ve 286.635.888). Bu yüzden `time` aralığı/artışı doğrulanmamalı, ham korunmalıdır. OpenBRF yeni kare eklerken son kare zamanı + 10 kullanır (`brfMesh.cpp:752-753,797-798,826`).
- Bizim okuyucu ek kareleri tamamen atlar, yalnız `extra_frames: u32` sayısını raporlar (`brf.rs:106-107,438-447,535`); Tauri ayrıntısı yalnız taban kareyi döndürür (`studio/src-tauri/src/brf.rs:767-800`; `docs/bilgi/studio_denetim/varlik.md:53`).

---

## 7. `body` bölümü — çarpışma gövdeleri

Gövde: `u32 adet`; her gövde: `rgltag body_name` + tipe göre özyinelemeli **body_part** (`bt:448-529`; `brfBody.cpp:474-640,800-840`; bizim okuyucu `brf.rs:547-601`). Tüm parçalar `rgltag tip` ile başlar; OpenBRF tip adlarını tam küçük harf `strcmp` ile karşılaştırır (`brfBody.cpp:483-540`), bizim okuyucu büyük/küçük harf duyarsız (`brf.rs:556-587`).

| Tip | Alanlar (sırayla) | Bayt notu |
|---|---|---|
| `composite` | `u32 child_cnt`; ardından `child_cnt` adet **tam body_part** (her biri kendi `rgltag tip`'iyle; özyinelemeli). Composite'in kendi bayrağı yoktur. | — |
| `sphere` | `f32 radius`, `3×f32 merkez`, `u32 flags` | 20 bayt |
| `capsule` | `f32 radius`, `3×f32 uç1`, `3×f32 uç2`, `u32 flags` | 32 bayt. Şablon iki uç der (`bt:511-514`); OpenBRF ikinciye `dir` der ama ekseni `(dir-center)/2` alır ve bbox'ı `dir ± r` ile hesaplar (`brfBody.cpp:111,344-345`) → **iki uç merkezi**. |
| `face` | `u32 vtx_cnt`, `vtx_cnt × 3×f32`, `u32 flags` | Tek düzlem; genelde `bo_mesh_passage` (`bt:515-518`). OpenBRF bu noktaları tek yüz olarak alır (`brfBody.cpp:521-532`). |
| `manifold` | `u32 vtx_cnt`, `vtx_cnt × 3×f32`; `u32 poly_cnt`; her poligon: `i32 ori`, `u32 flags`, `u32 idx_cnt`, `idx_cnt × i32/u32 indeks` | İndeksli üçgen/dörtgen/çokgen çorbası. |
| başka | **Hata** (bilinmeyen tip; bizim okuyucu bayt konumuyla hata verir, `brf.rs:586-588`; OpenBRF `assert(0)`). | — |

**Manifold poligon alanları:**
- `ori` (şablonda `minus_one`): OpenBRF yorumu "orientation? -1 veya 1" (`brfBody.cpp:490-495`). **Ölçüm: 437.172 poligon `-1`, 26.971 poligon `+1`.** Yani `-1` sabit değildir; her poligonunki ham korunmalıdır. (OpenBRF bellekte tek `ori` alanı tutar ve yazarken son değeri tüm yüzlere basar, `brfBody.cpp:600-608` — bayt eşit yazıcı bunu taklit etmez.)
- `flags`: Gerçek korpusta 464.143/464.143 poligonda **0**; OpenBRF yüklerken `assert(h==0)` (`brfBody.cpp:497-500`), yazarken 0 basar (`brfBody.cpp:606`). Yine de ham saklanmalı/okunmalı.
- `idx_cnt`: gözlenen en büyük 5 (üçgen, dörtgen ve beşgen var).

**Body part bayrakları (`rgl_body_part_flags`, `bt:459-500`; K700/M&B Discord katkısı):**

| Maske | Ad | Maske | Ad |
|---|---|---|---|
| `0x00000002` | `bf_no_collision` | `0x00080000` | `bf_ladder` |
| `0x00000004` | `bf_invisible` | `0x00100000` | `bf_barrier_3d` |
| `0x00000008` | `bf_indestructible` | `0x00200000` | `bf_barrier_player` |
| `0x00000010` | `bf_terrain_quad` | `0x00800000` | `bf_static_movement` |
| `0x00000100` | `bf_barrier_ai` | `0x01000000` | `bf_barrier_ai_3d` |
| `0x00000200` | `bf_tree` | `0x00000001` | (gizli; OpenBRF hitbox bayrağı olarak 0/1 kullanır, `brfBody.cpp:427-440,1604` çağrıları) |
| `0x00004000` | `bf_dusty` | `0x00008000` | `bf_unknown` (K700: TODO) |
| `0x00010000` | `bf_barrier_2d` | `0x00020000` | `bf_dynamic` |
| `0x00040000` | `bf_moveable` | diğerleri | şablonda gizli |

- **Ölçüm (1.788 gövde):** tipler manifold 1.565, capsule 1.523, composite 255, sphere 48, face 12 (iç içe düğümler dahil). Composite iç içe derinliği korpusta en fazla 1 (composite → parça); bizim okuyucu güvenlik sınırı 32 (`brf.rs:543-545`). Sphere/capsule/face bayrakları: 0 (1504), 4 (59), 1 (12), 0x10000 (8); 0x10000 `bf_barrier_2d`'dir.
- **Hitbox üst baytları:** OpenBRF, hitbox'tan türetilmiş gövdelerde parça bayraklarının 2.-4. baytlarına (bit 8-31) orijinal iskelet adının karakterlerini yazar (`GetOriginalSkeletonName`/`SetOriginalSkeletonName`, `brfBody.cpp:20-46`; `brfHitBox.cpp:319`) ve bu bayraklar dosyaya yazılır. Şablon bu bitleri "maybe_unused" saysa da **yazıcı `flags`'i ham korumalı, üst baytları sıfırlamamalıdır.**
- Bizim okuyucu `body` bölümünü doğrular ama yalnız gövde adlarını saklar (`brf.rs:184-185,547-601`); geometri/bayrak/poligon verisi DTO'ya çıkmaz.

---

## 8. `skeleton` bölümü

Gövde: `u32 adet`; her iskelet: `rgltag ad` + `u32 bone_cnt`; her kemik (`bt:401-417`; `brfSkeleton.cpp:300-345,408-416`; bizim okuyucu `brf.rs:603-622`):

| # | Alan | Tip | Not |
|---|---|---|---|
| 1 | üst kemik | `i32 parent` | 0 tabanlı kemik indeksi; kök için `-1`. Ölçüm: 18 iskeletin her birinde tam 1 kök (`-1`), diğer ebeveynler ağaç oluşturur. Ağaçta döngü/sıra dışı indeks doğrulaması S22'de yapılmalı. |
| 2 | ad | rgltag | Kemik adı. Ölçüm: 4-10 bayt arası (`head`, `abdomen`, `upperarm.L` vb.). |
| 3 | `b` (şablon `flag_zero`) | `i32` | Anlamı bilinmiyor; OpenBRF `BrfBone::b` olarak ham okur/yazar (`brfSkeleton.cpp:300-323,326-337`). **Ölçüm: 376 kemiğin 356'sında 0, 20'sinde 1936** (`tldmod/Resource/tld_skeletons.brf` içindeki `old_skel_troll` iskeletinin bütün kemikleri). Sıfır varsayılmaz, ham korunur. |
| 4-6 | eksen vektörleri | `3×3×f32` | Dosyada 9 float. OpenBRF sırasıyla `x`, `z`, `y` vektörlerini okur (`BrfBone::Load`: `LoadPoint(x); LoadPoint(z); LoadPoint(y);`). Şablon "yerel dönüşüm matrisi 3×3" der (`bt:413`). OpenBRF iç koordinatta eksen takası uygular (`brfSkeleton.cpp:37-59`). |
| 7 | konum | `3×f32` | OpenBRF `t` (dinlenme konumu/T-poz). Dosyada `x,z,y` sırasıyla okunur (`bt:414`). |

- **Ölçüm:** 18 iskelet, 376 kemik; kemik sayıları 20 (16 iskelet), 28 (2), 1 (1). 65 dosyada derili mesh varken aynı dosyada iskelet yoktur (iskelet başka BRF'de).
- **Eski uyumluluk (OpenBRF):** `BrfBone::Load` `LoadStringMaybe(f, name, "bone")` kullanır: uzunluk sözcüğü `1..=98` değilse 4 baytı geri sarar, adı `"bone"` sayar ve **`b` alanını hiç okumaz** (eski, adsız/biçimsiz kemik kaydı; `brfSkeleton.cpp:300-308`). Bizim okuyucu daima modern kaydı (ad + `b`) varsayar (`brf.rs:612-618`); korpustaki 18 iskeletin hepsi modern kayıtla ayrıştı, ancak çok eski 1.011 dosyalarında bu dalın çıkıp çıkmadığı **doğrulanamadı**. Yazıcı modern kayıt yazmalı; ad uzunluğu 1..98 olmalıdır.
- OpenBRF yazarken eksik ada `"noname"` yazar (`brfSkeleton.cpp:326-337`). Bizim okuyucu iskeletleri atlar; yalnız adları `skeletons: Vec<String>` olarak saklar (`brf.rs:186,603-622`).

---

## 9. `skeleton_anim` bölümü — iskelet animasyonu

Gövde: `u32 adet`; her animasyon: `rgltag ad` + `u32 bone_cnt`; ardından kemik başına dönüş izi + bir kök çeviri izi (`bt:419-446`; `brfAnimation.cpp:216-247,274-380,382-417,709-748`; bizim okuyucu `brf.rs:624-644`):

| Alan | Tip | Not |
|---|---|---|
| ad | rgltag | Animasyon adı (ör. yürüme/saldırı adları; oyun tarafından adla çağrılır). |
| `bone_cnt` | `u32` | Kemik izi sayısı (OpenBRF'e göre genelde iskeletin kemik sayısı; 0 tabanlı kemik sırasına karşılık gelir). Ölçüm: 147 animasyonda toplam 3.092 kemik izi. |
| Kemik izi (`bone_cnt` kez) | `u32 key_cnt`; ardından `key_cnt × (i32 frame_index + 4×f32 quaternion)` | 20 bayt/key. **Seyrek anahtar kareler:** `frame_index` sıra numarası değil, zaman çizelgesi kare numarasıdır; atlamalı, tekrarlı ve 0 olabilir. Ölçüm: toplam 277.323 anahtar; en büyük `frame_index` **100.000**; 2.948 anahtar indeksi 0. OpenBRF `MAXFRAMES = max(frame_index)+1` boyutunda yoğun dizi ayırır ve tekrarlı indeksleri ayrıca sayar (`brfAnimation.cpp:274-380`); S22 yoğun dizi ayıracaksa bu büyüklüğe karşı sınır koymalıdır. |
| Kök çeviri izi | `u32 root_key_cnt`; ardından `root_key_cnt × (i32 frame_index + 3×f32 translation)` | 16 bayt/key. Şablon `root_bone_translation` (`bt:436-444`); OpenBRF `TmpCas3` (`brfAnimation.cpp:193-212,232-233`). Ölçüm: toplam 14.496 kök anahtarı; en büyük indeks 100.000. |

- **Dönüş (quaternion) alanının ham sırası doğrulanamadı:** Şablon alanı `float quaternion[4]` diye etiketler, bileşen adı vermez (`bt:432`). OpenBRF `LoadPoint(Point4f)` ile 4 float'ı takaslı yükler (`saveLoad.cpp:139-145`), kemik 0'ı kök sayıp eksen takası uygular (`brfAnimation.cpp:216-250,715-723`), `Save`'de tersini yapar. Dosyadaki ham 4 float'ın `x,y,z,w` sırası bu incelemede **kanıtlanamadı**; S21/S22 ham 4 float'ı bit olarak korumalı, sıfırdan animasyon üretimi/oynatma OpenBRF davranışı + oyun deneyi ister.
- OpenBRF `TmpBone4::Adjust` tüm kemiklere, `AdjustRoot` yalnız 0. kemiğe (kök varsayımı) uygulanır (`brfAnimation.cpp:712-717`); kök çeviri izi `Adjust`'tan geçmez. Kök varsayımı biçimde yazılı değildir; iskelet ağacındaki kök ile animasyonun 0. kemiğinin uyumu doğrulanmalıdır (korpusta ayrı ölçülmedi).
- Bizim okuyucu yalnız adları saklar (`brf.rs:187,624-644`); hızlı tarayıcı da aynı boyutlarla atlar (`brf.rs:908-923`).

---

## 10. `end`, dosya sonu, bilinmeyen bölümler

- Yeni/geçerli dosyada son bölüm `end`'dir (gövdesiz, dolgusuz tam `end`). OpenBRF `end` görünce durur (`brfData.cpp:329-331`); ölçüm: 289 dosyanın 289'unda `end` var, hiçbirinde `end` sonrası bayt yok.
- Bizim okuyucu `end` görünce durur ve sonrasını yok sayar; `end` olmadan EOF'u **uyarıyla** kabul eder (`brf.rs:713-716`; test `brf.rs:1811-1824`). OpenBRF `end` olmadan muhtemelen hata verir (kaynakta döngü `LoadString` başarısızlığında `false` döner, `brfData.cpp:318-327`; ayrıntı denenmedi). **S21 her zaman tam `end` yazmalı, sonrasına bayt eklememelidir.**
- **Bilinmeyen bölüm etiketi:** uzunluk alanı olmadığı için atlanamaz; hata doğru davranıştır (`brf.rs:706-710`; `brfData.cpp:340-345`). Ölçülen tek yabancı bölüm **WSE2/WFaS `physics_material`** bölümüdür (§11 R1).

---

## 11. Okuma-yazma için bilinmeyenler ve riskler

| # | Risk / bilinmeyen | Kanıt (ölçüm + kaynak) | S21/S22 için kural |
|---|---|---|---|
| **R1** | **Bilinmeyen bölüm atlanamaz; WSE2 `physics_material`** | 298 dosyanın 8'i (`_yerel/.../wse2-releases/.../core_physics_materials.brf` kopyaları ve `yardimciolabilir/WSE2-Releases-master/...`) 64 baytlık dosyada `rfver 1` + `physics_material` (16 bayt etiket) + sayı `1` + `default` + `f32 0.5` (`00 00 00 3F`) + `end` içerir. OpenBRF ve `brf.rs` bu etiketi tanımaz. | Warband 1.174 kapsamında bilinmeyen bölüm **hata**; WSE2 dosyası hedeflenirse ayrı bölüm okuyucusu. Sessiz atlama yasak. |
| **R2** | **Kayıplı UTF-8 çözümü bayt eşitliğini bozar** | `cm_terrain_borders.brf` iki mesh adında `0xE9` taşır; `brf.rs:276-287` `from_utf8_lossy` → `U+FFFD`. | Adları ham bayt tut; gidiş-dönüşte ham bayt yaz; arama/karşılaştırma ham bayt ya da kayıpsız eşleme. |
| **R3** | **Köşe düzeni kuralı farkı; `mini.brf` tutarsızlığı** | OpenBRF `rfver` varken yalnız `0x10000`'e bakar (`brfMesh.cpp:2975-2985`); `brf.rs:453` ek olarak `0x20000` şartı koyar. Gerçek 22.793 meshte ayrışma 0; sentetik `mini.brf`/`uw_gamma_1011` (`rfver 1`, bayrak 0, 36 bayt kayıt) ayrışır. | OpenBRF kuralını benimse ya da fikstürü düzelt; yazıcı `rfver`'sız dosyada 1.011 (36), `rfver`'lı teğetli `0x10000`'de 41, `rfver`'lı teğetsizde 28 yazsın. |
| **R4** | **Köşe rengi kanal sırası belirsiz** | Şablon `r,g,b,a` (`bt:369-371`); OpenBRF `glColor3ub(c[2],c[1],c[0])` + `0xAARRGGBB` (LE baytlar `B,G,R,A`) (`glwidgets.cpp:1857-1858`; `brfMesh.cpp:3448-3455`). Oyun deneyi yok. | Ham `u32` koru; yazıcı düzenlenmemiş rengi değiştirmesin; UI/3B renk dönüşümü ayrı doğrulanacak. |
| **R5** | **Boş specular OpenBRF'i kaydırır** | OpenBRF `LoadStringMaybe` uzunluk 0'da 4 baytı geri sarar (`saveLoad.cpp:96-105`; `brfMaterial.cpp:169,187`). Gerçek 4451 malzemede boş yok (3271 `none`, 1180 ad); yalnız `mini.brf`'te 2 boş. | Boş specular'ı asla uzunluk 0 yazma; `none` yaz. Diğer yuvalar için de `none` kuralını koru; var olan ham string'i normalleştirme. |
| **R6** | **OpenBRF yazarken bayrakları normalleştirir** | `brfMesh.cpp:2323-2327` 1.011'de `0x30000`'i siler, Warband'da `0x20000` ekler; `BrfMesh::Save` yalnız `version==1` iken `rfver ` yazar; teğet el baytını yazarken `255→0` yapar (`brfMesh.cpp:2821-2823`). | Bayt eşit round-trip'te hiçbir normalizasyon yapma; ham baytları koru. Yeni/Değişen nesnede kuralları ayrı katmanda uygula. |
| **R7** | **Bölüm sırası/çokluğu düz modelde kaybolur** | 289 dosyada 29 farklı sıra; aynı etiket birden çok kez; `BrfFile` (`brf.rs:177-191`) düz `Vec` tutar. | Veri modeli bölüm örneklerini sırasıyla ve ham etiketleriyle tutmalı; yazıcı orijinal sırayı aynen basmalı. |
| **R8** | **Değerlerin "makul" olduğu varsayımı yanlış** | Negatif (3.245) ve >1 (3.190) deri ağırlığı, min -0,07/max 1,07; `time` düzensiz + çok büyük değerler; kemik `b` 20 kez 1936; `requirements` 66/349 sıfır değil; mesh bayraklarında 137 standart dışı taban. | Okuma-yazmada aralık denetimi yalnız **uyarı**; ham bitleri koru; yeni üretimde ayrı doğrulama. |
| **R9** | **Eski iskelet kaydı (adsız/biçimsiz)** | OpenBRF `BrfBone::Load` eski dalı (`brfSkeleton.cpp:300-308`); bizim okuyucu daima ad+b okur (`brf.rs:612-618`). Korpusta modern 18 iskelette sorun yok; eski 1.011'de varlığı doğrulanamadı. | S22 modern kaydı okurken eski biçimi ayrı hata/uyarı olarak tanısın; yazıcı daima modern yazsın, ad 1..98 bayt. |
| **R10** | **Animasyonun quaternion bileşen sırası / kök varsayımı** | OpenBRF takaslı yükler (`saveLoad.cpp:139-145`; `brfAnimation.cpp:216-250,712-717`); şablon etiketsiz `quaternion[4]` (`bt:432`). | Ham 4 `f32` bitini koru; anlamlı oynatma/üretim oyun deneyi ister. Animasyon `bone_cnt` ile iskelet `bone_cnt` eşleşmesini S22 doğrulasın (korpusta ayrı ölçülmedi). |
| **R11** | **Manifold yönü tek değer değil; hitbox üst baytları** | `ori`: -1 (437.172) ve +1 (26.971); flags hepsi 0 (464.143); OpenBRF tek `ori` alanı ve `assert(flags==0)` kullanır (`brfBody.cpp:490-500,600-608`). Üst baytlar hitbox'ta iskelet adı taşır (`brfBody.cpp:20-46`). | Her poligonun `ori` ve `flags`'ini ham sakla; parça `flags` üst baytlarını koru; bilinmeyen tip hatası. |
| **R12** | **Sayaç/taşma ve bellek** | En büyük dosya 45 MB; `u32::MAX` sahte sayaçlar; negatif üçgen sayısı; animasyon `frame_index` 100.000; composite derinliği. | S21/S22 her sayacı kalan bayta ve `usize` taşmasına karşı doğrula (`brf.rs:315-335`), negatif üçgen sayısını reddet, composite derinliğini sınırla, dev dosyada bellek sınırı koy (256 MB). |
| **R13** | **Bilinmeyen bitler/anlamlar** | Doku bayrağı bit 2/7 bilinmiyor; mesh bayrağı `0x0500010A`, `0x36382F39` gibi seyrek değerler; shader `requirements` anlamı; `b` alanı; animasyon quaternion sırası; `bf_unknown`; `rfver` değerleri 0/1 dışı (korpus: yok). | Tüm bilinmeyen alanları **ham** koru; okuma sırasında `rfver` ≠ 1 / tanımsız bit için uyarı üret; yazıcı ham değeri değiştirmesin. |
| **R14** | **Doku/malzeme ad başvuruları zayıf** | Mesh `material` ve malzeme `shader`/doku yuvaları adladır; boş/eksik olabilir; korpusta 36 malzemenin `diffuse_a`'sı `none`; doku adları `.dds` son ekli (4561/4570). | S22 başvuru çözümünü ayrı katmanda (yerel + kardeş BRF) yapsın; yazıcı ad değiştirmede başvuruları güncellemeli veya açık uyarı vermeli. |
| **R15** | **`end` sonrası ve eksik `end`** | Korpusta hepsi tam `end`; bizim okuyucu eksik `end`'i uyarıyla kabul eder (`brf.rs:713-716`). | Yazıcı daima `end` yazsın; `end` sonrası bayt yazmasın; okuyucu S22 eksik `end`'i uyarı saymalı. |

---

## 12. Bizim okuyucuların eksikleri (dosya:satır)

### 12.1 `crates/uw_studio/src/brf.rs` (ana okuyucu)

| Konu | Durum / eksik | Satır |
|---|---|---|
| Bölüm sırası/çokluğu | `BrfFile` düz `Vec` tutar; bölüm örnekleri ve sırası kaybolur | `177-191`, `648-718` |
| `texture` | Ad + ham bayrak okunur; bayrak bitleri çözülmez (yazıcı için yeterli) | `52-55`, `342-351` |
| `shader` | Yalnız ad + bayrak; `requirements`, `technique`, alternatifler, seçenekler atlanır | `59-62`, `353-374` |
| `material` | Tam alanlar okunur; bayrak bit çözümü yok; `specular` genel rgltag gibi okunur (boş kabul), `"none"` kuralı denetlenmez | `66-77`, `376-409` |
| Mesh düzeni | `rfver == 1 && bayrak & 0x20000` şartı; OpenBRF'in `rfver + 0x10000` kuralından sapabilir (gerçek korpusta sapma 0) | `449-455` |
| Köşe alanları | `pos_idx`/renk/normal/uv/uv2/teğet+el okunur; renk yorumu yorumda "R,G,B,A" (`85`) — OpenBRF ile çelişki R4 | `83-92`, `462-500` |
| Deri ağırlıkları | Yalnız `bone_groups: u32` sayısı; grup/içerik atlanır | `106-109`, `428-436`, `535-536` |
| Ek kareler | Yalnız `extra_frames: u32` sayısı; `time`, konum ve normal listeleri atlanır | `106-107`, `438-447`, `535` |
| Üçgenler | `i32` sayı + 3×`i32` indeks okunur; negatif sayı ve aralık denetimi var | `502-526` |
| `body` | Yapı doğrulanır, yalnız adlar saklanır; tip/bayrak/poligon verisi yok | `184-185`, `547-601` |
| `skeleton` | Yalnız adlar; modern kayıt varsayılır (eski uyum dalı yok); kemik ebeveyn/ağaç doğrulaması yok | `186`, `603-622` |
| `skeleton_anim` | Yalnız adlar; izler/anahtarlar atlanır; kare indeksi/tekrar/kök doğrulaması yok | `187`, `624-644` |
| `rgltag` kodlaması | `from_utf8_lossy`: Latin-1 baytları kaybolur (bayt eşit round-trip engeli) | `276-287` |
| Bilinmeyen bölüm | Bayt konumuyla hata (doğru güvenli davranış) | `706-710` |
| `end` / artık bayt | Eksik `end` uyarı; `end` sonrası baytlar sessizce yok sayılır | `703-716` |
| Hızlı malzeme taraması | Yalnız malzeme haritası; indeks/uyarı doğrulaması yok (belgelenmiş sınırlar) | `936-1018` |
| Yazıcı | **Yok**; yalnız `#[cfg(test)]` fikstür yazıcısı | `1024-1053`; `docs/bilgi/brf-formati.md:124-129` |
| Tauri DTO katmanı | Yalnız özet + tek mesh taban kare; shader/body/skeleton/anim detayı yok | `studio/src-tauri/src/brf.rs:440-620,661-826` (özellikle `767-800`) |

### 12.2 `crates/uw_emit/src/brf_names.rs` (ad tarayıcısı — CLI varlık taraması)

- Yalnız mesh/malzeme adlarını toplar, gerisini atlar (`78-128`, `256-329`, `331-425`); kayıplı UTF-8 çözümü (`21-22`).
- **Hata riski:** `read_mesh_names` köşe kaydı boyutunu yalnız bayraklara bakarak seçer: `let warband_format = flags & MESH_FLAG_WARBAND_FORMAT != 0;` (`306`) — **`rfver`'a hiç bakmaz**. Ölçülen 110 mesh `rfver`'sız dosyada `0x30000` bayrağı taşıyor (ör. `warband-opensource-mods/Light&Darkness.../Resource/slot_machine_item.brf` mesh `button2_hl_plus`); bu dosyalarda gerçek kayıt 36 bayt (1.011) iken tarayıcı 41 bayt varsayar → senkron kaybı/yanlış hata. Aynı dosyada `rfver` yoksa `0x10000` de yoksa 28 bayt varsayar; gerçek 36. **S22/S21 düzeltmesi gerekir** (bkz. R3). `uw_studio::brf` bu hatayı yapmaz (`brf.rs:449-454` `warband_file` şartı).
- `mini.brf` fikstürü de bu tarayıcıda `rfver 1` + bayrak 0 + 1.011 kayıt çelişkisini taşır (R3).

### 12.3 Belgeler

- `docs/bilgi/brf-formati.md` kısa notu bu belgeyle çelişmez; ancak §3'te köşe düzeni kuralını yalnız bizim okuyucu açısından anlatır (`brf-formati.md:54-63`), OpenBRF `rfver` kuralından (§6.3) ve renk kanalı çelişkisinden (§11 R4) söz etmez. Bu belge tam şartnamedir; ikisi birlikte okunmalıdır.

---

## 13. S21 (yazıcı) ve S22 (veri modeli) için uygulama planı

### 13.1 S21 — bayt-eşit gidiş-dönüş ve güvenli kaydetme

1. **Ham korumalı ağaç modeli:** `BrfFile` bölümleri **dosya sırasıyla** (`Vec<Section>`) tutmalı; her `Section { tag_raw: Vec<u8>, items: ... }`. Aynı etiketli birden çok bölüm ayrı örnek kalmalı. Düz `Vec<Mesh>` yapısından yazıcı türetilmez.
2. **Ham değerler:** rgltag adları `Vec<u8>`; `f32` değerleri gerekiyorsa `f32::to_bits()` ile ya da ham `u32` olarak saklanmalı (NaN payload/korunum bitleri ve yuvarlama kaybı olmasın). Bayraklar, `b`, `requirements`, `handedness`, `ori`, poligon `flags`, `time` ham saklanır.
3. **Okunup aynen yazınca bayt bayt aynı:** 289 gerçek dosyanın **tamamı** üzerinde test edilmeli (S21 kabul ölçütü; `docs/bilgi/brf-formati.md` notundan bağımsız yeni test). Byte farkı olursa hangi bölüm/öğe alanı olduğu raporlanmalı. Çıktı **atomik** yazılmalı (geçici dosya + ad değiştirme) ve girdi dosyasının üstüne doğrudan yazılmamalı; yedek/geri dönüş S21 görevinde ayrıca istenir.
4. **Değer düzenleme katmanı ayrı:** Ad, bayrak, malzeme, doku adı gibi düzenlemeler yalnız ilgili alanın/bölümün yeniden serileştirilmesiyle yapılmalı; diğer bölümlerin ham baytlarına dokunulmamalı. Malzeme adı değişirse mesh `material_name` başvuruları güncellenmeli ya da açık uyarı verilmeli (§11 R14).
5. **Yeni dosya/nesne için kanonik kurallar:**
   - İlk bölüm `rfver ` + `1`; sıra `texture → shader → material → mesh → skeleton → skeleton_anim → body → end`; boş bölüm yazılmaz; `end` tam ve son bayt.
   - Warband teğetli mesh bayrağı `0x30000` + kullanıcı bitleri; teğetsiz Warband `0x20000` + bitler; 1.011'de iki bit temiz. Köşe kayıt uzunluğu buna göre 41/28/36.
   - Malzeme boş yuvaları `"none"` (özellikle `specular` asla 0 uzunlukta değil); doku adları gerçek dosya adıyla (`.dds` dahil) yazılır; shader `alt_count` 0/1.
   - Kemik adı boş bırakılmaz (`"noname"` yerine anlamlı ad; OpenBRF yedeği `noname`), ad 1..98 bayt; yeni ek kare `pos_cnt = pos_cnt(taban)`, `nrm_cnt = vtx_cnt(taban)`, zaman = son zaman + 10; yeni deri grupları artan `bone_id` sırasında, köşe başına en çok 4 etki, ağırlıklar toplamı ≈1.
   - Yeni manifold poligonu: `ori = -1` (kanonik; korpusta +1 de var), `flags = 0`, `flags` üst baytları 0.
6. **Bilinmeyen bölüm/tip:** hata (R1); bilinmeyen bayrak bitleri hata değil, ham korunur. Sayı taşmaları ve negatif üçgen sayısı hata; `usize` çarpımları `u64`/kontrollü. `rfver` `mesh`'ten önce yazılır.
7. **Kodlama:** yazıcı adları bayt dizisi olarak yazar; UTF-8 doğrulaması yalnız düzenleme/UI girişinde yapılır, okunan ham adlar değiştirilmez. (Latin-1 `cm_terrain_borders.brf` round-trip testi bunu kanıtlar.)

### 13.2 S22 — tam veri modeli için öneri (Rust taslağı, kod değil şema)

```
BrfFile     { sections: Vec<Section>, rfver: Option<u32> /* ilk görülen*/ , warnings: Vec<String> }
Section     { tag_raw: Vec<u8>, body: SectionBody }
SectionBody = Rfver(u32)
            | Texture(Vec<TextureRef>)
            | Shader(Vec<Shader>)
            | Material(Vec<Material>)
            | Mesh(Vec<Mesh>)
            | Skeleton(Vec<Skeleton>)
            | SkeletonAnim(Vec<Animation>)
            | Body(Vec<Body>)
            | End
TextureRef  { name_raw: Vec<u8>, flags: u32 }
Shader      { name_raw, flags: u32, requirements: u32, technique_raw,
              alternates: Vec<Vec<u8>>, options: Vec<ShaderOption{ map: i32, color_op: u32, alpha_op: u32, flags: u32 }> }
Material    { name_raw, flags: u32, shader_raw, diffuse_a_raw, diffuse_b_raw, bump_raw, environ_raw,
              specular_raw, coeff_bits: u32, spec_rgb_bits: [u32; 3] }   // f32 olarak da erişilebilir
Mesh        { name_raw, flags: u32, material_raw: Vec<u8>,
              positions: Vec<[f32; 3]>,                    // veya ham bitler
              skinning: Vec<BoneGroup{ bone_id: u32, entries: Vec<Influence{ vertex_idx: i32, weight_bits: u32 }> }>,
              extra_frames: Vec<VertexFrame{ time: i32, positions: Vec<[f32;3]>, normals: Vec<[f32;3]> }>,
              vertices: Vec<Vertex>, triangles: Vec<[i32; 3]>,
              layout: VertexLayout /* Legacy1011 | WarbandUv | WarbandTangent = kayıt başına çözülen düzen */ }
Vertex      { pos_idx: i32, color: u32, normal: [f32; 3],
              payload: VertexPayload /* Legacy{ uv:[f32;2], uv2:[f32;2] } | Uv{ uv:[f32;2] }
                                      | Tangent{ tangent:[f32;3], handedness: u8, uv:[f32;2] } */ }
Body        { name_raw: Vec<u8>, root: BodyPart }
BodyPart    = Composite(Vec<BodyPart>)
            | Sphere{ radius: f32, center: [f32;3], flags: u32 }
            | Capsule{ radius: f32, end_a: [f32;3], end_b: [f32;3], flags: u32 }
            | Face{ vertices: Vec<[f32;3]>, flags: u32 }
            | Manifold{ vertices: Vec<[f32;3]>, polygons: Vec<Polygon{ orientation: i32, flags: u32, indices: Vec<i32> }> }
Skeleton    { name_raw: Vec<u8>, bones: Vec<Bone{ parent: i32, name_raw: Vec<u8>, b: i32, axis_x: [f32;3], axis_z: [f32;3], axis_y: [f32;3], translation: [f32;3] }> }
Animation   { name_raw: Vec<u8>, bone_tracks: Vec<Vec<KeyRot{ frame_index: i32, quaternion: [f32; 4] }>>,
              root_translation: Vec<KeyTrans{ frame_index: i32, translation: [f32; 3] }> }
```

- **Doğrulama (S22):** köşe `pos_idx` ve üçgen indeksleri sınırda; ek kare `pos_cnt`/`nrm_cnt` tabana eşit değilse uyarı (R3/R8); iskelet ebeveynleri geçerli, tek kök, döngü yok; animasyon `frame_index >= 0` ve makul üst sınır (ör. yoğun ayırma öncesi); deri `vertex_idx < vtx_cnt`, `bone_id` çözülebiliyorsa iskelet kemik sayısından küçük; negatif üçgen sayısı hata; bilinmeyen body tipi/bölüm hatası; `rfver` öncesi `mesh` görülürse uyarı ve 1.011 düzeni (bizim kural) — ya da OpenBRF kuralına geçiş (R3).
- **DTO/UI:** bugünkü `parse_brf_summary`/`parse_brf_mesh` yüzeyi korunur; yeni alanlar (shader seçenekleri, body geometrisi, ek kareler, kemikler, animasyon izleri) ayrı DTO/komutlarla dışarı açılır. 3B görüntüleyici için köşe rengi/UV/teğet dönüşümleri R4/§6.3'e göre ayrı test edilir.

### 13.3 Test önerileri (S21/S22 için kabul listesi)

1. **Tam korpus round-trip:** 289 gerçek dosyanın her biri oku → yaz → `bytes_in == bytes_out` (önce dosya boyutu, sonra tüm baytlar); her biri için süre/sayı raporlanır. En büyük dosya (45 MB) ve `cm_terrain_borders.brf` (Latin-1 ad) dahil.
2. **Bölüm bazlı testler:** her bölümün ham baytı korunur; çoklu bölüm sırası (`mini.brf` gibi iki mesh/iki material) korunur.
3. **Uç değer fikstürleri:** `mini.brf`'teki `rfver 1 + bayrak 0 + 1.011 kayıt` çelişkisi düzeltilir veya OpenBRF kuralına geçilir; `specular` boş uzunluk 0'ın okunması/yazılması (yazıcı `none` üretir); `-1` ve `+1` manifold `ori`; negatif/ağırlık >1; `b=1936`; `requirements!=0`; `handedness u8=255`; `extra_frames time` büyük/monoton değil; `end` sonrası bayt yazılmaması.
4. **Hata testleri:** bilinmeyen bölüm (`physics_material`), negatif üçgen sayısı, taşan sayaç, kesik rgltag, `u32::MAX`; `end` eksikliği uyarısı; `uw_emit::brf_names` için `slot_machine_item.brf` (`0x30000`, `rfver` yok) regresyon testi.
5. **Oyunda deneme:** yazıcının ürettiği/değiştirdiği en az bir `.brf` (mesh adı/malzeme doku adı değişikliği) Warband 1.174'te yüklenmeli; UV `v` yönü, renk kanalı (R4) ve kemik/animasyon yorumu ancak bu deneyle kesinleşir (CHECKUP adayı).

---

## 14. Kanıt kaynakları (özet)

| Kaynak | Yol / satır |
|---|---|
| Unlicense alan şablonu (Swyter) | `_yerel/acikkaynakarastirma/repolar/mab-tools/mab_brf_file.bt:35-40,53-64,66-112,114-258,260-399,401-446,448-549`; rapor `docs/acikkaynakarastirma/repolar/mab-tools.md:16-17,27,33` |
| OpenBRF Redux (GPL-2.0, yalnız davranış/alan bilgisi) | `brfData.cpp:219-251,318-349`; `saveLoad.cpp:96-115,139-145`; `brfMesh.cpp:2002-2260,2319-2341,2781-2882,2968-3010,3448-3455`; `glwidgets.cpp:1857-1858,1942-1943`; `brfShader.cpp:24-102`; `brfMaterial.cpp:86-190`; `brfTexture.cpp:20-50`; `brfSkeleton.cpp:37-59,300-345,408-416`; `brfAnimation.cpp:193-250,274-417,709-748`; `brfBody.cpp:20-46,111,344-345,427-460,474-640,800-840`; `brfHitBox.cpp:319` |
| Raporlar | `docs/acikkaynakarastirma/repolar/openbrf.md:17,26-27`; `openbrf-redux.md:17,26-27`; `mab-tools.md:16-17,27,33`; `docs/bilgi/studio_denetim/varlik.md:46-67` |
| Bizim okuyucu | `crates/uw_studio/src/brf.rs` (satırlar §12.1); `crates/uw_emit/src/brf_names.rs:78-128,273-329,306`; `studio/src-tauri/src/brf.rs:41-46,282-310,440-474,661-826`; `docs/bilgi/brf-formati.md` |
| Ölçüm | 289 gerçek `.brf` (644.317.549 bayt) üzerinde 19 Aralık 2026 salt-okunur tarama; sayılar §1-§11'de ilgili başlıklarda |
