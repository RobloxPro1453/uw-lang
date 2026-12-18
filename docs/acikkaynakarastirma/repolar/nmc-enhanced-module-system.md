# NMC Enhanced Module System

> **Özet:** Warband Module System 1.153 kaynağını ModMerger 2.01 ile 9 ayrı modun dosyalarında birleştiren, tek günde 3 commit'le yüklenmiş Python 2.7 örnek mod deposu. README'si iskelet, lisansı yok; kod/asset kopyalanamaz, yalnızca read-only çakışma senaryosu gözlemi olarak sınırlı değeri var.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/Aprilarius/NMC-Enhanced-Module-System> |
| Son commit | 2026-06-22, `4a1ad83` (GitHub API `pushed_at=2026-06-22T18:37:57Z`, `created_at=2026-06-22T18:23:51Z`; toplam 3 commit aynı gün: `24f96c9`, `750ad91`, `4a1ad83`; `git log -1`: `2026-06-22 22:33:24 +0400`; erişim 2026-12-18; `archived=false`, `stars=3`, `size=2038 KB`, varsayılan dal `main`) |
| Lisans | **Belirsiz / lisanssız** — GitHub API `license=null`, `/license` uç noktası HTTP 404; `Readme.md` "See LICENSE and third-party credits" diyor ama klonda `LICENSE` dosyası yok (`git ls-files` 189 dosya; API `license.spdx_id` boş). |
| Klon | `_yerel/acikkaynakarastirma/repolar/nmc-enhanced-module-system/` — SHA `4a1ad83f3c1df88e84c95532c3446bc9b4940161` (`git log -1`) |
| Dil / boyut | Python 2.7 (modmerger.py içinde `except ValueError, IndexError:` sözdizimi); `git ls-files` 189 dosya, toplam ~12,65 MB; kök dizindeki `.py` dosyaları toplam 214.641 satır; 31 `module_*.py`, 9 etkin moda ait 58 `{mod}_*.py`, `header files/` 29, `ID files/` 23, `process files/` 34 dosya; `mods_active` 9 mod, `mod_components` ~30 bileşen. |
| Öncelik | **P1** — v0.5 birleştirme/çakışma senaryoları için sınırlı tasarım referansı. RAPOR/notlar P0 diyor; ancak lisans yokluğu, iskelet README, tek günlük 3 commit ve test/CI yokluğu nedeniyle **P0'a düşürüldü** (aşağıda gerekçe). |

## Ne yapar (kanıtlı)

- Klasik kit hattını kullanır: `build_module.bat` önce `header files/`, `ID files/` ve `process files/` klasörlerini köke kopyalar, ardından `process_init.py`'den `process_postfx.py`'ye 30+ `process_*.py` betiğini `python` ile çalıştırır ve geçici dosyaları siler. `module_info.py` içindeki `export_dir` kişisel makineye sabit yoldur (`F:/SteamLibrary/.../Modules/NMC/`); UW gibi bağımsız bir derleyici değil, kitin Python 2.7 iş akışının kendisidir.
- Birleştirme çatısı ModMerger'dır: `modmerger_header.py:4` `modmerger_version = 201`; aynı dosyada `mod_components = [...]` listesi animasyonlardan variables'a ~30 bileşen adı sayar. `modmerger_options.py:26` `mods_active` listesi şu 9 modu etkinleştirir: `freelancer`, `trees`, `health_regen`, `pbod`, `formations`, `formAI`, `tournament`, `gpu`, `mcc` (bazıları yorumla açıklanmış: Killer Regeneration 1.1, Pre-Battle Orders & Deployment 0.92, Motomataru formations, Tournament Play Enhancements 1.5d, Custom Character Creation). `mods_process_order` bileşen başına farklı sıra tanımlar.
- `modmerger.py` çalışma modeli bellidir: `modmerge_(modcomp_name, orig_objects)` (`:88`) her etkin mod için `{mod}_{component}` modülünü içe aktarır ve `modmerge_{component}(orig_objects)` fonksiyonunu çağırır; `modmerge_items`, `modmerge_generic`, `modmerge_generic2`, `modmerge_100`, `modmerge__` (eski sürüm uyumluluğu), `modmerge(var_dict, modcomp_name=None)` (`:269`) gibi ortak yardımcılar vardır. `module_scripts.py:68236-68244` tipik eklenmiş bloğu gösterir (`modmerger_start version=201 type=2` … `modmerge(var_set)` … `modmerger_end`); kökteki 31 `module_*.py` dosyasında bu işaretten bulunur.
- Mod içeriği orijinal `module_*.py` dosyalarına elle gömülmek yerine kendi önekli dosyalarındadır: örneğin `pbod_scripts.py`, `formations_presentations.py`, `freelancer_dialogs.py`, `tournament_troops.py`, `gpu_scripts.py`, `mcc_presentations.py`, `formAI_scripts.py`, `trees_scripts.py`, `health_regen_scripts.py` (9 önek × 58 dosya). Her biri kendi `modmerge_*` fonksiyonunu tanımlar; farklı modların aynı `module_*.py` bileşenine ekleme yapması, yinelenen hook/sabit/slot sorunlarını görünür kılan gerçek bir ModMerger örneğidir.
- Depoda test, CI veya doğrulama betiği yoktur; `Readme.md` iskelet metindir ("Project description...", "Features ...", "List all original mod and asset authors here", "See LICENSE and third-party credits"). `Readme.txt` vanilya Warband notu, `modmerger_readme.txt` ise eski ModMerger 0.2.5 README'sidir; kod ise `modmerger_version = 201`. RAPOR/notlardaki "ModMerger 2.01'in 29 hook'la entegre edildiğini belgeliyor" ifadesi klondaki README'de **doğrulanamadı**; kanıtlanan tek şey kodda sürüm 201 ve `mod_components` listesidir.
- Depo geçmişi yüzeyseldir: GitHub API'ye göre 3 commit de 2026-06-22 tarihlidir (`24f96c9` Initial commit → `750ad91` Initial release → `4a1ad83` Update README). README'yi düzelten commit'in `Readme.md`'yi placeholder'a çevirip çevirmediği klon `--depth 1` olduğu için ayrıca incelenmedi; bugünkü hâli kanıttır.

## Lisans ve kod alınabilir mi

- **Hayır — kod, mod dosyaları ve assetler kopyalanamaz.** GitHub API `license=null` döndürür, `/license` 404 verir ve klonda `LICENSE` dosyası yoktur; README'nin "See LICENSE" ifadesi var olmayan bir dosyaya işaret eder. UW PolyForm-Noncommercial-1.0.0 kuralı gereği lisansı belirsiz kaynaktan yalnızca **fikir, iş akışı, davranış ve yerleşim** gözlemi yapılabilir.
- Depo ayrıca başka yazarların modlarını (Freelancer, PBOD, Formations, FormAI, Tournament, GPU, MCC, Trees, Health Regen vb.) ve Warband kit dosyalarının türevlerini içerir; README'deki üçüncü taraf atıf listesi boş bir yer tutucudur. Bu bileşenlerin izinleri ayrıca doğrulanamaz.
- UW deposuna fixtures/korpus/golden dosyası olarak **tek dosya bile eklenmez**. Yerel gitignored klon yalnızca elle okuma/inceleme içindir; testler bu klona bağımlı kılınmaz.

## UW'ye somut kazanç

- **Kod katkısı yok; sınırlı tasarım girdisi.** UW'nin gelecek çok modlu birleştirme/paket (UW Pack) veya ModMerger uyumluluğu gündeminde, bu depodaki ModMerger 2.01 `mods_active` + `mods_process_order` + `modmerge_{component}` sözleşmesi, "aynı bileşene birden çok mod eklediğinde hangi çakışma sınıfları doğar?" sorusuna somut bir örnek sağlar:
  - aynı mod kimliğinin iki kez etkinleştirilmesi / etkin olmayan modun sessizce atlanması (`mod_is_active`, `mod_get_process_order`),
  - bileşen başına sıralama farkı (`mods_process_order`) ve birleştirme sırasının sonucu değiştirmesi,
  - iki modun aynı `module_constants.py` sembolünü / aynı ID'yi / aynı script hook'unu eklemesi (`module_constants` için `from {mod}_constants import *` yaklaşımı),
  - `modmerger_start … type=2` bloklarının yinelenmesi ve kurulum/başlatma sırası.
- Bu sınıflar, `uw_check`/`uw_lower`/`uw_emit` tarafında ileride yazılacak çakışma tanıları ve entegrasyon testleri için **senaryo listesi** olarak kullanılabilir; ancak bu listeden herhangi bir kaynak/asset alınmaz. Birleşik modun gerçekten çalıştığına dair kanıt (oyun deneyi, derleme logu, test) depoda bulunmadığından "çalışan referans davranış" olarak da güvenilmez.
- UW'de karşılık gelen somut yer: `crates/uw_check` (ad ve biçim doğrulama, çakışma tanıları ileride), `crates/uw_emit`/`uw_lower` (hook/ID/slot üretimi), Studio'da mod birleştirme/çakışma raporu. Bu repodan bağımsız olarak bu senaryolar UW'nin kendi dilinden yazılmalıdır.

## Maliyet (gün)

- **0 gün uygulama işi; 0,5-1 gün isteğe bağlı read-only senaryo çıkarımı.** `modmerger_header.py`/`modmerger_options.py` + 9 modun dosya adları ve `modmerge_*` tanımlarını okuyup çakışma senaryosu listesi çıkarmak yarım gün. Kodu entegre etmek lisanen mümkün değil; derlemeyi çalıştırmak Python 2.7 + 1.153 kit gerektirir ve UW'nin ihtiyacı için gereksizdir (ayrıca `export_dir` sabit yol).
- Korpus olarak kullanmak istenirse: lisans yokluğu nedeniyle **mümkün değil**; izin alınsa bile tek günlük yüklemenin doğruluğu ayrı doğrulama ister.

## Riskler ve tuzaklar

- **Lisans belirsizliği/üçüncü taraf hakları:** README "See LICENSE" dese de dosya yok; 9 üçüncü taraf modun izinleri ve orijinal Warband kit türevi dosyalar belirsiz. Kod/asset kullanımı hukuken riskli.
- **Düşük olgunluk/provenans:** Depo 2026-06-22'de oluşturulmuş, aynı gün 3 commit, 3 yıldız, README placeholder. Resmî NMC kaynağı mı yoksa hızlı bir yükleme mi olduğu commit geçmişinden doğrulanamaz; bakım/issue geçmişi yok.
- **Doğrulanmamış "çalışan birleşik mod":** Test/CI/log yok; `Readme.txt` vanilya notu; modmerger README'si 0.2.5 diyor, kod 201. RAPOR'daki "29 hook" gibi ayrıntılar klon README'sinde yok.
- **Eski teknoloji:** Python 2.7 sözdizimi, sabit `F:/SteamLibrary/...` çıktı yolu, Windows `.bat`; modern ortamda doğrudan çalıştırılamaz.
- **Rapor notuyla çelişki:** RAPOR/notlar bu repoyu "ModMerger'in 29 hook'la entegre edildiğini belgeliyor" diye anıyor; bu iddia klonda kanıtsız. Bir rapor/plan bu repoya dayanacaksa önce README'nin geçmiş sürümü GitHub commit `750ad91` üzerinden ayrıca doğrulanmalıdır (bu incelemede yapılmadı).

## Öneri

**P1 — yalnız referans; kod/asset alma, şimdilik ayrı iş açma.** İlk somut adım: yerel gitignored klonda `modmerger.py`, `modmerger_header.py` ve `modmerger_options.py` okunarak yukarıdaki çakışma sınıflarının (yinelenen mod kimliği, bileşen sırası, constants/ID/hook çakışması) kısa bir senaryo listesi çıkarılması; bu liste ancak UW'de çok modlu birleştirme/paket işi gündeme gelince kullanılır. Bu repodan UW deposuna hiçbir dosya kopyalanmaz ve test korpusu olarak bağlanmaz.
