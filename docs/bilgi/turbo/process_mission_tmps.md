# process_mission_tmps.py — mission_templates.txt (spawn grupları + tetikler) ve ID_mission_templates.py

**Kapsam:** `build_module.bat` 24. adım (2,103 s; `DERLEME_SURESI.md:88`).
**Kaynak:** `Module_system 1.171/process_mission_tmps.py:1-114` (çalışan kısım `:1-67`; `:71-114` yorum içinde örnek veri).

## Görev ve amaç
`module_mission_templates.mission_templates` listesini `out/mission_templates.txt` ve
`./ID_mission_templates.py` olarak yazar (`:37-67`); her görev şablonunun spawn grubunu (en fazla 8 item override)
ve tetik listesini serileştirir. `process_operations` importu yüzünden 2,1 s sürer.

## Girdi ve çıktılar
- **Girdi:** `module_mission_templates.mission_templates` — kayıt düzeni `process_mission_tmps.py:10-15` ve
  kit yorumu `module_mission_templates.py:12-38`: `[0] ad, [1] flags, [2] types, [3] açıklama, [4] spawn grupları,
  [5] tetikler`. Her spawn grubu `entry[0..4]` beş tamsayı + `entry[5]` item_override listesi (`:27-35`).
  Tetik öğeleri `(check_obj, delay_obj, rearm_obj, koşullar, sonuçlar)` demetleridir; `trigger_check_pos=0` …
  `trigger_consequences_pos=4` sabitleri `header_triggers.py` sonundadır (dosya sonu) ve kit girdisi
  `module_mission_templates.py:39+` (`ti_val(0)`, `ti_once`).
- **Çıktı 1:** `out/mission_templates.txt` (`:37-50`):
  - `missionsfile version 1\n`, `" %d\n"` `len(mission_templates)` (baştaki boşluk, `:39-40`);
  - her şablon: `"mst_<convert_to_identifier(ad)> <convert_to_identifier(ad)> <flags> "` + `" %d\n"` types (arada çift boşluk, `:42-43`);
    `"%s \n"` `replace_spaces(açıklama)` (sonda boşluk + satır sonu, `:44`);
    `"\n%d "` `len(groups)` (boş satır + sayaç + boşluk, satır sonu yok, `:45`); her grup (`:27-35`):
    `"%d %d %d %d %d %d  "` = `entry[0..4]` + `len(entry[5])` (sonda iki boşluk), sonra her override `"%d "` (satır sonu `\n`);
    hemen `save_triggers` (`:17-25`): `"%d\n"` tetik sayısı, her tetik `"%f %f %f "` (üç interval float), koşul bloğu,
    sonuç bloğu, `"\n"`; tetik döngüsü sonunda ek `"\n"` (`:25`); çağıran ardından `"\n"` (`:49`).
- **Çıktı 2:** `./ID_mission_templates.py`: her şablon `"mst_%s = %d\n"%(mission_templates[i][0], i)` (`:52-56`);
  **ad dönüştürülmez (ham)** ve dosya sonunda ek boş satır yoktur.
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:60-67`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/mission_templates.txt`); Native 367.329 bayt
  (`decompile-x5-rapor.md:56`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → üç `load_*` → `save_mission_templates(...)` → üç `save_*` (`:58-67`).
İçeride şablon sırası liste sırası; grup ve tetik sırası da liste sırasıdır.

## Dönüşümler ve kritik kurallar
- **Validate:** grup başına `len(entry[5]) > 8` ise `"ERROR: Too many item_overrides!"` basılıp tanımsız `error()`
  çağrılır (`:28-30`) → fiilen `NameError` ile süreç durur (kitte bu dal crash'tir). `add_tag_use(tag_uses, tag_item, item_override)`
  no-op'tir (`:33`), yani override'ın item indeksine çevrilmesi burada **yapılmaz**; değerler zaten modülde sayısal gelir.
- **Kaçış:** ad `.txt`'te `convert_to_identifier`, `ID`de ham; açıklama `replace_spaces` (boşluk+sekme→`_`),
  çoklu satırlı açıklamada gerçek satır sonu varsa metin kipiyle yazılır.
- **Float biçim:** tetik üç interval alanı `%f` (ör. `ti_val(0)` → `0.000000`, `ti_once=100000000.0` → `100000000.000000`);
  bloklar `save_statement_block` biçiminde.
- **Boşluk/boş satır incelikleri:** `:45` grup sayısı öncesi `\n` (öncü boş satır); son grup yoksa tetik sayısı
  aynı satıra gelebilir (`"\n%d "` sonra `save_triggers`'ın `"%d\n"`'i). Grup satırları `\n` ile biter.
  Helper tetik sonu `\n` + çağıran `\n` → şablon sonunda iki yeni satır.
- **Eksik/None:** 6 alandan kısa kayıt `IndexError`; `len(entry[5])` 6 alanlı grup beklentisi; try/except yok.
  Boş tetik listesi `0\n` + helper `\n` + caller `\n`.
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`module_mission_templates` `header_common`, `header_operations`, `header_mission_templates`, `header_animations`,
`header_sounds`, `header_music`, `header_items`, `module_constants` import eder (`:1-8`). Özel dikkat: `header_mission_templates.py:11-13`
`ID_scenes`, `ID_items`, `ID_strings` import eder — staging'de bu ID dosyaları bulunmalıdır (kit kopyası veya önceki adımlar).
`process_mission_tmps`: `module_info`, `module_mission_templates`, `process_common`, `process_operations`
(`save_statement_block`, `add_tag_use`, `load_*/save_*`).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/mission_templates.txt` (`kit_identity/alex.txt`); Native 367.329 bayt
(`decompile-x5-rapor.md:56`). Kit girdisi `module_mission_templates.py:39+` (`defense_1`, `chase_1`, `slip_siege_fight_1`
gibi senaryolar; aynı dosyanın sonundaki yorum bloğu örnek biçimi gösterir `process_mission_tmps.py:71-114`).
Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- `ID_mission_templates.py` **ham ad** kullanır (`convert_to_identifier` yok); `.txt` başlığı ise dönüştürülmüş adı
  **iki kez** yazar. Kit kit adları küçük harf/alt çizgi olduğundan fark ayrıntıdadır.
- Grup sayısı öncesi öncü `\n`, satırsız `"%d "`; grupta altı tamsayı + iki boşluk sonra override'lar; her grup kendi satırında.
- Tetik üç intervali `%f`; `ti_once = 100000000.0` büyük değer; helper sonu + çağıran sonu iki `\n`.
- Grup check `len > 8` ve tanımsız `error()` crash'i: birebir eşitlik testlerinde 8'den fazla override beklenmez;
  Rust'ta hata olarak modellenmeli (sessiz kabul değil).
- `header_mission_templates` → `ID_scenes/ID_items/ID_strings` bağımlılığı TurboUW'de import sırası sorunu olmamalıdır
  (Rust modeli ID'yi Python importundan değil kendi tablolarından alır).
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` Python'da koşturur.

**Tahmini maliyet:** 0,8–1,2 gün (tahmin; grup + tetik + biçim incelikleri; kanıtsız).
