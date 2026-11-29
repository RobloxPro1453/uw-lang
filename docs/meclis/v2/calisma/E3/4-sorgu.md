# E3 / Koltuk 4 (sıfırdan tam dönüşüm, `base: empty`) çapraz sorgusu: koltuk 5 ve koltuk 1

> Perspektif Anayasası: Module System = Assembly, UW = Python. Mekanik kelime yok; motor kelimeleri kitten; sıfır tavan;
> hem Native üstü hem sıfırdan. Sorgu ölçütüm: **aynı yapı `base: native` ve `base: empty`'de aynı anlamı taşıyor mu?**

Kanıt: E2/4 (benim), E2/5, E2/1; `kit-meta/records/mission_templates.toml` (spawn_records :35-36 ve triggers :40-41 `ty="raw"`),
`kit-meta/records/troops.toml` (`default` sütunu yok: grep 0 sonuç), `kit-meta/hooks.toml` (49 bölüm), `crates/uw_core/src/lib.rs:180`
(`overrides` alanı tanımlı, lower/mod.rs:254 tek tüketici), HW = `kit-meta/hardwired.toml` (61 kayıt, E1/04).

---

## A. Koltuk 5 (Native üstü küçük mod yazan sahibi)

### A1. Kabul
1. **Sessizlik yasağı ve `--debug` koşul parçalama (2.9).** Boş taban modcusu için daha da hayati: boş dünyada "oyunda
   olmadı"nın nedeni çoğunlukla motorun okuduğu bir kaydın eksik olmasıdır (HW yer tutucu, eksik `game_*`, map.txt). Benim
   "HW kaydı tanımsız → bilgi satırı" önerim bu ilkenin bir örneği; 5'in "derlenen ama hiçbir şey yapmayan kod yok" kuralı
   üst ilke olsun. `uw why`, `uw log` iki tabanda aynı çalışır (genel araç, mekaniğe özgü değil).
2. **Import zinciri = etkinlik (2.1).** Boş tabanda Native'in sistemleri kütüphane olarak içe aktarılacaksa (benim 2.4,
   `import native.politics`) "yalnız import edilen dosyanın olayları çalışır" kuralı şarttır; yoksa kütüphane tümüyle açılır.
   5'in kuralı benim önerimin ön koşulu.
3. **`player` tek nesne (2.2) ve "hangisi?" hatası.** Boş tabanda `player` = HW troops pos 0 + HW `p_main_party` + görevdeki
   ajan; yönler motor kayıtlarından gelir, Native betiklerinden değil. Bu yüzden iki tabanda aynı çalışır. Koşulum: yönler
   HW yer tutucularına bağlanır (benim 2.2), Native kaydının adına (`trp_player`) değil.

### A2. İtiraz
1. **`like = troop.x` gövdede alan olarak (2.7).** Kayıt gövdesinin ad alanı şema alanları + modcunun `var` alanlarıdır
   (benim 2.4). `like` oraya girerse ya şema alanıyla çakışır ya da sıra bağımlı olur ("like önce mi uygulanır, alanlar
   önce mi?"). 1 ve ben `like`'ı başlığa koyuyoruz (`new … like … { }`): kopyala, sonra ez. Gövdede `like` bir anlamı iki
   konumda taşır.
2. **"`comptime`/makro v1'de yok; `const` yetiyor" (2.10).** `const` liste değer üretir, **kayıt üretmez.** Derlemin kemiği
   toplu kayıt üretimidir (E1/13 N1, N4: 7+4 modda Python döngüsüyle troop/party). Boş tabanda 3 kademeli 6 kültürlük ağaç
   = 18 troop; `const` ile 18 elle yazılmış blok. Makro istemiyoruz; "dosya düzeyindeki `for` derleme zamanıdır" kuralı yeni
   kelime değil, konumdan doğan tek kuraldır (1 ve ben aynı). Sahibinin "LLM'le öğrenmeyi zorlaştırır" kaygısı geçerli ama
   cevabı yeni kelime eklememek; kuralı yasaklamak değil.
3. **Üç fiil `on`/`override`/`wrap`/`disable` ve `wrap script.game_*` (2.4, 2.10).** Boş tabanda sarılacak Native gövde
   yoktur: `wrap script.game_get_troop_wage { original() * 2 }` boş tabanda anlamsız, `disable menu.X` ise HW menü pos 0'ı
   (`start_game_0`) boşaltır ve oyunu açılmaz kılar [İDDİA, R1 deneyi]. Dört fiil iki tabanda dört ayrı davranış demek.
   Ayrıca okunur ad (2.3 `party.praven`) boş tabanda atlas yok: modcunun kendi `party.praven`'iyle çakışırsa ne olur
   belirtilmemiş.

### A3. Birleştirme (5 ile)
- **Kayıt başlığı:** `new troop.river_guard like troop.swadian_recruit { name = "River Guard" }`; `like` yalnız başlıkta,
  gövdede `like` = derleme hatası ("başlığa taşı"). Boş tabanda `like` yalnız mod kaydını gösterebilir.
- **Derleme zamanı:** dosya düzeyinde `for`/`if` = derleme zamanı (kelime yok); sahibinin kaygısına karşılık hata
  metni: "dosya düzeyindeki for kayıt üretir; oyunda çalışan döngü için fn/on gövdesine yaz".
- **Okunur ad:** atlas takma adı yalnız `base: native`'de; modcunun `new` adı her zaman kazanır ve takma adla çakışma
  uyarı değil bilgi satırıdır ("party.praven artık senin kaydın; Native'inki town_6").
- **`player` yönleri:** HW yer tutucularına bağlı (troops 0, p_main_party); modcu bunları `new troop.player {…}` ile
  tanımlarsa `player.name` onun kaydını okur.

---

## B. Koltuk 1 (dil mimarı)

### B1. Kabul
1. **Kayıt gövdesi = derleme zamanı UW ifadesi, `like` isteğe bağlı, yol `troop.alex` (2.8).** Benim 2.1 ile aynı;
   üstüne "son parça kesilmez" (E1-01 c) ve `village_{i}` kimlik şablonu yalnız derleme zamanında. Tam kabul.
2. **Madde düzeyi `for`/`if` = derleme zamanı, `inline` tek kelime (2.10).** Benim 2.7'nin aynısı; `inline for` (gövdede
   açılım) benim önerimde yoktu, gerekçesi (N2, 15 argüman sınırı) sağlam. Kural koleksiyon türünden ("`const` → üret,
   motor türü → motor yineler") boş tabanda da aynı.
3. **`class` = gizli tutucu üstünde slot bloğu, kapasite zorunlu, `slots.lock` (2.4).** Boş dünyada lord kişiliği, söylenti,
   kamp gibi her şey `class`'tır; benim 2.8'deki `class Rumor` bununla aynı iniş. `extend troop` = `var troop.x` kısaltması
   benim 2.4 (modcunun alanı) ile birebir.

### B2. İtiraz
1. **`override menu.start_game_1 { }` = kapatmak, ama `override item.x { thrust_damage = 30 }` = yalnız yazılan alanı
   değiştirmek (2.9).** İkisi çelişir: alan düzeyi anlamda boş gövde "hiçbir alanı değiştirme" demektir, "kapat" değil.
   Aynı sözdizimi iki anlam = 1'in kendi kırmızı çizgisi 2'nin ihlali. Ayrıca HW menü pos 0 kapatılırsa motor açılışta
   onu okur [DENEY R1/I1].
2. **`override script.game_*` + `native(...)` + "`on game.<kanca>` dönüşsüz" (2.9).** Boş tabanda Native gövde yok;
   `native()` neye iner? Modcu var olmayan bir şeyi "ezmek" zorunda kalıyor; sıfırdan tam dönüşümde 49 kancanın sahibi
   doğrudan modcudur. Üstelik eksik `game_*` için derleyicinin ne üreteceği (motor eksik betikte çöker mi) hiç ele alınmamış.
3. **`new faction.x in faction.kingdoms` kitin aralık sabitlerinden (2.8) ve "H6 ayrı yapı gerekmez" (§3).** Boş tabanda
   `kingdoms_begin/_end` yoktur (Native'in `module_constants.py` sabiti, motor kuralı değil): modcunun kendi kümesini
   bildirmesi gerekir. H6 için: `mission_templates.toml` :35-36 `spawn_records` ve :40-41 `triggers` `ty="raw"`; giriş
   tuple'ı iç içe kayıt literal'i ister, şema bunu taşımıyor. "Kayıt + `on` yeter" doğru yön ama iç içe kayıt alt literal'i
   (entry) ve gövdedeki `on`'un **o şablonun tetik listesine** inmesi açıkça yazılmalı. Bir de 1'in `class` tutucu troop/partileri
   HW yerlerini (troops 0-3, parties 0-2) almamalı: sıra kuralı (benim 2.2) tutucuya da uygulanır.

### B3. Birleştirme (1 ile)
- **Ezme fiili:** tek fiil `override` (1) korunur, iki tabanda aynı anlam: **"bu kimliğin yerine bunu koy."** Alan düzeyi
  kısmi; kapatma yalnız `override X when false` (1'in zaten önerdiği biçim) — boş gövde kapatmak değildir. Kayıt yerinde kalır.
- **`game_*` kancaları (iki tabanda tek kural):** `override script.game_get_troop_wage(t: troop, p: party) -> int { … }`.
  Kimliğin "önceki sahibi" `base: native`'de Native gövdesi, `base: empty`'de derleyicinin yer tutucusudur; `native()`
  yalnız önceki sahip Native ise geçerli, boş tabanda derleme hatası ("Native gövdesi yok"). Modcunun yazmadığı her
  `game_*` için derleyici kancanın dönüş kanalına (hooks.toml) kitin geçerli en basit değerini yazan yer tutucu üretir
  [DENEY R1]; boş tabanda ben artık `on game.x { return }` değil bu biçimi öneriyorum.
- **Aralık/küme:** `group kingdoms: faction` modcu bildirir (benim 2.3); `base: native`'de kit aralıkları aynı türden
  önceden bildirilmiş gruptur (`faction.kingdoms`, kitin `_begin/_end` sabitlerinden okunur). `new faction.x in kingdoms`,
  `x in kingdoms`, `for k in kingdoms` iki tabanda aynı; iniş aralık ya da gizli liste (derleyici seçer, R5).
- **Görev şablonu:** `new mission_template.town_walk { flags = [mtf.arena_fight]; entries = [ { flags = [mtef.team_0], count = 1 }, … ]; on agent_spawn(a: agent) { … } }`
  — kayıt literal'i; iç içe `{ }` = alt kayıt (şemaya `spawn_records` alt şeması eklenir); gövdedeki `on/every` yalnız bu
  şablonun tetik listesine iner (`MissionTarget::Named`). Ayrı `mission_template` anahtar kelimem geri çekildi.
- **Sıra:** gizli tutucular dahil her yeni kayıt, HW yerleri doldurulduktan sonra eklenir; tek bir "konumsal tablo" geçişi.

---

## C. 5 ile 1 arasındaki, benim tabanımı ilgilendiren çatışma
- **Üst düzey `let` (5: canlı ad) ↔ "madde düzeyinde çalışma zamanı yok" (1).** Sentez: üst düzey `let` bir **bildirimdir**,
  yürütme değil: yan etkisiz ifadeden türeyen, her okunuşta hesaplanan özellik (1'in `agent.health` "@property" kavramının
  modcu yazımı). İfade `const` ise derleme zamanında katlanır. Yan etkili ifade = hata. Üst düzey `for/if` derleme zamanı
  kalır; böylece iki kural çatışmaz.
- **Üst düzey `while` (5: sürekli) ↔ yalnız döngü (1):** 1'i destekliyorum (`when … { every … }`); 5'in sessizlik yasağı
  gereği eski yazım "v1'de `when` bloğu" hatasıyla karşılanır, sessizce çevrilmez.

## Değiştirdiğim fikirler
1. **`on game.x { return v }` (boş tabanda tanım) bırakıldı** → iki tabanda tek `override script.game_x`; boş tabanda
   önceki sahip = derleyici yer tutucusu, `native()` hata. Anlam tabana bağlı olmamalıydı (1'in "bir anlam, bir yapı").
2. **Ayrı `mission_template` bloğu bırakıldı** → `new mission_template.ad { entries = [...]; on … }` kayıt literal'i + alt kayıt.
3. **Kayıt başlığı yazımı:** `new troop ardan_recruit` yerine 1'in yol biçimi `new troop.ardan_recruit` (tek yol modeli).
4. **`inline for`/`inline fn` kabul** (benim önerimde gövde içi açılım yoktu).
5. **`group`'u korudum** ama Native aralıklarını aynı türün önceden bildirilmiş örneği yaptım (1'in `in faction.kingdoms`'ı bunun
   Native tabandaki özel durumu). Korunanlar: şema `default` sütunu (kitten; okunamayan alan zorunlu), HW yer tutucu kuralı,
   `raw` alanların tiplenmesi, I1 kodsuz deneyinin H'yi beklememesi.
