# loot/skyrimse (LOOT Skyrim Special Edition masterlist)

> **Özet:** Tek dosyalık (`masterlist.yaml`, 1,15 MB / 30.210 satır) Skyrim Special Edition LOOT masterlist verisi; 3.172 eklenti kaydı, 47 yük grubu, YAML anchor'lı mesaj şablonları, koşul ifadeleri, gereksinim/`after` ilişkileri, etiket ve CRC'li temizleme (clean) bilgisi içerir. **CC0-1.0** olduğu için veri atıfsız alınabilir; ancak asıl değer UW Pack'in kural/koşul/uyarı şeması ve zengin test korpusu için format referansıdır (P1).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/loot/skyrimse> |
| Son commit | 2026-12-13, `8f4c48e` (`git log -1`: `2026-12-13T00:28:16-08:00`, "Update `AnimFramework` anchor (#3262)"; GitHub API `commits?per_page=1` aynı SHA, `default_branch=v0.29`, `archived=false`, erişim 2026-12-18) |
| Lisans | CC0-1.0 — GitHub API `license.spdx_id=CC0-1.0`; `LICENSE:1-3` "Creative Commons Legal Code / CC0 1.0 Universal" |
| Klon | `_yerel/acikkaynakarastirma/repolar/skyrimse/` — SHA `8f4c48e9dda67a092c4a30fa77aea99f4ffc7f91` (`git clone --depth 1`; `git log -1`) |
| Dil / boyut | YAML veri (kod yok); GitHub API `size=15.845 KB` (~15,8 MB), 152★; klonda asıl dosya `masterlist.yaml` 1.152.924 bayt / 30.210 satır (`Get-Content` satır sayımı); yanında yalnız `README.md`, `CONTRIBUTING.md`, `LICENSE`, `.github/workflows/ci.yml` |
| Öncelik | **P1** — RAPOR'da P1; Skyrim'e özgü 3.172 kayıt doğrudan UW'ye taşınmaz, ancak şema çeşitliliği ve CC0 test korpusu v0.5 Pack/kural motoru tasarımı için referanstır. |

## Ne yapar (kanıtlı)

- **İçerik:** README tek cümleyle "This repository holds the LOOT masterlist for TES V: Skyrim Special Edition" der (`README.md:1-5`). Depoda uygulama kodu yoktur; tek veri dosyası `masterlist.yaml` ve CI doğrulama tanımı vardır. `CONTRIBUTING.md:10-24` masterlist'lerin **sürümlendiğini** (LOOT sürümüne uygun dalda çalışılmalı), biçimin `loot-api.readthedocs.io` üzerinde tam belgelendiğini, her commit/PR'ın otomatik bir validator'dan geçtiğini ve kullanıcının kendi LOOT kurulumunda denemesi gerektiğini söyler.
- **Bölümler (satır kanıtlı):** `prelude:` 4, `common:` 253, `bash_tags:` 456, `globals:` 529, `groups:` 749, `plugins:` 925. Dosya başı yorumu LOOT'un `bash_tags`, `globals`, `groups`, `plugins` dışındaki bölümleri yok saydığını, `common`/prelude'un yeniden kullanılan veriyi depolamak için olduğunu yazar (`masterlist.yaml:1-4`).
- **Mesaj şablonları / prelude:** `prelude:` altında YAML anchor'ları (ör. `&alreadyInX` `type: error`, `content: 'Delete. Already included in {0}.'`; `&compatIssuesWithX`, `&compatPatch`, `&corrupt`, `&deletePlugin`, `&languageX` gibi `say`/`warn`/`error` türleri; `subs: [ '' ]` parametre yuvaları) tanımlanır (`masterlist.yaml:4-252`). Eklentiler bu anchor'ları `<<: *obsolete` / `<<: *patch3rdParty` birleştirme anahtarıyla ve `subs:` / `condition:` ile kullanır (ör. USSEP kaydı `masterlist.yaml:2052` sonrası: `<<: *obsolete`, `<<: *patch3rdParty`, `subs`, `version(...)`/`checksum(...)`/`file(...)` koşulları).
- **47 yük grubu:** `groups:` bölümü (`:749-924`) `mainGroup` → `ccGroup after [*mainGroup]` → `unofficialPatchesGroup after [*ccGroup]` → `scriptOptimizationGroup` → `fixesGroup` → `frameworksGroup` → `earlyLoadersGroup` → `newContentGroup` → `underridesGroup` → `default` → `lowPriorityGroup` → `icaioGroup` → `pceGroup` → `racesGroup` → `standingStoneEffectsGroup` → `economyGroup`… zinciriyle sürer; her grup `name`, isteğe bağlı `description`, `after:` listesi taşır. Bu yapı LOOT'un soft grup sıralamasının somut veri örneğidir.
- **Eklenti kayıtları (`plugins:` 925+):** Satır bazlı sayımda 3.172 `- name:` kaydı vardır; bunların 1.870'inde `url`, 202'sinde `group`, 486'sında `after`, 180'inde `req`, 284'ünde `inc`, 706'sında `msg`, 702'sinde `tag`, 1.198'inde `clean` alanı bulunur (PowerShell metin taraması; `condition:` geçen satır sayısı 1.577). Örnek `SkyUI_SE.esp` (`:2804`): üç `url` girişi, `group: *fixesGroup`, `req:` altında `*SKSE`, `*SKSEVR` ve koşullu `SKSE/Plugins/skyrimvrtools.dll` dosyası (`condition: 'file("../SkyrimVR.exe")'`), `clean: crc: 0xC2C1B895 util: 'SSEEdit v4.1.5p 32bit fix version'`. `Better Dynamic Snow( SE)?\.esp` (`:2838`) eklentisi `tag: [ Graphics ]`, `group: *earlyLoadersGroup` ve `after:` listesiyle kayıtlıdır; eklenti adları regex gibi desenler de içerebilir.
- **Koşul ifade dili:** Kayıtlarda `version("dosya.esp", >=, "4.3.1")`, `product_version("../SkyrimSE.exe", <, "1.6.1130.0")`, `checksum("meshes/...", CBBD41AB)`, `file(...)`, `readable(...)`, `active(...)` ve `and`/`or`/`not` birleşimleri geçer (`masterlist.yaml:2054-2120` çevresi). Bu, UW Pack için "koşullu uyarı/uyumluluk kuralı" ifade dilinin somut örneğidir; belgelenmiş sözdizimi bu depoda değil `loot-api.readthedocs.io`'dadır (`CONTRIBUTING.md:14`).
- **CI:** `.github/workflows/ci.yml` yalnızca `loot/prelude/.github/workflows/masterlist-ci.yml@v0.29` yeniden kullanılabilir iş akışını çağırır; ayrı bir yerel test/validator kodu yoktur. Bu incelemede validator çalıştırılmadı (harici iş akışı + LOOT kurulumu gerekir).

## Lisans ve kod alınabilir mi

- **Alınabilir (CC0-1.0), atıf hukuken zorunlu değil.** GitHub API `CC0-1.0`; `LICENSE:1-3` CC0 1.0 Universal metnini taşır. README kuralı CC0'ı "kod alınabilir (atıf ve lisans bildirimiyle)" sınıfına koyar; pratikte UW'ye veri alınırsa "kaynak: loot/skyrimse, CC0-1.0, SHA ..." notu yine de yazılmalıdır (izlenebilirlik için; hukuki zorunluluk değil).
- **Kod yok:** Depoda kopyalanacak uygulama kodu yoktur; alınabilecek olan YAML verisi ve/veya ondan çıkarılan test örnekleridir. `CONTRIBUTING.md`/`README.md` metinleri de CC0 kapsamındadır; biz yine de olduğu gibi kopyalamayız, kendi şemamızı yazarız.
- **Üçüncü taraf izleri:** Kayıtlarda mod adları, geliştirici/URL'leri ve ticari markalar geçer; CC0 telif lisansını feragat eder, marka haklarını kapsamaz. UW'ye örnek/test verisi alınırken Skyrim'e özgü URL/isimler taşınacaksa yalnız test kurgusu olarak ve kaynak belirtilerek tutulmalı, ürün içeriği/önerisi yapılmamalıdır.

## UW'ye somut kazanç

- **UW Pack kural/uyarı şeması için zengin alan envanteri:** Bu tek dosya, LOOT'un eklenti başına hangi metadata'yı modellediğini somut gösterir: `url` (kaynak bağlantıları), `group` (yük grubu), `after`/`req`/`inc` (sıralama ve gereksinim/uyumluluk ilişkileri), `msg` (koşullu mesaj: tür + şablon + parametre + koşul), `tag` (araç etiketi önerisi, ör. Bash Tag), `clean` (CRC + hangi araç sürümüyle temizlendiği). UW Pack manifest/rapor şeması tasarlanırken "hangi alan eksik?" listesi buradan çıkarılır; adlar ve yapı UW'ye göre sadeleştirilir (Skyrim'in `ESP/ESL` kavramları taşınmaz).
- **Koşullu mesaj motoru fikri:** `prelude` anchor'ları + `subs` + `condition` birleşimi, aynı uyarıyı (ör. "şu üçüncü taraf yaması gerekli") farklı dosya/sürüm/checksum durumlarına göre tek şablondan üretmenin yolu. UW dilinin kendi ifade gücüyle (saf UW kodu ya da PP'de tipli kural ifadesi) koşullar yazılabilir; LOOT'un YAML içi mini-ifade dili taklit edilmemeli, yalnız ihtiyaç listesi çıkarılmalıdır: dosya var mı, sürüm karşılaştırması, içerik özeti (hash/CRC), etkin mi, ve/veya/değil.
- **Grup zinciri ve "neden bu sıra" raporu:** 47 grubun `after` zinciri (`mainGroup` → … → `default` → …) UW Pack'te paket kategorileri/tercih sıraları için örnek; kullanıcıya "X, Y'den sonra çünkü Z grubunda" açıklaması üretecek rapor şeması için somut alan adları verir. `loot/loot` raporundaki hard/soft kural modeliyle birlikte okunmalıdır.
- **CC0 test korpusu:** YAML ayrıştırıcı/doğrulayıcı ve kural motoru için gerçekçi, lisansı temiz bir korpus. Tüm 1,15 MB alınmak zorunda değil; `prelude` + birkaç grup + 10-20 eklenti kaydından oluşan küçük bir "altın" kırpıntı (kaynak/SHA notuyla) UW Pack validator testlerinde kullanılabilir. Bu, `skyrimse/CONTRIBUTING.md:22-24`'teki "sözdizimi doğru ama etki yanlış olabilir" dersini test tasarımına taşır.
- **Sınır:** Bu depo bir motor ya da kural çalıştırıcı değildir; koşulların nasıl değerlendirildiği, CRC/clean bilgisinin nasıl uygulanacağı `libloot` tarafındadır (bu raporda incelenmedi). Değer veri modeli + alan envanteri + lisansı temiz test verisidir.

## Maliyet (gün)

- **Şema/alan envanteri çıkarımı: 0,5 gün** — `masterlist.yaml` bölümleri, `prelude` anchor'ları, 47 grup zinciri ve eklenti kayıtlarındaki alan türleri okunup UW Pack metadata öneri tablosuna dönüştürülür; harici LOOT şema belgesiyle terimler doğrulanır.
- **İsteğe bağlı CC0 test kırpıntısı + validator testi: 1–2 gün** — 10-20 kayıtlık örnek YAML (veya UW'nin kendi sade biçimine çevrilmiş karşılığı) ile "bilinmeyen alan / geçersiz koşul / çözülemeyen anchor" gibi hata senaryoları; kaynak/SHA ve CC0 notu dosya başında.
- **Kod taşıma: 0 gün** — Depoda kod yok; Skyrim'e özgü 3.172 kaydı ürüne taşımak UW için değersiz ve gereksizdir.

## Riskler ve tuzaklar

- **Şema bu depoda tanımlı değil:** Geçerli alanların ve koşul dilinin otoritesi harici `loot-api.readthedocs.io` belgesi + `libloot` kodudur; yalnız bu YAML'a bakarak "şema budur" demek eksik/yanlış olur. Dal `v0.29` belirli LOOT sürümüne bağlıdır; biçim sürümler arasında değişebilir.
- **YAML karmaşıklığı:** `<<:` birleştirme anahtarı, anchor/alias'lar, tek tırnak kaçışları, regex içeren eklenti adları ve 1,15 MB'lık tek dosya; basit bir YAML ayrıştırıcıyla doğrudan alınması risklidir. UW kendi biçimini seçerse bu karmaşıklığı miras almak zorunda değildir.
- **Bağlam ve yanlış güven:** Kayıtların çoğu Skyrim SE dosya adları, Nexus/Bethesda URL'leri ve xEdit/SSEEdit sürümlerine özgüdür; Warband modülünde karşılığı yoktur. `clean` CRC'leri eklenti baytına özeldir, örnek niyetine kullanılamaz. Koşulların doğruluğu LOOT validator'ının kapsamına bağlıdır; `CONTRIBUTING.md:24` sözdizimi geçse bile davranışın kullanıcı testi gerektirdiğini açıkça söyler.
- **Veri güncelliği:** Masterlist sık değişir (son commit 2026-12-13); rapordaki sayımlar 2026-12-18'de klonlanan `8f4c48e` anına aittir, sonraki commit'lerde artar/azalır.
- **Lisans:** CC0 geniş ve rahattır; tek dikkat, dosyadaki üçüncü taraf mod adı/URL/marka içeriğini UW ürünüymüş gibi sunmamak ve kaynak SHA'sını kaydetmektir.

## Öneri

**Yalnız referans + sınırlı CC0 test verisi — P1.** İlk somut adım: `masterlist.yaml`'ın `prelude` + `groups` + 5-10 çeşitli eklenti kaydını (req/after/msg/tag/clean/condition örnekleri) gösteren 1-2 sayfalık "alan envanteri + koşul ihtiyaç listesi" notu çıkar; UW Pack'in sade metadata biçimi ve validator testleri için CC0 kırpıntı kullanılacaksa dosya başında kaynak repo, SHA, CC0-1.0 notu ve "Skyrim SE'ye özgü örnek" etiketi zorunlu olsun. Ürün mantığına bu dosyadan kod/koşul kopyalanmaz; `loot/loot` raporundaki sıralama modeliyle birlikte değerlendirilir.
