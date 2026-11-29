# E2 / Koltuk 4 — Sıfırdan tam dönüşüm modcusu (`base: empty`)

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Mekanik kelime yok; motor kelimeleri kitten; sıfır tavan
> (1060 işlem, ~94 kanca, **27 tablo** — E1/04:4 sayımı; "28" doğrulanamadı); hem Native üstü hem sıfırdan dönüşüm.

Kanıt kısaltmaları: E1/04 = tablolar, E1/13 = derlem, E1/10 = savaş, E1/03 = olay, E1/05 = ezme, HW = `kit-meta/hardwired.toml`,
MS = `Module_system 1.171/`. [İDDİA] = denenmedi, [DENEY] = oyunda kanıtlanacak.

## 1. Tez

UW v1, boş tabanda **"veritabanı şeması + program"** gibi okunmalı: 27 tablonun her kaydı `like`'sız, gövdesi UW ifadesi olan
bir değerdir; kayıtlar birbirine türlü bağla bağlanır; programın geri kalanı bu kayıtların üstünde çalışan normal UW kodudur.
Benim bakışımdan en önemli 3 şey:
1. **Kayıt = UW değeri** (`new troop x { name = "…", faction = faction.y }`): alan adları ve türleri şemadan (`kit-meta/records`), `like` isteğe bağlı.
2. **Motorun konumsal kuralları derleyicinin işi:** hardwired sıra (HW: 61 kayıt), `*_begin/_end` aralıkları, eksik `game_*` dönüşleri.
3. **Derleme zamanı üretim:** derlemin kemiği Python'la toplu kayıt üretimidir (E1/13 N1, N4); UW'de üst düzey `for` bunu yapmalı.

## 2. Dil v1 önerisi

### 2.1 Kayıt tanımı (27 tablo, `like`'sız) — en önemli yapı
```
new troop ardan_recruit {
    name = "Ardan Recruit"          // plural_name yazılmazsa name + "s"  (şemada varsayılan kuralı)
    faction = faction.ardan         // ty="ref:factions": bağ denetimi, kayıt sırası serbest (ileri başvuru)
    flags = [tf.male]               // ty="flags:tf_": kit sabitleri, liste = bit OR
    level = 4                       // bits alanı 'attributes' içindeki parça (şema parts)
    items = [item.club, item.tunic] // ty="list:ref:items"
    upgrade_1 = troop.ardan_spearman
}
new troop veteran like troop.ardan_spearman { level = 16 }   // like = başka bir kaydın (kit ya da MOD kaydı) kopyası
```
- **Anlam:** derleyici şema alan sırasıyla Python tuple'ı yazar; yazılmayan alan = şemanın `default` değeri. Bugün şemada
  varsayılan yok (troops.toml yalnız `name/ty/source`) → **şemaya `default` sütunu eklenmeli**, değer kitten (MS
  `header_*.py`/ilk kayıt) okunur, uydurulmaz. Gövde ham metin değil (bugün LM:1320-1326 ham), UW ifadesi: sabit, `const`,
  aritmetik, `"{…}"` (derleme zamanında çözülebiliyorsa).
- **`raw` alanlar tiplenmeli** (E1/04 :46): factions 6/7, scenes 10/11, triggers/scripts hepsi raw. Önce boş-dünya için
  zorunlu olanlar: faction `relations` (`relations = { faction.bandits: -1.0 }`), scene `terrain_code`, party `initial_coordinates` (konum demeti).
- **P0:** tek genel kural 27 tabloyu kapsar; tabloya özel Rust kodu yok (şema okunur). **Turnusol:** derleyici yazarı "Ardan"ı
  hiç duymasa da "şemalı kayıt literal'i" yapısı olur — evet.
- **Gövdedeki kayıt dışı yapılar** (menü, diyalog, betik, tetik, sunum, görev şablonu: E1/04 OWN_WORD 7 tablo) kendi
  yapılarıyla kalır (`menu`, `talk`, `fn`, `every`, `screen`, aşağıda `mission_template`), ama hepsi aynı kimlik/sıra
  modeline (`slots.lock [new_<table>]`) girer.

### 2.2 Hardwired sıra: modcu ad verir, derleyici yer
HW'de 61 kayıt (troops 4, items 17, skills 22, factions 3, parties 3, party_templates 4, strings 4, mission_templates 2,
menus 1, animations 1). `base: empty` = bu 61 yer **derleyicinin gizli yer tutucusudur**; modcu aynı kit adıyla tanımlarsa
yerine geçer:
```
new troop player { name = "Wanderer", flags = [tf.hero] }   // HW pos 0 (trp_player) — yeri derleyici sabitler
new party main_party { name = "Your party" }                 // HW p_main_party
```
- **Anlam:** derleyici HW'yi okur (bugün kod okumuyor: E1/04 :59 "KULLANIM YOK"), bu adları yerine koyar, kalanı ekler.
  Modcu tanımlamazsa yer tutucunun alanları kitin aynı kaydından alınır. HW'de olup tanımsız kalan her kayıt için uyarı
  değil, bilgi satırı ("motor bunu sırayla okur; senin için Native'inkini koydum").
- **P0/turnusol:** genel "konumsal tablo kuralı"; sayılar HW'den. Belirsiz sınırlar (items 17 mi 125 mi, HW :50-57) [DENEY].

### 2.3 Adlı küme (`group`) — `*_begin/_end`'in yerine
```
group lords: troop                    // boş küme bildirimi
new troop lord_aldric in lords { … }  // üyelik kayıt tanımında
for l in lords { … }                  // try_for_range begin..end  ya da gizli id listesi
if t in lords { … }                   // is_between  ya da liste taraması
```
- **Anlam:** derleyici küme üyelerini ardışık yerleştirebiliyorsa aralık (`try_for_range`), kayıt uyumu yüzünden
  yerleştiremiyorsa (yeni sürümde ortaya üye eklendi, `slots.lock` sırayı kilitliyor) gizli id listesi üretir; modcu farkı görmez.
  Native tabanda kit aralıkları (`lords_begin` MS module_constants.py:1383) aynı yapıyla okunur: `group lords = troop.knight_1_1 .. troop.pretender_…`.
  E1/04 :60 hatası (yeni faction `fac_kingdoms_end` sonrasına düşer) Native tabanda `new faction x in kingdoms` ile çözülür.
- **P0:** E1/13 N19 (7+4 mod) ve N8'in boyut kaynağı. **Turnusol:** evet, küme her tabloya.

### 2.4 Modcunun ilişkileri = modcunun alanları (Native slotları değil)
Boş tabanda "şehir → lord", "kültür", "kimi sever" Native'in *betik* kuralıdır (`slot_town_lord`, `slot_faction_culture`,
`script_give_center_to_faction_aux` MS module_scripts.py:486): **motor bunları bilmez**. Bu yüzden:
```
var town.lord: troop            // modcunun alanı; Native'de olsaydı kit slotu (E1 slots.json) okunurdu
var faction.culture: faction
var troop.likes: table[troop]   // E1/13 N8: iki indeksli tablo; boyut kümeden/tablodan
```
- `var KIND.NAME: kind` (alan türü) bağ denetimi verir: `town.ardenna.lord = item.club` derleme hatası.
- **Kayıt anında başlangıç değeri:** `new town ardenna { name = "Ardenna", lord = troop.lord_aldric }` — kayıt gövdesinde
  şema alanı olmayan ad = modcunun `var` alanı, başlangıcı `game.start`'ta yazılır. Bu, VISION'ın "Native'in gizli adımları tek
  anlamlı satır" isteğini mekanik kelime eklemeden karşılar.
- **`auto` önerim:** ayrı kelime değil, **"yazmamak"**. Alan yazılmazsa motorun/şemanın varsayılanı; parti için kitin kendi
  AI sabiti açıkça yazılır (`ai_behavior = ai_bhvr.patrol_location`). Native'in lord AI'ı (`script_npc_decision…`) motor değil
  Native kodudur: boş tabanda yoktur. "Warband'ın düzeni yapsın" isteyen modcu Native'in sistemini **kütüphane olarak
  içe aktarır** (Yol haritası G: Native = UW projesi) — `import native.politics` gibi; derleyiciye kelime girmez.

### 2.5 Görev şablonu tanımı (bugün yaratma yolu YOK: E1/10 :35)
```
mission_template town_walk {
    type = mission.normal                     // ty kit sabiti (mt_ / mtf_ şemadan)
    flags = [mtf.arena_fight]
    entry 0 { flags = [mtef.scene_source, mtef.team_0], agent = [af.override_horse], count = 1 }
    entry 1 { flags = [mtef.visitor_source], count = 1, items = [item.tunic] }   // ≤8 eşya kitin sınırı
    on agent_spawn(a: agent) { … }            // bu şablona özel tetik = E1/10 N1 'MissionTarget::Named'
    every 2 seconds { … }
}
```
- **Anlam:** `module_mission_templates` kaydı; `entry N {}` kitin giriş tuple'ı (MS module_mission_templates.py:14-33), gövdedeki
  `on/every/while` bu şablonun tetik listesine, genel dağıtıcıya değil. Giriş numarası sahnenin giriş noktalarına karşı
  denetlenir (E1/10 N3: sahne dosyası okunabiliyorsa; yoksa [DENEY]).
- HW'deki `mst_town_default` / `mst_conversation_encounter` yerleri 2.2 kuralıyla dolar.
- **Turnusol:** "giriş/takım/tetik" kitin kendi yapısı; yapı genel.

### 2.6 `game_*` kancaları: boş tabanda TANIM, Native tabanda ekleme/ezme
```
on game.get_troop_wage(t: troop, p: party) { return t.level * 2 }       // dönüş kanalı hooks.toml'dan (reg0/trigger_result/s0)
on game.get_date_text(days) { return "Day {days}" }                      // metin dönüşü s0'a
```
- **Anlam:** `kit-meta/hooks.toml` 49 bölüm (E1/03 :26) dönüş kanalını zaten tutuyor; `return v` o kanala iner. Boş tabanda
  modcunun yazmadığı her `game_*` için derleyici **varsayılan gövde** üretir (Native'inkiyle aynı dönüş: ücret = Native
  formülü değil, kitin en basit geçerli değeri) [İDDİA: motor eksik betikte çöker mi? I1 deneyi]. Native tabanda dönüşlü kancaya
  `on` = eklemek anlamsız → hata: "bu kancanın bir cevabı var; `override game.get_troop_wage` yaz".
- **P0:** tek kural ~49 kancanın hepsi (bugün yalnız `game.start`, E1/03 :12).

### 2.7 Derleme zamanı: üst düzey `for`/`if` ve `const` tablolar (yeni anahtar kelime yok)
```
const tiers = [("recruit", 4), ("footman", 10), ("sergeant", 18)]
for (i, (rank, lvl)) in tiers {                 // dosya düzeyinde for = derleme zamanında çoğaltır
    new troop ardan_{rank} in ardan_tree {
        name = "Ardan {rank.title}"             // derleme zamanı metin işlemi
        level = lvl
        upgrade_1 = if i + 1 < tiers.length { troop.ardan_{tiers[i + 1].0} } else { none }
    }
}
if build.debug { menu cheats { … } }            // E1/13 N15; `uw build --define debug`
```
- **Anlam:** dosya düzeyinde (öğe konumunda) `for`/`if` yalnız `const` değerler üzerinde, derleme zamanında açılır; gövde
  çalışma zamanı kodu değil öğe üretir. Kimlik şablonu `ardan_{rank}` yalnız burada. İleri başvuru serbest (E1/13 N4
  "post-insert fix-up"). Gövde içindeki `for` çalışma zamanıdır (CORE §4) — **konum anlamı belirler**, `comptime` kelimesi gerekmez.
- **Turnusol:** N1/N4/N5/N15/N16'yı tek yapı kapar; mekaniğe özgü değil.

### 2.8 Diğer zorunlu tavırlar (kısa)
- **Tür modeli:** sayı, yes/no, nesne(kind), **metin değişkeni** (`var title: text`, gizli string kaydı/troop adı; E1/02 :24 boşluk),
  **konum** (`(x, y)` harita koordinatı float → kayıt alanında sabit, kodda `position` değeri), **demet** (yalnız sabit ve çok
  dönüş: `let (x, y) = f()`), `record`/`class` = mod içi kayıt türü: `class Rumor { text: text, about: troop }` gizli troop/slot
  bloğuna iner. Boş dünyada lord "kişiliği" için `class` gerekir.
- **`wait`:** `fn` içinde `wait 2 hours` durum makinesine iner (gizli adım global'i + `after`); yerel `let`'ler slota taşınır;
  kayıtta adım numarası `slots.lock`. Boş dünyada oyun açılışı (prolog yok, kendi sahnelerin) bununla yazılır.
- **Koşullu sistem:** `import` zinciri dışında `system x when <koşul> { … }` yerine **dosya = sistem, `when` = dosya başı
  koşulu** (`when world.base == empty`?) — benim için ikincil; boş tabanda "her görevde oyuncu varsa" varsayılanı (CORE §4)
  kendi `mission_template`'lerimde yanlış: dağıtıcı tetiği yalnız şablonun kendi listesine ve `on mission.*` yalnız açıkça seçilen şablonlara.
- **Native ezme:** boş tabanda ezilecek Native yok; `override` yalnız `base: native`. Adsız diyalog satırının kimliği = (durum,
  sıra, metin parmak izi) üçlüsü; benim tarafta gereksiz.
- **Döngü:** `break`, `continue`, `while cond { }` (deyim) gerekli: lord seçimi "ilk uygun şehri bul" döngüsü.
- **Modül/ad alanı:** `features/` dosyaları kütüphane; kayıt adları **mod düzeyinde tek** (`troop.ardan_recruit`, dosya ön eki yok)
  çünkü kayıt adı kayıt dosyasında da görünür; fonksiyon/değişken dosya ad alanında.
- **Hata modeli:** kayıt hatası alan satırına (bugün kayıt başına, E1/04 :57); bağ hatası iki yeri gösterir ("lord_aldric
  ardan'a bağlı ama ardan tanımsız; en yakın: faction.arden").
- **`uw_syntax` emekliliği:** `uw_core`'un `new` yolu bugün eski ön yüzü çağırıyor (E1/04 :9, :53). Sıra: 2.1 kayıt literal'i
  `uw_core`'da + şema denetimi taşınır → sonra emeklilik. Önce emekliliği yapmak kayıt yaratmayı kırar.

## 3. Küçük boş-dünya modu taslağı (~40 satır) ve boşluklar

`[B#]` = bugün yazılamaz (boşluk), parantezde neden.
```
base empty                                                   // [B1] taban seçimi yok (VISION: ilk sürüm yalnız native)
var faction.culture: faction                                 // [B2] alan türü 'faction' var; nesne-türlü kind alanı denetimi yok
var town.lord: troop
new faction ardan_culture { name = "Ardan" }                 // [B3] like'sız kayıt yok (parse.rs:403-407)
new faction ardan {                                          // [B3]
    name = "Kingdom of Ardan"
    color = #8A2BE2                                          // [B4] faction_color raw (factions.toml)
    culture = faction.ardan_culture                          // [B5] gövdede modcu alanı başlangıcı yok
    relations = { faction.outlaws: -1.0 }                    // [B4] relations raw; HW fac_outlaws yer tutucu [B6]
}
group ardan_tree: troop                                      // [B7] group yok
const tiers = [("recruit", 4), ("footman", 10), ("sergeant", 18)]
for (i, (rank, lvl)) in tiers {                              // [B8] dosya düzeyi for yok
    new troop ardan_{rank} in ardan_tree {                   // [B3][B7][B8] kimlik şablonu yok
        name = "Ardan {rank}"
        faction = faction.ardan
        level = lvl                                          // [B9] alan = UW ifadesi değil, ham metin (LM:1320)
        items = [item.spear, item.tunic]                     // [B10] boş tabanda item yok; mesh adları (BRF) atlas'ta yok → J
        upgrade_1 = if i + 1 < tiers.length { troop.ardan_{tiers[i + 1].0} } else { none }   // [B8]
    }
}
new troop lord_aldric {                                      // [B3]
    name = "Aldric"
    flags = [tf.hero, tf.male]
    faction = faction.ardan
    face_code = 0x000000018000300136db6db6db6db6db00000000001db6db0000000000000000  // [B11] 256-bit yüz kodu literal'i yok
    skills = { leadership: 5, riding: 4 }                    // [B9] bits parçaları var, ifade yok
}
new scene ardenna_center { terrain_code = 0x30000500... }    // [B4][B12] sahne dosyası/terrain üretimi J5
new town ardenna {                                           // [B3] (town → parties LM:1302 var, like zorunlu)
    name = "Ardenna"
    faction = faction.ardan
    initial_coordinates = (12.5, -30.0)                      // [B4] konum demeti raw
    lord = troop.lord_aldric                                 // [B5]
}
new party_template aldric_host { stacks = [(troop.lord_aldric, 1), (troop.ardan_recruit, 20)] }  // [B3][B4]
mission_template town_walk {                                 // [B13] mission_template tanımı yok (E1/10 :35)
    entry 0 { flags = [mtef.scene_source, mtef.team_0], count = 1 }
}
on game.start {                                              // var (CORE §4) — ama boş tabanda game_start'ın kendisi [B6]
    let p = party.spawn_around_party(town.ardenna, party_template.aldric_host)   // kit işlevi değer (CORE §4)
    p.set_ai_behavior(ai_bhvr.patrol_location)              // [İDDİA] easy adı party_set_ai_behavior'dan
    p.set_ai_target_position(town.ardenna.position)
}
menu start_game_0 { text = "Ardan awaits." option go "Enter Ardenna" { scene.ardenna_center.jump(0) } } // [B6] HW menu pos 0
talk start -> close "Welcome to my hall." when game.conversation_troop == troop.lord_aldric   // [İDDİA] boş tabanda 'start' durumu
on game.get_troop_wage(t: troop) { return t.level }          // [B14] game_* tanımı/dönüşü yok (yalnız game.start)
```
Yazılabilen satır bugün: `var`, `on game.start` (yalnız native), kit işlevleri, `talk`, `menu` (yeni adla). **Boşluk listesi
14** (B1–B14) ve dünya haritası (map.txt, J4) taslakta hiç yok: haritasız boş taban oyunda açılmaz [İDDİA].

## 4. Yol haritası önerisi

- A–O korunsun; **I'nın içi bölünsün ve öne çekilen parçası B/C'ye girsin:**
  1. **I0 (yeni, H'den önce, C ile paralel):** "kayıt literal'i" = 2.1 (şema `default` + `like` isteğe bağlı + gövde UW ifadesi)
     **Native tabanda** başlar; çünkü Native üstü modcu da kendi lordunu ekliyor (hem 4 hem 5 numaralı koltuğa yarar).
  2. **I0.5 (yeni):** derleme zamanı üst düzey `for`/`if` (2.7) + `group` (2.3). E1/13 "çok yüksek" öncelik; RM'de yok.
  3. **I1 deneyi H'yi beklemesin:** boş taban ön koşulları (61 HW kaydı, 49 `game_*`, map.txt, `start` diyalog durumu) tek
     [DENEY] turudur, kodsuz: kitten her tabloyu HW'ye kırpılmış bir Python modülüyle derle, oyunu aç. Sonuç I'nın tasarımını belirler.
  4. H6 (görev şablonu tanımı) I'ya bağlanmasın, 2.5 olarak I0 ile aynı kayıt modeline otursun.
  5. J4 (harita) I6 sınavının ön koşulu: **I6'nın bitti ölçüsü J4'süz yazılamaz** → I ile J4 aynı durak ya da J4 öne.
- Eksik adımlar: şema `default` sütunu ve `raw` alanların tiplenmesi (her tablo için "kitten kanıtlı" satır, `source`);
  `uw new --empty` iskeleti (boş dünya projesi şablonu, G'nin tersi); kayıt bağ grafiği (`uw graph` kayıtlar arası).

## 5. Riskler ve açık sorular

| # | Soru / risk | Kapanış |
|---|---|---|
| R1 | Motor eksik `game_*` betiğinde çöker mi, sessiz mi geçer? | [DENEY] I1: HW-kırpık modül, `game_get_troop_wage` silinmiş |
| R2 | Items hardwired sınırı 17 mi 125 mi (HW :50-57)? | [DENEY] 18. kaydı başka eşyayla değiştir, `item_codes.h` davranışı |
| R3 | Boş tabanda harita: map.txt olmadan ya da 1 düğümlü haritayla oyun açılır mı? | [DENEY] I1 + J4 |
| R4 | Diyalog `start` durumu ve `close` motor sabiti mi, Native adı mı? | MS `header_dialogs.py` + [DENEY] |
| R5 | `group` aralık ↔ `slots.lock` sıra kilidi çatışması (yeni üye ortaya) | birim testi: iki sürüm derle, kimlikler sabit, liste yoluna düştü mü |
| R6 | Şema `default` değerleri kitten tam okunabilir mi (her alan)? | `uw new --from native` çıktısıyla 27 tablo taraması; okunamayan alan zorunlu alan olur |
| R7 | Native betik kütüphanesini (`import native.*`) boş tabana almak Native'in slot/global bağımlılıklarını da çeker | G'nin decomp'u ile bağımlılık kapanışı ölçümü |
| R8 | Yüz kodu (256 bit) ve float koordinat UW sayı modeline (×1000) sığmaz | kayıt alanında ayrı literal türü; birim testi |
| R9 | Kayıt göçü: yeni sürümde eklenen lord eski kayıtta yok (E1/13 N10) | `migrate` deneyi M ile |

## 6. Kırmızı çizgilerim

1. **`like` zorunluluğu v1'de kalırsa** sıfırdan dönüşüm yoktur; "Native kaydını kopyala" = Native üstü yamacılık (Anayasa 4 ihlali).
2. **Native'in betik kavramlarının (kültür, şehir sahibi, ilişki) derleyiciye kelime olarak girmesi** (`culture =`, `owner =`
   derleyici anahtar kelimesi): bunlar boş tabanda modcunun alanıdır; derleyici yalnız şemayı (motorun alanlarını) bilir.
3. **Hardwired sıranın ve aralıkların modcuya bırakılması** (elle `trp_player` ilk sırada yaz, elle `_end` kaydı koy): bu tam
   olarak Assembly eziyetidir; derleyici yapmazsa boş taban modcusu ilk derlemede motoru çökertir.
