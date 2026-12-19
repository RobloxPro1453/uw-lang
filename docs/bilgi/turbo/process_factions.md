# process_factions.py — factions.txt (ilişki matrisi) ve ID_factions.py

**Kapsam:** `build_module.bat` 11. adım (0,064 s; `DERLEME_SURESI.md:75`).
**Kaynak:** `Module_system 1.171/process_factions.py:1-71`.

## Görev ve amaç
`module_factions.factions` listesinden tüm krallıklar arası N×N ilişki matrisini kurar; her krallığın kendi uyum
(coherence) değerini köşegen, ilişki listesindeki değerleri simetrik çiftler olarak yazar (`:12-31`).
Sonra `out/factions.txt` ve `./ID_factions.py` üretir (`:33-70`).

## Girdi ve çıktılar
- **Girdi:** `module_factions.factions` — kayıt düzeni `(id[0], ad[1], flags[2], coherence[3], relations[4], ranks[5], [renk[6]])`
  (`process_factions.py:6-10,37-51`; kit örneği `module_factions.py:24-45`). `relations` = `[(diğer_id, değer), …]`,
  `ranks` = ad listesi; `renk` yalnız `len(faction) == 7` ise okunur (`:40-41`).
- **Çıktı 1:** `out/factions.txt` (`:33-52`):
  - `factionsfile version 1\n`, `len(factions)\n` (`:35-36`);
  - her krallık: `"fac_<convert_to_identifier(id)> <replace_spaces(ad)> <flags> <renk_int> \n"` (`:42`; renk onaltılık
    sabitten ondalık `%d` çıkar; varsayılan `0xAAAAAA`),
  - N ilişki değeri `" %f "` ile (6 ondalıklı, matris satırı sırası = krallık sırası) + `"\n"` (`:43-45`),
  - `"%d "` `len(ranks)` + her rütbe `" %s "` `replace_spaces(rank)` (`:49-51`). **Satır sonu yok:** rütbelerden sonra
    `\n` yazılmaz; sonraki krallık başlığı aynı satırın devamına yapışır (token tabanlı biçim). Dosya sonu rütbe
    listesinin sonu + tek boşlukla biter (boşsa `"0 "`).
- **Çıktı 2:** `./ID_factions.py`: `fac_<factions[i][0]> = <i>\n` satırları + `\n\n` (`:60-65`); ID ham yazılır
  (`convert_to_identifier` yok).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/factions.txt`); Native 13.301 bayt (`decompile-x5-rapor.md:48`).
  Ayrı fixture yok.

## Çalışma sırası ve dönüşümler
`compile_relations()` (`:12-31`) → `save_factions(relations)` (`:33-52`); ikisinden önce `save_python_header()` (`:68-70`).
1. `relations` N×N `0.0` matrisi (`:13-16`).
2. Her krallık için `relations[i][i] = factions[i][3]` (coherence) (`:17-18`).
3. `factions[i][4]` içindeki her `(ad, değer)` için `factions` listesinde **tam ad eşitliği** ile aranır (`:20-25`);
   bulunamazsa `"ERROR faction not found: …"` basılır ve atlanır (`:26-27`); bulunursa
   `relations[diğer][i] = değer` ve `relations[i][diğer] = değer` (simetrik) (`:29-30`). Eşleşme döngüsü `break` etmez,
   aynı ad iki kez tanımlıysa **son** eşleşen indeks kullanılır (`:23-25`).
4. Çıktı: satır biçimleri yukarıdaki gibidir; `relations` değerleri Python float `%f` → altı ondalık (`0.000000`, `-0.050000`).

## Kritik kurallar
- **Renk özel durumu:** varsayılan `0xAAAAAA` = 11184810; `len(faction) == 7` dışında (len 8 bile olsa) varsayılan yazılır (`:39-41`).
- **Ondalık biçim:** `%f` Python 2/C double formatıdır; 6 basamak, yarımda banker's yuvarlaması C kütüphanesine bağlıdır.
- **Kaçış:** ID `convert_to_identifier`; ad ve rütbeler `replace_spaces` (boşluk+sekme→`_`); özel `'`/`-` vs. değişmez.
- **Eksik/None:** `ranks` len≤5 ise boş; ilişki listesi zorunlu (`[4]`); eksik alan `IndexError` (try/except yok).
- **Satır sonu:** Rütbe bloğu sonunda `\n` yoktur; tüm dosya akışı CRLF metin kipiyle yazılır, son satırda `\r\n` yoktur.

## Header/ortak bağımlılık
`header_factions` (`ff_always_hide_label`, `max_player_rating` → `module_factions.py:1`), `header_common` (`bignum` vb.),
`module_info`, `process_common.convert_to_identifier`/`replace_spaces`. `process_operations` import edilmez; yan dosya yok.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/factions.txt` (`kit_identity/alex.txt`); Native 13.301 bayt (`decompile-x5-rapor.md:48`).
Kit girdisi `module_factions.py:24+`: `outlaws`, `neutral`, `innocents`, `merchants`, `dark_knights`, `culture_1..6`,
`player_faction`, `player_supporters_faction`, `kingdom_1..` gibi kayıtlar, bazıları 7. alan renkle. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Rütbe sonrası yeni satır yokluğu** ve boş rütbede `"0 "` + hemen sonraki `fac_...` başlığı: "her kayıt satır
  sonuyla biter" varsayımı yanlıştır.
- Simetrik matris doldurma: ilişki listesindeki her giriş iki yönde de atanır; ileride başka kayıtta aynı çift gelirse
  son yazan kazanır; köşegen coherence ile başlar, ilişki kaydı köşegeni ezebilir (kendi kendine ilişki tanımlanırsa).
- `len(faction) == 7` tam eşitliği; `0xAAAAAA` ondalık yazımı; `%f` negatif sıfır/altı basamak.
- Eşleşme adı için `find_object` (lowercase) değil ham `==` kullanılır (`:24`); büyük/küçük harf farkı krallığı bulamaz.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma yapar.

**Tahmini maliyet:** 0,4–0,7 gün (tahmin; matris + biçim + test; kanıtsız).
