# amorgun/decomp-cli

> **Özet:** Warband'ın modül `.txt` dosyalarını Module System'in Python dosyalarına (`module_*.py`, `ID_*.py`) geri çeviren C# (.NET 5) komut satırı aracı; 2021'de durmuş, lisansı **GPL-3.0**. UW'nin ters yönü (`uw_decomp` `.txt` → UW) için kapsam/operatör sınıflandırma fikri verir; kodu alınamaz, yalnız referans (P2).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/amorgun/decomp-cli> |
| Son commit | 2021-04-25, `c84c363` (GitHub API `pushed_at=2021-04-26T20:17:24Z`; klon `git log -1`: `2021-04-25 13:26:39 +0300`, yazar Caesim; `archived=false`, `stars=1`, `default_branch=master`; erişim 2026-12-18) |
| Lisans | GPL-3.0 — `LICENSE` "GNU GENERAL PUBLIC LICENSE Version 3, 29 June 2007"; GitHub API `license.spdx_id=GPL-3.0` |
| Klon | `_yerel/acikkaynakarastirma/repolar/decomp-cli/` — SHA `c84c363a7fb1d3b8d4f3f6bd5b37f962981d0282` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | C# (`.csproj` `net5.0`, `AllowUnsafeBlocks`, tek paket `NDesk.Options 0.2.1`) + 329 satırlık C++ geliştirici aracı; 70 dosya, 0,8 MB; `.cs`/`.cpp`/`.h` toplamı ~12.000 satır |
| Öncelik | **P2** — lisans GPL-3.0 (kod kopyalanamaz), 2021'den beri commit yok, ters yön (`.txt` → Module System) ve dar kapsam; yalnız fikir/karşılaştırma listesi |

## Ne yapar (kanıtlı)

- **Komut satırı** (`DecompCLI.cs:20-64`): `decomp-cli [OPTIONS] input output`; seçenekler `-m|--module-type=` (varsayılan `Mode.WarbandScriptEnhancer450`), `-l|--list-module-types`, `-n|--no-id` (ID dosyalarını yazma), `-s|--shaders` (Windows'ta shader decompile), `-h|--help`. Girdi tek dosya ya da klasör olabilir (`Common.InputFile` ayarı `:82-88`); çıktı klasörü yoksa oluşturulur (`Core/Decompiler.cs:50-58`).
- **Sürüm/oyun profilleri:** `Core/Common.cs:11-17` `enum Mode { Caribbean = 3, WarbandScriptEnhancer450 = 2, WarbandScriptEnhancer320 = 1, Vanilla = 0 }` — yorumlara göre sırasıyla Caribbean, Warband v1.173 + WSE, Warband v1.153 + WSE, M&B v1.011/1.010. Her profilin operatör/parametre tablosu ayrı dosyada: `Core/Operators/Vanilla.cs` (617 satır), `Warband1153.cs` (986), `Warband1171.cs` (1063), `Caribbean.cs` (1130), `WarbandScriptEnhancer320.cs` (353), `WarbandScriptEnhancer450.cs` (366); ortak `Operator.cs` (164) içinde `Parameter` enum'u (~50 tür: `TroopIdentifier`, `ItemIdentifier`, `PartyIdentifier`, `Position`, `String`, `FloatRegister`, `SceneFlags`, `Color`, `EquipmentOverrideFlags` …) ve `IGameVersion` tabanı var. `Core/Operators/Parser/Parser.cpp` (329 satır) komut listesindeki parametre adlarını `Parameter.*` eşlemesine çeviren bir tablo üretici geliştirici aracıdır.
- **Modül çözümü:** `Core/` altında her modül dosyası için ayrı çözücü sınıf var — `Items`, `Troops`, `Parties`, `PartyTemplates`, `Factions`, `Quests`, `InfoPages`, `Menus`, `Dialogs`, `MissionTemplates`, `Presentations`, `Scenes`, `SceneProps`, `Scripts`, `Triggers`, `SimpleTriggers`, `Sounds`, `Music`, `Meshes`, `Skins`, `MapIcons`, `ParticleSystems`, `Postfx`, `TableauMaterials`, `Strings`, `QuickStrings`, `Skills`, `Animations`, `GroundSpecs`, `Flora`, `Skyboxes`, `Text`, `Trie`, ayrıca `WSE2/` (`Shaders`, `PhysicsMaterials`), `Caribbean/` ve `Vanilla/` varyantları. Örnek: `Core/Items.cs:17-49` `item_kinds1.txt` başlığındaki kayıt sayısını okuyup her item için mesh/faction/trigger alanlarını atlayarak ID listesi çıkarır.
- **Çıktı:** `ProcessFullModule` (`Core/Decompiler.cs:349-365`) `variables.txt`'i kopyalar, `module_constants.py` yazar (Vanilla'da farklı sabit metni) ve 27 modül dosyasını (`actions`, `conversation`, `factions`, `info_pages`, `item_kinds1`, `map_icons`, `menus`, `meshes`, `mission_templates`, `music`, `particle_systems`, `parties`, `party_templates`, `postfx`, `presentations`, `quests`, `scene_props`, `scenes`, `scripts`, `simple_triggers`, `skills`, `skins`, `sounds`, `strings`, `tableau_materials`, `triggers`, `troops`) + 3 veri dosyasını (`flora_kinds`, `ground_specs`, `skyboxes`) işler. Tek dosya modunda `.fx`/`.fxo` shader, `core_shaders.brf` / `core_physics_materials.brf` WSE2 çözümü de var (`Core/Decompiler.cs:321-346`).
- **Test yoktur:** Depoda test projesi/test dosyası bulunmuyor (`rg` ile `test` eşleşmesi yok); `build_linux.sh` yalnız `dotnet build --configuration Release --runtime linux-x64` çalıştırır. README (`README.md:1-6`) aracı "herhangi bir modun module system'ini, yazarı yayımlamış olsun olmasın" diye tarif eder ve yalnız kendi kullanımı için olduğunu, başkasının koduyla yayımlanan eserlerin izinsiz kaynak kullanımı sayılacağını yazar.

## Lisans ve kod alınabilir mi

- **Kod kopyalanamaz (GPL-3.0).** `LICENSE` GNU GPL v3 tam metnidir; GitHub API `GPL-3.0` doğrular. UW PolyForm-Noncommercial-1.0.0 ile copyleft uyumsuzdur: C# kaynak dosyaları, `Parser.cpp`, operatör tabloları (kod ifadesi olarak) ve doküman metni UW deposuna taşınmaz, türetilmiş kod yazılmaz.
- Yalnız **fikir, davranış, iş akışı ve format gözlemi** alınabilir: hangi `.txt` dosyalarının hangi sırayla işlendiği, hangi modül profillerinin ayrıldığı, operand türlerinin sınıflandırılma kategorileri (gerçek bilgi/olgu düzeyinde), tek-dosya kipi. Kaynak bağlantısı raporda verilir.
- README'nin etik uyarısı ayrıca bağlayıcıdır: decompile edilen üçüncü taraf mod kodunun yayımlanması/parite korpusuna alınması için mod sahibinin izni gerekir; notlar (`notlar/04-corpus.md:39`) da bunu tekrarlar.

## UW'ye somut kazanç

- **`crates/uw_decomp` için karşılaştırma listesi:** UW'de zaten `uw_decomp` ("Native -> UW decompiler and its round-trip measure", `crates/uw_decomp/src/lib.rs:1-9`; `decompile.rs`, `roundtrip.rs`, `txt.rs`, `decompile/writers.rs`) ve Module System adlandırma yerleşimi (`writers.rs:234`: `module_parties` / `ID_parties` / `p_id` gibi) var. decomp-cli, aynı işi Module System `.py` hedefiyle yapan eski bir emsal olarak **hangi modül dosyalarının kapsanması gerektiği** (27 modül + 3 veri dosyası; `conversation`, `quests`, `mission_templates`, `presentations`, `scene_props`, `tableau_materials`, `simple_triggers`, `triggers` dahil) ve **oyun sürümüne göre operatör farkları** (Vanilla 1.010/1.011, Warband 1.153, 1.171, WSE 3.20/4.50, Caribbean) için kapsam kontrol listesi sağlar.
- **Operand türü sınıflandırması fikri:** `Operator.cs:7-60` `Parameter` enum'undaki kategoriler (troop/item/party/quest/menu/script/scene/string/position/float register/renk/bayrak/slot vb.) UW `uw_decomp` operand çözümlemesinde `RawArg` (Int/Str) üstüne anlam etiketi eklemek için fikir verir; tablo içeriği GPL olduğundan kopyalanmaz, UW kendi atlasından (`uw_atlas`) üretir.
- **Tek dosya / parçalı çalışma ve shader-BRF kapsamı:** Kullanıcının tek bir modül dosyasını çözmesi ve WSE2'nin shader/physics materyallerini ayrı ele alması, `uw_decomp` için ileride "dosya seçerek decompile" ve WSE2 varlık kapsamı fikri.
- **Doğrudan alınacak kod yok:** C#/.NET 5 ve `NDesk.Options` bağımlılığı Rust'a zaten uymaz; 2021'de durmuş, testi yoktur, çıktı biçimi güncel Module System sürümleriyle doğrulanmamıştır.

## Maliyet (gün)

- **Yalnız referans okuma: 0,5 gün** — `Common.cs` `Mode` listesi, `Decompiler.cs` dosya listesi ve `Operators/*` profil ayrımını okuyup `uw_decomp` kapsam/eşleme notuna çıkarmak; kod alınmaz.
- **UW tarafında kapsam genişletme (referanstan bağımsız): 2-5 gün** — eksik modül dosyası/operatör profili eklemek `uw_decomp` + `uw_atlas` + roundtrip golden testleriyle yapılır; decomp-cli kodu kullanılmaz.
- **decomp-cli'yı çalıştırıp çıktı üretmek: 0 gün önerilmez** — .NET 5 ortamı, test yokluğu ve GPL çıktı karışma riski; ihtiyaç halinde UW'nin kendi decompiler'ı esastır.

## Riskler ve tuzaklar

- **GPL-3.0 kirliliği:** C# dosyalarından veya `Parser.cpp`/operatör tablolarından yapılan çeviriler türev eser sayılır; UW'ye syntax düzeyinde bile kopyalama yapılmamalı. `uw_decomp` yazılırken bu repoya bakılıp benzer adlar/tablolar kullanıldıysa temiz oda ayrımı belgelenmeli.
- **Etik/hukuki uyarı:** README, izinsiz mod kodunun decompile edilip yayımlanmasına açıkça karşı çıkar; parite testlerinde decomp-cli çıktısı kullanılmamalı, mod sahibi izni olmadan modül dosyaları korpusa alınmamalı.
- **Bakımsız ve küçük:** Son commit 2021-04-25, 1 yıldız, test yok; Warband 1.171/WSE dışındaki yeni sürümler veya WSE2 tam kapsamı doğrulanmamış; C# kaynakta `Thread.Abort()` (`Decompiler.cs:36`), sabit kodlu Windows yolları vb. eski desenler var.
- **Yanlış güven:** "Module System'in tamamını çevirir" iddiası README'de geçse de test/golden olmadığı için doğrulanmamış; çıktıların doğruluğu bağımsız kontrol ister.
- **Yön farkı:** UW'nin hedefi `.txt` → UW'dir; decomp-cli `.txt` → Module System `.py` üretir. Aritmetik/ifade düzeni, ID dosyası adlandırması ve `module_constants.py` gibi yerleşimleri farklıdır; bire bir ölçüt olarak kullanılmamalıdır.

## Öneri

**Yalnız referans (P2); kod kopyalama yok.** İlk somut adım: `crates/uw_decomp` kapsamını (`decompile.rs`, `txt.rs`, `decompile/writers.rs`) decomp-cli'nin `Decompiler.cs:349-365` dosya listesi ve `Common.cs:11-17` sürüm profilleriyle karşılaştıran kısa bir boşluk listesi çıkar; hangi modül dosyası/operatör ailesi UW atlasında eksikse ayrı ROADMAP/CHECKUP maddesi olarak yaz (bu raporda kod alınmaz). Lisans ve etik uyarı nedeniyle decomp-cli çıktısı UW test fixture'ı olarak kullanılmaz.
