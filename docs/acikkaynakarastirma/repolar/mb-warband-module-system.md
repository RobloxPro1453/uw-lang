# int19h/mb_warband_module_system (Warband Module System 1.171 aynası)

> **Özet:** TaleWorlds'in Warband 1.171 `Module_system` ve `Module_data` ağacının 2018 tarihli, lisans belirtilmemiş bir GitHub aynasıdır; 115 Python 2 kaynağı UW deposundaki yerel `Module_system 1.171/` ile birebir aynıdır (yalnız `build_module.bat`, `module_info.py` ve yerel `.pyc` farkı var). Yeni kod/korpus/fixture kazancı yoktur; yalnız köken ve dış referans olarak durur — **P2 / şimdilik geç**, kopyalama ve bağımlılık yasak.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/int19h/mb_warband_module_system> (alt ağaç: <https://github.com/int19h/mb_warband_module_system/tree/master/Module_system%201.171>) |
| Son commit | 2018-05-26, kısa `f718b18` (`git log -1`: `2018-05-26 02:12:05 -0700`, "Add .gitignore"; GitHub API `pushed_at=2018-05-26T09:12:15Z`, `archived=false`, `default_branch=master`, 5★, dil Python, boyut 1.377 KB, oluşturma 2018-05-19; erişim 2026-12-18). `--depth 1` klonda tek commit görünür; RAPOR'daki "2 commit" bu klonda doğrulanamadı. |
| Lisans | **Belirtilmemiş / lisanssız** — GitHub API `license=null`; klonda `LICENSE`/`COPYING` yok (128 izlenen dosya: `.gitignore` + iki klasör). `Module_system 1.171/Readme.txt` yalnız `www.taleworlds.com/mb_module_system.html` adresini verir; `module_strings.py:2177` satırında "Mount&Blade: Warband Copyright 2008-2014 Taleworlds Entertainment" geçer. TaleWorlds kaynağı; **kod kopyalanamaz**. |
| Klon | `_yerel/acikkaynakarastirma/repolar/mb-warband-module-system/` — SHA `f718b182eb25ae21c3095e89bdba5d95158a682f` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | Python 2.7 (`print` deyimi, `xrange`, `string.replace`, `iteritems`); 128 izlenen dosya = 9 `Module_data 1.171` + 118 `Module_system 1.171` + `.gitignore`; 115 `.py`, toplam **155.623 satır** Python; `header_operations.py` 1.661 satır, 1.060 opcode ataması (en büyük opcode 2767) |
| Öncelik | **P2** — yerel kitteki kaynaklarla aynı, lisans yok, 1.171 ve 2018'de donmuş ayna; v0.4.0'a katkısı yok, yalnız tarihsel/köken referansı |

## Ne yapar (kanıtlı)

- **İki klasörlük resmî kit aynası:** README yerine 5 satırlık `Module_system 1.171/Readme.txt` belge sayfasını gösterir; `Module_data 1.171/readme.txt` skyboxes/flora/ground_specs `.txt` dosyalarının Python betikleriyle yeniden üretilebildiğini söyler; `Module_data 1.171/STEPS.txt` üretilen üç `.txt` dosyasını modülün `Data/` klasörüne kopyalamayı ve `ground_spec_codes.h` değişirse motorun yeniden derlenmesini ister.
- **`Module_system 1.171/` (118 dosya):** `header_*.py`, `module_*.py`, `process_*.py`, `ID_*.py`, `variables.txt`, `build_module.bat`, `Readme.txt` ve `module_info.py`dan oluşur. `build_module.bat` sabit sırayla **29** `python process_*` adımını çağırır (`process_init` → `process_global_variables` → … → `process_postfx`); `process_line_correction.py` ve `process_tags_unused.py` depoda vardır ama `.bat` içinde **çağrılmaz** (AGENTS'taki "asla çalıştırılmaz" tuzağıyla tutarlı).
- **Opcode ve operand biçimi:** `header_operations.py` içinde `ad = sayı` biçimli 1.060 opcode ataması vardır (`call_script = 1`, `try_end = 3`, `try_begin = 4`, `try_for_range = 6` …; en büyüğü 2767). `header_common.py` multiplayer event sabitlerini ve `reg0`…`reg65` için `opmask_register|N` maskelerini tanımlar. `process_operations.py`: `get_id_value` (satır 32) `str/itm/trp/fac/...` etiketlerini tablolara çözer; `process_param` (satır 365) `$` global, `:` yerel, `@` quick-string parametrelerini maske kodlarıyla kodlar; `save_statement` (satır 387) `"opcode len operands..."` yazar; `save_statement_block` (satır 416) başarısız olabilecek işlem (`cf_` öneki), iki kez kullanılan `store_script_param` ve 128'den fazla yerel değişken için uyarı basar; `save_simple_triggers` (satır 467) trigger bloğunu yazar.
- **Tablo başlıkları ve bit paketleme:** `process_scripts.py` `scriptsfile version 1\n` + script sayısı + ad (veya float) + statement block yazar; `process_items.py` `itemsfile version 3\n` yazar, her item'da `itm_` satırı ve `get_weight/get_abundance/get_head_armor/get_body_armor/get_leg_armor/get_difficulty/get_hit_points/get_speed_rating/get_missile_speed/get_weapon_length/get_max_ammo/get_thrust_damage/get_swing_damage` ile bit-paketli stat kelimesini açar; `process_troops.py` `troopsfile version 2\n` yazar, envanteri 64 slota `-1 0` ile tamamlar, 4×8-bit attribute + level bitlerini, 10-bit (`0x3FF`) proficiency döngüsünü, 32-bit skill kelimelerini ve 64-bit face key kelimelerini serileştirir.
- **`Module_data 1.171/` (9 dosya):** `Flora_kinds.py`, `Skyboxes.py`, `Ground_specs.py` betikleri; bunların ürettiği `flora_kinds.txt`, `skyboxes.txt`, `ground_specs.txt`; motor tarafı için `ground_spec_codes.h`; `STEPS.txt` ve `readme.txt`.
- **Yerel kitle karşılaştırması (bu incelemede koşuldu):** `git diff --no-index --stat "Module_system 1.171" "_yerel/acikkaynakarastirma/repolar/mb-warband-module-system/Module_system 1.171"` yalnızca `build_module.bat` ve `module_info.py` dosyalarının değiştiğini, ayrıca yerel kitte 11 adet `.cpython-312.pyc` dosyası bulunduğunu gösterdi; bunların dışındaki tüm kaynaklar (115 `.py` dâhil) aynıdır.

## Lisans ve kod alınabilir mi

- **Kopyalanamaz.** GitHub API lisansı `null`; klonda lisans dosyası yok; README metinleri yalnız TaleWorlds adresine yönlendiriyor, hiçbir izin/lisans beyanı içermiyor. Lisans belirsiz kuralı gereği fikir/davranış/format gözlemi dışında hiçbir şey alınamaz.
- İçerik ayrıca **TaleWorlds'in telifli 1.171 modül sistemi ve Native modül verisidir** (`module_strings.py:2177` telif satırı); ayna sahibi int19h bu içeriği lisanslamamıştır. Bu nedenle `.py`, `.txt`, `header_*` veya `module_*` dosyaları UW deposuna kopyalanamaz, public test fixture/corpus yapılamaz, yeniden dağıtılamaz.
- Yalnızca yerel, salt-okunur karşılaştırma ve bu rapordaki kaynak bağlantısı kullanılabilir; UW'nin yerel kiti zaten aynı kaynakları içerdiğinden bu depoya ihtiyaç da yoktur.

## UW'ye somut kazanç

- **Doğrudan kod, korpus veya fixture kazancı yoktur:** kaynak dosyalar UW deposundaki yerel `Module_system 1.171/` klasörüyle aynıdır; bu ayna yeni bir 1.174 dosyası ya da fark bilgisi getirmez.
- **Yerel doğrulama (dolaylı):** `uw_emit`, `uw_decomp` ve TurboUW biçim işleyicilerinin 1.171 davranışı (1.060 opcode ve maske kodları, `itemsfile version 3`, `troopsfile version 2`, `scriptsfile version 1` gibi başlıklar, bit-paketli item/troop alanları) zaten yerel kitle karşılaştırılabilir; bu repo buna ek bir şey katmaz.
- **Dış ortam referansı sınırlı:** belge veya commit'te kaynak bağlantısı verilebilir; ancak lisanssız olduğu için bulut CI'da otomatik indirilip test fixture'ı olarak kullanılması uygun değildir.
- **1.174 farkı:** Bu ayna 1.171 olduğundan hedef 1.174 kit ile farkları buradan doğrulanamaz; esas olan UW'nin yerel kitidir.

## Maliyet (gün)

- **0 gün** (bu inceleme yaklaşık 10 dakika). Klon tek seferlik inceleme içindir; bağımlılık, uyarlama veya fixture entegrasyonu önerilmez.
- İleride 1.171–1.174 fark tablosu istenirse bu iş 0,5 günlük mekanik `git diff` çalışmasıdır ve yerel kitle yapılır; bu depoya bağlı değildir.

## Riskler ve tuzaklar

- **Lisanssızlık ve TaleWorlds telifi:** Yeniden dağıtım, fixture veya koddan türetme hukuki risk taşır; "GitHub'da yayınlanmış" olması lisans sayılmaz.
- **Sürüm kayması:** 2018 tarihli 1.171 aynası, hedef kit 1.174 ile aynı değildir; buradaki davranış hedef sürüm için kanıt sayılmaz.
- **Resmî ayna değil:** GitHub açıklaması "(mirror)", 5 yıldız; son commit 2018-05-26, 8 yıldır güncellenmemiş; arşivli değil (`archived=false`) ama bakımsız.
- **Tuzağı tekrar etme:** `process_line_correction.py` depoda mevcuttur ve `build_module.bat` içinde çağrılmaz; yanlışlıkla çalıştırılmamalıdır (proje kuralı: asla çalıştırılmaz).
- **Yerel kit kirliliği:** UW deposundaki yerel `Module_system 1.171/` klasöründe 11 adet `.cpython-312.pyc` dosyası görülmüştür (diff'te yalnız yerel tarafta); bu ajanın oluşturduğu dosyalar değildir, ancak depoya girmemelidir.
- **Shallow klon sınırı:** Klon `--depth 1` tek commit gösterir; RAPOR'daki toplam commit sayısı (2) bu klonla doğrulanamadı.

## Öneri

**Şimdilik geç / yalnız yerel salt-okunur köken referansı (P2).** İlk somut adım: bu repoyu bağımlılık, fixture veya kopyalama kaynağı yapmamak; `uw_emit`/`uw_decomp` doğrulamasını zaten var olan yerel `Module_system 1.171/` üzerinden sürdürmek. RAPOR/notlar bu aynaya P0/P1 demişti; kanıt (yerel kaynaklarla birebir aynılık + lisanssızlık + 1.171) nedeniyle bu raporda P2'ye çekildi.
