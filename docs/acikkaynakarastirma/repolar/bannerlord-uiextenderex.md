# Bannerlord.UIExtenderEx

> **Özet:** Birden çok modun Bannerlord UI prefab XML'lerini ve ViewModel'lerini genişletmesini sağlayan, v3.0.0'da yalnız etkilenen movie'leri özel bir kod üreticiyle arka planda derleyip SHA-256 parmak izli kalıcı önbellekten sunan LGPL-3.0 lisanslı C# kütüphanesi; kodu kopyalanamaz, Studio watch-runner için hedefli yeniden üretim/önbellek mimarisi fikir düzeyinde değerlidir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.UIExtenderEx> |
| Son commit | 2026-10-07, `4bda501` (`ungh.cc` `pushedAt=2026-10-07T20:24:41Z`; `commits.atom` 2026-10-07T20:16:49Z; `git log -1` 2026-10-07 23:16:49 +0300, “Fix”) |
| Lisans | LGPL-3.0 — GitHub repo sayfası `license.spdxId=LGPL-3.0`; klonda `LICENSE` “GNU Lesser General Public License Version 3, 29 June 2007” |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-uiextenderex/` — SHA `4bda5016f8c0dc2f860b44a67d94c75dc3888b4f` (`git log -1`; `dev`) |
| Dil / boyut | C# (.NET; netstandard2.0 + net472/net6.0 runtime'ları), XML, Markdown — 469 dosya, 3,46 MB; 345 `.cs`, 31 `.xml`, 32 `.md`, 16 `.csproj` (10 kaynak + 6 test projesi); tests altında 1.118 test özniteliği satırı |
| Öncelik | P1 — v0.4.0'a doğrudan bağımlı değil; Studio watch-runner (v0.5) için hedefli yeniden derleme, parmak izi ve güvenli önbellek tasarımı güçlü bir örnek |

> **Web doğrulaması (erişim 2026-12-18):** GitHub REST API bu oturumda HTTP 403 (rate limit) verdi. Repo GitHub HTML'de HTTP 200, `isArchived=false`, `defaultBranch=dev`, `"license":{"spdxId":"LGPL-3.0"}`; son push `ungh.cc` aynasından, commit klon + `commits.atom`dan doğrulandı.

## Ne yapar (kanıtlı)

- **Prefab ve ViewModel genişletme API'si:** `src/Bannerlord.UIExtenderEx/Attributes/` `PrefabExtensionAttribute`, `PrefabExtensionInsertPatch`/`Replace`/`SetAttribute` ve `ViewModelMixinAttribute`; `Prefabs/` ve `Prefabs2/` XPath tabanlı ekleme/değiştirme yamaları; `ViewModels/BaseViewModelMixin.cs`, `ViewModelMixins.cs`, `ViewModelWrapper.cs` mixin kaydı ve sarmalayıcı; `Patches/` Harmony ile `GauntletMovie.Load`, `WidgetFactory`, `ViewModel` ve `UIConfig` kancaları. `ResourceManager/WidgetFactoryManager.cs` modların çalışma zamanında widget/prefab kaydetmesini sağlar.
- **Analyzers + CodeFixes + CodeGenerator:** `src/Bannerlord.UIExtenderEx.Analyzers/` Roslyn tanılayıcıları (mixin çakışmaları, var olmayan refresh metodu, XML'de yanlış nitelik/değer, ViewModel'de olmayan binding vb.); `Analyzers.CodeFixes/` çoğu için düzeltme; `Analyzers.Tasks/` `GameVersionInference` MSBuild görevi; `CodeGenerator/` prefab için C# kaynağı üretir. `tests/Bannerlord.UIExtenderEx.Analyzers.Tests/` altında `GamePrefabRuleTests`, `CodeFixTests`, `GameTypesPerVersionRuleTests`, `RealGuiPackageTests` gibi testler; `GameVersionTag`/`GuiBundle` ile sürüm ve gerçek GUI paketi senaryoları vardır.
- **Üç çalışma zamanı (runtime) ayrımı:** `docs/articles/compiled-prefabs/Overview.md` mimariyi açıklar: `XmlPrefabs` (oyunun XML yükleyicisi + `WidgetExtensionsPatch`/`WidgetTemplatePatch` hata düzeltmeleri), `GamePrefabs` (yamalanmamış movie'lerde oyunun önceden derlenmiş C# varyantını korur, TaleWorlds iç adlandırma varsayımlarını `ConventionsHold` ile kontrol eder), `CompiledPrefabs` (yamalanan movie'ler için üretir/derler/önbelleğe alır). Çekirdek `Bannerlord.UIExtenderEx` runtime'lara bağımlı değildir; `RuntimeSplitTests` bu içe-bağımlılık kuralını test eder. Herhangi bir runtime yoksa/başarısız olursa XML yolu doğruluk garantisi olarak çalışır.
- **Parmak izi:** `src/Bannerlord.UIExtenderEx.CompiledPrefabs/PrefabFingerprint.cs` (SHA-256) girdilere üretici nesli, ViewModel tipi, dotted-path çözüm yeteneği, prefab ağacındaki her widget adının çözüldüğü tip, o tipin IL'i Harmony ile yamalanmışsa yama bilgisi, kök ViewModel'e ulaşan mixin hedefleri ve kayıt sırası, bağımlı prefab XML hash'lerini katar. Oyun/modül assembly'leri için MVID, makineden gelen .NET assembly'leri için yalnız sürüm kimliği kullanılır; böylece önbellek makineler arasında paylaşılabilir (dosyadaki ayrıntılı yorum).
- **Kalıcı önbellek ve atomik yazım:** `PrefabCache.cs` `CompiledPrefabs.zip` içinde (movie, variant, fingerprint) → assembly + SHA-256 + bağımlılık listesi tutar; okuma/yazma kilitli, geçici dosyayla atomik yazım, eski nesil/legacy dosyaları temizleme, modüllerin sağladığı salt-okunur seed arşivlerini sorgulama ve derleme hatalarını `Failed/`, dökülen kaynağı `Sources/` altına yazma vardır.
- **Tutarlı anlık görüntü:** `PrefabCompilationSnapshot.cs` parmak izi hesaplanırken gezilen prefab ağacını `WidgetFactoryLookup.PrefabLease` ile pinler; hash ile kod üretimi arasında ağacın değişmesini (hot reload, dinamik kayıt) engeller. `CompiledPrefabManager.cs` ana iş parçacığında koordinasyonu, arka planda derlemeyi, ilk yüklemede XML'e düşmeyi, başarısız derlemeyi tekrar denememeyi ve ön ısıtma/önbellekten assembly yüklemeyi yönetir. `Compiler/Compilation/RoslynCompiler.cs` Roslyn'i ILRepack ile içselleştirir; `Settings/` `SubModule.xml` içinden `CompiledPrefabs`, `DumpGeneratedCode`, `DisableGeneratedPrefabs`, `DumpXML`, `RecordTimings` ayarlarını okur.
- **Test yapısı:** `tests/` altında 6 test projesi (Analyzers, CodeGenerator, CompiledPrefabs, Corpus, Tests, Tests.Shared); `CompiledPrefabs.Tests` gerçek derleyici + oracle/fuzz karşılaştırması içerir (`Oracle/Fuzzing`), `Corpus.Tests` gerçek GUI paketleriyle çalışır, `CodeGenerator.Tests` kaynak snapshot ve XML yükleyici eşdeğerliği test eder. 1.118 test özniteliği satırı kodun ciddi test kapsamını gösterir; bu incelemede testler çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **LGPL-3.0 — kod kopyalanamaz.** UW PolyForm-Noncommercial-1.0.0 kuralı gereği LGPL kodundan yalnız fikir, davranış, iş akışı, yerleşim ve format gözlemi alınabilir; kaynak bağlantısı verilir.
- **Ek telif notu:** README, oyunun kendi kod üreticisinin bir fork'unun “TaleWorlds'ın izniyle” eklendiğini söyler; bu izin yalnız BUTR'ye özgüdür ve UW'ye devredilemez. `Bannerlord.UIExtenderEx.Compiler` içindeki Roslyn/ILRepack paketleri ayrıca kendi lisanslarına tabidir.
- Bu rapordaki tüm “kazanç” maddeleri sıfırdan Rust yazımı için tasarım fikridir; C# dosyası, şablon veya ayar adı kopyalanmamalıdır.

## UW'ye somut kazanç

- **Studio watch-runner için hedefli yeniden üretim:** UW'de bir `.uw` kaynağı değiştiğinde hangi `.txt` çıktıları / dialog-flow grafiği / kelime tablosu / Studio önizlemelerinin etkilendiğini bağımlılık grafiğinden bulup **yalnız onları** yeniden derlemek; etkilenmeyen ekran/önizlemelerin eski önbellek girdisini koruması. “Genel kod hot-reload” değil; etkilenen hedefin bir sonraki açılışta yenilenmesi, açık ekranın mevcut içeriği göstermeye devam etmesi davranışı Studio'ya uygun.
- **Sağlam parmak izi formülü:** Girdi hash'ine yalnız kaynak dosyayı değil, derleyici sürümü, kit parmak izi, etkin eklentiler/feature sırası, hedef backend (Native/TurboUW/WSE2), seçenekler ve üretilen çıktının bağlı olduğu tüm kütüphane/üretici adımlarını katmak. Böylece “aynı dosya, farklı araç sürümü” sessiz eski çıktı üretmez; kullanıcı/makine tarafından sağlanan dosyaların kimliği (ör. işletim sistemi derleyicisi) sürümle, proje dosyaları MVID benzeri içerik hash'iyle temsil edilir.
- **Tutarlı anlık görüntü + arka plan derleme:** Parmak izi hesabı ve derleme aynı pinlenmiş girdi anlık görüntüsü üzerinden yapılmalı; üretim arka planda sürmeli, ana iş parçacığı/UI beklemeden ilk istekte hızlı yol, arka planda derleme tamamlanınca önbellekten sunum. Hata durumunda tanılamayı `Failed/<hedef>/errors` benzeri kalıcı rapor dosyasına yazıp aynı hata için tekrar tekrar denememek.
- **Kalıcı, sürümlü, paylaşılabilir önbellek:** Tek zip/sqlite benzeri arşivde anahtar=(hedef, varyant, parmak izi) → çıktı + bağımlılık listesi + bütünlük hash'i; atomik yazım, eski nesil temizliği, salt-okunur seed arşivi (ör. UW'nin stok Native derlenmiş çıktıları) ve içerik tarafından değişmediği doğrulanmış paketleri paylaşma. Studio'nun “ikinci açılış anında hazır” hedefi için birebir kalıp.
- **Güvenli geri düşüş ve ayarlar:** Optimize edilmiş derleyici/önbellek başarısız olursa yavaş ama doğru yoldan (XML yükleyici karşılığı: doğrudan yorumlayıcı/derleyici) devam etmek ve bunu sessizce değil izleme kaydına yazmak. Ayarlar (önbelleği kapat, üretilen kodu dök, XML dök, süre kaydet) `Maksimum kapsam` için ilk sürümde düşünülmeli.

## Maliyet (gün)

**~5 gün (sıfırdan Rust tasarımı; kod alınmaz).** 1 gün çıktı→girdi bağımlılık grafiği ve parmak izi şeması; 1 gün kalıcı önbellek (atomik yazım, bütünlük hash'i, nesil/seed temizliği) + birim testleri; 1 gün pinlenmiş anlık görüntü ve arka plan derleme + ana iş parçacığına güvenli teslim; 1 gün Studio watch-runner'a bağlama (değişen `.uw` → etkilenen çıktılar, açık ekran davranışı); 1 gün hata raporlama, ayar bayrakları ve regresyon testleri. Yalnız fikir alınacağı için C#/Roslyn/ILRepack kısmı taşınmaz.

## Riskler ve tuzaklar

- **LGPL-3.0:** Kod kopyalama yasağı kesin; “benzer sınıf adları ve akış” bile temiz oda sınırında tutulmalı, yalnız genel mimari ilkeleri ve davranış yazılmalı.
- **Önbellek bayatlığı:** Parmak izine girmeyen herhangi bir girdi (eklenti sırası, araç sürümü, çalışma zamanı ayarı, makineye özel derleyici) sessizce yanlış/eski çıktı üretir. UIExtenderEx bunu ayrıntılı `PrefabFingerprint` yorumlarıyla çözmüş; UW'de eksik girdi listesi en riskli hata türüdür.
- **Parmak izi ≠ güvenlik:** İçerik hash'i bozulma/uyumsuzluğu yakalar, kötü niyetli önbellek paketine karşı imza değildir; paylaşılan seed/paketlerde güven sınırı ayrıca tanımlanmalı.
- **Oyun içi kancalara aşırı güven:** `GamePrefabs` TaleWorlds'ın özel adlandırma varsayımlarına dayanır ve oyun güncellemesinde kırılınca `ConventionsHold` ile kapanır; UW'de benzer “hızlı yol” varsayımları testle ve otomatik geri düşüşle korunmalı.
- **Kapsam yanılgısı:** README'nin açıkça belirttiği gibi bu araç UI prefab'larını hedefli yeniden üretir, genel mod kodu hot-reload değildir; UW Studio'da da “etkilenen çıktı önbelleğini yenileme” ile “tüm derleyici durumunu sıcak değiştirme” karıştırılmamalı.

## Öneri

**Yalnız referans (LGPL-3.0; kod kopyalanamaz).** İlk somut adım: Studio watch-runner için `BuildFingerprint` manifest şemasını yazmak (kaynak dosya hash'leri, kit parmak izi, derleyici sürümü, seçenekler, etkin feature listesi sıralı, hedef backend) ve bir testte (a) tek `.uw` değişince yalnız bağımlı çıktıların yeniden üretildiğini, (b) derleyici sürümü/seçenek değişince tüm çıktıların önbellek dışı kaldığını, (c) bozuk önbellek girdisinin yavaş yola düştüğünü kanıtlamak.
