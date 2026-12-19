# process_meshes.py — meshes.txt ve ID_meshes.py

**Kapsam:** `build_module.bat` 7. adım (0,074 s; `DERLEME_SURESI.md:71`).
**Kaynak:** `Module_system 1.171/process_meshes.py:1-25`.

## Görev ve amaç
`module_meshes.meshes` listesini `out/meshes.txt` (sürüm başlığı **yok**) ve `./ID_meshes.py` olarak yazar.

## Girdi ve çıktılar
- **Girdi:** `module_meshes.meshes` — her kayıt 12 alan: `(id, flags, kaynak_adi, tx, ty, tz, rx, ry, rz, sx, sy, sz)`
  (`module_meshes.py:18-21`; örnek `("pic_bandits", 0, "pic_bandits", 0,0,0, 0,0,0, 1,1,1)`).
- **Çıktı 1:** `out/meshes.txt` (`process_meshes.py:8-14`): ilk satır `len(meshes)\n` (başlık yok); her kayıt
  `mesh_<mesh[0]> <flags:%d> <replace_spaces(mesh[2])> <9 adet %f>\n` (`:13`).
- **Çıktı 2:** `./ID_meshes.py`: `mesh_<meshes[i][0]> = <i>\n` satırları + `\n\n` (`:16-21`). ID hamdır
  (`convert_to_identifier` çağrılmaz).
- **Fixtures:** `examples/alex` + `crates/uw_cli/tests/kit_identity/alex.txt` (`out/meshes.txt`); Native 66.955 bayt
  (`decompile-x5-rapor.md:55`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `save_meshes()` (`:23-25`). Başka dosya girdisi/yan dosya yazımı yoktur.
`module_meshes` `header_meshes` (`render_order_plus_1=1`) import eder.

## Dönüşümler ve kritik kurallar
- **Sayı biçimi:** Mesh çeviri/dönüş/ölçek alanları modül verisinde tamsayı verilse bile (`0`, `1`) çıktıda `%f` ile
  **altı ondalıklı** yazılır (`0.000000`, `1.000000`) (`:13`). Rust float biçimlendirmesi `%f` C/Py2 yuvarlamasıyla
  uyumlu olmalıdır (ör. `format!("{:.6}")`; yuvarlama sınır durumları test edilmelidir).
- **Ad kaçışı:** yalnız `mesh[2]` kaynak adında `replace_spaces` (boşluk+sekme → `_`); `mesh[0]` ID hamdır
  (kit örnekleri zaten küçük harf/alt çizgi).
- **ID eşleşmesi:** `mesh_<id>` ile `ID_meshes.py`; sıra = liste sırası.
- **Hata durumu:** try/except yok; 12'den kısa kayıt `IndexError`; 12'den uzun kaydın fazlası yok sayılmaz mı?
  Hayır — format yalnız ilk 12 alanı (`mesh[3..11]` 9 float) yazar, fazlası sessizce yazılmaz (`:13`).
- Windows metin kipi CRLF; her kayıt tek satır.

## Header/ortak bağımlılık
`header_common` (`:2`, bu dosyada doğrudan kullanılan sabit yok), `header_meshes`, `module_info`,
`process_common.replace_spaces`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/meshes.txt` (`kit_identity/alex.txt`). `ID_meshes.py` ayrıca presentations
(`mesh_load_window` gibi sabitler) ve diğer modüller tarafından import edilir; bu yüzden ID dosyasının içeriği
dolaylı olarak sonraki tabloların sayılarını da etkileyebilir (staging'de kit ID'si zaten vardır).
Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Tamsayıların `%f` ile `x.000000` basılması; çıktıda düz `%d` sanılmamalıdır.
- 9 float sırası: tx ty tz rx ry rz sx sy sz (`mesh[3..11]`).
- `mesh[0]` ham ad; `replace_spaces` yalnız resource adına uygulanır.
- Fazla alanların (12'den sonrası) yok sayılması; `ID_meshes.py` sonu `\n\n`.
- Mevcut Rust'ta yazıcı yok; okuma tarafı `uw_decomp/src/txt/records_*`.

**Tahmini maliyet:** 0,2–0,4 gün (tahmin; tek tablo; kanıtsız).
