# Bannerlord.ReferenceAssemblies.Documentation

> **Özet:** Her Bannerlord sürümü için referans assembly'lerden DocFX ile API sitesi üreten, metadata/render işini ikiye ayıran ve tarayıcıda iki sürümün API farkını (önce ikili uyumu bozan değişiklikler) gösteren lisanssız bir dokümantasyon hattı; kod alınamaz, sürüm karşılaştırma indeksi + parmak izi + delta formatı fikir olarak UW Studio/`uw explain` için değerlidir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/BUTR/Bannerlord.ReferenceAssemblies.Documentation> |
| Son commit | 2026-12-06, `657a5f3` (`ungh.cc` `pushedAt=2026-12-06T12:06:30Z`; `commits.atom` 2026-12-06T12:06:30Z; `git log -1` 2026-12-06 14:06:30 +0200, “Update render.yml”) |
| Lisans | **Belirtilmemiş / lisanssız** — klonda `LICENSE` dosyası yok; GitHub repo sayfasında `license` alanı yok; README lisans söylemi içermiyor (yalnız `generate-docfx-config.py:246-249` “BUTR's copyright covers this site” diyor, bu bir lisans izni değil) |
| Klon | `_yerel/acikkaynakarastirma/repolar/bannerlord-referenceassemblies-documentation/` — SHA `657a5f39ddf70e05d8955c42534f0cf7037a6966` (`git log -1`; `dev`) |
| Dil / boyut | Python, C#, JavaScript, Bash, YAML, DocFX — 28 dosya, 0,16 MB; 3 `.py`, 3 `.cs`, 3 `.js`, 2 workflow; test dosyası yok |
| Öncelik | P1 — lisanssız olduğu için kod alınamaz; ancak API indeksi + sürüm farkı + parmak izi tasarımı UW Studio sürüm karşılaştırma paneli ve `uw explain` için doğrudan fikir verir (envanterdeki P2'den yükseltildi) |

> **Web doğrulaması (erişim 2026-12-18):** GitHub REST API bu oturumda HTTP 403 (rate limit) verdi. Repo GitHub HTML'de HTTP 200, `isArchived=false`, `defaultBranch=dev`; HTML'de lisans alanı bulunmadı. Son push `ungh.cc` aynasından, commit klon + `commits.atom`dan doğrulandı.

## Ne yapar (kanıtlı)

- **İkiye ayrılmış boru hattı:** README ve workflow başlıkları hattı ayırır: `metadata.yml` (oyuna/NuGet paketlerine bağlı yarı) her oyun sürümü için `PackageDownloader` ile referans paketleri indirir, `docfx metadata` üretir ve `meta/<id>` GitHub release'ine sıkıştırılmış arşiv + `manifest.json` koyar; `render.yml` (site tasarımına bağlı yarı) arşivi alıp şablon/landing sayfası/`docfx build`/SSH rsync deploy yapar, NuGet'e hiç dokunmaz. İki yarı yalnız release üzerinden buluşur.
- **Sürüm kimliği disiplini:** Kanonik kimlik `v1.5.2` (release) ve `e1.5.2` (early access) önekini her yerde taşır; site yolu `/v/<sürüm>/` veya `/e/<sürüm>/`; dar sayısal girdi release kabul edilir. `generate-docfx-config.py` docstring'i iki çizginin aynı numarayı paylaşabildiği için önek olmadan asla kimlik kurulmaması gerektiğini vurgular.
- **DocFX girdisi planlama:** `build/generate-docfx-config.py` (`plan` / `render` alt komutları) paket envanterinden `docfx-meta.json`, `api-delta.json`, `api/toc.yml`, `version.json` üretir. Modül kümesi sürüme göre değiştiği için (Multiplayer 1.2'de gelir, `DedicatedCustomServerHelper` 1.1'den sonra kalkar, `NavalDLC`/Server/ModdingKit daha az build'de vardır) yapılandırma elle değil build başına üretilir. Aynı assembly birden çok paketteyse birincil sıraya göre tek bölüme atanır; platform entegrasyonları (Steam/Epic/GOG/BattlEye), üretilmiş GauntletUI kodu ve test assembly'leri dışlanır.
- **Türev build delta'sı:** `build/apply-api-delta.py` Server ve ModdingKit bölümlerinden istemci bölümlerinde zaten belgelenen tipleri/üyeleri çıkarır; yalnız eklenenleri “partial type” sayfası olarak bırakır, boşalan namespace'leri siler ve çakışan UID'leri `<section>:<uid>` olarak yeniden adlandırır; `api-delta-summary.json` landing sayfası için sonucu saklar.
- **API yüzeyi özeti:** `build/PackageDownloader/ApiSurface.cs` görünür tip/üye/imzaları (public/protected; metod, alan, özellik, olay) sıralı metne çevirip SHA-256 hash'ler; Server/ModdingKit kopyasının istemciden farklı API sunup sunmadığını bu hash ile karar verir, böylece aynı API'yi ikinci kez DocFX'e sokmaz.
- **Sürüm başına karşılaştırma indeksi:** `build/write-api-index.py` her sürüm için `_site/api-index.json` yazar: tip UID'si → tür, namespace, bölüm, assembly, sayfa yolu, tip bildirim hash'i ve üye ID → üye bildirim hash'i. Hash `syntax.content`in nitelik satırları çıkarılmış halidir; “aynı UID farklı hash = ikili uyumu bozan değişiklik” kuralı dosyanın docstring'inde açıktır.
- **Tarayıcıda iki sürüm diff'i:** `docs/_template/my-template/public/compare.js` iki sürümün `api-index.json` dosyasını çekip istemcide karşılaştırır; önce ikili uyumu bozanlar (başka namespace/assembly'ye taşınan tipler, kalkan tipler/üyeler, değişen imzalar) listelenir, eklemeler tam listede kalır. Yalnız parametre tipi değişen üye “kaldırma + ekleme” değil “değişti” olarak katlanır; `versions.js`/`main.js` sürüm seçici ve `/versions.json` yönetimi yapar. `docs/compare.md` kullanıcıya “derlenmiş mod tipi namespace+assembly, üyeyi tam imza ile bağlar” gerekçesini anlatır.
- **Render parmak izi:** `build/fingerprint.sh` her sürüm için `meta=<pkgs> docs=<tree> build=<tree> docfx=<version>` üretir; deploy hedefindeki kayıtlı fingerprint ile karşılaştırılır. Şablon değişince tüm sürümler yeniden render edilir, girdiler aynıysa atlanır. `docs/docfx-build.json` modern şablonu, `_template/my-template` ve `_template/last-modified` eklentilerini kullanır.

## Lisans ve kod alınabilir mi

- **Lisans belirtilmemiş — kod kopyalanamaz.** Ne `LICENSE` dosyası, ne GitHub lisans etiketi, ne README'de lisans izni vardır. `generate-docfx-config.py` yalnız site telif hakkının BUTR'a ait olduğunu söyler; bu, kullanım/dağıtım izni vermez.
- Yalnız **fikir, iş akışı, veri formatı ve yerleşim** incelenebilir; kaynak bağlantısı ve commit verilir. Python/C#/JS kodu veya `docs/_template` dosyaları UW deposuna taşınmaz. Belgelediği API içeriği zaten TaleWorlds'a aittir.

## UW'ye somut kazanç

- **`uw explain` / Studio “sürüm karşılaştır” paneli:** UW'nin kit sözlüğü, motor kelime dağarcığı, tetik/operation imzaları için sürüm başına kompakt bir `api-index` (tip/komut → bildirim hash'i + kaynak konumu) üretip iki sürüm arasındaki farkı üç katmanda göstermek: (1) kırılabilir değişiklikler (kaldırılan/yeniden adlandırılan parametre, taşınan anahtar, değişen imza), (2) kullanımdan kalkanlar, (3) eklemeler. Bu, `uw words`/`uw explain` çıktısına “hangi sürümde eklendi/kalktı/değişti” bilgisi katar.
- **Tek kaynaklı sürüm indeksi:** Ekran/menü/diyalog/operation gibi kavramlar için tarih boyunca değişmeyen UID + bildirim hash'i, Studio'da bir öğenin hangi Native/WSE2 sürümünde var olduğunu önbellekten göstermeyi sağlar; yeni sürüm yayımlandığında yalnız etkilenen kayıtlar yeniden hesaplanır.
- **Parmak iziyle atlanan derleme:** `meta/docs/build/tool` dörtlüsü gibi bir parmak izi (`kit` + `compiler` + `options` + `generated-tree`) UW'nin belge/API kataloğunu ve Studio önbelleğini değişmeyen girdilerde yeniden üretmeden atlamasına örnek olur; `Maksimum kapsam` için tüm girdileri (kit parmak izi, derleyici sürümü, seçenekler, eklentiler) tek manifestte saymak gerekir.
- **Kısmi delta sayfaları:** Server/ModdingKit gibi türev varyantların yalnız “eklediği” üyeleri göstermesi, UW'de türetilmiş modülleri (ör. DLC/ek paket) taban Native'e göre yalnız ek farklarıyla belgelemek için şablon olur.

## Maliyet (gün)

**~3 gün (sıfırdan Rust yazımı; kod kopyalanmaz).** 0,5 gün `api-index` veri şeması + sürüm kimliği kuralları; 1 gün UW katalogundan tip/üye/komut bildirim hash'i ve fark hesabı; 0,5 gün “kırılabilir değişiklik” sınıflandırması + test fixture'ları; 1 gün `uw explain`/Studio panel bağlantısı. DocFX ve GitHub Actions deploy tarafı UW'ye taşınmaz; yalnız çıktı formatı benimsenir.

## Riskler ve tuzaklar

- **Lisans yok:** En büyük risk koddan parça kopyalamak; `compare.js` veya Python betiklerinin mantığı sıfırdan Rust/TS ile yeniden yazılmalı, dosya kopyalanmamalı.
- **DocFX'e özgü varsayımlar:** Betikler DocFX YAML formatına, `syntax.content`, `uid`, `xrefmap` ayrıntılarına ve `docfx --version` çıktısına bağlıdır; UW'nin kendi veri modeli farklı olduğundan doğrudan yapıştırılamaz.
- **README'de bahsedilen `deploy/README.md` bu klonda yok:** README dağıtım açıklaması için `deploy/README.md`'ye link veriyor, ancak dosya listesinde `deploy/` klasörü bulunmuyor; deploy ayrıntıları bu noktada doğrulanamadı.
- **Çok sürümlü site karmaşıklığı:** `v`/`e` önekleri, site kimliği ile kanonik kimliğin farklı olması, eski `pkgs=` fingerprint'lerinden geçiş gibi tarihsel istisnalar betiklere yayılmış; UW'de böyle borç biriktirmemek için sürüm kimliği ve parmak izi baştan tek yerde tanımlanmalı.
- **Test yok:** Klonda otomatik test dosyası görülmedi; davranış iddiaları workflow adımları, docstring'ler ve kod okumasıyla sınırlıdır (bu incelemede çalıştırma yapılmadı).

## Öneri

**Yalnız referans (lisanssız; kod kopyalanmaz).** İlk somut adım: UW katalogundan üretilecek `api-index.json` için minimal şemayı yazmak (`version`, `sections`, her komut/tetik/operation için `uid`, `kind`, `module`, `source`, `declarationHash`, üyeler/parametreler) ve iki Native/WSE2 sürümü arasında “kaldırılan / imzası değişen / eklenen” listesini üreten küçük bir test fixture'ı kurmak; Studio paneli bu formatı tüketsin.
