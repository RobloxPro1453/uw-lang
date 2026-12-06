# Büyük Meclis 2 — Evre 3 çatışma tablosu (başkan, 2026-11-29, 2. pencere)

> Kaynak: `E2/1..8` (kör öneriler), `E3/1,3,4,6-sorgu.md` (çapraz sorgu: 1→2,3 · 4→5,1 · 6→7,8 · 3→4,6).
> Perspektif Anayasası: Module System = Assembly, UW = Python; derleyiciye mekanik kelime yok; motor adları kitten.

## 0. Çapraz sorguda ortaya çıkan yeni kanıt (başkan doğruladı)

- **K3 (yeni canlı hata, koltuk 3):** `examples/alex/slots.lock:19` `[party] mill = 250`; kit `module_constants.py:540`
  `slot_town_trade_good_prices_begin = 250`, `module_scripts.py:3742-3745` slot = 250 + (eşya − `trade_goods_begin`).
  Köyde değirmen kurmak o köyün ilk ticaret malının fiyat çarpanını ezer; kayda gider. `highest_slot` (`lower/mod.rs:538`)
  yalnız adlı `slot_<tür>_*` sabitlerini sayıyor, `begin + ofset` dizilerini görmüyor.
- **K1 sınırı:** ilişki dizisi `trp_heroes_end` (463) ile biter (`module_constants.py:950-953`); UW `uwlist_*` 162..253 içinde.
- **K2 ağırlaştı:** `module_scripts.py:18580` Native `pos63`'ü bloklar arası kalıcı tutuyor ("Do not change pos63 until
  quest is accepted").
- **Hardwired eksik:** bütün animasyonlar (`module_animations.py:77`), 15 diyalog durumu (`process_dialogs.py:68`),
  menü 1 `start_phase_2` `kit-meta/hardwired.toml`'da yok.
- **`uwstore_*` deposu motorda güvenli (şartlı):** kitin `temp_array_*` deyimi (`module_troops.py:1788-1791`); şart: depo
  askerleri tablonun en sonunda, Native `*_end` işaretlerinin arkasında.

## 1. Uzlaşılanlar (masaya gitmez; başkan kararı, E3'te ≥3 koltuk aynı yere vardı)

| # | Konu | Karar | Taraflar |
|---|---|---|---|
| U1 | Koşullu sistem | Tek yapı **`when`**: dinleyiciye (`on … when c`) ve bloğa (`when c { on…; every… }`). `system`, `active`, `in mission_template` kelimeleri yok. `when mission.template == mission_template.x` derleme zamanında çözülürse tetik yalnız o şablona konur (`MissionTarget::Named`) — iyileştirme, anlam değişmez. `when` koşulu yan etkisiz (denetlenir). | 1,3(sorgu),5,6,7,8; 2 ve 3'ün kör önerileri bırakıldı |
| U2 | Etkinlik = import | Yalnız `main.uw` ve import zinciri derlenir; bir dosyanın dinleyicileri dosya import edilince etkinleşir. Kütüphane dosyası olay dinlemeyebilir. | 1,4,5,8 |
| U3 | `while` | **Yalnız döngü** (deyim). Madde düzeyi "sürekli" `while` kalkar; yerine `when c { every frame { } }` (`frame` birim listesine). Eski yazım derleme hatası + öneri (sessiz çeviri yok). `while c max N` sınırı; yazılmazsa varsayılan sınır (Deney: döngü donma sınırı). | 1,2,6(sorgu),4(sorgu); 5 şerhli |
| U4 | `break`/`continue`/erken `return`/`return` döngüden | Var; Native `#break` deyimi + bayrak (G12). | hepsi |
| U5 | Derleme zamanı | **Madde düzeyinde `for`/`if` = derleme zamanı** (yeni kelime yok); kimlik şablonu `troop.guard_{i}` yalnız orada; `const`, `const fn`; gövde içi açılım `inline for` / `inline fn`. `comptime` ve makro yok. | 1,2,4,7; 5 şerhli ("LLM zorlanır" → hata metniyle karşılanır) |
| U6 | Kayıt bildirimi | `new <tablo>.<ad> [like <yol>] { alan = UW ifadesi }`, 27 tablo, `like` isteğe bağlı ve **yalnız başlıkta**; alanlar `kit-meta/records/*.toml` şemasından; şemaya `default` sütunu (kitten); `raw` alanlar tiplenir. Ham metin gövde ve `uw_syntax` köprüsü (`core_build.rs:282-295`) kalkar. | 1,2,4,5,7 |
| U7 | Görev şablonu | Ayrı anahtar kelime yok: `new mission_template.x { flags…; entries = [ {…}, … ]; on agent_hit(…) {…} }`; iç içe `{}` = alt kayıt (şemaya `spawn_records` alt şeması); gövdedeki `on/every` yalnız o şablonun tetik listesine. | 1,4(sorgu),7; 3 kabul |
| U8 | Yazmaç | Native'in kullandığı yazmaç "boş" sayılmaz. Önce Deney: `s68+`/`pos64+` motorda var mı; varsa UW havuzu oraya; yoksa kitten ölçülen havuz + çağrı grafiğine göre statik pencere + yalnız Native ortasında koşarken sakla/geri yükle. `s64-67`, `pos63` her durumda yasak. Havuz taşarsa derleme hatası. Özyinelemeli fn'de metin/konum yereli hata. | 1,2,3,6 |
| U9 | Bellek kuralı | (a) UW'nin kendi verisi (liste, `class`, metin listesi, `wait` çerçevesi) → `uwstore_<n>` gizli askerleri, **sütun düzeni** (struct-of-arrays), slot 0'dan, tablonun en sonunda; (b) gerçek nesne alanı (`var troop.x`, `var party.x`) → taban = kit taramasının o tür için bulduğu en yüksek yazılabilir slot + 1 (adlı sabitler ∪ `begin + max ofset`, ofset aralığı kitten); `kit-meta/slot_bases.toml` (üretilmiş); (c) test: "UW ataması Native aralığına düşmez". Satır-şeridi (stride) reddedildi. | 3,6 (sorgu), 1,2 uyumlu |
| U10 | A0 acil durağı | Tek durak iki şerit: **A0-a** K1+K2+K3+hardwired eksikleri+olay-tablo eşlemesi (G6); **A0-b** Anayasa metin temizliği (`cooldown` kalıntısı, `lib.rs:178` yorumu, `alt` takma adı, mesajlar) + kapalı kelime listesi testi. Ortak kapı: "Rust'ta Native adı = 0" + "UW ataması Native aralığında = 0". | 3,6,7 |
| U11 | Olay–tablo eşlemesi | `on` olayının hangi tabloya ait olduğu `header_triggers.py` "can only be used in" yorumundan atlas verisine; yanlış yerde derleme hatası. | 1,3 |
| U12 | Kapalı kelime listesi | Dil kelimeleri kapalı liste + `tests/` sözleşme testi; listede olmayan sözcük ayrıştırıcıda özel dal alamaz. `on load` vb. uydurma olay yok. | 7; 1,3,6 kabul |
| U13 | Kayıt sözleşmesi | `.lock` ailesi yalnız büyür; `.lock` yoksa ama önceki derleme varsa hata; yeniden adlandırma `uw rename` ile; kayıt etkisi raporu her derlemede. Yükleme göçü Native'in `$bug_fix_version` deyimiyle; `migrate` kelimesi önkoşullu (aşağıda M4). | 3,6 |
| U14 | Test katmanı | Çekirdek altın test (`uw_core/tests/golden`), **`uw_sim`** (oyunsuz yorumlayıcı), kit derlemesi, belirlenimcilik (iki derleme bayt aynı); sınav "geçti" yalnız oyunda. Gerileme setine 6. adım S1 (derle-değiştir-yükle). | 2,6,8 |
| U15 | Sessizlik yasağı | Yok sayılan bayrak, import edilmemiş dosyadaki `on`, hiç tetiklenmeyecek olay, eski sözdizimi = hata/uyarı. `uw build --debug` çekirdekte, koşul parçalama (yalnız yan etkisiz ifadede), `uw log`. | 5; hepsi kabul |

## 2. Açık çatışmalar → Evre 4 masaları

### M1 — `wait` / akış (masa)
| Soru | Taraf A | Taraf B | Kanıt / not |
|---|---|---|---|
| Akış nasıl bildirilir | `-> task` imzada (1 kör) | içinde `wait` geçen fn kendiliğinden akış (1 sorgu, 7, 6) / `flow fn` (2, 8) | 1 kendi önerisini bıraktı |
| Nasıl çağrılır | düz çağrı başlatır (7) | `start f()` / `wait f()` zorunlu, düz çağrı hata (1 sorgu, 2, 6, 8) | 6: sessiz başlatma ikinci başlatmayı gizler |
| İkinci başlatma | yeniden başlat (5, bugünkü `after`) | derleme zamanında `restart`/`ignore` seçimi zorunlu (6) | — |
| Çok örnek | `task[16]` (1 kör) | `max N` (1 sorgu, 2) | tek sınır kelimesi `max` |
| İptal | `stop h` / `stop all f` (2) | `h.cancel()`, `f.cancel_all()` (1) | — |
| Yereller | adım globali (3, 6) | `uwstore` slot çerçevesi `base + k*W + j` (2, 1) | 3 globalli tek örnekli |
| Metin/konum `wait`'i geçer mi | geçmez (1 sorgu, 2, 3) | — | v1 dürüst sınırı |
| Kayıt | görev içi: görev sonunda iptal, "baştan oynar" (VISION:42); harita: kuşak/sürüm parmak izi, değişirse iptal + günlük (2 `flows.lock`, 6 `waits.lock`) | — | tek dosya adı seçilmeli |
| `every`/`after` | `wait`'in şekeri olarak yeniden yazılır (1, 2) | bugünkü gibi kalır | davranış testleri aynı kalmalı |
| `wait <olay>` | var (1, 7) | yok (v1 dışı) | kullanıcı `event` ile bağlı |

### M3 — Native ezme ve `game_*` (masa)
| Soru | Taraf A | Taraf B | Kanıt / not |
|---|---|---|---|
| Fiil sayısı | tek `override` + `native()` (1, 4 sorgu, 3 sorgu); üst düzey tek `native()` = prepend/append bölme, aksi kopya (1 sorgu) | üç fiil `override`/`wrap{before after}`/`disable` (2, 6, 7, 5) | runtime ilkeleri hazır (`uw_runtime.py:105-123,257`) |
| Kapatma | `override X when false` (4 sorgu) / boş gövde (1 kör) | `disable X` (2,5,6,7) | boş gövde alan düzeyi anlamla çelişir (4 sorgu) |
| Kanca yolu | `override script.game_X` (1, 4) | `override game.X` (3) | tek yol modeli vs okunurluk |
| `on game.X` | yalnız dönüşsüz kancada ekleme; dönüşlüde hata + öneri (3, 4) | `on game.X -> T` dönüşlü (6, 7, 8) | iki dinleyici dönüş = hata (hepsi) |
| `return` kanalı | hooks.toml'daki bütün kanallar (Native gibi `reg0` + `set_trigger_result`) Deney 5'e dek (1, 3) | yalnız birincil kanal | G8 |
| Diyalog satırı kimliği | `dialog.<durum>[n]` (1, 2) / `dialog.start.12` (5) / `#n` (6, 7) + içerik parmak izi (hepsi) + metin seçici `dialog.start["…"]` (1) | — | kimlik + parmak izi `native.lock` |
| Boş tabanda eksik `game_*` | kitin en basit değeri (4) | I1 deneyine dek Native gövdesi (3) | 3: "en basit değer" uydurma |
| `menu`/`screen`/`talk` | kısa yazım kalır (5, 8) | `new <tablo>` tek biçim, `screen` → `presentation` (7) | aynı AST'ye inme testi |
| Hardwired yer tutucu | Native kaydının kopyası (4 kör) | asgari geçerli kayıt (şema default) (3) | kopya Native bağımlılığı sızdırır |

### M4 — Tür, değer, nesne, bellek (masa)
| Soru | Taraf A | Taraf B | Kanıt / not |
|---|---|---|---|
| Sayı | yüzeyde `int` + `number` (1) | yüzeyde tek `number`, içte `Num(Scale)` (2, 5, 7, 8) | ×1000 sessiz hataları (E1/02) |
| Kullanıcı türü | `class` (+`fn(self)` şekeri, kalıtım yok) (1, 7) | `record` yöntemsiz (2, 5) | "record" 27 tablonun "kayıt"ıyla çakışır (1 sorgu) |
| Var olanı genişletme | `extend troop { }` / `var troop.x` (1) | `class Lord of troop where …` (7) | — |
| Kalıcı konum | `var p: pos` = 4 slot (x,y,z,rot_z) (1) | kalıcı `pos` yasak, açık sayı sütunu (2, 6) | Anayasa 3 (eziyet derleyicinin) vs kayıp görünürlüğü |
| Demet | çok dönüş + açma (hepsi); kalıcı sayı demeti (6 sorgu) | — | — |
| Bool adı | `bool`/`true/false` (1, 7) | `yesno`/`yes/no` (8) | — |
| Metin | üç katman: geçici (havuz), kalıcı tekil (gizli asker adı), kalıcı çoğul (gizli asker aralığı, `max N`) (1,2,3) | — | kalıcılık deneyle (B1.8) |
| `group` / adlı küme | `group lords: troop` (4) | yok; `list of … where` (7) | Native aralıkları (`kingdoms`) |
| `player` | tek nesne, yönleri veri dosyasında (5, 7) | — | `lower/mod.rs:968-1000` |
| Üst düzey `let` | canlı ad (property) (5) | madde düzeyinde çalışma yok (1) → yan etkisiz bildirim (4 sorgu sentezi) | — |
| Görünürlük | `_` öneki (1, 5) | `pub` (7, 8) / hepsi açık (2) | — |
| `migrate` | `migrate from N {}` (1, 7) | önkoşul: kayda yazılan `$uw_save_schema` + S1 deneyi (6) | — |

### M5 — Durak sırası (başkan karar verir, masa açılmaz; Evre 5 ayrıntılandırır)
Önerilen sıralar: 1 sorgu: **A0 → B0 → B → C (kayıt gövdesi + H6 dahil) → M1 deneyi → E → D**; 2: A→B→C→E→D; 3: A0, M1
D/E'den önce, H6 C'ye; 4: I0 (kayıt literal'i) C ile paralel, J4 I'yla; 5: A6 (araç) A'nın ilk işi, E'nin küçük dilimi D'den
önce; 7: K4 (`ui.bar` std'ye) C ile; 8: A8 `uw_sim`. **Uzlaşı:** E D'den önce (1,2,3,5); A0 en başta (3,6,7); B0 (1,2).
