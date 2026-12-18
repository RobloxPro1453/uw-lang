# BUTR.Harmony.Analyzer

> **Özet:** C# Harmony modlarında `AccessTools.*` çağrılarındaki metin tabanlı üye/tip adlarını `System.Reflection.Metadata` ile derleme anında denetleyen, yazım/ABI kaymasını (taşınan namespace, yeniden adlandırılan alan, alan→özellik değişimi) BHA0001–BHA0012 kurallarıyla yakalayan Roslyn analyzer + code fix paketi (MIT). UW `uw_check`'in atlas üzerinden isim çözümlemesine yakın bir kalıp; UW'ye değeri **kural kataloğu, "dinamik metin → derleme zamanı üye doğrulaması" fikri, code-fix ve Roslyn/metadata çiftli test düzeni**dir. P1 — referans/kalıp; kod MIT olsa da C#/Roslyn'e bağlı, Rust'a taşınmaz.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/BUTR.Harmony.Analyzer> |
| Son commit | 2026-07-30 (UTC; klon log 2026-07-31 00:32 +0300), `4e172aa` — GitHub API `pushed_at=2026-07-31T02:13:23Z`, `stars=10`, `archived=false`; erişim 2026-12-18 |
| Lisans | MIT — GitHub API `license.spdx_id=MIT`; klondaki `LICENSE` (Copyright 2021 Bannerlord's Unofficial Tools & Resources) tam MIT metni |
| Klon | `_yerel/acikkaynakarastirma/repolar/butr-harmony-analyzer/` — SHA `4e172aa8771e37bda4ff9a28ccca07fd7e6e46b2` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | C# (.NET); analyzer `netstandard2.0` + Roslyn 3.3.1, test `net6.0`; analyzer 22 `.cs` ≈ 1.999 satır; test 18 `.cs` ≈ 2.106 satır, 67 test özniteliği; API `size=231 KB` |
| Öncelik | **P1** — v0.5 tasarım/test referansı; yakın işi doğrudan açmıyor, ancak UW'nin motor sözlüğü/atlas doğrulaması ve API-kayması denetimi için hazır kural listesi ve test deseni sunar |

## Ne yapar (kanıtlı)

- **Amaç:** Harmony'nin metin tabanlı `AccessTools.*` çağrılarını (`AccessTools.Method(typeof(T), "ad")` veya `AccessTools.Method("Ns.Tip:Ad")`) derleme zamanında gerçek üyeye karşı doğrular; Roslyn özel/özel olmayan üyelere erişemediği için üye araması `System.Reflection.Metadata` ile yapılır (`README.md:25-42`).
- **Kural kataloğu (12 kural):** `docs/Rules/BHA0001.md`–`BHA0012.md` — üye yok (0001), derleme yok (0002), tip yok (0003), property getter/setter yok (0004/0005), yanlış tip (0006), kurucu yok (0007), statik kurucu yok (0008), alan instance değil/statik değil (0009/0010); dönüşüm önerileri TypeOf→string (0011) ve SymbolExtensions→string (0012). `RuleIdentifiers.cs` tüm kimlikleri/açıklamaları tanımlar.
- **Analyzer'lar:** `ExistenceAnalyzer` 10 varlık kuralını `ConfigureGeneratedCodeAnalysis(None)` + `EnableConcurrentExecution` ile kaydeder; `VariableDeclarator` (null-coalesce zincirlerinde tüm çağrılar hatalıysa hepsini bildirir) ve `Invocation` işlemlerini dinler (`src/BUTR.Harmony.Analyzer/Analyzers/ExistenceAnalyzer.cs:12-106`). `InvocationAnalytics`, `AccessTools*` metot adını (Get/Declared/Property/Setter/Getter/Field/Method/Constructor/Delegate) bayraklara ayrıştırır; `FieldRefAccess`/`StructFieldRefAccess`/`StaticFieldRefAccess`, `TypeByName`, kurucular ve üyeler için ayrı yollar izler (`Analyzers/InvocationAnalytics.cs:17-210`). Ayrıca `AttributeAnalyzer`, `SymbolExtensionsToStringAnalyzer`, `TypeOfToStringAnalyzer` vardır.
- **Desteklenen API yüzeyi:** Constructor/DeclaredConstructor, Field/DeclaredField, Property/DeclaredProperty, Method/DeclaredMethod, PropertyGetter/Setter ve Declared biçimleri, Delegate/DeclaredDelegate, FieldRefAccess, StaticFieldRefAccess, StructFieldRefAccess; `AccessTools` ile başlayan sınıf adları desteklenir (`README.md:44-58`). Yalnız derleme zamanında verisi bilinen çağrılar denetlenir; değişkenden gelen `Type` desteklenmez (`README.md:31-40`).
- **Code fix'ler:** `BUTR.Harmony.Analyzer.CodeFixes` altında `TypeOfToStringCSCodeFixProvider` ve `SymbolExtensionsToStringCSCodeFixProvider` (`ExportCodeFixProvider(LanguageNames.CSharp)`).
- **Paketleme/CI:** Analyzer `netstandard2.0`, `LangVersion 10.0`, `Microsoft.CodeAnalysis.CSharp 3.3.1` (`src/BUTR.Harmony.Analyzer/BUTR.Harmony.Analyzer.csproj`); testler `net6.0` + MSTest + Roslyn testing paketleri (`src/BUTR.Harmony.Analyzer.Test/BUTR.Harmony.Analyzer.Test.csproj`). `test.yml` `windows-latest`'te .NET 6 kurup Debug+Release derler, OpenCover ile kapsam alır (`.github/workflows/test.yml:35-81`).
- **Test yapısı:** İki ayrı hat: `MetadataTests/` (metadata kaynaklı doğrulama) ve `RoslynTests/` (gerçek Roslyn derlemesi üzerinden); `AccessToolsAnalyzerTest.Member/Delegate/FieldRef/MultipleMembers` ve `AttributeAnalyzerTest` dosyaları; toplam 18 `.cs`, 2.106 satır, 67 `[TestMethod]`/`[DataTestMethod]` özniteliği (klon taraması 2026-12-18). Projeler klonda derlenmedi/çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT).** GitHub API `MIT`, `LICENSE` tam MIT. Kod alıntılanırsa telif/lisans bildirimi korunur; `docs/Rules/*` ve kural açıklamaları da MIT kapsamındadır.
- Ancak analyzer Roslyn API'sine (C# `IOperation`, `DiagnosticAnalyzer`, `CodeFixProvider`) ve .NET derleme modeline bağlı; UW Rust olduğundan **kod kopyalanamaz işe yaramaz**. Alınacak şey kural listesi, hata mesajı/metin örüntüsü ve test kurgusudur (fikir/yerleşim).

## UW'ye somut kazanç

- **Aynı problemi çözen mevcut UW parçası:** `uw_check` HIR'de ad çözümlemesini "UW ya da atlas" üzerinden yapar (`crates/uw_check/README.md:1-3`); `uw_explain` bir Native adının nerede tanımlı olduğunu ve kimin kullandığını gösterir (`crates/uw_cli/src/explain.rs:1-5`). Yani UW'de derleyici zaten atlas sözlüğüne karşı üye/tip doğrular.
- **Aktarılabilir eksik/fikir:** Harmony.Analyzer'ın özgün değeri, **metin tabanlı dolaylı erişimleri** (string içindeki `Tip:Üye`) derleme zamanında metadata'ya karşı çözmek ve **ABI kaymasını** (namespace taşınması, alan→özellik dönüşümü, getter/setter kaybı) erken yakalamaktır (`README.md:25-42`, `docs/Rules/BHA0003/0004/0005/0006`). UW için karşılığı: `raw:`/dinamik string ile çağrılan işlem, kayıt, kanca veya slot adlarının da `uw_check`'te atlasa karşı denetlenmesi; kit sürümü/atlas değiştiğinde eski projede kırılan adların `uw check` ya da `uw explain` tarafından "BHA0001 tarzı" kodlu tanıyla ve öneriyle raporlanması. `uw_check` bugünkü kapsamıyla bunu nerede kısmen yapıyor, nerede string'i çözümlemiyor — ilk iş olarak ölçülmeli (bu raporda çalıştırılmadı).
- **Code-fix deseni:** 0011/0012 "typeof/SymbolExtensions → string tabanlı AccessTools" dönüşümleri, UW'nin editör hızlı düzeltmeleri (`crates/uw_cli/src/fix.rs`) için "uyarıyı tek tıkla düzeltmeye çevirme" ve her kuralın `docs/Rules/BHAxxxx.md` gibi kısa belgeli olması açısından örnek.
- **Test düzeni:** Aynı kuralları iki farklı kaynaktan (MetadataTests vs RoslynTests) sınamak, UW'de "sentaktik fixture" ve "gerçek kit/atlas projeksiyonu" ikili testini kurmaya örnek olur (`src/BUTR.Harmony.Analyzer.Test/MetadataTests/`, `RoslynTests/`).
- Depoda `uw check` için ayrı bir "API kayması / eski ad" modu veya string-içi ad denetimi olduğuna dair kanıt bu incelemede bulunmadı; eklemek için ilk adım mevcut `uw_check` tanılarının hangi durumları kapsadığını testle listelemektir.

## Maliyet (gün)

- **Referans okuma + kural listesi ve test desenini UW `uw_check`/`fix`'e eşleme: 1–2 gün** — 12 kuralın hangisi UW'de karşılık buluyor, hangi string tabanlı kullanım atlas doğrulamasından kaçıyor, listeleme.
- **String tabanlı ad denetimi / API-kayması denetimi ve öneri üretimi: 3–5 gün** — `uw_check` içinde ilgili kullanım biçimlerinin tespiti, E-kodlu tanı + "olması gereken ad" önerisi, eski/yeni atlas karşılaştırmalı test.
- **Editör hızlı düzeltmeleri: 2–3 gün** — her düzeltme için golden/LSP testi. Toplam **6–10 gün** (tam kapsam); yalnız fikir alınacaksa 1 günlük okuma yeterlidir. Gerekçe: Rust tarafında Roslyn/metadata altyapısı yok; işin özü UW'nin kendi atlas çözümlemesini genişletmek, C# portu değil.

## Riskler ve tuzaklar

- **Yanlış kapsam aktarımı:** Harmony.Analyzer C# derleme modelinin eksikliğini (özel üyelere Roslyn'in erişememesi) kapatmak için doğmuş; UW'de böyle bir C# reflection sınırı yok, atlas zaten tam sözlük. "Aynı analyzer'ı port edelim" yaklaşımı gereksiz iş olur.
- **Dinamik metin yanılgısı:** Analyzer yalnız derleme zamanında sabit metin/tipi denetler, değişkenden gelen adı denetlemez (`README.md:31-40`). UW'de de hesaplanmış string'ler statik denetim dışı kalır; kullanıcıya bu güven sınırı açıkça söylenmeli.
- **Testlerin gerçekliği:** 67 test özniteliği güçlü bir tablo olsa da yalnız C# MSBuild/Roslyn evreninde geçerli; UW'de bu testleri kopyalamak mümkün değil, kalıp olarak uyarlanır. Proje klonda çalıştırılmadığı için güncel Roslyn/.NET ile derlendiği doğrulanmadı.
- **Bakım hızı:** Son içerik commit'lerinden biri 2023-07, 2026-07'de yalnız CI/trusted-publishing ve merge (GitHub API commits); 10★, 1 fork, 6 açık konu. Aktif özellik geliştirmesi durmuş sayılabilir; uzun vadeli bağımlılık değil.
- **Lisans:** MIT uygun; alıntı yapılırsa `LICENSE` bildirimi. Paket bağımlılığı (`BUTR.Harmony.Analyzer` NuGet) eklemek UW'nin .NET bağımlılığı olmadığından söz konusu değil.

## Öneri

**P1 — yalnız referans / kalıp.** İlk somut adım: `uw_check`'in string tabanlı işlem/üye/kanca adlarını (`raw:` kaçışı, metinle verilen kayıt/işlem adları, override hedefleri) şu an nasıl ele aldığını 1 günlük bir test taramasıyla çıkarıp BHA0001–BHA0012'nin UW karşılık tablosunu yazmak; ardından eksik kalan "dinamik metin adını atlasa karşı doğrula + olması gerekeni öner" kuralını `uw_check`'e E-kodlu tanı olarak eklemek ve kit/atlas değişiminde eski projeyi `uw check` ile sınamak. Analyzer C# kodu port edilmez.
