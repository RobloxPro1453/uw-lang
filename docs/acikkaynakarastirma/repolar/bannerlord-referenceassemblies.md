# Bannerlord.ReferenceAssemblies

> **Özet:** Bannerlord'un Steam oyun/sunucu/Modding Kit yapılarından referans assembly'leri ve GUI veri paketlerini (JSON) üretip NuGet'e yayımlayan .NET 10 aracı; kod MIT ama oyun türevi çıktıların dağıtım hakkı ayrıca incelenmeli. UW için sürüm matrisi, API yüzeyi özeti ve GUI veri modeli referansıdır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.ReferenceAssemblies> |
| Son commit | 2026-12-14, `77c2212` (`ungh.cc` `pushedAt=2026-12-14T09:50:23Z`; `commits.atom` 2026-12-14T09:51:01Z; `git log -1` 2026-12-14 11:51:01 +0200, “Push to GPR with GITHUB_TOKEN”) |
| Lisans | MIT — GitHub repo sayfası `license.spdxId=MIT`; klonda `LICENSE` (Copyright 2020 BUTR) |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-referenceassemblies/` — SHA `77c221275656cdf9491701407193446fc3c2edf1` (`git log -1`; `master`) |
| Dil / boyut | C# (.NET 10), YAML, JSON — 73 dosya, 0,95 MB; 51 `.cs`, 3 `.csproj`, 12 test dosyası (155 `[Fact]`/`[Theory]` satırı), 4 JSON build kaydı |
| Öncelik | P1 — UW .NET oyunu değil; doğrudan kod portu değil, sürüm kaydı + API yüzeyi özeti + GUI JSON formatı için tasarım referansı |

> **Web doğrulaması (erişim 2026-12-18):** GitHub REST API bu oturumda HTTP 403 (rate limit) verdi. Repo GitHub HTML'de HTTP 200, `isArchived=false`, `defaultBranch=master`, `"license":{"spdxId":"MIT"}`; son push `ungh.cc` aynasından; commit klon + `commits.atom`dan doğrulandı.

## Ne yapar (kanıtlı)

- **Referans assembly paketleme:** `src/Bannerlord.ReferenceAssemblies/Packaging/ReferencePackager.cs` oyun klasörünü tarar; `BepInEx.AssemblyPublicizer` ile `StripOnly` (gövdeleri kaldırılmış, `Target=None`, `IncludeOriginalAttributesAttribute=false`) assembly'leri üretir. `Core` paketi motor assembly'lerini, her modülün kendi `bin`'i varsa o modül için ayrı paket, hepsi için bir meta paket çıkarır; her paket `ref/<framework>` altında sunulur. Yorumda “derlenebilir ama çalıştırılamaz” amaç açıktır.
- **Paket aileleri ve sürüm şeması:** README oyun/sunucu/Modding Kit için Release (`Bannerlord.ReferenceAssemblies.*`) ve Early Access (`.EarlyAccess`) ailelerini; Core, modül başına, sunucu ve `GUI.v3` paketlerini listeler. Paket sürümü oyun sürümü + changeset'tir (`v1.3.7` + `102919` → `1.3.7.102919`); beta builds `-beta`, changeset'siz eski build'ler Steam build id ile sürümlenir. GUI paketlerinde `moduleVersion:` etiketi DLC'nin kendi sürümünü taşır.
- **GUI paketleri (format 3):** `src/Bannerlord.ReferenceAssemblies/Packaging/GuiPackager.cs` her oyun build'i için prefab ağaçlarının JSON'u (`{n,a,c}` düğümleri), `gui/prefabs.json`, `brushes.json`, `sprites.json`, `manifest.json` (modül listesi ve bağımlılıkları), `movies.json`, `spriteCategories.json`, `fonts.json`, `uiSounds.json`, `types.json` ve `build/<PackageId>.props` üretir. Yorumda “hiçbir oyun dosyasını değil, oyun dosyalarından yazılan veriyi” taşıdığı ve format 1/2'nin emekliye ayrıldığı belirtilir.
- **Assembly taraması:** `src/Bannerlord.ReferenceAssemblies/Gui/BuildScanner.cs` (69 KB + iki partial dosya) ve `GameAssemblies.cs` AsmResolver ile gerçek oyun assembly'lerinin IL gövdelerini okuyup hangi movie'nin hangi ViewModel ile yüklendiğini, hangi ekranın hangi sprite kategorilerini yüklediğini ve widget'ların hangi olayları yaydığını çağrı yerlerinden geriye izler; `MaxDepth=40`, `MaxOrigins=256`, çözülemeyen çağrılar `UnresolvedMovieCall` olarak raporlanır.
- **Tek kayıtta birleştirme:** `Packaging/GuiBundle.cs` `GUI.v3.All` paketini üretir: her release sürümünün en yeni build'inin tüm DLC GUI paketlerini ortak kayıt tablolarına (`records.<dosya>.<özellik>.jsonl`, `nodes.jsonl`, `bundle.json`) tekilleştirerek toplar; `contentHash` yalnız içerik değişince değişir, her dosyanın bundle'dan birebir geri kurulabildiği doğrulanmadan paketlenmez.
- **Build kaydı ve yayın akışı:** `builds/steam/261550.json` (Game, 446 build), `1863440.json` (Server, 69 build), `1393600.json` (ModdingKit, 176 build), `builds/gog/1564781494.json` ve `builds/links.json`; `App.cs` app ID'lerini ve DLC'yi (`DlcAppIds`) tanımlar. `.github/workflows/update-builds.yml`, `generate-references.yml`, `verify-feed.yml`, `manual-game-version-update-patch-dispatch.yml` düzenli kayıt güncellemesi, üretim, NuGet/GPR yayını ve `BUTR/.github`'a `game_versions` dispatch'ini yürütür. `Commands/` altında `generate`, `bundle-gui`, `update`, `gog`, `mark-published`, `versions` komutları vardır.
- **Testler:** `src/Bannerlord.ReferenceAssemblies.Tests` 12 dosyada prefab ağacı, brush/sprite okuyucu, GUI paketleyici/bundle, movie tarayıcı, tür şeması, sürüm okuyucu, GOG kaydı ve üretim seçimi mantığını test eder; ayrıca `Tests.Fixtures` sentetik assembly'lerle tarayıcı senaryolarını kurar.

## Lisans ve kod alınabilir mi

- **Repo kodu MIT — atıfla alınabilir.** `LICENSE` (MIT, Copyright 2020 BUTR) ve GitHub `spdxId=MIT` bunu doğrular. Yardımcı sınıf/format mantığı kopyalanırsa MIT telif bildirimi korunmalı.
- **Oyun türevi çıktılar MIT kapsamında sayılmaz.** Referans assembly'ler oyun DLL'lerinin gövdesi çıkarılmış kopyalarıdır; GUI JSON'ları oyunun prefab/brush/sprite/tip verisinden türetilir. README bunların NuGet'te yayımlandığını söyler ama TaleWorlds'un dağıtım izni olduğunu kanıtlamaz. Bu klonda oyun DLL'si veya paket yoktur (yalnız kaynak, workflow ve build kayıt JSON'ları); UW bu çıktıları kopyalamamalı, gerekirse hukuki değerlendirme olmadan dağıtmamalıdır. Build kayıtlarındaki sürüm/changeset bilgileri ise gözlem/veri referansıdır.
- `.gitmodules` `SteamRE/DepotDownloader` alt modülünü gösterir; bu klonda alt modül içeriği yoktur, derleme için ayrıca çekilmesi gerekir.

## UW'ye somut kazanç

- **Sürüm matrisi ve build kaydı:** Steam build ID, `public`/`beta` kanalı, `v*`/`e*` sürüm çizgisi, changeset, yayınlanma işareti ve DLC eşlemesi tek JSON kaydında tutulur. UW için Native kit sürümleri / Warband yapıları / WSE2 sürümleri envanterini aynı şemayla (`buildId`, `version`, `changeSet`, `channel`, `published`, `modules`, `links`) tutmak ve `uw versions` benzeri bir komutla sorgulamak doğrudan örnek olur.
- **API yüzeyi parmak izi:** Kardeş depo `Bannerlord.ReferenceAssemblies.Documentation` içindeki `build/PackageDownloader/ApiSurface.cs`, derlenmiş assembly'nin görünür tip/üye imzalarını sıralayıp SHA-256 özetler. UW'nin kit sözlüğü/motor kelime dağarcığı için sürüm başına “API yüzeyi özeti” çıkarıp `uw explain`/`uw check` farklarını ve regresyon fixture'larını bu özetle doğrulamak (aynı imza = aynı özet) mümkün.
- **GUI/prefab veri modeli:** `{ "n", "a", "c" }` düğüm ağacı + XPath uyumlu JSON, brush/sprite/font/audio/tip indeksleri ve `GUI.v3.All` ortak kayıt tablosu, UW Studio'nun UI/prefab önizleme ve yükleme sırası veri modeline format referansı olabilir.
- **CI yayın düzeni:** NuGet trusted publishing, `verify-feed` ile yayın durumunun gece doğrulanması, sürüm değişince bağımlı repolara dispatch ve `GUI.v3.All` bundle doğrulaması UW'nin çok sürümlü yayın hattı için iş akışı örneğidir.

## Maliyet (gün)

**~3 gün (yalnız kendi tasarımımızı uyarlarsak).** UW'nin .NET assembly tarayıcısına ihtiyacı yok; kazanç kavramsaldır: 0,5 gün sürüm kaydı JSON şeması + doğrulama, 1 gün kit/motor API yüzeyi özeti ve fark hesabı, 1 gün Studio/CLI'ya bağlama, 0,5 gün test. Bu repodaki AsmResolver tabanlı 100+ KB tarayıcıyı taşımak UW için anlamsız olur.

## Riskler ve tuzaklar

- **Lisans ayrımı:** Kod MIT olsa da referans assembly ve oyun türevi GUI JSON'ları TaleWorlds içeriğidir; bunları UW deposuna veya dağıtımına koymak ayrı bir hukuki riskdir.
- **Steam hesabı ve gizli bilgiler:** `generate` komutu Steam hesabı ister, workflow `STEAM_LOGIN`/`STEAM_PASSWORD` secret'larına dayanır; UW bu akışı kopyalarken gizli bilgi yönetimi kuralına uymalı.
- **Platform kapsamı:** README Xbox/Game Pass/Microsoft Store build'lerinin kapsam dışı olduğunu, bazı eski beta build'lerin Steam'den indirilemediğini söyler; kayıt “tam evren” değildir.
- **Format evrimi:** GUI paket formatı v1→v3 değişmiş; eski paket kimlikleri geri dönüşsüz. UW kendi şemasına `formatVersion` koymadan bu yoldan geçmemeli.
- **Alt modül:** Depo tek başına `dotnet build` için yeterli değil; `DepotDownloader` alt modülü eksikse derleme kırılır. Bu incelemede derleme/çalıştırma yapılmadı (cargo/dotnet çalıştırma yasağı).

## Öneri

**Yalnız referans (kod alınabilir ama port hedefi yok; oyun türevi çıktılar alınmaz).** İlk somut adım: UW kit/motor kelime dağarcığı için sürüm başına `api-surface` özeti (görünür tip/üye/imza listesinin sıralı SHA-256'sı) ve Steam kaydındaki alanlarla uyumlu küçük bir `build-registry.json` şeması tasarlamak; `uw explain` çıktısında iki kit sürümü arasındaki eklenen/kaldırılan/değişen üyeleri bu özetten raporlamak.
