# process_skills.py — skills.txt ve ID_skills.py

**Kapsam:** `build_module.bat` 4. adım (0,073 s; `DERLEME_SURESI.md:68`).
**Kaynak:** `Module_system 1.171/process_skills.py:1-32`.

## Görev ve amaç
`module_skills.skills` listesini sürüm başlığı olmayan `out/skills.txt` tablosuna ve `./ID_skills.py`'ye yazar.

## Girdi ve çıktılar
- **Girdi:** `module_skills.skills` — kayıt düzeni `(id, ad, flags, max_seviye, açıklama)`; dosyadaki konum adları
  `skill_attribute_pos=2`, `skill_max_level_pos=3`, `skill_desc_pos=4` (`process_skills.py:7-10`; kit örneği
  `module_skills.py:41-42`: `("trade","Trade",sf_base_att_cha|sf_effects_party,10,"Every level … 5%% …")`).
- **Çıktı 1:** `out/skills.txt` (`:14-21`): ilk satır yalnız `len(skills)\n` (**sürüm başlığı yok**),
  her kayıt `skl_<id> <replace_spaces(ad)> <flags> <max_seviye> <açıklama_boşlukları_alt_çizgi>\n` (`:19-20`).
  Açıklama `string.replace(desc, " ", "_")` ile yalnız boşluk değiştirilir; `%` karakterleri (`5%%` Python format
  değilse düz metin) korunur.
- **Çıktı 2:** `./ID_skills.py`: `skl_<id> = <sıra>\n` satırları + `\n\n` (`:23-28`). Burada `id` **dönüştürülmez**
  (dosyadaki `skills[i][0]` ham yazılır).
- **Fixtures:** `examples/alex` + `crates/uw_cli/tests/kit_identity/alex.txt` (`out/skills.txt` özeti);
  Native 4.412 bayt (`decompile-x5-rapor.md:69`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `save_skills()` (`:30-32`). `module_skills` `header_common`/`header_skills`
import eder; yerel kit `ID_skills.py` dosyasını zaten taşır (`Module_system 1.171/ID_skills.py`). Bu adım önceki
dosyaları okumaz, yan dosya yazmaz.

## Dönüşümler ve kritik kurallar
- Sıra: liste sırası; indeks satır numarasıdır, `ID_skills.py` bu indeksleri verir (42 satır bugünkü kit için).
- `skill[0]` ham yazılır; kit değerleri (`trade`, `prisoner_management`, `first_aid`…) zaten alt çizgili küçük harftir.
- Görünen ad `replace_spaces` (boşluk+sekme → `_`), açıklama yalnız `" "` → `_`; iki fonksiyon farklıdır.
- `desc` içindeki satır sonu yok varsayılır; varsa yazıldığı gibi (metin kipi CRLF'e çevirir) kalır.
- Hata durumu: try/except yok; 5 alandan kısa kayıt `IndexError` ile süreci durdurur. Sürüm başlığı bilerek yoktur —
  başlık eklemek bayt eşitliğini bozar.

## Header/ortak bağımlılık
`header_common` (`:2`), `header_skills` (`module_skills` üzerinden; `sf_base_att_*`, `sf_effects_party`, `skl_*`),
`process_common.replace_spaces`, `module_info`.

## Rust ile birebir eşleşme tuzakları
- **Başlık yok:** `skills.txt` doğrudan sayı satırıyla başlar (`process_skills.py:16`); diğer tabloların çoğu
  `*file version *` başlığı taşır. Ortak "her tabloya başlık yaz" yardımcısı burada kullanılmamalıdır.
- `ad` için `replace_spaces` (sekme→`_` dahil), açıklama için yalnız boşluk→`_` (`:19-20`); `%` içeren açıklamalarda
  ekstra kaçış yoktur.
- `ID_skills.py` adında `convert_to_identifier` çağrılmaz (`:26`); `save_python_header` çıktısı son `\n\n`.
- Mevcut Rust'ta yazıcı yok; okuma tarafı `uw_decomp/src/txt/records_*` içinde.

**Tahmini maliyet:** 0,2–0,4 gün (tahmin; tek tablo; kanıtsız).
