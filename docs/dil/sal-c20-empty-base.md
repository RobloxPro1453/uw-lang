# SAL-C20 — Boş tabanın harita ön ayarı (I10) ve boş dünya belgesi (I11)

> Durum (taban `6db0324`): **uygulama hazır, kanca bekliyor.** Kod:
> `crates/uw_cli/src/core_build_map_preset.rs` (salt yeni dosya; `core_build.rs`'e
> dokunulmadı, bağlantıyı entegratör yapar — aşağıda "Entegratör kancası").
> Bu belge I11'in metnidir: CORE-v0'a "Empty base" bölümü olarak katlanacak
> içerik buradadır; kılavuz adımları da §5'tedir.
>
> **R3 sonucu yazılı değildir** (SAL-C10'un hazırlığı
> `docs/bilgi/sal-c10-empty-base.md`'dedir; orada R3 hâlâ deney kartındadır,
> sonucu değildir). O yüzden varsayılan güvenli koldur:
> tek-düğümlü harita oyunda açılıyor kanıtlanmadan `empty` ön ayarı onu
> **üretmez**, Native'in harita dosyasını kopyalar (§2). R3 olumlu çıkıp
> sahibi oyunda açıldığını görünce değişecek tek satır
> `MapPreset::resolve`'daki eşlemedir.

## 1. Neden ayrı bir harita adımı var?

Kit `map.txt` **yazmaz**: harita motor verisidir, modül çıktısı değildir
(`docs/bilgi/decompile-x5-rapor.md`: `map.txt` NOT-REBUILT; "kit yazmaz,
proje taşımaz"). Native tabanlı bir modda sorun görünmez, çünkü kurulan
klasör Native modülünün kopyasından başlar ve harita oradan gelir. Boş
tabanda (`base: empty`, SAL-C11) Native klasörü kopyalanmadığı için derleme
çıktısında hiç harita olmaz ve oyun açılamaz. I10 tam olarak bu boşluğu
doldurur: harita ön ayarı, tablolar boşken bile motora açılabileceği bir
dünya verir. Gerçek harita/terrain üretimi J4'ündür ve öne çekilmez;
buradaki iş yalnız "boş taban neyle açılır" sorusudur.

## 2. Ön ayar kararı (R3 → iki kol)

| R3 (sahibi oyununun deneyi) | `empty` ön ayarı | Kod karşılığı |
|---|---|---|
| 1 düğümlü harita açılıyor | Onu **üretir** (1 köşe, 0 yüz) | `MapPreset::OneNode` |
| Açılmıyor / henüz bilinmiyor | Native'in harita dosyasını **kopyalar**, tablolar boş kalır | `MapPreset::NativeCopy` (varsayılan) |

Kopya kolunda kopyalanan dosya motor verisidir, kod değildir: bayt bayt
aynı taşınır (satır sonları dahil), ama yazmadan önce biçimi doğrulanır;
bozuk bir Native haritası derlemeyi durdurur ve hiçbir şey yazılmaz.
Öncelik sırası modcunun elini güçlendirir: proje kökündeki kendi
`map.txt`'si (ileride J4 ile üreteceği) ön ayardan önce gelir ve o da
doğrulanır; çıktı klasöründe zaten geçerli bir `map.txt` varsa hiçbiri
onun üstüne yazılmaz.

## 3. `map.txt` biçimi — yalnız kit kanıtıyla

Biçim Native dosyasının okunmasıyla kayıtlıdır
(`docs/bilgi/harita.md`, [DENEY 2026-11-15, okuma]):

```text
<köşe sayısı>
<x y z>            (köşe başına bir satır)
<yüz sayısı>
<arazi_türü ? 3 k1 k2 k3>   (yüz başına bir satır, 6 sayı)
```

Alanlar:

- **Arazi türü** kitin kodlarıdır (`Module_system 1.171/header_terrain_types.py:1-13`):
  water 0, mountain 1, steppe 2, plain 3, snow 4, desert 5, bridge 7,
  river 8, mountain_forest 9, steppe_forest 10, forest 11, snow_forest 12,
  desert_forest 13. Kod 6 kitte yoktur; üretilmez, kabul de edilmez.
- **İkinci alanın anlamı bilinmiyor.** Native'de hep 0 görünüyor ama
  okuma bunu doğrulamadı; o yüzden kod bu alanı ne yorumlar ne sabitler —
  her tam sayı geçer, değer aynen taşınır. Ona anlam uydurmak yasak
  listesindedir (bu şeritte de öyle durur).
- **Üçüncü alan** Native'in her yüzünde `3`; yüz satırı tam 6 sayı olduğu
  için köşe sayısı olarak kilitlidir. Doğrulayıcı 3 dışında değeri reddeder.
- Köşe indisleri köşe sayısı aralığında olmak, köşe koordinatları sonlu
  sayılar olmak ve sayıların söylediği satır sayısıyla dosyanın satır
  sayısı bire bir tutmak zorundadır; fazladan satır hata.

Üretilen tek-düğümlü harita tam olarak şudur (her derlemede bayt aynı):

```text
1
0 0 0
0
```

## 4. Entegratör kancası (bağlanış)

Dosya `src/` kökünde bağımsız modül; `core_build.rs` değişmedi. Bağlamak
iki adımdır:

1. `crates/uw_cli/src/main.rs`'e `mod core_build_map_preset;` satırı.
2. `core_build::run` içindeki `build_checked_with` geri çağrısında
   (`before_install(work, staging, python)` — kit koştu, kurulum henüz
   olmadı), proje `base: empty` ise:

   ```rust
   let modules = crate::build::find_modules();
   let preset = crate::core_build_map_preset::MapPreset::resolve(r3);
   let applied = crate::core_build_map_preset::apply_map_preset(
       &project, &staging.join("out"), preset, modules.as_deref(),
   )?;
   ```

   Sonucu tek satır basmak (`map      <kaynak> <köşe>/<yüz> köşe/yüz`) ve
   `--json`'da bir `map` olayı üretmek entegratörün çıktısıdır; `--no-install`
   durumunda da harita `staging/out`'a yazılmış olur, çıktı klasörü tamdır.

Bağlanışın ön koşulu SAL-C11'dir (`base: empty` yolunun kendisi ve
`uw.toml`'daki `base` alanının okunması): kanca yalnız boş tabanda çalışır,
Native tabanda harita zaten klasör kopyasıyla gelir.

## 5. Kılavuz taslağı: "10 dakikada boş dünya" (I11)

> Bu bölüm CORE-v0'ın "Empty base" kısmına katlanacak metnin taslağıdır;
> `[C11]`/`[C15]` işaretli adımlar o şeritler birleşince kesinleşir.

1. Boş iskeleti açın: `uw new <klasör> --empty` `[C11]` — `uw.toml`'da
   `base = "empty"` yazar; taban kaydedildikten sonra değiştirilemez.
2. Dünyanızı tanımlayın: bir fraksiyon, bir şehir partisi, bir lord —
   hepsi `new` ile, `like`'sız `[C15]`. Derleyici motorun istediği
   yer-tutucuları (hardwired kayıtlar `[C12]`, `game_*` gövdeleri `[C13]`)
   kendi doldurur; Native'in kültür/şehir kuralı derleyiciye girmez.
3. `uw build` — harita ön ayarı (§2) çıktınıza `map.txt` koyar: R3
   kanıtlanana dek bu, Native'in haritasıdır ve tablolarınız boştur;
   dünyanın gerçeği J4 ile gelecek.
4. Oyunda açın (tek adımlık deneme `docs/CHECKUP.md`'dedir): şehirde
   başlar, lordunuz konuşulur, haritada yürünür.
5. Kendi haritanızı koymak isterseniz `map.txt`'yi proje köküne bırakın;
   ön ayardan önce gelir (§2) ve biçimi derlemede doğrulanır — bozuksa
   derleyici satırını söyleyerek reddeder.

## 6. Bilerek yapılmayanlar

- Gerçek harita, yükseklik haritası ve arazi üretimi (J4) — burası yalnız
  "açılır harita" basamağıdır.
- İkinci yüz alanına anlam atamak (kanıt yok; §3).
- Harita editörü ve görselleştirme (ayrı araç işi, J tarafı).
- `uw new --preset` komut satırı yüzeyinin kendisi — ön ayar listesi ve
  adı (`native|empty` tabanı, `one-node|native` haritası) bu modülde
  sabittir; komuta bağlanması entegratöründür.

## 7. Bu şeridin açık maddeleri (K)

- **K1 (entegratör):** `main.rs` mod satırı + `core_build::run` kancası (§4)
  ve çıktı satırı/`--json` olayı.
- **K2 (entegratör):** `docs/HARITA.md`'ye bu belgenin satırı — olmadan
  `docs_map` testi düşer (kural gereği yeni belge haritada olmalıdır;
  bu şerit çakışmasızlık için HARITA'ya yazmadı).
- **K3 (R3, sahibi oyunu / SAL-C10):** Tek-düğümlü harita oyunda açılırsa
  `MapPreset::resolve(Some(true))` kolu varsayılan olur; açılış kanıtı
  `docs/KNOWLEDGE.md`'ye `[DENEY]` ve `docs/bilgi/bos-taban.md`'ye yazılır.
  Açılmazsa kopya kolu kalıcıdır ve üretilen metin yalnız testte yaşar.
- **K4 (C11 bağı):** Kancanın `base: empty` kapısı, C11'in `base` okumasına
  bağlanır; Native tabanda bu modül çalışmaz.
- **K5 (sahibi görseli):** Üretilen harita oyunda görünür olursa ekran
  görüntüsü CHECKUP'a (R3 olumlu kolunun görsel kanıtı).
