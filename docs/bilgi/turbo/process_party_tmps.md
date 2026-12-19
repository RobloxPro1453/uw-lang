# process_party_tmps.py — party_templates.txt ve ID_party_templates.py

**Kapsam:** `build_module.bat` 19. adım (0,083 s; `DERLEME_SURESI.md:83`).
**Kaynak:** `Module_system 1.171/process_party_tmps.py:1-47`.

## Görev ve amaç
`module_party_templates.party_templates` listesini `out/party_templates.txt` ve `./ID_party_templates.py` olarak yazar;
her şablona en fazla 6 üye kaydı ekler (eksikler `-1` ile doldurulur, 6'dan fazlası kırpılır) (`:8-41`).
`process_operations` **import edilmez** (`:3` yorumda) — hızlıdır, sidecar okumaz/yazmaz.

## Girdi ve çıktılar
- **Girdi:** `module_party_templates.party_templates` — kayıt düzeni `(id[0], ad[1], flags[2], menu[3], faction[4],
  personality[5], members[6])` (kit yorumu `module_party_templates.py:12-24`; örnek kayıtlar `:27+`).
  Üye kaydı `(troop_id, min, max, [flags?])` gibi 3 veya 4 elemanlıdır (`:8-17`).
- **Çıktı 1:** `out/party_templates.txt` (`:19-35`): `partytemplatesfile version 1\n`, `len(party_templates)\n`;
  her şablon: `"pt_<convert_to_identifier(id)> <replace_spaces(ad)> <flags> <menu> <faction> <personality> "`
  (`:25`; altı `%d/%s`), ardından üye listesi (`save_party_template_troop`, `:8-17`): üye doğruysa
  `"%d %d %d "` (troop, min, max) + `"%d "` 4. alan (yoksa `"0 "`); üye falsy ise `"-1 "` (tek token);
  liste 6'dan kısaysa kalan slotlar `0` ile çağrılıp `"-1 "` yazılır (`:32-33`); sonra `"\n"` (`:34`).
- **Çıktı 2:** `./ID_party_templates.py`: `pt_<convert_to_identifier(party_templates[i][0])> = <i>\n` (`:37-41`;
  ek boş satır yok).
- **Yan dosyalar:** yok; variables/quick_strings/tag_uses okunmaz/yazılmaz (`:44,47` yorumlu).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/party_templates.txt`); Native 5.491 bayt
  (`decompile-x5-rapor.md:60`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `save_party_templates()` (`:43-46`). `module_party_templates` `header_common`,
`header_parties`, `ID_troops`, `ID_factions`, `ID_map_icons` import eder (`module_party_templates.py:1-5`).
`find_troop` vb. bu adımda çağrılmaz; troop id'leri zaten sayısal değerlerdir.

## Dönüşümler ve kritik kurallar
- **Üye biçimi:** `troop` doğruluk (truthiness) kontrolü (`if troop:`): boş liste/demet/None/0 → `"-1 "`. Geçerli üyede
  ilk 3 tamsayı `"%d %d %d "` ve isteğe bağlı 4. tamsayı ya da `0` (`:9-15`). Yani `6` slotun her biri ya 1 token (`-1 `)
  ya da 4 token (`troop min max flags `) tüketir; yazıcı `-1`'i 4 kez tekrarlamaz.
- **6'dan fazla üye:** `len(members) > 6` ise `"Error! NUMBER OF TEMPLATE MEMBERS EXCEEDS 6 " + id` basılır ve
  `members = members[0:6]` ile **ilk 6** yazılır (`:27-29`). Hata istisna değildir, süreç devam eder; çıktının
  `len(party_templates)` başlığıyla çelişmesi yoktur (kırpma listeye değil yerel değişkene).
- **Kaçış:** ID ve `ID` dosyası `convert_to_identifier`; görünen ad `replace_spaces` (boşluk+sekme→`_`);
  menü/faction/personality tamsayı olarak yazılır (sayısal ID'ler modülde önceden çözülmüştür).
- **Hata durumu:** try/except yok; 7 alandan kısa kayıt, üye 3 elemandan kısa `IndexError`; fazla alanlar yok sayılır.
- Windows metin kipi CRLF; her şablon tek satır (üyeler aynı satırda).

## Header/ortak bağımlılık
`module_info`, `module_party_templates`, `process_common` (`convert_to_identifier`, `replace_spaces`);
`header_parties` (`pf_*` sabitleri, `module_party_templates.py:2`).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/party_templates.txt` (`kit_identity/alex.txt`); Native 5.491 bayt
(`decompile-x5-rapor.md:60`). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Slot başına token sayısı değişken:** üye varsa 4 sayı, yoksa tek `-1`; 6 slot toplamı değişken token sayısı üretir.
  Okurken "her slot 4 token" varsayan ayrıştırıcılar kit çıktısında kayar.
- 6'dan fazla üyede sessiz istisna yok; ilk 6 yazılır, stdout'a hata basılır.
- 4. üye alanı yokken `"0 "` yazılması; boş üyede hiç `0` yazılmaması (`-1 ` yeterli).
- `save_python_header` ID'de `convert_to_identifier` kullanır; çıktı dosya sonu `\n` (ekstra boş satır yok).
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma tarafında değişken slot biçimini ele alır.

**Tahmini maliyet:** 0,4–0,6 gün (tahmin; tek tablo + değişken slot + test; kanıtsız).
