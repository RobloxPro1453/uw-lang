# process_particle_sys.py — particle_systems.txt ve ID_particle_systems.py

**Kapsam:** `build_module.bat` 15. adım (0,067 s; `DERLEME_SURESI.md:79`).
**Kaynak:** `Module_system 1.171/process_particle_sys.py:1-62`.

## Görev ve amaç
`module_particle_systems.particle_systems` listesini `out/particle_systems.txt` (sürüm 1) ve
`./ID_particle_systems.py` olarak yazar (`:28-62`). İşlem hattının en doğrudan (operand/sidecar'sız) yazıcılarındandır.

## Girdi ve çıktılar
- **Girdi:** `module_particle_systems.particle_systems`; konum sabitleri `process_particle_sys.py:5-23`:
  `0 id, 1 flags, 2 mesh, 3 parçacık sayısı, 4 life, 5 damping, 6 gravity, 7 turb_size, 8 turb_wt,
  9-10 alpha anahtarları (2 çift), 11-12 red, 13-14 green, 15-16 blue, 17-18 scale, 19 emit_box (3'lü),
  20 emit_velocity (3'lü), 21 emit_rndmness, 22 angular_speed, 23 angular_damping`.
  Kitte örnek `module_particle_systems.py:45-58` (`game_rain`, `game_snow`).
- **Çıktı 1:** `out/particle_systems.txt` (`:28-52`):
  - `particle_systemsfile version 1\n`, `len(particle_systems)\n` (`:30-31`);
  - her sistem için: `"psys_%s %d %s  "` (id ham, flags, mesh adı; sonda iki boşluk) + `"%d %f %f %f %f %f \n"`
    (parçacık sayısı int, life/damping/gravity/turb_size/turb_wt float; sonda boşluk + `\n`) (`:33-34`);
  - 5 anahtar çifti satırı (`alpha, red, green, blue, scale`): `"%f %f   %f %f\n"` (iki çift arasında **üç boşluk**) (`:25-26,35-39`);
  - emit kutusu `"%f %f %f   "` (`:40`), emit hızı `"%f %f %f   "` (`:41`), rastgelelik `"%f \n"` (`:42`);
  - açısal hız/damping: listenin uzunluğu `>= angular_speed_pos+1 = 23` / `>= angular_damping_pos+1 = 24` ise
    `"%f "` değer, değilse `"0.0 "` sabit metni (`:43-50`), sonra `"\n"` (`:51`).
- **Çıktı 2:** `./ID_particle_systems.py`: `psys_<particle_systems[i][0]> = <i>\n` (`:54-58`; ad ham, ek boş satır yok).
- **Yan dosyalar:** yok; variables/quick_strings/tag_uses okunmaz/yazılmaz.
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/particle_systems.txt`); Native 22.828 bayt
  (`decompile-x5-rapor.md:58`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_particle_systems()` → `save_python_header()` (`:60-62`). `module_info.export_dir` (`:1`);
`module_particle_systems` `header_particle_systems` sabitlerini import eder. Başka modül/ID importu yoktur.

## Dönüşümler ve kritik kurallar
- **Tüm float alanları `%f`:** life/damping/gravity/turb değerleri modülde tamsayı yazılmış olsa bile (`500`, `2`, `0`)
  `%f` altı ondalıkla basılır (`500.000000` vb.) (`:34,40-44`). Anahtarlar `(zaman, büyüklük)` 2'li demetlerdir;
  `save_psys_keys` `keys1[0],keys1[1],keys2[0],keys2[1]` sırasıyla yazar (`:25-26`): önce zaman sonra büyüklük.
- **Açısal alanların eksikliği:** 23 veya 24 alanlı kayıtta değer `%f ` ile; eksikse düz metin `"0.0 "` yazılır (`:43-50`).
  Bu "token'ın metnine bakan" ayrım X5 raporunda kayıt ayrıştırıcı için kritik bulgu olarak kayıtlıdır
  (`decompile-x5-rapor.md:145-151`).
- **Kaçış:** ID `psys_` + ham ad; mesh adı olduğu gibi; `convert_to_identifier`/`replace_spaces` yoktur.
- **Eksik alan:** 20/21'den kısa kayıtta `IndexError` (try/except yok). 19. alan (emit_box) zorunlu.
- **Boşluk deseni:** kayıt başı `"  "`, anahtar satırındaki üç boşluk, `"%f \n"` sonda boşluk; CRLF metin kipi.

## Header/ortak bağımlılık
`header_particle_systems` (`psf_always_emit`, `psf_global_emit_dir`, `psf_billboard_2d/3d`, `psf_randomize_size`,
`header_particle_systems.py:7-17`), `module_info`, `process_common` (bu dosyada kullanılan fonksiyon yok).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/particle_systems.txt` (`kit_identity/alex.txt`); Native 22.828 bayt
(`decompile-x5-rapor.md:58`). `decompile-x5-rapor.md:145-151` actions/particle_systems için "eksik kuyruk token metni"
kuralını bu iki dosya üzerinden kaydeder. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Tamsayı gibi görünen `life`/`damping` vb. `%f` ile altı ondalık; `emit_rndmness` sonrası `" \n"`; emit box/hız arasında üç boşluk.
- Açısal alanlarda "var olan `%f`" / "eksik olan `0.0`" ayrımı; konum indeksleri `emit_box=19, emit_velocity=20,
  emit_rndmness=21, angular_speed=22, angular_damping=23` olduğundan koşullar `len >= 23` ve `len >= 24`'tür (`:19-23,43,47`).
- Anahtar çifti sırası `(zaman, büyüklük)`; alpha/red/green/blue/scale sırası 9-10,11-12,13-14,15-16,17-18.
- `ID_particle_systems.py` başka modül (`module_skins.py:2`) tarafından import edilir; içerik/hazır bulunması gerekir.
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_c.rs` token-duyarlı kuyruk ayrımını okuma yönünde uygular.

**Tahmini maliyet:** 0,4–0,7 gün (tahmin; çok satırlı sabit biçim + token ayrımı + test; kanıtsız).
