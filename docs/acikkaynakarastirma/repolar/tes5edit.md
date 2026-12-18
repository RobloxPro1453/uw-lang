# TES5Edit (xEdit)

> **Özet:** Bethesda oyunları (Oblivion → Starfield) için eklenti (plugin) düzenleme ve çakışma çözme aracı xEdit'in resmi deposu; MPL-2.0, Delphi/Pascal, yaklaşık 240 MB. Çakışma taksonomisi (`TConflictAll` / `TConflictThis`), ModGroups kural dili, yükleme sırası karşılaştırıcısı, LCS kayıt farkı, kullanıcı `Edit Scripts` betikleri ve log çözümleyici iş akışlarıyla UW Pack/Mod Merger çatışma görüntüleyici tasarımı için en zengin referanstır; **MPL-2.0 nedeniyle kodu kopyalanamaz**, yalnız fikir/iş akışı/yerleşim okunur.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/TES5Edit/TES5Edit> |
| Son commit | 2026-12-18, `cf35f0bb` (`git log -1`: 2026-12-19 00:47:57 +1000 = 2026-12-18 14:47:57 UTC, "Ask the island union's container for NAVI's island…"; GitHub API `pushed_at`: 2026-12-18 15:22:32 UTC; erişim 2026-12-18) |
| Lisans | MPL-2.0 — GitHub API `license.spdx_id = MPL-2.0`; klon `LICENSE.txt:1-3` "Mozilla Public License Version 2.0" |
| Klon | `_yerel/acikkaynakarastirma/repolar/tes5edit/` — SHA `cf35f0bb28d1de4b9a14a26b0f393860d0a002be` (`git log -1`, `rev-parse HEAD`); `--depth 1` klonu başarılı |
| Dil / boyut | Pascal/Delphi; GitHub API size 246.439 KB (~240 MB); `Core/` altında 49 `.pas` (en büyük `wbImplementation.pas` ~1,3 MB, `wbInterface.pas` ~1,1 MB, `wbDefinitionsSF1/FO76/FO4/TES5/Common` veri birimleri); 919★, 186 fork; default dal `dev-4.1.6`; 6.710 commit (RAPOR §1, `notlar/08-skyrim.md:25`) |
| Öncelik | **P1** — çatışma/fark/yükleme-sırası UX ve bastırma profili için zengin tasarım referansı; kod alınamaz (MPL) ve Delphi ağır bir araçtır, UW Pack/çatışma görüntüleyici tasarımı yaklaşınca okunur. (RAPOR'da P0 işaretli; gerekçe: v0.5 tasarım referansı.) |

## Ne yapar (kanıtlı)

- **Kimlik ve kapsam:** README: "xEdit by ElminsterAU. The editing and conflict-resolution tool for Bethesda game plugins - Oblivion through Starfield." (`README.md:1-3`); yazarlar/bakımcılar (`README.md:5-17`); Quick Auto Clean / cleaning guide bağlantıları (`README.md:54-58`); online dokümantasyon `tes5edit.github.io/docs/` (`README.md:65-71`). Depo kökünde `xEdit` (ana uygulama, `xEdit/xeMainForm.pas` ~761 KB), `Core` (kayıt/çakışma/yükleme-sırası motoru), `BSArch`, `xDump`, `Sniff`, `xLODGen` araçları ve `Build/Edit Scripts/` vardır.
- **Çakışma modeli (iki eksen):** `Core/wbInterface.pas:322-350`:
  - `TConflictAll = (caUnknown, caOnlyOne, caNoConflict, caConflictBenign, caOverride, caConflict, caConflictCritical)` — kayıt düzeyi genel durum.
  - `TConflictThis = (ctUnknown, ctIgnored, ctNotDefined, ctIdenticalToMaster, ctOnlyOne, ctHiddenByModGroup, ctMaster, ctConflictBenign, ctOverride, ctIdenticalToMasterWinsConflict, ctConflictWins, ctConflictLoses)` — hücre/sütun katkısı; `ctConflictWins`/`ctConflictLoses` kazanan/kaybeden ayrımı, `ctHiddenByModGroup` bastırma.
  - `Core/wbConflict.pas:12-17` `TwbConflictEntry` (Stamp, Epoch, ConflictAll, ConflictThis); `:21-65` `TwbConflictView` önbelleği ve görünüm seçenekleri (`QuickShowConflicts`, `OnlyMasterAndLeafs`, `ModGroupsEnabled`, `AlignArrayElements`, `AlignArrayLimit`, `Hidden`); `:53-54` `NodeDatasForMainRecord` / `LevelForMainRecord`; `:67-84` `TwbRowCopyPlan` (satır kopyalama/uygulama planı; `RequiredMasters`, `TargetsWithMasters`, `Apply`).
- **ModGroups (gürültü bastırma / sıra kuralı):** `Core/wbModGroups.pas:25-36` `TwbModGroupItemFlag = (mgifOptional, mgifIsTarget, mgifIsSource, mgifForbidden, mgifIgnoreLoadOrderAlways, mgifIgnoreLoadOrderInBlock, mgifValid, mgifValidChecked, mgifHasFile)`; `:40-55` `TwbModGroupItem` (dosya adı, modül, CRC32'ler, doğrulama mesajları). Depo kökündeki `modgroups.md` (`ModGroups Support for Load Order Rule Derivation`) biçimi belgeler: eklentiye özel `PluginName.modgroups` ve genel `modgroups.txt`, INI bölümleri, `[flags]filename[:crc32,…]` sözdizimi, `+` opsiyonel, `!` yasak, `{` blok üyesi, `}` sırayı yoksay, `-` hedef/kaynak değil, `@` yalnız hedef, `#` yalnız kaynak (`modgroups.md:1-50`). Formlar: `xEdit/xeModGroupEditForm.pas`, `xEdit/xeModGroupSelectForm.pas`.
- **Yükleme sırası karşılaştırıcısı:** `Core/wbLoadOrder.pas:38-74` `_ModulesLoadOrderCompare`: blueprint bayrağı → resmi sıra (`miOfficialIndex`) → Creation Club sırası (`miCCIndex`) → ESM/plugins.txt sırası (`miPluginsTxtIndex`) → tarih/saat (`miDateTime`) → ad (`CompareText`) → pointer (son çare deterministik tie-break). `LoadModules` sınıfı (`:23-26`).
- **Kayıt farkı (diff):** `Core/wbDiff.pas:3-43` başlık: Angus Johnson `TDiff` bileşeni, "longest common subsequence" / Myers O(ND) algoritmasıyla iki tamsayı dizisini (hash'lenmiş metin satırları) karşılaştırır; `ckNone, ckAdd, ckDelete, ckModify` (`:71`). Not: bileşen başlığı ayrıca kendi "freeware" koşullarını taşır (`:11-21`), MPL'ye ek katman.
- **Kullanıcı betikleri:** `Build/Edit Scripts/` altında 171 `.pas` dosyası; örnekler: `Conflict Status.pas`, `Detect conflict between elements.pas`, `Check for errors.pas`, `Check for circular previous INFOs.pas`, `Apply filter for cleaning.pas`, `Change load order of FormID.pas`, `Skyrim - Clean edge links in navmeshes.pas`, `Skyrim - Check script properties.pas` (dosya adları klondan).
- **Log / yardımcı formlar:** `xEdit/xeLogAnalyzerForm.pas` (~22 KB log çözümleyici), `xEdit/xeLocalizationForm.pas`, büyük test altyapısı `xEdit/xeTestControlPoints.pas` (~611 KB) + `xEdit/xeTestHost.pas` (~51 KB). Kayıt tanımları oyun başına ayrı birimlerdedir: `wbDefinitionsTES5.pas` (~389 KB), `wbDefinitionsFO4.pas`, `wbDefinitionsSF1.pas` vb. (`Core/`).
- **Boyut notu:** Depo klonu ~240 MB ve Delphi derleme zinciri (JCL/JVCL, Project Magician, DDevExtensions; `README.md:73-90`) gerektirir; bu inceleme kodu çalıştırmadan dosya/birim analiziyle yapıldı.

## Lisans ve kod alınabilir mi

- **MPL-2.0 — kod kopyalanamaz / bağımlılık yapılamaz.** GitHub API `MPL-2.0`; `LICENSE.txt:1-3` "Mozilla Public License Version 2.0". UW politikası (README > Lisans kuralı): GPL/LGPL/AGPL/MPL gibi copyleft'lerde yalnız fikir, davranış, iş akışı, yerleşim ve format gözlemi; kaynak bağlantısı verilir. `src/` altındaki hiçbir `.pas` kopyalanmaz.
- **Ek engeller:** `Core/wbDiff.pas:11-21` TDiff bileşeninin kendi freeware şartları; `External/` altındaki üçüncü taraf Delphi bileşenleri ayrı lisanslar; `Build/Edit Scripts/*.pas` dosyaları da depo lisansı kapsamındadır.
- **Belge de kopyalanmaz:** `modgroups.md` ve `README.md` depo içinde MPL kapsamındadır; kavramlar (opsiyonel/yasak/blok/CRC32, kural dosyası fikri) kendi sözcüklerimizle yeni bir UW tasarım notuna yazılır, metin kopyalanmaz.

## UW'ye somut kazanç

- **Çatışma görüntüleyici tasarımı (UW Pack / Mod Merger):** UW'de tek-mod override zaten var (`override`, `native()`, `new`, `extend`; `crates/uw_patch/src/lib.rs:35-92`, `native.lock` `crates/uw_cli/src/native_guard.rs:1-17`), fakat çok modlu "kazanan override" ve çatışma sınıflandırması yok. xEdit'in iki eksenli modeli doğrudan kavramsal şablon olur:
  - kayıt geneli: `OnlyOne` / `NoConflict` / `Benign` / `Override` / `Conflict` / `ConflictCritical`;
  - hücre/katkı: `IdenticalToMaster` / `Override` / `ConflictWins` / `ConflictLoses` / `HiddenByModGroup`.
  Bu, `notlar/08-skyrim.md:9` ve RAPOR §1'deki "override her zaman zararlı çatışma değildir; çatışma raporu ile çözüm/patch ayrı iş akışlarıdır" ilkesini somutlaştırır.
- **Bastırma profili (modgroups fikri):** Yazar/kullanıcı tanımlı kural dosyasıyla bilinen uyumlu override zincirlerini raporda "bilinen/benign" göstermek veya gizlemek; opsiyonel/yasak/blok üyeleri, dosya CRC32 parmak izi. UW karşılığı: `uw.toml` yanında ayrı, sürümlenebilir bir `conflicts.toml`/profil dosyası — "kazananı değiştirmez, yalnız raporu yorumlar" ilkesi korunarak. (Kod/format kopyalanmaz, kavram uyarlanır.)
- **Yükleme sırası tie-break zinciri:** xEdit'in resmi sıra → CC → plugins.txt → tarih → ad → pointer zinciri gibi, UW Pack'te de deterministik ve belgelenmiş bir tie-break sırası (ör. temel/yerleşik paket önce → bağımlılık → ad alfanümerik → açık `uw.toml` sıra anahtarı) tasarlanabilir; böylece `uw deps`/Pack çıktısı makineden makineye değişmez.
- **Uygulama planı / provenance:** `TwbRowCopyPlan`'ın "hangi alanlar hangi dosyaya, hangi master'lar gerekli" ön hesabı; UW'nin deklaratif patch'inin `uw.lock`/Pack çıktısına yansıyan "kim hangi kaydı hangi alandan değiştirdi" izi için kavramsal örnek.
- **Log çözümleyici:** `xeLogAnalyzerForm.pas` oyun loglarını hata/opcode/script zincirine göre gruplayıp kaynağa bağlar; UW'de `uw log` zaten `rgl_log.txt` satırlarını opcode + script zinciri + `LINE NO` ile `sourcemap.json` üzerinden `.uw` satırına eşler (`crates/uw_cli/src/log.rs:1-40`). xEdit'in log görünümü, UW log/raporuna "gruplanmış özet + öneri" eklemek için UX örneği.
- **Kullanıcı betikleri:** `Edit Scripts` ile kullanıcıların güvenli senaryolar çalıştırması (conflict status, check for errors, load order değiştirme). UW'de bunun doğal karşılığı UW dili + `uw.toml`/pack kurallarıdır; ayrı bir "script dili" eklenmemeli (Perspektif Anayasası: mekanik/kelime eklenmez).
- **Not:** xEdit dokümanı otomatik merged patch'in her çatışmayı çözmediğini açıkça söyler (`notlar/08-skyrim.md:58`); UW'de "rapor/öneri" ile "otomatik patch" ayrı tutulmalı, otomatik birleştirme yalnız açıkça test edilmiş türlerde opt-in olmalı.

## Maliyet (gün)

- **1–2 gün:** Yalnız tasarım/UX çıkarımı — çatışma taksonomisi, bastırma dosyası şema taslağı, çatışma görüntüleyici kolonları (mod sütunları, kazanan, hücre durumu, provenance) ve log görünümü için 1–2 sayfalık tasarım notu. **Kod uyarlaması 0** (MPL + Delphi + Bannerlord/Skyrim plugin modeli farkı). xEdit klonu yalnız referans olarak `_yerel/` altında durur, CI'ya girmez.

## Riskler ve tuzaklar

- **Lisans:** MPL-2.0 + `wbDiff` freeware şartları + `External/` üçüncü taraf bileşenleri; ekip için "bakılır, kopyalanmaz" kuralı yazılı olmalı. `modgroups.md` metni de olduğu gibi alınmamalı.
- **Model farkı:** Bethesda plugin modeli (FormID, master zinciri, ESP/ESM/ESL, GRUP/record/field) ile Warband modülü (tek modül, Python tablo listeleri, `.txt` çıktı) kökten farklıdır. `ConflictCritical`, "required masters" gibi kavramlar UW'ye ancak "deklaratif patch/alan çakışması" düzeyinde soyutlanabilir; "record merge" motoru doğrudan port edilemez.
- **Yanlış güven:** ModGroups "birleştirme sonucu" değil, rapor gürültüsünü azaltan bir varsayımdır; UW'de kullanıcı bastırma profilini yanlış kurarsa gerçek bir çakışma gizlenebilir. Profilde "neden bastırıldı + kaynak" alanı zorunlu olmalı.
- **Araç ağırlığı:** ~240 MB klon, Delphi 13 + JCL/JVCL derleme zinciri; UW CI'ında çalıştırılamaz, yalnız okuma.
- **Doküman repo dışında:** Kullanıcı dokümanı `tes5edit.github.io` ayrı sitedir; bu raporda çekirdek iddialar klon kaynak dosyalarına dayanır, web dokümanlarına değil.

## Öneri

- **Yalnız referans** — P1. İlk somut adım: UW Pack/çatışma görüntüleyici için tek sayfalık tasarım notu — (1) kayıt/hücre çatışma durumu terimleri (kopyalamadan kendi adlarımız: `TekKaynak`, `Uyumlu`, `Override`, `Cakisma`, `Kritik`), (2) kullanıcı bastırma profili şeması (`modgroups` kavramları: opsiyonel/yasak/blok/CRC32), (3) "çatışma raporu ≠ otomatik merge" kuralı ve `uw.lock` provenance alanları. Kod yazılmaz; meclis/Pack tasarımına girdi olur.
