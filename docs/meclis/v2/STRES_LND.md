# S1 — Light & Darkness stres sınavı (iskelet)

**Amaç.** `docs/ROADMAP.md` > S1: Light & Darkness: Heroes of Calradia (Warband modu, v1.040 hattı) envanterindeki her
mekanik UW v1 (`docs/meclis/v2/DIL_V1.md`) ile yazılabiliyor mu? Her satır sonunda dört sonuçtan birini alır:
**tam** (v1 ile yazılır) · **kısmen** (neden + kapanacağı durak) · **motor sınırı** (kit kanıtı) · **doğrulanmadı**
(kaynak yetersiz ya da oyun deneyi gerek). Bu belge 2026-11-29'da iskelet olarak açıldı (DEVIR H1–H2); "v1 yapısı" ve
"sonuç" sütunları S1'de doldurulur.

**Kaynak.** Yerel klasör `ornek mod mekanik arastirmasi (stres testi)/light-and-darkness-report/`: README, 11
`mekanik-NN.md` bölümü, `sources.md`. Klasör depoya girmez (`.git/info/exclude`); bu belge yalnız rapordaki **başlığı ve
yeri** (dosya:satır) taşır, metni kopyalamaz. Aynı klasördeki `ligh and darkness bastan sona tum hikaye/` atlası S1'in değil **P kör sınavının** girdisidir (ROADMAP > P); S1'de okunmaz ki sınav kör kalsın. Güven sütunu raporun kendi "Güven" satırının ilk sözüdür.

> **Uyarı: rapor bir davranış envanteridir, kaynak kodu değildir.** Modun Module System kaynağı, sahneleri, gerçek
> tetik/betik/slot adları incelenmemiştir; rapordaki "derleyici sinyalleri" oyuncu gözleminden çıkarılmış test
> hipotezleridir. S1'de bir mekaniği yazarken modun *nasıl* yaptığını değil, oyuncunun *ne gördüğünü* yeniden üretiriz;
> Native adları yine yalnız kitten/atlas'tan alınır (Kural 4).

Sayım (komuttan, `grep '^#### '`): 11 bölüm, 113 mekanik (9 + 21 + 4 + 9 + 9 + 10 + 11 + 8 + 10 + 11 + 11).
Bazı satırlar mekanik değil kapsam/sürüm notudur (1.1, 7.11, 9.1, 9.10, 11.1, 11.11, 2.21); S1'de "kapsam dışı" diye
kapanabilirler, yine de satır olarak durur.

## S2 ölçüm seti (10 mekanik)

`docs/ROADMAP.md` > S2: bu 10 mekanik üç biçimde yan yana yazılır (Native Module System, bugünkü UW, v1); ölçü satır
sayısı, sözcük sayısı ve okunurluk. Aşağıda yalnız **başlangıç yerleri** var: bugünkü UW'de yakın örnek dosya (yoksa
"yok") ve kit tarafında kullanılacak işlemler (`kit-meta/easy/ops.json`: kolay ad ← Native adı; hepsi dosyada
doğrulandı, 2026-11-29). Betik adı geçiyorsa `Module_system 1.171/module_scripts.py`'de doğrulanmıştır.

| # | Mekanik (rapor yeri) | Neyi sınar | Bugünkü UW karşılığı | Kit tarafı (`ops.json` kolay ad ← Native) |
|---|---|---|---|---|
| M1 | Light/Darkness seçimi ve koşullu diyalog rotası (1.6, `mekanik-01.md:103`) | görev durum makinesi + kalıcı seçim | `examples/alex/features/story.uw` (iki seçimli dallanan sahne, `step`); `features/friend.uw` (koşullu diyalog satırı) | `quest.start` ← `start_quest`, `quest.complete` ← `complete_quest`, `quest.fail` ← `fail_quest`, `quest.slot` ← `quest_set_slot`, `quest.active` ← `check_quest_active` |
| M2 | Zırhçı Alix: 25 Nomad Armor toplama (2.4, `mekanik-02.md:62`) | sayım eşiği + görev ödülü | yok | `item.kind_count` ← `store_item_kind_count`, `troop.remove_item` ← `troop_remove_item`, `troop.add_item` ← `troop_add_item`, `troop.add_gold` ← `troop_add_gold` |
| M3 | Görevlerle açılan yoldaş kazanımı + ilişki (5.1 `mekanik-05.md:5`, 5.3 `mekanik-05.md:43`) | yoldaş, ilişki eşiği | `features/friend.uw` (ilişki > 10 diyalog), `features/guards.uw` (partiye asker katma) | `troop.join` ← `troop_join`, `party.add_members` ← `party_add_members`, `troop.slot` ← `troop_set_slot`/`troop_get_slot` |
| M4 | Kristalle birleştirme ve geri ayırma (6.1, `mekanik-06.md:5`) | artefakt/kristal yükseltme, geri alma | yok | `troop.inventory_slot_modifier` ← `troop_set_inventory_slot_modifier`/`troop_get_inventory_slot_modifier`, `troop.inventory_slot` ← `troop_set_inventory_slot`, `item.kind_count`, `troop.remove_item` |
| M5 | Lordlar, kral ve krallık savaşlarıyla hikâye etkileşimi (7.5, `mekanik-07.md:80`) | krallık simülasyonu, Native'e dokunma | yok | `faction.slot` ← `faction_set_slot`, `party.faction` ← `party_set_faction`, `faction.of_party` ← `store_faction_of_party`, `game.relation` ← `store_relation`/`set_relation`; Native betiği `diplomacy_start_war_between_kingdoms` (`call.script` ← `call_script`) |
| M6 | Mağaradaki sahneli boss odası (9.3, `mekanik-09.md:42`) | zindan, boss, sahneye geçiş | `features/tree.uw` (sahne nesnesi + `destroy` olayı), `features/killfeed.uw` (öldürme olayı) — yakın, boss yok | `mission.jump` ← `set_jump_mission`, `scene.jump` ← `jump_to_scene`, `screen.mission` ← `change_screen_mission`, `agent.hit_points` ← `agent_set_hit_points`/`store_agent_hit_points`, `mission.finish` ← `finish_mission` |
| M7 | HUD, Battle Cry ve durum göstergeleri (10.4, `mekanik-10.md:59`) + Secret Scroll ile beceri açılımı (10.10, `mekanik-10.md:173`) | HUD + gelişim | `features/stamina.uw` (çubuk), `features/sheet.uw` (sunum ekranı) | `presentation.start` ← `start_presentation`, `ui.text` ← `create_text_overlay`, `troop.raise_skill` ← `troop_raise_skill`, `troop.raise_attribute` ← `troop_raise_attribute`, `troop.add_xp` ← `add_xp_to_troop` |
| M8 | Zindanda gizli durum (Hidden/Attention/Exposed/Alert) ve 1,5× EXP (3.2, `mekanik-03.md:25`) | gizlilik durum makinesi | `features/stealth.uw` (eğilme + görüş + uyarı; dört durum yok) | `agent.crouch_mode` ← `agent_get_crouch_mode`/`agent_set_crouch_mode`, `agent.is_in_line_of_sight` ← `agent_is_in_line_of_sight`, `game.distance_between_positions` ← `get_distance_between_positions`, `party.add_xp_as_reward` ← `add_xp_as_reward` |
| M9 | Açılışta Zendar tavernası ve kâbus anlatısı (8.1, `mekanik-08.md:5`) | sinematik | `features/cinema.uw` (kamera yükselip kayar, başlık) | `mission.cam_set_mode` ← `mission_cam_set_mode`, `mission.cam_animate_to_position` ← `mission_cam_animate_to_position`, `mission.cam_set_position` ← `mission_cam_set_position`, `mission.start_conversation` ← `start_mission_conversation` |
| M10 | Sprint, enerji göstergesi ve enerji vuruşu (4.2, `mekanik-04.md:24`) | tuş + kaynak + hız | `features/sprint.uw` + `features/stamina.uw` | `agent.speed_modifier` ← `agent_set_speed_modifier`, `key.clicked` ← `key_clicked`, `game.key_clicked` ← `game_key_clicked` |

Not: bugünkü UW dosyaları sahibinin `examples/alex/` klasöründedir; S2 onları yalnız okur, değiştirmez.

## Envanter (113 mekanik)

Sütunlar: **#** rapordaki numara · **Mekanik** rapor başlığı · **Yer** `dosya:satır` (rapor klasörüne göre) ·
**Güven** raporun güven derecesi · **v1 yapısı** S1'de: kullanılan DIL_V1 yapıları (§ numarasıyla) · **Sonuç** S1'de:
tam / kısmen (neden, durak) / motor sınırı (kit kanıtı) / doğrulanmadı.

### 1. Ana hikâye, görev zinciri, seçimler ve sonlar

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 1.1 | Sürüm kimliği ve hikâye kapsamı | `mekanik-01.md:5` | Yüksek |  |  |
| 1.2 | Başlangıç, Zendar ve Nehir Korsanları görevi | `mekanik-01.md:23` | Yüksek |  |  |
| 1.3 | Dark Pilgrims, Dark Hunters ve Dark Knights avı | `mekanik-01.md:43` | Orta-yüksek |  |  |
| 1.4 | Beş ipucu, Star Horn, gem’ler ve Mirror of Truth | `mekanik-01.md:63` | Orta |  |  |
| 1.5 | Ulusal turnuva, Rolf’un kurtarışı ve deniz yolculuğu | `mekanik-01.md:83` | Orta |  |  |
| 1.6 | Light/Darkness seçimi ve koşullu diyalog rotası | `mekanik-01.md:103` | Orta |  |  |
| 1.7 | Light rotası ve Chapter I finali: Zendar kuşatması | `mekanik-01.md:123` | Orta-yüksek |  |  |
| 1.8 | Darkness rotası sonrası durum ve sonun belirsizliği | `mekanik-01.md:144` | Orta-düşük |  |  |
| 1.9 | Gizli scroll bulmacası ve küçük arayüz/etkileşim ayrıntıları | `mekanik-01.md:163` | Orta |  |  |

### 2. Yan görevler, dal görevleri, ipuçları ve gizli keşif

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 2.1 | Yan görev zincirlerinin konuşma/ana görev aşamalarına bağlı olması ve diyalogdan çıkmama uyarısı | `mekanik-02.md:5` | Orta-yüksek |  |  |
| 2.2 | Eğitmen Guy: hikâye, eğitim, öznitelik seçimi ve dördüncü ipucu | `mekanik-02.md:24` | Yüksek |  |  |
| 2.3 | Robin the Fat: Fire Spar arayışı ve silah ödülü | `mekanik-02.md:43` | Yüksek |  |  |
| 2.4 | Zırhçı Alix: 25 Nomad Armor toplama | `mekanik-02.md:62` | Yüksek |  |  |
| 2.5 | Kelavis'in Zendar yakınındaki haydut sığınağı görevi | `mekanik-02.md:80` | Orta-yüksek |  |  |
| 2.6 | Suker'in Dranton borcunu tahsil etme görevi | `mekanik-02.md:98` | Yüksek |  |  |
| 2.7 | Shoey'nin 9-6-2 bilmecesi | `mekanik-02.md:117` | Orta |  |  |
| 2.8 | Shoey'nin kayıp 12 portresi ve Zendar gizli sandığı | `mekanik-02.md:135` | Yüksek |  |  |
| 2.9 | Beş ipucu, Mirror of Truth ve Derchios kalesindeki gizli parşömen | `mekanik-02.md:154` | Yüksek |  |  |
| 2.10 | Horse Market: Black Khergit avı, at yarışları ve ikinci ipucu | `mekanik-02.md:174` | Orta |  |  |
| 2.11 | Tavernede içki ısmarlamayla açılan yıldız borusu/ilk mücevher mağara kolu | `mekanik-02.md:194` | Yüksek |  |  |
| 2.12 | Star Horn ipucuyla gece kampında ikinci mücevher arama | `mekanik-02.md:214` | Orta-yüksek |  |  |
| 2.13 | Demir kalkan, nehir tanrıçası ve Shield of Fate | `mekanik-02.md:233` | Orta-yüksek |  |  |
| 2.14 | Kayıp şövalye üzerinden isteğe bağlı zindan ve sandık keşfi | `mekanik-02.md:252` | Orta |  |  |
| 2.15 | Deniz aşırı ada, korsan sığınağı ve Mirror of Truth | `mekanik-02.md:267` | Yüksek |  |  |
| 2.16 | Köy elder'ından Calradia Ansiklopedisi ciltleri | `mekanik-02.md:286` | Yüksek |  |  |
| 2.17 | Marnid'e pack horse verme: kamp envanter sandığı | `mekanik-02.md:304` | Orta-yüksek |  |  |
| 2.18 | Yalnız Kılıç Ustası (Lonely Swordsman) rastlantısal düelloları | `mekanik-02.md:322` | Orta |  |  |
| 2.19 | Payne'in at yarışları | `mekanik-02.md:341` | Düşük-orta |  |  |
| 2.20 | Bölüm I sonrası Dark Avengers ödül avı (isteğe bağlı devam içeriği) | `mekanik-02.md:359` | Orta-düşük |  |  |
| 2.21 | Kaynaklar arası çözülemeyen ipucu 3 çelişkisi | `mekanik-02.md:378` | Yüksek |  |  |

### 3. Gizlilik ve sızma

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 3.1 | Harita üzerinde parti gizliliği / sızma modu | `mekanik-03.md:5` | Orta |  |  |
| 3.2 | Zindanlarda gizli durum ve öldürme başına EXP bonusu | `mekanik-03.md:25` | Yüksek |  |  |
| 3.3 | Zindanlarda görünmeden saldırı / arkadan saldırı (backstab) | `mekanik-03.md:41` | Orta |  |  |
| 3.4 | Praven hapishanesinden Melva’yı kurtarma: Rolf ile gizli kaçış | `mekanik-03.md:61` | Yüksek (adımlar) / orta (sürüm) |  |  |

### 4. Savaş mekanikleri, kahraman yetenekleri ve yavaş çekim

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 4.1 | v1.040'ta standart gerçek zamanlı yakın dövüş ve arena düelloları | `mekanik-04.md:5` | Orta-yüksek |  |  |
| 4.2 | Sprint, enerji göstergesi ve enerji vuruşu | `mekanik-04.md:24` | Yüksek |  |  |
| 4.3 | Kahramanlara ve düşmanlara özgü özel savaş becerileri | `mekanik-04.md:39` | Yüksek |  |  |
| 4.4 | Özel okçu hamleleri, kritik vuruş ve antrenman sınırı | `mekanik-04.md:59` | Yüksek |  |  |
| 4.5 | Karanlık Kuvvetler kentinde mahkûm kurtarırken saldırma ve hapishane görevi | `mekanik-04.md:78` | Yüksek |  |  |
| 4.6 | Gizlilik, tuzak ve yeraltı savaş akışı | `mekanik-04.md:97` | Yüksek |  |  |
| 4.7 | Düello, turnuva ve boss karşılaşmaları | `mekanik-04.md:116` | Orta |  |  |
| 4.8 | Savaş öncesi silah seçimi, komuta ve savaş sonuç akışı | `mekanik-04.md:135` | Orta-yüksek |  |  |
| 4.9 | Yavaş çekim, zayıf nokta ve F ile execution: yalnızca Chapter II/Specials varyantı | `mekanik-04.md:154` | Yüksek |  |  |

### 5. Yoldaşlar ve companion sistemi

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 5.1 | Görevlerle açılan yoldaş kazanımı | `mekanik-05.md:5` | Yüksek |  |  |
| 5.2 | Yoldaş rolleri, beceriler ve oyuncuya sağladıkları | `mekanik-05.md:24` | Orta-yüksek |  |  |
| 5.3 | İlişki/loyalty ve özel beceri öğretimi | `mekanik-05.md:43` | Orta-yüksek |  |  |
| 5.4 | Marnid’in kişisel istek/ekstra envanter etkileşimi | `mekanik-05.md:62` | Orta-yüksek |  |  |
| 5.5 | Yoldaş sağlığı ve ilişkiyi etkileyen tavern/camp ayrıntıları | `mekanik-05.md:80` | Orta |  |  |
| 5.6 | Bağımsız/otonom yoldaş partisi, geri dönüş ve iaşe | `mekanik-05.md:99` | Yüksek |  |  |
| 5.7 | Savaş ekibi ve yoldaşların taktik rolü | `mekanik-05.md:119` | Orta |  |  |
| 5.8 | İyilik/kötülük seçiminde yoldaşların ayrılması ve hikâyeye dönüşmesi | `mekanik-05.md:138` | Orta |  |  |
| 5.9 | Parti kapasitesi, ekipman ve yan birlik ilerlemesi | `mekanik-05.md:157` | Orta |  |  |

### 6. Silahlar, zırhlar, artefaktlar ve özel etkiler

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 6.1 | Ekipman kristalle birleştirme ve geri ayırma (v1.040) | `mekanik-06.md:5` | Yüksek |  |  |
| 6.2 | Rastgele özel silahlar ve istatistik etkileri | `mekanik-06.md:21` | Orta-yüksek |  |  |
| 6.3 | Kristal/özel ganimet ve düşüş koşulu | `mekanik-06.md:41` | Orta |  |  |
| 6.4 | Zendar erken görev ekipmanı: 25 göçebe zırhı ve Fire Spar | `mekanik-06.md:60` | Yüksek |  |  |
| 6.5 | Artefakt ve benzersiz silahların görevle edinimi | `mekanik-06.md:80` | Orta-yüksek |  |  |
| 6.6 | Artefakt kristalleri: yetenek, beceri ve stratejik bonuslar | `mekanik-06.md:99` | Orta |  |  |
| 6.7 | Özel mücevherler: Ward of Earth, Guidance of Sky ve Sea's Grace | `mekanik-06.md:119` | Orta-yüksek |  |  |
| 6.8 | Zindan ganimeti, zırh ve dungeon tekrarı | `mekanik-06.md:139` | Orta |  |  |
| 6.9 | Turnuva, Damascus zırh takımı ve son oyun ödülleri | `mekanik-06.md:159` | Orta |  |  |
| 6.10 | Özel kalkan ve at zırhı/at ekipmanı | `mekanik-06.md:179` | Düşük-orta |  |  |

### 7. Harita, krallıklar, fraksiyonlar ve kampanya simülasyonu

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 7.1 | Özel ve sıkıştırılmış kampanya haritası | `mekanik-07.md:5` | Orta-yüksek |  |  |
| 7.2 | Beş krallık, tanıdık fraksiyonlar ve karanlık fraksiyonun yükselişi | `mekanik-07.md:23` | Orta |  |  |
| 7.3 | Kampanya omurgası: ana görevler, av hedefleri ve ilerleme kapıları | `mekanik-07.md:42` | Yüksek |  |  |
| 7.4 | İyi/kötü rota ve Zendar kuşatmasının kampanya dönüm noktası olması | `mekanik-07.md:61` | Orta-yüksek |  |  |
| 7.5 | Lordlar, kral ve krallık savaşlarıyla hikâye etkileşimi | `mekanik-07.md:80` | Orta |  |  |
| 7.6 | Savaş, esir lord ve teslimiyet diyaloglarının koşulları | `mekanik-07.md:99` | Yüksek |  |  |
| 7.7 | Şehir, kale ve köylerin hikâye kullanım biçimleri | `mekanik-07.md:118` | Orta-yüksek |  |  |
| 7.8 | Dolaşan düşman orduları ve kampanya AI’sine yönelik müdahaleler | `mekanik-07.md:137` | Orta-yüksek |  |  |
| 7.9 | Partiden ayrı NPC birlikleri, yerleşimlere dönüş ve kralın ordusu | `mekanik-07.md:157` | Yüksek |  |  |
| 7.10 | Kendi krallığını kurma ve Native diplomasi beklentilerindeki belirsizlik | `mekanik-07.md:177` | Düşük-orta |  |  |
| 7.11 | Sürüm uyumluluğu ve sürüm ayrımı | `mekanik-07.md:195` | Yüksek |  |  |

### 8. Sahneler, sinematikler, etkileşimli prop’lar ve görev akışları

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 8.1 | Açılışta Zendar tavernası ve kâbus anlatısı | `mekanik-08.md:5` | Orta |  |  |
| 8.2 | Görev işaretli köyde gizli hazine mağarası ve ilk mücevher | `mekanik-08.md:23` | Yüksek |  |  |
| 8.3 | Kayıp Şövalye ve göl sahnesinden ayrı dungeon girişine ulaşma | `mekanik-08.md:44` | Orta |  |  |
| 8.4 | Beş ipucu ve Mirror of Truth ile gizli Secret Scroll bulmacası | `mekanik-08.md:63` | Yüksek |  |  |
| 8.5 | Zendar köprüsünde kalkanla tetiklenen gizli karşılaşma | `mekanik-08.md:83` | Düşük-orta |  |  |
| 8.6 | Sahne içi konuşmalar ve görev akışının dallanması | `mekanik-08.md:101` | Orta-yüksek |  |  |
| 8.7 | Zendar kuşatma savunması: hikâye tetiklemeli görev sahnesi | `mekanik-08.md:121` | Orta |  |  |
| 8.8 | Özel hazineler ve chest/prop tekrar kullanımı | `mekanik-08.md:140` | Orta-düşük |  |  |

### 9. Fantastik düşmanlar, zindanlar, boss ve karşılaşmalar

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 9.1 | Sürüm ve fantastik zindan özelliklerinin doğrulanmış sınırı | `mekanik-09.md:5` | Yüksek |  |  |
| 9.2 | İlk mücevher mağarasına giriş ve görev zinciri | `mekanik-09.md:23` | Orta-yüksek |  |  |
| 9.3 | Mağaradaki sahneli boss odası: özel düşmanlar, ışık/ateş nesneleri ve mücevher | `mekanik-09.md:42` | Orta-yüksek |  |  |
| 9.4 | Troll/cave beast çeşitleri ve ölümsüz düşmanlar | `mekanik-09.md:61` | Orta |  |  |
| 9.5 | Gizlilik, görünmezken saldırı ve deneyim bonusu | `mekanik-09.md:80` | Yüksek |  |  |
| 9.6 | Ek/gizli zindan ve zindan keşfi yapısı | `mekanik-09.md:99` | Orta |  |  |
| 9.7 | Karanlık düşman birliklerinin ilerleyen karşılaşma zinciri | `mekanik-09.md:118` | Orta-yüksek |  |  |
| 9.8 | Inquisitor/Hel ve özel boss saldırıları | `mekanik-09.md:138` | Orta |  |  |
| 9.9 | Diğer özel karşılaşmalar: Black Khergits, Nabaer ve Chapter I sonundaki karanlık kuvvetler | `mekanik-09.md:158` | Orta-yüksek |  |  |
| 9.10 | Kayıt, varyant ve karşılaşma belirsizlikleri | `mekanik-09.md:178` | Yüksek |  |  |

### 10. Arayüz/HUD, karakter gelişimi, progression yolları ve ödüller

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 10.1 | Karakter yaratımı: soru-cevap ve başlangıç istatistikleri | `mekanik-10.md:5` | Orta-yüksek |  |  |
| 10.2 | Beceri tavanları ve ekipmanla güçlenme | `mekanik-10.md:23` | Orta-yüksek |  |  |
| 10.3 | Eşya kristali, dövme ve geri alma | `mekanik-10.md:42` | Yüksek |  |  |
| 10.4 | HUD, Battle Cry (savaş narası) ve durum göstergeleri | `mekanik-10.md:59` | Orta-yüksek |  |  |
| 10.5 | Mod ayarları, kısayollar ve harita hareketi durumu | `mekanik-10.md:76` | Yüksek |  |  |
| 10.6 | Taktik puanları ve harita taktikleri | `mekanik-10.md:95` | Orta |  |  |
| 10.7 | Yoldaş gelişimi, ilişki ve partiye özel ilerleme | `mekanik-10.md:114` | Orta-yüksek |  |  |
| 10.8 | Ana görev eşikleri, ödüller ve Chapter I sonu | `mekanik-10.md:133` | Orta-yüksek |  |  |
| 10.9 | Yan görev ödülleri, turnuvalar ve kilitli etkinlikler | `mekanik-10.md:153` | Orta |  |  |
| 10.10 | Clue zinciri, Secret Scroll ve özel beceri açılımı | `mekanik-10.md:173` | Yüksek |  |  |
| 10.11 | Işık/Karanlık rota dalları ve rota kilitli training | `mekanik-10.md:193` | Orta-yüksek |  |  |

### 11. Kapsam, sürüm sınırı ve ek mekanikler

| # | Mekanik (rapor başlığı) | Yer | Güven | v1 yapısı | Sonuç |
|---|---|---|---|---|---|
| 11.1 | Sürüm kimliği ve varyant sınırı | `mekanik-11.md:5` | Yüksek |  |  |
| 11.2 | Öykü-yan görev dalları, ipucu zinciri ve gizli parşömen | `mekanik-11.md:25` | Yüksek |  |  |
| 11.3 | Özel beceriler, enerji ve savaş içi beceri kullanımı | `mekanik-11.md:45` | Orta-yüksek |  |  |
| 11.4 | Dünya haritasında gizlenme, hızlı yürüyüş ve taktik hamleler | `mekanik-11.md:61` | Orta-yüksek |  |  |
| 11.5 | Kristalle silah/zırh güçlendirme ve tersine çevirme | `mekanik-11.md:81` | Yüksek |  |  |
| 11.6 | Yoldaş/asker yönetimi, otomatik ganimet ve satış | `mekanik-11.md:99` | Yüksek |  |  |
| 11.7 | Küçük arayüz ve savaş/ekonomi kolaylıkları | `mekanik-11.md:120` | Yüksek |  |  |
| 11.8 | Mahkûm saklama, kaçma ve görev ekonomisi | `mekanik-11.md:140` | Yüksek |  |  |
| 11.9 | Görev sahneleri, tuzaklar, at pazarı ve turnuva etkileşimleri | `mekanik-11.md:159` | Orta |  |  |
| 11.10 | Dünya, birlikler, özel eşyalar ve görsel/işitsel sunum | `mekanik-11.md:181` | Orta |  |  |
| 11.11 | Chapter II, Specials ve Halloween varyantlarında kalan benzer görünümlü mekanikler | `mekanik-11.md:202` | Yüksek |  |  |
