# process_sounds.py — sounds.txt ve ID_sounds.py (örnek havuzu tekilleştirme)

**Kapsam:** `build_module.bat` 8. adım (0,089 s; `DERLEME_SURESI.md:72`).
**Kaynak:** `Module_system 1.171/process_sounds.py:1-52`.

## Görev ve amaç
`module_sounds.sounds` listesini işler; tüm ses kayıtlarının örnek dosyalarını **ilk görülme sırasına göre tekilleştirip**
`out/sounds.txt` başına örnek tablosu koyar; her sesin örnek listesini `(örnek_no, olasılık)` çiftlerine çevirir
(`:27-47`). Girdi listeleri **yerinde** çiftlere dönüştürülür.

## Girdi ve çıktılar
- **Girdi:** `module_sounds.sounds = [(id, flags, [örnek, …]), …]` (kit örneği `module_sounds.py:5+`;
  örnek `"click"` için `["drum_3.ogg"]`). Örnek elemanı düz metin ya da `[dosya, değer]` listesi olabilir (`:32-35`).
- **Çıktı 1:** `out/sounds.txt` (`write_sounds`, `:12-25`):
  - `soundsfile version 3\n`, `len(sound_samples)\n` (`:14-15`);
  - her örnek satırı `" %s %d\n"` → `<dosya_adi> <flags>` (baştaki boşluk var, `:16-17`);
  - `len(sounds)\n` (`:18`);
  - her ses: `"snd_<sound[0]> <sound[1]> <len(sound[2])> "` sonra örnek çiftleri `"%d %d "` sonra `"\n"` (`:19-24`).
- **Çıktı 2:** `./ID_sounds.py`: `snd_<sound[0]> = <sıra>\n` + `\n\n` (`:5-10`; ad ham, dönüştürme yok).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/sounds.txt`); Native 18.493 bayt
  (`decompile-x5-rapor.md:71`). Ayrı fixture yok.

## Çalışma sırası ve dönüşümler
`compile_sounds(sounds)` (`:27-47`) → `write_sounds(sound_samples, sounds)` → `write_python_header(sounds)` (`:49-52`).
1. Her sesin `sound[2]` örnek listesi üzerinde dolaşılır; eleman `list` değilse `[eleman, 0]` yapılır (`:34-35`).
2. `all_sounds` içinde aynı **dosya adı** ilk eşleşme indeksi aranır (`:36-42`); bulunamazsa `(dosya, sesin_flags'i)`
   demeti sona eklenir (`:43-45`). Yani ortak örnekte yazılan bayrak **ilk sesin** bayrağıdır.
3. `sound_files[i]` yerinde `[sound_no, örnek_değeri]` listesine çevrilir (`:46`).
4. Çıktıda örnek tablosu `sound_samples` (`all_sounds`) sırasıyla, sonra ses kayıtları ve çiftleri.

## Kritik kurallar
- **Sıra:** Örnek tablosu ilk karşılaşma sırasıdır; ses listesi modül sırasıdır. `sound_no` bu tablodaki indekstir.
- **Tekilleştirme anahtarı:** yalnız dosya adı metni; büyük/küçük harf duyarlıdır (`.ogg` ile `.OGG` ayrı sayılır).
- **Bayrak:** Örnek tablosuna ilk kaydın `sound[1]` değeri yazılır; sonraki aynı dosya farklı bayrakla gelse de değişmez.
- **`%s` kaçışı yok:** dosya adı ve ID olduğu gibi; boşluk içeren ad (olmaması beklenir) token'ı böler.
- **Hata durumu:** try/except yok; 3 alandan kısa ses kaydı `IndexError`; `sound[2]` içinde 2'li olmayan `[x]` listesi
  `sound_file[1]`'de `IndexError`.
- Windows metin kipi CRLF; örnek satırlarında baştaki boşluk, ses kaydı satırında çiftler arası tek boşluk.

## Header/ortak bağımlılık
`header_sounds` (`sf_2d`, `sf_looping`, `sf_priority_*`, `sf_vol_*`, `header_sounds.py:7-44`); `header_common` importu
(`:1`) kullanılmaz; `module_info`; `process_common` import edilmez (bu dosyada kullanılmaz).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/sounds.txt` (`kit_identity/alex.txt`); Native bayt hedefi `decompile-x5-rapor.md:71`.
Ayrı fixture yok. Not: `process_sounds` örnek havuzunu önce yazıp başlık `soundsfile version 3` ile 1.171'in v3 biçimini
kullanır; eski modlarda v1/v2 sürümleri olabileceği `txt-yol-haritasi.md:111-113`'te not edilir (kit 1.171 yalnız v3 üretir).

## Rust ile birebir eşleşme tuzakları
- In-place mutasyon: aynı Python sürecinde `compile_sounds` ikinci kez çağrılırsa bozulur; her adım ayrı süreç.
  TurboUW tek geçişte "ham örnek listesi → çözülmüş çiftler" dönüşümünü saf tutmalıdır.
- Örnek bayrağı ilk kullanımdan gelir (ortak dosyada farklı bayraklar yok sayılır); tekilleştirme ilk-eşleşme doğrusaldır.
- `%s`/`%d` ayrımı: ilk tabloda dosya adı string, ikinci alan flags int; ses kaydında snd_id ham, uzunluk int.
- Baştaki boşluk `" %s %d\n"` ve örnek çiftlerinde sondaki boşluk (`"%d %d "`) bayt kapısına dahildir.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma tarafında biçimi çözer.

**Tahmini maliyet:** 0,4–0,7 gün (tahmin; tekilleştirme + iki bölümlü tablo + test; kanıtsız).
