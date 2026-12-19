# process_line_correction.py — yasak eski girinti "düzeltici" (çağrılmıyor, asla çalıştırılmaz)

**Kapsam:** `build_module.bat` içinde **yok**; 29 adım dışında. Proje kuralı: **asla çalıştırılmaz**
(`AGENTS.md`/`.evrim/otonom/KARARNAMELER.md` madde 9: "`process_line_correction.py` asla çalıştırılmaz";
`repolar/mb-warband-module-system.md:17,46`).
**Kaynak:** `Module_system 1.171/process_line_correction.py:1-32`.

## Görev ve amaç
Eski bir yardımcı betik olarak çalışma dizinindeki `module_scripts.py` dosyasını **okuyup aynı dosyaya geri yazar**
(`:1-5,32`): her satırın başındaki/sonundaki boşluğu `strip` eder ve görsel girinti için baştan `"  "` (2 boşluk) ekler (`:7-31`).
Çıktı tablosu üretmez; kaynak dosyayı **yerinde ve yıkıcı biçimde** değiştirir.

## Girdi ve çıktılar
- **Girdi:** çalışma dizinindeki `module_scripts.py` (tam yol; `module_info.export_dir` kullanılmaz, import yok).
- **Çıktı:** aynı `module_scripts.py` dosyası baştan yazılır (`open("module_scripts.py","r")` sonra `open(...,"w")`, `:1-5`).
  Yedek alma, atomik yazma, hata denetimi yoktur.
- **Fixtures:** yok; hiçbir derleme/golden'a katkısı yoktur.

## Çalışma kuralı (neden tehlikeli)
- Her satırda `#` karakterine kadar olan bölümü yorum sayıp saymaz (`line.find("#")`; yorum yoksa satır sonu, `:9-12`);
  bu kaba ayrım string literalleri içindeki `#` ve parantezleri yanlış sayar.
- Girinti derinliği yalnız metin sayımıyla tahmin edilir: `try_end`, `end_try`, `else_try` azaltır; `else_try`, `(`, `[`,
  `try_begin`, `try_for` artırır; `)` ve `]` azaltır (`:13-26`). Tam satır sayımı sözdizimine bakmaz, operatör adlarını
  string içinde geçse de sayar.
- `strip` tüm satır başı/sonu boşluklarını (girintiyi) kaldırır (`:9`); ardından `level` kadar iki boşluk yazar (`:28-31`).
  Yani dosyanın özgün biçimi kaybolur, dosya yeniden biçimlenir; çoklu satırlı stringler/tirnaklar bozulabilir.
- Hata durumu: dosya yoksa `IOError`; yazma sırasında hata olursa dosya yarım kalmış olabilir (kayıt/veri kaybı riski).

## Header/ortak bağımlılık
Hiçbiri: `process_common`, `header_*`, `module_*`, `module_info` import edilmez; yalnız Python yerleşikleri (`xrange`).
`process_operations` vb. ortak yapı bu dosyayı çağırmaz.

## Rust ile birebir eşleşme / mevcut durum
- Uygulama kapsamı **dışıdır**; hiçbir dil/kit yolu bunu çağırmamalıdır. TurboUW planında yer almaz, kopyalanmaz.
- Tarihsel amaç: eski modlarda `module_scripts.py` dosyasının okunabilirliğini/girintisini düzeltmek olsa da
  kitin resmî derleme sırasında çalıştırılmadığı ve çalıştırılması yasak olduğu için çıktı sözleşmesi yoktur.
- Kit lisansı nedeniyle davranış yalnız bu satır atıflarıyla özetlenmiştir; kod kopyalanmaz.

**Tahmini maliyet:** 0 gün (kapsam dışı; uygulanmayacak).
