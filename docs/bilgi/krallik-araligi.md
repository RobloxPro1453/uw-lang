# Krallık / merkez / lord aralıkları (`*_begin` / `*_end`)

ROADMAP E12 araştırması. Etiketler: **[KİT]** = `Module_system 1.171/` okundu, **[DERLEM]** = `warband-opensource-mods/mods/` okundu. Oyun deneyi yapılmadı; motor davranışı hakkındaki her şey **kanıtsız** sayılır (bkz. §5).

## 1. Aralıklar nedir

Native, kayıtları tablonun içindeki **sırayla** gruplar: aralık = iki kaydın sıra numarası (`"fac_kingdom_1"` gibi ad referansı, derleyici sayıya çevirir). Kod `try_for_range, ":k", kingdoms_begin, kingdoms_end` ile gezer; bitiş **dahil değildir**. Bitiş çoğu zaman tablonun sonundaki **bekçi kaydıdır** (`kingdoms_end`, `heroes_end`).

Tüm tanımlar `module_constants.py` [KİT]. Kullanım sayıları: `module_scripts.py` + `module_game_menus.py` + `module_dialogs.py` + `module_simple_triggers.py`/`module_triggers.py` içinde `<ad>_begin` ve `<ad>_end` geçişlerinin toplamı (grep -o, `begin+end` birlikte; kaba büyüklüktür).

| Aralık | Tablo | Tanım (module_constants.py) | Toplam kullanım (betik/menü/diyalog/tetik) |
|---|---|---|---|
| `kingdoms_begin..end` | faction | `fac_player_supporters_faction` .. `fac_kingdoms_end` (:1366-1367) | 333 (196/30/55/52) |
| `npc_kingdoms_begin..end` | faction | `fac_kingdom_1` .. `kingdoms_end` (:1369-1370) | 58 (40/10/2/6) |
| `towns_begin..end` | party | `p_town_1` .. `castles_begin` (:1552,1556) | 261 (176/31/40/14) |
| `castles_begin..end` | party | `p_castle_1` .. `villages_begin` (:1553,1557) | 45 (31/2/2/10) |
| `villages_begin..end` | party | `p_village_1` .. `p_salt_mine` (:1554,1558) | 228 (185/11/14/18) |
| `walled_centers_*` | party | `towns_begin` .. `castles_end` (:1560-1561) | 281 |
| `centers_begin..end` | party | `towns_begin` .. `villages_end` (:1563-1564) | 453 (269/21/115/48) |
| `spawn_points_*` | party | `p_zendar` .. `p_spawn_points_end` (:1572-1573) | küçük |
| `kingdom_ladies_*` | troop | `trp_knight_1_1_wife` .. `trp_heroes_end` (:1375-1376) | 114 |
| `pretenders_*` | troop | `trp_kingdom_1_pretender` .. `kingdom_ladies_begin` (:1380-1381); **ikinci tanım** :1411-1412 `.. active_npcs_end` | 84 |
| `lords_*` | troop | `trp_knight_1_1` .. `pretenders_begin` (:1383-1384) | 39 (25/2/10/2) |
| `kings_*` | troop | `trp_kingdom_1_lord` .. `lords_begin` (:1386-1387) | 14 |
| `companions_*` | troop | `trp_npc1` .. `kings_begin` (:1389-1390) | 146 (58/8/70/10) |
| `active_npcs_*` | troop | `trp_npc1` .. `kingdom_ladies_begin` (:1392-1393) | 467 (243/50/125/49) |
| `heroes_*` | troop | `active_npcs_begin` .. `kingdom_ladies_end` (:1400-1401) | 44 |
| `bandits_*`, `soldiers_*` | troop | `trp_bandit`.. (:1372), `trp_farmer`.. (:1403) | 4 / 12 |

Diğer aralıklar aynı kalıp, başka tablolarda: `tutorial_fighters_*` (:1332), `surnames_*`/`names_*` (string, :1354-1361), `tavern_minstrels_*` (:1415), `kingdom_party_types_*` (:570). Bunlar kayıt değil **slot dizisi** aralığı olanlardan ayrı tutulmalı: `slot_*_begin/_end` (:208, :474, :953…) slot numarasıdır, kayıt sırası değil.

Önemli: troop sıralaması **zincirdir** (`companions_end = kings_begin`, `kings_end = lords_begin`, `lords_end = pretenders_begin` …). Bir lord eklemek zincirin ortasına kayıt sokar; bitişik komşu aralıkların hepsi kayar. [KİT :1383-1393]

## 2. `game_start` ve başlatma: yeni üyenin kaçırdıkları

`script_game_start` (`module_scripts.py:31`) aralıkları şöyle kullanır [KİT]:
- :72-76 `kingdoms_begin..end`: her krallığa `slot_faction_last_feast_start_time` rastgele atanır.
- :215-217 aynı aralık: `slot_faction_marshall = -1`.
- :234-239 `towns_*`: turnuva günü; :226-229 `centers_*` × `trade_goods`: fiyat slotları (`slot_town_trade_good_prices_begin + ofset`).
- :248-278 `castles_*` × `villages_*` × `towns_*`: köy-kale/kasaba bağları (yakınlık). :282-378 town/castle/village başına **`":offset" = merkez - *_begin`** ile diziye yazma: ofset, aralığın ilk üyesine göre hesaplanır.
- :399-405 `npc_kingdoms_*`: bayrak (banner) ataması; :410-448 `active_npcs_*`: lord bayrakları, `khergit`/`sarranid` sabit sayılarla (`khergit_banners_begin_offset`) — **yeni krallık için elle kodlanmış bayrak aralığı yok**, "diğer" sınıfına düşer.

Yeni üye için kaçan: (1) başlangıç slotları (`slot_faction_*`, `slot_town_*`, `slot_troop_*`) yalnız `game_start` içinde döngüyle yazılır; kayıt aralığın dışındaysa **hiç yazılmaz** ve oyun varsayılan 0 ile çalışır; (2) diplomasi ilişkileri `module_factions.py`'daki ilişki listesinden gelir (kayıt başına), eski krallıkların listesine yeni krallık eklenmediyse ilişki 0'dır (tarafsız) — mod 04 satır 324-334 bunu elle genişletiyor [DERLEM]; (3) lordun krallığa bağlanması `troops` kaydındaki `fac_*` ve `slot_troop_occupation`'dan; hepsi başlatıcıda taranır (`active_npcs_*`, :45-47 `try_for_range 0, kingdom_ladies_end`).

## 3. Açık kaynak modlar nasıl yapıyor [DERLEM]

Bulgu: **17 modun hepsinde yöntem aynı: bekçi kaydı yerinde kalır, yeni kayıtlar onun HEMEN ÖNCESİNE eklenir; sabit (`kingdoms_end`) hiç taşınmaz.** Bekçiyi ileri taşıyan ya da ayrı gizli liste kuran mod bulunmadı.

- `01-anno-domini-1257/module_factions.py:597` `kingdom_32` (Venedik) ... `:845` `("kingdoms_end", ...)`: ~32 krallık, bekçi sonda. `ID_factions.py:73` `fac_kingdoms_end = 72`.
- `03-tainted-paths/src/module_factions.py:170-174` `kingdom_66`, `kingdom_67`, ardından `kingdoms_end` (67 krallık, `module_constants.py:1356-1357` aynı iki satır).
- `04-medieval-conquests/src/module_factions.py:168` yorum: "Search for this line `("kingdoms_end",...)` and place these lines above it" (kurulum talimatı), bekçi `:310`. `module_constants.py:1585` `lords_end = "trp_knight_1_1_wife"` — burada **lord sınırı elle değiştirilmiş** (eskisi `pretenders_begin` idi, yorumda "Kaos Backup": `:1580-1585`); yani lordlar ve iddiacılar bu modda tek aralıkta toplanmış, bekçi `trp_knight_1_1_wife` (`module_troops.py:3992`).
- `06-the-last-days/ModuleSystem/module_constants.py:1302-1304` `kingdoms_begin = fac_gondor` (başlangıç da kaydırılmış: oyuncu fraksiyonları krallık sayılmıyor), `:1355-1356` `centers_begin = p_town_minas_tirith`, `centers_end = p_centers_end` — **kendi bekçi kaydı** (`p_centers_end`), kasaba/kale/köy ayrımı yok; `:2592-2596` ikinci kez tanımlı.
- `07, 08, 09, 11, 12, 13, 14` (Brytenwalda, Money&Honour, Between Empires, Diplado, Beggars Diplomacy, Catplomacy, Dickplomacy): `kingdoms_end` bekçisi `module_factions.py`'da son satırda (örn. `08:80`, `09:108`, `11:58`, `12:59`), sabitler Native ile birebir.
- `05`, `10`, `15`, `16`: bu aralıklara dokunmuyor ya da farklı dizin düzeni (grep sonuç vermedi; `15`'te `Module_system 1.134/` yol adı boşluklu).
- Hiçbir modda `_end` sabiti sayıya çevrilip bir "gizli liste" slotuna kopyalanmış görülmedi. [DERLEM, grep ile]

Yorum: modcular **aday (c)'nin bir türünü** yapıyor: ekle + bekçi sonda kalsın. Sürekli (contiguous) kalır, çünkü ekleme bekçiden önce yapılır.

## 4. Üç aday ve risk (ROADMAP E12)

| Aday | Ne | Kayıtlı oyun riski | Native kod riski |
|---|---|---|---|
| (a) `_end` bekçisini kaydır | Yeni kayıtlar bekçinin ARDINA, sabit yeniden tanımlanır | **Yüksek**: kayıt sırası kayar, sıra numarasıyla saklı faction/party/troop ve slot indeksleri bozulur | Bekçi sonrası kayıtlar (`kingdoms_end` ardındaki `outlaws`, `deserters` …) aralığa girer: hayalet krallıklar |
| (b) Yeni gizli liste | Aralığa dokunma; yeni üyeler ayrı UW listesinde, kendi döngümüz | Düşük (yeni kayıt sonda) | **Native'in AI/ekonomisi yeni üyeyi görmez**: modcu gözetim kodu kendi yazmalı, `is_between` ile Native testleri yeni üyede yanlış döner |
| (c) Ekle + aralığı bitişik tut | Yeni kayıt bekçinin HEMEN ÖNCESİNE; sabitler değişmez (bekçi hep sonda) | Orta: sıra numarası kayar (yeni oyun gerek), ama aralık bozulmaz; eski kayıt `migrate` ister | Native tüm üyeleri görür; **`game_start` yeni üyeye başlatma yapar** (§2) |

Öneri: **(c)**, derleyici desteğiyle: modcu `new faction.x` der, derleyici kaydı kendiliğinden ilgili bekçinin önüne koyar ve `*_end` bekçisini son sırada tutar (modların 17/17'sinin elle yaptığı budur). (a) sıra kaymasını ve hayalet üye riskini getirir; (b) E12'nin amacı olan "Native AI/ekonomi görsün" şartını bozar. (b) yalnızca `const` ile modcunun **kendi** aralıklarında (boş taban, VISION) kullanılır.

Dikkat: troop zincirinde bir ara aralığın (lordlar) sonuna eklemek, **komşu aralıkların** sınırını kaydırır (§1 zincir). Bu yüzden sıra: (1) yeni lordlar `lords_end`'den önce, (2) `pretenders_*`, `kingdom_ladies_*` sabitleri zincirdeki yeni sıraya otomatik güncellenir (derleyici sabiti hesaplar, elle sayı yazılmaz). Mod 04 tam bunu elle yapmış (`:1585`).

## 5. Asgari oyun deneyi (kanıt)

Aday (c) şu deneyle kanıtlanır; bozarsa (b)'ye düşülür (ROADMAP satır 774):
1. Native'e 1 yeni krallık (`kingdom_7`) ve ona bağlı 1 kale, 1 köy, 1 lord ekle, hepsi bekçilerin hemen önüne.
2. **Yeni oyun** başlat; ilk 5 gün hızlandır. Beklenen: hata yok; krallık listesinde yeni krallık; `slot_faction_last_feast_start_time` ve `slot_faction_marshall` atanmış (debug `faction_get_slot` ile).
3. Kaydet → çık → yükle. Beklenen: ayni kayıt çalışır.
4. 30 gün hızlandır: yeni krallığın lordu parti kuruyor mu, yeni köy üretim yapıyor mu (ekonomi), diplomasi ekranında göründü mü.
5. **Eski kayıt** (Native sürümüyle alınmış) yükle: beklenen **bozulur ya da hata verir** → bu `migrate` ihtiyacını kanıtlar (S1). Bu adım başarısızlık beklenerek konur.

Kanıt yoksa bu belgedeki "(c) güvenlidir" yargısı **varsayımdır**; CHECKUP kuyruğuna girecek.
