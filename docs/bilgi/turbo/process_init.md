# process_init.py — çıktı klasörünü ve değişken tohumunu hazırlar

**Kapsam:** `build_module.bat` 1. adım (ölçülen süre 1,596 s; `docs/bilgi/DERLEME_SURESI.md:65`).
**Kaynak:** `Module_system 1.171/process_init.py:1-37`.

## Görev ve amaç
Her derlemenin başında `out/` altındaki önceki koşudan kalan yan dosyaları siler ve kitin kökündeki
`variables.txt` tohumunu `out/variables.txt` + `out/variable_uses.txt` çiftine kopyalar
(`process_init.py:7-35`). Çıktı tablosu üretmez; sonraki adımların okuyacağı ortak durumu kurar.

## Girdi ve çıktılar
- **Girdi:** çalışma dizinindeki (staging kökü) `variables.txt` — satır başına bir ad, boş satırlar atlanır
  (`process_init.py:26-34`); `module_info.export_dir` (`:1-2`). UW staging'inde `uw_kitrun::stage`,
  bu dosyayı kit tohumu + `kept.variables` (`variables.lock`) birleşimiyle yeniden yazar
  (`crates/uw_kitrun/src/lib.rs:469-471`, `merge_variables` `:135-146`; `examples/alex/variables.lock` 1321 satır,
  kit `Module_system 1.171/variables.txt` 1209 satır — komut çıktısı).
- **Silinenler:** `out/tag_uses.txt`, `out/quick_strings.txt`, `out/variables.txt`,
  `out/variable_uses.txt` (`process_init.py:7-22`; yokluk `except` ile yutulur). `quick_strings.txt`
  silindikten hemen sonra `uw_kitrun`, saklanan `quick_strings.lock`'tan tohumu yazar
  (`crates/uw_kitrun/src/lib.rs:1222-1228`).
- **Çıktılar:** `out/variables.txt` (adlar) ve `out/variable_uses.txt` (her satıra karşılık kullanım sayısı);
  `save_variables` biçimi ad başına `%s\n`, sayı başına `%d\n` (`process_operations.py:170-178`).
  UW `variables.lock`/`quick_strings.lock` bu çıktıların "saklanan sıra" temsilleridir (`crates/uw_cli/src/build.rs:644-661`).

## Çalışma sırası ve bağımlılıklar
1. `from process_operations import *` (`process_init.py:2`): `process_operations` 20+ `module_*.py` dosyasını
   içe alır (`process_operations.py:8-29`); çıktı üretmese de 1,6 s'lik sürenin büyük kısmı bu importlardır.
2. Dört yan dosyayı silmeyi dener (`:7-22`).
3. Kök `variables.txt`'i okur; her boş olmayan satır için `variable_uses`'a **1** ekler (`:30-35`).
4. `save_variables(export_dir, ...)` çağırır (`:35`, `process_operations.py:170-178`).

Sıra bağımlılığı: 2. adım `process_global_variables`, 3–29. adımların tamamı bu dosyaların varlığına ve
başlangıç sırasına güvenir.

## Dönüşümler ve kritik kurallar
- **Sıra:** Tohum sırası korunur; `uw_kitrun::merge_variables` önce `kept` (eski `variables.lock`) satırlarını,
  sonra kit tohumunda yeni olanları ekler (`lib.rs:135-146`). Kayıtlı oyun eski indeksleri koruduğu için sıra anlamlıdır.
- **Sayaç başlangıcı:** Her tohum değişkeni için kullanım sayacı `0` değil `int(1)` yazılır (`process_init.py:34`);
  bu yüzden `process_global_variables_unused.py:11` yalnız sayacı 0'a inenler için uyarı basar.
- **Ad biçimi:** Kök tohumdaki satırlar `$` işaretsizdir (`reserved_01`, `g_*` örnekleri — kit `variables.txt`);
  `load_variables` daha sonra sayıları `int()` ile okur (`process_operations.py:161-164`).
- **Hata durumu:** Silme hataları sessizce yutulur; kök `variables.txt` yoksa yalnız mesaj basılır, dosya yazılmaz (`:36-37`).
- **Satır sonu:** Python 2.7 Windows'ta metin kipi `\n` → `\r\n` yazar; bayt eşitliği için CRLF korunmalıdır
  (`decompile-x5-rapor.md:74` `tag_uses.txt` 52 bayt = 26 boş satır × 2).

## Bağımlılık / ortak yardımcılar
`module_info.export_dir`; `process_operations.save_variables`, `load_variables`; staging'i `uw_kitrun` hazırlar:
kit klasörü kopyalanır, `module_info.py` yeniden yazılır (`export_dir = "<staging>/out/"`),
`native_module_*`/`module_*` overlay'ı kopyalanır (`crates/uw_kitrun/src/lib.rs:437-487`).

## Entegrasyon testi
- Kanonik girdi `examples/alex` projesidir: `variables.lock` (1321 satır) girdiği sıranın ilk 1321'ini tutar;
  `crates/uw_cli/tests/kit_identity/alex.txt` her derleme çıktısının FNV-1a özetini ve `lock/variables.lock` satırını verir.
- Ham çıktı fixture olarak depoda tutulmaz; test `uw build examples/alex` + `kit_identity.rs` (kit, atlas,
  Python 2.7 gerektirir; `crates/uw_cli/tests/kit_identity.rs:1-17`).

## Rust ile birebir eşleşme tuzakları
- Tohum dosyası `export_dir` değil **çalışma dizini** kökünden okunur (`process_init.py:27`); TurboUW'de bu ayrım
  açık bir "girdi tohumu" parametresi olmalıdır.
- `int(1)` başlangıç sayacı kopyalanmalıdır; 0'dan başlatmak `global_variables_unused` uyarı kümesini değiştirir.
- Silme yan etkileri (önceki koşu artıkları) saf Rust bellek-içi modelde yoktur; davranış `uw_kitrun` staging'inde
  korunur, TurboUW yolunda eski `out/*.txt` okuma zinciri tamamen kalkar.
- Şu an yalnız Python akışı vardır: TurboUW, bu dosyanın yaptığı işi "keep+seed listesi → bellek-içi değişken tablosu"
  olarak modellenmelidir (yazıcı yok).

**Tahmini maliyet:** 0,25–0,5 gün (tahmin; Rust tarafında saf bellek-içi tablo + test; kanıtsız).
