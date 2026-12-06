# E3-6 — Risk koltuğunun çapraz sorgusu (koltuk 7 kırmızı takım, koltuk 8 sınav)

> Module System = Assembly, UW = Python. Bu koltuk her öneriye tek soru sorar: **kayda, Native'e ve sahibinin güvenine
> ne yapar?** Kendi dosyam: `E2/6-risk.md` (K1 slot/ilişki dizisi çakışması, K2 `s60-67`/`pos56-63` çakışması).

## Koltuk 7 — Kırmızı takım

### Kabul (en güçlü 3)
1. **Kapalı kelime listesi + `tests/` sözleşme testi (§2C, A0').** Kayıt açısından da en ucuz sigorta: kayda giden ad
   üreten her yapı (`var`, `class`, `new`, `wait`) listede tek satırdır; sözleşme testi "yeni yapı = yeni kilit satırı"
   kuralımı (6 §2b) bağlayacağım kanca olur. Aynı test listesine "bu kelime hangi `.lock`'a yazar" sütunu eklenebilir.
2. **`disable` = gövdeyi boşalt, yeri koru; diyalog kimliği `#n` + içerik parmak izi (`native.lock`) (§2B Native ezme).**
   Benim §2.5 ile birebir; iki koltuk körlemesine aynı yere vardı. Liste konumu = id kuralı (R7) bununla kapanır.
3. **`on load` uydurulmaz; kayıt-yükleme sinyali önce oyunda kanıtlanır (§2B `game_*`, kırmızı çizgi 2, açık soru 3).**
   `hooks.toml`'da `load` yok; uydurma olay kayıt mantığının üstüne kurulsaydı yanlış varsayım doğrudan veri bozardı.
   Benim `wait` kuşak denetimimi dağıtıcıda tuttuğum gerekçe de budur.

### İtiraz (en zayıf 3)
1. **A0 = "Anayasa temizliği" (yorum, mesaj, `cooldown` kalıntısı, `alt`).** Doğru ama yanlış sırada: davranış
   değiştirmeyen metin işi, bugün canlı **kayıt bozan** K1'in önüne konamaz. Kanıt: `lower/mod.rs:538`
   `above_kit = self.highest_slot(kind) + 1` → `examples/alex/slots.lock` `uwlist_*` 162..253, `trp_npc1 = 194`
   (`staging/ID_troops.py`); Native `module_scripts.py:40387-40391` ilişkiyi `troop_set_slot(troop1, troop2_id, …)` ile
   yazar. Koltuk 7'nin 2A avı (17 satır) slot/yazmaç tabanlarına hiç bakmıyor: **"Native kavramı Rust'ta" avı, "Native
   belleği Rust'ta" avını kaçırmış** — `highest_slot` de bir Native varsayımıdır (yalnız `slot_<tür>_*` önekini sayar).
2. **`while` "konuma göre" iki anlam taşır (§2C: sürekli blok / döngü).** Aynı kelime üst düzeyde her kare çalışan blok
   (`lower/mod.rs:1457-1465` `continuous_item`), `fn` içinde döngü olursa `while true { … }` bir yerde zararsız, öbür
   yerde görev çerçevesini kilitleyen sonsuz döngüdür (motor `try_for_range` tavanı yok; oyun donar, kayıtsız çıkış =
   son kayıttan bu yana ilerleme kaybı). Koltuk 8'in §4.1'i tam olarak `when in mission { while true { … } }` yazıyor —
   okuyanın anlamı bağlamdan çıkarması gerekiyor. Sessiz anlam farkı kırmızı çizgimdir.
3. **`migrate from <sürüm> { … }` (§2B).** Fikir doğru, ama "kayıttaki lock sürümü" bugün **kayda yazılmıyor**: kilitler
   derleme makinesinde TOML; kayıtta hangi derlemenin numaralarıyla yazıldığını gösteren global yok. Önce bir
   `$uw_save_schema` global'i (kilitli, `game_start`'ta yazılır) ve S1 deneyi (6 §3 A5) gerekir; yoksa `migrate` hiç
   tetiklenmez ya da her yüklemede tetiklenir (çift altın, çift asker). M'ye ertelensin dediği doğru; ama kelime listesine
   şimdi girmesin.

### Birleştirme önerisi
- **A0 tek durak, iki şerit:** A0-a K1/K2 (depo `uwstore_*` gizli askere, troop-alan tabanı `max(kit, asker sayısı)+yedek`,
  yazmaç havuzu Native canlılık ölçüsüyle) **önce**; A0-b Anayasa metin temizliği aynı turda ucuz şerit. Ortak test:
  koltuk 7'nin "Rust'ta Native kayıt adı = 0" grep ölçüsüne benim "UW ataması kitin yazdığı/hesapladığı `*_begin + id`
  aralığına düşmez" kit taramasını ekle; ikisi birlikte "Native'e sızma yok" kapısı.
- **`while` tek anlam:** `while <koşul> { … }` yalnız **döngü** (fn ve blok içinde); her kare çalışan şey zaten var olan
  `every` + `when` ile: `when <koşul> { every frame { … } }` (yeni kelime yok; `frame` birim listesine). Bugünkü üst düzey
  `while in mission` geçiş süresince `when in mission { every frame … }` kısa yazımı olarak kalır, uyarıyla. `fn` içindeki
  `while` için derleme zamanı yineleme tavanı uyarısı (6 §2.10).
- **`migrate`:** listeye girmeden önce iki önkoşul — `$uw_save_schema` global'i + S1 deneyi. Kelime adı koltuk 7'den,
  semantik benden: "kayıttaki şema < N ise bir kez, idempotent (bayrak global'i önce yazılır)".
- **Native varsayımları veri dosyasına (7 §2A #6, #7):** `highest_slot` taban kuralı da `kit-meta`'ya veri olarak taşınsın
  (`slot_bases.toml`: tür → dolu aralıklar, kitten otomatik), Rust'ta önek sayımı kalmasın. 7'nin `multiplayer_` ve
  `player` yönleriyle aynı göç.

## Koltuk 8 — Sınav tasarımcısı

### Kabul (en güçlü 3)
1. **Her sınavın oyun adımında "kaydet-yükle (zorunlu) → ne hâlâ görülür" (§2).** Bugün testlerin yalnız numara
   kararlılığını ölçüp oyunda veri bozulmasını kaçırdığı (K1) yerin tam ilacı. A-1…I-1 tablosunda neredeyse her satırda
   "yükle →" var: kabul.
2. **"Oyunda çalıştırılmamış sınav geçti yazılmaz; G/K/S yeşili = oyuna hazır" (kırmızı çizgi 1, risk 1).** Benim
   `[DENEY]` etiketi ve dört-rakam kuralımla (6 R13) aynı ilke; sahibinin güveni bunu ister.
3. **Gerileme seti, her durak sonu (§3):** A-1/A-2/A-3/C-1/D-1 kaydın en riskli beş yüzünü kapsıyor (alan, liste, menü
   global'i, koşullu bayrak, `wait`). Kabul; aşağıda bir adım ekliyorum.

### İtiraz (en zayıf 3)
1. **Sınav programları K1/K2 bölgesine depolama yazıyor ve bunu bilmiyor.** §4.1 `pub var agent.stamina`, §4.3
   `pub var party.built`, §4.2 `var best: list[5]`, §4.5 `var line: text` (metin = `uwtext_*` gizli ad ya da `s` yazmacı).
   Bugünkü derleyiciyle `best` `trp_player` slot 162+'ya gider (`lower/mod.rs:538, 799`) = Native ilişki dizisi; `party.built`
   `slot_party_*` üstüne konur ama `slot_town_trade_good_productions_begin = 500` (`module_constants.py:479`) gibi hesaplanan
   diziler sayılmıyor (6 R3). Kırmızı çizgim 1: **A0 bitmeden B-1/B-2/C-3 sınavları koşulmaz**; koşulursa sahibi kendi
   kaydında yoldaş ilişkilerini bozar. Sınav tablosunda A0 satırı yok.
2. **`var gates: list[8] of pos` kalıcı (§4.2).** Konum bir yazmaçtır (`pos0..`), slota sığmaz; kalıcı listesi 4 sütun
   (x, y, z, dönüş; `position_get_x` … sabit nokta) demektir ve dönüşün tam geri gelmesi `[DENEY]`. Benim kuralım "kalıcı
   demet yoktur". Yarış kapıları zaten görev içi veridir (görevde kayıt yok, VISION:42 sinematik kuralı aynı mantık):
   `pub var` değil görev-yerel olmalı. Sınav, yanlışlıkla kayda giden ve kayıt şeması büyüten bir yapıyı öğretiyor.
3. **M-1 "eski kayıt" sınavı M durağında (§3).** Kayıt uyumunu (S: aynı sürümde; E: sürümler arası) ilk kez M'de ölçmek,
   A–L boyunca her durağın sessizce kayıt kırmasına izin verir. Ayrıca §4.1 hâlâ `ui.bar … color = #3FA34D` yazıyor —
   koltuk 7'nin İHLAL #1'i (`ui.rs:103,108`); sınav kaldırılacak bir derleyici kelimesine bağlanırsa K4 göçü sınavı kırar.

### Birleştirme önerisi
- **Sınav tablosuna A0-1 "Native belleği" sınavı:** yeni oyun → yoldaşı (npc1) partiye al → ilişkiyi değiştir (diyalog) →
  UW listesine yaz → kaydet-yükle → hem ilişki hem liste doğru. Oto: kit tarama testi (G). B, C sınavları buna bağlı.
- **Gerileme setine 6. adım "derle-değiştir-yükle" (S1):** setin kaydı alınır → her sınav dosyasına bir alan + liste
  elemanı + kayıt + `wait` eklenir → yeniden derlenir → eski kayıt yüklenir → beş sınav hâlâ geçer. Bu, M-1'i her durağa
  yayar; M-1 yalnız "200 ajan/kare hızı" ve uzun sürüm sıçramasına kalır. Derleyicinin "kayıt etkisi raporu" (6 §2b)
  her durak sonunda sınav çıktısına eklenir.
- **Kalıcılık sınavın açık parçası:** sınav yazarı her `var` için "kayıtta mı" seçer; görev-içi veri `let`/görev yerel
  (`gates`), kalıcı `var` (`best`). `list of pos` yalnız görev yerel; kalıcı konum gerekiyorsa açıkça
  `var home: list[8] of (number, number)` sütunları — kayıp (dönüş, z) okunur biçimde görünür.
- **`flow`/`wait` kayıt davranışı (8 risk 5 ↔ 6 §2.3):** görev içi `wait` → VISION:42 "yarıda kalan baştan oynar"
  (görev başında sıfırlanır); harita `wait`'i → kuşak sabiti, gövde değişirse iptal + günlük. D-1 sınavı "veda ortasında
  kaydet" yerine (görevde kayıt yok) "veda bitmeden görevden çık → tekrar gir → baştan" adımını yazsın; D-3 (gün bekleyen
  görev zinciri) haritada kaydet → kodu değiştir → yükle → iptal mesajı adımını yazsın.
- **Sözdizimi çatışmaları (8 ↔ 7 ↔ 6):** `flow fn` + `start f()` (8) mi, düz çağrı = başlat (7) mi? Risk bakışı: düz
  çağrının sessizce eşyordam başlatması ikinci-başlatma sorusunu gizler. Sentez: `wait` içeren `fn` ayrı kelime almaz (7),
  ama çağrı **açık olmak zorunda**: `start f()` (başlat) / `wait f()` (bekle); düz `f()` derleme hatası "bu bir akış:
  start mı wait mi?". `start`'ın ikinci kez başlatma davranışı derleme zamanında seçilir (`start f() restart|ignore`,
  varsayılan yok). `when` sistem bloğu (8 §4.4, 7 §2B b) aynen kabul; bayrak global'i modül adından türer (6 §2.4).

## Değiştirdiğin fikirlerim
1. **A0'ı tek başıma istemekten vazgeçiyorum:** koltuk 7'nin metin temizliğiyle tek durakta iki şerit; ölçü kapısı da
   ortak ("Native adı Rust'ta 0" + "UW ataması Native aralığında 0").
2. **`while` için yalnız "yineleme tavanı uyarısı" yetmez** (6 §2.10): koltuk 7'nin konuma göre iki anlamı ve koltuk 8'in
   `while true` örneği gösterdi ki sorun anlam belirsizliği; sentezdeki "`while` = yalnız döngü, sürekli blok = `every
   frame`" önerisine geçiyorum.
3. **S1 deneyi tek seferlik A5 maddesi değil, gerileme setinin kalıcı 6. adımı** olsun (koltuk 8'in gerileme seti modeli).
4. **Kalıcı demet yasağımı yumuşatıyorum:** `(number, number)` sütun demeti kalıcı olabilir (sütun düzeni kaydı kaydırmaz);
   yasak yalnız `pos` ve iç içe demette kalır.
5. **`migrate` kelimesine kapıyı kapatmıyorum** (7): önkoşul `$uw_save_schema` global'i + S1 deneyi; kelime adı kitten
   değil dilin kendi kaydına dair olduğu için `mission.time` gibi "dil kendi" satırıyla listeye girebilir.
