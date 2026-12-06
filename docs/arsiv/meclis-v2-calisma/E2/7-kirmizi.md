# E2 / Koltuk 7 — Kırmızı takım: Anayasa ihlali avcısı

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Derleyiciye mekanik kelime yok; motor kelimeleri
> kitten; sıfır tavan (1060 işlem, ~94 kanca, 27 tablo); hem Native üstü hem sıfırdan. Turnusol: "Derleyiciyi yazan bu
> örneği hiç duymasaydı bu yapı yine olur muydu?" Bu dosyadaki her dosya:satır bu oturumda okundu.

## 1. Tez

UW v1, **anahtar kelime listesi kapalı ve kısa** bir dil olmalı (Python'un ~35 kelimesi gibi): liste sözleşmeyle
dondurulur, her yeni kelime meclis ister. Benim bakışımdan en önemli üç şey: **(1)** derleyicinin Rust kodunda kalan
"hazır bileşen" (`ui.bar`/`ui.text`, varsayılan renk/boyut) std'ye taşınmadan v1 kapısı açılmaz; **(2)** Native'e özgü ad
ve gelenekler (`multiplayer_` öneki, `trp_player`, `p_main_party`, diyalog `start`) Rust'ta değil kit-meta verisinde
durur ve sıfırdan dönüşümde boşa düşebilir; **(3)** gelecek yapılar (`wait`, `when`, `override`, `class`) tablo/mekanik
adı taşımayan **fiil + kit yolu** biçiminde kurulur; okunur takma ad yalnız türetilmiş ve modcuya ait dosyadır.

## 2A. Bugünkü kodun avı (ağırlık: İHLAL / GRİ / TEMİZ)

| # | Yer | Bulgu | Ağırlık | Düzeltme |
|---|---|---|---|---|
| 1 | `crates/uw_core/src/lower/ui.rs:41-42, 63-68, 90-139, 168, 244-251` | `ui.bar`/`ui.text` **derleyici kelimesi**: kit'te "bar" yok; bar = iki `mesh_white_plane` overlay'i (`ui.rs:118-130`) + etiket. Varsayılanlar Rust'ta tasarım kararı: boyut `(200, 12)` (:103), yeşil `0x3FA34D` (:108), arka alfa `alpha/2` (:124), etiket boşluğu `LABEL_GAP=4` (:29), `max` 100 (:169), 9 çapa adı `bottom_left`… (:244-251). | **İHLAL** (bileşen kütüphanesi Rust'ta) | ROADMAP K4 doğru: `bar`/`text` → `std/ui.uw` içinde `fn bar(...)`; Rust'ta yalnız genel iki şey kalır: "HUD sunumuna asılı overlay" ve "her karede yeniden okunan bağlı değer" (canlı değer bağlama). Çapa adları std sabiti olur. |
| 2 | `ast.rs:87-88, 105-107`; `parse.rs:534-552`; `lower/mod.rs:1366-1373` | `cooldown` hâlâ ayrıştırılıyor, AST'de `Cooldown` yapısı var; düşürmede yalnız hata + öğretici mesaj. CORE-v0.md:100-101, 113 "yasak" diyor. | **GRİ** (anlam yok, ama sözcük ayrıştırıcının sözleşmesinde) | v1'de `cooldown` sıradan tanımlayıcı olur: AST alanı ve `parse.rs` dalı silinir; "bilinmeyen sözcük" hatasına genel "did you mean"/öneri katmanından (std'de `cooldown` varsa onu önerir) gelir. Özel hata metni derleyici sözlüğünde mekanik adı tutar. |
| 3 | `lower/mod.rs:2176-2177` | `after` hata mesajı "use a **cooldown** or `every`" diyor: yasak kavramı öneriyor. | **İHLAL** (küçük, metin) | "use a ready-time variable (`mission.time + 2 seconds`) or `every`". |
| 4 | `lower/time.rs:160` | Yorum: "…a timed block or a cooldown in seconds". Ölü kavram. | GRİ (yorum) | Yorumu düzelt. |
| 5 | `lib.rs:178` | `overrides` alanının belgesi `disable(native.character_creation)` örneği: CORE-v0.md:113 + AGENTS kural 2 yasaklıyor; alan ölü (E1/05: hiçbir `.overrides.push` yok; `core_build.rs:246-248` erişilmez hata). | **İHLAL** (belge sözleşmesi) + ölü kod | Alan ve D4b hatası E durağında gerçek `override/wrap/disable` ile yer değiştirir; o güne kadar yorum `disable menu.start_phase_2` gibi genel biçime çekilir. |
| 6 | `crates/uw_cli/src/core_build.rs:217-233` (`MULTIPLAYER_PREFIX`) | `on mission.*` ve dağıtıcı "adı `multiplayer_` ile başlamayan her şablona" eklenir: **Native'in adlandırma geleneği** derleyicide. Sıfırdan modda şablon `mp_arena` ise yanlış; tek oyunculu şablonu `multiplayer_x` adlı ise kaçar. | **İHLAL** (Native kavramı sızması) | Hedef seçimi kit verisinden: şablonun bayrakları/giriş noktaları (oyuncu girişi `mtef_*` / `af_*` alanları, `kit-meta/records/mission_templates.toml`) ya da modcunun açık seçimi (`on mission.X in mission_template.town_center`). Önek kuralı yalnız `base: native` varsayılanı olarak kit-meta'da veri. |
| 7 | `lower/mod.rs:968-1000` (`player_aspect`) | `player` tek nesne: `["player","agent"], ["troop","player"], ["party","main_party"]` Rust'ta sabit. `trp_player`/`p_main_party` motorun zorunlu kayıtları (id 0) olduğundan kavram genel; ama adlar Rust'ta, ve `record_ref` yoksa (:986) sessizce atlanır. | **GRİ** | Üç yön `kit-meta/core/aspects.toml` gibi veriye; `player` bir **yerleşik nesne** değil, std'de `let player = …` benzeri bir bileşik görünüm olarak tanımlanabilsin diye genel "görünüm" yapısı (C3 ile aynı: var olan şeyi sınıfa oturtma). Kısa vadede: yok sayma yerine "bu kit'te `party.main_party` yok" uyarısı. |
| 8 | `kit-meta/core/properties.toml:24-28` (`player.name`) | Tek atamada iki işlem (`troop_set_name` + `party_set_name`): **tasarım kararı** ("harita da aynı adı göstersin") veri dosyasında. | GRİ (kabul edilebilir: Rust'ta değil, belgeli, kit adları) | Kalabilir; ama kural: el yapımı özellik dosyası en fazla 1 tasarım kararı/satır taşır ve her biri `uw explain` ile görünür. Uzun vadede `player.name` std'de `fn` olarak yazılabilir hâle gelmeli (çok-hedefli set = modcu kodu). |
| 9 | `properties.toml:33-35` (`mission.time` → `$uw_clock_ms`) | Kit'te yok; derleyicinin kendi saati. E1/03: haritada ilerlemiyor. | **TEMİZ-GRİ** (Python `time.monotonic` gibi dilin saati; mekanik değil) | Kalır, ama belgede "dilin saati, kitten değil" diye işaretli tek sözcük olarak listelenir (§2C "dil saati"). Haritada durması belgeye. |
| 10 | `properties.toml:43-53` (`aliases = { alt = "left_alt" }`) | Uydurma takma ad: kit `key_left_alt` / `key_right_alt` diyor; `alt` = sol demek gizli karar. | GRİ (küçük) | Takma ad tablosu kural: yalnız **belirsizliği olmayan** kısaltma; `alt` belirsiz → kaldır ya da "sol mu sağ mı" hatası. Takma adlar ayrı bir `kit-meta/aliases.toml`'da, her biri tek kit adına, testle (`tests/kit_vocab.rs` genişler). |
| 11 | `parse.rs:249-275` (`screen`, `menu`, `talk`/`reply`, `extend`, `new`, `ui.`) | Tablo-özel üst sözcükler: `screen` = presentation (kit adı değil; ayrıca `screen.mission()` kit easy alt alanıyla çakışır, ops.json:11164), `menu` = game_menus, `talk/reply` = dialogs. | **GRİ** (Native mekaniği değil, motor tablosu; ama tabloya özel dil yüzeyi 27 tabloya ölçeklenmez) | v1: tek genel biçim `new <tablo> <ad> { … }` her 27 tabloda; `menu`/`screen`/`talk` yalnız bu genel biçimin **kısa yazımı** (aynı AST), ya da kaldırılır. `screen` kelimesi `presentation` ile değiştirilmeli (kit adı) ya da kit alt alanıyla çakışma çözülmeli. |
| 12 | `lower/mod.rs:1459-1463` | `while in mission`: yalnız `mission` kabul. | TEMİZ (genel `while in <bağlam>`, tek değer şimdilik) | C1'in bağlam modeline bağlanır; `in` sonrası bağlam = kit tablosu kaydı ya da modcu durumu. |
| 13 | `lower/mod.rs:1079-1090` (`ti_on_agent_spawn` otomatik tetik), `ui.rs:20` (`prsnt_uw_hud`), `time.rs:131-195` (dağıtıcılar) | Derleyicinin kendi altyapısı (yazmaç, slot gibi). | **TEMİZ** | — (Assembly eziyetini derleyici üstlenir: tam Anayasa maddesi 3.) |
| 14 | `uw_decomp/src/names.rs:1-25` (`praven` = `p_town_6`) | Okunur ad kitin görünen adından **türetilir**, proje dosyası `names.uw`'ye yazılır, modcu değiştirir, belirsiz olan atılır. | **TEMİZ** (örnek model) | v1 takma ad kuralının şablonu budur (§2B). Not: `RESERVED` listesi (:20-24) eski ön yüzün `say`, `save`, `area`, `native`… kelimelerini taşıyor; v1 listesiyle (§2C) eşitlenmeli. |
| 15 | Sınava özel dal (grep `alex|stamina|sprint|praven|town_6|stealth`, `crates/**/*.rs`, test modülleri dışı, yorum dışı) | Yalnız yardım/hata metinlerinde örnek (`uw_cli/src/main.rs:50,66,80`, `tui.rs:328`, `ui.rs:308` "Stamina", `uw_syntax/src/lib.rs:935`). **Koşullu dal yok.** | **TEMİZ** | `ui.rs:308` örneğini nötr yap ("\"Health\"" değil, "\"label text\""): mesajlar da mekanik adı öğretmesin. |
| 16 | `lower/kit.rs:1-21, 106-110` | Özellik/eylem sözlüğü `ops.json`'dan şekil kuralıyla; `BARE_OBJECTS` 23 motor nesne adı (hepsi kit param adları). | **TEMİZ** | — |
| 17 | `std` mekanizması `lower/mod.rs:224` | `STD` listesi Rust'ta sabit tek dosya (`ui`). | GRİ (yapısal) | `std/` klasörü dizin taraması; std dosyası sıradan `import std.ui` ile gelir (otomatik içe alma yok ya da açık `prelude`). |

**Özet sayım (bu tablo):** İHLAL 4 (#1, #3, #5, #6), GRİ 8, TEMİZ 5. Sınava özel kod dalı: 0.

## 2B. Gelecek v1 yapılarının önceden avı

Her satır: **kirli biçim** (reddedilir) → **temiz biçim** (kabul) → turnusol cevabı.

- **Tür modeli.** Kirli: `var stamina: stamina_bar`, `type Lord` derleyici bilinen türü. Temiz: yerleşik türler yalnız
  `number`, `bool`, `text`, `position`, demet, `list[N] of T`, kit nesne türleri (`agent`, `troop`… = 27 tablo +
  `BARE_OBJECTS`, kitten) ve modcunun `class`'ı. Metin değişkeni (`let t: text`) temiz: genel değer türü; taşıyıcı
  (`s` yazmacı/gizli troop adı) derleyici işi. Turnusol: Evet, her genel dilde olur.
- **`wait` / zamanda akan kod.** Kirli: `cutscene { … }`, `dialog_sequence`, `wait_for_battle_end`. Temiz: `wait <süre>`,
  `wait until <ifade>`, `wait <olay>(…)`; `wait` içeren `fn` bir akıştır; düz çağrı onu **başlatır**, `wait f()` bitişini
  bekler; `let h = f()` + `cancel h`. Ayrı `task`/`async` kelimesi yok (Lua eşyordamı gibi). Derleyici: durum makinesi +
  yerelleri gizli global/slot'a taşır. Turnusol: Evet (Python `await`, Lua `yield`).
- **Koşullu sistem (`when`).** Kirli: `system stealth active in castle`, `enable(feature.x)` mekanik adı, `for sneaking`
  bağlamı derleyicide. Temiz: (a) olayda `when <ifade>` (bugün var, `lower/mod.rs:1948-1976`); (b) **dosya/modül düzeyi
  `when <ifade>` başlığı** = o dosyanın bütün dinleyicilerine aynı koşul (sözdizimsel şeker, yeni anlam yok); (c) etkinlik
  bir `var` (modcunun): `var active = false` + `when active`. Turnusol: Evet (dekoratör/koşullu kayıt). Reddedilen:
  derleyicinin "bağlam" sözlüğü (`in castle`, `in camp`) — bağlam = kit kaydı (`mission_template.castle_1`) ya da ifade.
- **Native ezme.** Kirli: `disable(native.character_creation)`, `remove_prologue`, `skip_intro`, tabloya özel fiil
  (`replace_menu_text`). Temiz: üç genel fiil × her tablo: `override <tablo>.<ad> { alan = … }` / `override <tablo>.<ad>
  { on enter {…} }`, `wrap script.<ad> { before {…} after {…} }` (gövdeyi yerinde bırakır; çalışma zamanı
  `prepend_ops`/`append_ops` zaten var, E1/05), `disable <tablo>.<ad>` (gövdeyi boşaltır, yeri korur). Adsız diyalog
  satırı: kimlik = `dialog.<durum>#n` + **içerik parmak izi** (`native.lock`), durum adı kitin dizgesi; VISION:25
  "start"→"greeting" isteği kit-meta'da **türetilmiş, tek eşlemeli** takma ad dosyasıyla karşılanır, Rust'ta değil.
  Turnusol: Evet (monkey-patch / dekoratör).
- **Kayıt (record) tanımı.** Kirli: `town riverhold like praven` (tablo-özel üst sözcük `town`, eski ön yüz), `new lord`
  (kit'te "lord" tablosu yok, troop bayrağı). Temiz: `new <tablo> <ad> { alan = … }` 27 tablonun hepsinde, alan adları
  `kit-meta/records/*.toml`'dan; `like X` isteğe bağlı genel kopya. "Lord" modcunun `class Lord of troop where …`'udur.
  Turnusol: Evet.
- **Görev şablonu tanımı.** Kirli: `battle { … }`, `siege_template`, `arena(…)`. Temiz: `new mission_template <ad> {
  entry_points = [...], on agent_hit(a) {…} }` — şablon gövdesindeki `on` = o şablona bağlı tetik (bugünkü "her şablon"
  yerine açık hedef). Turnusol: Evet.
- **`game_*` kancaları.** Kirli: `on battle_end`, `fn troop_wage(…)` sihirli ad, `on load` (kit'te yok: `hooks.toml` 49
  bölüm, `load` yok; yalnız `game_start`, `game_quick_start`). Temiz: `on game.<kanca>(params) -> <tür> { return … }`;
  ad ve dönüş kanalı (`trigger_result`/`reg0`/`s0`) **`hooks.toml`'dan**; bilinmeyen kanca hatası listeden öneri.
  `on load` gibi kit'te karşılığı olmayan olay **dil kelimesi olamaz**; gerekiyorsa std'de "sürüm global'i değişti mi"
  kontrolüyle modcu kodu olarak yazılır, ve kayıt-yükleme sinyali önce oyunda kanıtlanır. Turnusol: kanca = Evet; `on load`
  = Hayır (motor bilmiyor).
- **`class`.** Kirli: derleyicinin önceden bildiği sınıflar (`Camp`, `Quest`, `Lord`). Temiz: `class Ad { alanlar; fn }`
  + `class Ad of <kit türü> where <ifade>` (var olanı sınıfa oturtma, alanlar = slot). Turnusol: Evet.
- **`group`.** Kirli: `group cavalry`, `group archers` (Native takım/bölük adları derleyicide). Temiz: ya hiç kelime değil
  (`list of agent where …` + `for`), ya da kit'in `grc_*` sabitleri değer olarak. Ayrı `group` anahtar kelimesine gerek
  görmüyorum. Turnusol: kelime olarak Hayır; kit sabiti olarak Evet.
- **Derleme zamanı `for` / makro.** Kirli: `generate_lords(10)`, şablon makrosu mekanik adla. Temiz: **üst düzey `for`**
  (bir öğe yerinde) derleme zamanında açılır: `for i in 1..5 { new troop guard_{i} { … } }`; adı yalnız `const`/kit
  listeleri olabilir. Yeni kelime gerekmez (konum anlamı belirler). Turnusol: Evet (C++ `constexpr`, Zig `inline for`).
- **`auto`.** Kirli: `ai = auto`, `layout = auto` (tasarım kararını derleyiciye devretmek), `auto_balance`. Temiz: yalnız
  **derleyicinin kendi kaynağı** için: slot/id/yazmaç numarası (`slot = auto` hiç yazılmaz zaten; varsayılan). Öneri:
  anahtar kelime olarak **almayın**; tür çıkarımı `let` ile zaten var. (Not: sahibinin "uto = Warband AI" sözü bir yapay
  zekâ davranışı değil, kit'in AI işlemleri; kelimesi kitten: `agent.ai_behavior`.) Turnusol: Hayır.
- **`task`.** `wait`'li `fn` yeterli → kelime yok (yukarıda). Turnusol: gereksiz.
- **`migrate`.** Kirli: derleyicinin bildiği dönüşümler (`migrate stamina 100→1000`). Temiz: `on game.start` benzeri tek
  genel blok `migrate from <sürüm> { … }` = "kayıtta lock sürümü <N iken bir kez çalışan kod" — anlamı derleyicinin
  kendi lock'una bağlı (dilin kaydı, mekanik değil). Kanıt yoksa M'ye ertelensin. Turnusol: Evet (Django migration).
- **Okunur takma adlar (`party.praven`).** Kirli: Rust'ta ya da elle yazılmış kit-meta'da Native'e özgü ad tablosu;
  aynı adın iki kayda gitmesi; takma adın davranış taşıması. Temiz: `names.uw` modeli (#14): kitin görünen adından
  türetilir, projeye yazılır, modcu yeniden adlandırır, belirsiz olan atılır, `uw explain` geri çevirir. Sıfırdan modda
  kendi kayıtlarından türetilir — Native'e bağlı değil. Turnusol: Evet.
- **std kütüphanesi.** Kural: std **yalnız UW kaynağıdır** (`crates/uw_core/std/*.uw`), derleyici std'yi adıyla tanımaz
  (bugünkü `STD` sabiti → dizin), modcu dosyası std'yi gölgeler (bugün var: `features/ui.uw`).

**Yalnız `std` olabilecek, derleyiciye giremeyecek kelimeler:** `cooldown`, `timer`, `bar`, `progress`, `label`,
`button`, `list_view`, `table`, `slider`, `checkbox`, `anchor` adları (`bottom_left`…), `sprint`, `stamina`, `stealth`,
`teleport`, `heal`, `respawn`, `spawn_wave`, `cutscene`, `camera_pan`, `fade`, `quest_chain`, `reputation`, `lord`,
`kingdom`, `camp`, `sort`, `shuffle`, `format_number`, `pad`, `split`. Ölçüt: bir **tasarım kararı** (varsayılan değer,
eşik, düzen) taşıyorsa ya da kit'te tek işlemi yoksa → std veya modcu.

## 2C. Dil kelime listesi sözleşmesi (taslak, v1)

**Kural:** Aşağıdaki liste kapalıdır. Listede olmayan her sözcük (a) kitten (ops.json easy adı, `hooks.toml` kancası,
`records/*.toml` tablo/alan, header sabiti), (b) proje dosyalarından (`names.uw`, modcunun `const/var/fn/class/event`),
ya da (c) std'den (UW kaynağı) gelir. Yeni kelime = meclis kararı + bu listede satır + `tests/kit_vocab.rs` tarzı test
(listeyi `lex.rs`/`parse.rs` ile karşılaştırır; bir kelime kodda var listede yoksa test kırılır). Dil sözcüğü kit adıyla
çakışamaz (çakışma testi bugün var: CORE-v0.md:112).

| Grup | Kelime | Genel anlam (mekaniğe değil, hesaba dair) |
|---|---|---|
| Bildirim | `const` | derleme zamanı değeri |
| | `var` | kayıtta kalan değişken; `var <tür>.<ad>` = o türün her nesnesinde alan (slot) |
| | `let` | yerel ad (blokta) / üst düzeyde canlı ad |
| | `fn` | fonksiyon; gövdesinde `wait` varsa akış |
| | `class` (+ `of`, `where`) | kullanıcı türü; `of` = var olan kit türünü genişletir |
| | `event` / `emit` | kullanıcı olayı tanımı ve yayımı |
| | `import` / `pub` | dosyayı kütüphane olarak getir; dışa açık ad |
| Tablo fiilleri | `new` (+ `like`) | 27 tablodan birine kayıt ekle (isteğe bağlı kopya kaynağı) |
| | `extend` | var olan kaydın listesine öğe ekle (seçenek, tetik) |
| | `override` | var olan kaydın alanını/gövdesini değiştir |
| | `wrap` (+ `before`, `after`) | var olan gövdenin önüne/arkasına kod |
| | `disable` | var olan gövdeyi boşalt, yeri koru |
| Olay / zaman | `on` | olaya dinleyici (olay adı kitten ya da `event`) |
| | `when` | dinleyici/dosya için etkinlik koşulu |
| | `every` / `after` / `cancel` | yinelenen / bir kez gecikmeli / iptal |
| | `wait` (+ `until`) | akışı süre/koşul/olay kadar durdur |
| | `while` (+ `in`, `otherwise`) | sürekli koşul bloğu / döngü (konuma göre) |
| Denetim | `if` / `else` | koşul |
| | `for` / `in` / `where` | döngü (üst düzeyde: derleme zamanı açılım) |
| | `break` / `continue` / `return` | döngü/fonksiyon çıkışı |
| İfade | `and` `or` `not` `true` `false` | mantık |
| | `per` | oran birimi (`15 per second`) |
| | `as` | ad verme (`after … as N`) / tür dönüşümü |
| Birimler (bağlamsal) | `second(s) minute(s) hour(s) day(s) week(s)` | süre sabitleri |
| Dil saati (tek istisna, kit dışı) | `mission.time` | dilin kendi saati; kit dışı olduğu belgede işaretli |

Toplam: ~40 sözcük (birimler hariç ~33). **Listeden çıkanlar:** `cooldown` (std), `ui` (`ui.*` → std + kit `overlay`/`presentation`),
`screen`/`menu`/`talk`/`reply` (→ `new <tablo>` kısa yazımı ya da kaldırma; kalırsa listeye "takma" sütunuyla girer, yeni
anlam taşımaz).

**Hata modeli (kelime eklemeden):** derleme hatası = her kit adı/alanı/kanca dönüşü derlemede doğrulanır; çalışma
zamanı başarısızlığı = koşul değeri (`if not agent.is_alive`), istisna kelimesi yok (motor `try_begin` = derleyici işi).

## 3. Yol haritası önerisi

A–O sırası korunur; kırmızı takım iki ekleme ister:
- **A0 (hemen, ~1 tur): Anayasa temizliği.** §2A #2-#5 (cooldown kalıntısı, mesaj, yorumlar, `lib.rs:178`), #10 (`alt`),
  #15 mesajı. Davranış değişmez, test yeşil. Ucuz ve sözleşmeyi kodla uyumlu kılar.
- **A0' "kelime sözleşmesi testi":** §2C listesi `tests/` altında; `parse.rs`'deki her `at_word`/`match word` bu listeyle
  karşılaştırılır. Sonraki her durak bu testi geçmek zorunda — gelecekteki sızıntının kapısı.
- **K4'ü öne çek (C ile birlikte):** `ui.bar`/`ui.text` std'ye taşınması C'nin "kütüphane dosyası" sınavıyla aynı iş;
  K'yı H'ye beklemek İHLAL #1'i aylarca yaşatır. Önkoşul: canlı değer bağlama genel yapısı (B).
- **E1 tasarımına ek madde:** `multiplayer_` öneki (#6) ve `player` yönleri (#7) kit-meta verisine; I durağı (`base: empty`)
  bunlar olmadan açılmaz — sıfırdan modda bugünkü derleyici yanlış şablona tetik yazar.
- **O (v1 kapısı) maddesi:** "Rust'ta Native kayıt adı geçen satır = 0 (test listesi dışında)" ölçüsü (grep ile ölçülür).

## 4. Riskler ve açık sorular

1. **`player` tek nesne genel bir yapıya inebilir mi?** Kapanış: C3 (`class … of`) tasarımında `player`'ı std'de yazmayı
   dene; olmuyorsa veri dosyasında kalır. Deney: `aspects.toml` ile aynı altın testlerin geçmesi.
2. **Şablon hedef seçimi neye dayanır?** Kapanış: `kit-meta/records/mission_templates.toml` alanlarından "oyuncu girişi
   olan şablon" türetilebilir mi? 17 moddan 3'ünde önekle türetme ile karşılaştırma (sapan şablon sayısı).
3. **Kayıt-yükleme sinyali var mı?** `hooks.toml`'da yok. Kapanış: oyun deneyi (CHECKUP): yükleme sonrası ilk
   `ti_before_mission_start`/saatlik tetikte sürüm global'i okunarak tespit. Kanıtsız `on load` önerilmez.
4. **Kısa yazımlar (`menu`, `talk`) kelime enflasyonu mu?** Kapanış: aynı AST'ye indiklerini test et; yoksa kaldır.
5. **VISION:25 "Module System terimi sızmasın" ile "kelimeler kitten" çelişkisi.** Kapanış: sahibine tek soru —
   "takma ad dosyası (`start`→`greeting`) türetilmiş ve görünür olursa yeterli mi?" Önerim evet.
6. **`wait` başlatma/bekleme anlamı** (düz çağrı = başlat): yanlış anlaşılırsa sessiz hata. Kapanış: D8 sınavında iki
   okuyucu (sahibi + ucuz model) aynı kodu doğru tahmin ediyor mu.

## 5. Kırmızı çizgilerim

1. **Rust'ta tasarım varsayılanı yok:** renk, boyut, eşik, düzen, mekanik adı taşıyan hiçbir sabit derleyiciye girmez
   (bugünkü `ui.rs` varsayılanları dahil, v1'e kadar çıkar). Derleyici yalnız motoru ve kendi kaynaklarını bilir.
2. **Kit'te karşılığı olmayan motor olayı/kelimesi uydurulmaz** (`on load`, `disable(native.x)`, `group cavalry`): ya
   kitten, ya modcu/std kodu. Tek istisna listede belgeli dil saati.
3. **Kelime listesi kapalıdır ve testle korunur:** listeye girmeyen sözcük ayrıştırıcıda özel dal alamaz — sadece hata
   mesajı için bile (`cooldown` dersi).
