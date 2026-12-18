# XmlExtensions (15adhami/XmlExtensions)

> **Özet:** RimWorld XML patch sistemine 90'dan fazla özel `PatchOperation` (döngü, koşul, değişken, güvenli ekle/sil, DefDatabase işlemleri) ve yalnız XML ile tanımlanan mod ayarları ekleyen GPL-3.0 C# modu. Lisans nedeniyle kodu alınamaz; UW Pack'in veri patch ilkelleri ve şema tabanlı ayar/opsiyonel yama tasarımı için yalnız fikir referansıdır (P2).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/15adhami/XmlExtensions> (API doğrulaması: <https://api.github.com/repos/15adhami/XmlExtensions>, erişim 2026-12-18; `full_name=15adhami/XmlExtensions`, `archived=false`, `pushed_at=2026-11-06T01:06:20Z`, 38 yıldız, 7 fork, 2 açık issue, oluşturma 2021-07-26) |
| Son commit | 2026-11-05, `98dda55` (`git log -1`: `2026-11-05 16:58:10 -0800`, "Update to 1.7"; GitHub API `commits?per_page=1` aynı SHA, UTC 2026-11-06T00:58:10Z, `pushed_at=2026-11-06T01:06:20Z`; erişim 2026-12-18) |
| Lisans | GPL-3.0 — klonda `LICENSE` (GNU GPL v3 tam metni, "Version 3, 29 June 2007"); GitHub API `license.spdx_id=gpl-3.0` (GNU General Public License v3.0) |
| Klon | `_yerel/acikkaynakarastirma/repolar/xmlextensions/` — SHA `98dda5530448bec78ea623f01896131da5b66761` (`git clone --depth 1`, `git log -1`) |
| Dil / boyut | C# (.NET, `net10.0`); API boyut ~37.706 KB; `Source/` altında 193 `.cs`, 12.530 satır; `Source/PatchOperations/` altında 92 `.cs`; `1.7/Assemblies/` içinde derlenmiş `XmlExtensions.dll` + `.xml`; 1.2–1.7 sürüm klasörleri |
| Öncelik | **P2** — GPL-3.0 + RimWorld/Unity'ye özgü C# kodu; yalnız fikir/operatör envanteri ve ayar yerleşimi değeri var, yakın işi doğrudan açmaz |

## Ne yapar (kanıtlı)

- `README.md` (8 satır) ve `About/About.xml`: RimWorld için "XML patch operations" tabanlı modlama çerçevesi; kendisi hiçbir şey yapmaz, modculara yeni `PatchOperation`'lar ve yalnız XML patch'leriyle kullanılabilen mod ayarları verir. Paket kimliği `imranfish.xmlextensions`, desteklenen oyun sürümleri 1.2–1.7; `About/About.xml` Harmony'ye (`brrainz.harmony`) bağımlılık bildirir.
- Patch altyapısı: `Source/Core/PatchManager/` (`PatchManager.cs`, `PatchCoordinator.cs`, `PatchFilter.cs`, `XmlDocumentManager.cs`, `PatchProfiler.cs`) ve `Source/Core/ErrorManager/` (`ErrorManager.cs`, `ErrorHandler.cs`, `ErrorContext.cs`). `PatchProfiler.cs:5` stopwatch, toplam/başarısız patch sayacı tutar; `PatchOperationExtended.cs:8,64` tüm özel operasyonların ortak tabanı ve `Patch(XmlDocument)` girişidir. `Source/HarmonyPatches/` oyunun kendi `PatchOperation*` sınıflarına Harmony yamaları uygular (ör. `PatchOperation_Patch.cs`, `PatchOperationSequence_Patch.cs`, `ApplyPatches_Patch.cs`).
- Gerçek operatör kataloğu `Source/PatchOperations/` altındadır (92 dosya, 12.530 satırın önemli kısmı):
  - **Kontrol akışı** (`Control/`): `ForLoop.cs` (from/to/increment, 10.000 tur güvenlik sınırı), `WhileLoop.cs`, `IfStatement.cs`, `TryCatch.cs`, `Sequence.cs`, `Conditional.cs`, `ForEachLoop.cs`, `ForEachDescendant.cs`, `PatchByCase.cs`.
  - **Veri/değişken** (`Data/`): `CreateVariable.cs`, `AggregateValues.cs`, `EvaluateBoolean.cs`, `CumulativeMath.cs`, `GetAttribute.cs`, `GetName.cs`, `ApplyAction.cs`, `FindNodeInherited.cs`, `Translate.cs`; `Boolean/` altında `And/Or/Not/Xor/Comparison/FindMod/HasModBeenUsed`.
  - **Patch ilkelleri** (`PatchOperations/`): `PatchOperationSafeAdd/Replace/Remove/Copy`, `AddOrReplace`, `Copy`, `Insert`, `Math`, `SortList`, `EditString`, `RemoveDuplicateNodes`, `AddModExtension`, `SetName`; **DefDatabase** (`DefDatabase/`): `AddDef`, `Insert`, `Remove`, `Replace`, `SortList`, `ForEach`, `Log`, `CreateVariable`, `Conditional`.
  - **Mod ayarları** (`ModSettings/`): `SetSetting.cs:56` (`SettingsManager.SetSetting(modId, key, val)`), `UseSettings`, `UseSettingsExternal`, `OptionalPatch`, `OptionalPatchExternal`.
  - **Performans** (`Performance/`): `ApplyInDocument`, `CreateDocument`, `MergeDocument`, `StopwatchStart/Stop/Pause/Resume`, `Test`, `SetScope`.
- Yalnız XML ile ayar arayüzü: `Source/XmlObjects/Defs/SettingsMenuDef.cs:16` (`SettingsMenuDef : Def`) ve `Source/XmlObjects/Setting/UI/` altında `TabView`, `Section`, `CollapsibleSettings`, `ToggleableSettings`, `Button`, `SwitchSettings`, `Searchbox`, `SplitColumns`, `HorizontalScrollView`, `MiddleColumn`, `Text` gibi XML tanımlı UI parçaları; `Source/Windows/ModSettingsWindow.cs`, `BaseSettingsWindow.cs` ve `Source/Core/SettingsManager.cs:8` bunları oyun ayar penceresine bağlar.
- **Test yok, ortam bağımlı derleme:** klonda adı `test` geçen hiçbir klasör yok (0). `XmlExtensions.csproj` `net10.0` hedefler ve `..\..\Assembly-CSharp.dll`, `..\..\UnityStubs.dll`, `..\..\Waylith.dll` ile yerel Harmony workshop yolu (`..\..\..\..\workshop\content\294100\2009463077\1.7\Assemblies\0Harmony.dll`) referanslarını içerir; `Krafs.Publicizer` kullanır, çıktıyı doğrudan `1.7\Assemblies\` altına yazar. Yani depo, dışarıdan tek komutla derlenip test edilebilir bir kütüphane değil, derlenmiş DLL'i de taşıyan bir RimWorld mod deposudur. Ayrıntılı kullanım dokümanı repoda değil dış wiki'dedir (wiki içeriği bu incelemede açılmadı).

## Lisans ve kod alınabilir mi

- **Kod kopyalanamaz.** `LICENSE` GNU GPL v3 metnidir; GitHub API de `gpl-3.0` der. UW PolyForm-Noncommercial-1.0.0 ile GPL-3.0 copyleft'i uyumsuzdur: kaynak dosyalar, sınıflar, Harmony yamaları, ayar arayüzü kodu veya türev çevirileri UW deposuna/ikilisine alınamaz.
- Yalnız **fikir, davranış, iş akışı ve yerleşim** okunur: hangi patch ilkellerinin var olduğu, döngü/koşul/değişken modeli, "güvenli" varyantların hata yerine ne yaptığı, XML-only ayarın hangi UI parçalarına ayrıldığı, `OptionalPatch` fikri. Kaynak bağlantısı rapora yazılır; kod satırı/veri kopyalanmaz.

## UW'ye somut kazanç

- **UW Pack / veri patch dili için ilkel envanteri:** `crates/uw_patch/src/lib.rs` bugün Native girişleri için tipli bir `Patch` IR taşır (`ReplaceBody`, `Append`, `Prepend`, `ReplaceText`, `InsertOption`, `ChangeOption`, `RemoveOption`). UW Pack ve tablo/dialog/flow veri patch'leri tasarlanırken XmlExtensions'ın operatör aileleri (kontrol akışı, değişken/ifade, koleksiyon üzerinde dolaşma, `Safe*` varyantları, koşullu adım, listeyi sıralama/tekilleştirme, hedef bulunamazsa davranış) "hangi yüksek seviyeli ilkeller kullanıcıya açılacak" kontrol listesi olarak kullanılır. Bu, modcunun XML'e kaçmadan mod paketi yazması hedefinin *istenen yetenek listesini* netleştirir.
- **Ayara bağlı opsiyonel yama fikri:** `OptionalPatch`/`OptionalPatchExternal` ve `UseSettings`/`SetSetting` modeli, UW paketlerinde "mod ayarı açıkken/kapalıyken patch'i uygula veya atla" ve kullanıcıya Studio'dan sunulacak şema tabanlı ayar formu için kavramsal örnektir; `SettingsMenuDef` + `TabView/Section/Collapsible/Toggleable/Searchbox` yerleşimi Studio'nun paket/mod ayarları ekranı tasarlanırken özellik listesi olarak incelenebilir (bugün UW'de paket ayar şeması diye bir özellik bulunmuyor; bu bir aday özelliktir, mevcut bug düzeltmesi değil).
- **Hata bağlamı ve performans raporu:** `PatchProfiler` (patch sayacı, hatalı patch sayısı, süre) ve `ErrorManager/ErrorContext` fikri, `uw pack apply`/`uw check` çıktısında "hangi mod, hangi patch, kaç ms, neden başarısız" satırlarını tasarlamak için küçük bir referanstır.
- Not: `RAPOR.md` ve `notlar/09-loaders.md` bu depoyu P2 olarak "yalnız fikir/format gözlemi" başlığına koyar; bu rapor bağımsız incelemede de aynı sonuca varır.

## Maliyet (gün)

- **0,5–1 gün (yalnız referans):** `Source/PatchOperations/` ve `Source/XmlObjects/Setting/UI/` dosya adlarını/sınıf başlıklarını okuyup UW Pack tasarım notuna "aday patch ilkelleri + ayar formu öğeleri" tablosu çıkarmak. Kod alınmaz, derleme koşulmaz, test yazılmaz.
- Kodu derleyip çalıştırmak ayrıca maliyetlidir ve önerilmez: RimWorld/Unity DLL'leri, Harmony workshop yolu ve mod yükleme ortamı gerekir; repoda test yoktur.

## Riskler ve tuzaklar

- **Lisans (yüksek):** GPL-3.0; kod, sınıf adları etrafında kopya-çeviri veya "fikir" kisvesi altında satır çevirisi yapılmamalı. Harmony yamaları da aynı lisans kapsamındadır.
- **Taşınabilirlik/test:** Repoda 0 test klasörü var; `.csproj` yerel makine yollarına ve oyun DLL'lerine bağlı (`net10.0`, `Krafs.Publicizer`), bu yüzden davranış iddiaları yalnız statik kod okumasıyla sınırlıdır. "Şu operatör şunu yapar" ayrıntısı oyun içinde bu incelemede doğrulanmadı.
- **Kapsam farkı:** RimWorld XML ağacı + C# `Def`/`PatchOperation` ekosistemi; Warband'ın Module System tabloları ve `uw` sözdizimi farklıdır. Operatör adları/ayar XML'i olduğu gibi taşınamaz; yalnız yetenek listesi çıkar.
- **Bakım/sürüm:** Depo 1.2–1.7 klasörleri ve derlenmiş 1.7 DLL'i taşıyor; commit 2026-11-05 "Update to 1.7". Dış wiki bu incelemede okunmadı; README yalnız 8 satır olduğundan ayrıntılı kullanım/kenar durumları doğrulanamadı.
- **Yanlış güven:** "Güvenli" (`Safe*`) adı, hedef yokken patch'in sessizce geçtiği anlamına gelebilir; UW'de bu tür bir sessiz geçiş conflict görünürlüğünü azaltabilir; tasarımda açık rapor/uyarı tercih edilmeli (bu, kod okumasıyla değil genel ilke olarak not edilmelidir).

## Öneri

**Yalnız fikir/yerleşim referansı; şimdilik geç (P2).** İlk somut adım: UW Pack patch dili taslak envanteri çıkarılırken XmlExtensions'ın operatör aileleri (kontrol akışı, değişken, koleksiyon, güvenli varyantlar, koşullu/ayara bağlı yama) ve XML-only ayar UI parçaları tek sayfalık "istenen ilkeller / aday ayar alanları" notuna işlenir; bu notta her satırın yanına kaynak dosya adı ve bağlantı yazılır, koddan hiçbir satır/XML şeması kopyalanmaz.
