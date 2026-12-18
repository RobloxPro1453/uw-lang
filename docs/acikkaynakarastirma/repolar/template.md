# template (ChroniclesStudio/template)

> **Özet:** ChroniclesStudio'nun Warband modları için hazırladığı `src/ / assets/ / dist/ / doc/` dörtlü başlangıç şablonu; README'de MIT rozeti görünse de depoda hiç `LICENSE` dosyası yok ve GitHub lisansı `null` — bu yüzden kod/fixture alınamaz, yalnız klasör yerleşimi ve iş akışı fikri olarak bakılabilir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/ChroniclesStudio/template> (erişim: 2026-12-18) |
| Son commit | 2021-01-17, `eec8217` (GitHub API `repos/ChroniclesStudio/template`: `pushed_at=2021-01-17T16:51:47Z`, 2 yıldız, 8 commit; klon `git log -1`: `2021-01-18 00:49:59 +0800`, "unwanted files fix") |
| Lisans | **Belirtilmemiş / lisanssız (README'de yalnız MIT rozeti)** — GitHub API `license.spdx_id=null`; `/license` uç noktası 404; kökte ve ağaçta `LICENSE`/`COPYING` yok; `commits?path=LICENSE` ve `path=COPYING` 0 sonuç. `README-en.md:3` ve `README.md:3` yalnız shields.io "License: MIT" rozeti gösterir, lisans metni yok. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/template/` — SHA `eec8217a68f52a1dc27b9810bb576abf2f4a7804` (`git log -1`) |
| Dil / boyut | Python 2.7 (Mount&Blade Module System şablonu); 237 dosya (`.git` hariç), ~18,41 MB yerel, GitHub boyutu 3.829 KB; `src/`: 118 dosya ~8,38 MB (115 `.py`, 155.627 satır; `module_*.py` 7,67 MB), `dist/`: 104 dosya ~9,98 MB (33 `.txt`/`.md` + 70 `.csv`), `assets/`: 10 dosya ~0,03 MB, `doc/`: yalnız 1 `.md` |
| Öncelik | **P2** — küçük, bakımsız ve fiilen lisanssız başlangıç şablonu; yalnız yerleşim/klasör ayrımı fikri değeri taşır |

## Ne yapar (kanıtlı)

- **Amaç ve kimlik:** GitHub açıklaması "a mount and blade open source mod directory tree template"; `README-en.md:1-36` doldurulmamış bir şablon README'dir (`Welcome to # 👋`, `git clone #`, Discuss/Homepage `#`, yazar KnowsCount). README'de MIT rozeti vardır (`README-en.md:3`, `README.md:3`) ama lisans metni/dosyası hiç eklenmemiştir.
- **Dörtlü klasör yerleşimi:**
  - `src/`: 115 `.py` dosyası (8,38 MB); `header_*.py`, `ID_*.py`, `module_*.py` (Module System tablo dosyaları; `module_scripts.py` 2,4 MB civarı, `module_dialogs.py`, `module_game_menus.py`, `module_mission_templates.py` vb.), 33 `process_*.py` işlemcisi, `util_*`, `process_common.py`, `variables.txt` ve `Readme.txt` ("Mount&Blade Module System ... www.taleworlds.com/mb_module_system.html") ile `README.md`. `module_scripts.py:1` `cp1254` kodlamalıdır. Toplam 155.627 satır Python; `module_*.py` 7,67 MB'dır.
  - `assets/`: `README.md` ("Miscellaneous resources or assets should be stored here.") ve `Module_data 1.171/` altında TaleWorlds'ın `Flora_kinds.py`, `Skyboxes.py`, `Ground_specs.py`, `flora_kinds.txt`, `ground_specs.txt`, `skyboxes.txt` gibi Data dosyaları.
  - `dist/`: 33 derlenmiş tablo `.txt` (`actions.txt`, `conversation.txt`, `scripts.txt`, `troops.txt`, `menus.txt`, `mission_templates.txt` vb.) + `README.md` ("the `.txt` files after build should be stored here.") + `languages/` altında 5 dil klasörü (`cns`, `cnt`, `de`, `fr`, `tr`) her birinde 14 `.csv` (toplam 70 CSV); örnek satır `tr/game_menus.csv` "anahtar|metin" biçimindedir (`menu_start_game_0|Merhaba yabancı...`). `languages/` altında ayrıca bir `Readme.txt` vardır.
  - `doc/`: yalnız `README.md` ("documentation, tutorials and such should be stored here.").
- **Derleme betikleri:** `build_module.bat` 33 kez `python src/process_*.py` çağırır; `build_module.sh` aynı 33 adımı `python2` ile yapar; ikisi de sonunda `echo`/`pause` tarzı şablon artıkları taşır (`build_module.bat` son satırları). Bu betikler sıradan Module System 1.171 işlemci zinciridir; depodaki `dist/` çıktıları önceden derlenmiş olarak commit edilmiştir.
- **Test/CI yok:** Test klasörü, CI veya doğrulama betiği yoktur; gizli tek klasör `.git`'tir. İçerik büyük ölçüde standart Module System başlangıç tablolarıdır (kaynak `Readme.txt` TaleWorlds'ı gösterir). Derleme bu incelemede çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **Kod alınamaz.** README'deki "License: MIT" rozeti tek başına lisans vermez: kökte `LICENSE` yok, GitHub API `null`, `/license` 404, geçmişte `LICENSE`/`COPYING` commit'i yok. Bu nedenle depo hukuken **lisans belirtilmemiş** sayılır; UW PolyForm-Noncommercial-1.0.0 kuralına göre yalnız fikir, klasör yerleşimi, iş akışı ve davranış referansı alınabilir.
- Ayrıca `src/` içeriği büyük ölçüde TaleWorlds Module System şablonundan türetilmiştir; `assets/Module_data 1.171/` de TaleWorlds kit verisidir. Böyle bir içerik için ChroniclesStudio'nun MIT rozeti zaten tek başına yeterli olmazdı. `dist/` altındaki 70 çeviri CSV'si de aynı kapsamdadır; kopyalanmaz.

## UW'ye somut kazanç

- **Yerleşim/ide fikri:** `src/` (kaynak), `assets/` (ham varlıklar), `dist/` (üretilmiş çıktılar), `doc/` (belgeler) ayrımı; UW `uw new` şablonu, Studio proje açılışı ve paketleme çıktılarının kaynak ağacından ayrı bir hedefe yazılması için düzen fikri olarak not edilebilir (RAPOR'daki "UW project layout, build artifact/source ayrımı ve Windows-first packaging dizaynı" maddesi). Ancak UW'nin "klasör dayatması yok" ilkesiyle birlikte bu yalnız bir isteğe bağlı düzen örneğidir; zorunlu şablon yapılmamalıdır.
- **Çeviri klasörü fikri:** `dist/languages/<dil>/<tablo>.csv` biçiminde dil başına ayrı "anahtar|metin" dosyaları (cns, cnt, de, fr, tr) Studio çeviri paneli için dosya yerleşimi ilhamı olabilir; ancak format/şema, kayıtlar ve çeviriler bu depodan kopyalanmadan kendi tasarımımızla tanımlanmalıdır.
- **Platform çifti:** `.bat` + `.sh` ile Windows/Linux derleme girişi fikri küçük bir UX notudur. Depoda bu depoya özgü yeni bir teknoloji, algoritma veya test yapısı yoktur; asıl değer RAPOR'daki kadar küçüktür.

## Maliyet (gün)

- **~0,25–0,5 gün (inceleme/not):** Yalnız klasör yerleşimi, `dist/languages` düzeni ve build betiklerinin okunup tasarım notuna birkaç madde olarak geçirilmesi. Kod uyarlama veya bağımlılık maliyeti yoktur; lisans nedeniyle kod alımı düşünülmez.
- **Özellik işi ayrıdır:** Studio şablon/çeviri özellikleri yazılırsa UW tarafında kendi Tauri/Rust yapısıyla sıfırdan yapılır; bu depodan kod taşınmaz.

## Riskler ve tuzaklar

- **MIT rozeti yanılgısı (en kritik):** RAPOR'daki "MIT işaretli" ifadesinin tek kaynağı README rozetidir; `LICENSE` dosyası hiç olmamıştır ve GitHub API `null` der. Lisans metni olmadan rozete güvenip kopyalamak yanlıştır; raporda "MIT değil, lisanssız" diye düzeltilmiş sayılmalıdır.
- **TaleWorlds türevi içerik:** `src/` ve `assets/Module_data 1.171/` standart Module System/veri dosyalarıdır; bunların yeniden dağıtımı ayrıca kit lisansına tabidir. Bu depo "açık kaynak mod şablonu" dese de içeriği bağımsız bir açık kaynak projesi değildir.
- **Bakımsız/şablon artıkları:** Yazar bilgisi ve linkler `#`; README'ler doldurulmamış; `build_module.bat` içinde `pause`/`del` gibi artıklar var; son commit "unwanted files fix" (2021-01-17). Python 2.7 zorunluluğu ve güncellik yokluğu nedeniyle güncel bir başlangıç olarak kullanılamaz.
- **Çıktıların kaynağı belirsiz:** `dist/` çıktılarının hangi sürümle üretildiği yazmaz; golden çıktı sayılmadan önce yeniden üretilebilirlik kanıtı gerekir.

## Öneri

**Şimdilik geç / yalnız yerleşim fikri referansı; kod, CSV veya asset kopyalama.** İlk somut adım: `src/assets/dist/doc` düzeni ile `dist/languages/<dil>/*.csv` fikrini UW proje/Studio çeviri tasarım notuna 2–3 satırlık özgün madde olarak işaretlemek; ardından bu depoyu kapatmak. Lisans dosyası eklenmeden (ve TaleWorlds/üçüncü taraf içerik ayrıştırılmadan) hiçbir dosyası UW deposuna alınmamalıdır.
