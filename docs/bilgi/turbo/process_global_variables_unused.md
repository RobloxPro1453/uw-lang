# process_global_variables_unused.py — kullanılmayan global uyarısı (tablo yazmaz)

**Kapsam:** `build_module.bat` 28. adım (ölçülen süre 1,355 s; `DERLEME_SURESI.md:92`).
**Kaynak:** `Module_system 1.171/process_global_variables_unused.py:1-13`.

## Görev ve amaç
Tüm derleme adımlarından sonra `out/variable_uses.txt` sayaçlarını okur; sayacı `0` olan her global için
stdout'a `WARNING: Global variable never used: <ad>` basar (`:9-13`). **Hiçbir dosya yazmaz**.

## Girdi ve çıktılar
- **Girdi:** `out/variables.txt` + `out/variable_uses.txt` (`load_variables`, `process_operations.py:144-168`).
- **Çıktı:** yalnız stdout uyarı satırı; dosya/ID yok. `process_operations` importu yüzünden 20+ `module_*.py`
  dosyasını yine yükler (`process_operations.py:8-29`) — sürenin neden 1,3 s olduğunu açıklar.

## Çalışma sırası ve bağımlılıklar
`variable_uses = []` ile `load_variables`, ardından `while i < len(variables)` döngüsünde `variable_uses[i] == 0`
kontrolü (`:7-13`). 27. adım `process_dialogs` değişken sayaçlarını yazdıktan sonra son durumu görür.

## Dönüşümler ve kritik kurallar
- Sayacı 0 olan her ad için sırayla tek uyarı; ad `variables.txt` satırındaki hâliyle (ör. `reserved_01`) yazılır.
- `variable_uses` listesi `variables`'tan kısaysa `IndexError` oluşur; `load_variables` iki dosyayı da aynı yazmadıysa
  bu adım çöker (try/except yoktur).
- `process_init` tohum satırlarına `1` başlangıç sayacı verir (`process_init.py:34`); bu yüzden hiç atanmamış/okunmamış
  tohum adları 0 değil 1 taşıyabilir — uyarı kümesi kit davranışına birebir bağlıdır.
- Windows metin kipi/CRLF: dosya yazılmadığı için çıktı baytı etkilemez.

## Header/ortak bağımlılığı
`module_info.export_dir`, `process_common`, `process_operations.load_variables`, `process_operations` importu
(yan etkisiyle tüm modüller).

## Entegrasyon testi
Tablo çıktısı yok; `kit_identity/alex.txt` içinde bu adıma ait dosya yoktur. Uyarı listesi beklenen bir golden
değildir; kitin `report.json` `steps` sonuçları stdout'u saklar (`crates/uw_kitrun/src/lib.rs:506-535`).
TurboUW'de aynı uyarı istenirse `uw_check` tanı katmanında bedavaya verilebilir (`ozet_pack_turbo.md:80`).

## Rust ile birebir eşleşme tuzakları
- Çıktıya katkısı olmadığı için TurboUW'de atlanabilir; ancak **uyarı metni** birebir istenirse sayaçların son
  değerleri aynı olmalıdır (özellikle `process_init` başlangıç `1`'i ve `get_variable`/`add_variable` asimetrisi).
- Sayaçlar yalnız bu adımda değil her yazıcı adımın `save_variables` çağrısında dosyaya geri yazılır
  (`process_operations.py:170-178`); TurboUW tek bellek-içi sayaçla son durumu vermelidir.
- Mevcut Rust'ta karşılık yok; `uw_emit`/`uw_kitrun` bu adımı Python'da koşturur.

**Tahmini maliyet:** 0,1–0,25 gün (tahmin; istenirse tanı uyarısı; kanıtsız).
