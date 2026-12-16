# SAL-C10 (I1 hazırlık) — `base: empty` bugün var mı? Required listesi ve deney kartı

Plan: `docs/bilgi/v1-yuzde50-saldiri-plani.md` §6, SAL-C10. Bu şerit yalnız hazırlıktır:
üretim kodu değişmedi, commit yok. Oyun kartı `sal-c10-checkup.md` (integrator CHECKUP'a birleştirir).

## Karar (tek cümle)

**Hayır — `base: empty` derleme yolu bugün yok.** `uw.toml`'a `base = "empty"` yazmak hiçbir şeyi
değiştirmez; proje yine tam Native atlasıyla iner, kit staging'de tam Native listeleriyle koşar.
Aşağıda üç bağımsız kanıt var (kod izi, metin araması, ampirik derleme).

## Kanıt 1 — `core_build.rs` izi (üretim kodu)

| Nokta | Dosya:satır | Ne yapıyor |
|---|---|---|
| Proje tipi kararı | `crates/uw_cli/src/core_build.rs:44` `is_core_project` | Yalnız `main.uw` var mı ve `mod ` satırı yok mu diye bakar. Taban kavramı yok. |
| Derleme girişi | `core_build.rs:1724` `run` | Atlası kitten kurar (`ensure_atlas`), gated lowering koşar. `uw.toml` hiç okunmaz. |
| Lowering | `core_build.rs:566,653` `lower_project_inner` → `lower_with(parsed, atlas, …)` | Atlas = kitin tam kayıt evreni; boş taban dalı yok. |
| Native parmak izi | `core_build.rs:1806` `native_guard::locked_entries` | Değiştirilen Native kayıtlarını kitten parmak izler — Native'in varlığını varsayar. |
| Patches → kit | `core_build.rs:1887` `to_patches_with`, sonra `crates/uw_cli/src/build.rs:334` `build_checked_with` | Overlay üretilir; dokunulan her Native modülü için `native_<module>.py` kitten kopyalanır (`build.rs:377-380`). |
| Kit koşumu | `crates/uw_kitrun/src/lib.rs:395-446` `stage`/`run_steps` | Staging'e **kitin tamamı** kopyalanır, overlay üstüne yazılır, bütün `process_*` adımları koşar. Kırpılmış liste yolu yok. |
| İskelet | `crates/uw_cli/src/main.rs:763` `cmd_create` | `uw create <ad>` yalnız `main.uw` + `features/` yazar. `--empty` yok (ROADMAP I2'deki `uw new --empty` henüz yok). |

- `git grep '"empty"' -- crates/` üretim kodunda taban anlamına gelen hiçbir eşleşme vermez
  (eşleşmeler test yardımcıları ve coverage'ın `empty` sayacı).
- `uw.toml` okuyan tek yer legacy `build_project.rs` (dil ekleri, `build_project.rs:498,517`);
  çekirdek yolunda okuyucu yok. Tasarım belgesi var, kod yok:
  `docs/meclis/v2/DIL_V1.md:264-265` ("taban seçimi `uw.toml`'dadır"), `docs/ROADMAP.md:859`.
- ROADMAP I2'nin önerdiği `py/uw_runtime.py` içindeki `empty_base(table)` **yok**
  (`git grep empty_base` = 0 sonuç). Üretim `uw_runtime.py`'de tablo listesi kurma işi yoktur.

## Kanıt 2 — Ampirik derleme (2026-12-10, bu şerit koştu)

Geçici klasöre yalnız `var x = 0` (`main.uw`) + `base = "empty"` (`uw.toml`) yazılıp
`uw build --no-install` koşuldu. Sonuç: build yeşil ve çıktı **tam Native** —
`troops.txt` başlığı `1072` kayıt, `item_kinds1.txt` `620`, `scripts.txt` `610`,
`native.lock`'a `script.game_start` wrap kaydı bile yazıldı. Yani `base = "empty"` sessizce
yoksayıldı; kullanıcıya uyarı da çıkmadı (DIL_V1'in vaat ettiği "derleme raporu bunu söyler"
satırı da yok).

## Required listesi — motorun konumsal kayıtları (`kit-meta/hardwired.toml`)

Motor kayıtları adla değil **sırayla** okur; boş taban bu sıraları korumak zorundadır.
Dosyadaki güncel içerik (bu şeritte sayıldı):

| Tablo | Kayıt | Konum aralığı | Kanıt (`evidence`) | Kesinlik |
|---|---|---|---|---|
| troops | 4 | 0–3 (`trp_player` … `trp_temp_troop`) | `module_troops.py:258` | comment |
| items | 17 | 0–16 (`itm_no_item` … `itm_horse_meat`) | `module_items.py:73` | comment |
| factions | 3 | 0–2 | `module_factions.py:24` | comment |
| parties | 3 | 0–2 (`p_main_party` …) | `module_parties.py:47` | comment |
| party_templates | 4 | 0–3 | `module_party_templates.py:33` | comment |
| strings | 4 | 0–3 | `module_strings.py:7` | comment |
| mission_templates | 2 | 0–1 (`mst_town_default`, `mst_conversation_encounter`) | `module_mission_templates.py:1549` | comment |
| skills | 22 | dağınık (0,1,2, 8–17, 23–27, 33–36; aradaki reserved yuvalar yerinde kalır) | `module_skills.py:14` | comment |
| menus | 2 | 0 `menu_start_game_0`, 1 `menu_start_phase_2` | `module_game_menus.py:35` / `:55` | comment / **inferred** |
| animations | 1 çapa + tablo kuralı | konum 0 (`anim_stand`) + `fill = "kit"` (670 konumun tamamı) | `module_animations.py:77` | comment |

**Sayı mutabakatı ("61" nereden geliyor):** dosyada `[[record]]` = **62** blok var.
Plan/ROADMAP'taki "61" eski sayımdır (`docs/arsiv/meclis-v2-calisma/E2/4-sifirdan.md:45-46`:
troops 4 + items 17 + skills 22 + factions 3 + parties 3 + party_templates 4 + strings 4 +
mission_templates 2 + menus **1** + animations 1 = 61). Sonradan `menu_start_phase_2`
(inferred) eklenince 62 oldu. SAL-C12 işi başlarken 62 üzerinden planlanmalı; 61 yazan yerler
(`docs/ROADMAP.md:851,860,870`, plan §6) güncellenmeli.

Bunlara ek olarak kayıt sayılmayan iki zorunlu küme daha var:

- **15 sabit diyalog durumu** (`[[dialog_state]]`, konum 0–14: `start` … `prisoner_chat`),
  kanıt `process_dialogs.py:68`; kit derleyicisi bunları taramadan önce eker. Boş tabanda
  diyalog tablosu bunları içermek zorunda (ROADMAP giriş koşulu R4, I1-b).
- **Animations tablosu bütünüyle `fill = "kit"`**: 670 konumun tamamı kitten miras alınır,
  yer tutucu üretilmez (tek istisna, `docs/ROADMAP.md:860`).

Doğruluk kapısı hazır: `crates/uw_decomp/tests/hardwired_t122.rs` her kaydı kit satırı,
`ID_*.py` konumu ve atlas ile çapraz doğrular (15 diyalog durumu + tablo kuralı dahil).

### Bilerek kararsız bırakılmış sınırlar (deney çözecek)

- **Items 17 mi 125 mi?** İki kit yorumu var (`module_items.py:73` 17 kayıt;
  `module_items.py:223` "hardcoded into item_codes.h", `itm_butter`'da bitiyor = 125 kayıt).
  Dosya yalnız dar olanı (17) yazar; hangisinin motoru bağladığı **kanıtlanmadı**
  (`hardwired.toml:55-59`) → SAL-C12 öncesi R2 deneyi gerekir.
- **Scenes bilerek yok:** `scn_random_scene` / `scn_conversation_scene` (konum 0–1) için kit
  işareti yok, dosyaya yazılmadı (`hardwired.toml:630-632`). Boş tabanda sahne tablosunun
  ilk kayıtları deneyle sınanmalı.

## `game_*` tarafı — required listesi bugün boş (alan bile yok)

- `kit-meta/hooks.toml`: **49** `game_*` kancası, bunlardan **30'u kanallı**
  (`channels = [...]` dolu: `trigger_result`/`s0`/`reg0`…), 19'u kanalsız.
  `kit-meta/engine_hooks.toml`: kitin tanımlamadığı ama 1.174 motorunun adıyla aradığı **6**
  kanca (`game_check_party_sees_party` vb., kanıtı `rgl_log.txt` UNABLE TO MAP satırları).
- **`required` alanı bugün hiçbir kancada yok** (`git grep required` hooks dosyalarında 0).
  Tasarım (`docs/ROADMAP.md:868`, I1 adımı) deney sonucu çöken kancaya `required = true`
  yazılmasını öngörüyor — yani required listesi SAL-C10'un üreteceği oyun kanıtını bekliyor;
  şu an liste **boş ve tanımsız**.
- Dış kaynak iddiaları (kanıtlanmadı, `[İDDİA]`): boş tabanda `game_get_skill_modifier_for_troop`
  ve `game_check_party_sees_party` dönüşleri gerektiği ileri sürülür
  (`docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md:78`). Deney kartındaki R1 bunları sınar.
- Tasarım kararı hazır: boş tabanda her kanca betiği vardır, yazılmamışsa boş gövde + kanallı
  kancalarda uyarı; `native()` boş tabanda hatadır (`docs/meclis/v2/DIL_V1.md:357,389-390`).

## Bugün oyun deneyi nasıl koşulur? (dürüst sınır)

`uw build` ile **koşulamaz** — yukarıdaki kanıt: taban seçimi yok, staging her zaman tam kit.
I1 deneyi bu yüzden SAL-C11/C12'den **önce**, elle hazırlanmış bir MS modülüyle koşulur:
kit kopyasında tablo listeleri yukarıdaki required kümesine (62 kayıt + 15 diyalog durumu +
670 animasyon + item sınırı sorusu için 125'lik varyant) kırpılır, 49 `game_*` betiği boş
gövdeyle bırakılır, mod Warband'a elle kurulur. Bu hazırlık ajan işidir (yeni şerit);
sahibinin işi yalnız oyunu açıp gözlemek (kart: `sal-c10-checkup.md`).

ROADMAP'in I giriş koşulu (`docs/ROADMAP.md:856`) bu deneyin cevaplaması gerekenleri R1–R4
olarak sayar; karttaki maddeler bire bir bunlara bağlandı:

- **R1** — Eksik/boş `game_*` çökertiyor mu, yanlış mı dönüyor? Hangi kanca `required`?
- **R2** — Items hardwired sınırı 17 mi, 125 mi?
- **R3** — Haritasız (ya da 1 düğümlü haritalı) oyun açılıyor mu? (Hayırsa I10 yedeği:
  Native harita dosyası kopyalanır.)
- **R4** — `start` diyalog durumu ve `close` sabiti boş tabanda çalışıyor mu?
- **I1-b** — Yer tutucuyla `menu_start_phase_2` (konum 1) ve 15 diyalog durumu açılışı.

## K-item'lar (SAL-C11/C12/C13 ve integrator için açık işler)

1. **K1 (kod, SAL-C11):** `uw.toml` `base` okuyucusu yok. Okunmalı, bilinmeyen değer hata
   vermeli, rapor satırı basılmalı; `base` değişirse mevcut `.lock` varken hata
   (ROADMAP:859 kayıt uyumu kuralı). Bugün sessiz yoksayma = tasarım ihlali.
2. **K2 (kod, SAL-C12):** 62 kayıt üzerinden yer tutucu üretimi planlanmalı; "61" yazan
   plan/ROADMAP satırları güncellenmeli. Animations `fill = "kit"` istisnası korunur.
3. **K3 (veri, SAL-C12 öncesi R2):** items 17/125 sınırı deneyle kapanmalı; gerekirse
   `hardwired.toml`'a 125'e genişletme ya da "17 yeterli [DENEY]" satırı.
4. **K4 (veri, I1 sonrası):** `hooks.toml`'a `required = true` alanı ve kanıt satırı;
   testi `uw_decomp/tests/hardwired_t122.rs` genişlemesi (ROADMAP:868).
5. **K5 (deney hazırlık, ajan işi):** Elle kırpılmış MS modülünün hazırlanması — bugün
   hiçbir araç bunu üretmiyor; karttaki gözlemler bu modülle koşulur.
6. **K6 (harita, R3 sonucu):** Haritasız açılış yoksa I10 yedeği (Native `map.txt`/`.sco`
   kopyası, tablolar boş). `.sco` editörü araçları J durağınındır; deneyde yalnız kopya sınanır.
7. **K7 (`module.ini`, doğrulanmadı):** Kurulu mod klasörüne `module.ini` taslağının nereden
   geldiği deneyde doğrulanmalı (kitin `process_init.py`'si `module_info.py`'den üretir;
   boş tabanda `module_info` contractor'ı kim?); D8'in eski sorusu hâlâ açık.
8. **K8 (entegrasyon):** Bu dosya `docs/HARITA.md`'ye satır ister; satır eklenmeden
   `cargo test --test docs_map -p uw_cli` kırılır (integrator işi — bu şerit yalnız iki
   yeni dosya yazdı).

## Kaynaklar

- `kit-meta/hardwired.toml` (62 [[record]] + 1 [[table_rule]] + 15 [[dialog_state]])
- `crates/uw_decomp/tests/hardwired_t122.rs` (doğruluk kapısı)
- `crates/uw_cli/src/core_build.rs:44,566,653,1724,1806`; `crates/uw_cli/src/build.rs:334,377-380`
- `crates/uw_kitrun/src/lib.rs:395-446`
- `docs/ROADMAP.md:848-888` (I durağı), `docs/meclis/v2/DIL_V1.md:264-265,357,389-390`
- `kit-meta/hooks.toml` (49 kanca, 30 kanallı), `kit-meta/engine_hooks.toml` (6 motor kancası)
