# SAL-E09 — `migrate` kelimesi hükmü: AÇILMIYOR (M-D2 kanıtlanmamış)

Şerit: SAL-E09 (M9), plan §8 (`docs/bilgi/v1-yuzde50-saldiri-plani.md:169`), taban `6db0324`.
Kural: "`migrate` yalnız M-D2 olumluysa" (`docs/ROADMAP.md:1057`). Bu belge o kapının repo kanıtıyla denetimidir; **kod değişikliği yok**.

## Hüküm

**Olumsuz / kanıtlanmamış → `migrate` açılmıyor.** İki ayrı kapı var; biri geçiyor, öteki geçmiyor:

### Kapı 1 — Perspektif Anayasası: GEÇER (ilkece)

- Anayasa (AGENTS.md düzeltme 2) mekaniğe özgü kelimeyi yasaklar (`sprint`, `stealth`, `cooldown` örnekleri); dil genel yapı taşlarıyla kurulur.
- `migrate to N { … }` bir Warband mekaniği adı değildir: **kalıcı durumun şema sürümü** kavramıdır, her kalıcı-verili dilin genel ihtiyacıdır. Tasarım gerekçesi: DIL_V1 §15 (402-403: `$uw_save_schema < N` ise bir kez çalışan kod) ve §21 gerekçe tablosu (461: "eski kayıt göçü | Django migration" turnusolu).
- Kelime zaten kapılı olarak kapalı listede: `kit-meta/core/words.toml:247-249` (`migrate`, decl, core), gramer `docs/dil/CORE-v0.md:320` ("read, then refused: ROADMAP B3.9").

Yani kelime anayasaya aykırı değil; ama anayasa geçişi tek başına açmaya yetmez — M-D2 kanıt kapısı ayrıca şart.

### Kapı 2 — M-D2 kanıtı (kayıtta sürüm okunur mu): GEÇMEZ

M-D2'nin tanımı `docs/ROADMAP.md:1062`: "kayıtta sürüm okunur mu → `migrate`", ve aynı satır: "Her biri **oyunda tek deney**, adı sonuçla birlikte KNOWLEDGE'a." Kanıt zinciri bugün:

1. **Tasarım şartı açıkça erteliyor:** `docs/ROADMAP.md:1043` (M-K3: "M-D2'ye bağlı: kayıtta sürüm görünüyorsa … görünmüyorsa `migrate` yok"), `:1050` (M2 = `$uw_save_schema` yazımı + S1 deneyi oyunda, sonuç KNOWLEDGE [DENEY]), `:1057` (M9 yalnız olumluysa; olumsuzsa `[-]`). DIL_V1 §15 (403): "`[DENEY S1]` geçene dek kelime ayrıştırılır ama hata verir." KARAR.md:64 aynı şartı taşır. B3.9 (ROADMAP:461): `migrate` kapılı, "S1 sonrası açılır".
2. **KNOWLEDGE'da S1 sonucu yok:** `docs/KNOWLEDGE.md` içinde `S1` araması 0 sonuç — `[DENEY S1]` kaydı hiç yazılmamış.
3. **CHECKUP adımı boş:** `docs/CHECKUP.md:151` madde 16 (derle→kaydet→ekle→derle→eski kayıt yükle, çekirdek) — "Sonuç:" alanı boş; sahibi oyun adımı duruyor.
4. **Koddaki mevcut davranış = ret:** `crates/uw_core/src/parse.rs:664-688` `migrate_item()` gövdeyi bütünüyle okuyup "`migrate` is not built yet: it waits for the old-save experiment (S1)" hatası verir; altın vaka `crates/uw_core/tests/golden/error_migrate/expected.ops` bu reddi kilitler (3 hata durumu).
5. **`$uw_save_schema` globali yok:** `crates/` ve `examples/` içinde `uw_save_schema` 0 eşleşme. `examples/*/variables.lock` dosyalarında yalnız kit tohumu `bug_fix_version` var. Olan tek şey `slots.lock` içindeki kilit sayısı `save_schema`'dır (`crates/uw_core/src/slots.rs:146-147, 559-572`) — bu, dosya kilidinin numarasıdır; oyunda `game_start`'ta yazılan global değildir (M2/SAL-E02 işi, bu tabanda yok).
6. **Kit deyimi kanıt yerine geçmez:** Native'in `$bug_fix_version` + 0-aralıklı tetik deyimi kitte var (`docs/bilgi/anlam/zaman-ve-olaylar.md:59`, `tuzak-1.md:12`) ama UW'nin eski kaydı yükleyince bu deyimin gerçekten çalıştığı (tetik yüklemede ateşleniyor mu, yazılmamış global 0 mı okunuyor) tam S1'in sorduğu şeydir. AGENTS kural 5: motor davranışına dayanan şey oyun deneyi olmadan kesin sayılmaz.

## Açılmayı ne açar (sırayla)

1. **S1 oyunda** (CHECKUP:151 #16): alan+liste+asker eklenmiş yeni derlemeyle eski kayıt yüklenir; sonuç KNOWLEDGE'a `[DENEY S1]` olarak yazılır.
2. **M2** (SAL-E02): `$uw_save_schema` globali `variables.lock`'a girer ve `game_start` zincirinde yazılır (kitin `$bug_fix_version` deyimiyle birlikte).
3. Sonra M9 minimal uygulaması: parser probe fonksiyonu (yeni dosya) + `uw_sim` göç senaryosu testi (`migrate_sal_e09.rs`), altın vaka güncellemesi.

## Kapanış notları

- Kredi: golden .60 **alınmaz** (kelime açılmadı); plan §8'deki `[!]` işareti entegratörde `[-]` olarak işaretlenmelidir.
- `KAYIT KIRAR` raporu (M4) M-D2'den bağımsız yürür; `migrate` yokluğu onu etkilemez (ROADMAP:1043).
