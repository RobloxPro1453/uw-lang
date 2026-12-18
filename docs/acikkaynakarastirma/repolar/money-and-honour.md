# money-and-honour (ChroniclesStudio/money-and-honour)

> **Özet:** Otuz Yıl Savaşları temalı Warband modu "Money and Honour"un `src/` + `dist/` + `assets/` + `doc/` yapılı büyük Python 2.7 modül kaynağı; kökte MIT `LICENSE` var, ancak içindeki 100 kadar üçüncü taraf mod dosyası, Unsplash fotoğrafları, Polished Landscapes ve 1.171 kit verisi nedeniyle MIT yalnız ChroniclesStudio'nun özgün kısmı için güvenilirdir — UW için yalnız sınırlı, kaynağı ayrıştırılmış referans/corpus değeri taşır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/ChroniclesStudio/money-and-honour> (erişim: 2026-12-18) |
| Son commit | 2021-02-07, `bd706ca` (GitHub API `repos/ChroniclesStudio/money-and-honour`: `pushed_at=2021-02-07T08:21:23Z`, 1 yıldız, 63 commit, `license.spdx_id=MIT`; klon `git log -1`: `2021-02-07 16:16:59 +0800`, "population count") |
| Lisans | **MIT** (repo düzeyi) — GitHub API `MIT`; kök `LICENSE:1-21` "MIT License, Copyright (c) 2021 ChroniclesStudio"; README-en.md:4-5 MIT rozeti. **Kapsam uyarısı:** üçüncü taraf dosyalar/asset'ler bu MIT beyanıyla otomatik yeniden lisanslanmış sayılamaz (aşağıya bakın). Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/money-and-honour/` — SHA `bd706ca9cdbd1f5c0786a9ecdeb40ca8046b9087` (`git log -1`) |
| Dil / boyut | Python 2.7 (Mount&Blade Module System `process_*.py` akışı) + derlenmiş `.txt` çıktıları; 329 dosya (`.git` hariç), ~47,42 MB yerel, GitHub boyutu 84.110 KB (~82 MB). `src/`: 249 dosya ~18,9 MB (216 `.py`, 217.909 satır; `module_*.py` 147.281 satır; 29 `.bak`); `dist/`: 33 dosya 6,24 MB; `assets/`: 21 dosya 22,13 MB; `doc/`: 21 dosya 0,15 MB |
| Öncelik | **P2** — gerçek ölçekte zengin mod kaynağı ve derlenmiş çıktı örneği, fakat lisans kapsamı karışık, bakımsız (2021) ve doğrudan yakın işi hızlandırmıyor |

## Ne yapar (kanıtlı)

- **Proje kimliği:** `README-en.md:3,9` "Thirty Years' War Mount&Blade: Warband mod _Money & Honour_ source code repository from Chronicles Studio", sürüm rozeti v0.1.2; `src/README.md` "# MnH-1630AD". `README-en.md:25-30` yazar olarak KnowsCount'u gösterir; README şablonu (`Welcome to #`, Discuss/Homepage `#`) kısmen doldurulmamıştır.
- **Derleme düzeni:** `build_module.bat` 33 `python src/process_*.py` adımı çağırır (`build_module.sh` aynısını `python2` ile yapar); `src/` içinde 33 `process_*.py` işlemcisi vardır ve `src/Readme.txt:1-5` "Mount&Blade Module System ... www.taleworlds.com/mb_module_system.html" der. `src/process_common.py:1-21` eski Python 2 `string.replace` kalıbını kullanır; `module_scripts.py:1-13` `cp1254` kodlamalıdır. `dist/` altında 32 derlenmiş `.txt` + `module.ini` vardır; `dist/scripts.txt` "scriptsfile version 1 / 823" ile başlar (823 script kaydı), `dist/scripts.txt` 1.649.127 bayttır. `dist/` içine kaynakla birlikte derlenmiş çıktılar da commit edilmiştir.
- **Kaynak içeriği:** `src/` içinde 216 `.py` dosyası vardır: `header_*.py`, `ID_*.py`, `module_*.py` (ör. `module_scripts.py` 2.501.796 bayt, `module_dialogs.py` 1.433.498 bayt, `module_mission_templates.py` 857.592 bayt, `module_game_menus.py` 671.642 bayt, `module_presentations.py` 765.057 bayt), `process_*.py`, `util_*.py`, `variables.txt` ve 29 eski `.bak` dosyası. Ayrıca 96 dosya `module_/header_/ID_/process_/util_` dışı önek taşır: `formations_*`, `formAI_*`, `freelancer_*`, `gpu_*`, `KAOSBank_*`, `KAOSPolitical_*`, `modmerger_*`, `pbod_*`, `tournament_*`, `trees_*`, `yael_*` gibi mod eklentileri.
- **Üçüncü taraf izleri (kanıtlı):** `src/Readme.txt` resmi TaleWorlds Module System metnidir; `src/modmerger_readme.txt:1-5` "ModMerger version 0.2.5 ... by sphere"; `doc/README_formations_mod.txt:1-6` "Formations and AI Mods by Motomataru ... formations_*.py, formAI_*.py"; `doc/` içinde başka yazarların readme'leri vardır (`README - DMK Mod Source Kit.txt`, `TPE Readme 1.5.doc`, `yael_minimods/`, `wooden_scene_props_pack_Adorno_1.2/`, `Medieval_Fantasy_Props_Pack_by_Adorno_1.1/`, `Custom_troop_trees/`, `pcamp_readme.txt`, `lancerAI_DDFE.txt`). `src/module_scripts.py` içinde Native script'lere atıflar ve mod blokları vardır; `doc/` altında toplam 20 dosya/readme bulunur (`doc/README.md` yalnız "documentation, tutorials and such should be stored here." der).
- **Varlıklar (assets):** `assets/` 21 dosya 22,13 MB'dır: 7 adet `birmingham-museums-trust-*-unsplash.jpg` (Unsplash fotoğrafı; toplam ~22 MB), `user_interface_b.dds`, `Module_data 1.171/` (TaleWorlds'ın "Mount&Blade Warband Module 'Data' Files" kit dosyaları: `Flora_kinds.py`, `Skyboxes.py`, `flora_kinds.txt`, `ground_specs.txt` vb.), `Polished Landscapes/` (`flora_kinds.txt`, `ground_specs.txt`, `PL_readme.txt`). `PL_readme.txt` içinde açıkça "Don't use this mod/objects/textures in other projects/mods without my permission" yazar — bu dosyalar repo MIT'inden bağımsızdır.
- **Test/CI:** Depoda test klasörü, CI veya otomatik doğrulama yoktur; gizli tek klasör `.git`'tir. Derlemenin bu incelemede çalıştırılıp doğrulandığı iddia edilmez; GitHub `pushed_at` 2021'dir, bakım yoktur.

## Lisans ve kod alınabilir mi

- **Repo düzeyi MIT, ancak dosya bazında temiz değil.** Kök `LICENSE` MIT'tir ve GitHub API `MIT` doğrular; ChroniclesStudio'nun kendi özgün dosyaları atıf + lisans bildirimiyle alınabilir/uyarlanabilir. Ancak:
  - `src/` içindeki TaleWorlds Module System'den gelen işlemci/başlık dosyaları, Motomataru formations/formAI, sphere ModMerger, yael minimods, KAOSBank/KAOSPolitical, pbod, freelancer, gpu, tournament, trees gibi üçüncü taraf modlardan gelen 100 kadar dosya ve bunların readme'leri için MIT yeniden lisanslama yetkisi görünmez;
  - `assets/Polished Landscapes/PL_readme.txt` açıkça izin olmadan yeniden kullanımı yasaklar; Unsplash fotoğrafları kendi lisansına tabidir (Unsplash lisansı bu incelemede doğrulanmadı); `assets/Module_data 1.171/` TaleWorlds kit verisidir;
  - `doc/` içindeki diğer yazar readme'leri ve `.doc` dosyaları da aynı şekilde kapsam dışıdır.
- **Pratik kural:** UW'ye yalnız açıkça ChroniclesStudio'ya ait olduğu kanıtlanabilen özgün dosyalardan, MIT atfı ve lisans metni korunarak kod alınabilir. Kaynağı belirsiz üçüncü taraf `.py`, asset ve readme'lerden yalnız **fikir/davranış/format gözlemi** yapılır; kopyalanmaz. Karışık kök ağacı toplu "MIT modül korpusu" diye UW testlerine/deposuna alınmamalıdır.

## UW'ye somut kazanç

- **Büyük ölçekli `uw_decomp` / `uw roundtrip` test hedefi (sınırlı):** Gerçek bir Warband modunun hem Python 2.7 kaynağı (`src/` 217.909 satır) hem de derlenmiş `.txt` çıktıları (`dist/` 32 tablo dosyası, ör. 823 script'lik `scripts.txt`, 1,65 MB) yan yana durur. Bu, 1.171/1.172 modül derleyicisinin ürettiği `.txt` biçimlerinde `crates/uw_decomp` / `uw roundtrip` çıktısını gözlemlemek için zengin bir yerel örnektir. Lisans karışıklığı nedeniyle depoya fixture olarak commit edilmeden, yalnız yerel salt-okunur deneme girdisi olarak kullanılmalı; kopyalanacaksa yalnız ChroniclesStudio'ya ait özgün dosyalar ve MIT atfıyla.
- **Üçüncü taraf mod desenleri için fikir kaynağı:** `formations_*` / `formAI_*` / `freelancer_*` / `KAOS*` / `pbod_*` gibi eklentilerin `module_*.py` dosyalarına girintili `try_begin`/script blokları, `modmerger` entegrasyonu ve `ID_*` bağımlılıkları; UW'nin mod birleştirme/patch tasarımında "modlar başka modların tablolarına nasıl müdahale ediyor?" sorusunun gerçek örneğidir (yalnız davranış incelemesi).
- **Proje yerleşimi:** `src/` (kaynak + derleme betikleri), `dist/` (üretilmiş tablolar + `module.ini`), `assets/`, `doc/` ayrımı ve Windows `.bat` / Linux `.sh` çift betiği; `uw` proje düzeni ve paketleme tasarımı için küçük bir emsaldir (RAPOR'daki "modern project-layout" notu).
- **Hangi eksik kapanır:** Yeni crate veya komut gerektirmez; test korpusu çeşitliliği ve mod birleştirme tasarımına örnek sağlar. P2 kalmasının nedeni, lisans ayrıştırma maliyeti ve bakımsızlığıdır.

## Maliyet (gün)

- **~1–2 gün (sınırlı, salt-okunur deneme + kaynak ayrıştırma):** `src/` dosyalarını "ChroniclesStudio özgün" / "üçüncü taraf" / "TaleWorlds kit" diye ayırmak ve `dist/` çıktıları üzerinde `uw_decomp`/`roundtrip` karşılaştırmasını yerel olarak koşmak. Tam korpus entegrasyonu, fixture üretimi veya Python 2.7 derleyicisini yeniden koşturmak önerilmez; `build_module.bat` Python 2.7 ve kit işlemcilerine bağımlıdır.
- **Asıl özellik işi ayrıdır:** `uw_decomp`/`roundtrip` gibi mevcut araçların bu gibi modlarla uyumluluğu ayrı mühendislik maddesidir; bu depo yalnız örnek girdi sağlar.

## Riskler ve tuzaklar

- **MIT yanılgısı (en kritik):** Kök `LICENSE` MIT olsa da içerik derleme: TaleWorlds Module System metni, 100 kadar üçüncü taraf mod dosyası, Unsplash fotoğrafları, Polished Landscapes'in açık "izin yok" notu ve 1.171 kit verisi. "MIT damgalı, her şeyi alırız" yaklaşımı hak ihlali riski doğurur; dosya bazlı provenance şarttır.
- **Bakımsız ve kirli ağaç:** 29 `.bak` dosyası, 2021'de donmuş commit geçmişi, `cp1254` kodlamalı Python 2 dosyaları, doldurulmamış README şablonu, `assets/README.md`'nin yalnız şablon cümlesi olması. `dist/` çıktılarının hangi kaynak/araç sürümüyle üretildiği commit'te açık değildir; "golden çıktı" sayılmadan önce yeniden üretilebilirliği ayrıca kanıtlanmalıdır.
- **Derleme bağımlılığı:** Betikler doğrudan `python`/`python2` çağırır; UW deposunda kitin Python 2.7'si yalnız staging kopyasında `-B -E -s` ile çalıştırılır kuralı geçerlidir. Bu depoyu derlemek için UW kit klasörüne yazılmamalı, staging kopyası kullanılmalı ve bu incelemede olduğu gibi derleme zorunlu tutulmamalıdır.
- **Büyük medya:** Git geçmişi ~82 MB; `.jpg` ve `.dds` gibi dosyalar UW testleri için gereksizdir, çekilmez.

## Öneri

**Yalnız referans + sınırlı, kaynağı ayrıştırılmış yerel corpus denemesi; toplu kod/fixture alma.** İlk somut adım: `src/` ve `assets/` için kısa bir provenance listesi çıkarmak (ChroniclesStudio özgün mü, üçüncü taraf mod mu, TaleWorlds kit mi); ardından yalnız özgün/izinli dosyalarla veya hiç kopyalamadan `dist/` tablolarını `uw_decomp`/`roundtrip` için yerel salt-okunur girdi olarak bir kez denemek. Üçüncü taraf mod dosyaları, Unsplash/Polished Landscapes varlıkları ve `Module_data 1.171/` asla UW deposuna alınmaz.
