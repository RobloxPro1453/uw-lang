# process_global_variables.py — global değişken numaralarını ilk atama sırasıyla belirler

**Kapsam:** `build_module.bat` 2. adım (ölçülen süre 2,018 s; `DERLEME_SURESI.md:66`).
**Kaynak:** `Module_system 1.171/process_global_variables.py:1-106`.

## Görev ve amaç
Tüm modül bloklarını sabit bir sırayla tarayıp `$` global değişkenlerinin ilk geçtiği yere göre tohum listesini
genişletir ve `variables.txt` + `variable_uses.txt` çiftini yazar (`process_global_variables.py:102-106`).
Bu sıra kayıtlı oyunlardaki global indekslerin temelidir.

## Girdi ve çıktılar
- **Girdiler:** `out/variables.txt`, `out/variable_uses.txt` (`load_variables`, `process_operations.py:144-168`);
  modül verileri: `module_triggers` (`triggers`), `module_dialogs` (`dialogs` / dosyada `sentences`),
  `module_simple_triggers` (`simple_triggers`), `module_presentations` (`presentations`),
  `module_variables` (`reserved_variables`), ayrıca `process_operations` importu üzerinden `scene_props`,
  `game_menus`, `mission_templates`, `scripts` (`process_operations.py:8-29`).
- **Çıktılar:** `out/variables.txt` (satır başına ad), `out/variable_uses.txt` (satır başına `%d` sayaç)
  (`process_operations.py:170-178`). Tablo `.txt`'i ve `ID_*` üretmez.
- **Fixtures:** `examples/alex/variables.lock` (1321 satır) + `crates/uw_cli/tests/kit_identity/alex.txt`
  `lock/variables.lock` özeti; kit tohumu `Module_system 1.171/variables.txt` 1209 satır (komut çıktısı).

## Çalışma sırası ve bağımlılıklar
`compile_all_global_vars` (`:18-99`) şu sabit sırayı kullanır; her blok `try/except` ile sarılıdır ve hata
`print` edilip devam edilir (`:22-99`):
1. `reserved_variables` — her ad `add_variable` (`:21-26`; yerel kitte dosya `reserved_variables = []`, 25 bayt).
2. `triggers` — `trigger[3]` (koşullar) ve `trigger[4]` (sonuçlar) (`:28-34`).
3. `scene_props` — her prop'un `[4]` tetik listesi, her tetiğin `[1]` bloğu (`:36-43`).
4. `dialogs` — `sentence[2]` ve `sentence[5]` (`:45-51`).
5. `game_menus` — menü giriş bloğu `[4]`, her seçenek için `[1]` ve `[3]` (`:53-62`).
6. `mission_templates` — her şablonun `[5]` tetikleri, tetik başına `[3]` ve `[4]` (`:64-72`).
7. `presentations` — her sunumun `[3]` tetikleri, tetik başına `[1]` (`:74-81`).
8. `scripts` — `func[1]` liste ise zamansız blok `func[1]`, değilse zamanlı kayıt `func[2]` (`:83-92`).
9. `simple_triggers` — `simple_trigger[1]` (`:94-99`).

Bloğun her ifadesi `compile_global_vars_in_statement`'e gider (`process_operations.py:403-414`):
ifade liste/demet değilse sadece opcode; değilse `statement[0]` opcode, `is_lhs_operation_for_global_vars`
(`lhs_operations` ∪ `global_lhs_operations` = `val_lshift/val_rshift/val_add/val_sub/val_mul/val_div/val_max/val_min/val_mod`)
ise ve ilk parametre metin ve `$` ile başlıyorsa `add_variable(ad[1:])` çağrılır (`:269-278`): var olan adın
sayacı 1 azalır, yoksa ad sona eklenir ve sayaç `-1` olur.

## Dönüşümler ve kritik kurallar
- **Numaralandırma:** İndeks = `variables` listesindeki konum. İlk kez **atama hedefi** (LHS) olan `$` adları
  tarama sırasıyla sona eklenir; okuma (`get_variable`) bu adımda çağrılmaz, sonraki adımlarda çağrılır.
- **Tohum önceliği:** `process_init` tohumu (`variables.lock` + kit tohumu) listeyi önceden doldurur; bu adım
  yalnız atama görülen yeni `$` adlarını sona ekler.
- **`reserved_variables`:** yerel kitin `module_variables.py:1` içeriği boştur; yalnız dışarıdan overlay ile
  doldurulursa işlenir.
- **Hata davranışı:** Her bölüm `try/except`'lidir; bozuk bir kayıt `"Error in ..."` + kaydı basar, sonraki
  bölümler işlenmeye devam eder (`:22-99`). `variable` adı hata dalında tanımsız olabilir (mesajda NameError riski, `:25-26`).
- **Biçim:** Windows metin kipi CRLF üretir; sayılar ondalık `%d`.

## Header/ortak bağımlılığı
`process_operations.load_variables/save_variables/add_variable`, `compile_global_vars`,
`is_lhs_operation_for_global_vars`, `lhs_operations` + `global_lhs_operations` (`header_operations.py:1431+`, `:1778-1787`),
`header_common` (`bignum`, sabitler; `module_*` importlarıyla gelir).

## Entegrasyon testi
`uw build examples/alex` sonrası `out/variables.txt` satır sırası `examples/alex/variables.lock` ile aynıdır
(`kit_identity/alex.txt` `lock/variables.lock` özeti; `build.rs:644-661`). Ayrı küçük fixture yoktur.
Native bayt hedefi: `decompile-x5-rapor.md:77-78` (`variable_uses.txt` 4.023 bayt, `variables.txt` 36.885 bayt).

## Rust ile birebir eşleşme tuzakları
- Tarama sırası **yazıcı adımlarının sırası değil**, yukarıdaki 9 kalemlik sabit listedir; bu düzen
  aynen korunmalıdır. TurboUW tek geçişe indirirken bu sırayı tek doğruluk kaynağı olarak kullanmalıdır.
- `add_variable` yeni kayıtta sayaç `-1` yazar (`process_operations.py:278`); `get_variable` eksik globalde ham
  `$ad` ile ekleyip `0` yazar (`:291-295`). Bu asimetri `global_variables_unused` çıktısını etkiler.
- Zamansız/zamanlı script ayrımı `type(func[1]) == list` ile yapılır (`:86-89`); tuple/list ayrımı Rust modelinde
  açık "timed" alanı olmalıdır.
- Yalnız atama hedefi LHS listesi (`lhs_operations` + 9 `val_*`) okunur; `get_variable` bu adımda çağrılmaz.
- Mevcut Rust'ta bu adımın karşılığı yok: `uw_kitrun` Python adımını koşar; `uw_decomp` yalnız `.txt` okur.

**Tahmini maliyet:** 0,5–1 gün (tahmin; sabit erişim sırası + iki dosya + golden; kanıtsız).
