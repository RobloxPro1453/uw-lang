# BRF biçimi (Warband / 1.011) — Studio okuyucusu için belirtim notu

Kaynak: gece BRF denetimi + Swyter'ın Unlicense 010-Editor şablonu
(`mab-tools/mab_brf_file.bt`, alan alan çapraz doğrulandı). Kod GPL OpenBRF'den
kopyalanmadı; alan sırası/boyutları bu belgeden uygulandı. Uygulama:
`crates/uw_studio/src/brf.rs` (saf, std-only bayt imleci); Tauri komutları:
`parse_brf_summary` / `parse_brf_mesh` (`studio/src-tauri/src/commands.rs`).

> HARITA: Bu belgeye ayrıca **entegratör** satır ekleyebilir (keşfedilebilirlik
> için). Ölçüldü: `docs_map` şu an yeşil — HARITA'daki `docs/bilgi/` klasör
> kaydı önek olarak bu dosyayı da kapsıyor; açık satır yokluğu testi kırmıyor.

## 1. Taşıyıcı düzen

- Küçük uç (LE), `f32` IEEE-754, tam sayılar `u32`/`i32`.
- **rgltag**: `u32 uzunluk` + uzunluk kadar bayt (sonlandırıcı yok).
  Uzunluk kalan bayttan büyükse hata (kesik girdi).
- Dosya, bölüm boyutu **olmayan** art arda bölümlerden oluşur: her bölüm bir
  rgltag (ad) + ada göre gövde. Bölüm uzunluğu yoktur; bilinmeyen ad, gövde
  atlanamayacağı için **bayt konumuyla hata** verir.
- Bölüm adları: `rfver`, `texture`, `shader`, `material`, `mesh`, `body`,
  `skeleton`, `skeleton_anim`, `end` (karşılaştırma büyük/küçük harf duyarsız).
  `end` sonrası okuma durur; `end` olmadan EOF = uyarı ile kabul.
- Her sayaç, kalan bayta karşı doğrulanır (öğe başına en küçük boyut × sayaç);
  patlak sayaç tahsis yapmadan kesik hatası verir.

## 2. Bölümler (alan sırası şablondaki gibidir)

| Bölüm | Gövde |
|---|---|
| `rfver` | `u32 sürüm` (Warband = 1; yoksa dosya 1.011 sayılır) |
| `texture` | `u32 adet`; öğe: rgltag ad + `u32 bayrak` (yalnız ad+bayrak okunur) |
| `shader` | `u32 adet`; öğe: rgltag ad + `u32 bayrak` + `u32 unk_zero` + rgltag teknik + `u32 alt_adet` + alt rgltag'ler + `u32 kayıt_adet` + kayıtlar (`i32 map` + 3×`u32` = 16 bayt). Ad/atlanır, alanlar eksiksiz tüketilir |
| `material` | `u32 adet`; öğe: rgltag ad + `u32 bayrak` + rgltag shader + rgltag diffuse_a + diffuse_b + bump + environ + specular + `f32 coeff` + 3×`f32` specular RGB |
| `mesh` | aşağıdaki §3 |
| `body` | `u32 adet`; öğe: rgltag ad + özyinelemeli gövde (§4) |
| `skeleton` | `u32 adet`; öğe: rgltag ad + `u32 kemik_adet`; kemik: `i32 üst` + rgltag ad + `i32 bayrak` + 9×`f32` matris + 3×`f32` konum |
| `skeleton_anim` | `u32 adet`; öğe: rgltag ad + `u32 kemik_adet`; kemik başına `u32 kare_adet` + kareler (`u32 idx` + 4×`f32` quaternion); sonda kök kemik çevirisi: `u32 kare_adet` + kareler (`u32 frame` + 3×`f32`) |
| `end` | gövde yok |

Shader/body/skeleton/skeleton_anim **ayrıştırılıp atlanır**: yalnız adlar
(yedek bayraklarıyla) saklanır; atlama alan alan tam bayt tüketir, tutarsız
sayaçta hata (konum bilgili) verir — "rastgele bayt atlama" yoktur.

## 3. Mesh gövdesi ve köşe dalı

Sıra: rgltag ad + `u32 bayrak` + rgltag malzeme adı + `u32 pos_adet` +
konumlar (3×`f32`) + `u32 bone_adet` (deri grupları: `u32 bone_id` + `u32 adet`
+ kayıtlar `u32 idx`+`f32 ağırlık`, atlanır) + `u32 ek_kare` (her kare:
`u32 zaman` + `u32 pos_adet` konum + `u32 nrm_adet` normal, atlanır) +
`u32 vtx_adet` köşeler + `i32 tri_adet` üçgenler (3×`i32` köşe indeksi).

Köşe (ortak baş): `i32 pos_idx` + `u32 renk` (bayt sırası R,G,B,A) +
3×`f32` normal. Sonra **önce dosya sürümüne, sonra bayrağa göre dal**
(2026-12-13 düzeltmesi — kanıt: Light & Darkness
`wb_plus_blackjack_item.brf` + `slot_machine_item.brf`, ikisi de rfver'sız
ama bayrakları `0x30000`; 36 baytlık 1.011 düzeniyle 59 mesh'in tamamı
sonuna kadar ayrışıyor, bayrak dalıyla ikinci köşede senkron kaçıyor):

- Dosya `rfver == 1` **ve** `bayrak & 0x20000` (Warband biçimi): `f32 u, v`.
  Ayrıca `bayrak & 0x10000` ise önce teğet: 3×`f32` + `u8` el/yön baytı.
- değilse (1.011 — rfver yoksa daima bu dal): `f32 u, v, u2, v2`
  (ikinci çift ayrıştırılır, DTO'ya alınmaz).

Kontrol: `pos_idx ∈ [0,pos_adet)`, üçgen indeksleri köşe aralığında; dışı hata.
BBox, konum listesinden hesaplanır.

**Standart dışı bayrak uyarısı (2026-12-11 düzeltmesi):** ilk nottaki
"standart bayrak 30000" kaydı ondalık/hex karışıklığıydı: oyun dosyalarının
tamamında (18.539 mesh ölçüldü) biçim bitleri temizlenmiş taban yalnızca
0 veya 1 çıkıyor; ondalık 30000 hiçbir mesh'te yok. Uyarı, taban 0/1
değilse üretilir. Ham bayrak DTO'da aynen raporlanır. Ayrıca ilk bölüm
etiketi gerçek dosyalarda `rfver␣` (sonunda boşluk dolgulu) yazılır;
ayrıştırıcı etiketi karşılaştırmadan önce `trim_end` yapar.

## 4. Body (çarpışma) gövdesi

rgltag tip adı + tipe göre (tüm tiplerde sonda `u32 bayrak` vb.):

- `composite`: `u32 adet` + özyinelemeli gövdeler (iç içe derinlik ≤ 32)
- `sphere`: 4×`f32` (yarıçap + merkez) + `u32 bayrak`
- `capsule`: 7×`f32` (yarıçap + iki merkez) + `u32 bayrak`
- `face`: `u32 adet` + konumlar (3×`f32`) + `u32 bayrak`
- `manifold`: `u32 konum_adet` + konumlar + `u32 poly_adet`; poligon:
  `i32 -1` + `u32 bayrak` + `u32 adet` + `adet`×`u32` indeks
- bilinmeyen tip: konum bilgili hata

## 5. DTO'lar ve komutlar (Faz 0+1)

`parse_brf_summary(path) -> BrfSummaryOut` / `parse_brf_mesh(path, meshName) ->
BrfMeshDetailOut` (bkz. `studio/src/api.ts` BRF tipleri, `dto.rs`).

- Özet: yol/boyut, `warband`+`rfver`, mesh listesi (ad, malzeme, bayrak,
  köşe/konum/üçgen sayıları, ek kare, deri grup sayısı, bbox, teğet/Warband
  işaretleri), malzeme listesi (shader + 5 doku adı + katsayı/RGB), doku /
  shader / iskelet / anim / body **ad listeleri**, uyarılar (bayrak kuralı,
  rfver değeri ≠ 1, `end` yokluğu, dosyada olmayan malzemeye başvuru).
- Ayrıntı: genişletilmiş konumlar (`pos[pos_idx]`, köşe başına), normaller,
  UV'ler, `u32` indeksler — hepsi **base64 LE bayt arabellekleri**
  (`positions`, `normals`, `uvs`, `indices`); renkler yalnız beyaz
  (`0xFFFFFFFF`) dışı varsa (`colors`, köşe başına `u32` LE), teğetler varsa
  (`tangents` 3×`f32`/köşe + `tangentHandedness` köşe başına `u8`).
  `textureName`/`texturePath`: mesh → malzemesi → `diffuseA` dokusu.
  Doku çözümü (var olan ilk yol): `<brf dizini>/../Textures/<ad>.dds`,
  `<brf dizini>/Textures/<ad>.dds`, `<brf dizini>/<ad>.dds`; hiçbiri yoksa
  `texturePath = null`.
- Boyut sınırı: **256 MB** (`MAX_BRF_BYTES`, komutta meta + ayrıştırıcıda).

### UV kararı (Faz 0 ekran görüntüsü kontrolü BEKLİYOR — k-item)

UV'ler **ham** saklanır (`uvs` içindeki v çevrilmez). Three.js/DDS
yönelimiyle v-çevirme gerekip gerekmediği, gerçek bir Native dokusuyla
ekran görüntüsü karşılaştırmasında kararlaştırılacak; o güne dek v-flip
yapılmaz. (K-item #1: Faz 0 screenshot check → `uvsRaw` bayrağı/sürümü.)

## 6. Test fikstürü (kendi üretimimiz)

Test kodu küçük bir **yazıcı yardımcı**yla 1 üçgenli Warband mesh'i +
1 malzeme + doku başvurusu + `rfver` (+ shader/body/skeleton atlama
bölümleri) üretir; hiçbir TaleWorlds dosyası kopyalanmaz. Ayrıca: rgltag
kesmesi hata, bilinmeyen bölüm adı konumla hata, `rfver`suz 1.011 dalı
(4'lü UV), malzeme başvuru zinciri.

## 7. Bilinen sınırlar

- Ek kareler (morph/vertex anim) ve deri ağırlıkları yalnız **atlanır**
  (sayıları özette raporlanır); ayrıntı DTO yalnız temel kareyi verir.
- Ayrıştırıcı tüm dosyayı belleğe alır (256 MB üst sınırla).
- Yazma (BRF üretimi) bu fazda yok.
