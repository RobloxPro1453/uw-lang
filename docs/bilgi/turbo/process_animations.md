# process_animations.py — actions.txt ve ID_animations.py (eylem kodu indeksleme)

**Kapsam:** `build_module.bat` 6. adım (0,106 s; `DERLEME_SURESI.md:70`).
**Kaynak:** `Module_system 1.171/process_animations.py:1-61`.

## Görev ve amaç
`module_animations.animations` listesini, her eylem kimliği (action code) için bir kez index vererek
`out/actions.txt` ve `./ID_animations.py` olarak yazar (`:7-61`). Girdi listesi **yerinde değiştirilir**.

## Girdi ve çıktılar
- **Girdi:** `module_animations.animations`; her kayıt liste biçiminde
  `[eylem_adi, acf_flags, amf_flags, sekans, sekans, …]` (kit örneği `module_animations.py:98+`:
  `["stand", 0, amf_client_prediction, [3.0,"anim_human",50,52,arf_...,0,(0,0,0),0.25], …]`).
  Sekans elemanı en az 5, isteğe bağlı 8 alanlı listedir (`:32-45`).
- **Çıktı 1:** `./ID_animations.py` (`:51-56`): ilk görülme sırasıyla `anim_<eylem_adi> = <sıra>\n` satırları,
  sonunda `\n\n`. Eylem adı ham yazılır (dönüştürme yok).
- **Çıktı 2:** `out/actions.txt` (`:23-49`): ilk satır `num_action_codes\n` (başlık yok = farklı indeks sayısı);
  her eylem indeksi `i` için bu indeksi taşıyan **ilk** kayıt yazılır:
  `" <eylem_adi> <acf> <amf> <len(action)-3>\n"` (`:30-31`), ardından her sekans için
  `"  <süre:%f> <kaynak> <başlangıç:%d> <bitiş:%d> <flags:%d> <isteğe bağlı int:%d> "` ve
  `"<%f> <%f> <%f>  "` + `"<%f> \n"` (`:32-45`; boşluklar birebir).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/actions.txt` özeti); Native 68.690 bayt
  (`decompile-x5-rapor.md:45`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`compile_action_sets(animations)` (`:7-21`) → `save_python_header(action_codes)` (`:51-56`) →
`write_actions(..., "actions.txt")` (`:23-49`, `:58-61`).
- `compile_action_sets`: `action_codes` listesinde eylem adı daha önce görüldüyse aynı indeks, değilse listenin
  sonuna eklenip yeni indeks verilir; her kaydın `action[0]` alanı **sayıya çevrilir** (`:9-20`).
- `write_actions`: `i_action_code` 0..N-1 döngüsü; `action_set` içinde ilk eşleşen kaydı yazar ve `break` eder (`:26-47`).
  Hiç kayıt bulunamazsa `" none 0 0\n"` yazar (`:48-49`; normalde erişilemez, biçimi diğerlerinden farklıdır).

## Dönüşümler ve kritik kurallar
- **Sıra/indeks:** `actions.txt` ilk satırı indeks sayısını verir; buna karşılık `.txt`'te eylem **adı** da yazılır
  (`action_codes[i]`), ID eşleşmesi bu ad üzerindendir. Kayıt sırası modulo indeks değil "ilk görülme" sırasıdır.
- **Yinelenen eylem adı:** `compile_action_sets` yinelenenleri aynı indekse eşler; `write_actions` indeks başına yalnız
  ilk kaydı yazdığı için sonraki yinelenen kayıtlar sessizce düşer (`:26-47`). TurboUW aynı eleme davranışını ya da
  hata vermeyi bilinçli seçmelidir; birebir eşitlik için ilk-kayıt kuralı kopyalanır.
- **Sekans kuyruğu:** `elem[5]` yoksa `0 `; `elem[6]` yoksa üç `0.0 `; `elem[7]` yoksa `0.0 ` yazılır (`:34-45`).
  `elem[6]` varsa üçlü demet beklenir; liste/tuple tipi kontrol edilmez. `elem[0]`, `elem[6]`, `elem[7]` `%f` yazılır;
  Python 2 `%f` altı ondalıktır.
- **Kaçış/ID:** kaynak adı (`anim_human` vb.) olduğu gibi; eylem adı ne `.txt`'te ne `ID`'de `convert_to_identifier`'dan geçer.
- **Hata durumu:** try/except yok; sekansta eksik alan `IndexError`; `elem[6]` 3 elemanlı değilse yazım hatası.
- Windows metin kipi CRLF; `actions.txt` satırları `\n` ile biter (sonraki kayıt yeni satırdan başlar).

## Header/ortak bağımlılık
`header_common`/`header_animations` (`arf_*`, `amf_*`, `acf_*`, `pack2f`/`pack4f`/`get_byte` yardımcıları
`header_animations.py`), `module_info`, `process_common`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/actions.txt` (`kit_identity/alex.txt`). `out/particle_systems.txt` ile birlikte
X5 raporunda "token-duyarlı kuyruk alanları" düzeltmesinin kanıtıdır (`decompile-x5-rapor.md:145-151`): kit eksik
kuyruk alanını düz `0`/`0.0` yazar, var olanı `%f`/`%d`. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Girdi mutasyonu:** eylem adı string'i `action[0]` indekse çevrilir; aynı Python nesnesi paylaşılıyorsa sonraki
  kullanımlar da etkilenir. TurboUW'de "ham kayıt" ile "indekslenmiş model" ayrı tutulmalıdır.
- Yinelenen kayıt eleme (ilk kayıt) ve `none 0 0` yedeği (biçim farkı) unutulmamalı.
- `elem[6]` üçlü demetin her biri ayrı `%f` (6 ondalık) yazılır; `elem[5]` yokken `0 `, `elem[7]` yokken `0.0 ` yazılması
  "eksikse farklı token" ayrımıdır (okuyucu bunu ayırt eder).
- Boşluklar: kayıt başında 1, sekansta 2, kuyrukta 3 boşluk grupları vardır (`:30-45`); byte golden bunları ölçer.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_c.rs` okuma tarafında kuyruk ayrımını yapar.

**Tahmini maliyet:** 0,5–1 gün (tahmin; indeksleme + mutasyon + kuyruk biçimi + test; kanıtsız).
