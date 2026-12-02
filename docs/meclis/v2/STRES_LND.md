# S1 & S2 — Light & Darkness stres sınavı ve kolaylık ölçümü

**Amaç.** `docs/ROADMAP.md` > S1 & S2: Light & Darkness: Heroes of Calradia (Warband modu, v1.040 hattı) envanterindeki her
mekanik UW v1 (`docs/meclis/v2/DIL_V1.md`) ile yazılabiliyor mu? Her satır şu sonuçlardan birini alır:
**tam** (v1 ile yazılır) · **kısmen** (neden + kapanacağı durak veya dış varlık sınırı) · **motor sınırı** (kit kanıtı) ·
**kapsam dışı** (mekanik değil, sürüm/çelişki notu) · **doğrulanmadı** (kaynak/davranış belirsiz ya da oyun deneyi gerek).
İskelet 2026-11-29'da açıldı (DEVIR H1–H2); 113 mekanik (S1) ve 10 mekanik üçlü kolaylık ölçümü (S2) 2026-12-02'de
`kit-meta/anlam/s1/`, `kit-meta/anlam/s2/module-system-tarafi.md` ve `kit-meta/easy/ops.json` kanıtlarıyla tamamlandı.

**Kaynak.** Yerel klasör `ornek mod mekanik arastirmasi (stres testi)/light-and-darkness-report/`: README, 11
`mekanik-NN.md` bölümü, `sources.md`. Klasör depoya girmez (`.git/info/exclude`); bu belge yalnız rapordaki **başlığı ve
yeri** (dosya:satır) taşır, metni kopyalamaz. Aynı klasördeki `ligh and darkness bastan sona tum hikaye/` atlası S1'in değil
**P kör sınavının** girdisidir (ROADMAP > P); S1/S2 boyunca **hiç okunmamıştır** ki sınav kör kalsın.

> **Uyarı: rapor bir davranış envanteridir, kaynak kodu değildir.** Modun Module System kaynağı, sahneleri, gerçek
> tetik/betik/slot adları incelenmemiştir; S1'de modun *nasıl* yaptığını değil, oyuncunun *ne gördüğünü* yeniden üretiriz;
> Native adları yalnız kitten/atlas'tan alınır (Kural 4).

## S1 özet sayım (113 satır)

| Sonuç | Adet | Kapsam / Durak notu |
|---|---:|---|
| **tam** | 95 | `DIL_V1.md` genel yapıları + doğrulanmış `ops.json` işlemleriyle eksiksiz yazılır (not: `imod_*` sabitliği ve `troop.inventory_slot_modifier` A6 oyun deneyinde doğrulanır). |
| **kısmen** | 6 | 2.15 (deniz geçişi harita/ikon taklidi), 6.10 & 11.10 (3B BRF/DDS/OGG varlık üretimi MS dışı; kayıt/çalma tam), 7.1 (`map.txt` arazi örgüsü MS dışı; parti/slot tam), 9.5 & 11.4 (gerçek AI/harita görünmezliği motorda yok; ikon/AI taklidi + diğer akışlar tam). |
| **motor sınırı** | 2 | 3.1 (`ops.json`'da parti görünürlüğü yok; `disable_party` tamamen kapatır), 4.9 (`mission_set_time_speed` yalnız hile modunda çalışır, `ops.json:10901,10916`). |
| **doğrulanmadı** | 3 | 1.8 (Darkness sonu raporda belirsiz), 7.10 (krallık kurma beklentisi belirsiz), 8.5 (kalkan vuruşu tetik mekanizması oyun deneyi gerektirir). |
| **kapsam dışı** | 7 | Mekanik değil, sürüm/kaynak çelişkisi notu: 1.1, 2.21, 7.11, 9.1, 9.10, 11.1, 11.11. |
| **Toplam** | **113** | 9 + 21 + 4 + 9 + 9 + 10 + 11 + 8 + 10 + 11 + 11 = 113. **DIL_V1 dil boşluğu yüzünden yazılamayan mekanik: 0.** |

---

## S2 ölçüm seti (10 mekanik — Native MS · Bugünkü UW · UW v1)

`docs/ROADMAP.md` > S2: aynı 10 mekanik üç biçimde ölçülür. Ölçüler:
- **Native MS:** `kit-meta/anlam/s2/module-system-tarafi.md` içindeki gerçek `Module_system 1.171` karşılıklarının satır
  sayısı ve modcunun bilmesi gereken kavram sayısı.
- **Bugünkü UW:** `examples/alex/features/*.uw` dosyalarındaki gerçek satır/sözcük ölçüleri (yalnız okundu, değiştirilmedi)
  veya bugünkü çekirdekte henüz karşılığı olmayan alanlar (`override`, `new mission_template`, `new quest` vb.).
- **UW v1:** `docs/meclis/v2/DIL_V1.md` sözdizimiyle aynı davranışın satır sayısı, kavram sayısı ve bugünkü UW'ye göre farkı.
  **v1'in bugünkü UW'den uzun/zahmetli olduğu her yer** `S3_GUNDEM.md` maddesiyle işaretlenmiştir (`G1`–`G9`).

| # | Mekanik | Native MS (satır / kavram) | Bugünkü UW (satır / durum) | UW v1 (satır / kavram) | Karşılaştırma & S3 işareti |
|---|---|---|---|---|---|
| **M1** | Light/Darkness seçimi + koşullu diyalog (`1.6`) | ~117 satır (`module_dialogs.py` 67+42 + `module_quests.py` 8) / ~10 kavram (`:l`, `$g`, `regN`, `sN`, `slot_quest_*`, `try_begin`, `{s7}`, `call_script`) | ~22 satır (kısmen: `friend.uw` 13 satır + `story.uw` 70 satır; `new quest` yok) | ~18 satır / 4 kavram (`new quest`, `var quest.x`, `new dialog`, `when`) | **v1 > bugün diyalog satırında** (`talk` 1 satır → `new dialog` 3 satır: **`G1`**). Genel olarak Native'in ~1/6'sı. |
| **M2** | Zırhçı Alix: 25 Nomad Armor (`2.4`) | ~74 satır (`module_dialogs.py` 34+40) / ~8 kavram (`store_item_kind_count`, `troop_remove_items`, `reg0`, `val_mul/div`, `call_script`) | yazılamıyor (`new quest` ve diyalog bloğu eksik) | ~16 satır / 4 kavram (`new quest`, `new dialog`, `item.kind_count`, `troop.remove_item`) | Native'in ~1/4'ü; `new dialog` kısalığı **`G1`** ile daha da kısalır. |
| **M3** | Yoldaş kazanımı + ilişki eşiği (`5.1`, `5.3`) | ~66 satır (`module_dialogs.py` 34+25+7) / ~8 kavram (`trp_player`/`p_main_party`, `is_between`, `neg\|`, `reg0`, `slot_troop_*`) | 24 satır (`friend.uw` 13 + `guards.uw` 11) | ~18 satır / 4 kavram (`fn -> bool`, `new dialog`, `troop.join`, `when`) | Diyalog başlığı bugünkü `talk`'tan uzun (**`G1`**); `== 1` yerine `bool` (**`G3`**) ile daha temiz. |
| **M4** | Kristal birleştirme ve geri ayırma (`6.1`) | ~50+ satır (uzak; `troop_set_inventory_slot_modifier` Native'de yorumsuz kullanılmıyor) / ~9 kavram (`ek_item_*`, `imod_*`, `try_for_range`, `slot_item_*`) | kısmen (~35 satır; `var item.x` / `class` yok, liste elle) | ~26 satır / 5 kavram (`class`, `for i in 0..cap`, `troop.inventory_slot_modifier`, `new menu`) | v1 `class` + `for` ile çok daha okunur; `imod_*` sabitliği motor sınırı + A6 deneyi. |
| **M5** | Lordlar, kral ve krallık savaşları (`7.5`) | ~84 satır (`module_simple_triggers.py` 54 + `module_dialogs.py` 30 + gizli `scripts`) / ~9 kavram (slot taban aritmetiği, `try_for_range`, `neq`, `call_script`) | yazılamıyor (`override`, `every 24 hours` harita + `new dialog` eksik) | ~22 satır / 4 kavram (`every 24 hours`, `for f in faction`, `override`, `game.relation`) | Slot taban aritmetiği ve çift döngü gürültüsü yok; Native'in ~1/4'ü. |
| **M6** | Mağaradaki sahneli boss odası (`9.3`) | ~173 satır (`menus` 78 + `mission_templates` 71 + `scene_props` 24) / ~12 kavram (demet giriş noktaları, 3'lü tetik, `mtef_*`, `sokf_*`, `ti_*`) | yazılamıyor (`new mission_template` yok; yalnız `tree.uw` 47 + `killfeed.uw` 6) | ~38 satır / 5 kavram (`new scene_prop`, `new mission_template`, `new menu`, `on`) | v1 sıfırdan görev şablonunu yazabiliyor (bugünkü UW yazamıyor); bayrak ifadeleri **`G9`**. |
| **M7** | HUD + Battle Cry + Secret Scroll (`10.4`, `10.10`) | ~59+ satır (`mt` 14 + `presentations` 43 + `menus` 2; Battle Cry örneği yok) / ~10 kavram (3 sunum tetiği, `fixed_point 1000`, global overlay id, `sN`) | ~28 satır (`stamina.uw` 17 + `ui.bar` 8 + tuş/beceri) | ~36 satır / 5 kavram (`import std.ui`, `new presentation`, `on key.pressed`, `troop.raise_skill`) | **⚠ v1 > bugün (HUD)!** `ui.bar` kalkınca `new presentation` + `on load`/`on run` uzuyor (**`G7`**) ve `key_*` öneki (**`G5`**). |
| **M8** | Zindanda 4 durumlu gizlilik + 1,5× EXP (`3.2`) | ~113+ satır (uzak; `menus` 25 + `mt` 53+35; crouch/LOS Native'de yorumsuz yok) / ~10 kavram (`$g_mt_mode`, `tcm_*`, `trigger_param`, `try_for_agents`) | 72 satır (`stealth.uw`: 4 `ui.text` = 24 satır + döngü = 21 satır) | ~42 satır / 5 kavram (`any a in agent where`, `when`, `on mission.agent_killed_or_wounded`) | Mantık yarı yarıya kısalır (`any … where`), fakat 4 HUD yazısı bildirimsel `ui.text` olmadan uzar (**`G7`**) + uzun olay adı (**`G4`**). |
| **M9** | Açılış Zendar tavernası + kâbus sinematiği (`8.1`) | ~99 satır (`mt` 19+41+36 + `menus` 3) / ~9 kavram (`pos1`, `store_mission_timer_a`, manuel durum sayacı, `0xAARRGGBB`) | 45 satır (`cinema.uw`: manuel `started`/`playing` + 2 `while` + `screen`) | ~18 satır / 3 kavram (`fn` + `wait`, `start`, `mission.cam_*`) | **v1 en büyük kazanç (~2,5× kısa):** `wait` akışı (§11) tüm zamanlayıcı durum makinesini siler; `troop.x.agent` (**`G2`**) + olay adı (**`G4`**). |
| **M10** | Sprint + enerji çubuğu + enerji vuruşu (`4.2`) | ~37+ satır (enerji/HUD hariç; `mt` 14+7 + `presentations` 16) / ~8 kavram (`key_is_down` vs `key_clicked`, hız yüzdesi, sunum) | 37 satır (`sprint.uw` 20 + `stamina.uw` 17) | ~40 satır / 4 kavram (`every frame`, `if/else`, `import std.ui`, `key_left_alt`) | **⚠ v1 > bugün (3 nokta):** `while … otherwise` yerine `every frame { if/else }` (**`G8`**), `key_left_alt` (**`G5`**), `ui.bar` yerine `std.ui` sunumu (**`G7`**). |

### S2 ana çıkarımları (S3 meclisine girdi)

1. **v1'in açık kazandığı yerler:** Karmaşık akışlar (**M9** sinematik 45→18 satır, `wait`), yeni kayıt/şablon/override
   gerektiren mod sistemleri (**M2, M4, M5, M6** — bugünkü UW'de yazılamıyor, v1'de Native'in ~1/4'ü), toplama sorguları
   (**M8** `any … where`, `count … where`).
2. **v1'in bugünkü UW'den uzun çıktığı 3 yer (S3 meclisi çözecek — `docs/meclis/v2/S3_GUNDEM.md`):**
   - **Diyalog ve menü tek-satır yazımı (`G1`, M1/M2/M3):** `talk start -> next "..." when c` 1 satırken `new dialog` 3 satır.
   - **Bildirimsel HUD / `std.ui` (`G7`, M7/M8/M10):** `ui.bar` / `ui.text` kalkınca basit bir enerji çubuğu veya 4 durum
     etiketi için `new presentation` + `on load` + `on run` yenileme iskeleti yazmak bugünkü 8 satırlık `ui.bar`'ı 20+ satıra çıkarıyor.
   - **Tuş öneki (`G5`, M7/M10) + sürekli koşul / `otherwise` (`G8`, M10) + uzun olay adları (`G4`, M8/M9):**
     `key.held(alt)` → `key.held(key_left_alt)`, `while c { } otherwise { }` → `every frame { if c { } else { } }`,
     `mission.after_mission_start`.
3. **S1'den gelen 1 teknik gündem (`G9`, M6 + `KNOWLEDGE.md:132`):** Kayıt `flags = [...]` listesinde `spr_use_time(1)`
   gibi kit bayrak makro/yardımcı fonksiyonlarının `const fn` olarak çağrılabilmesi.

### S2 örnek v1 parçaları (okunurluk kanıtı — M1, M6, M9)

```uw
// M1 (v1 — Light/Darkness seçimi; ~18 satır, 0 yazmaç/slot numarası)
new quest.main_path { name = "The Crossroads" }
var quest.alignment = 0   // 1 = Light, 2 = Darkness

new dialog.start -> dialog.path_reply when quest.main_path.active and quest.main_path.alignment == 0 {
    text = "Will you stand with the Light, or claim the Darkness?"
}
new dialog.path_reply -> dialog.close_window {
    player = true; text = "I choose the Light."
    on pick { quest.main_path.alignment = 1; quest.main_path.succeed() }
}
new dialog.path_reply -> dialog.close_window {
    player = true; text = "Power above all — Darkness."
    on pick { quest.main_path.alignment = 2; quest.main_path.succeed() }
}
```

```uw
// M9 (v1 — Zendar tavernası açılış sinematiği; ~14 satır, `wait` ile zamanlayıcı durumu yok)
fn opening_nightmare() {
    let p = player.agent.position
    pos.move_y(p, -800); pos.move_z(p, 400)
    mission.cam_set_mode(1, 0, 0)
    mission.cam_set_position(p)
    pos.move_y(p, 1600)
    mission.cam_animate_to_position(p, 6000, 0)
    player.agent.no_dynamics = 1
    wait 6 seconds
    mission.cam_set_mode(0, 500, 0)
    player.agent.no_dynamics = 0
}
on mission.after_mission_start when game.current_scene == scene.zendar_tavern { start opening_nightmare() }
```

---

## Envanter (113 mekanik)

Sütunlar: **#** rapordaki numara · **Mekanik** rapor başlığı · **Yer** `dosya:satır` (rapor klasörüne göre) ·
**Güven** raporun güven derecesi · **v1 yapısı** kullanılan `DIL_V1.md` yapıları (§ numarası + doğrulanmış `ops.json`
kolay adları) · **Sonuç** `tam` / `kısmen` / `motor sınırı` / `kapsam dışı` / `doğrulanmadı`.

### 1. Ana hikâye, görev zinciri, seçimler ve sonlar

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 1.1 | Sürüm kimliği ve hikâye kapsamı | `mekanik-01.md:5` | Yüksek | — (kapsam/sürüm notu) | kapsam dışı |
| 1.2 | Başlangıç, Zendar ve Nehir Korsanları görevi | `mekanik-01.md:23` | Yüksek | §12.1 `new quest`/`new dialog`/`new party`; §4.6 `var quest.x`; `quest.start`/`active`/`complete` | tam |
| 1.3 | Dark Pilgrims, Dark Hunters ve Dark Knights avı | `mekanik-01.md:43` | Orta-yüksek | §12.1 `new troop`/`new party_template`/`new quest`; §10 `every`; `party.spawn_around`, `quest.fail` | tam |
| 1.4 | Beş ipucu, Star Horn, gem’ler ve Mirror of Truth | `mekanik-01.md:63` | Orta | §12.1 `new item`/`new quest`; §4.6 `var item.x`, `var quest.x`; `quest.setup_text`, `item.slot` | tam |
| 1.5 | Ulusal turnuva, Rolf’un kurtarışı ve deniz yolculuğu | `mekanik-01.md:83` | Orta | §12.1 `new menu`/`new dialog`; §12.2 `override`; `call.script` (turnuva betikleri), `party.add_members` | tam |
| 1.6 | Light/Darkness seçimi ve koşullu diyalog rotası | `mekanik-01.md:103` | Orta | §12.1 `new quest`/`new dialog` + `when` (§10); §4.6 `var quest.x` (M1) | tam |
| 1.7 | Light rotası ve Chapter I finali: Zendar kuşatması | `mekanik-01.md:123` | Orta-yüksek | §12.1 `new mission_template`/`new menu`; `mission.jump`, `scene.jump`, `quest.succeed`, `call.script` | tam |
| 1.8 | Darkness rotası sonrası durum ve sonun belirsizliği | `mekanik-01.md:144` | Orta-düşük | §4.6 `var quest.x`; `game.quest_progression`, `quest.conclude` | doğrulanmadı (raporda son belirsiz; akış netleşince v1 tam) |
| 1.9 | Gizli scroll bulmacası ve küçük arayüz/etkileşim ayrıntıları | `mekanik-01.md:163` | Orta | §12.1 `new presentation`/`new item`; `presentation.start`, `troop.raise_skill`, `item.slot` | tam |

### 2. Yan görevler, dal görevleri, ipuçları ve gizli keşif

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 2.1 | Yan görev zincirlerinin konuşma/ana görev aşamalarına bağlı olması ve diyalogdan çıkmama uyarısı | `mekanik-02.md:5` | Orta-yüksek | §12.1 `new dialog` + `when` (§10); `quest.active`, `var quest.x` | tam |
| 2.2 | Eğitmen Guy: hikâye, eğitim, öznitelik seçimi ve dördüncü ipucu | `mekanik-02.md:24` | Yüksek | §12.1 `new dialog`/`new menu`; `troop.raise_attribute`, `troop.add_xp`, `call.script` | tam |
| 2.3 | Robin the Fat: Fire Spar arayışı ve silah ödülü | `mekanik-02.md:43` | Yüksek | §12.1 `new item`/`new quest`/`new dialog`; `item.kind_count`, `troop.add_item`, `quest.succeed` | tam |
| 2.4 | Zırhçı Alix: 25 Nomad Armor toplama | `mekanik-02.md:62` | Yüksek | §12.1 `new quest`/`new dialog`; `item.kind_count`, `troop.remove_item`, `troop.add_gold` (M2) | tam |
| 2.5 | Kelavis'in Zendar yakınındaki haydut sığınağı görevi | `mekanik-02.md:80` | Orta-yüksek | §12.1 `new party`/`new menu`/`new quest`; `mission.jump`, `scene.jump`, `call.script` | tam |
| 2.6 | Suker'in Dranton borcunu tahsil etme görevi | `mekanik-02.md:98` | Yüksek | §12.1 `new dialog`/`new quest`; `troop.add_gold`, `var quest.x` | tam |
| 2.7 | Shoey'nin 9-6-2 bilmecesi | `mekanik-02.md:117` | Orta | §12.1 `new dialog`/`new presentation`; §4.6 `var`; `game.key_clicked` | tam |
| 2.8 | Shoey'nin kayıp 12 portresi ve Zendar gizli sandığı | `mekanik-02.md:135` | Yüksek | §13 derleme-zamanı `for` (`new item`); §12.1 `new menu`; `item.kind_count`, `troop.add_item` | tam |
| 2.9 | Beş ipucu, Mirror of Truth ve Derchios kalesindeki gizli parşömen | `mekanik-02.md:154` | Yüksek | §12.1 `new scene_prop`/`new item`/`new quest`; §4.6 `var quest.x`; `item.slot` | tam |
| 2.10 | Horse Market: Black Khergit avı, at yarışları ve ikinci ipucu | `mekanik-02.md:174` | Orta | §12.1 `new mission_template`/`new menu`; §10 `every`; `pos` mesafe, `agent.speed_limit` | tam |
| 2.11 | Tavernede içki ısmarlamayla açılan yıldız borusu/ilk mücevher mağara kolu | `mekanik-02.md:194` | Yüksek | §12.1 `new dialog`/`new menu`; `quest.start`, `mission.jump`, `scene.jump` | tam |
| 2.12 | Star Horn ipucuyla gece kampında ikinci mücevher arama | `mekanik-02.md:214` | Orta-yüksek | §12.1 `new menu.camp.option.*` + `when` (gece saati); `mission.jump`, `scene.jump` | tam |
| 2.13 | Demir kalkan, nehir tanrıçası ve Shield of Fate | `mekanik-02.md:233` | Orta-yüksek | §12.1 `new item`/`new dialog`; `item.kind_count`, `troop.remove_item`, `troop.add_item` | tam |
| 2.14 | Kayıp şövalye üzerinden isteğe bağlı zindan ve sandık keşfi | `mekanik-02.md:252` | Orta | §12.1 `new dialog`/`new mission_template`/`new scene_prop`; `mission.jump`, `troop.add_item` | tam |
| 2.15 | Deniz aşırı ada, korsan sığınağı ve Mirror of Truth | `mekanik-02.md:267` | Yüksek | §12.1 `new party`/`new menu`/`new mission_template`; `party.icon`, `scene.jump`, `quest.succeed` | kısmen (deniz geçişi harita verisi + ikon/menü taklidi; ada/sığınak/görev tam) |
| 2.16 | Köy elder'ından Calradia Ansiklopedisi ciltleri | `mekanik-02.md:286` | Yüksek | §12.1 `new dialog`/`new item`; `item.kind_count`, `troop.add_item` | tam |
| 2.17 | Marnid'e pack horse verme: kamp envanter sandığı | `mekanik-02.md:304` | Orta-yüksek | §12.1 `new dialog`/`new menu.camp.option.*`/`new troop` (sandık); `troop.remove_item`, `screen.trade` | tam |
| 2.18 | Yalnız Kılıç Ustası (Lonely Swordsman) rastlantısal düelloları | `mekanik-02.md:322` | Orta | §10 `every` (harita); §12.1 `new menu`/`new mission_template`; `mission.duel_mode`, `call.script` | tam |
| 2.19 | Payne'in at yarışları | `mekanik-02.md:341` | Düşük-orta | §12.1 `new mission_template`; §10 `every`; §4.4 `pos` kapı mesafesi; `agent.speed_limit` | tam |
| 2.20 | Bölüm I sonrası Dark Avengers ödül avı (isteğe bağlı devam içeriği) | `mekanik-02.md:359` | Orta-düşük | §12.1 `new quest`/`new party_template`; §10 `every`; `quest.start`, `quest.succeed` | tam |
| 2.21 | Kaynaklar arası çözülemeyen ipucu 3 çelişkisi | `mekanik-02.md:378` | Yüksek | — (kaynak çelişkisi notu) | kapsam dışı |

### 3. Gizlilik ve sızma

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 3.1 | Harita üzerinde parti gizliliği / sızma modu | `mekanik-03.md:5` | Orta | `party.icon`, `party.extra_icon`, `party.disable` (`ops.json:7522,7605`; görünürlük op'u yok) | motor sınırı (kit kanıtı: `ops.json`'da parti görünürlüğü yok; yalnız ikon/menü taklidi) |
| 3.2 | Zindanlarda gizli durum ve öldürme başına EXP bonusu | `mekanik-03.md:25` | Yüksek | §10 `every`/`on mission.agent_killed_or_wounded`; §4.5 `any … where`; `agent.crouch_mode`, `agent.is_in_line_of_sight`, `party.add_xp_as_reward` (M8) | tam |
| 3.3 | Zindanlarda görünmeden saldırı / arkadan saldırı (backstab) | `mekanik-03.md:41` | Orta | §10 `on mission.agent_hit`; §4.4 `pos` yön/mesafe; `agent.visibility`, `agent.deliver_damage_to_agent` | tam (not: motor hazır backstab çarpanı vermez; v1 vuruş tetiği + hasar işlemiyle yazar) |
| 3.4 | Praven hapishanesinden Melva’yı kurtarma: Rolf ile gizli kaçış | `mekanik-03.md:61` | Yüksek (adımlar) / orta (sürüm) | §12.1 `new mission_template`/`new dialog`; `quest.succeed`, `mission.jump`, `scene.jump` | tam |

### 4. Savaş mekanikleri, kahraman yetenekleri ve yavaş çekim

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 4.1 | v1.040'ta standart gerçek zamanlı yakın dövüş ve arena düelloları | `mekanik-04.md:5` | Orta-yüksek | §12.1 `new mission_template` / §12.2 `override`; `mission.jump`, `mission.duel_mode` | tam |
| 4.2 | Sprint, enerji göstergesi ve enerji vuruşu | `mekanik-04.md:24` | Yüksek | §10 `every frame`/`on key.pressed`; §4.6 `var agent.x`; `agent.speed_modifier`, `agent.damage_modifier` (M10) | tam |
| 4.3 | Kahramanlara ve düşmanlara özgü özel savaş becerileri | `mekanik-04.md:39` | Yüksek | §10 `on mission.agent_hit`/`on key.pressed`; §7 `fn`; `agent.accuracy_modifier`, `agent.speed_modifier`, `agent.deliver_damage_to_agent` | tam |
| 4.4 | Özel okçu hamleleri, kritik vuruş ve antrenman sınırı | `mekanik-04.md:59` | Yüksek | §10 `on mission.agent_hit`; `agent.accuracy_modifier`, `troop.raise_proficiency`, `agent.deliver_damage_to_agent` | tam |
| 4.5 | Karanlık Kuvvetler kentinde mahkûm kurtarırken saldırma ve hapishane görevi | `mekanik-04.md:78` | Yüksek | §12.1 `new mission_template`/`new dialog`; `quest.active`, `mission.jump`, `scene.jump` | tam |
| 4.6 | Gizlilik, tuzak ve yeraltı savaş akışı | `mekanik-04.md:97` | Yüksek | §12.1 `new scene_prop`/`new mission_template`; §10 `every`; `prop.position`, `agent.deliver_damage_to_agent` | tam |
| 4.7 | Düello, turnuva ve boss karşılaşmaları | `mekanik-04.md:116` | Orta | §12.1 `new mission_template`; `mission.duel_mode`, `mission.jump`, `call.script` (turnuva/düello) | tam |
| 4.8 | Savaş öncesi silah seçimi, komuta ve savaş sonuç akışı | `mekanik-04.md:135` | Orta-yüksek | §12.1 `new presentation`/`new menu`; `troop.inventory_slot`, `game.battle_advantage`, `call.script` | tam |
| 4.9 | Yavaş çekim, zayıf nokta ve F ile execution: yalnızca Chapter II/Specials varyantı | `mekanik-04.md:154` | Yüksek | `mission.time_speed`, `mission.time_speed_move_to_value` (`ops.json:10901,10916`: yalnız cheat mode) | motor sınırı (kit kanıtı: yavaş çekim yalnız hile modunda çalışır; ayrıca Ch. II/Specials varyantı) |

### 5. Yoldaşlar ve companion sistemi

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 5.1 | Görevlerle açılan yoldaş kazanımı | `mekanik-05.md:5` | Yüksek | §12.1 `new troop`/`new dialog`/`new quest`; `troop.join`, `party.add_members`, `call.script` (M3) | tam |
| 5.2 | Yoldaş rolleri, beceriler ve oyuncuya sağladıkları | `mekanik-05.md:24` | Orta-yüksek | §4.6 `var troop.x`; §7 `fn`; `troop.raise_skill`, `troop.raise_attribute`, `troop.add_xp` | tam |
| 5.3 | İlişki/loyalty ve özel beceri öğretimi | `mekanik-05.md:43` | Orta-yüksek | §12.1 `new dialog` + `when` (§10); `game.relation`, `troop.player_relation`, `troop.raise_skill` (M3) | tam |
| 5.4 | Marnid’in kişisel istek/ekstra envanter etkileşimi | `mekanik-05.md:62` | Orta-yüksek | §12.1 `new dialog`/`new menu`; `item.kind_count`, `troop.add_item`, `troop.remove_item`, `troop.add_gold` | tam |
| 5.5 | Yoldaş sağlığı ve ilişkiyi etkileyen tavern/camp ayrıntıları | `mekanik-05.md:80` | Orta | §12.1 `new menu.camp.option.*`/`new dialog`; `troop.health`, `troop.player_relation`, `troop.add_xp` | tam |
| 5.6 | Bağımsız/otonom yoldaş partisi, geri dönüş ve iaşe | `mekanik-05.md:99` | Yüksek | §10 `every` (harita); §11 `wait N days`; `party.spawn_around`, `party.faction`, `call.script` | tam |
| 5.7 | Savaş ekibi ve yoldaşların taktik rolü | `mekanik-05.md:119` | Orta | §10 `on mission.after_mission_start`; §4.6 `var troop.x`; `agent.team`, `agent.division`, `party.ai_object` | tam |
| 5.8 | İyilik/kötülük seçiminde yoldaşların ayrılması ve hikâyeye dönüşmesi | `mekanik-05.md:138` | Orta | §12.1 `new dialog`; §4.6 `var quest.x`; `party.remove_members`, `call.script` (`retire_companion`) | tam |
| 5.9 | Parti kapasitesi, ekipman ve yan birlik ilerlemesi | `mekanik-05.md:157` | Orta | §14 `override script.game_get_party_companion_limit`; `party.size`, `troop.inventory_slot`, `troop.add_xp` | tam |

### 6. Silahlar, zırhlar, artefaktlar ve özel etkiler

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 6.1 | Ekipman kristalle birleştirme ve geri ayırma (v1.040) | `mekanik-06.md:5` | Yüksek | §8 `class` + §4.5 liste; §6 `for i in 0..cap`; `troop.inventory_slot_modifier`, `troop.inventory_slot`, `item.slot` (M4) | tam (not: `imod_*` sabit; `set_inventory_slot_modifier` A6 deneyi) |
| 6.2 | Rastgele özel silahlar ve istatistik etkileri | `mekanik-06.md:21` | Orta-yüksek | §12.1 `new item`; §7 `fn`; `item.type`, `troop.add_item` (modifier ile), `item.slot` | tam |
| 6.3 | Kristal/özel ganimet ve düşüş koşulu | `mekanik-06.md:41` | Orta | §12.2 `override script.event_player_defeated_enemy_party` (sarma); `troop.add_item`, `item.kind_count` | tam |
| 6.4 | Zendar erken görev ekipmanı: 25 göçebe zırhı ve Fire Spar | `mekanik-06.md:60` | Yüksek | §12.1 `new item`/`new dialog`; `item.kind_count`, `troop.remove_item`, `troop.add_item`, `troop.add_gold` (M2) | tam |
| 6.5 | Artefakt ve benzersiz silahların görevle edinimi | `mekanik-06.md:80` | Orta-yüksek | §12.1 `new item`/`new quest`; `quest.start`, `quest.succeed`, `troop.add_item` | tam |
| 6.6 | Artefakt kristalleri: yetenek, beceri ve stratejik bonuslar | `mekanik-06.md:99` | Orta | §14 `override script.game_get_skill_modifier_for_troop`; `item.kind_count`, `troop.raise_skill`, `troop.raise_attribute` | tam |
| 6.7 | Özel mücevherler: Ward of Earth, Guidance of Sky ve Sea's Grace | `mekanik-06.md:119` | Orta-yüksek | §12.1 `new item`; §10 `every`/`on mission.*`; `item.kind_count`, `item.slot` | tam |
| 6.8 | Zindan ganimeti, zırh ve dungeon tekrarı | `mekanik-06.md:139` | Orta | §4.6 `var scene_prop.x` / `prop.slot`; §12.1 `new scene_prop`; `troop.add_item` | tam |
| 6.9 | Turnuva, Damascus zırh takımı ve son oyun ödülleri | `mekanik-06.md:159` | Orta | §12.1 `new item`; §12.2 `override` (turnuva ödülü); `troop.add_item`, `troop.add_gold` | tam |
| 6.10 | Özel kalkan ve at zırhı/at ekipmanı | `mekanik-06.md:179` | Düşük-orta | §12.1 `new item`; `troop.add_item`, `call.script` (`shield_item_set_banner`) | kısmen (kayıt/mantık tam; 3B BRF/mesh/doku Module System dışı varlık) |

### 7. Harita, krallıklar, fraksiyonlar ve kampanya simülasyonu

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 7.1 | Özel ve sıkıştırılmış kampanya haritası | `mekanik-07.md:5` | Orta-yüksek | §12.1 `new party`/`new scene`; `party.icon`, `party.slot`, `scene.slot` | kısmen (`map.txt` arazi örgüsü MS dışı harita dosyası; parti yerleşimi/ikon/slot tam) |
| 7.2 | Beş krallık, tanıdık fraksiyonlar ve karanlık fraksiyonun yükselişi | `mekanik-07.md:23` | Orta | §12.1 `new faction`; §12.2 `override`; `faction.name`, `faction.color`, `game.relation` | tam |
| 7.3 | Kampanya omurgası: ana görevler, av hedefleri ve ilerleme kapıları | `mekanik-07.md:42` | Yüksek | §12.1 `new quest`; §4.6 `var quest.x`; `quest.start`, `quest.complete`, `quest.fail` | tam |
| 7.4 | İyi/kötü rota ve Zendar kuşatmasının kampanya dönüm noktası olması | `mekanik-07.md:61` | Orta-yüksek | §4.6 `var quest.x`, `var faction.x`; §12.2 `override`; `game.relation`, `party.faction` | tam |
| 7.5 | Lordlar, kral ve krallık savaşlarıyla hikâye etkileşimi | `mekanik-07.md:80` | Orta | §10 `every 24 hours`; §6 `for f in faction`; §12.2 `override`; `game.relation`, `call.script` (M5) | tam |
| 7.6 | Savaş, esir lord ve teslimiyet diyaloglarının koşulları | `mekanik-07.md:99` | Yüksek | §12.1 `new dialog` + `when` (§10); `party.add_prisoners`, `mission.start_conversation`, `game.relation` | tam |
| 7.7 | Şehir, kale ve köylerin hikâye kullanım biçimleri | `mekanik-07.md:118` | Orta-yüksek | §12.1 `new menu.town.option.*`; `scene.jump`, `screen.mission`, `call.script` (`give_center_to_faction`) | tam |
| 7.8 | Dolaşan düşman orduları ve kampanya AI’sine yönelik müdahaleler | `mekanik-07.md:137` | Orta-yüksek | §10 `every`; `party.spawn_around`, `party.ai_object`, `call.script` (`party_set_ai_state`) | tam |
| 7.9 | Partiden ayrı NPC birlikleri, yerleşimlere dönüş ve kralın ordusu | `mekanik-07.md:157` | Yüksek | §10 `every`; §11 `wait`; `party.spawn_around`, `party.faction`, `call.script` (`party_add_party`) | tam |
| 7.10 | Kendi krallığını kurma ve Native diplomasi beklentilerindeki belirsizlik | `mekanik-07.md:177` | Düşük-orta | §12.2 `override` + `call.script`; `faction.slot`, `party.faction`, `game.relation` | doğrulanmadı (modun kendi davranışı raporda belirsiz; Native diplomasi betikleri erişilebilir) |
| 7.11 | Sürüm uyumluluğu ve sürüm ayrımı | `mekanik-07.md:195` | Yüksek | — (sürüm/kapsam notu) | kapsam dışı |

### 8. Sahneler, sinematikler, etkileşimli prop’lar ve görev akışları

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 8.1 | Açılışta Zendar tavernası ve kâbus anlatısı | `mekanik-08.md:5` | Orta | §11 `fn` + `wait`/`start`; §10 `on mission.after_mission_start`; `mission.cam_*`, `mission.start_conversation` (M9) | tam |
| 8.2 | Görev işaretli köyde gizli hazine mağarası ve ilk mücevher | `mekanik-08.md:23` | Yüksek | §12.1 `new scene_prop` (`on use`); §4.6 `var scene_prop.x`; `scene.jump`, `troop.add_item` | tam |
| 8.3 | Kayıp Şövalye ve göl sahnesinden ayrı dungeon girişine ulaşma | `mekanik-08.md:44` | Orta | §12.1 `new mission_template`/`new dialog`; `mission.jump`, `scene.jump`, `screen.mission`, `mission.finish` | tam |
| 8.4 | Beş ipucu ve Mirror of Truth ile gizli Secret Scroll bulmacası | `mekanik-08.md:63` | Yüksek | §12.1 `new scene_prop`/`new quest`; §4.6 `var quest.x`; `prop.slot`, `item.kind_count` | tam |
| 8.5 | Zendar köprüsünde kalkanla tetiklenen gizli karşılaşma | `mekanik-08.md:83` | Düşük-orta | §12.1 `new scene_prop` (`on hit`); `item.kind_count`, `mission.start_conversation` | doğrulanmadı (kalkan vuruşu koşulu oyun deneyi ister; prop tetiği + konuşma v1'de tam) |
| 8.6 | Sahne içi konuşmalar ve görev akışının dallanması | `mekanik-08.md:101` | Orta-yüksek | §12.1 `new dialog`; §11 `wait`; `mission.start_conversation`, `quest.start`, `var quest.x` | tam |
| 8.7 | Zendar kuşatma savunması: hikâye tetiklemeli görev sahnesi | `mekanik-08.md:121` | Orta | §12.1 `new mission_template`/`new menu`; `mission.jump`, `screen.mission`, `party.slot` | tam |
| 8.8 | Özel hazineler ve chest/prop tekrar kullanımı | `mekanik-08.md:140` | Orta-düşük | §12.1 `new scene_prop` (`on use`); §4.6 `var scene_prop.x`; `troop.add_item`, `prop.slot` | tam |

### 9. Fantastik düşmanlar, zindanlar, boss ve karşılaşmalar

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 9.1 | Sürüm ve fantastik zindan özelliklerinin doğrulanmış sınırı | `mekanik-09.md:5` | Yüksek | — (sürüm/kapsam notu) | kapsam dışı |
| 9.2 | İlk mücevher mağarasına giriş ve görev zinciri | `mekanik-09.md:23` | Orta-yüksek | §12.1 `new menu`/`new quest`/`new mission_template`; `quest.start`, `quest.complete`, `game.quest_progression` | tam |
| 9.3 | Mağaradaki sahneli boss odası: özel düşmanlar, ışık/ateş nesneleri ve mücevher | `mekanik-09.md:42` | Orta-yüksek | §12.1 `new mission_template`/`new scene_prop`/`new troop`; `agent.spawn`, `pos.spawn`, `prop.visibility`, `particle_system.burst` (M6) | tam |
| 9.4 | Troll/cave beast çeşitleri ve ölümsüz düşmanlar | `mekanik-09.md:61` | Orta | §12.1 `new troop`; §10 `on mission.agent_spawn`; `agent.hit_points`, `agent.no_death_knock_down_only`, `agent.speed_modifier` | tam |
| 9.5 | Gizlilik, görünmezken saldırı ve deneyim bonusu | `mekanik-09.md:80` | Yüksek | §10 `on mission.agent_hit`/`agent_killed_or_wounded`; `agent.visibility`, `agent.ai_set_aggressiveness`, `party.add_xp_as_reward` | kısmen (motorda gerçek AI görünmezliği yok: `ops.json`'da invisibility yok; görsel + AI taklidi + EXP bonusu tam) |
| 9.6 | Ek/gizli zindan ve zindan keşfi yapısı | `mekanik-09.md:99` | Orta | §12.1 `new scene`/`new mission_template`/`new quest`; `scene.slot`, `quest.start` | tam |
| 9.7 | Karanlık düşman birliklerinin ilerleyen karşılaşma zinciri | `mekanik-09.md:118` | Orta-yüksek | §10 `every`; §12.1 `new party_template`/`new menu`; `party.spawn_around`, `party.add_members`, `party.slot` | tam |
| 9.8 | Inquisitor/Hel ve özel boss saldırıları | `mekanik-09.md:138` | Orta | §10 `every`/`on mission.agent_hit`; `agent.attack_action`, `agent.defend_action`, `agent.animation`, `agent.damage_modifier`, `agent.wielded_item` | tam |
| 9.9 | Diğer özel karşılaşmalar: Black Khergits, Nabaer ve Chapter I sonundaki karanlık kuvvetler | `mekanik-09.md:158` | Orta-yüksek | §12.1 `new faction`/`new troop`/`new party_template`; `party.spawn_around`, `party.flags`, `game.relation` | tam |
| 9.10 | Kayıt, varyant ve karşılaşma belirsizlikleri | `mekanik-09.md:178` | Yüksek | — (belirsizlik/kapsam notu) | kapsam dışı |

### 10. Arayüz/HUD, karakter gelişimi, progression yolları ve ödüller

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 10.1 | Karakter yaratımı: soru-cevap ve başlangıç istatistikleri | `mekanik-10.md:5` | Orta-yüksek | §12.1 `new menu` + §12.2 `override menu.start_game_0`; `troop.raise_attribute`, `troop.raise_skill` | tam |
| 10.2 | Beceri tavanları ve ekipmanla güçlenme | `mekanik-10.md:23` | Orta-yüksek | §14 `override script.game_get_skill_modifier_for_troop`; `troop.raise_skill`, `troop.raise_proficiency_linear` | tam |
| 10.3 | Eşya kristali, dövme ve geri alma | `mekanik-10.md:42` | Yüksek | §8 `class`; §12.1 `new menu`/`new presentation`; `troop.inventory_slot_modifier`, `troop.inventory_slot`, `item.slot` | tam (not: `imod_*` sabit; A6 deneyi) |
| 10.4 | HUD, Battle Cry (savaş narası) ve durum göstergeleri | `mekanik-10.md:59` | Orta-yüksek | §12.1 `new presentation`; §9 `import std.ui`; §10 `on key.pressed`; `presentation.duration`, `agent.hit_points` (M7; S3 `G7`) | tam |
| 10.5 | Mod ayarları, kısayollar ve harita hareketi durumu | `mekanik-10.md:76` | Yüksek | §12.1 `new presentation`/`new menu.camp.option.*`; §4.6 `var`; `key.clicked`, `key.is_down`, `game.key_clicked` | tam |
| 10.6 | Taktik puanları ve harita taktikleri | `mekanik-10.md:95` | Orta | §4.6 `var party.x`; §10 `on mission.after_mission_start`; `agent.ai_set_aggressiveness`, `party.flags` | tam |
| 10.7 | Yoldaş gelişimi, ilişki ve partiye özel ilerleme | `mekanik-10.md:114` | Orta-yüksek | §4.6 `var troop.x`; `troop.raise_skill`, `game.relation`, `party.add_members` | tam |
| 10.8 | Ana görev eşikleri, ödüller ve Chapter I sonu | `mekanik-10.md:133` | Orta-yüksek | §12.1 `new quest`; `quest.start`/`complete`/`succeed`/`fail`/`cancel`, `party.add_xp_as_reward` | tam |
| 10.9 | Yan görev ödülleri, turnuvalar ve kilitli etkinlikler | `mekanik-10.md:153` | Orta | §12.1 `new quest`/`new menu` + `when`; `party.add_xp_as_reward`, `party.add_members`, `call.script` | tam |
| 10.10 | Clue zinciri, Secret Scroll ve özel beceri açılımı | `mekanik-10.md:173` | Yüksek | §4.6 `var item.x`, `var quest.x`; `troop.raise_skill`, `item.slot` (M7) | tam |
| 10.11 | Işık/Karanlık rota dalları ve rota kilitli training | `mekanik-10.md:193` | Orta-yüksek | §12.1 `new dialog`/`new menu` + `when` (§10); `var quest.x`, `game.relation` | tam |

### 11. Kapsam, sürüm sınırı ve ek mekanikler

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 11.1 | Sürüm kimliği ve varyant sınırı | `mekanik-11.md:5` | Yüksek | — (sürüm/kapsam notu) | kapsam dışı |
| 11.2 | Öykü-yan görev dalları, ipucu zinciri ve gizli parşömen | `mekanik-11.md:25` | Yüksek | §12.1 `new quest`/`new menu`/`new dialog`; `quest.start`/`complete`, `item.slot` | tam |
| 11.3 | Özel beceriler, enerji ve savaş içi beceri kullanımı | `mekanik-11.md:45` | Orta-yüksek | §10 `every frame`/`on key.pressed`; §4.6 `var agent.x`; `agent.speed_modifier`, `agent.damage_modifier` | tam |
| 11.4 | Dünya haritasında gizlenme, hızlı yürüyüş ve taktik hamleler | `mekanik-11.md:61` | Orta-yüksek | §10 `every`; `party.disable`/`enable`, `party.icon`, `party.flags`, `party.slot` | kısmen (haritada görünmez-ama-aktif yok: `ops.json`'da parti görünürlüğü yok; hızlı yürüyüş/taktik tam) |
| 11.5 | Kristalle silah/zırh güçlendirme ve tersine çevirme | `mekanik-11.md:81` | Yüksek | §8 `class`; `troop.inventory_slot_modifier`, `troop.inventory_slot`, `item.slot` | tam (not: `imod_*` sabit; A6 deneyi) |
| 11.6 | Yoldaş/asker yönetimi, otomatik ganimet ve satış | `mekanik-11.md:99` | Yüksek | §6 `for`; §12.1 `new menu`/`new presentation`; `party.add_members`/`remove_members`, `troop.add_item`, `troop.add_gold` | tam |
| 11.7 | Küçük arayüz ve savaş/ekonomi kolaylıkları | `mekanik-11.md:120` | Yüksek | §12.1 `new presentation`; `game.show_messages`, `presentation.duration`, `party.add_xp_as_reward` | tam |
| 11.8 | Mahkûm saklama, kaçma ve görev ekonomisi | `mekanik-11.md:140` | Yüksek | §10 `every`; `party.add_prisoners`/`force_add_prisoners`/`remove_prisoners`/`num_prisoners`/`free_prisoners_capacity` | tam |
| 11.9 | Görev sahneleri, tuzaklar, at pazarı ve turnuva etkileşimleri | `mekanik-11.md:159` | Orta | §12.1 `new scene_prop`/`new mission_template`/`new menu`; `prop.slot`/`hit_points`/`visibility`, `call.script` | tam |
| 11.10 | Dünya, birlikler, özel eşyalar ve görsel/işitsel sunum | `mekanik-11.md:181` | Orta | §12.1 `new troop`/`new item`/`new sound`; `play.sound`, `particle_system.burst`, `troop.add_item` | kısmen (kayıt ve çalma tam; 3B BRF/DDS/OGG varlık dosyası üretimi Module System dışı) |
| 11.11 | Chapter II, Specials ve Halloween varyantlarında kalan benzer görünümlü mekanikler | `mekanik-11.md:202` | Yüksek | — (varyant/kapsam notu) | kapsam dışı |
