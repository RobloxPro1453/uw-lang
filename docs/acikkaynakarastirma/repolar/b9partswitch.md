# blowfishpro/B9PartSwitch

> **Özet:** Kerbal Space Program'da parça "subtype" (mesh, kaynak, node, doku/materyal, modül ayarı) değiştirme eklentisi; **LGPL-3.0** olduğu için kodu alınamaz. UW'ye doğrudan bağımlılığı yoktur; değerli olan üç fikirdir: (a) bir tanımı sonradan gelen modların seçeneklerle genişletip kullanıcıya seçim sunması, (b) yamasız/geri alınabilir işlem (transaction) durum makinesi, (c) ConfigNode → nesne eşleyen bildirimsel ve test edilmiş bağlama katmanı. 2022'de donmuş master ucuyla **P2** referanstır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/blowfishpro/B9PartSwitch> (API açıklaması: "A Kerbal Space Program plugin designed to implement switching of part meshes, resources, and nodes") |
| Son commit | 2022-10-26 (commit `2022-10-27T06:19:14Z`), `e282eb1` (`git log -1`; `commits/master.atom` aynı; canlı `git ls-remote` HEAD aynı; GitHub API `pushed_at=2024-09-03T21:18:13Z`, `archived=false`, `stars=56`, `default_branch=master`; `pushed_at` başka dallardaki itmeleri yansıtıyor — API dal listesinde `1.3_stuff`, `SwitchInFlightActionGroups` vb. var, master ucu `e282eb1`; erişim 2026-12-18) |
| Lisans | **LGPL-3.0** — `LICENSE` "GNU LESSER GENERAL PUBLIC LICENSE Version 3, 29 June 2007"; `README.md` "License: LGPL v3.0"; GitHub API `LGPL-3.0` ("GNU Lesser General Public License v3.0") |
| Klon | `_yerel/acikkaynakarastirma/repolar/b9partswitch/` — SHA `e282eb138340aa0ea2c2926cb48e9c6a1e408d93` (`git log -1`) |
| Dil / boyut | C# (.NET Framework 4.7.1 sınıf kütüphanesi, Unity/KSP `Assembly-CSharp` + `UnityEngine` referanslı); 205 dosya, 169 `.cs`; ana proje `B9PartSwitch/`, test projesi `B9PartSwitchTests/` (351 `[Fact]/[Theory]/[Test]`), `GameData/B9PartSwitch/` cfg'leri (DefaultTankTypes, PartInfo, 8 dil yerelleştirme, TweakScale uyumu), Ruby `spec/` (yalnız sürüm dosyası JSON denetimi) |
| Öncelik | **P2** — LGPL (kod kullanılamaz), KSP/Unity'ye özgü, master 2022'den beri sessiz; yalnız fikir/veri modeli referansı |

## Ne yapar (kanıtlı)

- Eklenti tek başına hiçbir şey değiştirmez; diğer modların parçalara seçenekli varyantlar eklemesini sağlar (`README.md`: "This mod will not change anything by itself…"). KSP 1.12.3 (build 3173) hedeflenir (`README.md`, `KSP_VERSION`: `1.12.3`), ModuleManager gerektirir; sürüm `.version` dosyası ayrı Ruby spec'iyle denetlenir (`spec/version_file_spec.rb`).
- **Ana modül:** `ModuleB9PartSwitch : CustomPartModule, IPartMassModifier, IPartCostModifier, IModuleInfo, ILinearScaleProvider` (`B9PartSwitch/PartSwitch/ModuleB9PartSwitch.cs:16`).
  - `[NodeData(name = "SUBTYPE", alwaysSerialize = true)] public List<PartSubtype> subtypes` (:26-27) — varyantlar config düğümünde tekrar eden `SUBTYPE` blokları.
  - Modül düzeyi ayarlar (:33-70): `baseVolume`, tekil/çoğul `switcherDescription`/`switcherDescriptionPlural`, `affectDragCubes`, `affectFARVoxels`, `parentID`, `switchInFlight`, `advancedTweakablesOnly`, `uiGroupName`/`uiGroupDisplayName`; kalıcı seçim `currentSubtype` (`persistent = true`, :58-69) ve editör seçicisi `currentSubtypeIndex` (:72-75); `ShowSubtypesWindow` olayı (:79) uçuş içi `PartSwitchFlightDialog` açar (`PartSwitch/PartSwitchFlightDialog.cs`). Kaynak değiştiren varyantlar `FSfuelSwitch`, `InterstellarFuelSwitch`, `ModuleFuelTanks` ile uyumsuz sayılır (:21).
- **`PartSubtype`** (`PartSwitch/PartSubtype.cs:16-...`) taban kayda göre bir **fark kümesi** taşır:
  - kimlik/açıklama: `name` (`subtypeName`), `title`, `descriptionSummary`, `descriptionDetail`, `primaryColor`/`secondaryColor`, `upgradeRequired`, `defaultSubtypePriority`;
  - listeler: `transform`, `node`, `TEXTURE` (`TextureSwitchInfo`), `MATERIAL` (`MaterialModifierInfo`), `NODE` (`AttachNodeModifierInfo`), `TRANSFORM` (`TransformModifierInfo`), `MODULE` (`ModuleModifierInfo`);
  - sayısal/fiziksel: `addedMass`, `addedCost`, `tankType` (`[UseParser(typeof(TankTypeValueParser))]`, :67-69), `volumeMultiplier`, `volumeAdded`, `volumeAddedToParent`, `percentFilled`, `resourcesTweakable`, `maxTemp`, `skinMaxTemp`, `attachNode`, `crashTolerance`, `CoMOffset`/`CoPOffset`/`CoLOffset`, `CenterOfBuoyancy`/`CenterOfDisplacement`, `stackSymmetry`.
- **Yakıt tipi (tank) modeli:** `TankSettings/B9TankSettings.cs`, `Tanks.cs`, `TankTypeValueParser.cs`; `ModuleB9PartSwitch` `CurrentTankType`, `ManagesResources`, `IsManagedResource`, `AssignStructuralTankType` (:121-129, :555-576) üzerinden kaynak kümelerini değiştirir; varsayılan tank tipleri `GameData/B9PartSwitch/DefaultTankTypes.cfg` içindedir.
- **Fishbones — bildirimsel ConfigNode bağlama katmanı:** `B9PartSwitch/Fishbones/` altında `NodeData` öznitelikleri, `NodeDataBuilder`/`NodeDataListBuilder`/`NodeDataField`, `NodeDataMappers` (`NodeScalarMapper`, `NodeListMapper`, `ValueScalarMapper`, `ValueListMapper`), `Parsers` (`ValueParser`, `ValueParseMap`, `OverrideValueParseMap`, `DefaultValueParseMap`, `EnumValueParser`, `ScaleParser`, `AttachNodeValueParser`, `PartResourceDefinitionValueParser`), dönüştürücüler `NodeObjectWrapper*`, `OperationManager`/`OperationContext` (`Operation.LoadPrefab`, `Save`…; `B9PartSwitchTests/Exemplars.cs:13-14`). Hatalar `FatalErrorHandler`, `SeriousWarningHandler`, `LockedSubtypeWarningHandler` ile raporlanır.
- **İşlem (transaction) yönetimi:** `Utils/ChangeTransactionManager.cs` — `PreInitialize / OutsideTransactionNoChangeNeeded / InTransactionNoChangeNeeded / InTransactionChangeNeeded / AfterTransactionChanging` durum makinesi; işlem içinde birden çok `RequestChange()` tek değişikliğe indirgenir, döngüsel bağımlılık `InvalidOperationException("Circular change condition detected")` ile yakalanır (dosya :1-45).
- **Arayüz:** `UI/UI_SubtypeSelector.cs`, `UIPartActionSubtypeSelector.cs`, `UIPartActionSubtypeButton.cs`, `SwitcherSubtypeDescriptionGenerator.cs` (211 satır), `PrefabManager.cs`, `TooltipHelper.cs`; `Utils/ColorParser.cs`, `StringMatcher.cs`, `GroupedStringBuilder.cs`.
- **Testler:** `B9PartSwitchTests/` 49 `.cs` dosyası (testler + yardımcılar), 351 test özniteliği; ağırlık Fishbones eşleyici/ayrıştırıcılarında (`NodeListMapperTest.cs` 333, `NodeDataBuilderTest.cs` 332, `ValueListMapperTest.cs` 221, `DefaultValueParseMapTest.cs` 190, `OverrideValueParseMapTest.cs` 123, `NodeObjectWrapperIConfigNodeTest.cs` 117…) + `ChangeTransactionManagerTest.cs`, `ColorParserTest.cs`, `BestSubtypeDeterminatorTest.cs`, `UseParserTest.cs`. Çalıştırıcı `bin/test` → `mono ./packages/xunit.runner.console.*/tools/net471/xunit.console.exe`; test projesi `NSubstitute` kullanır ve xunit 2.4.1 paketlerine başvurur (`B9PartSwitchTests.csproj`).
- **CI:** `.github/workflows/build-and-test.yml`; paketleme/dağıtım `build_script/`, `bin/` ve `Rakefile` çevresindedir; `NetKAN/` KSP mod indeksi tanımıdır.

## Lisans ve kod alınabilir mi

- **Kod alınamaz.** Depo **LGPL-3.0** (copyleft); UW'nin PolyForm-Noncommercial-1.0.0 kuralına göre yalnız fikir, davranış, iş akışı, veri modeli ve yerleşim gözlemi yapılabilir; kaynak bağlantısı verilir.
- C# dosyalarının hiçbiri MIT/Apache/BSD gibi izin verici bir lisansa sahip değildir; `LICENSE` tek başına LGPL-3.0'dır, dosya başlarında ayrı lisans başlığı yoktur. Test dosyaları da aynı lisans kapsamındadır; test senaryoları "fikir" düzeyinde yeniden yazılabilir, dosya kopyalanamaz.
- `GameData/B9PartSwitch/DefaultTankTypes.cfg` ve dil cfg'leri de depo lisansı altındadır; doğrudan kopyalanmaz, en fazla alan/anahtar adlandırması örnek alınır.

## UW'ye somut kazanç

- **Doğrudan çalıştırılabilir bir mekanizma yok:** Warband'da KSP'deki gibi çalışma anında `PartSubtype` değiştiren yerleşik bir parça modülü olmadığından bu depo UW'ye bağımlılık ya da "hazır özellik" olarak girmez. Kazanç tasarım düzeyindedir ve şu UW işlerine dokunur:
  - **UW Pack / Mod Merger (Faz 2B) ve Studio veri editörleri (Forge):** "Ortak bir tanımı sonradan gelen paketlerin *seçeneklerle* genişletmesi, kullanıcının bunlardan birini seçmesi ve seçimin kalıcı olması" kalıbı — B9PartSwitch'te tanım `SUBTYPE` blokları listesidir, her blok taban parçaya göre yalnız **farkları** taşır. UW tarafında örneğin bir kayıt/şablon (item, birlik, parti, menü) için "varyant" tablosu: temel satır + üzerine alan farkları (`addedMass`/`title`/model/ikon/doku…) yazan satırlar; Mod Merger'da iki paket aynı kaydı ezip geçmek yerine seçenekli varyant/yama sunabilir.
  - **Değişiklik yönetimi:** `ChangeTransactionManager`'ın "işlem içinde biriken değişiklikleri tek uygulamada birleştir, döngüyü hata olarak yakala" fikri, Studio'nun Forge/tablo editöründeki toplu değişiklikleri ve Mod Merger'ın "Birleştir & Oyna" uygulama adımını (hata olursa yarım kalmış çıktı bırakmama, rollback) tasarlamak için doğrudan örnektir.
  - **Seçim arayüzü:** `SwitcherSubtypeDescriptionGenerator` + renk/başlık/açıklama + `upgradeRequired` kilidi + `advancedTweakablesOnly` gibi alanlar, Studio panelinde varyant/seçenek listesi çizerken (başlık, kısa/uzun açıklama, renk çipi, kilit/uyarı, uyumsuzluk mesajı) eksik alan kalmaması için kontrol listesi olur.
  - **Bildirimsel bağlama ve test:** Fishbones'in `NodeData` + ayrıştırıcı/eşleyici + `LoadPrefab/Save` bağlamı ayrımı ve 351 testi, UW'nin `uw_atlas`/kit tablo okuma ve `.uwmap`/golden gibi şema-bağlama işlerinde "her alan için ayrıştırıcı + hata mesajı + test" disiplinine örnektir (kod değil, yaklaşım).
- **İlk somut adım (kod değil):** Faz 2B/Mod Merger tasarım notuna "varyant = taban + fark kümesi", "işlem içinde birleşen değişiklik + döngü tespiti", "üçüncü taraf seçenek genişletme" başlıklarını bu depoya bağlantıyla eklemek; Studio Forge varyant paneli alan listesini `PartSubtype` alanlarından (başlık, açıklama, renk, kilit, maliyet/kütle, model/doku, düğüm, modül parametresi) türetmek.

## Maliyet (gün)

- **Kod: 0 gün (lisans nedeniyle alınamaz).**
- **Referans okuma + tasarım notu: 0,5 gün** — `ModuleB9PartSwitch`/`PartSubtype` alan listesini ve `ChangeTransactionManager` durum makinesini okuyup Faz 2B/Forge tasarım notuna aktarmak.
- **Fikirlerin UW'de kendi kodumuzla uygulanması: ilgili işin içinde 1-2 gün ek tasarım** (ör. Mod Merger işlem uygulama + geri alma durumu, varyant-farkı tablo modeli); bu depo olmadan da yapılacak iş olduğu için buraya ayrı maliyet yazılmaz.

## Riskler ve tuzaklar

- **Lisans:** LGPL-3.0 copyleft; kod, test, cfg veya test senaryosu metni kopyalanmamalı; yalnız bağımsız yazılmış tasarım/alan adları referansı. Kaynak bağlantısı rapora konur.
- **Bakım/staleness:** `master` ucu 2022-10-26'da kalmış; README yalnız KSP 1.12.3'ü destekler. GitHub API `pushed_at=2024-09-03` başka dallardaki itmeleri gösterir, "depo 2024'te güncellendi" diye okunmamalı. Eski .NET Framework 4.7.1 / Unity / `mono` + xunit 2.4.1 + `packages.config` yapısı; güncel ortamda derlenip çalıştırılması ek zahmet.
- **Platform farkı:** KSP/Unity `ConfigNode`, `PartModule`, `IPartMassModifier`, FAR/TweakScale entegrasyonu Warband'da karşılıksızdır; "subtype" doğrudan taşınabilecek bir oyun mekaniği değil, veri/tasarım kalıbıdır.
- **Aşırı genelleme riski:** Bu deponun 351 testi olması UW'ye test korpusu kazandığı anlamına gelmez; testler lisans ve platform nedeniyle alınamaz, yalnız "hangi edge case'ler test edilir" listesi fikir verir (ör. `OverrideValueParseMap`, `NodeDataBuilder` varsayılan/eksik alan davranışları).
- **Doğrulanamayan:** Wiki'deki kullanıcı dokümantasyonu ve eklentinin KSP 1.12.3 dışındaki sürümlerdeki davranışı bu incelemede doğrulanmadı; depo içi kod ve testler dışında kanıt yok.

## Öneri

**P2 — yalnız referans, şimdilik geç; kod alma.** İlk somut adım: Faz 2B UW Pack/Mod Merger ve Studio Forge veri editörü tasarım notuna yukarıdaki üç kalıbı (varyant = taban + fark kümesi; işlem içinde birleşen değişiklik + döngü tespiti + geri alma; üçüncü taraf seçenek genişletme) kaynak bağlantısıyla birer paragraf olarak ekle; alan envanteri çıkarılırken `PartSubtype` listesini kontrol listesi olarak kullan, kod/test/cfg kopyalama.
