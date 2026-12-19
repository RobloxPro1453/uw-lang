# `.sco` (SceneObj) Biçimi — Sahne Atölyesi Araştırması (S18)

> Tarih: 2026-12-19 · Görev: **S18 [A] P0** (`UW_GOREV_BANKASI.md`, ALAN: `arastirma-sco`) · Tür: yalnız belge (kod yazılmadı).
> Kapsam: Warband `SceneObj/scn_*.sco` ikili sahne dosyasının alan alan biçimi, okuma/yazma riskleri, bizdeki mevcut durum ve
> "Studio kendi mi düzenlemeli, oyun içi Edit Mode mu sarmalanmalı?" karar önerisi (`docs/bilgi/studio_denetim/sahne.md` hükmüyle uyum).
> Yöntem: `mab-tools` klonu (`_yerel/acikkaynakarastirma/repolar/mab-tools/`, HEAD `eca28d9`, Unlicense) şablon/script okuması;
> `mbmodwiki SceneObj.html` (Public Domain) ve `cuellius/ScoTools` README'si (MIT) web doğrulaması; **çalışma alanındaki 2.669 `.sco`
> dosyasının** (SHA-256 ile **1.028 tekil**) geçici, salt-okur Python probuyla bayt incelemesi; `mab_sco_unpack.py`/`mab_sco_repack.py`
> 6 gerçek dosyada geçici klasöre koşturuldu (kaynak dosyalara yazılmadı). Hiçbir araç kodu kopyalanmadı; yalnız biçim/davranış bilgisi.
> Kanıt etiketleri: `dosya:satır` = okunan kaynak; **[ÖLÇÜM]** = bu incelemedeki prob/koşu çıktısı; **[DOĞRULANAMADI]** = kanıt yok.
> Kod alınmadığı için `THIRD_PARTY_NOTICES.md` değişikliği gerekmedi (ileride mab-tools'tan kod uyarlanırsa Unlicense atfı yazılmalı).

---

## 0. Kısa hüküm

- `.sco` üç parçalı bir ikili kaptır: **(1) sahne nesneleri** (her sürümde), **(2) AI mesh** (yalnız v4, boş bile olabilir),
  **(3) ground paint / terrain** (isteğe bağlı; iç mekânlarda hiç yok, dış mekânlarda 0 katmanlı da olabilir). Tüm sayılar little-endian'dır.
- Gerçek veride **dört biçim ailesi** vardır: magic'siz eski **v0** (68 baytlık kayıt; 37 kopya = 1 tekil dosya), **v2** (5 tekil),
  **v3** (1 tekil), **v4** (1.020 tekil). v4'ün 274'ü yalnız nesne + AI mesh (iç mekân), 746'sında terrain de var.
- Biçim, Unlicense `mab-tools` şablonları ve 1.028 tekil gerçek dosyada doğrulandı; **bağımsız Rust okuyucu/yazıcı için yeterince nettir.**
  **Ancak** `mab_sco_repack.py` kayıpsız bir yazıcı değildir: 6 gerçek dosyanın 5'inde çıktı bayt bayt farklı çıktı (AI mesh kenar/komşuluk
  verisini yeniden üretiyor, `has_more` alanını siliyor, 0 katmanlı terrain başlığını düşürüyor, v2'yi v4'e yükseltiyor; renk katmanında
  kod düzeyinde endian hatası var). Bu yüzden Studio'nun yazıcısı **ham bölüm baytı koruma + yalnız kirli bölümü yeniden kodlama +
  altın bayt testleri** olmadan açılmamalıdır.
- **Karar önerisi: C — Hibrit, Studio birincil** (`sahne.md:176` hükmüyle aynı yön). Biçim araştırması bu hükmü destekler; ek sınır:
  ilk aşama **salt-okur SCO inceleme/teşhis + oyun içi Edit Mode köprüsü** (sıfır format riski), güvenli yazıcı (nesne düzenleme) ondan
  sonra, AI mesh topolojisi ve zemin fırçaları en son. Edit Mode tek başına yeterli değildir (undo/yedek/filtre yok; `sahne.md` §2.1, §5.1),
  ama motor doğruluğu için köprü olarak kalır.

---

## 1. Kaynaklar ve ölçüm kümesi

| Kaynak | Ne | Lisans / kullanım |
|---|---|---|
| `mab-tools/mab_sco_file.bt` (269 satır) | v2–v4 010 Editor şablonu: başlık, `mission_objects`, `ai_mesh`, `terrain` (RLE) | Unlicense (klon `LICENSE:1-24`; `repolar/mab-tools.md:9,27-28`) → biçim bilgisi atıfla serbest |
| `mab-tools/mab_sco_file_old.bt` (45 satır) | Magic'siz eski, yalnız nesneli biçim (68 baytlık kayıt) | Unlicense |
| `mab-tools/mab_sco_unpack.py` (364 s.), `mab_sco_repack.py` (558 s.) | v2–v4 sökme/repack Python 3 stdlib; `mab_sco_unpacked_reindex.py`, `..._raise_height.py` yardımcıları | Unlicense; otomatik test yok (`repolar/mab-tools.md:48`) |
| `https://mbmodwiki.github.io/SceneObj.html` | Magic'siz biçimde `version=0` kabulü, sabitler, örnek C ayrıştırıcı (sayfa son değişiklik 2012-04-07, Public Domain) | Yalnız biçim bilgisi; C kodu kopyalanmadı. Kenar/renk yorumunda mab-tools ve ölçümle çeliştiği yerler aşağıda işaretli |
| `https://github.com/cuellius/ScoTools` | MIT; `ScoPng`/`PngSco`/`PsdToPng`/`ScoToObj` (heightmap PNG/TGA/BMP/PSD içe-dışa, `.sco`→OBJ); Swyter'ın işine dayanır | Yalnız davranış referansı; kod kopyalanmadı |
| `docs/acikkaynakarastirma/repolar/mab-tools.md`, `ozet_studio_varlik.md:149-158`, `docs/bilgi/studio_denetim/sahne.md` | Önceki raporlar: biçim özeti, riskler, sahne denetimi ve hükmü | Bu belge onları sahne dosyası düzeyinde **derinleştirir**; çelişen nokta yok, iki ölçüm eki var (§3.2) |
| Çalışma alanındaki gerçek `.sco`'lar | Toplam **2.669** dosya (yineler dahil), SHA-256 ile **1.028 tekil**: `warband-opensource-mods/Light&Darkness…/SceneObj` (571), `_yerel/…/tldmod` ve diğer klonlar (2.088), `yardimciolabilir/Scrubbed Module System` (9), `examples/scene_new_j5` (1 metin stub) | Yalnız salt-okur istatistik; hiçbir sahne içeriği depoya kopyalanmadı. **Resmî Native kurulumu/oyun `SceneObj` klasörü çalışma alanında yoktu**; örnekler gerçek mod dosyalarıdır (Native değil) |

**Ölçüm kümesi sınırı:** Tekil dosyaların çoğu iki-üç mod ailesinden (Light & Darkness, TLD `_wb`, birkaç klonun aynı dosyaları) gelir.
Yüzdeler bu kümeye aittir; resmî Native `.sco`'ları ve diğer modların çeşitliliği eklenince istatistikler değişebilir.

---

## 2. Alan alan `.sco` biçimi

### 2.1 Genel düzen ve sürüm ailesi

```text
+--------------------------------------------------------------+
| [0..8)  magic u32 0xFFFFFD33 (-717) | version u32           |  v2/v3/v4 (v0'da bu başlık YOK)
+--------------------------------------------------------------+
| mission_objects: object_count u32 + object_count × kayıt     |  v2/v3/v4 (v0: doğrudan 68 B × kayıt)
+--------------------------------------------------------------+
| ai_mesh: section_size + (vc, verts, ec, edges, fc, faces)    |  yalnız v4; DAİMA var, sayaçlar 0 olabilir
+--------------------------------------------------------------+
| ground_paint: magic 0xFF4AD1A6 + size + (nl, w, h, katmanlar)|  isteğe bağlı; v2'de doğrudan nesnelerden sonra
+--------------------------------------------------------------+
| EOF (kapanış baytı / kuyruk yok)                            |
+--------------------------------------------------------------+
```

| Sürüm | Ayırt edici alanlar | Terrain konumu | Tekil dosya [ÖLÇÜM] | Kanıt |
|---|---|---|---|---|
| **v0 (magic'siz)** | `magic` yok: ilk `u32` nesne sayısıdır; kayıt 68 B: `type,id,unk`, 3×3 matris, `pos[4]` (4. değer 0), `entry_no`. Tag, `variation_2`, `scale`, AI mesh yok | Yok | **1** (37 özdeş kopya) | `mab_sco_file_old.bt:17-45`; `SceneObj.html` (`magic != SCO_MAGIC → version=0`); `scn_conversation_scene.sco` 2.180 B = 4 + 32×68, 32 nesne hepsi tip 1, konum/entry değerleri tutarlı [ÖLÇÜM] |
| **v2** | `magic`, `version=2`, `object_count`; nesnede `variation_2` var, `scale` yok | Nesnelerden hemen sonra, AI mesh olmadan (ya da hiç yok) | **5** (2 terainsiz + 3 terrainlı) | `mab_sco_file.bt:109-110`; `mab_sco_unpack.py:35-36,61-64`; örnek: `scn_salt_mine.sco` 6.928 B, 62 nesne, ardından `a6 d1 4a ff` [ÖLÇÜM] |
| **v3** | v2 + her nesnede `scale[3]`; AI mesh yok | Gözlenmedi (yalnız nesne, EOF) | **1** (`scn_zendar_merchant.sco`, 75 nesne, 7.076 B, EOF) | `mab_sco_file.bt:109,115`; `mab_sco_unpack.py:59-62,103-106` |
| **v4** | v3 + AI mesh bölümü (DAİMA var; boş olabilir) | AI mesh'ten sonra isteğe bağlı | **1.020** (274 yalnız nesne+AI; 746 nesne+AI+terrain) | `mab_sco_file.bt:45-49,115-162`; `mab_sco_unpack.py:103-198` |

- Sihirli sayı: `0xFFFFFD33` = işaretli **-717**; baytları `33 FD FF FF` (`mab_sco_file.bt:47`; `SceneObj.html` `#define SCO_MAGIC -717`; örnek: `scn_tutorial_1.sco` ilk baytlar `33 fd ff ff 04 00 00 00 16 00 00 00` = magic, v4, 22 nesne [ÖLÇÜM]).
- Terrain sihri: `0xFF4AD1A6` = işaretli **-11873882**; baytları `a6 d1 4a ff` (`mab_sco_file.bt:168`; `SceneObj.html` `GROUND_PAINT_MAGIC -11873882`).
- `mab_sco_file.bt:48` yorumu "always version 4" der; gerçek veride v2/v3 de vardır → sürüm yorumu değil, dosyadan okunur.
- `examples/scene_new_j5/assets/scenes/j5_yard.sco` (347 B) **SCO değildir**, düz metin test verisidir ("UW SAL-D05 TEST DATA…"; `examples/scene_new_j5/README.md:11-14`). Ayrıştırıcı bunu "SCO değil" diye sınıflandırmalı; J-3 oyun denemesi öncesi gerçek dosyayla değiştirilmesi gerekir.

### 2.2 `mission_objects` — sahne nesneleri

Alanlar (`mab_sco_file.bt:53-111`; bağımsız ölçümle aynı bayt düzeni [ÖLÇÜM]):

| Göreli ofset | Boyut | Tür | Alan | Anlam / ölçülen davranış |
|---|---|---|---|---|
| +0 | 4 | `u32` | `type` | 0 = Prop (scene prop), 1 = Entry (entry point), 2 = Item (item kind), 3 = Unused, 4 = Plant (flora), 5 = Passage (`mab_sco_file.bt:57-65`; `SceneObj.html`). Tekil taramada tip 3 **hiç görülmedi**; sayılar: prop 174.379, entry 23.049, item 11.220, plant 193.800, passage 707 (toplam 403.155 nesne) [ÖLÇÜM] |
| +4 | 4 | `u32` | `id` | Türüne göre modül tablosundaki **sayısal dizin**: prop → `scene_props.txt`, item → `item_kinds1.txt`, plant → `flora_kinds.txt`; entry/passage'ta 0 (taramada entry 23.049, passage 707; ayrıca plant 11.416 ve item 95 nesnede 0 görüldü; prop'ta hiç 0 yok) [ÖLÇÜM]. Şablon yorumu `mab_sco_file.bt:67-69`; oyunun asıl kullandığı alan budur, tablo sırası değişince taşınmalıdır (`mab_sco_unpacked_reindex.py:334-351`) |
| +8 | 4 | `u32` | `unk` (şablon: "garbage") | **Opak sabit.** Swyter: `Site::save_site_objects()` → `Mission_object::write` tersine mühendisliğinde "uninitialized stack garbage" (`mab_sco_file.bt:71-90`). **[ÖLÇÜM]** Nesneli 2.601 dosyada (yineler dahil) bir dosyanın tüm nesneleri aynı değeri taşır (dosya içinde değişim 0 kez); tekil kümede 224 farklı değer (en sık `0x930f6c4`, `0x317f2c8`, `0x94fef94`, `0x317f2c0`, `0x930f6d4`). Şablondaki `Const_*` listesi anlamlı enum değil, gözlenmiş değerler listesidir; **anlam yüklenmemeli, baytı korunmalı** |
| +12 | 36 | `f32[9]` | `mtx_row_a/b/c` | Satır-öncelikli 3×3 katsayı matrisi (dönüş; ölçek ayrı alanda). 836.485 nesnede (yineler dahil) 0/1 determinant yok, sonsuz/NaN yok; satır normları örnekte 1,0 (saf dönüş), ölçek `scale`ten gelir [ÖLÇÜM] |
| +48 | 12 | `f32[3]` | `pos` | Çeviri x, y, z (z yukarı; `mab_sco_file.bt:96`, `..._raise_height.py:29-30`: yükseklik `pos[2]`) |
| +60 | 4+len | `rgltag` | `str` | `u32 uzunluk` + `len` bayt UTF-8; **NUL sonlandırıcı yok**; uzunluk 0 ise hiç bayt yok (`mab_sco_file.bt:27-40,98-102`; `mab_sco_unpack.py:10-16`) |
| +64+len | 4 | `u32` | `entry_no` → `variation_id` | Şablon: Edit Mode'daki "entry number" (`mab_sco_file.bt:104-106`); `SceneObj.html`: `variation_id`. Tip başına anlam değişir (bkz. aşağı) |
| +68+len | 4 | `u32` | `menu_item_no` → `variation_id_2` | Yalnız `version>=2`; `SceneObj.html` `if version>=2 read variation_id_2`; şablon: passage için menü öğesi (`mab_sco_file.bt:107`) |
| +72+len | 12 | `f32[3]` | `scale` | Yalnız `version>2`; v2'de yoktur ve (1,1,1) kabul edilir (`mab_sco_file.bt:109-110`; `mab_sco_unpack.py:61-64`; `SceneObj.html`) |

Nesne boyu: **v0 = 68 B** (tag yok, `pos[4]`, `entry_no`); **v2 = 72 + len B**; **v4 = 84 + len B**. Örnek: `scn_random_scene.sco` (v2, 1 nesne, `spr_inventory` len 13): 8 başlık + 4 sayım + 85 nesne = **97 B** ✓ [ÖLÇÜM].

**İsimler (`str`) ve case:** [ÖLÇÜM] Tekil kümede 379.399 tag var; **hepsi** tip 0/2/4'te (prop/item/plant), entry ve passage'ın tamamında boş (23.049 + 707). %5,2'si (19.587) büyük harf içerir (`spr_Village_fire_big` gibi); en uzun 55 karakter; ASCII dışı karakter 0. Yani isim karşılaştırmaları **büyük/küçük harfe duyarlıdır** (`mab_sco_unpacked_reindex.py:386` aynı tespiti yapar: `spr_CastleGate` ↔ `spr_castlegate` eşlemek gerekir). Tag bilgilendirici/insan okur içindir; motor nesneyi sayısal `id` ile bulur; yine de Studio'da "ad ↔ id tutarlılığı" doğrulayıcı bulgusu olmalıdır.

**Varyasyon / iki `u32` alan:** [ÖLÇÜM] Tekil kümede sıfır olmayan `entry_no`: entry 22.047, plant 76.408, prop 770, passage 342, item 3; sıfır olmayan `menu_item_no`: prop 901, passage 688, entry 302 (item/plant 0). Yani alanlar yalnız "entry/passage"ta kullanılmıyor (ör. bitkilerde varyant/rastgelelik verisi olabilir); tip başına motor yorumu bu araştırmada **oyunda doğrulanmadı** (`sahne.md:86,147` kit belgesine dayanır). Kural: **tipi ne olursa olsun iki alan da korunur**; yeni nesnede 0 varsayılan, tip değiştirilirse ikincil alanların anlamı değişebilir (`mab_sco_unpacked_reindex.py:387` uyarısı).

**Ölçek ve negatif ölçek:** [ÖLÇÜM] Tekil v4 dosyalarında 246.402 nesnede `scale != (1,1,1)` (963/1.020 dosya), 2.705 nesnede negatif bileşen var (376 dosya): ör. `[1, -1, 1]`, `[-1.246, 1.246, 1.246]`, `[-0.993, 1.226, 0.998]`. Sıfır bileşen hiç görülmedi. Negatif ölçek **gerçek mod verisinde vardır** (aynalama veri olarak kullanılmış); bunun editörde elle negatif ölçek vermenin oyunda güvenli davranışı yine de oyun deneyi ister (`sahne.md:148,189` çizgisinde kalır).

### 2.3 `ai_mesh` — yapay zekâ yürüyüş ağı (yalnız v4)

- **Varlık:** v4 dosyalarının **tamamında** (1.020/1.020 tekil) vardır; 344'ünde sayaçlar 0'dır (boş AI mesh: 150 iç mekân + 194 terrainlı dosya). `mab_sco_file.bt:115` "`head.version > 3 && !FEof()`"; `mab_sco_unpack.py:103-107` iç mekânda dosya nesnelerden sonra bitebilir notu.
- **Bölüm boyu:** `u32 section_size`; **kendi 4 baytlık alanından SONRAKİ bayt sayısıdır**: `bölüm_sonu = offset(section_size) + 4 + section_size`. 2.610/2.610 v4 dosyasında (yineler dahil) ve 1.020/1.020 tekil dosyada tam eşleşti [ÖLÇÜM]; `SceneObj.html` de `start_pos`ı boy alanını okuduktan sonra alıp `end_pos - start_pos == ai_mesh_size` der; `mab_sco_repack.py:51,236-239` aynı tanımla yazar.

| Alt bölüm | Düzen | Kanıt / ölçülen |
|---|---|---|
| `vertex_count` + köşeler | `u32 vc`; `vc × f32[3]` (x, y, yükseklik/z) | `mab_sco_file.bt:120-127`; `mab_sco_unpack.py:111-116`; tüm dosyalarda NaN/sonsuz yok [ÖLÇÜM] |
| `edge_count` + kenarlar | `u32 ec`; `ec × i32[5]`: `face_count, vtx_a, vtx_b, face_idx_r, face_idx_l` | `mab_sco_file.bt:129-137`; `mab_sco_unpack.py:118-122`. **[ÖLÇÜM]** tekil kümede `face_count`: **-1 → 794.381**, **1 → 102.384**, **2 → 768.335** kenar. `face_count == -1` olanların tamamı `(fr, fl) = (-1, -1)` (ör. `scn_castle_13_exterior.sco`'da 2.889 kenarın hepsi). `face_count == 1` olanların 79.389'unda `fl = -10000` (tek yüz göstergesi), 22.995'inde `fl` geçerli yüz indeksi. Şablondaki "either 1 or 2, -10000" yorumu eksiktir: gerçek veride **üçüncü bir `-1` kodlaması** vardır |
| `face_count` + yüzler | `u32 fc`; her yüz: `u32 k`, `k × u32` köşe indeksi, `k × u32` kenar indeksi, `u32 has_more`, `has_more != 0` ise ek `u32` | `mab_sco_file.bt:140-153`; `mab_sco_unpack.py:124-134`. **[ÖLÇÜM]** taranan v4 dosyalarında `k` yalnız **3 veya 4** (üçgen/dörtgen); `has_more` yalnız **0 veya 1**; 1 olduğunda ek int tüm örneklerde **0** (`((1,0): 1.147.597`). Köşe/kenar indekslerinin aralık dışı çıkması 0 kez. Şablon bu iki inti `has_more` + `ai_mesh_id` diye adlandırır (`:148-151`); `SceneObj.html` "unknown" der ve `has_more > 0` ise ikinciyi okur |

- **İç mekânlarda boş AI mesh tipiktir** (ör. `scn_tutorial_4.sco`: vc=ec=fc=0; bölüm yine 16 bayt yer kaplar: size+vc+ec+fc) [ÖLÇÜM]. "Boş" ile "bölüm yok" farklıdır; v4'te bölüm yokluğu geçerli değildir.
- **İki farklı kenar kodlaması** aynı biçimin geçerli varyantlarıdır: hesaplanmış komşuluk (`1/2`, tek yüzde `-10000`) ve "hesaplanmamış" (`-1, -1, -1`). Bu alanlar türetilebilir görünse de dosyadan dosyaya değiştiği ve dosya boyunu etkilediği için **yeniden hesaplanmamalı, ham korunmalıdır** (§3.2'de repack kanıtı).

### 2.4 `ground_paint` (terrain) — isteğe bağlı zemin katmanları

- **Konum:** v4'te AI mesh'ten hemen sonra; v2'de nesnelerden hemen sonra (AI mesh yok). Dosya bittiyse bölüm yoktur (iç mekân). 749 tekil dosyada (746 v4 + 3 v2) vardır; hepsinde bölüm dosya sonuna kadar tüketir, kuyruk baytı yoktur [ÖLÇÜM].
- **Başlık:** `magic u32` `0xFF4AD1A6`; `section_size u32` (= kendi 4 baytından sonraki bayt sayısı; `bölüm_sonu = offset(size) + 4 + size`; 1.747/1.747 dosyada ve 749/749 tekilde tam eşleşti [ÖLÇÜM]); `num_layers u32`; `size_x u32`; `size_y u32` (genişlik, yükseklik). `SceneObj.html` aynı `start_pos` hesabını `GROUND_PAINT_MAGIC` için yapar.
- **Katman kaydı** (`num_layers` kez, sırayla):
  - `ground_spec_no` `i32`; `rgltag isim` (uzunluk + bayt); `enabled` `u32` (gözlenen yalnız 0/1).
  - `enabled != 0` ise `size_x * size_y` hücre tamamlanana dek **RLE bloğu** tekrarlanır (`mab_sco_file.bt:203-233`; `mab_sco_unpack.py:220-249`; `mab_sco_repack.py:402-479`):
    ```text
    [rle: u32 = boş hücre sayısı]
    kalan > 0 ise: [elem_count: u32] + elem_count × hücre
    ```
    `elem_count == 0` gözlenen durumda kalanı azaltmaz; taramada tüm etkin katmanların boş + dolu toplamı tam `w*h` idi (kalan 0) [ÖLÇÜM]. `rle` = "boş/zero" hücreleri atlar; "boş" değerin katmana göre anlamı sonradan çıkarılır (`mab_sco_unpack.py:226-230`: elevation/paint'te 0, renkte beyaz `0xFFFFFF`; not: bu dönüşüm tahmindir, ham bayt korunmalıdır).
- **Hücre kodlaması `ground_spec_no`'ya göre** (şablon `:182-197,224-226`; sökücü `:241-246`; gözlenen tüm indeksler aşağıdaki tablodadır):

| `ground_spec_no` | İsim (gözlenen) | Hücre türü | Gözlenen değer [ÖLÇÜM] |
|---|---|---|---|
| 0 | `gray_stone` | `u8` | 0..255 (tam aralık) |
| 1 | `brown_stone` | `u8` | aynı |
| 2 | `turf` | `u8` | aynı |
| 3 | `steppe` | `u8` | aynı |
| 4 | `snow` | `u8` | aynı |
| 5 | `earth` | `u8` | aynı |
| 6 | `desert` | `u8` | aynı (bazı dosyalarda katman hiç yok) |
| 7 | `forest` | `u8` | aynı |
| 8 | `pebbles` | `u8` | aynı |
| 9 | `village` | `u8` | aynı |
| 10 | `path` | `u8` | aynı (bazı dosyalarda katman hiç yok) |
| **-7793** | `ground_elevation` | `f32` (metre, işaretli) | -306,111 … 471,664; NaN/sonsuz 0 |
| **-12565** | `ground_leveling` (renk/tint) | `u32` **little-endian** (RGBA/RGB paketli) | 0x00000000 … 0xFFFFFFFE; değerlerin çoğu `0x00RRGGBB` görünümünde (üst bayt 0), bazı dosyalarda üst bayt sıfır değil (ör. `0xFF9F9C9C`, `0x04C9C7C7`) |

- **Katman listesi değişkendir; sayaç kadar okunur, indekse göre anahtarlanır.** [ÖLÇÜM] Tekil terrainli dosyalarda gözlenen katman dizileri:
  - 13 katman (0..10 + -7793 + -12565): **643** dosya;
  - 12 katman, `desert` (6) yok: **96** dosya;
  - 12 katman, `path` (10) yok: **7** dosya;
  - **0 katman** (`num_layers=0`, `w=h=109`, bölüm toplam 20 bayt, `size=12`): **3** dosya (`scn_horse_ground.sco`, `scn_tutorial_4.sco` iki kopya) — başlık yine de yazılmıştır.
  İsimler gözlenen her kayıtta indeksle tutarlıdır; ancak `mab_sco_repack.py:396` "oyun yalnız katman ID'sine bakar, isim kullanılmaz" der → isim bilgilendirici kabul edilip **ham korunmalı**, indeksten türetilmiş varsayılmamalıdır.
- **Bilinmeyen indeks riski:** Şablon ve `mab_sco_unpack.py` yalnız iki negatif sabiti 4 baytlık sayar, diğer her indeksi 1 baytlık okur (`mab_sco_file.bt:224-226`; `unpack:241-246`); `SceneObj.html` ise `ground_spec_no < 0` olan her katmanı `float` okur. Yani **yeni/bilinmeyen negatif bir katman indeksinde iki kaynak çelişir** → tanınmayan indeksli terrain ya ham/opak saklanmalı ya da düzenleme reddedilmelidir; tahminle okunmaz.
- **Renk katmanı notu:** `SceneObj.html` renk katmanını `float` sanır (boş `-1.0`); gerçek veride hücreler 4 baytlık **paketli renk tamsayısıdır** (ör. `0x00FCFCFC`, `0x00E9E8E8`) ve `mab_sco_file.bt:225` / `mab_sco_unpack.py:243-244` bunu `<I` (`rglcolor`) okur. Bu çelişkide ölçüm + mab-tools esas alınmalı, ham 4 bayt korunmalıdır; kanal sırası/üst baytın motor anlamı bu araştırmada **doğrulanmadı**.

### 2.5 Sonlanma ve bütünlük kuralları (özet)

1. v0: yalnız nesneler; dosya 4 + n×68 bayt.
2. v2: nesneler → (EOF) veya terrain bölümü → EOF. Taramada 2 terainsiz + 3 terrainlı; hepsi tam bitti [ÖLÇÜM].
3. v3: nesneler → EOF (tek örnek). v3'te AI/terrain görülmedi; `mab_sco_unpack.py:105` v3'te AI okumaz ama artık bayt varsa terrain okuyacak şekilde yazılmıştır → olası v3+terrain bu araçla okunur, ancak **gerçek örnek yok, [DOĞRULANAMADI]**.
4. v4: nesneler → AI mesh (zorunlu, boş olabilir) → (isteğe bağlı terrain) → EOF. Dokunulmamış hiçbir dosyada artık/kuyruk baytı yok; bölüm boyları tüm örneklerde tutarlı [ÖLÇÜM].
5. Ayrıştırıcı güvenlik sınırları: `object_count`, `vc/ec/fc`, `k`, `num_layers`, `w*h`, `rle`, `elem_count` değerleri dosya boyuna karşı denetlenmeli (bozuk/kesik dosyada dev ayırma yapılmamalı); `rle + elem_count` toplamı `w*h`'yi aşmamalı; bölüm boyu eşleşmezse düzenleme kapalı teşhis verilmeli.

---

## 3. Okuma-yazma riskleri ve kanıtlar

### 3.1 Risk tablosu

| Risk | Kanıt | Studio/derleyici için zorunlu önlem |
|---|---|---|
| **Sessiz sürüm yükseltme / eski biçim** | Oracle v2/3/4 kabul eder (`mab_sco_unpack.py:35-36`), magic'siz v0'ı reddeder (`:35`); repack **daima v4 yazar** (`mab_sco_repack.py:92-93`). [ÖLÇÜM] `scn_salt_mine.sco` (v2, 6.928 B) repack sonrası v4 7.706 B. Gerçek veride 5 v2 + 1 v3 + 1 v0 tekil dosya var | Sihir/sürüm dosyadan okunur. **v2–v4 kendi yazıcımızda sürüm korunarak** yazılır; v0 salt-okunur + "Edit Mode'da açıp yeniden kaydet" yönlendirmesi. v4'e yükseltme yalnız açık kullanıcı onayı + yedek + oyun testiyle; otomatik asla |
| **`unk` (garbage) alanı** | `mab_sco_file.bt:71-90` "uninitialized stack garbage"; [ÖLÇÜM] 2.601 dosyada dosya içi tek değer (değişim 0), 224 farklı değer; repack yeni/eksik değerde `0x1337` uydurur ve yalnız ilk nesnenin değerini yayar (`mab_sco_repack.py:115-125`) | Anlam yüklenmez, 0'a çekilmez, sabit uydurulmaz; **dosyanın kendi değeri baytıyla korunur**; repack çıktısı bu yüzden sentetik dosyada bayt-aynı beklenemez |
| **AI mesh komşuluk/`has_more` kaybı** | İki geçerli kodlama (§2.3). Repack kenarları OBJ yüzlerinden sıfırdan üretir (`mab_sco_repack.py:170-227`), `-1` kodlamasını düşürür, `face_count`ı `1/2` yazar, `has_more`u daima 0 yazar (`:234`), `ai_mesh_id`yi hiç yazmaz. [ÖLÇÜM] §3.2 tablosu: `scn_castle_1_interior.sco` aynı boyda (6.628 B) ama 4.472'de farklı; `scn_castle_13_exterior.sco` 174.361 → 169.029 B, ilk fark nesne sonu (38.502) | AI mesh'e dokunulmadıysa **bölümün ham baytları** aynen kopyalanır. Yalnız köşe taşıma gibi işlemlerde bile orijinal kenar/yüz kodlaması korunur; topoloji değişikliği ayrı "kirli AI" yolu + oyun testi ister |
| **Terrain RLE yeniden kodlama + renk endianı** | Repack her katmanı görüntüden sıfırdan RLE'ler (`mab_sco_repack.py:385-479`) → segmentasyon/size değişir. **Renk katmanı hatası:** sökücü `ground_leveling` hücrelerini `<I` okur (`unpack:243-244`), repack `>` (big-endian) yazar (`repack:472-473`); ayrıca PPM'den paketleme kaydırması (`r,g,b → r<<8 \| g<<16 \| b<<24`, `:342`) sökücünün kanal çıkarımıyla (`>>16, >>8, &0xFF`, `unpack:291`) uyuşmaz. (Kod okumasıyla kesin; bu belgede bayt karşılaştırmalı ayrı test yapılmadı) | Terrain'e dokunulmadıysa **ham bayt**; yalnız kirli katman yeniden kodlanır. Renk katmanı için repack **altın oracle olarak kullanılmaz**; kendi kodekimiz yazılıp oyunda doğrulanır. 0 katmanlı başlık (`num_layers=0`) korunur |
| **0 katmanlı terrain kaybı** | `mab_sco_repack.py:365-374`: hiç katman görüntüsü yoksa `exit(0)` ile terrain bölümü hiç yazılmaz. [ÖLÇÜM] `scn_tutorial_4.sco` 17.496 → 17.476 B (20 baytlık boş terrain başlığı düştü) | `num_layers=0` geçerli bir durumdur; başlık (sihir, boy, 0, w, h) korunur |
| **Yuvarlama / metin ara biçim** | `ai_mesh.obj` float'ları metne `repr` ile yazılır (`unpack:173-186`); terrain PFM/PPM dönüşümü satır sırası çevirir (`unpack:252-312`, `repack:331-357`); matris float32'dir | Studio içinde ara metin biçimi (OBJ/JSON/PPM) **kaynak doğrulukta değildir**; kalıcı veri ham bayt + float32 alanlar olarak bellekte tutulur. Sayısal giriş → 3×3 dönüş matrisi (satırlar birim uzunluk) + ayrı `scale`; rastgele döndürmede tohum saklanır |
| **Yanlış hedefe yazma / derleyici çatışması** | Derleyici `assets/scenes/<id>.sco` → staging `SceneObj/scn_<id>.sco` kopyalar; hedefte farklı bayt varsa hata verir, üzerine yazmaz; yazma `create_new` + `sync_all`, hata olursa siler (`core_build_scenes.rs:170-240,199-212,266-278`; çağrı `core_build.rs:2920-2932`). Oyun içi Edit Mode ise doğrudan modülün `SceneObj` klasörüne yazar (`sahne.md:84,185`) | Studio **yalnız proje kaynağına** (`assets/scenes/<id>.sco`) yazar; staging `SceneObj`, Native, `Module_system 1.171/`, `kit-meta` asla. Yazım: aynı klasörde geçici dosya + `sync_all` + atomik ad değiştirme; önce dönen yedek (zaman damgalı, son N adet); açılışta sha256/mtime kaydı, dış değişiklikte çakışma penceresi (varsayılan üzerine yazmamak). Edit Mode köprüsü değişen dosyayı "içe al / yoksay" diye sormalı |
| **Anlamsal bozulma / kırık referanslar** | Motor prop/item/plant'ı sayısal `id` ile bulur (`mab_sco_unpacked_reindex.py:334-351`); isimler büyük/küçük harf duyarlı (19.587 tag büyük harfli [ÖLÇÜM]); tür uyuşmazlığı ve eksik prop reindex kurallarıyla yakalanır (`:200-249`); `id=0` entry/passage/plant/item'da görülür [ÖLÇÜM] | Kaydetmeden önce/sonra doğrulayıcı: dosyayı yeniden ayrıştırma, bölüm boyları, `w*h` hücre toplamı, AI mesh indeks sınırları + non-manifold/çözülmüş parça, tanımlı ID türü (kit/atlas + proje) ve ad–id eşleşmesi, aynı ada farklı büyük/küçük harf uyarısı. Bulgular Studio Sorunlar diliyle nesne/katmana bağlanır |
| **Örnek/metin stub karışıklığı** | `examples/scene_new_j5/assets/scenes/j5_yard.sco` düz metin (`README.md:11-14`) | Ayrıştırıcı "SCO değil (sihir yok, metin)" der; derleyici bayt kopyalamaya devam eder (J-K2, `core_build_scenes.rs:36-38`); boş/geçersiz SCO'yu sessizce kabul etmez |
| **Lisans/köken** | mab-tools Unlicense (`LICENSE:1-24`; clone `eca28d9`); ScoTools MIT (README); `SceneObj.html` Public Domain; OpenBRF/Blender GPL, UnityMBToolset/BladeEd/Mud Wizard lisanssız/kapalı (`repolar/mab-tools.md:27-29,51`; `sahne.md:99-102`) | Kod yalnız Unlicense mab-tools'tan atıfla uyarlanabilir veya sıfırdan yazılır; GPL/kapalıdan yalnız davranış biçim bilgisi. Bu belgede kod kopyalanmadı; kod uyarlanırsa `THIRD_PARTY_NOTICES.md` + dosya başı bildirimi |

### 3.2 Oracle koşusu: `mab_sco_unpack.py` + `mab_sco_repack.py` gerçek dosyalarda [ÖLÇÜM]

Komutlar klondaki script'lerle, çıktı geçici klasöre (`…/Temp/opencode/sco_rt/`) verilerek koşturuldu; kaynak dosyalar salt-okur kaldı.
Her iki araç da 6 dosyada `rc=0` ile bitti; sonuç karşılaştırması:

| Dosya (kaynak) | Kaynak boy / sürüm | Sökülen bölümler | Repack boyu | Bayt bayt aynı? | İlk fark / neden |
|---|---|---|---|---|---|
| `tldmod/_wb/SceneObj/scn_tutorial_1.sco` | 2.295 B / v4 | 22 nesne; AI 4 köşe, 4 kenar, 1 yüz; terrain yok | 2.295 B | **Evet** | — (bu dosyada kenar komşuluğu/`has_more` repack'in ürettiğiyle çakışıyor) |
| `Light&Darkness…/SceneObj/scn_castle_1_interior.sco` | 6.628 B / v4 | 44 nesne; AI 35/60/26; terrain yok | 6.628 B | Hayır | Ofset 4.472: nesneler birebir aynı; AI kenar sırası/komşuluğu ve yüzlerin kenar listeleri farklı (boy aynı) |
| `…/scn_castle_13_exterior.sco` | 174.361 B / v4 | 408 nesne; AI 1541/2889/1333; terrain 97×96, 13 katman | 169.029 B (−5.332) | Hayır | Ofset 38.502 = nesne sonu/AI başı. Kaynakta 2.889 kenarın hepsi `face_count=-1, fr=fl=-1`, yüzlerde `has_more=1, ek=0`; repack kenarları `1/2` (497/2.392) yeniden üretti, `has_more=0` yazdı. Terrain koşu sayıları aynı uzunlukta (renk katmanı değerleri kod hatası nedeniyle güvenilmez, §3.1) |
| `…/scn_castle_12_exterior.sco` | 208.936 B / v4 | 515 nesne; AI 1716/3155/1429; terrain 97×96, 13 katman (renk etkin) | 203.220 B | Hayır | İlk fark 48.631 (nesne sonu); aynı AI yeniden üretimi |
| `…/scn_castle_10_exterior.sco` | 443.272 B / v4 | 279 nesne; AI 3203/8680/5476; terrain 75×74, 13 katman | 421.368 B | Hayır | İlk fark 26.074 (nesne sonu); aynı AI yeniden üretimi (bu dosyada negatif ölçekli nesne de var, nesneler korundu) |
| `…/scn_salt_mine.sco` | 6.928 B / **v2** | 62 nesne; AI yok; terrain 76×76, 12 katman | 7.706 B (+778) | Hayır | İlk fark 4 = sürüm (2→4); terrain/size farkı RLE ve v4 yapısından |
| `tldmod/_wb/SceneObj/scn_tutorial_4.sco` | 17.496 B / v4 | 185 nesne; AI boş (0/0/0); terrain 109×109, **0 katman** | 17.476 B (−20) | Hayır | İlk fark 17.476 (EOF): 20 baytlık boş terrain başlığı hiç yazılmadı |

**Çıkarım:** `mab_sco_unpack.py` gerçek dosyaları okumada güvenilir bir **şema/okuma referansıdır**; `mab_sco_repack.py` ise **kayıpsız yazıcı değildir** (bölümleri `-ai keep -te keep` gibi donor'dan ham kopyalamak dışında). `repolar/mab-tools.md:49`'daki "düzenlenmemiş SCO bayt bayt aynı döner iddiası kanıtlanmadan kesin sayılmaz" uyarısı **doğrulandı: 6 dosyanın 5'inde aynı dönmüyor.** Kendi yazıcımız için öneri:
- Model: dosya = ham başlık/sürüm + `mission_objects` (alan değerleri + orijinal kayıt baytı) + `ai_mesh` (**ham bayt** + çözülmüş görünüm) + `terrain` (**katman başına ham RLE baytı** + çözülmüş hücre matrisi) ; her bölümde `dirty` bayrağı.
- Yazma: dokunulmayan bölüm **orijinal baytlarıyla** kopyalanır; yalnız `dirty` bölüm yeniden kodlanır (terrain'de yalnız `dirty` katman; AI'da topoloji değişmediyse komşuluk/`has_more` alanları orijinalinden korunur).
- Testler: (a) tüm gerçek v2–v4 dosyalarında `parse → write` **bayt bayt aynı**; (b) tek alan değişince yalnız hedef bölüm değişir, diğer bölümler bayt aynı; (c) v0/bozuk/kesik dosya reddi + teşhis; (d) RLE kodeki kendi içinde çöz→kodla bayt aynı testi; (e) mab-tools **unpack** çıktısıyla okuma çapraz doğrulaması (repack ile bayt eşitliği beklenmez; bilinen farklar bu tabloda); (f) oyun denemeleri `docs/CHECKUP.md` kuyruğuna (bu görev CHECKUP'a yazamaz, öneri §6).

---

## 4. Bizde mevcut durum (var / yarım / yok)

> Anlık görüntü: 2026-12-19, `HEAD 2ef039fb` + başka ajanların çalışma ağacı değişiklikleri. Yalnız bu araştırmada okunan satırlar; `sahne.md` §3 ile uyumlu.

| Alan | Durum | Kanıt (dosya:satır) | Not |
|---|---|---|---|
| UW dili/kayıt şeması `scene` | **Var** | `kit-meta/records/scenes.toml:5-63` (`table="scenes"`, alanlar `scene_flags`, `mesh_name`, `body_name`, `min_position`, `max_position`, `water_level`, `terrain_code`, `passages`, `chest_troops`, opsiyonel `field_11`); `examples/scene_new_j5/features/yard.uw:5-7` | Kayıt yarısı; `terrain_code` metindir, SCO içeriği değil |
| UW dili/kayıt şeması `scene_prop` + tetikler | **Var** | `kit-meta/records/scene_props.toml:5-33`; `core_build.rs:37-38` (`SCENE_PROP_TRIGGERS_FIELD = 4`), `:2035-2036` (`override` → `patch_record_entry`), `:2151-2164` (`on scene_prop.*` → `AppendTriggers`) | Kayıt/olay yarısı; `.sco` yerleşimi değil |
| Derleyicinin `.sco` işlemesi | **Yarım: yalnız bayt kopyası** | `core_build_scenes.rs:1-41` (özellikle `:36-38` "never parses a `.sco`, never writes one"); `:50-75` (`assets/scenes/<id>.sco` → `SceneObj/scn_<id>.sco`); `:81-106` id kuralı; `:170-240` `copy_scene_files` (hedef farklıysa hata `:199-212`); `:266-278` `write_new_scene` (`create_new` + `sync_all`); `:282-289` `apply_scenes`; çağrı `core_build.rs:2920-2932` | Kaynak yoksa hata; referanssız `.sco` kopyalanmaz, `unused` uyarısı (`:242-261`). `sf_generate` istisnası yok (oyun kanıtı bekleyen K maddesi `:23-27`) |
| `.sco` **okuyucu** (sihir/sürüm/nesne/AI/terrain) | **Yok** | `rg` ile `crates/`, `studio/src-tauri/src`, `studio/src` içinde SCO sihri/ayrıştırıcısı yok; `core_build_scenes.rs:36-38`; `crates/uw_studio/src/brf.rs` yalnız BRF | Ne sürüm ne nesne sayısı okunur |
| `.sco` **yazıcı** / güvenli kayıt / yedek | **Yok** | Aynı; `sahne.md:155,185-189` (E2 "Yok") | Bu görevin §3.2 tablosu: oracle repack kayıpsız değil; kendi yazıcı gerekir |
| Studio `Sahne / Prop` paneli | **Yarım (yalnız kayıt tanımı + dosya adı)** | `studio/src/panels/sceneprop/index.tsx:1-2,55-81` (kayıtlar + `listFiles`), `:70-75` `.sco` filtresi, `:207-243` `.sco` sekmesi yalnız "Dosya \| Yol" tablosu; `:344-350` "Tabloda Düzenle" bağlam aktarmaz; kayıt detayı düz tablo `:316-404`; panel kaydı `studio/src/lib/panels.ts:192-201` (bu okumada), menü `TitleBar.tsx:398`, komut paleti `lib/domains.ts:43` | `.sco` satırları tıklanamaz; sürüm/nesne sayısı/3B görünüm yok. `index.tsx:211-213` kendisi ".sco ikili dosyalardır" der |
| Tauri sahne komutları (`scene_read`, `sco_parse`, `scene_save`, …) | **Yok** | `studio/src-tauri/src/lib.rs:55-` `generate_handler!` listesinde sahne/SCO komutu yok; `rg` yalnız kayıt düzeyi `workspace_tools.rs:1499,1622-1625,1759` (`scene_prop` tablo adı) | `table_save_record_fields` (`lib.rs:99`) kayıt alanı yazar, `.sco` değil |
| Gerçek SCO örneği (proje/örnek) | **Yok (stub)** | `examples/scene_new_j5/README.md:11-14`; dosya içeriği düz metin ("UW SAL-D05 TEST DATA…") | Derleyici bayt kopyalıyor; gerçek oyun dosyası yalnız `tldmod`/`Light&Darkness` gibi klonlarda (salt okunur referans) |
| Studio 3B önizleme altyapısı | **Yarım (BRF var, SCO bağlantısı yok)** | `sahne.md:133` (Three.js `MapTerrain3D.tsx`, `BrfMeshScene.tsx`, `uw_studio/src/brf.rs` salt-okur); bu incelemede değişmedi | Prop mesh'leri için BRF tarafı ayrı iş (S20–S22) |

**Özet:** Kayıt yarısı (dil + derleyici + panel listesi) var; **dosya yarısında okuma da yazma da yoktur**; denetimdeki "Sahne / Prop" paneli hâlâ `.sco` adlarını listeler.

---

## 5. Karar önerisi: Studio kendi mi düzenlemeli, oyun içi Edit Mode mu sarmalanmalı?

### 5.1 Seçenekler (artı / eksi)

| Ölçüt | A) Yalnız Edit Mode'u sarmala | B) Yalnız Studio tam 3B SCO editörü | **C) Hibrit: Studio birincil + Edit Mode oyun içi doğrulama/köprü** |
|---|---|---|---|
| Yetenek kapsamı | Edit Mode'un 6 sekmesi (`sahne.md:64-84`), ama undo yok, yalnız çıkarken kayıt, filtre kutusu yok, motor UI'ına bağlı (`sahne.md:84,167,176`) | 11 ölçü maddesi + filtreli listeler, undo/redo, toplu işlem, otomatik taslak | Studio yetenekleri + motorun kendi doğruluğu |
| Veri kaybı riski | **Yüksek:** çökme/yanlış çıkışta oturum gider; geri alma yok (`sahne.md:168`) | **Kontrollü ama ciddi:** yazıcı hatası dosyayı bozar (§3.2 oracle'ın 5/6 başarısızlığı bunun somut kanıtı); ham bölüm koruma + yedek + altın test şart | En düşük: Studio atomik/yedekli yazar; Edit Mode'un yazdığı izlenip içe alınır |
| Hız / konfor | Oyun açılışı + sahne yükleme ağır; pencere odak sorunları (`sahne.md:169`) | Oyun açmadan anında; büyük sahnede filtre; kısayol; geri alma | Aynı |
| Motor doğruluğu (ışık, su, AI, hava) | Tek gerçek kaynak | WebGL önizleme motorla birebir olmayabilir; nihai kanıt oyun (`AGENTS.md` Kural 5) | Studio önizler, Edit Mode oyun içi kanıt verir |
| Biçim/sürüm riski | Yok: dosyayı motor yazar | **Var ve ölçüldü:** v0/v2/v3/v4, magic'siz biçim, iki AI komşuluk kodlaması, `unk`, 0 katmanlı terrain, renk katmanı endian tuzağı (§2–§3) | Studio'da dikkatli okuma/yazma + eski dosyaları Edit Mode'da yeniden kaydettirme köprüsü |
| Toplu işlem / otomasyon / doğrulama | Yok | Var: toplu taşıma, `raise_height`, reindex, prefab, CI doğrulayıcı | Studio'da var |
| Geliştirme maliyeti | Çok düşük | Orta-yüksek; biçim artık belgeli, Unlicense oracle okuma için var; **asıl emek kayıpsız yazıcı + altın testler + 3B/UI** (`repolar/mab-tools.md:42`: SCO çekirdeği 4–6 gün + UI ayrı) | B maliyeti + küçük köprü |
| Hukuki | — | Unlicense mab-tools şemasıyla temiz; GPL/kapalıdan kod alınmaz | Aynı |

### 5.2 Hüküm ve gerekçe

**Öneri: C — Hibrit, Studio birincil.** Bu, `docs/bilgi/studio_denetim/sahne.md:176` hükmüyle **aynı yöndedir**; bu araştırma iki ek gerekçe ve bir sınır ekler:

1. **Neden tek başına Edit Mode yetmez:** Edit Mode'un undo/yedek/filtre/otomatik kayıt sunmadığı ve yalnız çıkışta kaydettiği (`sahne.md:84,168-176`; bu araştırmada Edit Mode sayfaları yeniden açılmadı, `sahne.md` §2.1'e dayanır) maksimum kapsam ölçüsüyle (`KARARNAMELER.md:357-358`) çelişir. Ayrıca Edit Mode'a bağlı bir panel, `.sco` biçimini hiç tanımadan salt liste kalır.
2. **Neden Studio mümkün:** Biçim bu belgede alan alan çıkarıldı; 1.028 tekil gerçek dosyanın tamamı (v0 hariç v2–v4) kayıpsız ayrıştırıldı; Unlicense `mab-tools` okuma için şema/oracle verir. Bağımsız oyun dışı editörlerin varlığı (Mud Wizard, UnityMBToolset, BladeEd, ScoTools; `sahne.md:93-97`) de oyun dışı yazmanın mümkün olduğunu gösterir (bu araçların kodu lisans gereği kullanılmaz).
3. **Sınır — yazıcı hemen açılmamalı:** `mab_sco_repack.py` kayıpsız değil (§3.2); naif bir port sessiz veri kaybı üretir. Bu yüzden Studio'nun `.sco` yolu aşamalı olmalıdır:
   - **Aşama 1 (düşük risk, yüksek değer):** "Oyunda Dene (Edit Mode)" köprüsü (mevcut Oyna paneli `launch_exe` + `Ctrl+E` yönlendirmesi) **ve** salt-okur SCO inceleme/teşhis: sürüm tanıma (v0/v2/v3/v4/"SCO değil"), bölümler, nesne listesi (tür/ad/id/varyasyon/konum/ölçek), AI mesh özeti, terrain katman/size özeti, kayıt eşleşmesi ve doğrulama bulguları. Bu aşama hiçbir bayt yazmaz; v0/bozuk dosyada yalnız teşhis + "Edit Mode'da açıp yeniden kaydet" der.
   - **Aşama 2 (güvenli yazıcı):** Ham bölüm korumalı Rust çekirdeği (§3.2 önerisi) + atomik yazım + dönen yedek + çakışma tespiti + altın testler; önce yalnız nesne düzenleme (taşı/döndür/ölçekle/ekle/sil/kopyala, varyasyon), AI mesh ve terrain ham korunur.
   - **Aşama 3:** AI mesh düzenleme + zemin yükseklik/doku/renk fırçaları (kendi RLE kodeki ve doğrulayıcısıyla), her yeni yazma yolu için tek adımlık oyun deneyi.
   - Eski/örnek (v0, v2, v3) dosyalar için "Edit Mode'da açıp yeniden kaydet" yönlendirmesi Studio içinden verilir; otomatik yükseltme yapılmaz. Bu sıra, `ozet_studio_varlik.md:155`'in aktardığı "v1 kapsamı dışı `.sco` yazıcı" notuyla da çatışmaz; v1 öncesi değerli olan aşama 1'dir.

---

## 6. Açık kalanlar ve oyunda denenecekler

**Açık kalanlar (bu araştırmada kanıtlanamayanlar):**
- Resmî Native Warband `.sco`'ları incelenemedi (çalışma alanında oyun kurulumu/Native `SceneObj` yok; örnekler mod dosyalarıdır). İstatistikler 1.028 tekil mod dosyasına aittir.
- **v0:** tek örnek `scn_conversation_scene.sco` (32 entry point); prop/item/plant/passage içeren v0 dosyası yok → diğer tiplerde kayıt düzeni **[DOĞRULANAMADI]**.
- **v3:** yalnız 1 dosya (nesneler + EOF); v3'te AI/terrain varlığı **[DOĞRULANAMADI]**.
- `unk` alanının motor tarafından okunup okunmadığı (görmezden geliniyor mu?) ve sentetik değerin (0 / dosya sabiti) güvenli olup olmadığı bilinmiyor.
- AI mesh `face_count = -1` kodlamasının motor anlamı, `has_more=1` yanındaki `ai_mesh_id` alanının 0 dışındaki değerleri (taramada hep 0) ve yüzlerin neden bazen `has_more=1` bazen 0 yazıldığı motor düzeyinde açıklanamadı.
- `ground_leveling` (renk) hücrelerinin kanal/alfa bit düzeni ve üst baytı sıfır olmayan değerlerin motor yorumu belirsiz; `mab_sco_repack.py` bu katmanda hatalı (kod okuması), doğru yazım oyunda kanıtlanmalı.
- Tanınmayan negatif `ground_spec_no`'da hücre boyu kaynaklar arasında çelişkili (şablon/sökücü: 1 bayt; `SceneObj.html`: float) → desteklenen küme dışına çıkılmadı.
- Negatif `scale`'in oyunda aynalama olarak nasıl davrandığı (gerçek veride 2.705 örnek var; editörle elle üretim güvenliği) ve `scale` bileşeni 0'a yaklaşınca oluşan sorunlar (`sahne.md:148`) oyun deneyi ister.
- `sf_generate` / `random_scene` sahnelerinin `.sco` gerektirip gerektirmediği (derleyicinin istisnasız kuralı; `core_build_scenes.rs:23-27`) hâlâ J-3 oyun kanıtı bekliyor.

**Önerilen oyun denemeleri (bu görevde yapılmadı; `docs/CHECKUP.md`'ye eklenmesi önerilir — bu belge görev gereği başka dosyaya yazmadı):**
1. **Gerçek SCO ile J-3:** `examples/scene_new_j5` stub'ı yerine Edit Mode'dan kaydedilmiş gerçek v4 `.sco` konunca derleme + özel haritadan menüyle giriş; nesnelerin/konumların göründüğü doğrulanır (derleyici yalnız kopyalıyor).
2. **Eski dosya köprüsü:** v0 (`scn_conversation_scene.sco` kopyası) ya da v2 dosyayı modül `SceneObj`'sine koyup Edit Mode'da açıp kaydetmek → oyunun onu hangi sürüme yükselttiği ve sonrasında okunabilirliği (v0/v2 için tek oyun kanıtı).
3. **`unk` / `has_more` / `fc=-1`:** aynı sahnenin (ör. `scn_castle_1_interior.sco` kopyası) ilk nesnesinin `unk` alanını 0 yapılmış kopyası ve kenar komşuluğu korunmuş vs yeniden üretilmiş kopyası oyunda açılıyor mu (sessiz bozulma var mı).
4. **Negatif ölçek:** mevcut `[1,-1,1]` ölçekli bir nesnenin kopyasında ölçeği (1,1,1) yapıp aynalamanın kaybolduğunu görmek; tersine Studio'nun yazacağı negatif ölçeğin oyunda aynalama olarak doğrulanması.
5. **Renk katmanı:** `ground_leveling` etkin bir sahnenin (ör. `scn_castle_13_exterior.sco` kopyası) renk hücrelerini kendi yazıcımızla yeniden paketleyip oyunda renklerin aynı kaldığını görmek (endian/kanal doğrulaması); `mab-tools` repack çıktısı bu testte **beklenen bozuk** kontrol olarak kullanılabilir.
6. **0 katmanlı terrain / boş AI mesh:** `scn_tutorial_4.sco` kopyasının 20 baytlık boş terrain başlığı korunarak ve korunmadan açılıp açılmadığı (başlığın gerekli olup olmadığı; Studio yine de korumalı).

---

## 7. Kaynakça

**mab-tools klonu (`_yerel/acikkaynakarastirma/repolar/mab-tools/`, HEAD `eca28d9`, Unlicense):**
- `mab_sco_file.bt:1-12,27-49,53-111,115-162,166-235` (başlık, rgltag, nesne, AI mesh, terrain/RLE, sabit enumları, yorumlar).
- `mab_sco_file_old.bt:13-45` (magic'siz eski 68 baytlık kayıt).
- `mab_sco_unpack.py:10-16,31-41,46-87,103-134,170-186,188-202,210-249,251-314` (okuma, sürüm, JSON/OBJ/PFM/PPM/PGM).
- `mab_sco_repack.py:20-66,71-93,115-135,170-241,244-247,252-268,270-374,376-484,498-507` (yazma, donor/keep, RLE, boy güncelleme; satır 342/472-473 hata kanıtı).
- `mab_sco_unpacked_reindex.py:200-249,334-351,386-387`; `mab_sco_unpacked_raise_height.py:29-30,73,154-156`; `LICENSE:1-24`; `README.md:2-37`.
- `docs/acikkaynakarastirma/repolar/mab-tools.md:6,9-10,16-23,27-29,42,47-50,55` (lisans, boyut, maliyet, risk).

**Web (erişim 2026-12-19):**
- <https://mbmodwiki.github.io/SceneObj.html> — `SCO_MAGIC -717`, `GROUND_PAINT_MAGIC -11873882`, `GROUND_PAINT_ELEVATION_MAGIC -7793`, `GROUND_PAINT_COLOR_MAGIC -12565`; magic'siz dosyada `version=0`, ilk int nesne sayısı; C ayrıştırıcı; Public Domain.
- <https://github.com/cuellius/ScoTools> — MIT, `ScoPng`/`PngSco`/`PsdToPng`/`ScoToObj`, Swyter'ın işine dayanır (davranış referansı).
- <https://github.com/Swyter/mab-tools> — Unlicense depo (klon ile aynı).

**Bu depodaki belgeler/kod (bu incelemede okunanlar):**
- `docs/bilgi/studio_denetim/sahne.md:11-34,46-102,106-157,161-191,193-407` (hüküm, Edit Mode, riskler, tasarım; bu belgenin karar hükmü `:176` ile uyumlu).
- `docs/bilgi/studio_denetim/genel_yapi.md` (§3.2 F "Harita & Sahne": `sceneprop` + `map` birleşmesi; §1.2 satır 21).
- `docs/acikkaynakarastirma/ozet_studio_varlik.md:149-158` (sahne için aşamalı öneri, ROADMAP v1-dışı notu).
- `docs/acikkaynakarastirma/repolar/mab-tools.md` (yukarıda); `docs/acikkaynakarastirma/ozet_motor_sim.md` (bu incelemede `.sco` için ek veri çıkmadı).
- `crates/uw_cli/src/core_build_scenes.rs:1-41,50-75,81-106,112-127,129-153,170-240,242-261,266-278,282-289`; `crates/uw_cli/src/core_build.rs:37-38,2035-2036,2151-2164,2920-2932`.
- `kit-meta/records/scenes.toml:5-63`; `kit-meta/records/scene_props.toml:5-33`; `examples/scene_new_j5/features/yard.uw:5-7`; `examples/scene_new_j5/README.md:11-14`; `examples/scene_new_j5/assets/scenes/j5_yard.sco` (metin stub).
- `studio/src/panels/sceneprop/index.tsx:1-2,55-81,102-111,207-243,316-404`; `studio/src/lib/panels.ts:192-201` (bu okumada); `studio/src/components/TitleBar.tsx:398`; `studio/src/lib/domains.ts:43`; `studio/src-tauri/src/lib.rs:55-114` (komut listesi); `studio/src-tauri/src/workspace_tools.rs:1499,1622-1625,1759`.
- `.evrim/otonom/KARARNAMELER.md:357-358` (Maksimum kapsam); `AGENTS.md` Kural 1, 4, 5.
