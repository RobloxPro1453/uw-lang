# process_skins.py — skins.txt (yüz/ten/ses/skeleton/constraint blokları)

**Kapsam:** `build_module.bat` 9. adım (0,084 s; `DERLEME_SURESI.md:73`).
**Kaynak:** `Module_system 1.171/process_skins.py:1-105`.

## Görev ve amaç
`module_skins.skins` kayıtlarını `out/skins.txt` dosyasına **ID dosyası üretmeden** yazar (`:44-102`).
Biçim tek satırlık tablo değil, her ten için çok satırlı iç içe bloklardır (yüz anahtarları, saç/sakal listeleri,
dokular, sesler, skeleton ve kısıtlar). Yan dosya (variables/quick_strings/tag_uses) okumaz/yazmaz.

## Girdi ve çıktılar
- **Girdi:** `module_skins.skins` — kayıt demeti konumları `process_skins.py:51-76`:
  `0 ad, 1 flags, 2 body, 3 calf, 4 hand, 5 head_mesh, 6 face_keys, 7 hair_meshes, 8 beard_meshes,
  9 hair_textures, 10 beard_textures, 11 face_textures, 12 voices, 13 skeleton, 14 scale`,
  isteğe bağlı `15 blood_particles_1, 16 blood_particles_2, 17 constraints` (yoksa 0/0/boş).
  Kit örneği `module_skins.py:131-147` (`skins = [` başlığı; `man` kaydı).
- **Çıktı:** `out/skins.txt` (`:44-102`):
  - `skins_file version 1\n`, `len(skins)\n` (`:46-49`);
  - **Kesme davranışı:** `len(skins) > 16` ise `skins = skins[0:15]` (15 kayıt tutulur, 16 değil) (`:47-48`).
    Bu kural danışılan 1.171 dosyasında birebir böyledir; neden/niyet belgede yazılı değildir.
- **Fixtures:** `examples/alex` + `crates/uw_cli/tests/kit_identity/alex.txt` (`out/skins.txt`); Native 5.792 bayt
  (`decompile-x5-rapor.md:70`). Ayrı fixture yok.

## Blok yazım sırası ve biçim
Her ten için (satır referansları `process_skins.py`):
1. `"%s %d\n %s %s %s\n"` → ilk satır `ad flags`, ikinci satır ` body calf hand` (`:78`). Adlar ham (dönüştürme yok).
2. `" %s %d "` → `head_mesh` ve `len(face_keys)` (`:79`); her yüz anahtarı için
   `"skinkey_%s %d %d %f %f %s "` = `skinkey_<convert_to_identifier(face_key[4])> face_key[0..3] replace_spaces(face_key[4])`
   (`:80-81`); ardından `"\n%d\n"` `len(hair_meshes)` (`:82`).
3. Saç mesh'leri: her biri `" %s "` (`:83-84`); sonra `"\n %d\n"` `len(beard_meshes)` (baştaki boşluk, `:85`);
   her sakal mesh'i `"  %s\n"` (iki boşluk + satır sonu, `:86-87`); sonra ek `"\n"` (`:88`).
4. Doku blokları (`write_textures`, `:32-36`): `" %d "` uzunluk + her öğe `" %s "` + `"\n"`; sırayla
   `hair_textures`, `beard_textures` (`:89-90`). Ham adlar.
5. Yüz dokuları (`write_face_tex`, `:17-30`): `" %d "` uzunluk; her kayıt `(ad, renk, hair_mats, [hair_colors])`
   için `" %s %d %d %d "` (`tex[0]`, `tex[1]`, `len(tex[2])`, `len(tex[3])` varsa yoksa 0); `hair_mats` her öğe
   `replace_spaces` ile `" %s "`; `hair_colors` her öğe `" %d "`; blok `"\n"` ile biter (`:25-30`).
6. Sesler (`write_voices`, `:38-42`): `" %d "` uzunluk + her `(int, ad)` için `" %d %s "` + `"\n"`.
7. `" %s %f "` `skeleton_name`, `scale` (`:93`); `"\n%d %d\n"` `blood_particles_1`, `blood_particles_2` (`:94`).
8. Kısıtlar: `"%d\n"` `len(constraints)` (`:95`); her kısıt için `"\n%f %d %d "` (`constraint[0]`, `constraint[1]`,
   `len(constraint)-2`) ve `i_pair > 1` olan her çift için `" %f %d"` (`constraint[i_pair][0]`, `[1]`) (`:96-100`);
   tüm kısıtlardan sonra tek `"\n"` (`:101`).

## Kritik kurallar
- **Yerel `replace_spaces`:** dosya `process_common`'ı import eder ama `:13-14`'te aynı adlı **yalnız boşluk** çeviren
  fonksiyonu yeniden tanımlar (sekme değişmez, küçültme yok). Yüz anahtarı adı (`face_key[4]`) hem ID hem görünen etiket
  olarak kullanılır: ID `convert_to_identifier(face_key[4])` (küçültme+dönüşüm), etiket yalnız boşluk→`_`.
- **Kurallar:** `constraint` elemanları en az 2 başlık + çiftler; `constraint[1]` int, çiftler `(float, int)` beklenir.
- **Eksik alan:** İsteğe bağlı 15–17 yoksa 0/0/boş kullanılır; ek alanlar yok sayılır (`:68-76`).
- **Hata durumu:** try/except yok; 15 alandan kısa kayıt/bozuk `face_key` `IndexError`.
- **ID dosyası yoktur:** `ID_skins.py` diğer adımlarca üretilmez/aranmaz; kit bu adımla ID yazmaz.
- Windows metin kipi CRLF; `\n`'ler satır sonu olur.

## Header/ortak bağımlılık
`header_skins` (`voice_*`, `skf_*`, `module_skins.py:1`), `module_skins` `ID_particle_systems`'ı import eder
(`module_skins.py:2`; `blood_particles` indeksleri liste değilse sayısal sabitler olarak gelir) → staging'de
`ID_particle_systems.py` önceden bulunmalıdır. `module_info`, `process_common` (yerel `replace_spaces` gölgeler).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/skins.txt` (`crates/uw_cli/tests/kit_identity/alex.txt`); Native 5.792 bayt
(`decompile-x5-rapor.md:70`). Kit girdisi `Module_system 1.171/module_skins.py:131+` (insan + at tenleri, çok sayıda
saç/sakal mesh'i ve yüz dokusuyla çok satırlı blok örneği). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- `len(skins) > 16` iken `[0:15]` kesmesi (16 yerine 15) — "en fazla 16" diye düzeltilmemelidir; kit davranışı budur.
- Çok sayıda farklı boşluk deseni: satır başı tek/çift boşluk, `\n%d` öncesi boşluk (`:82,85`), yüz anahtarında
  sonda boşluk, doku bloklarında baştaki `" %d "`, `constraint` öncesi `"\n%f ..."`. Hepsini tek `writeln!` şablonuna
  indirgemek byte farkı doğurur.
- `face_tex` `len(tex)` kontrolü: 4. alan (hair_colors) yoksa 0 yazılır; `hair_mats` elemanları `replace_spaces`'ten geçer,
  doku adları geçmez.
- `scale` `%f` altı ondalık; skeleton adı ham; adlar/body/calf/hand `convert_to_identifier`'dan geçmez.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt` içinde skings okuyucusu varsa da yazma yönü ayrıca kurulmalıdır.

**Tahmini maliyet:** 0,75–1,25 gün (tahmin; çok bloklu iç içe biçim + test; kanıtsız).
