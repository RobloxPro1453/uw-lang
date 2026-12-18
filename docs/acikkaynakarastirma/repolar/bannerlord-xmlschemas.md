# Bannerlord.XmlSchemas

> **Özet:** Bannerlord `SubModule.xml`, dil çeviri dosyaları, MCM dış ayarları ve Lua/Python modül varyantları için 6 küçük XSD şemasından oluşan lisanssız depo; dosyalar kopyalanamaz, ancak alan listesi ve şema deseni UW manifest/çeviri/ayar doğrulaması ve editör otomatik tamamlaması için hızlı bir format referansıdır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.XmlSchemas> |
| Son commit | 2024-04-12, `697056c` (`ungh.cc` `pushedAt=2024-04-12T10:38:24Z`; `commits.atom` 2024-04-12T10:38:24Z; `git log -1` 2024-04-12 13:38:24 +0300, “Update SubModulePython.xsd”) |
| Lisans | **Belirtilmemiş / lisanssız** — klonda `LICENSE` dosyası yok; GitHub repo sayfasında lisans alanı yok; README lisans söylemi içermiyor; dosyalarda lisans başlığı yok |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-xmlschemas/` — SHA `697056ce40af6042ff066a45016609edc95a5434` (`git log -1`; `master`) |
| Dil / boyut | XML Schema (XSD), Markdown — 7 dosya, 0,03 MB; 6 `.xsd` (toplam 737 satır), test yok |
| Öncelik | P1 — lisanssız olduğu için dosyalar kopyalanamaz; alan/doğrulama envanteri UW manifest ve çeviri doğrulaması + Studio otomatik tamamlama için düşük maliyetli referans |

> **Web doğrulaması (erişim 2026-12-18):** GitHub REST API bu oturumda HTTP 403 (rate limit) verdi. Repo GitHub HTML'de HTTP 200, `isArchived=false`, `defaultBranch=master`; HTML'de lisans etiketi yok. Son push `ungh.cc` aynasından, commit klon + `commits.atom`dan doğrulandı.

## Ne yapar (kanıtlı)

Depo kod değil, **6 adet XML Schema (XSD) veri sözleşmesidir**; README yalnız bu şemaları ve XML köküne `xsi:noNamespaceSchemaLocation` ekleyerek kullanımı listeler. Klondaki tüm dosyalar incelendi:

- **`SubModule.xsd` (190 satır) — modül manifesti:** Kök `Module` (`ModuleType`); zorunlu sıralı `Id`, `Name`, `Version`; isteğe bağlı `DefaultModule` (boolean), `ModuleCategory` (`Singleplayer`/`Multiplayer`/`Server`), `ModuleType` (`Official`/`OfficialOptional`/`Community`), `Url`, `UpdateInfo` (desen kısıtı: `NexusMods:[0-9]+` veya `GitHub:kullanıcı/repo`), `DependedModules` (`DependedModule`: zorunlu `Id`, isteğe bağlı `DependentVersion`, `Optional`), `ModulesToLoadAfterThis`, `IncompatibleModules`, `DependedModuleMetadatas` (`DependedModuleMetadata`: zorunlu `id`, zorunlu `order` = `LoadBeforeThis`/`LoadAfterThis`, isteğe bağlı `version`, `optional`, `incompatible` — son ikisi şemada `xs:string`), `SubModules` (her `SubModule`: `Name`, `DLLName`, `SubModuleClassType`, `Assemblies`, `Tags`) ve `Xmls` (`XmlNode`: `XmlName` + `IncludedGameTypes`). `Url`, `UpdateInfo` ve `DependedModuleMetadatas` “Community extension” olarak işaretlenmiş.
- **`SubModuleLua.xsd` / `SubModulePython.xsd` (181'er satır):** `SubModule.xsd` ile aynı üst alanlar; farkları `DLLName` yerine `ScriptName`, `Assembly`/`Assemblies` bloğunun kalkması ve `SubModules` içindeki öğe adının `SubModuleLua` / `SubModulePython` olması. İki dosya arasındaki fark yalnız tip ve öğe adlarıdır.
- **`MCMExternalSettings.xsd` (119 satır) — MCMv5 dış ayarları:** Kök `Settings` (`Id`, `DisplayName`, `FolderName`, `SubFolder`, `UIVersion`, `SubGroupDelimiter`, `FormatType`) → `Properties` + `PropertyGroups` (`PropertyGroup` tekrarlanabilir, `DisplayName`). Özellik tipleri `PropertyText`, `PropertyBool` (`IsToggle`), `PropertyInteger` (`MinValue`/`MaxValue`), `PropertyFloatingInteger` (`float` sınırları), `PropertyDropdown` (`Values` → tekrarlanan `Value`, `SelectedIndex`); hepsi `PropertyBaseType`'tan (`Id`, `DisplayName`, `Order`, `HintText`, `RequireRestart`) türer.
- **`ModuleLanguage.xsd` (46 satır) — çeviri dosyası:** Kök `base` → `tags` (içinde `tag language`; “Used before e1.8.0” notuyla), `strings` (`string id`, `text` zorunlu, tekrarlanabilir) ve `functions` (`function functionName`, `functionBody` zorunlu, tekrarlanabilir).
- **`ModuleLanguageData.xsd` (20 satır) — dil tanımlayıcı:** Kök `LanguageData` (`id`, `name`, `subtitle_extension`, `supported_iso`, `under_development` zorunlu) → tekrarlanan `LanguageFile` (`xml_path` zorunlu).
- **Test/örnek yoktur:** Klonda XSD'lerin doğruluğunu sınayan örnek XML, test veya CI workflow'u bulunmaz; son commit 2024-04-12'dir ve depo o tarihten beri güncellenmemiştir.

## Lisans ve kod alınabilir mi

- **Lisans belirtilmemiş — dosyalar kopyalanamaz.** Ne `LICENSE`, ne GitHub lisans etiketi, ne README'de izin vardır. XSD'ler veri şeması olsa da kural gereği “lisanssız/belirsiz → yalnız fikir, format, yerleşim”; dosyaların metni birebir UW deposuna alınmamalı, türetilmiş şema/validator kendi yazılmalıdır.
- Alan adları, türler ve kısıtlar (ör. `ModuleType` enum'ı, `UpdateInfo` deseni, `DependedModuleMetadata.order`) bir format gözlemi olarak okunup UW'nin kendi isimlendirmesiyle yeniden ifade edilebilir; kaynak bağlantısı ve erişim tarihi verilir.

## UW'ye somut kazanç

- **`uw check` / manifest doğrulaması:** UW'nin mod/paket manifesti için benzer sıralı, tipli bir şema tanımlamak: zorunlu kimlik/ad/sürüm, modül türü kategorileri, bağımlılık (`id`, sürüm, opsiyonel), yükleme-sırası (`loadBefore`/`loadAfter`), uyumsuzluk, güncelleme kaynağı deseni (NexusMods/GitHub benzeri) ve gömülü alt modül/xml listeleri. `uw check` her alanı ayrı tanılama koduyla raporlar (eksik zorunlu, bilinmeyen enum, geçersiz desen, yinelenen öğe, sıra ihlali).
- **Studio manifest editörü:** Enum alanlarında liste, desen alanlarında anlık doğrulama, zorunlu/opsiyonel ayrımı ve açıklama balonları için alan envanteri; `DependedModuleMetadatas` gibi “id + sıra + sürüm + opsiyonel + uyumsuzluk” satırlarını tablo olarak düzenleme.
- **Çeviri ve ayar şemaları:** `uw translate` / Studio çeviri paneli için `LanguageData` (dil dosyası listesi, ISO kodu, alt yazı uzantısı, geliştirme durumu) ve `ModuleLanguage` (`strings` + `functions`; eski `tags` biçiminin geriye dönük okunması) alanları örnek olur. Mod ayarları (`MCMExternalSettings` karşılığı) için tipli ayar özellikleri (`text/bool/int/float/dropdown`, min/max, `RequireRestart`, varsayılan) ve yerelleştirilebilir etiketler tasarlanabilir.
- **Dil sürümü ayrımı:** `ModuleLanguage.xsd`'teki “Used before e1.8.0” ve `SubModuleLua/Python` varyantları gibi şema farklarını sürüm etiketiyle taşımak, UW'de de bir formatın hangi sürümden itibaren geçerli olduğunu makinece okunur tutmayı gerektirir (Maksimum kapsam ilkesi).

## Maliyet (gün)

**~2 gün (sıfırdan; dosya kopyalanmaz).** 0,5 gün alan envanteri ve UW manifest şeması tasarımı (kendi adları + dokümantasyon); 0,5 gün şema + doğrulayıcı Rust kodu ve tanılama kodları; 0,5 gün Studio/CLI otomatik tamamlama ve hızlı düzeltme bağlantısı; 0,5 gün geçerli/geçersiz fixture testleri. XSD ayrıştırıcı kütüphanesi eklemek yerine UW'nin kendi tipli şema tablosunu kullanmak daha ucuz ve denetlenebilirdir.

## Riskler ve tuzaklar

- **Lisanssız:** XSD dosyalarının içeriği veya birebir kopyası hukuki belirsizlik taşır; yalnız alan/desen fikirleri alınıp kod ve metin sıfırdan yazılmalı.
- **Eski ve bakımsız:** Son commit 2024-04-12; `SubModule.xsd`'de `optional`/`incompatible` alanları `xs:boolean` yerine `xs:string` (gevşek) ve `DependedModuleMetadata` sırası zorunlu; bu şemalar Bannerlord'un güncel tüm alanlarını kapsıyor olmayabilir, tek otorite sayılmamalı.
- **XSD 1.0 sınırları:** Koşullu zorunluluklar (ör. `ModuleType` Official ise başka alan gerekli), çapraz alan tutarlılığı (bağımlılık döngüsü, aynı ID'nin iki kez tanımı, sürüm aralığı) XSD ile ifade edilemez; UW'de bunlar `uw check` üzerinde ayrı semantik doğrulama olarak kalmalı.
- **Bannerlord adlandırması:** `SubModule.xml`, `DependedModuleMetadatas`, MCM gibi adlar UW manifestine olduğu gibi alınmamalı; UW kendi kavram adlarını kullanıp yalnız kapsamı örnek almalı.

## Öneri

**Yalnız referans (lisanssız; dosyalar kopyalanmaz).** İlk somut adım: UW manifest alanlarını tek bir tabloda (`alan`, `tip/enum`, `zorunlu`, `tekrar`, `varsayılan`, `tanılama kodu`, `hangi sürümden beri`) toplamak; bu tablodan hem `uw check` doğrulayıcısını hem Studio otomatik tamamlamasını besleyen tek kaynaklı Rust şema modelini kurmak ve geçerli/geçersiz manifest fixture'larıyla test etmek.
