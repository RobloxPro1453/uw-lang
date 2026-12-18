# cuellius/module-system-plus-plus

> **Özet:** TaleWorlds Module System `.py` dosyalarını gömülü CPython (3.3+) üzerinden derleyen C++14 deneysel alternatif derleyici (ModuleSystem++); 2019'da durmuş, Apache-2.0, testi yok. UW için yalnız teşhis (diagnostic) kapsam listesi, kaynak kullanımı ve isim gizleme (obfuscation) fikirleri verir; kod alınabilir olsa da Rust emitter'ının yerine geçmez.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/cuellius/module-system-plus-plus> |
| Son commit | 2019-01-05, `2ef10ef` (GitHub API `pushed_at=2019-01-05T08:12:44Z`, `commits` Link son sayfa=9, `archived=false`, `stars=3`, `forks=1`, `default_branch=master`; klon `git log -1`: `2019-01-05 11:12:43 +0300`, yazar Jan, "Adding ability compile troops' items with imods."; erişim 2026-12-18) |
| Lisans | Apache-2.0 — `LICENSE` 201 satırlık Apache License 2.0 tam metni; GitHub API `license.spdx_id=Apache-2.0` |
| Klon | `_yerel/acikkaynakarastirma/repolar/module-system-plus-plus/` — SHA `2ef10effda8a638a4267ea432232c62fae11e6a6` (`git log -1`; mevcut `--depth 1` klon doğrulandı) |
| Dil / boyut | C++14 (6 `.cpp`/`.h` çifti + `cMS.cpp`; 3.394 satır C++), 16 dosya, 0,11 MB; VS projesi + `compile.sh` |
| Öncelik | **P2** — 2019'dan beri bakımsız, test yok, Python 3.3+ zorunlu, performans iddiası doğrulanmamış; yalnız teşhis/obfuscation/kaynak raporu fikri (notlarda P1 diye geçiyor; gerekçeli karar P2) |

## Ne yapar (kanıtlı)

- **Gömülü CPython ile iki geçişli derleme:** `ModuleSystem` kurucusu `Py_Initialize()` çağırıp `sys.path`'e giriş yolunu ekler (`ModuleSystem.cpp:72-83`). `Compile()` önce 1. geçişte `ID_*.py` dosyalarını üretir, `Py_Finalize()` + yeniden `Py_Initialize()` sonrası 2. geçişte modül listelerini okuyup `.txt` çıktılarını yazar (`ModuleSystem.cpp:125-137`); `-skip-id-files` 1. geçişi atlar (`:127`). `AddModule` `module_*` Python modüllerinden listeleri alır (`:350-408`); `DoCompile` 27 modülü sırayla yükler (`:257-283`), `-compile-data` ile `flora_kinds`, `skyboxes`, `ground_specs` de eklenir (`:285-290`, `:322-327`).
- **Komut satırı** (`cMS.cpp:20-68`): `-strict`, `-skip-id-files`, `-list-resources`, `-hide-global-vars`, `-hide-scripts`, `-list-obfuscated-scripts`, `-hide-dialog-states`, `-hide-tags`, `-compile-data`, `-list-unreferenced-scripts`, `-no-warnings`, `-rusmod_rebalanser`, `-in-path`, `-out-path`. Çıkış yolu verilmezse `module_info.export_dir` kullanılır (`ModuleSystem.cpp:196`); derleme süresi ölçülüp yazdırılır (`:181-187`).
- **Çıktı yazıcıları** (`ModuleSystem.cpp:292-331`): strings, skills, music, animations, meshes, sounds, skins, map_icons, factions, items, scenes, troops, particle_systems, scene_props, tableaus, presentations, party_templates, parties, quests, info_pages, scripts, mission_templates, menus, simple_triggers, triggers, dialogs, postfx, quick_strings, global vars (`variables.txt`). Diyalog durumları `dialog_states.txt`'e yazılır (`:696-722`). `@metin` quick string'leri otomatik `qstr_...` kimliği alır (`:553-589`).
- **Teşhisler (asıl değerli kısım):** yinelenen kayıt (`:375-378`), tanınmayan kimlik/önek (`:422-424`, `:449-450`), atanmamış/kullanılmayan yerel değişken (`:505-509`, `:513-517`, `:2249-2252`), 128'den fazla yerel değişken (`:521`), 16'dan fazla operand (`:2268-2272`), try bloğu derinliği sıfır değil (`:2247`), atanmamış/kullanılmayan global değişken (`:332-336`), referanssız script (`:338-346`), `cf_` olmayan script'in başarısız olabilmesi (`fails_at_zero`, `:1719`, `:2286-2291`); `-strict` hataları (WL_ERROR) ölümcül yapar (`:612`).
- **İsim gizleme / kullanım raporları:** `-hide-scripts` script adlarını `script_<i>` yapar, `game_` ve `wse_` önekleri korunur (`:1696-1703`); `-list-obfuscated-scripts` ile `obfuscated_scripts.txt` geri eşleme tablosu yazılır (`:1682`, `:1698`). `-hide-global-vars` → `global_var_<i>` (`:925-930`); `-hide-dialog-states` → `state_<i>` (`:741-752`); `-hide-tags` operandlardaki üst bit tag'ini kaldırır (`:393-394`). `-list-resources` → `resource_usage.txt`: Mesh, Material, Skeleton Model, Body, Skeleton Animation türlerinde kullanım sayıları (`:167-179`, `GetResource` `:462-480`).
- **Test yoktur:** depoda test/CI dosyası yok; yalnız `compile.sh` (Linux g++ `-std=c++14 -O2`, `python3-config --includes/--ldflags`, `compile.sh:1-5`) ve `ModuleSystemPlusPlus.vcxproj` var. README (`README.md:1-11`) performansın "birkaç kat" yüksek olduğunu ve Python 3.3+ gerektirdiğini söyler; ölçüm/kanıt sunmaz.
- **Kod kokuları/hatalar (kopyalarken tuzak):** `:227` `if (!(m_flags * MSF_OBFUSCATE_GLOBAL_VARS))` bitwise AND yerine çarpma kullanır — obfuscation dışında herhangi bir bayrak set edildiğinde `variables.txt` uyumluluk okuması atlanır. `:573` `_itoa` Win32'e özgü (POSIX'te `compile.sh` ile derlenmez); `:439` `ssize_t` için POSIX header'ı gerekir. `:2286-2288` `m_operation_depths[opcode & 0xFFFFFFF]` sınır kontrolü yoktur (dizi 8192). `WriteDialogs` `:776` ulaşılamaz bir uyarıdır. `-rusmod_rebalanser` (`:1045-1065`) derleyiciye gömülü mod-özel zırh denge formülüdür.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (Apache-2.0).** `LICENSE` Apache 2.0 tam metnidir, API `Apache-2.0` doğrular. UW PolyForm-Noncommercial-1.0.0 ile uyumlu izin verici lisanstır: C++ dosyalarından parça alınırsa dosya başında/commit'te telif + Apache-2.0 lisans bildirimi ve değiştirilmiş dosyalarda değişiklik belirtilmesi gerekir; `NOTICE` dosyası yoktur.
- Ancak kod gömülü CPython C API'sine ve C++14'e bağlıdır; UW'nin Rust emitter'ına doğrudan taşınabilecek anlamlı bir parça yoktur. Lisans gereği zorunluluk olmamakla birlikte **kod kopyalamak yerine fikir/teşhis listesi almak** daha doğrudur; kopya çıkarılırsa (ör. `resource_usage.txt` yazım mantığı) Apache atfı açıkça yazılmalıdır.

## UW'ye somut kazanç

- **`uw_check` / `uw_diag` teşhis kapsamı:** yukarıdaki 9 kontrol (yinelenen kimlik, tanınmayan kimlik/önek, atanmamış/kullanılmayan yerel/global değişken, referanssız script, `cf_` olmayan başarısız script, try derinliği, operand sayısı, yerel değişken sınırı) `uw check`'in mevcut diyagnostik kümesiyle karşılaştırılıp eksikler UW'nin kendi `uw_diag`/`uw_check` kuralları olarak eklenebilir. `-strict` davranışı (uyarının hataya dönüşmesi) `uw check --strict` tasarımına referanstır.
- **Varlık kullanım raporu:** `-list-resources` çıktısı (mesh/materyal/iskelet/gövde/animasyon kullanım sayıları) `uw assets` / Studio Varlık Denetimi için "hangi BRF kaynağı kaç kez kullanılıyor, hangisi kullanılmıyor" raporu fikri verir; gerçek envanter UW atlasından (`uw_atlas`) üretilir.
- **Obfuscation tasarım notu:** `-hide-scripts/-hide-global-vars/-hide-dialog-states/-hide-tags` ve geri eşleme tabloları, ileride `uw pack` için isteğe bağlı isim gizleme tasarımına örnek olabilir (oyunun beklediği `script_<i>`/`global_var_<i>` biçimi, `game_`/`wse_` ve `str` istisnaları, save/script uyumluluğu riski). Varsayılan kapalı ve ayrı bir ROADMAP işi olmalıdır.
- **Staging/çıktı düzeni:** `-in-path`, `-out-path`, `-skip-id-files`, `-compile-data` ve `Data/` altına flora/skybox/ground_specs yazımı, `uw_kitrun` çıktı yerleşimi ve Data dosyaları için karşılaştırma noktasıdır.
- **Ters örnek (Perspektif Anayasası dersi):** `-rusmod_rebalanser` gibi mod-özel bayraklar genel amaçlı derleyiciye gömülmemelidir; UW'de böyle bir ihtiyaç modcunun `features/*.uw` kodu olarak kalır.

## Maliyet (gün)

- **Referans okuma + teşhis listesi çıkarma: 0,5 gün** — bu rapordaki listeyi `crates/uw_check` / `uw_diag` mevcut kurallarıyla karşılaştırmak; kod alınmaz.
- **UW'ye eksik genel kontrolleri ekleme (bu repodan bağımsız): 1-2 gün** — her kural için birim testi; kod UW'nin kendi motorunda yazılır.
- **Obfuscation/kaynak raporu tasarımı: 0,5 gün**; uygulama ayrı ROADMAP işi olarak 2-4 gün.
- **Depoyu derleyip çalıştırma: 0 gün önerilmez** — CPython header/link, Python 3.3+ gerektirir; test ve doğrulama yoktur, modül dosyaları Python 2.7 kitine aitken bu derleyici Python 3.3+ ister.

## Riskler ve tuzaklar

- **Bakımsız ve küçük:** son commit 2019-01-05, 9 commit, 3 yıldız; güncel Warband 1.174/WSE2 uyumu doğrulanmamış.
- **Python 3.3+ zorunluluğu:** README (`README.md:6`) Python 2.x'te çalışmayacağını açıkça söyler; TaleWorlds kiti ve mod kaynakları Python 2.7'dir. Kaynağı Python 3'te import etmek ek uyumluluk sorunları çıkarabilir.
- **Test yok, performans iddiası doğrulanmamış:** "several times higher" (`README.md:9`) ölçüm içermez.
- **Kod hataları:** `:227` bayrak çarpma hatası, `:573` `_itoa`, `:439` `ssize_t`, `:2286` sınır kontrolsüz tablo erişimi; Windows'a özgü `system("cls")` ve konsol renkleri.
- **Lisans atfı:** Apache-2.0 kodu kopyalanırsa telif/lisans/NOTICE ve değişiklik bildirimi zorunlu; atıf atlanırsa lisans ihlali olur. `-rusmod_rebalanser` gibi kod parçaları iş mantığı olarak da UW'ye uymaz.

## Öneri

**Yalnız referans (P2); kod kopyalama zorunlu değil.** İlk somut adım: `crates/uw_check`/`uw_diag` içindeki mevcut teşhisleri bu rapordaki 9 kontrolle karşılaştıran kısa bir boşluk listesi çıkar; eksik genel kontrolleri UW'nin kendi motorunda ekle (bu repodan kod taşıma). İsim gizleme ve varlık kullanım raporu fikirlerini ayrı ROADMAP/CHECKUP notu olarak yaz; derleyiciyi çalıştırmayı deneme.
