# Oyun Ayarları Izgarası — Tasarım (S29 · ONAY)

> **Görev:** S29 [T] P2 — Oyun ayarları ızgarası (TweakMB benzeri) (`UW_GOREV_BANKASI.md:226-228`).
> **Durum:** **ONAY bekleyen tasarım önerisi.** Yalnız tasarımdır: kod yazılmadı, Studio panosu/Tauri komutu/ayar dosyası değiştirilmedi, derleme ve oyun denemesi yapılmadı. `examples/merchant/main.uw`, `Module_system 1.171/` ve `kit-meta/` bu görevde salt okunurdu. Commit/push yok.
> **Ölçü:** KARARNAMELER "Maksimum kapsam" (`.evrim/otonom/KARARNAMELER.md:358`) — TweakMB-Reborn'un gerçek kataloğu ve olgun aracın akışı tam sayılır; kitte karşılığı olmayan ayar uydurulmaz, "kitte yok / değiştirilemez" diye yazılır.
> **Kanıt biçimi:** `dosya:satır`; kitte doğrulanan iddia **[KİT]**, kendi kodumuzdan okunan **[KOD]**, rapordan gelen doğrulanmamış iddia **[İDDİA]**; doğrulanamayan her şey açıkça **"doğrulanamadı"** işaretlidir. Bu turda hiçbir iddia oyun içi denemeyle doğrulanmadı.
> **Lisans:** TweakMB-Reborn **MIT** (telif 2026 Gregor Dietrich) — kodu/kataloğu atıfla alınabilir; orijinal TweakMB kapalı/lisanssız, `Mr-Blondie/Warband-Tools` lisanssız — yalnız davranış referansı (`tweakmb-reborn.md:9,24-27`; `warband-tools.md:3,24,50-56`). Bu görevde TweakMB-Reborn'dan kod veya JSON **kopyalanmadı**, yalnız klonu (`_yerel/acikkaynakarastirma/repolar/tweakmb-reborn/`) okundu.

---

## 0. Karar özeti

1. **Yeni bir Studio panosu: "Oyun Ayarları (Denge)".** TweakMB-Reborn'un 10 panosu ve 491 kayıtlık veri kataloğu görsel/etki kaynağıdır; ama ayarın gerçeği **bizim kitimizin 1.171 kaynağıdır** (`Module_system 1.171/module_*.py`, `kit-meta/`). Katalogda 491 kayıt vardır: 413 `available=true`, 78 `available=false`, 121 `is_special=true`; bunun 66'sı hiçbir panoya bağlı değildir (40 `filler` + 26 WFAS binası) (§2.1).
2. **Yazma hedefi derlenmiş Native `.txt` değil `.uw` kaynağıdır.** Izgara, seçilen ayarlardan tek bir `ayarlar/denge.uw` dosyası üretir (klasör dayatması yok; modcu taşıyabilir, `main.uw` içine `import ayarlar.denge` eklenir). Ayarlar `override script.<ad>` / `override menu.<ad>…` / `override dialog.<durum>[n]` / kayıt alanı override'ı olarak yazılır; derlenmiş `.txt`'ye asla dokunulmaz, `kit-meta/` ve `Module_system 1.171/` asla değiştirilmez.
3. **Katalog alanı (satır + alan sırası) güvenilir kaynak değildir; kit satırıdır.** TweakMB-Reborn 1.174'ün derlenmiş `.txt` satırını `field_id` ile oyuyor; bizim kit 1.171 kaynağı Python demetleridir. Aynı ayarın varsayılanı iki kaynakta defalarca farklıdır (ör. `EscapeRates_EscapeChanceInParty` katalogda 4, kit 1.171'de 50 — §3). Bu yüzden ızgara her ayarı **kit dosya:satırına ve formülüne yeniden bağlar**; bağlanamayan ayar açılmaz (`fail-closed`).
4. **Sınıf kit güvenliğini anlatır:** **G = güvenle değişir** (kitte doğrulanmış tek/koordineli yer, formülü net), **R = riskli** (çoklu yer, ekran metni/koşul kopyası, dev gövde, 1.174–1.171 farkı ya da bu turda doğrulanmadı), **D = değiştirilemez** (kitte karşılığı yok: WFAS binaları, katalogda geçersiz/özel kayıt). Sınıf, "ilk yapım sürümünde otomatik üretilir" demek değildir; UW üretim hazırlığı ayrı `UW` kolonundadır (§4).
5. **Üretici elle doğrulanmış UW gövde şablonlarından yazar.** Bugünün derleyicisi `native(t, p) * 2` kopya biçimini reddeder (`crates/uw_core/src/lower/items.rs:2880`; ROADMAP E6); desteklediği yollar: dönüşlü hook'ta kendi cevabını veren `override script.game_X(…) -> number { … return … }`, `native()` sarması, menü/diyalog/kayıt override'ı, kaçış kapısı `ms { }`. Bu yüzden formülü UW ile yazılabilen küçük/orta scriptler **P1** ile üretilir; dev scriptler (ör. `npc_decision_checklist_take_stand_on_issue`, `get_quest`) **R** kalır ve ızgarada "otomatik gövde yok — salt-okur bilgi" olarak görünür.
6. **Kayıt uyumu:** Üretilen `override`'lar yeni slot/global/asker **eklemez**; `slots.lock`, `variables.lock`, `flows.lock` değişmez; kayıt etkisi rapordaki anlamıyla "sessiz"dir [KOD: `DIL_V1.md:373-394,422-434`]. Dünya formülü değiştiği için eski kayıtta da yeni değerler işler (denge değişir, şema kırılmaz); bu **oyun deneyiyle kanıtlanmadı** [DENEY bekler].
7. **Yedek/geri al:** Her uygulama atomik yazılır (geçici dosya + ad değiştirme), ilk yazmadan önce `.uw-studio/backups/` altına zaman damgalı kopya alınır, Studio geri al/yinele yığınına işlenir; "Varsayılana dön" override'ı kaldırır ya da varsayılan değerle yeniden üretir; Native `.txt`/`.exe`/`TweakMB_backups` yedeğine gerek kalmaz.
8. **Kapsam dürüstlüğü:** TweakMB-Reborn kataloğunda **olmayan** alanlar (sefer hızı, savaş hasar çarpanı, yaralanma, at/piyade savaş dengesi, kampanya hızı) ayar diye uydurulmaz; §6'da "katalogda yok / kapsam dışı" ve ayrı "UW ek adayları" (yalnız kitte doğrulanmış `game_*` hook'ları) listelenir.

---

## 1. Kaynaklar, lisans ve doğrulama durumu

### 1.1 Kullanılan kaynaklar

| Kaynak | Ne için | Durum / lisans | Kanıt |
|---|---|---|---|
| `docs/acikkaynakarastirma/repolar/tweakmb-reborn.md` | Katalog şeması, motor, yedek, arayüz ve risk özeti | Bu depoda canlı rapor (2026-12-18) | `tweakmb-reborn.md:1-53` |
| `Carpenter-Softworks/TweakMB-Reborn` klonu (`_yerel/acikkaynakarastirma/repolar/tweakmb-reborn/`) | `tweaks_native_1174.json` (491 kayıt), `tweak_engine.py`, `module_loader.py`, `backup.py`, `ui/app.py`, `ui/panels/*.py` | **MIT** — `LICENSE.md` tam MIT metni, "Copyright (c) 2026 Gregor Dietrich"; `README.md` "experimental … most tweaks are still untested" | `LICENSE.md:1-21`; `README.md:1-7` |
| `docs/acikkaynakarastirma/notlar/05-mergers.md` | TweakMB-Reborn ve orijinal TweakMB değerlendirmesi; dev dosya değiştirme uyarısı | Ham not | `05-mergers.md:13-14,19-20,31-32,67` |
| `docs/acikkaynakarastirma/repolar/warband-tools.md` | Orijinal TweakMB/ZIP arşivinin lisanssız ve kapalı oluşu | Lisans yok → kod/binary alınmaz | `warband-tools.md:3,24,50-56` |
| `docs/acikkaynakarastirma/RAPOR.md`, `ozet_pack_turbo.md` | TweakMB kapsam satırı; `uw tweak` önerisi | Özet rapor | `RAPOR.md:59`; `ozet_pack_turbo.md:33,35` |
| `docs/acikkaynakarastirma/notlar/05-mergers.md`, `04-corpus.md` | "Hazır araç önce" ilkesi; 1.174 oyun / 1.171 kit sürüm ayrımı | Ham not | `04-corpus.md:49` |
| `docs/bilgi/studio_denetim/genel_yapi.md` | Bugünkü Studio'da tweak panosunun olmadığı; aday "şema tipli oyun ayarı ızgarası" | Bu depoda canlı denetim | `genel_yapi.md:106,243,263` |
| `Module_system 1.171/module_*.py` | Ayarın gerçek yeri, varsayılanı ve formülü | **Salt okunur, TaleWorlds kiti**; bu belgede yalnız okundu | §5 tabloları |
| `kit-meta/hooks.toml`, `kit-meta/easy/ops.json`, `kit-meta/easy/constants.json` | Hook adı/kanalı ve kaynak satırı; kolay adlar | Salt okunur, üretilmiş | `hooks.toml:6-48,84,170,276` |
| `docs/meclis/v2/DIL_V1.md` §4.6, §12–§15 | `const`/`var`/`global`/`override`/`native()`/kayıt sözleşmesi | Tek geçerli dil şartnamesi | `DIL_V1.md:209-215,348-434` |
| `crates/uw_core/src/lower/items.rs`, `crates/uw_core/tests/overrides.rs`, `golden/*` | Bugünkü derleyicinin gerçekten kabul/reddettiği yazımlar | Kendi kodumuz | `items.rs:2803-2880,2932`; `overrides.rs:24,182,226,268`; `golden/c8_diplomacy_overrides`, `game_hook_*` |
| `examples/probes/override_probe/main.uw`, `examples/parite_2/features/duties.uw` | Çalışan `override script.game_*` ve `override menu.*` örnekleri | Derlenen örnek projeler | ilgili dosyalar |
| `docs/bilgi/studio_tasarim/KAYIT_ATOLYESI.md`, `YERLESIM.md` | Panel/atölye tasarım dili, `.uw`'ye yazma, geri al/yinele, kilit uyarısı | ONAY bekleyen kardeş tasarımlar | `KAYIT_ATOLYESI.md:11-20,39-53` |

### 1.2 Lisans sınırı ve atıf

- **TweakMB-Reborn (MIT):** Katalog JSON'u veya motor kodundan bir parça yapımda alınırsa `THIRD_PARTY_NOTICES.md`'ye **MIT tam metni + "Copyright (c) 2026 Gregor Dietrich" + kaynak URL + hangi dosyalar** yazılır (`tweakmb-reborn.md:26-27`). Bu tasarım görevinde dosya alınmadığı için `THIRD_PARTY_NOTICES.md` değiştirilmedi; **yapım görevinin ilk adımı** katalog şemasını kendi `tweak-catalog/ayarlar-1171.json` dosyamıza taşırken bu atfı yazmaktır. `dearpygui` (MIT) arayüz bağımlılığı taşınmaz (Studio React/Tauri).
- **Orijinal TweakMB v5.x ve `Mr-Blondie/Warband-Tools`:** Kapalı/lisanssız; kod, binary, `TweakData.mdb`, şablon `.txt` dosyaları alınmaz; yalnız davranış/kapsam referansı (`warband-tools.md:3,24,56`). Orijinal TweakMB'nin tam tweak listesi bu turda **doğrulanamadı** (binary çalıştırılmadı; yalnız `genel_yapi.md:106` ve `05-mergers.md:13-14` özetleri).
- **TaleWorlds kiti:** `Module_system 1.171/` ve `kit-meta/` salt okunur; kitin hiçbir dosyası depoya kopyalanmaz, üretilen `.uw` bu değerleri kendi kaynağı olarak yazar.

### 1.3 Doğrulanamayanlar ve kaynak sınırları

| Konu | Durum | Sonuç |
|---|---|---|
| 1.171 kit kaynağı ile oyundaki 1.174 derlenmiş Native `.txt` davranışı | **Doğrulanamadı** — bu turda oyun/derlenmiş `.txt` karşılaştırması yapılmadı | Varsayılanlar bu belgede **1.171 kit kaynağına** göre yazıldı; katalogun 1.174 değerleri ayrıca karşılaştırıldı (§3). Fark görülen yerde kit esas alınır. |
| TweakMB-Reborn'un "tweaks çalışır" iddiası | **Doğrulanamadı** — README "experimental, most untested"; testler mock ağırlıklı (`tweakmb-reborn.md:21,44-48`) | Hiçbir katalog kaydı "güvenli" diye kabul edilmez; her biri kit satırıyla yeniden doğrulanır. |
| Her ayarın oyun içi etkisi | **Doğrulanamadı** — oyun deneyi yapılmadı | §5'teki "test" sütunu **önerilen** oyun içi adımdır; `[DENEY]` değildir. |
| 491 kaydın tamamının kit 1.171 karşılığı | Kısmen — bu belgede **152 ayar** kitte tek tek doğrulandı ve `G` işaretlendi (§5); 222 kayıt `R` (riskli/doğrulanmamış) tablolarda; kalan 117 kayıt (WFAS 26, filler 40 ve kapalı/özet kayıtlar) ayrı satır değil, §5.6 ve Ek §11'de sayılır | Kalanlar için "doğrulanmadı" damgası vardır; yapımda fail-closed açılırlar. |
| `override mission_template.*`, `scene.*`, `party_template.*`, `faction.*` alan override'ı; basit tetik gövdesi override'ı | **Doğrulanamadı** — bu turda derlenip denenmedi; test edilmiş olanlar `override script.*`, `menu.*`, `dialog.*`, `troop.*`, `skill.*` (`overrides.rs:24-274`; `golden/skill_override`) | Yapım görevinin ilk golden testleri bunları kanıtlamalıdır (§10). |
| `override script.game_get_troop_wage` gibi hook olmayan düz scriptlerde `reg0` dönüşü | **Doğrulanamadı** — diplomacy goldeni `ms { (assign, reg0, …) }` kalıbını kullanıyor (`golden/c8_diplomacy_overrides/input.uw:552-557`); `party_get_ideal_size` gibi düz script için birebir test yok | P1 şablonları düz scriptlerde `ms { (assign, reg0, …) }` ile yazılır; ilk iş bu kalıbın golden testidir. |
| Katalogun `expected_field_count` doğrulaması | TweakMB-Reborn motorda **karşılaştırmıyor** (`tweakmb-reborn.md:22,44`); bizim kit için anlamsız (alan sırası yok) | UW'de karşılığı `native.lock` parmak izi + kit satırı doğrulamasıdır (§4.4). |

---

## 2. TweakMB-Reborn envanteri (kataloğun gerçek listesi)

### 2.1 Katalog sayıları [KOD: JSON üzerinde bu turda sayıldı]

- `src/data/tweaks_native_1174.json`: `version = "1.174"`, **491** kayıt. **413** `available=true`, **78** `available=false`; **121** `is_special=true` (107 açık + 14 kapalı).
- Kapalı 78 kaydın gerekçe dağılımı: **58** `field_id <= 0 (grid/special tweak)`, **17** alan konumu/varsayılan uyuşmazlığı (`looks like a script opcode`, `is not 0/1`, `checkbox tweak … unverified`, `field_id 177 > actual fields 166`), **3** `line_id not found`.
- Dosya dağılımı (`module_file`): `Scripts` 214, `Conversation` 135, `Menus` 62, `Simple_Triggers` 27, `Party_Templates` 16, `Mission_Templates` 16, `Scenes` 8, `Presentations` 8, `Troops` 3, `Factions` 1, `Triggers` 1.
- **Ulaşılabilirlik:** 10 panonun `PANEL_NAMES` listeleri ile karşılaştırıldığında 491 kaydın **425'i** bir panoya bağlıdır (413'ünün 373'ü + kapalı 52'si); **66'sı açıkta**: `filler` 40 ve `ucImprovementsBuildingsWFS` 26 (pano listelerinde yok → arayüzde hiç görünmez; `tweakmb-reborn.md:22`).
- **Boş bölümler:** `ucAmmo`, `ucSkills`, `ucReputationLord2`, `ucReputationLord3`, `ucHonorQuests` panoların `PANEL_NAMES` listesinde var ama katalogda **0 kayıt** içeriyor.
- **42 ad öneki** vardır: `RelationLord` 52, `Enterprise` 43, `Arena` 32, `Honor` 26, `ImprovementsWFS` 26, `BanditParties` 24, `Tournament` 23, `AwardingFiefs` 20, `QuestsLord` 18, `Reinforcements` 16, `PartySize` 13, `Prosperity` 13, `Merchants` 12, `Resting` 12, `Improvements` 11, `RelationTown` 10, `Prisoners` 9, `AIPartySize` 8, `BattleMapSize` 8, `Misc` 8, `QuestsGuildMaster` 8, `TroopWages` 8, `Companions` 7, `TaxInefficiency` 7, `TroopRecruitment` 7, `RelationLady` 6, `RTR` 6, `BanditInfest` 5, `Color` 5, `QuestsVillage` 5, `RelationVillage` 5, `Sieges` 5, `BattleMisc` 4, `Cattle` 4, `EscapeRates` 4, `FiefIncome` 4, `TournamentFrequency` 4, `AssigningFiefs` 3, `Morale` 3, `QuestsLady` 3, `Food` 2, `Propserity` 2 (katalogdaki yazım hatası aynen). Tam ad listesi Ek §11'dedir.

### 2.2 TweakMB-Reborn'un 10 panosu ve bölümleri [KOD: `ui/panels/*.py`]

| Pano (`TITLE`) | Bölümler (`PANEL_NAMES`) | Kayıt | Açık | Kapalı | İçerik |
|---|---|---:|---:|---:|---|
| Battle Options | `ucArena`, `ucTournamentFrequency`, `ucAmmo`(boş), `ucReinforcements`, `ucSieges`, `ucBattleMisc`, `ucBattleMapSize` | 52 | 52 | 0 | Arena/turnuva ödül ve bahisleri, takviye dalgaları, kuşatma, savaş XP/altın/şöhret, savaş haritası boyutu |
| Economy | `ucTroopWages`, `ucFiefIncome`, `ucTaxInefficiency`, `ucMerchants`, `ucEnterpriseDetail`, `ucEnterprisePrices`, `ucEnterpriseStart` | 74 | 74 | 0 | Asker ücreti, tımar geliri, vergi verimsizliği, tüccar altını, işletme maliyet/üretim/girdi-çıktı fiyatı |
| Parties & Morale | `ucPartySize`, `ucAILords`, `ucBanditMaxParties`, `ucPartySizeBandits`, `ucCompanionManagement` | 55 | 25 | 30 | Parti boyutu, moral, AI lord boyutu, haydut sayısı/doğuşu, refakatçi yönetimi |
| Towns & Villages | `ucVillageImprovements`, `ucImprovementEffects`, `ucProsperityGeneral`, `ucProsperityVillage`, `ucTroopRecruitment`, `ucBanditInfestations`, `ucHowFiefsAreAwarded` | 58 | 55 | 3 | Köy inşaatı/hızı, refah, gönüllü asker, haydut istilası, tımar dağıtım oylaması |
| Prisoners | `ucPrisoners`, `ucEnemyLordEscapeCaptureRates`, `ucRecruitPrisoners` | 13 | 9 | 4 | Esir limiti, lord kaçış/kaçırma oranları, esirleri askere alma |
| Skills & Misc | `ucSkills`(boş), `ucMisc`, `ucCattle`, `ucFoodConsumption`, `ucResting` | 26 | 21 | 5 | Kitap okuma, paralı asker, kaçış süresi, yemek, dinlenme/kamp, sığır |
| Reputation & Honor | `ucReputationVillage`, `ucReputationTown`, `ucReputationLady`, `ucReputationLord`, `ucReputationLord2`(boş), `ucReputationLord3`(boş), `ucAssigningFiefs`, `ucRightToRule`, `ucHonorQuests`(boş), `ucHonorOther` | 108 | 108 | 0 | Köy/kasaba/leydi/lord ilişki kazanç-kayıpları, tımar dağıtımı, hakimiyet hakkı, onur |
| Quests | `ucQuestsVillage`, `ucQuestsMayor`, `ucQuestsLady`, `ucQuestsLord` | 34 | 25 | 9 | Görev süreleri (gün) |
| Faction Colors | `ucFactionColors` | 5 | 4 | 1 | Oyuncu krallığı rengi (32 bit paketli renk) |
| **Toplam** | | **425** (+66 açıkta) | **373** (+40 açıkta) | **52** (+26 açıkta) | |

### 2.3 TweakMB-Reborn arayüzünün yaptığı / yapmadığı [KOD: `ui/app.py`, `ui/panels/base.py`, `faction_colors.py`, `core/backup.py`, `module_loader.py`]

| Konu | Yaptığı | Yapmadığı (UW fırsatı) |
|---|---|---|
| Yerleşim | Tek pencere; üstte `Load Module`, `Save Changes`, `Reset Defaults`; solda 10 panolu ağaç; ortada satır satır onay kutusu/metin girişi; altta durum çubuğu ve "x/y tweaks active" sayacı (`app.py:84-142,243-284`) | Arama, filtre, toplu düzenleme, panel içi bölümleme dışında gruplama, açıklama paneli yok |
| Kontroller | `chk*` önekli onay kutusu, diğerleri 90px metin girişi; `available=false` ise devre dışı + tooltip; renk için `FactionColorsPanel` renk seçici (üst baytı korur) (`base.py:100-141`; `faction_colors.py:25-80`) | Sayı aralığı/doğrulama, birim, örnek hesap yok; `is_special` (121 kayıt) için özel widget yok (`tweakmb-reborn.md:22`) |
| Seçici | Satır: `line_id + " "` alt dize araması + `ignore_line_ids`; alan: boşlukla bölünmüş satırda 1 tabanlı `field_id` (`tweak_engine.py:161-186`) | Satır/alan sayısı doğrulaması yok (`expected_field_count` motorda okunmuyor); modlanmış/yanlış sürümde sessiz yanlış yazma riski (`tweakmb-reborn.md:44-45`) |
| Kaydetme | Oturumda dosya başına bir kez `<modül>/TweakMB_backups/<ad>_<zaman>.<uzantı>` kopyası (`backup.py:17-52`); yalnız değişen değer yazılır (`tweak_engine.py:145-159`) | Bayt koruma yok (`utf-8`, `errors="replace"`, `newline="\n"` — `module_loader.py:38-48`); çok dosyalı yazma atomik değil; geri yükleme UI'sı yok (elle kopyalama); `Reset Defaults` yalnız kontrolleri çeker, diske yazmaz (`app.py:286-289`) |
| Önizleme | Yok | Fark, formül öncesi/sonrası, `.uw` kodu önizlemesi yok |

### 2.4 Hangi gerçek ayar nerede (özet)

- **TweakMB-Reborn kataloğunda olan başlıca alanlar:** arena/turnuva ödülleri ve bahisleri; turnuva sıklığı; takviye dalgaları; kuşatma merdiveni/kulesi; savaş XP/altın/şöhret bölenleri; savaş haritası boyutu; asker ücretleri; tımar geliri; vergi verimsizliği; tüccar altını; dokuz işletmenin maliyet/girdi/çıktı/genel gideri ve fiyat bölenleri; parti boyutu ve moral; AI lord parti boyutu; haydut partisi sayıları ve doğuş süresi; refakatçi ayarları; köy inşaat hızı/maliyeti ve etkileri; refah; gönüllü asker; haydut istilası; tımar dağıtımı; esir limiti/kaçış/fidye/askere alma; kitap okuma; paralı asker süresi; yemek tüketimi; dinlenme; köy/kasaba/leydi/lord ilişki ve onur değişimleri; hakimiyet hakkı; görev süreleri; oyuncu krallığı rengi.
- **Katalogda olmayan (uydurulmaz, §6):** sefer hızı, oyuncu/asker yaralanma oranı, savaş hasar çarpanı, at/piyade savaş dengesi, oyun hızı, savaş ilanı/barış zamanlayıcıları, terfi XP/maliyeti (kit hook'u var ama katalogda yok — §6.2).

---

## 3. TweakMB-Reborn kataloğu ile kit 1.171 farkı (neden doğrudan uygulanamaz)

TweakMB-Reborn, **Native 1.174'ün derlenmiş `.txt` dosyalarını** satır/alan sırasıyla yamalar (`tweakmb-reborn.md:3,16-18`). UW ise **1.171 kit kaynağından** (`module_*.py`) derler (`AGENTS.md:3-4`; `RAPOR.md:19,63`). Bu turda katalogdaki değerlerin bir kısmı kit 1.171 kaynağıyla karşılaştırıldı:

| Ayar | TweakMB-Reborn (1.174) | Kit 1.171 kaynağı | Sonuç |
|---|---|---|---|
| `EscapeRates_CheckInterval` | `available=false`; varsayılan `0.500000`, etiket "Default is 48" | simple trigger dönemi **48** saat — `module_simple_triggers.py:1805` | Katalog alanı/etiketi çelişkili; kit değeri 48 |
| `EscapeRates_EscapeChanceInParty` | `available=true`, varsayılan **4** | `script_randomly_make_prisoner_heroes_escape_from_party("p_main_party", 50)` — `module_simple_triggers.py:1807` | **4 ≠ 50**; katalog alanı 1.174'te başka bir belirtece denk geliyor |
| `EscapeRates_EscapeChanceInTownNoTower` | `available=false`, varsayılan `144115188075856757` (opcode) | `assign, ":chance", 30` — `module_simple_triggers.py:1810` | Katalog kapalı; kit 30 |
| `EscapeRates_EscapeChanceInTownWithTower` | `available=true`, varsayılan **2** | `assign, ":chance", 5` — `module_simple_triggers.py:1813` | **2 ≠ 5** |
| `Prisoners_LordEscapeChanceAfterBattle` | `available=true`, varsayılan **70** | `hero_escape_after_defeat_chance = 70` — `module_constants.py:1349` (kullanım: `module_scripts.py:34963`) | Eşit; ama 1.171'de **sabit** (kit derleme zamanı) |
| `AIPartySize_Divider` | `available=false`, varsayılan `1224979098644774922` (opcode) | `(val_div, ":limit", 80)` — `module_scripts.py:13808`; cap 80 — `:13805` | Katalog kapalı; kit 80 |
| `AIPartySize_LevelModifier` | `available=true`, varsayılan **80**, etiket "Default is 0" | `(val_min, ":level", 80)` — `module_scripts.py:13805` | Etiket/varsayılan çelişkili; kit 80 bir üst sınır |
| `BattleMisc_RenownDivider` | `available=true`, varsayılan **100** | `(store_div, "$battle_renown_value", ":renown_val", 5)` — `module_scripts.py:28585` | **100 ≠ 5** |
| `BattleMisc_ExpDivider` / `GoldDivider` | `available=true`, varsayılan **100** | `party_give_xp_and_gold` içinde tek parça `/100` yok; `val_min 40000` (`:15222`), `player_loot_share` (`:15232`) | Formül 1.171'de farklı; alan yorumu doğrulanmadı |
| `Tournament_Bet1Amount` | `available=true`, `label_text` "Renown gained for winning tournament (Default is 20)" ama ad "Bet1Amount", varsayılan 100 | Bahis 1 tutarı `100` — `module_game_menus.py:10319-10324` | Etiket kopyala-yapıştır hatası; ad ve değer bahsi anlatıyor |
| `Tournament_Renown` / `RelationGainedWithTown` / `XPGained` | 20 / 1 / 250 | `module_game_menus.py:10006` / `:10007` / `:10009` | Eşit |
| `Sieges_LadderDivider` / `TowerMultiplier` | 3 / 6 | `module_game_menus.py:6326-6328` & `:6344-6346` / `:6368-6369` & `:6385-6386` | Eşit; ama kit kaynağında **ikişer kopya** |
| `TroopWages_MountedMultiplier`/`Divider` | 5 / 3 | `module_scripts.py:4085-4086` | Eşit |
| `TroopWages_MercenaryMultiplier`/`Divider` | 3 / 2 | `module_scripts.py:4091-4092` | Eşit |
| `FiefIncome_*` | 1200/1200/2400, bölen 120 | `module_simple_triggers.py:1529,1533,1536,1542` | Eşit |
| `Resting_StandardCampMaxHours/Speed/Attackable` | 8760 / 5 / 1 | `rest_for_hours_interactive, 24 * 365, 5, 1` — `module_game_menus.py:3031` | Eşit |
| `Arena_Round1..4Reward`, `Round5Reward` | 5, 10, 25, 60, 250 | `module_constants.py:1779,1781,1783,1785,1786` | Eşit; 1.171'de **sabit** |
| `Arena_Round1..4ToDefeat` | 3, 6, 10, 20 | `module_constants.py:1778,1780,1782,1784` | Eşit |

**Sonuç:** Katalog iyi bir **aday listesi ve etki sözlüğüdür**; ancak "hangi ayar kitte güvenle değişir, varsayılanı nedir, hangi satırdadır" sorusunun cevabı kit kaynağıdır. Izgara kayıtları `tweak_name`'i kimlik olarak korur, değeri/yeri **kit doğrulamasından** alır; katalog değeriyle kit değeri çelişirse kit kazanır ve bu satır "katalog farkı" notuyla görünür (§1.3, §4.1).

---

## 4. Ayar kaydı, sınıflama ve UW yazım kalıpları

### 4.1 Ayar kaydı (veri modeli alanları)

Her ayar `tweak-catalog/ayarlar-1171.json` (yapımda `crates/uw_cli` içine gömülür ya da Studio'ya `include_str!` edilir) içinde bir kayıttır:

| Alan | Anlamı | Örnek |
|---|---|---|
| `id` | Kalıcı kimlik: TweakMB `tweak_name` (varsa) ya da `uw.<kategori>.<ad>` | `AIPartySize_BasePartySize` |
| `title_tr`, `desc_tr` | Sade Türkçe başlık ve açıklama | "AI lord taban parti boyutu" |
| `category`, `section` | 10 panodan biri + alt bölüm | `parties_morale`, `ucAILords` |
| `kit_target` | Kit hedefi: `script.party_get_ideal_size` / `menu.construct_ladders` / `trigger[12]` / `dialog.arena_master_fight_result[3]` | `script.party_get_ideal_size` |
| `kit_sites` | Kit kaynak satırları (`dosya:satır`) — birden çok olabilir | `module_scripts.py:13767` |
| `default` | Kit 1.171 varsayılanı; `catalog_default` ile farkı varsa `catalog_note` | `10` |
| `kind` | `int`, `percent`, `divider`, `mul`, `flag`, `color`, `choice`, `special` | `int` |
| `range` | `min`, `max`, `step` + gerekçe (ör. bölen ≥ 1; dışlayıcı üst sınır notu) | `1..200, step 1` |
| `safety` | `G` / `R` / `D` + kısa gerekçe kodu | `G` |
| `uw_form` | `p1_hook_body`, `p1_script_body`, `p2_menu_option`, `p2_menu_enter`, `p3_dialog_line`, `p3_trigger`, `record_field`, `none` | `p1_script_body` |
| `uw_template` | Elle doğrulanmış UW gövde şablonu (parametre yuvaları `{{id}}`); yoksa `null` → ızgarada salt-okur | `"let limit = {{.}}\n…"` |
| `effect_tr`, `test_tr` | Oyun içi etki ve önerilen deneme adımı | "AI lord partisi en fazla N asker toplar; yeni oyunda bir lord partisine bak" |
| `conflicts` | Aynı hedefi/override'ı paylaşan ayar kimlikleri | `["AIPartySize_*"]` |
| `verified` | `kit_line` (bu turda doğrulandı), `unverified`, `catalog_mismatch` | `kit_line` |

### 4.2 Sınıflar ve sayım kuralı

- **G — güvenle değişir:** Kitte yeri ve formülü doğrulandı; değer tek bir anlamlı parametre (ya da aynı işlevin koordineli parametreleri). Değişiklik başka bir ekran metnine/koşula kopyalanmış değil (ya da kopya aynı sabitten türüyor).
- **R — riskli:** Kitte yeri var ama (a) aynı değer birden çok bağımsız yere kopyalanmış (ekran metni, koşul, seçenek kimliği), (b) hedef script çok büyük ve UW gövdesi pratik değil, (c) 1.174 katalog alanı 1.171 kaynağıyla uyuşmuyor, (d) bu turda kit satırı doğrulanmadı.
- **D — değiştirilemez / kitte yok:** WFAS'a özgü binalar, katalogda alanı olmayan/geçersiz kayıtlar, Native Warband 1.171 kitinde karşılığı bulunmayan ayarlar. Kullanıcıya "bu sürümde yok" diye pasif gösterilir; uydurma değer üretilmez.
- **Sayım (bu belgedeki tabloların komutla sayımı):** §5 detay tablolarında `S` kolonu `G`, `R`, `D` ya da grup satırında `G×4` gibi yazılır. Toplam: **G 152**, **R 222**; kalan **117** kayıt (WFAS 26, filler 40, tablolarda ayrı satır olmayan kapalı/özet kayıtlar) 152+222+117=491. `G` dışındaki her kayıt **doğrulanmamış ya da riskli** varsayılır ve yapım görevi bunları tek tek `verified=kit_line` yapmadan etkinleştirmez (fail-closed).

### 4.3 UW yazım kalıpları (gerçek dil kurallarına göre)

**Bugünün derleyicisi neyi kabul ediyor (kanıt):**
- `override script.<ad>(parametreler) -> number { … return … }` yalnız **motor hook'larında** (`game_*`, `kit-meta/hooks.toml`) çalışır; dönüş, hook'un kanalına (`trigger_result`, `reg0`, …) gider [KOD: `items.rs:2808-2810`; `golden/wrap_hook_trigger_return`; `examples/probes/override_probe/main.uw:4-9`].
- Hook olmayan düz scriptte `-> number` **hata**dır: "`-> kind` answers an engine hook; … is a plain script: write `override script.<ad> { … }` (its callers read what it leaves themselves)" (`items.rs:2932`). Çağıranın okuduğu `reg0`/`reg1` için kaçış kapısı kullanılır: `ms { (assign, reg0, :sonuç) }` [KOD: `crates/uw_core/tests/golden/c8_diplomacy_overrides/input.uw:552-557`; `examples/parite_1/features/diplomacy.uw:251-254`].
- **Kopya biçimi `return native(t, p) * 2` bugün REDDEDİLİR:** "`native(…)` used as a value is the copy form, which is not built yet (ROADMAP E6)" (`items.rs:2880`). `native()` yalnız kendi satırında sarma yapar; sarmadan sonra `return sabit` hook'un sonucunu sabitle değiştirir, Native sonucuyla aritmetik yapılamaz [KOD: `golden/game_hook_prisoner_limit/input.uw`].
- `override menu.<ad> "metin" { … native() … }`, `override menu.<ad>.option.<id> "metin" when koşul { … }`, `override dialog.<durum>[n] …`, `override troop.<id> { alan değer }`, `override skill.<id> { … }` desteklenir [KOD: `overrides.rs:181-274`; `golden/skill_override/input.uw`; `examples/probes/override_menu_probe/main.uw`].
- `const` derleme zamanı sabitidir; `global.<ad>` kitin global değişkenidir; `var <tür>.<ad>` kayıtta alan açar (kilit ve kayıt etkisi üretir) (`DIL_V1.md:209-215,422-434`). Ayar üretimi **yeni `var`/`class`/`global` açmaz**; yalnız `override` ve gerekirse `const`/`let` kullanır.

| Kalıp | Ne zaman | UW biçimi | Durum |
|---|---|---|---|
| **P1a — hook formül gövdesi** | Hedef `game_*` hook'u, formül UW ile yazılabiliyor | `override script.game_<ad>(…) -> number { … return değer }` | Derleyici destekliyor; örnek §4.3.1 |
| **P1b — düz script gövdesi** | Hedef düz script, gövde küçük/orta (ör. `get_player_party_morale_values`, `party_get_ideal_size`) | `override script.<ad>(…) { … ms { (assign, reg0, :sonuç) } }` | Derleyici gövde/wrap kabul ediyor; **düz scriptte reg0** kalıbı bu turda golden değil → ilk yapım testi |
| **P2 — menü giriş/seçenek gövdesi** | Ayar menü gövdesinde/seçenek sonucunda sabit (ör. dinlenme, turnuva ödülü, bahis) | `override menu.<ad> "metin" { <tüm giriş gövdesi> }` ya da `override menu.<ad>.option.<id> { <sonuç/koşul> }` | Destekli; blok küçükse uygun, dev blokta R |
| **P3 — diyalog satırı / tetik** | Ayar diyalog eyleminde (ilişki/onur) veya basit tetikte (yemek, kitap, turnuva sıklığı) | `override dialog.<durum>[n] { <eylemler> }`; tetik için `override trigger[<n>] …` (yöntem doğrulanacak) | Diyalog destekli; tetik override'ı **doğrulanmadı** |
| **P4 — kayıt alanı** | Ayar bir kayıt alanıysa (ör. `troop`, `skill`, `party_template`, `scene`) | `override <tür>.<id> { alan = değer }` | `troop`/`skill` kanıtlı; `scene`/`party_template`/`mission_template` **doğrulanmadı** |
| **P5 — elle yazım / `ms {}`** | Izgara şablonu yok; modcu kendi yazar | `override script.<ad> { … }` içinde gerekirse `ms { (op, …) }` | Destekli kaçış kapısı; ızgara P5 üretmez, "Kodu Aç" ile P1/P2 taslağı verir |

**4.3.1 P1a örneği (üretilen dosyanın gerçek biçimi):**

```uw
// ayarlar/denge.uw — Oyun Ayarları Izgarası (üretilen taslak; elle de düzenlenebilir)
// PartySize_BaseSize=30 · PartySize_LeadershipBonus=5 · PartySize_RenownForMoreTroops=25
// Kit karşılığı: module_scripts.py:4490-4507 (script_game_get_party_companion_limit)
override script.game_get_party_companion_limit() -> number {
    let limit = 30
    limit += skill.leadership.level(troop.player) * 5
    limit += game.attribute_level(troop.player, ca.charisma)
    let renown = troop.player.slot(slot_troop_renown)
    let renown_bonus = 0
    ms { (store_div, :renown_bonus, :renown, 25) }
    limit += renown_bonus
    return limit
}
```

> Bu gövde `DIL_V1.md:375-379` ve `examples/probes/override_probe/main.uw:4-9`'daki hook biçimine dayanır; `skill.leadership.level(...)` (`examples/parite_1/features/dialog.uw:39`), `game.attribute_level(...)` (`examples/probes/start_probe/main.uw:49`), `slot_troop_renown` (`kit-meta/easy/slots.json:4302`; `module_constants.py:659`) kolay adları kullanılır. Tam sayı bölmesi `ms { (store_div, …) }` ile ham tutulur (UW `/` Milli ölçek üretir; `DIL_V1.md:180-185,409`). Bu örnek **derlenip oynanmadı**; yapımda ilk golden test budur.

**4.3.2 P2 örneği (menü seçeneği — dinlenme):**

```uw
// Resting_StandardCampSpeed=5 (module_game_menus.py:3016-3035, camp_wait_here)
override menu.camp.camp_wait_here {
    // Native'deki 24 * 365, 5, 1 değerlerinin yeni hâli: 24 * 365, 8, 1
    // (seçenek sonuç bloğunun tamamı UW ile yazılır; native() yalnız tüm bloğu korur)
}
```
> Menü seçeneği gövdesi Native blokunu tamamen değiştirir (`overrides.rs:226-238`); `native()` tüm bloğu koruduğundan sayısal sabiti değiştirmeye yaramaz. Küçük bloklarda P2 uygundur; gövde büyüdükçe R'ye düşer.

### 4.4 Üretilen dosya, kilitler ve kayıt uyumu

- **Dosya:** `ayarlar/denge.uw` (klasör dayatması yok — `KARARNAMELER.md:355`; modcu `ozellikler/ayarlar.uw` vb. taşıyabilir; `uw rename` gerekmez çünkü yeni kayıt/global yok). `main.uw` içine `import ayarlar.denge` satırı eklenir; dosya başında "üretilen taslak — ızgara dışında elle düzenlenebilir" notu ve her ayarın yorum satırında `id=varsayılan` etiketi bulunur (geri okuma için).
- **Çakışma:** Bir script/record için **tek sahip** vardır (`DIL_V1.md:388-389`; `items.rs:2913`). Aynı hedefi paylaşan ayarlar (ör. bütün `AIPartySize_*`, bütün `TroopWages_*`, bütün `Enterprise_*` maliyetleri) tek `override` gövdesinde birleştirilir; ızgara bunu `conflicts` alanından bilir ve üretimi tek gövde olarak yapar. Kullanıcının `denge.uw` dışındaki bir `.uw` dosyasında aynı `script.*`/`menu.*` hedefini override ettiği tespit edilirse ızgara **yeni override eklemez**; "çakışma: `dosya:satır` zaten `script.X`'i override ediyor" uyarır, seçenekleri sunar (o dosyayı düzenle / ayarı pasif bırak).
- **Kilitler:** Yalnız `override` (ve sabit `let`/`const`) içerdiği için `slots.lock`, `variables.lock`, `quick_strings.lock`, `flows.lock` **değişmez**; `native.lock` hedef parmak izlerini taşır (`DIL_V1.md:390-391,427-434`). Kit güncellenip parmak izi tutmazsa derleme durur; ızgara "kit sürümü değişti — yeniden doğrula" gösterir.
- **Kayıt etkisi:** Kayıt şeması değişmez → "sessiz"; oyun deneyi yapılmadan "eski kayıtta güvenli" denmez. Değer değişikliği eski kayıtta da yeni formülle hesaplanır (ör. ücretler/refah); bu bir denge değişikliğidir, şema kırılması değildir [İDDİA — `[DENEY]` bekler].
- **Atomiklik:** `.uw` yazımı geçici dosya + `rename` ile atomiktir (KARARNAMELER/AGENTS veri kaybı kuralı); yazmadan önce hedef dosyanın son yazılan hali disktekiyle karşılaştırılır (TOCTOU), farklıysa iptal; kopya `.uw-studio/backups/denge_<YYYYMMDD_HHMMSS>.uw` altına alınır. Native `.txt`/`.exe`'ye hiç dokunulmadığı için `TweakMB_backups` ve "Steam dosya doğrula" akışı yoktur.

---

## 5. Kitte doğrulanan ayarlar (detay tabloları)

Kolonlar: **Ayar** (TweakMB adı; katalog dışındaysa `uw.*`), **Vars.** (kit 1.171 varsayılanı), **Kit yeri** (`Module_system 1.171/…` kısaltması: `scripts` = `module_scripts.py`, `triggers` = `module_simple_triggers.py`, `menus` = `module_game_menus.py`, `dialogs` = `module_dialogs.py`, `mt` = `module_mission_templates.py`, `prsnt` = `module_presentations.py`, `scenes` = `module_scenes.py`, `constants` = `module_constants.py`), **Aralık/doğrulama**, **S**, **UW** (§4.3 kalıbı; `şablon` = yapımda elle yazılacak gövde gerekir), **Risk/çakışma**, **Etki ve test adımı**. Tüm satırlar [KİT] kanıtıdır (dosya:satır); test sütunu öneridir, oyun deneyi değildir.

### 5.1 Parti, AI lord ve moral

| Ayar | Vars. | Kit yeri | Aralık/doğrulama | S | UW | Risk/çakışma | Etki ve test |
|---|---:|---|---|---|---|---|---|
| `AIPartySize_BasePartySize` | 10 | scripts:13767 | 0..500, tam sayı | G | P1b | `party_get_ideal_size`; tüm `AIPartySize_*` tek gövde | AI lord tabanı. Yeni oyunda bir lord partisinin büyüklüğüne bak |
| `AIPartySize_SizePerLeadership` | 5 | scripts:13772 | 0..50 | G | P1b | aynı script | Liderlik başına AI lord askeri; liderlik yüksek lorda bak |
| `AIPartySize_RenownPerTroop` | 25 | scripts:13780 | ≥1 (bölen; 0 hata/sıfır bölme) | G | P1b | aynı script | Şöhret başına AI lord askeri |
| `AIPartySize_BonusSizeForLeader` | 100 | scripts:13786 | 0..500 | G | P1b | aynı script | Kral/mareşal partisi |
| `AIPartySize_BonusSizeForMarshall` | 20 | scripts:13792 | 0..500 | G | P1b | aynı script | Mareşal partisi |
| `AIPartySize_BonusSizeForEachCastle` | 20 | scripts:13798 | 0..500 | G | P1b | aynı script | Kale başına AI lord ek askeri |
| `AIPartySize_LevelModifier` / `AIPartySize_Divider` | 80 / 80 | scripts:13805,13806,13808 | üst sınır ≥1; bölen ≥1; katalog etiketi "0" diyor | R | şablon | Aynı ifadede iki 80 + `val_min` 80; katalogla uyuşmaz | Oyuncu seviyesine göre AI lord çarpanı. Seviye 1 ve 20 karşılaştırması |
| `PartySize_BaseSize` | 30 | scripts:4494 | 0..500 | G | P1a (§4.3.1) | `game_get_party_companion_limit` hook | Parti üst sınırı. Parti ekranı (P) üst satırı |
| `PartySize_LeadershipBonus` | 5 | scripts:4497 | 0..50 | G | P1a | aynı hook | Liderlik başına üst sınır |
| `PartySize_RenownForMoreTroops` | 25 | scripts:4502 | ≥1 (bölen) | G | P1a | aynı hook | Şöhret başına +1 asker |
| `Morale_PointsPerLeadershipKing` | 15 | scripts:24803 | 0..100 | G | P1b | `get_player_party_morale_values` düz script; kral dalı | Kralken liderlik moral bonusu. Parti ekranı moral ipucu |
| `Morale_PointsPerLeadershipNotKing` | 12 | scripts:24805 | 0..100 | G | P1b | aynı script; kral olmayan dal | Normal liderlik moral bonusu |
| `Morale_LossPerHero` | 1 | scripts:24789 | 0..10, tam sayı | R | şablon | Kahraman başına 1; formül `num_men`ten düşüyor (`:24809`) — hero sayısı moral kaybını değiştirir | Refakatçi kalabalığında moral. 1 kahraman + 20 asker ile karşılaştır |

### 5.2 Ekonomi: ücretler, tımar geliri, işletmeler, tüccarlar, vergi

| Ayar | Vars. | Kit yeri | Aralık/doğrulama | S | UW | Risk/çakışma | Etki ve test |
|---|---:|---|---|---|---|---|---|
| `TroopWages_BaseWageDivider` | 25 | scripts:4079 | ≥1 | G | P1a | `game_get_troop_wage` hook; 7 ayar tek gövde | Taban haftalık ücret = (sv+3)²/bölen. Parti ekranı ücret toplamı |
| `TroopWages_MountedMultiplier` / `MountedDivider` | 5 / 3 | scripts:4085-4086 | pay ≥1, payda ≥1 | G | P1a | aynı hook; ikisi birlikte anlamlı | Atlı asker ücreti (vars. ×5/3). Atlı birliği olan partiyle karşılaştır |
| `TroopWages_MercenaryMultiplier` / `MercenaryDivider` | 3 / 2 | scripts:4091-4092 | pay ≥1, payda ≥1 | G | P1a | aynı hook | Paralı asker ücreti (vars. ×3/2) |
| `TroopWages_CompanionMultiplier` | 2 | scripts:4097 | 0..10 | G | P1a | aynı hook | Kahraman/refakatçi ücreti (vars. ×2) |
| `TroopWages_ReductionPerLeadership` | 5 | scripts:4101 | 0..20 (%) | G | P1a | Aynı hook; %100'ü aşan indirim negatif ücret → min 1 (`:4110`) | Liderlik başına % ücret indirimi |
| `TroopWages_GarrisonDivider` | 2 | scripts:21318, prsnt:12796 | ≥1 | R | şablon | **İki bağımsız yer** (ücret betiği + bütçe raporu sunumu); ikisi birlikte değişmeli | Garnizon yarım ücreti. Bütçe raporu ile gerçek gider uyuşmalı |
| `FiefIncome_BaseIncomeVillage` | 1200 | triggers:1529 | 0..100000 | G | P3 (tetik) | Aynı tetik bloğu (haftalık gelir); 4 ayar birlikte | Köy taban geliri. Haftalık gelir raporu |
| `FiefIncome_BaseIncomeCastle` | 1200 | triggers:1533 | 0..100000 | G | P3 | aynı blok | Kale taban geliri |
| `FiefIncome_BaseIncomeTown` | 2400 | triggers:1536 | 0..100000 | G | P3 | aynı blok | Kasaba taban geliri |
| `FiefIncome_Divider` | 120 | triggers:1542 | ≥1 | G | P3 | Gelir = taban × (20+refah) / bölen | Refah çarpanı böleni. Refah 100'de taban gelir |
| `Enterprise_Output` | 1000 | scripts:46326 | ≥1 (sabit nokta normalize) | G | P1b | `process_player_enterprise`; çıktı fiyatı = taban×mod/1000 | İşletme satış geliri (küçült = pahalı sat). Bütçe raporu |
| `Enterprise_Input` | 1000 | scripts:46336 | ≥1 | G | P1b | aynı script; birincil girdi | Girdi maliyeti (büyüt = ucuz girdi) |
| `Enterprise_Input2` | 1000 | scripts:46361 | ≥1 | G | P1b | aynı script; ikincil girdi (kadife) | İkincil girdi maliyeti |
| `Enterprise_<9 işletme>InitialCost/Input/Output/Overhead` | 36 değer | scripts:6240-6445 (aşağıda) | Input/Output ≥0, InitialCost ≥0, Overhead ≥0 | G×36 | şablon (P1b; `initialize_item_info` büyük) | Aynı script; tek satırlık `item_set_slot` atamaları; UW gövdesi dev → yapımda `on game.start` slot ataması da denenebilir (sıra doğrulanmadı) | İşletme kârı/maliyeti. Bütçe raporu + işletme açma diyaloğu |
| `Merchants_GoodsThreshold/Min/Max` | 1500 / 500 / 1000 | scripts:48218-48219 | eşik ≥0, min ≤ max | G×3 | şablon | `refresh_center_inventories`; tüccar altını eşik altındaysa min..max eklenir (üst sınır dışlayıcı) | Tüccar altını. Haftalık tüccar yenilenmesi sonrası tüccar envanteri/satış |
| `Merchants_ArmorThreshold/Min/Max` | 1000 / 250 / 500 | scripts:48241-48242 | aynı | G×3 | şablon | `refresh_center_armories` | Zırhçı altını |
| `Merchants_WeaponsThreshold/Min/Max` | 1000 / 250 / 500 | scripts:48269-48270 | aynı | G×3 | şablon | `refresh_center_weaponsmiths` | Silahçı altını |
| `Merchants_HorseThreshold/Min/Max` | 600 / 250 / 500 | scripts:48289-48290 | aynı | G×3 | şablon | `refresh_center_stables` | At tüccarı altını |
| `TaxInefficiency_CentersRequiredGood/PercentGood` | 2 / 5 | prsnt:12392-12393 | merkez ≥0, % 0..100 | G×2 | şablon | `prsnt_budget_report`; kit yorumu bu dalı `hard` diyor, katalog `Good` diyor — **eşleme doğrulanmadı**, UI'da değerle birlikte "hard (0)" gösterilir | Vergi verimsizliği eşiği. Bütçe raporu |
| `TaxInefficiency_CentersRequiredAverage/PercentAverage` | 4 / 4 | prsnt:12396-12397 | aynı | G×2 | şablon | kit yorumu `medium` | aynı |
| `TaxInefficiency_CentersRequiredPoor/PercentPoor` | 6 / 3 | prsnt:12400-12401 | aynı | G×2 | şablon | kit yorumu `easy` | aynı |
| `TaxInefficiency_MaxInefficiency` | 65 | prsnt:12740 | 0..100 (%) | G | şablon | `val_min ":ratio_lost", 65` | Vergi kaybı üst sınırı. Çok merkezli krallıkta bütçe raporu |

**İşletme ayrıntı satırları (9×4 = 36 değer, `scripts:initialize_item_info`):** Kek (Bakery) Input 6 `:6240`, Output 6 `:6241`, Overhead 30 `:6242`, InitialCost 1500 `:6244` · Bira (Brewery) 1/2/50/2500 `:6253-6257` · Şarap (Wine Press) 4/2/60/5000 `:6265-6269` · Tabakhane (Tannery) 3/3/50/8000 `:6328-6332` · Yün dokuma (Weavery Wool) 2/2/120/6000 `:6362-6366` · Keten dokuma (Weavery Linen) 2/2/120/6000 `:6382-6386` · Demirci (Ironworks) 2/2/60/3500 `:6402-6406` · Yağhane (Oil Press) 6/2/80/4500 `:6420-6424` · Kadife (Weavery Velvet) 2/2/160/10000 `:6440-6445`.

### 5.3 Savaş, kuşatma, turnuva, arena

| Ayar | Vars. | Kit yeri | Aralık/doğrulama | S | UW | Risk/çakışma | Etki ve test |
|---|---:|---|---|---|---|---|---|
| `Arena_Round1..4Reward`, `Round5Reward` | 5, 10, 25, 60, 250 | constants:1779,1781,1783,1785,1786 | ≥0 | G×5 | P3 (diyalog eylemleri) | 1.171'de sabit; diyalog metni `{reg10}` ile sabitten okur (`dialogs:24533-24551`) — ayrı ekran kopyası yok | Arena ödülleri. Arenada 1 tur kazan / kaybederek para ve mesajı gör |
| `Arena_Round1..4ToDefeat` | 3, 6, 10, 20 | constants:1778,1780,1782,1784 | ≥1 | G×4 | P3 | Aynı sabit tablosu | Sonraki ödül kademesi için yenilen rakip sayısı |
| `Tournament_Renown` | 20 | menus:10006 | 0..500 | G | P2 (giriş bloğu ~25 satır: menus:10004-10037) | `town_tournament_won` girişi; 3 ayar aynı blok | Turnuva kazanınca şöhret. Turnuva kazan veya şöhret öncesi/sonrası kaydet |
| `Tournament_RelationGainedWithTown` | 1 | menus:10007 | 0..50 | G | P2 | aynı blok | Kazanılan kasabayla ilişki |
| `Tournament_XPGained` | 250 | menus:10009 | 0..29999 (katalog notu) | G | P2 | aynı blok | Turnuva XP'si |
| `Arena_Tournament_Bet1..5Amount` + `filler/Tournament_BetN*` | 100/50/20/10/5 | menus:10319-10358 | ≥1; `OptionN` kimliği değişmez | R | P2 (5 seçenek) | Her bahis **dört yerde**: seçenek kimliği (`bet_100_denars`), koşul (`ge gold 100`), ekran metni (`"100 denars."`), `$temp` ataması; biri unutulursa metin/ödeme çelişir | Bahis tutarları. Turnuvada bahis menüsünü aç, 100 yazıp dene |
| `Sieges_LadderDivider` | 3 | menus:6326-6328,6344-6346 | ≥1 | R | P2 (2 blok: giriş + `build_ladders_cont`) | Merdiven süresi iki ayrı blokta; ikisi de değişmeli yoksa ekrandaki süre gerçekle uyuşmaz | Kuşatmada merdiven yapım süresi. Kuşatma menüsünde tahmini süre |
| `Sieges_TowerMultiplier` | 6 | menus:6368-6369,6385-6386 | ≥1 | R | P2 (2 blok) | Kule süresi iki blokta | Kuşatma kulesi yapım süresi |
| `Sieges_SiegeTowerSpeedMultiplier` | 1 | scripts:29655-29676 | — | R | şablon | Kitte açık `×1` çarpanı yok; hız `base_speed` 20 ve mesafe eğrisinden hesaplanıyor; katalog alanı 1.171'e bağlanamadı | Kule ilerleme hızı. Kuşatmada kuleye bak |
| `Reinforcements_*` (16) | 2..8 | mt:816-867,2216-2223 | — | R×16 | şablon | Kit 1.171 ortak blokları (`common_siege_*_reinforcement_check`) kullanıyor; katalogun belfry/merdiven/standart/village alanları 1.174 derlenmiş haline ait, birebir eşleme doğrulanmadı | Takviye dalgası eşikleri. Kalabalık savaşta dalga sayısını izle |
| `BattleMisc_RenownDivider` / `MaxPossibleRenown` | 100 / 2500 | scripts:28585-28586 | — | R×2 | şablon | Kit `/5` ve `val_min 2500` kullanıyor (katalog `/100` diyor) | Savaş başına şöhret. Savaş sonu mesajı |
| `BattleMisc_ExpDivider` / `GoldDivider` | 100 / 100 | scripts:15198-15248 | — | R×2 | şablon | Kit formülünde tek `/100` yok; `val_min 40000` (`:15222`), ganimet payı (`:15232`) | Savaş XP/altını. Savaş sonu kazanç |
| `BattleMapSize_*` (8) | 2 farklı hex | scenes:56-68 | — | R×8 | şablon | Sekiz rasgele savaş sahnesinin hex arazi kodu (`0x0000000229602800…` / `0x300028000003e8fa…`); biçim/parça anlamı bu turda çözülmedi | Rasgele savaş haritası boyutu. Yeni savaş başlat, harita boyutunu gör |

### 5.4 Köy/kale: inşaat, refah, istila, asker toplama, haydutlar

| Ayar | Vars. | Kit yeri | Aralık/doğrulama | S | UW | Risk/çakışma | Etki ve test |
|---|---:|---|---|---|---|---|---|
| `Improvements_BuildSpeed` | 100 | menus:8027 | ≥1 | G | P2 (`center_improve` girişi) | 4 ayar aynı giriş bloğu (`menus:8014-8039`) | İnşaat süresi böleni (yüksek = hızlı). Kale/köy geliştirme ekranı |
| `Improvements_DaysAdded` | 3 | menus:8028 | ≥0 | G | P2 | aynı blok | İnşa süresine eklenen taban gün |
| `Improvements_EngiNumDivider` | 20 | menus:8025 | ≥1 | G | P2 | aynı blok | Mühendislik maliyet böleni |
| `Improvements_EngiNumToSubtractFrom` | 20 | menus:8023 | ≥0 | G | P2 | aynı blok | Mühendislik maliyet çarpanı (`20 - skill`) |
| `Improvements_MillInitialProsperityIncrease` | 5 | triggers:2575 | 0..50 | G | P3 (tetik) | İnşaat tamamlanınca refah +5 (balıkçı göleti/Değirmen dalı) | Köyde Değirmen bitince refah. İnşaatı bitir, köy refahına bak |
| `Improvements_MillPermanentProsperityIncrease` | 2 (katalog) / 5 (kit) | scripts:34080 | 0..50 | G | şablon | `get_center_ideal_prosperity` ideal refah +5; katalog değeri 2 diyor, kit 5 | Köyün ideal refah tavanı |
| `Improvements_SchoolRelationGained` | 1 | triggers:3043 | 0..20 | G | P3 | Okul tetiği (aynı blok, `:3038`) | Okulun aylık ilişki bonusu. Okullu köyde 1 ay bekle |
| `Improvements_SchoolRelationGainInterval` | 720 | triggers:3038 | ≥1 saat | G | P3 | `30 * 24` = 720 saat | Okul bonus sıklığı |
| `Improvements_WatchTowerSpottingDistance` | 2 | scripts:22462 | ≥1 | G | şablon | Gözetleme kulesi görüş çarpanı; surlu merkezde ayrı bir ×2 (`:22466`) etkilenmez | Kuleli köyün düşmanı fark etme mesafesi |
| `Improvements_WatchTowerAdditionalLootingTime*` | 2 / 3 | scripts:22146+ | — | R×2 | şablon | `process_village_raids` bu turda satır satır doğrulanmadı | Kuleli köyün yağma süresi |
| `Prosperity_FarmerGain` | 1 | triggers:2111 | 0..20 | G | P3 | Çiftçi ticaret tetiği | Çiftçi köye dönünce refah +1 |
| `Prosperity_FarmerGainChance` | 5 | triggers:2110 | 0..100 (%) | G | P3 | aynı blok (`random_in_range 0..100 < 5`) | Refah artış şansı |
| `Prosperity_VillageLooted` | -60 (katalog; etiket -20) | scripts:22085+ | — | R | şablon | `village_set_state` doğrulanmadı; katalog varsayılanı/etiket çelişkili | Yağmalanan köyün refah kaybı |
| `BanditInfest_ChanceForInfestation` | 3 | scripts:32074 | 0..100 (%) | G | şablon | 72 saatte bir kontrol (`triggers:1937` dolayı) | Köyün haydut istilasına uğrama şansı |
| `BanditInfest_FarmersMin` / `FarmersMax` | 25 / 30 | menus:7442 | 0..100; üst sınır dışlayıcı (`random_in_range 25,30` → 25..29) | G×2 | P2 (`village_attack_bandits` eylem bloğu) | Katalog 30 diyor; kitte fiilî üst 29 | İstila savaşında köylü sayısı |
| `BanditInfest_BanditsMultiplier` / `BanditsDivider` | 12 / 10 | menus:7440-7441 | pay ≥1, payda ≥1 | G×2 | P2 | Aynı menü girişi; haydut = (oyuncu sv+10)×12/10 | İstila savaşındaki haydut sayısı |
| `BanditParties_SpawnTime` | 36 | triggers:2778 | ≥1 saat | G | P3 | `script_spawn_bandits` çağıran basit tetik | Haydut partisi doğuş aralığı. Haritada birkaç gün bekle |
| `BanditParties_*MaxParties` (7) | 16×6, 42 (Looters) | scripts:33515,33523,33531,33539,33547,33555,33563 | 0..200 | G×7 | şablon (`spawn_bandits` orta-büyük) | Tümü aynı script; deserter 15 sabiti (`:33577`) katalog dışı | Haydut türü başına en fazla parti. Yeni oyunda 2-3 gün bekle, parti sayısı |
| `TroopRecruitment_RelationPerTier` | 10 | scripts:31890 | ≥1 | G | P1b (§4.3.1 `update_volunteer_troops_in_village` ~50 satır) | Aynı script (7 ayar) | Köy ilişkisi/sv 10'da üst kademe şansı |
| `TroopRecruitment_ChanceOfGettingHigherTier` | 10 | scripts:31893 | 0..100 (%) | G | P1b | aynı script | Üst kademe gönüllü şansı |
| `TroopRecruitment_SmallRecruitmentMaxTroops` | 8 | scripts:31905 | 0..100 | G | P1b | aynı script | İlişki düşükken gönüllü üst sınırı |
| `TroopRecruitment_LargeRecruitmentMinRelation` | 4 | scripts:31907 | 0..100 | G | P1b | aynı script | Büyük toplama için asgari ilişki |
| `TroopRecruitment_LargeRecruitmentDivider` | 2 | scripts:31909 | ≥1 | G | P1b | aynı script | Büyük toplama böleni |
| `TroopRecruitment_LargeRecruitmentAdd` | 6 | scripts:31910 | 0..100 | G | P1b | aynı script | Büyük toplama ek sabiti |
| `TroopRecruitment_MinTroops` | 0 | — | — | R | — | Kit bloğunda açık `0` tabanı bulunamadı (`scripts:31874-31923`); doğrulanmadı | Asgari gönüllü |
| `AwardingFiefs_*` (20) | çeşitli | scripts:45914+ | — | R×20 | şablon (dev script) | `npc_decision_checklist_take_stand_on_issue` çok büyük; kitte tek tek doğrulanmadı | Tımar dağıtım oylaması. Kale dağıtımında lord oyları |

### 5.5 Esaret, kaçış, dinlenme, yemek, çeşitli

| Ayar | Vars. | Kit yeri | Aralık/doğrulama | S | UW | Risk/çakışma | Etki ve test |
|---|---:|---|---|---|---|---|---|
| `EscapeRates_CheckInterval` + `EscapeChanceInParty` + `TownNoTower` + `TownWithTower` | 48 saat / 50% / 30% / 5% | triggers:1805,1807,1810,1813 | saat ≥1; % 0..100 | G×4 | P3 (tetik) | Katalog bu 4'ünü 0.5/4/opcode/2 diye veriyor (**1.174 alanı hatalı**); kit değerleri esastır | Lordların esaretten kaçışı. Lord esir tut, birkaç gün bekle |
| `Prisoners_LordEscapeChanceAfterBattle` | 70 | constants:1349; scripts:34963 | 0..100 (%) | G | P3/şablon (`game_*` değil sabit) | `hero_escape_after_defeat_chance`; `scripts:3243` ikinci kullanım | Savaş sonrası lordun kaçma şansı |
| `Prisoners_PrisonersPerLeadership` | 5 | scripts:13824 | 0..50 | G | P1a | `game_get_party_prisoner_limit` hook | Esir yönetimi başına esir limiti. Parti ekranı |
| `Prisoners_PrisonerLordRansomChance` | 5 | scripts:34897 | 0..100 (%) | G | P1b | `offer_ransom_amount_to_player_for_prisoners_in_party` | Lord esiri için fidye teklifi şansı |
| `Prisoners_PrisonerLordRansomTimer` | 24 | triggers:2471 | ≥1 saat | G | P3 | Basit tetik | Fidye teklifi kontrol sıklığı |
| `Prisoners_PrisonerSellValue` | 50 | scripts:4246 | ≥0 | G | P1a | `game_get_prisoner_price` hook; fidyeci dalı ayrı formül (`:4240-4244`), diğer satıcı 50 | Sıradan esir satış fiyatı |
| `Prisoners_MoraleLossFromRecruiting` | -3 | menus:3370 | -20..0 | G | P2 (`camp_recruit_prisoners_accept`) | Seçenek sonuç bloğu | Esir askere alınınca moral. Kampta esir al, askere al |
| `Prisoners_RecruitInterval` | 24 | menus:3260 | ≥1 saat (katalog -1 "sınırsız" diyor; kit `val_sub 24` — -1 anlamsız) | G | P2 (`camp_recruit_prisoners` koşulu) | Seçenek koşul bloğu | Esir askere alma bekleme süresi |
| `Prisoners_RecruitModifier` | 0 | menus:3320-3350 | — | R | şablon | `camp_recruit_prisoners` içi yetenek/şans formülü doğrulanmadı | Asker olma şansı |
| `Resting_StandardCampMaxHours/Speed/Attackable` | 8760 / 5 / 1 | menus:3031 | saat ≥1; hız ≥1; 0/1 | G×3 | P2 (`camp_wait_here`) | `rest_for_hours_interactive, 24*365, 5, 1` | Kampta bekleme sınırı/hızı/saldırılabilirlik |
| `Resting_InfiniteCampMaxHours/Speed` | 87600 / 20 | menus:3124 | saat ≥1; hız ≥1 | G×2 | P2 (`camp_cheat_6`) | `10*24*365, 20` | Hile kampı süresi/hızı |
| `Resting_VillageMaxHours/Speed/Attackable` | 168 / 5 / 1 | menus:7639 | aynı | G×3 | P2 (`village_wait`) | `24*7, 5, 1` | Malikâneli köyde bekleme |
| `Resting_TownMaxHours/Speed/TownAttackable` | 168 / 5 / 0 | menus:9719 | aynı | G×3 | P2 (`castle_wait`) | `24*7, 5, 0` | Kasaba/kalede bekleme |
| `Resting_TroopsPerGold` | 4 | menus:9694 | ≥1 | G | P2 (`castle_wait` koşulu) | `num_men / 4 + 1` gece ücreti | Yabancı kasabada dinlenme ücreti |
| `Food_EatingInterval` | 14 | triggers:2295 | ≥1 saat | G | P3 | Yemek tüketim tetiği | Ordunun yemek yeme aralığı. Kamp yap, yemek azalmasına bak |
| `Food_TroopsFed` | 3 | triggers:2304 | ≥1 (bölen) | G | P3 | Aynı tetik; `num_men / 3` | 1 birim yemeğin doyurduğu asker |
| `Misc_RouteTimer` | 45 | scripts:26876 | 0..300 sn | G | P1b (`decide_run_away_or_not`) | Savaşta ilk N saniye kimse kaçmaz | Savaşta panik/kaçış başlangıcı. Zor savaşta 45 sn gözle |
| `Misc_MercenariesAvailableMin/Max` | 3 / 8 | scripts:31866 | min≤max; üst dışlayıcı (3..7) | G×2 | P1b (`update_mercenary_units_of_towns`) | `random_in_range 3, 8` | Hanlarda kiralık asker sayısı. Birkaç gün sonra han erzakına bak |
| `Misc_HoursToReadBookProgressPerHour` / `TotalProgressRequired` | 7 / 1000 | triggers:2964,2966 | >0 | G×2 | P3 | Aynı tetik; 1000/7 ≈ 143 saat (katalog etiketi) | Kitap okuma hızı. Kitap okuyarak kamp yap, ilerlemeye bak |
| `Misc_MercenaryContractLengthInitial/Renewed` | 30 / 30 | — | — | R×2 | şablon | Diyalog/menüde doğrulanmadı | Paralı asker sözleşme süresi |
| `Companions_*` (7) | — | — | — | R×7 | — | Bu turda kitte doğrulanmadı; 4'ü katalogda zaten kapalı | Refakatçi şikâyet/ayrılma ayarları |
| `RelationLord_AllowEnemyLordGoFree` / `Honor_AllowEnemyLordGoFree` | 5 / 3 | dialogs:5368-5369 | -100..100 | G×2 | P3 (`dialog.defeat_lord_answer…`) | Aynı diyalog satırı; iki değişiklik tek satır override'ı | Yenilen lordu serbest bırakınca ilişki/onur. Savaşta bir lordu yen ve bırak |
| `Relation*` / `Honor*` kalan 106 açık kayıt | çeşitli | — | — | R×106 | P3 (diyalog) | Her biri kendi diyalog satırında ilişki/onur çağrısı; kitte tek tek doğrulanmadı | İlişki/onur değişimleri |
| `RTR_*` (6), `AssigningFiefs_*` (3), `Quests*` (34), `Color_PlayerKingdom_*` (4 açık) | çeşitli | — | — | R×47 | P3/P4 | 1.171'de tek tek doğrulanmadı; renk birden çok dosyada (dialogs/scripts/presentations, `prsnt:8624` örneği) | Hakimiyet hakkı, tımar, görev süreleri, krallık rengi |

### 5.6 D sınıfı — kitte karşılığı olmayan / değiştirilemez kayıtlar

| Kayıt | Sayı | Neden | Kanıt |
|---|---:|---|---|
| `ImprovementsWFS_*` (Akademi, Cephanelik, Kışla, Konsey Evi, Tahkimat, Gizli Hazine, Tüccar Loncası, Güvenli Ev, Ahır, Ambar, Su Kaynağı) | 26 | **WFAS (With Fire & Sword) binaları**; Warband 1.171 `get_improvement_details` yalnız 6 yapı tanır: Malikâne, Değirmen (balıkçı göleti), Gözetleme Kulesi, Okul, Haberci Noktası, Zindan Kulesi — `scripts:33839-33872` | Katalogda `available=false`, `field_id <= 0` |
| `Cattle_*` (4) | 4 | `trp_cattle` özel rezerve birliktir (`module_troops.py:317`: `["cattle",…,reserved,fac_neutral,…level(1),wp(60)…]`); katalogda alanı yok (`field_id -10`/`<=0`), sığır hızı/kaçışı ayrı mekanik | `tweaks_native_1174.json`; `module_troops.py:317` |
| `filler` (40, `available=true` ama panosuz) | 40 | Arena ödül ekran metinleri (23), kuşatma metinleri (2: `Sieges_LadderDividerText`, `Sieges_TowerMultiplierText`), turnuva bahis adı/metin/asgari altın (15): bağımsız ayar değil, ana ayarın ekran kopyalarıdır; 1.171'de arena metinleri sabitten türer, bahis kopyaları `Arena_Tournament_Bet*` işlemine dâhildir | §5.3; `dialogs:24533-24551` |
| Katalog `available=false` kalanlar (WFAS/Cattle dışında) | 48 | `field_id <= 0` özel ızgara kayıtlarının kalanı (28) + alan/varsayılan uyuşmazlığı (17) + `line_id not found` (3) | §2.1; `tweak_engine.py:84-113` |
| **Toplam (katalog `available=false`)** | **78** | WFAS 26 + Cattle 4 + diğer 48 = 78; `filler` 40 bundan ayrıdır (açık ama panosuz) | Sayım: §2.1 |

> Not: Katalogun `available=true` dediği 413 kayıttan bazıları da (ör. `Color_PlayerKingdom`, `Companions_*`, `filler` dışı özel kayıtlar) kitte güvenilir tek-satır ayarı değildir; bunlar yukarıda R olarak işaretlidir. `is_special=121` kayıt TweakMB-Reborn'da özel widget görmez (`base.py:100-122`); ızgarada bunlara renk seçici/bit maskesi/çoklu alan gibi tipli kontroller tasarlanır (§7).

---

## 6. Kapsam dışı kalanlar ve UW ek adayları

### 6.1 Kullanıcının saydığı bazı kategoriler TweakMB-Reborn kataloğunda yok

- **Sefer hızı, kampanya/oyun hızı:** katalogda yok; `Resting_*Speed` yalnız dinlenme hızıdır (`menus:3031,3124,7639,9719`). Ayar diye eklenmez.
- **Savaş hasar çarpanları, yaralanma oranı, at/piyade savaş dengesi:** katalogda yok; yalnız ücretlerde atlı/paralı/refakatçi çarpanları vardır (`scripts:4085-4097`).
- **Savaş ilanı / barış:** doğrudan zamanlayıcı ayarı yok; yalnız onur/ilişki sonuçları (`Honor_DeclareWar`, `Honor_MakePeace`, `RTR_MakePeace`) katalogdadır.
- **Asker terfi XP/maliyeti:** katalogda yok (§6.2'de ayrı aday).

### 6.2 UW ek adayları (TweakMB kataloğunda yok; **ilk sürüm kapsamı dışı**, yalnız doğrulanmış hook'lar)

| Aday | Kit yeri | Neden ilginç | Durum |
|---|---|---|---|
| `game_get_upgrade_xp` (terfi XP'si) | scripts:4171-4190; `hooks.toml:105` | Terfi hızı; katalogda karşılığı yok | Yalnız hook kanıtı [KİT]; ayar kaydı açılmadı |
| `game_get_join_cost` (askere alma maliyeti) | scripts:4143-4164; `hooks.toml:98` | Kiralama/katılma bedeli; atlıya ×2 (`:4157-4160`) | Aynı |
| `game_get_upgrade_cost` | `hooks.toml:112` | Terfi altın maliyeti | Aynı |
| `skill.ironflesh` gibi beceri kayıt alanı | `golden/skill_override/input.uw`; `kit-meta/records/skills.toml` | Kayıt alanı override'ı ile beceri tavanı | Yalnız derleyici golden'ı [KOD] |

Bu adaylar onaydan sonra ayrı görevle (yeni katalog bölümü "UW ek") açılabilir; TweakMB 491 sayısına dahil edilmez.

---

## 7. Arayüz tasarımı

### 7.1 Yerleşim (Studio "Oyun Ayarları" paneli)

```
┌─ UW Studio · Oyun Ayarları (Denge) ────────────────────────────────────────────────────────────────┐
│ [Ara: "ücret"            Ctrl+F]  (Tümü) (Güvenli) (Riskli) (Değiştirilemez)  [Değişenler: 3]      │
│                                       [Profiller ▾] [Farkı Gör] [Geri Al] [Yinele] [Uygula (3)]     │
├────────────────────┬──────────────────────────────────────────────────┬────────────────────────────┤
│ KATEGORİLER        │ AYARLAR                                          │ SEÇİLİ AYAR                │
│ ▸ Savaş        52  │ ☑ Asker ücreti — taban böleni    25 → 20    G    │ Asker ücreti — taban böleni│
│ ▸ Ekonomi      74  │ ☑ Tümen geliri — köy tabanı    1200 → 1500  G    │ Kimlik  TroopWages_BaseWa… │
│ ▸ Parti & Moral 55 │ ☑ AI lord — taban parti          10 → 14    G    │ Kategori Ekonomi › Ücretler│
│ ▸ Köy & Kale   58  │   İşletme — fırın maliyeti       1500       G    │ Varsayılan 25   Aralık 1… │
│ ▸ Esir         13  │   Turnuva bahsi 1               100         R    │ Sınıf  G (güvenli)        │
│ ▸ Beceri & Çeş. 26 │   Kuşatma merdiveni böleni      3           R    │ Kit  module_scripts.py:4079│
│ ▸ İtibar & Onur 108│   WFAS — Akademi maliyeti       —           D    │ [KİT] satırı + formül     │
│ ▸ Görevler     34  │   … (sanal liste; 491 kayıt)                     │ "Ücret = (sv+3)² ÷ bölen"  │
│ ▸ Fraksiyon Rengi 5│                                                  │ UW: P1a · değişen 3 satır │
│ ▸ Kapsam Dışı  0   │                                                  │ Çakışma: TroopWages_* (7) │
│                    │                                                  │ Oyun testi: parti ekranı   │
│ [Kapsam: 152 G / …]│                                                  │ [Kodu Aç] [Bu ayarı sıfırla]│
├────────────────────┴──────────────────────────────────────────────────┴────────────────────────────┤
│ ÖNİZLEME (ayarlar/denge.uw)   -25 +20                                            [Kopyala] [Diff] │
│   override script.game_get_troop_wage(t: troop, p: party) -> number {                             │
│   -   let base = (level + 3) * (level + 3) / 25        // eski: 25                                │
│   +   let base = (level + 3) * (level + 3) / 20        // yeni: 20                                │
│   … }                                                                                              │
├────────────────────────────────────────────────────────────────────────────────────────────────────┤
│ Durum: 3 değişiklik taslakta · 0 çakışma · kayıt etkisi: sessiz · native.lock: iz güncel             │
└────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Kategori sekmeleri/sol ağaç:** TweakMB'nin 10 panosu aynen korunur (Savaş, Ekonomi, Parti & Moral, Köy & Kale, Esaret, Beceri & Çeşitli, İtibar & Onur, Görevler, Fraksiyon Rengi) + **Kapsam Dışı / Katalog Dışı** bölümü. Boş bölümler (`ucAmmo`, `ucSkills`, `ucReputationLord2/3`, `ucHonorQuests`) "katalogda kayıt yok" diye soluk gösterilir ya da gizlenir. Üstteki sayaçlar (`52`, `74`…) kategorideki toplam kaydı, alt köşe "ulaşılabilir/kapalı" sayısını gösterir.
- **Arama:** `Ctrl+F`; başlık, TweakMB kimliği, açıklama, kit dosyası, değer üzerinde Türkçe küçük/büyük harf duyarsız arama; `id:` ve `dosya:` önekleri (`id:Merchants_`, `dosya:module_scripts.py`). Sonuçlar vurgulanır, eşleşmeyen kategoriler daraltılır.
- **Filtre çipleri:** `Tümü · Güvenli (G) · Riskli (R) · Değiştirilemez (D) · Değişenler · Katalog Farkı · Doğrulanmamış`. Filtreler arama ve kategoriyle birleşir; "Değişenler" sayacı başlıkta rozet olur.
- **Satır:** onay kutusu değil, **değer kutusu + durum noktası**; her satırda sınıf harfi renkli rozet (G yeşil, R amber, D gri), "katalog farkı" varsa `!`; D satırları pasif ve nedeni tooltip'te; R satırı açıldığında "otomatik gövde yok" uyarısı ve `Kodu Aç` (P1/P2 taslağı) seçeneği. Sanal liste (491 satır) tümünü çizer; kategori başlıkları bölüm başlığıdır (`ucAILords` gibi).
- **Sağ inspector:** ad + Türkçe açıklama; "ne yapar" 2-3 cümle; **formül** (ör. `ücret = (sv+3)² ÷ bölen`); varsayılan ve aralık gerekçesi; **kit kanıtı** (`module_scripts.py:4079` tıklanabilir — editörü satırda açar; dosya kilitliyse salt okunur açar); **UW nasıl yazılır** kısa kod parçası ve `P1a/P2…` etiketi; **çakışma** listesi (aynı script'i/override'ı paylaşan ayarlar); **oyun testi** adımı; katalogla fark varsa sarı kutu ("TweakMB-Reborn 1.174: 100 · kit 1.171: 25 — kit esas alındı").
- **Klavye:** `Ctrl+F` ara, `↑/↓` satır gez, `Enter` düzenle, `Ctrl+Z`/`Ctrl+Y` geri al/yinele (S28 komut yığını), `Ctrl+S` uygula, `Ctrl+Shift+D` farkı gör, `Ctrl+Shift+R` seçili ayarı varsayılana döndür, `Alt+1..9` kategori, `Esc` aramayı kapat. Satır içi değer kutusu geçersiz girişte (boş, sayı değil, aralık dışı) kırmızı çerçeve + satır altı neden verir; kırpma yoktur.

### 7.2 Durum makinesi ve önizleme

1. **Yükle:** Proje açılınca mevcut `ayarlar/denge.uw` (varsa) ve diğer `.uw` dosyalarındaki `override` hedefleri taranır; ızgara değerleri üretilen dosyadan geri okunur (`id=değer` yorumları), şablon sürümü tutmuyorsa "elle değiştirilmiş" rozetiyle gösterilir (üzerine yazılmaz).
2. **Taslak:** Kullanıcı değeri düzenler → komut yığınına `ayar_ayarla(id, eski, yeni)` itilir; önizleme hemen güncellenir (üretilen `.uw` taslağı ile diskteki dosyanın satır farkı, `-`/`+` renkleri). Değişmeyen değer için komut/üretim yok (`tweak_engine.py:145-159` ilkesi).
3. **Doğrula:** Uygula'ya basınca: aralık/tür kontrolü; aynı hedefteki ayarların tek gövdede birleştirilmesi; mevcut dış `override` çakışması; `native.lock` hedefin kit sürümüyle uyumu; üretilen kaynağın derleyici ayrıştırma denetimi (`uw check` eşdeğeri) — geçmezse yazma yoktur.
4. **Yaz:** `.uw-studio/backups/denge_<zaman>.uw` kopyası → geçici dosya → atomik `rename` → `main.uw`'da `import ayarlar.denge` yoksa ekle (yine atomik + yedek). Derleme otomatik başlatılmaz; durum çubuğunda `Derle ve Dene` düğmesi ve "derleme raporu: kayıt etkisi sessiz, native.lock iz güncel" özeti görünür.
5. **Geri al/yinele:** S28 genel komut yığını; her `Uygula` yeni bir kayıt noktasıdır; dosya diskte dışarıdan değişmişse geri alma "çakışma" ile durur ve farkı gösterir.
6. **Varsayılana dön:** Satır bağlam menüsü "Bu ayarı varsayılana döndür" (değeri kit varsayılanına çeker; `Uygula` ile yazılır); kategori başlığında "Bu kategorideki değişenleri sıfırla"; üstte "Tümünü varsayılana dön" (onay ister: "`denge.uw` içindeki 3 ayar kaldırılacak; dosya boş iskelete dönecek"). **Anında diske yazmak ayrı düğmedir** — TweakMB-Reborn'un yalnız kontrolleri çeken "Reset Defaults"undan farkı budur.
7. **Yedekten geri yükle:** `.uw-studio/backups/` listesi (zaman, ayar sayısı, fark özeti); seçileni geri yükleme önce mevcut dosyayı da yedekler. `.uw` dışına (Native klasörüne) hiçbir zaman yazılmaz.

### 7.3 UW artıları (TweakMB-Reborn karşısında)

| Artı | TweakMB-Reborn bugün | UW Oyun Ayarları Izgarası |
|---|---|---|
| **`.uw`'ye yazma** | Derlenmiş `.txt` satırında `field_id` oyar; satır/alan kayarsa sessiz yanlış yazma (`tweakmb-reborn.md:44-46`) | `override` bildirimi yazar; kayıt/alan adları derleyicinin denetiminden geçer; `uw check`/derleme yanlışı anında söyler |
| **Native kopya** | Yedek `.txt` + "Steam dosyaları doğrula" ile geri dönüş | Native dosyaya hiç dokunulmaz; ayar kapatılınca Native gövdesi olduğu gibi kalır. Kopya biçimi (`native() * 2`, ROADMAP E6) gelince P1 şablonları Native formülünü çarpanla sarabilecek; bugünkü yol kendi cevabını veren gövdedir (§4.3) |
| **Atomik kayıt** | Çok dosyalı `save_all`; hata olsa bile önceki dosyalar yazılmış olabilir (`module_loader.py:88-97`) | Tek `.uw` dosyası: geçici dosya + `rename`, TOCTOU kontrolü, yazma öncesi otomatik yedek |
| **Bütünlük** | `expected_field_count` motorda kullanılmıyor; `save` LF'e çevirir, `errors="replace"` (`tweakmb-reborn.md:44,46`) | Kit satırı + `native.lock` parmak izi; `denge.uw` UTF-8 `.uw` kaynağıdır, ikili dosya bozulmaz |
| **Görünürlük** | Açıklama yok, birim yok, formül yok | Türkçe açıklama, formül, aralık gerekçesi, kit satırı bağlantısı, oyun testi adımı |
| **Fark/inceleme** | Yok | Git diff ile incelenebilir, inceleme isteyebileceğiniz düz kod; profiller JSON olarak dışa/içe aktarılır |

---

## 8. Veri modeli ve katalog dosyası (yapımda oluşturulacak)

`tweak-catalog/ayarlar-1171.json` (Studio'ya ve `uw_cli`'ye gömülür; TweakMB-Reborn JSON'undan türetilmiş **yeni** dosya, MIT atıflı):

```json
{
  "schema": 1,
  "target": { "game": "1.174", "kit": "1.171", "source": "Module_system 1.171" },
  "catalog_origin": {
    "name": "TweakMB-Reborn tweaks_native_1174.json",
    "license": "MIT",
    "copyright": "Copyright (c) 2026 Gregor Dietrich",
    "url": "https://github.com/Carpenter-Softworks/TweakMB-Reborn"
  },
  "settings": [
    {
      "id": "AIPartySize_BasePartySize",
      "title_tr": "AI lord taban parti boyutu",
      "category": "parties_morale",
      "section": "ucAILords",
      "kit_target": "script.party_get_ideal_size",
      "kit_sites": ["module_scripts.py:13767"],
      "default": 10,
      "catalog_default": "10",
      "kind": "int",
      "range": { "min": 0, "max": 500, "step": 1 },
      "safety": "G",
      "uw_form": "p1_script_body",
      "uw_template": "ai_party_ideal_size",
      "conflicts": ["AIPartySize_SizePerLeadership", "AIPartySize_RenownPerTroop"],
      "verified": "kit_line"
    }
  ]
}
```

- **Şablonlar** (`uw_template`) ayrı bir dizinde/ içerikte her hedef script için tek kez yazılır (ör. `party_get_ideal_size`, `game_get_troop_wage`, `game_get_party_companion_limit`, `get_player_party_morale_values`, `process_player_enterprise`, `initialize_item_info` …); parametreler `{{AIPartySize_BasePartySize}}` gibi ayar kimliğiyle yerleştirilir. Şablon dosyası her derlemede kit kaynağındaki satır özetiyle karşılaştırılır; uyuşmazsa ayar `stale` olur ve ızgara yazmaz.
- **Türetme:** `catalog_origin` alanları `THIRD_PARTY_NOTICES.md` ile aynı bilgileri taşır; yalnız MIT atıflı veri alınır, TweakMB-Reborn Python kodu taşınmaz (gerekirse atıfla küçük yardımcı işlevler; bu turda alınmadı).

---

## 9. Riskler, açık noktalar ve kararların gerekçesi

1. **En büyük risk — 1.174 katalogu 1.171 kitinin yerine koymak.** §3'te yedi ayrı fark kanıtlandı. Önlem: `verified=kit_line` olmayan ayar oy kullanmaz; ızgarada da "doğrulanmamış" diye görünür.
2. **UW'de formül gövdesi yazmak Native'i kopyalamak gibidir.** Büyük scriptlerde bakım yükü ve kit güncellemesinde kırılma riski var. Önlem: yalnız küçük/orta ve formülü sade scriptler P1 şablonu alır; dev scriptler R kalır; `native.lock` iz uyuşmazlığı derlemeyi durdurur.
3. **Kopya biçimi (`native() * 2`) henüz yok (ROADMAP E6).** Bu gelince `TroopWages_BaseWageDivider` gibi bölen/çarpan ayarları tüm gövdeyi kopyalamadan tek satırla yazılabilir; tasarım bunu bekler, bugünkü üretim kendi gövdesini yazar.
4. **Menü/tetik/kayıt override kapsamı kısmen kanıtsız.** `override trigger[...]`, `override scene.*`, `override mission_template.*`, `override party_template.*` golden'la kanıtlanmadan ızgara bu kalıpları etkinleştirmez (§1.3). Diyalog/menü/troop/skill/script kanıtlıdır.
5. **Kayıt uyumu [DENEY bekler]:** `override` yeni slot açmaz; ancak eski kayıtta formül değişiminin motor tarafından nasıl uygulandığı (ör. kayıtlı `$g_player_party_morale_modifier_*` globalinin önbelleği) oyun deneyiyle görülmelidir. CHECKUP'a tek adım önerilir (§10).
6. **Refakatçi/ilişki/onur/görev yığını (R tablolarında 222 kayıt):** kitte tek tek doğrulanmadı ya da çoklu/koordineli; R varsayılanıyla kapalıdır. Yapımda dalga dalga doğrulanır; "491 destekliyoruz" denmez, ekranda `152 doğrulanmış · … doğrulanacak` sayısı dürüstçe yazılır.
7. **`is_special=121`:** TweakMB-Reborn bunlara özel kontrol vermiyor; bizim tasarımda renk seçici (32 bit paket), onay kutusu (0/1), çoklu-değer (ör. arena kademeleri, bahisler) tipli kontrol edilir; tip bilgisi `kind` alanından gelir.
8. **Telif:** TweakMB-Reborn MIT; `warband-tools` arşivindeki kapalı TweakMB'ye ait hiçbir metin/veri kullanılmaz. Katalog JSON'u alınırsa lisans başlığı korunur ve `THIRD_PARTY_NOTICES.md` güncellenir.

---

## 10. Yapım görevine geçiş (onaydan sonra; bu görev yalnız tasarım)

Önerilen iş paketleri (banka yeni yapım görevi açarsa; bu belgede kod yok):

| # | Paket | İçerik | Kabul ölçütü |
|---|---|---|---|
| 1 | Katalog + şablon iskeleti | `tweak-catalog/ayarlar-1171.json` (önce §5'teki 152 G + 222 R kaydı, kalan 117 kayıt `unverified`), MIT atfı `THIRD_PARTY_NOTICES.md`, 3 P1 şablonu (`game_get_troop_wage`, `game_get_party_companion_limit`, `party_get_ideal_size`) | Şema ayrışır; her şablonun kit satırı ve `native.lock` izi test edilir; altın testte beklenen `.uw` → beklenen `module_*.py` |
| 2 | Üretici + güvenli yazıcı | Izgara durumundan `ayarlar/denge.uw` üretimi, atomik yazım, yedek, geri okuma (`id=değer`), çakışma tespiti, aralık doğrulaması | Değiştir-yaz-oku-gidiş-dönüş; geçersiz değer/çakışma/stale şablon yazmaz; yedek dosyası oluşur; `docs_map` yeşil |
| 3 | Studio panosu | §7 yerleşimi: arama, filtre, kategori ağacı, inspector, fark önizleme, geri al/yinele (S28), varsayılana dön, profiller | `npx tsc --noEmit`; pano gerçek `.uw` üzerinde uçtan uca deneme |
| 4 | Doğrulama dalgaları | Kalan R kayıtlarının kit satırı doğrulaması (ilişki/onur diyalogları, görevler, tımar, takviye); `override trigger/scene/mission_template/party_template` golden'ları | Her dalga yalnız `verified=kit_line` olanları açar; sayı ızgarada güncellenir |
| 5 | Oyun deneyi (CHECKUP, tek adım) | `denge.uw` ile 3 ayar değiştir (ör. `PartySize_BaseSize` 30→40, `Food_TroopsFed` 3→5, `AIPartySize_BasePartySize` 10→15), yeni oyun başlat, parti/AI lord/yemek davranışına bak | Sonuç `docs/KNOWLEDGE.md`'ye `[DENEY]` olarak yazılır; eski kayıtla da bir kez denenir |

**Onay için açık sorular (sahibi/Claude kararı):** (a) Pano adı "Oyun Ayarları (Denge)" mı, "Ayarlar" mı? (b) İlk yapım sürümü yalnız 152 G doğrulanmış kayıtla mı açılsın, yoksa R kayıtlar da "salt-okur bilgi" olarak listede dursun mu? (öneri: ikisi de görünür, yalnız G/R-şablonlu değiştirilebilir). (c) P1 düz-script `reg0` kalıbı onaylanmadan önce E6 kopya biçimi mi beklenmeli? (öneri: beklemeden gövde şablonu; küçük scriptlerde yeterli).

---

## 11. Ek — TweakMB-Reborn 491 kaydının tam ad listesi (önek grupları)

Kaynak: `_yerel/acikkaynakarastirma/repolar/tweakmb-reborn/src/data/tweaks_native_1174.json` (bu turda sayıldı; `†` = katalogda `available=false`). Tam liste, "gerçek liste"nin denetlenebilir olması içindir; grup başlığındaki sayılar `kayıt; açık, kapalı` biçimindedir.

- **RelationLord** (52; 52 açık, 0 kapalı): RelationLord_AllowEnemyLordGoFree, RelationLord_AllowFreedLordGoFree, RelationLord_AskForPardonAccept, RelationLord_AskForPardonReject,
  RelationLord_BattleAttackFriend, RelationLord_BattleAvoid, RelationLord_BattleCallOffAttack, RelationLord_BattleSurrenderOrDie,
  RelationLord_BringCattleAccept, RelationLord_BringCattleSuccess, RelationLord_BrinkBackRunawaySerfsFailure, RelationLord_BrinkBackRunawaySerfsLetGo,
  RelationLord_BrinkBackRunawaySerfsSuccess, RelationLord_CaptureLordAccept, RelationLord_CaptureLordSuccess, RelationLord_CollectDebtAccept,
  RelationLord_CollectDebtSuccess, RelationLord_CollectTaxesAccept, RelationLord_CollectTaxesFailure, RelationLord_CollectTaxesSuccess,
  RelationLord_DealWithBanditsAccept, RelationLord_DealWithBanditsFailure, RelationLord_DealWithBanditsSuccess, RelationLord_DeliverMessageEnemySuccess,
  RelationLord_DeliverMessageReject, RelationLord_DeliverMessageSuccess, RelationLord_FollowSpyAccept, RelationLord_FollowSpyCaptureBoth,
  RelationLord_FollowSpyCaptureFacilitator, RelationLord_FollowSpyCaptureSpy, RelationLord_FollowSpyFailure, RelationLord_IncriminateCommanderAccept,
  RelationLord_IncriminateCommanderFailure, RelationLord_IncriminateCommanderReject, RelationLord_IncriminateCommanderSuccess,
  RelationLord_JoinClaimant, RelationLord_KillFugitiveAccept, RelationLord_KillFugitiveFailure, RelationLord_KillFugitiveSuccessAcceptReward,
  RelationLord_KillFugitiveSuccessDeclineReward, RelationLord_KillMerchantLetGo, RelationLord_KillMerchantSuccess, RelationLord_LendCompanion,
  RelationLord_MeetSpyAccept, RelationLord_MeetSpySuccess, RelationLord_ReportForCampaign, RelationLord_ScoutAccept, RelationLord_ScoutSuccess,
  RelationLord_TakeEnemyLordPrisoner, RelationLord_TakeFreedLordPrisoner, RelationLord_TrainTroopsAccept, RelationLord_TrainTroopsSuccess
- **Enterprise** (43; 43 açık, 0 kapalı): Enterprise_BakeryInitialCost, Enterprise_BakeryInput, Enterprise_BakeryOutput, Enterprise_BakeryOverhead, Enterprise_BreweryInitialCost,
  Enterprise_BreweryInput, Enterprise_BreweryOutput, Enterprise_BreweryOverhead, Enterprise_Input, Enterprise_Input2, Enterprise_IronworksInitialCost,
  Enterprise_IronworksInput, Enterprise_IronworksOutput, Enterprise_IronworksOverhead, Enterprise_MinimumFactionRelation,
  Enterprise_MinimumLordRelation, Enterprise_MinimumTownRelation, Enterprise_OilPressInitialCost, Enterprise_OilPressInput, Enterprise_OilPressOutput,
  Enterprise_OilPressOverhead, Enterprise_Output, Enterprise_TanneryInitialCost, Enterprise_TanneryInput, Enterprise_TanneryOutput,
  Enterprise_TanneryOverhead, Enterprise_TimeToStart, Enterprise_WeaveryLinenInitialCost, Enterprise_WeaveryLinenInput, Enterprise_WeaveryLinenOutput,
  Enterprise_WeaveryLinenOverhead, Enterprise_WeaveryVelvetInitialCost, Enterprise_WeaveryVelvetInput, Enterprise_WeaveryVelvetOutput,
  Enterprise_WeaveryVelvetOverhead, Enterprise_WeaveryWoolInitialCost, Enterprise_WeaveryWoolInput, Enterprise_WeaveryWoolOutput,
  Enterprise_WeaveryWoolOverhead, Enterprise_WinePressInitialCost, Enterprise_WinePressInput, Enterprise_WinePressOutput, Enterprise_WinePressOverhead
- **Arena** (32; 32 açık, 0 kapalı): Arena_Round1Reward, Arena_Round1RewardDisplayAfterWin, Arena_Round1RewardDisplayIntro, Arena_Round1RewardDisplayIntro2, Arena_Round1ToDefeat,
  Arena_Round1ToDefeatIntro, Arena_Round1ToDefeatIntro2, Arena_Round2Reward, Arena_Round2RewardDisplayAfterWin, Arena_Round2RewardDisplayIntro,
  Arena_Round2RewardDisplayIntro2, Arena_Round2ToDefeat, Arena_Round2ToDefeatIntro, Arena_Round2ToDefeatIntro2, Arena_Round3Reward,
  Arena_Round3RewardDisplayAfterWin, Arena_Round3RewardDisplayIntro, Arena_Round3RewardDisplayIntro2, Arena_Round3ToDefeat, Arena_Round3ToDefeatIntro,
  Arena_Round3ToDefeatIntro2, Arena_Round4Reward, Arena_Round4RewardDisplayAfterWin, Arena_Round4RewardDisplayIntro, Arena_Round4RewardDisplayIntro2,
  Arena_Round4ToDefeat, Arena_Round4ToDefeatIntro, Arena_Round4ToDefeatIntro2, Arena_Round5Reward, Arena_Round5RewardDisplayAfterWin,
  Arena_Round5RewardDisplayIntro, Arena_Round5RewardDisplayIntro2
- **Honor** (26; 26 açık, 0 kapalı): Honor_AbandonCauseOfPretender, Honor_AllowEnemyLordGoFree, Honor_AllowFreedLordGoFree, Honor_AttackNoProvocation, Honor_BreakTruce,
  Honor_CauseProvocationStartWarSuccess, Honor_ConfirmRansomDemand, Honor_DeclareWar, Honor_DefeatVillageBanditsAfterTrainPeasants,
  Honor_DefeatVillageBanditsDuringInfestation, Honor_DuelFailed, Honor_DuelSuccessAcceptReward, Honor_DuelSuccessDeclineReward, Honor_IgnoreProvocation,
  Honor_IncriminateCommanderFailed, Honor_IncriminateCommanderReject, Honor_IncriminateCommanderSuccess, Honor_IncriminateRefuseSacrifice,
  Honor_IntrigueAcceptBlame, Honor_IntrigueDeflectBlame, Honor_JoinFaction, Honor_KillFugitiveSuccessDeclineReward, Honor_MakePeace,
  Honor_PersuadeLordsMakePeaceAcceptDeclineMoney, Honor_RejectRandomPrisonerLord, Honor_SelectNobleBackground
- **ImprovementsWFS** (26; 0 açık, 26 kapalı): ImprovementsWFS_AcademyBuildTime†, ImprovementsWFS_AcademyCost†, ImprovementsWFS_ArmoryBuildTime†, ImprovementsWFS_ArmoryCost†,
  ImprovementsWFS_BarracksBuildTime†, ImprovementsWFS_BarracksCost†, ImprovementsWFS_CouncilHouseBuildTime†, ImprovementsWFS_CouncilHouseCost†,
  ImprovementsWFS_FortificationsBuildTime†, ImprovementsWFS_FortificationsCost†, ImprovementsWFS_HiddenTreasuryBuildTime†,
  ImprovementsWFS_HiddenTreasuryCost†, ImprovementsWFS_MerchantGuildBuildTime†, ImprovementsWFS_MerchantGuildCost†, ImprovementsWFS_MillBuildTime†,
  ImprovementsWFS_MillCost†, ImprovementsWFS_SafeHouseBuildTime†, ImprovementsWFS_SafeHouseCost†, ImprovementsWFS_SchoolBuildTime†,
  ImprovementsWFS_SchoolCost†, ImprovementsWFS_StableBuildTime†, ImprovementsWFS_StableCost†, ImprovementsWFS_StorehouseBuildTime†,
  ImprovementsWFS_StorehouseCost†, ImprovementsWFS_WaterSupplyBuildTime†, ImprovementsWFS_WaterSupplyCost†
- **BanditParties** (24; 8 açık, 16 kapalı): BanditParties_DesertBanditsMax†, BanditParties_DesertBanditsMaxParties, BanditParties_DesertBanditsMin†, BanditParties_ForestBanditsMax†,
  BanditParties_ForestBanditsMaxParties, BanditParties_ForestBanditsMin†, BanditParties_LootersMax†, BanditParties_LootersMaxParties,
  BanditParties_LootersMin†, BanditParties_ManhuntersMax†, BanditParties_ManhuntersMin†, BanditParties_MountainBanditsMax†,
  BanditParties_MountainBanditsMaxParties, BanditParties_MountainBanditsMin†, BanditParties_SeaRaidersMax†, BanditParties_SeaRaidersMin†,
  BanditParties_SeaRaidersPartiesMaxParties, BanditParties_SpawnTime, BanditParties_SteppeBanditsMax†, BanditParties_SteppeBanditsMaxParties,
  BanditParties_SteppeBanditsMin†, BanditParties_TaigaBanditsMax†, BanditParties_TaigaBanditsMin†, BanditParties_TundraBanditsMaxParties
- **Tournament** (23; 23 açık, 0 kapalı): Tournament_Bet1Amount, Tournament_Bet1Display, Tournament_Bet1MenuName, Tournament_Bet1MinimumNeeded, Tournament_Bet2Amount, Tournament_Bet2Display,
  Tournament_Bet2MenuName, Tournament_Bet2MinimumNeeded, Tournament_Bet3Amount, Tournament_Bet3Display, Tournament_Bet3MenuName,
  Tournament_Bet3MinimumNeeded, Tournament_Bet4Amount, Tournament_Bet4Display, Tournament_Bet4MenuName, Tournament_Bet4MinimumNeeded,
  Tournament_Bet5Amount, Tournament_Bet5Display, Tournament_Bet5MenuName, Tournament_Bet5MinimumNeeded, Tournament_RelationGainedWithTown,
  Tournament_Renown, Tournament_XPGained
- **AwardingFiefs** (20; 20 açık, 0 kapalı): AwardingFiefs_NotAwardedCompensationFemale, AwardingFiefs_NotAwardedCompensationMale, AwardingFiefs_ScoreTown, AwardingFiefs_ScoreVillageCastle,
  AwardingFiefs_Step1Controversy, AwardingFiefs_Step1Controversy2, AwardingFiefs_Step1RelationAssignedToSelf, AwardingFiefs_Step2Controversy,
  AwardingFiefs_Step2RenownPerCenterPointDivider, AwardingFiefs_Step2RenownPerCenterPointMultiplier, AwardingFiefs_Step3Controversy,
  AwardingFiefs_Step3Controversy2, AwardingFiefs_Step3MinimumRelationship, AwardingFiefs_Step3MinimumRelationship2,
  AwardingFiefs_Step3RenownPerCenterPointDivider, AwardingFiefs_Step3RenownPerCenterPointMultiplier, AwardingFiefs_Step4Controversy,
  AwardingFiefs_Step4Controversy2, AwardingFiefs_Step4MinimumRelationship, AwardingFiefs_Step4MinimumRelationship2
- **QuestsLord** (18; 11 açık, 7 kapalı): QuestsLord_BringBackSerfs†, QuestsLord_CaptureEnemyLord, QuestsLord_CapturePrisoners†, QuestsLord_CollectDebt, QuestsLord_CollectTaxes†,
  QuestsLord_DealWithBanditsAtVillage†, QuestsLord_DeliverMessage, QuestsLord_DeliverMessageEnemyLord†, QuestsLord_EscortLady, QuestsLord_FollowSpy†,
  QuestsLord_HuntDownFugitive, QuestsLord_IncriminateCommander†, QuestsLord_KillMerchant, QuestsLord_LendCompanion, QuestsLord_LendSurgeon,
  QuestsLord_MeetSpy, QuestsLord_RaidCaravan, QuestsLord_TrainTroops
- **Reinforcements** (16; 16 açık, 0 kapalı): Reinforcements_SiegeBelfryThresholdAttackers, Reinforcements_SiegeBelfryThresholdDefenders, Reinforcements_SiegeBelfryWavesAttackers,
  Reinforcements_SiegeBelfryWavesDefenders, Reinforcements_SiegeLadderThresholdAttackers, Reinforcements_SiegeLadderThresholdDefenders,
  Reinforcements_SiegeLadderWavesAttackers, Reinforcements_SiegeLadderWavesDefenders, Reinforcements_StandardBattleThresholdAttackers,
  Reinforcements_StandardBattleThresholdDefenders, Reinforcements_StandardBattleWavesAttackers, Reinforcements_StandardBattleWavesDefenders,
  Reinforcements_VillageRaidThresholdAttackers, Reinforcements_VillageRaidThresholdDefenders, Reinforcements_VillageRaidWavesAttackers,
  Reinforcements_VillageRaidWavesDefenders
- **PartySize** (13; 4 açık, 9 kapalı): PartySize_BasePartySizeAverage†, PartySize_BasePartySizeGood†, PartySize_BasePartySizePoor†, PartySize_BaseSize, PartySize_LeadershipBonus,
  PartySize_PayTroopsTimer, PartySize_RenownForMoreTroops, PartySize_RenownPerTroopAverage†, PartySize_RenownPerTroopGood†,
  PartySize_RenownPerTroopPoor†, PartySize_SizePerLeadershipAverage†, PartySize_SizePerLeadershipGood†, PartySize_SizePerLeadershipPoor†
- **Prosperity** (13; 10 açık, 3 kapalı): Prosperity_CaravanCheck1†, Prosperity_CaravanCheck2†, Prosperity_CastleTakenPlayerInvolvement, Prosperity_ConqueredPlayerNotInvolved,
  Prosperity_DeliverCattleSuccess, Prosperity_DeliverGrainSuccess, Prosperity_FarmerGain, Prosperity_FarmerGainChance, Prosperity_InfestedWithBandits,
  Prosperity_LossUnderSiege, Prosperity_LossUnderSiegeChance†, Prosperity_MinimumGold, Prosperity_VillageLooted
- **Merchants** (12; 12 açık, 0 kapalı): Merchants_ArmorMax, Merchants_ArmorMin, Merchants_ArmorThreshold, Merchants_GoodsMax, Merchants_GoodsMin, Merchants_GoodsThreshold,
  Merchants_HorseMax, Merchants_HorseMin, Merchants_HorseThreshold, Merchants_WeaponsMax, Merchants_WeaponsMin, Merchants_WeaponsThreshold
- **Resting** (12; 12 açık, 0 kapalı): Resting_InfiniteCampMaxHours, Resting_InfiniteCampSpeed, Resting_StandardCampAttackable, Resting_StandardCampMaxHours, Resting_StandardCampSpeed,
  Resting_TownAttackable, Resting_TownMaxHours, Resting_TownSpeed, Resting_TroopsPerGold, Resting_VillageAttackable, Resting_VillageMaxHours,
  Resting_VillageSpeed
- **Improvements** (11; 11 açık, 0 kapalı): Improvements_BuildSpeed, Improvements_DaysAdded, Improvements_EngiNumDivider, Improvements_EngiNumToSubtractFrom,
  Improvements_MillInitialProsperityIncrease, Improvements_MillPermanentProsperityIncrease, Improvements_SchoolRelationGained,
  Improvements_SchoolRelationGainInterval, Improvements_WatchTowerAdditionalLootingTimeDivider, Improvements_WatchTowerAdditionalLootingTimeMultiplier,
  Improvements_WatchTowerSpottingDistance
- **RelationTown** (10; 10 açık, 0 kapalı): RelationTown_BuyDrinks, RelationTown_DealWithLootersSuccess, RelationTown_DealWithNightBanditsSuccess, RelationTown_DeliverWineSuccess,
  RelationTown_EscortCaravanSuccess, RelationTown_MoveCattleSuccess, RelationTown_PersuadeLordsMakePeaceAcceptDeclineMoney,
  RelationTown_PersuadeLordsMakePeaceAcceptTakeMoney, RelationTown_RescueKidnappedGirlSuccess, RelationTown_TroublesomeBanditsSuccess
- **Prisoners** (9; 7 açık, 2 kapalı): Prisoners_LordEscapeChanceAfterBattle, Prisoners_MoraleLossFromRecruiting, Prisoners_PrisonerLordRansomChance, Prisoners_PrisonerLordRansomTimer,
  Prisoners_PrisonerSellValue†, Prisoners_PrisonersPerLeadership, Prisoners_RecruitInterval, Prisoners_RecruitModifier,
  Prisoners_TavernKeepersBuyEndRange†
- **AIPartySize** (8; 7 açık, 1 kapalı): AIPartySize_BasePartySize, AIPartySize_BonusSizeForEachCastle, AIPartySize_BonusSizeForLeader, AIPartySize_BonusSizeForMarshall, AIPartySize_Divider†,
  AIPartySize_LevelModifier, AIPartySize_RenownPerTroop, AIPartySize_SizePerLeadership
- **BattleMapSize** (8; 8 açık, 0 kapalı): BattleMapSize_Desert, BattleMapSize_DesertForest, BattleMapSize_Plain, BattleMapSize_PlainForest, BattleMapSize_Snow, BattleMapSize_SnowForest,
  BattleMapSize_Steppe, BattleMapSize_SteppeForest
- **Misc** (8; 7 açık, 1 kapalı): Misc_DisableStatLoss†, Misc_HoursToReadBookProgressPerHour, Misc_HoursToReadBookTotalProgressRequired, Misc_MercenariesAvailableMax,
  Misc_MercenariesAvailableMin, Misc_MercenaryContractLengthInitial, Misc_MercenaryContractLengthRenewed, Misc_RouteTimer
- **QuestsGuildMaster** (8; 7 açık, 1 kapalı): QuestsGuildMaster_AddMeetToMenu†, QuestsGuildMaster_DealWithLooters, QuestsGuildMaster_DealWithNightBandits, QuestsGuildMaster_DeliverWine,
  QuestsGuildMaster_KidnappedGirl, QuestsGuildMaster_MoveCattle, QuestsGuildMaster_PersuadePeace, QuestsGuildMaster_TroublesomeBandits
- **TroopWages** (8; 8 açık, 0 kapalı): TroopWages_BaseWageDivider, TroopWages_CompanionMultiplier, TroopWages_GarrisonDivider, TroopWages_MercenaryDivider, TroopWages_MercenaryMultiplier,
  TroopWages_MountedDivider, TroopWages_MountedMuliplier, TroopWages_ReductionPerLeadership
- **Companions** (7; 3 açık, 4 kapalı): Companions_DisableCompanionInteraction, Companions_DisableMoralityComplaints†, Companions_DisablePersonalityComplaints†,
  Companions_DisablePostBattleComplaints†, Companions_PreventCompanionsFromLeaving†, Companions_WeHangDesertersDialog, Companions_MoraleCheckInterval
- **TaxInefficiency** (7; 7 açık, 0 kapalı): TaxInefficiency_CentersRequiredAverage, TaxInefficiency_CentersRequiredGood, TaxInefficiency_CentersRequiredPoor, TaxInefficiency_MaxInefficiency,
  TaxInefficiency_PercentInefficiencyAverage, TaxInefficiency_PercentInefficiencyGood, TaxInefficiency_PercentInefficiencyPoor
- **TroopRecruitment** (7; 7 açık, 0 kapalı): TroopRecruitment_ChanceOfGettingHigherTier, TroopRecruitment_LargeRecruitmentAdd, TroopRecruitment_LargeRecruitmentDivider,
  TroopRecruitment_LargeRecruitmentMinRelation, TroopRecruitment_MinTroops, TroopRecruitment_RelationPerTier, TroopRecruitment_SmallRecruitmentMaxTroops
- **RTR** (6; 6 açık, 0 kapalı): RTR_CompanionReturnsSpreadWord, RTR_CompanionReturnsWithLetter, RTR_GetMarried, RTR_MakePeace, RTR_RecruitLord, RTR_ResolveDisputeAborted
- **RelationLady** (6; 6 açık, 0 kapalı): RelationLady_DuelAccept, RelationLady_DuelFailure, RelationLady_DuelReject, RelationLady_DuelSuccess, RelationLady_EscortLadySuccess,
  RelationLady_RescueLordSuccess
- **BanditInfest** (5; 5 açık, 0 kapalı): BanditInfest_BanditsDivider, BanditInfest_BanditsMultiplier, BanditInfest_ChanceForInfestation, BanditInfest_FarmersMax, BanditInfest_FarmersMin
- **Color** (5; 4 açık, 1 kapalı): Color_PlayerKingdom†, Color_PlayerKingdom_Conversation, Color_PlayerKingdom_Conversation2, Color_PlayerKingdom_Presentations,
  Color_PlayerKingdom_Scripts
- **QuestsVillage** (5; 4 açık, 1 kapalı): QuestsVillage_AddMeetToMenu†, QuestsVillage_DeliverCattle, QuestsVillage_DeliverGrain, QuestsVillage_ElderOffersAnotherQuestAfterDecline,
  QuestsVillage_TrainPeasants
- **RelationVillage** (5; 5 açık, 0 kapalı): RelationVillage_DeliverCattleAccept, RelationVillage_DeliverCattleSuccess, RelationVillage_DeliverGrainAccept, RelationVillage_DeliverGrainSuccess,
  RelationVillage_TrainPeasantsAccept
- **Sieges** (5; 5 açık, 0 kapalı): Sieges_LadderDivider, Sieges_LadderDividerText, Sieges_SiegeTowerSpeedMultiplier, Sieges_TowerMultiplier, Sieges_TowerMultiplierText
- **BattleMisc** (4; 4 açık, 0 kapalı): BattleMisc_ExpDivider, BattleMisc_GoldDivider, BattleMisc_MaxPossibleRenown, BattleMisc_RenownDivider
- **Cattle** (4; 0 açık, 4 kapalı): Cattle_MoveSpeed†, Cattle_MoveType†, Cattle_PathFindingSkill†, Cattle_RidingSkill†
- **EscapeRates** (4; 2 açık, 2 kapalı): EscapeRates_CheckInterval†, EscapeRates_EscapeChanceInParty, EscapeRates_EscapeChanceInTownNoTower†, EscapeRates_EscapeChanceInTownWithTower
- **FiefIncome** (4; 4 açık, 0 kapalı): FiefIncome_BaseIncomeCastle, FiefIncome_BaseIncomeTown, FiefIncome_BaseIncomeVillage, FiefIncome_Divider
- **TournamentFrequency** (4; 4 açık, 0 kapalı): TournamentFrequency_ChanceOfGettingTournament, TournamentFrequency_MaxDays, TournamentFrequency_MinDays,
  TournamentFrequency_ThresholdForAddingTournament
- **AssigningFiefs** (3; 3 açık, 0 kapalı): AssigningFiefs_MaxChange, AssigningFiefs_MinChange, AssigningFiefs_RelationGained
- **Morale** (3; 3 açık, 0 kapalı): Morale_LossPerHero, Morale_PointsPerLeadershipKing, Morale_PointsPerLeadershipNotKing
- **QuestsLady** (3; 3 açık, 0 kapalı): QuestsLady_DeliverMessageToPrisonerLord, QuestsLady_DuelForLady, QuestsLady_RescueLord
- **Food** (2; 2 açık, 0 kapalı): Food_EatingInterval, Food_TroopsFed
- **Propserity** (2; 2 açık, 0 kapalı): Propserity_GoldPerIncrease, Propserity_GoldPerIncreaseRemoved

