# S3 — Sadeleştirme meclisinin gündemi

**Ne:** `docs/ROADMAP.md` > S3 meclisinin masaya gelecek maddeleri. Bu belge **karar vermez**; her madde için sorunu
(örnek kodla), DIL_V1'deki yerini, seçenekleri ve P0/Anayasa riskini yazar. Kararlar meclisle `DIL_V1.md`'ye işlenir.
Açılış: 2026-11-29 (DEVIR H3). S1 boşlukları ve S2 tablosunun işaretleri meclisten önce sona eklenir (§ "S1/S2'den gelecek").

**Koltuklar (ROADMAP S3):** dil mimarı, sahibi (kolaylık), kırmızı takım, sınav tasarımcısı.
**Masanın kuralı (ROADMAP S3):** kolaylık **genel** yapıyla gelir; takma ad aynı AST'ye iner; mekanik kelime yok (P0
turnusolu, DIL_V1 §0 ilke 2); "bir anlam, bir yapı" (§0 ilke 3) iki yazımın iki ayrı anlam taşımamasıyla korunur.
**Ölçü:** S2 — v1 hiçbir mekanikte bugünkü UW'den uzun ve zor olmamalı.

Örnek kaynaklar: `docs/meclis/v2/SINAVLAR.md` §5 (babayla veda), DIL_V1 §11 örneği, bugünkü UW'de sahibinin
`examples/alex/features/*.uw` dosyaları (yalnız okunur).

---

## G1 — Kısa yazımlar: `menu` / `talk` geri gelsin mi?

**Sorun.** Bugünkü UW'de tek satır olan diyalog v1'de uzar; sahibinin en çok fark edeceği uzama budur.

```uw
// bugün (examples/alex/features/friend.uw)
talk start -> lord_start "Ah, {player.name}, my friend!" when relation(global.g_talk_troop) > 10
// v1 (DIL_V1 §19 göç tablosu)
new dialog.start -> dialog.lord_start when relation(global.g_talk_troop) > 10 { text = "Ah, {player.name}, my friend!" }
```
Menü için aynı: `menu x { option y "T" { } }` → `new menu.x { new option.y { text = "T"; on pick { } } }`.

**DIL_V1'deki yeri.** §0 ilke 3 (kısa yazımlar bu ilkeyle kalktı), §2 kalkanlar (`menu`, `talk`, `option`, `screen`),
§12 `new`, §19 göç tablosu; KARAR §6 madde 2; DEVIR "Sonra" madde 2 (sahibine sorulacak tek dil kararı).

**Seçenekler.**
- a) v1 olduğu gibi: tek yazım `new <tablo>.<ad>`; uzunluk bedeli kabul.
- b) **Konumsal ana alan:** her tablonun şemasında bir "ana metin alanı" (`text`) varsa `new dialog.start -> dialog.lord_start "…" when c`
  yazılabilsin; aynı AST'ye iner, yeni kelime yok. Kural tablo-genel olur (menü seçeneği, görev metni, eşya adı).
- c) `menu`/`talk` kelimeleri geri, ama yalnız `new` için takma ad (aynı AST); §2 kalkan listesi daralır.
- d) Kısa yazım tek yazım olur, uzun `new dialog…` kalkar.

**Risk.** (c)/(d) ilke 3'e dokunur ve `menu`/`talk` tabloya özgü kelime olur (Anayasa: kelime kitten gelmeli; kit
tablosu `dialog`, `menu`). (b) genel ama "ana alan"ın her tablo için şemada tanımlı olmasını ister (`kit-meta/records/`);
şemada yoksa sessizlik yasağı (§0 ilke 4) gereği hata. P0 riski (b)'de düşük.

## G2 — `troop` / `agent` ayrımı ve `.agent` ile kişi bulma

**Sorun.** Modcu "babam" der; dil iki nesne ister: kayıt (`troop`) ve sahnedeki beden (`agent`). Belgeler bunu iki
farklı biçimde yazıyor, yani bugün bile tutarsız:

```uw
// SINAVLAR §5: modcu kendi bulucusunu yazar
fn _find(t: troop) -> agent { for a in agent where a.troop_id == t { return a }; return none }
let f = _find(troop.alex_father)
// DIL_V1 §11 örneği: hazır özellik varmış gibi
scene_flow = start farewell(troop.alex_father.agent)
```
`troop.<ad>.agent` DIL_V1'de tanımlı değil (§4.7 yalnız `player` için yön verir).

**DIL_V1'deki yeri.** §4.1 nesne türleri, §4.7 `player` (yönler `kit-meta/core/aspects.toml`), §11 örnek; sahibinin
"tek nesne modeli" isteği (bellek: `player.agent`/`troop.player` ayrımı istenmiyor).

**Seçenekler.**
- a) Ayrım kalır, bulucu std'de: `std` içinde `agent_of(t: troop) -> agent`; §11 örneği buna çekilir.
- b) Türetilmiş özellik: her `troop` değerinde `.agent` (sahnedeki ilk canlı ajanı, yoksa `none`) ve `.agents`
  (hepsi, `for … in`); derleyici döngüye indirir. Kahraman olmayan askerde çok ajan olduğundan `.agent` yalnız
  `hero` bayraklı troop'ta mı geçerli?
- c) `player` gibi yön modeli bütün kayıtlara genellenir: tek ad, bağlama göre yön (`aspects.toml` verisi);
  belirsizlikte "which one?" hatası.

**Risk.** (b) ve (c) mekanik kelime değil (her tabloya genel) ama motorda karşılığı tek işlem değil, döngü: maliyet
gizlenir (her karede çağrılırsa). (c) sessiz yanlış yönü riskli; §4.7'deki "which one?" kuralı korunmalı. P0 riski düşük.

## G3 — `== 0` / `== 1` yerine `bool`

**Sorun.** v1'de `bool` var (§4.1) ama örnekler hâlâ sayıyla yazıyor; okunurluğu düşürüyor.

```uw
// DIL_V1 §11 örneği
on mission.after_mission_start when said_goodbye == 0 { … }
wait until vn.open == 0
// SINAVLAR §5 aynı iş
on mission.after_mission_start when not said_goodbye and game.current_scene == scene.village_1 { … }
wait until not vn.open
// bugün (examples/alex/features/stealth.uw, friend.uw)
if now == 1 and seen == 0 { … }        when is_lord(global.g_talk_troop) == 1 and …
```

**DIL_V1'deki yeri.** §4.1 `bool` satırı, §7 `-> bool` fonksiyon, §22 B5 (kit slot/global türü `types.toml`'dan).

**Seçenekler.**
- a) Kural yok, yalnız örnekler `true`/`not` ile yazılır (S4 düzeltmesi).
- b) `bool` ile sayı karşılaştırması (`flag == 0`) uyarı + öneri "write `not flag`".
- c) Koşulda sayı doğruluk değeri (C/Python: sıfır = yanlış): `if seen` sayı için de geçer.
- d) Kit slot/globallerinin bool olanları `types.toml`'da `bool` işaretlenir (ör. kitin 0/1 bayrakları), modcu `== 1` yazmaz.

**Risk.** (c) tür denetimini gevşetir (§4 "bilinmeyen tür = hata" ruhuna ters). (d) veri işi, Kural 4'e uygun ama her
slotun gerçekten 0/1 olduğu kitten kanıtlanmalı. P0 riski yok.

## G4 — Uzun olay adları: `mission.after_mission_start`

**Sorun.** Mekanik türetme (§22 A3: `ti_` ve `on_` atılır, tablo öneki eklenir) kitin adını tekrar eder:
`ti_after_mission_start` → `mission.after_mission_start` ("mission" iki kez). Okunur takma ad bugün yalnız
`names.uw` dosyasında, dilde değil.

**DIL_V1'deki yeri.** §10 olaylar, §22 A3.

**Seçenekler.**
- a) A3 aynen; okunurluk `names.uw` takma adlarıyla (A3) (ör. `mission.start`), modcu ister kullanır.
- b) Türetme kuralına bir adım: tablo öneki adın içinde de geçiyorsa düşer (`after_mission_start` → `mission.after_start`);
  kural mekanik, kitten türetilir, istisna listesi yok.
- c) İki ad da geçerli (kit türevi + `names.uw`), `uw view` ikisini de gösterir.

**Risk.** (a)/(c) "bir anlam, iki yazım" (ilke 3) — takma ad aynı AST'ye indiği sürece meclis kuralı izin veriyor.
(b) kitin adından uzaklaşır; modcu Module System belgesinde `ti_after_mission_start` arayınca bulamayabilir
(`uw view` / hata iletisi kit adını göstermeli). P0 riski yok; Kural 4 (ad kitten) en çok (b)'yi zorlar.

## G5 — Tuş adlarında `key_` öneki

**Sorun.** §22 A2 kit sabitini kit adıyla ister; bugünkü UW'ye göre v1 uzar ve "key" iki kez geçer.

```uw
// bugün (examples/alex/features/story.uw, sprint.uw)
while key.pressed(numpad_6) { … }       key.held(alt)
// v1 (DIL_V1 §10, §22 A2)
on key.pressed(key_numpad_4) { … }
```

**DIL_V1'deki yeri.** §22 A2 (öneksiz yazım hata + "did you mean"), ROADMAP S4 (`key.numpad_8` → `key_numpad_8`).

**Seçenekler.**
- a) A2 aynen (tek yazım, kit adı).
- b) **Türe göre sabit:** parametrenin kit türü belli ise (tuş, `prsntf_*`, `mtf_*`, `itp_*` aileleri) önek düşebilir
  (`key.pressed(numpad_4)`); derleyici aileden tamamlar. Genel kural, bütün sabit ailelerine aynı.
- c) Her iki yazım geçerli, `uw fmt` birine çevirir.

**Risk.** (b) genel ve P0 uyumlu; ama iki ailede aynı son ad varsa (çakışma) hata gerekir ve parametrenin ailesi
atlas'ta işaretli olmalı (veri işi). A2'nin "iki yazım" gerekçesi (b)'de tek anlamla korunur mu: meclis tartışır.

## G6 — Sahibinin önerisi: sondaki `;` ve kopyala-yapıştır sağlamlığı

**Sahibinin sözü (2026-11-29, özet).** Satır sonunda `;` C++ gibi serbest olsun; kopyala-yapıştırda girinti/boşluk
kaybı kodu bozmasın.

**Bugün DIL_V1'de olan.** §1: deyim ayırıcı satır sonu **ya da** `;`; bloklar `{ }`; girinti anlamsız (Python gibi
değil). Yani girinti kaybı zaten kodu bozmaz.

**Açık kalan iki soru.**
1. **Sondaki `;`:** `a = 1;` satır sonunda — boş deyim mi, izinli mi, uyarı mı? §1 bunu açıkça söylemiyor.
2. **Tek satıra birleşmiş kod:** yapıştırma satır sonlarını yutarsa:
   ```uw
   var seen = 0 every 0.5 seconds { if seen == 0 { display.message("x") } seen = 1 }
   ```
   §1'e göre aynı satırda iki deyim `;` ister; bu satır hata verir. Ayrıca `//` yorumu satırın geri kalanını yutar ve
   blok yorumu yok (§1): birleşmiş kodda yorumdan sonrası sessizce kaybolur.

**Seçenekler.**
- a) Sondaki `;` serbest ve anlamsız (sessiz); birleşik satır hata + "insert `;`" önerisi.
- b) **Lua modeli:** deyimler arasında ayırıcı hiç zorunlu değil (gramer belirsizlik çıkarmıyorsa); `;` her yerde serbest.
  Satır-devamı kuralı (§1: ikili işleç/virgül/açık parantezden sonra satır sonu yutulur) aynen kalır.
- c) (a) + `uw fmt`: birleşik kodu satırlara geri açar.
- d) Blok yorumu (`/* */`) eklenir ki birleşmiş satırda yorum kodu yutmasın.

**Risk.** (b) gramer işi: `-x` gibi önek işleçlerinde ve satır başı işleçte (`a` ↵ `- b`) belirsizlik var; EBNF (§3)
ve B0 ayrıştırıcı testleri gerekir. (d) yeni sözcük yapısı (kelime değil); P0/Anayasa riski yok. Hiçbir seçenek
mekanik kelime getirmez.

---

## S1/S2'den gelen maddeler (2026-12-02 — `STRES_LND.md` ölçümü)

S1 (113 mekanik: 95 tam, 6 kısmen [dış varlık/motor], 2 motor sınırı, 3 doğrulanmadı, 7 kapsam dışı — **0 dil tavanı**)
ve S2 (M1–M10 üçlü ölçüm) sonucunda mevcut G1–G6'ya eklenen 3 somut gündem maddesi:

## G7 — Bildirimsel HUD (`ui.bar` / `ui.text`) yerine `std.ui` sunumu uzuyor (S2: M7, M8, M10)

**Sorun.** Bugünkü UW'de bir enerji çubuğu (`examples/alex/features/stamina.uw`) 8 satır, 4 durumlu gizlilik yazısı
(`stealth.uw`) 24 satırdır ve tek ortak HUD sunumuna otomatik derlenir. `DIL_V1.md` §19 `ui.bar`/`ui.text` sözdizimini
kaldırıp `import std.ui` + `new presentation` modeline geçirir; fakat v1'de kapanım (closure) veya kayıt-zamanı HUD
kancası olmadan modcu `on load` + `on run` yenileme iskeletini elle kurmak zorundadır (M7 ve M10 bugünkü UW'den uzuyor).

**DIL_V1'deki yeri.** §9 (`std` sıradan UW kaynağı), §12.1 `new presentation`, §19 göç tablosu (`ui.bar` → `std.ui`).

**Seçenekler.**
- a) `std.ui` içinde sade bir `hud` modülü (v1 `on mission.after_mission_start` + `fn` değeriyle §7): modcu
  `hud.add_bar(…)` / `hud.add_text(…)` yazar, sunumu `std.ui` yönetir (yeni dil kelimesi yok, %100 kütüphane).
- b) `new presentation` içinde genel bildirimsel alt kayıt şekeri (tüm sunumlara genel, yalnız HUD'a değil).
- c) Eski `ui.bar` / `ui.text` sözdizimi korunur.

**Risk.** (c) Anayasa/ilke 2'ye ters (özel UI kelimesi). (a) sıfır yeni kelimeyle hem Anayasa'yı korur hem de M7/M8/M10'u
bugünkü UW kadar kısa tutar; yalnız `fn` değerinin (§7) veya alan referansının her kare değer okuyabilmesi gerekir.

## G8 — Sürekli koşulda `otherwise` yokluğu (`while c { } otherwise { }`, S2: M10)

**Sorun.** Bugünkü UW'de `examples/alex/features/sprint.uw` 10 satırda `while key.held(alt) and … { … } otherwise { player.speed_modifier = 100% }`
yazar. `DIL_V1.md` §19 madde düzeyi `while`'ı `when c { every frame { } }` olarak taşır, ancak `when` bloğunun `else` /
`otherwise` dalı yoktur; modcu `every frame { if c { … } else { … } }` yazmak zorundadır.

**DIL_V1'deki yeri.** §10 (`when`, `every`), §19 göç tablosu.

**Seçenekler.**
- a) `every frame { if c { … } else { … } }` tek yazım olarak kalır; §19 göç tablosu `while … otherwise` satırını buna
  yönlendirir (yeni kelime yok, 1 satır fark).
- b) `when c { … } else { … }` genel koşul bloğu eklenir (dinleyiciyi iki karşıt koşulda tutar).

**Risk.** (a) en sade ve sıfır sürprizli (çünkü `else` içinde başka `on` olayı yazmanın anlamı belirsizleşebilir). (b) yalnız
iki karşıt `when` üretir ama okunurluk avantajı sınırlı. P0 riski yok.

## G9 — Kayıt bayraklarında kit `const fn` / bit paketi çağrıları (`spr_use_time(1)`, S1: M6 + `KNOWLEDGE.md:132`)

**Sorun.** Amiral gemisi modda (`examples/company`) ve L&D etkileşimli sahne prop'larında (S1 8.2/8.8/9.3) kitin
`spr_use_time(1)` gibi bit kaydıran sabit fonksiyonları kayıt başlığında (`flags = [...]`) çağrılamıyordu; modcu ham
`268435456` (`1 << 28`) yazmak zorunda kaldı.

**DIL_V1'deki yeri.** §12.1 `new` (`flags = [...]`), §13 `const fn`.

**Seçenekler.**
- a) §13 `const fn` zaten derleme zamanında çalışır: `std` veya kitten üretilen sabit yardımcılar (`spr_use_time(n)`,
  `sokf_*`, `itp_*` bit birleştiricileri) `flags = [...]` içinde serbestçe çağrılır; derleyici bit-OR ile birleştirir.
- b) Bit birleştirme yalnız `|` işleciyle yapılır; `spr_use_time` kitteki sabite sabit fonksiyon olarak `kit-meta`'dan gelir.

**Risk.** (a) tamamen genel (`const fn` + kayıt alanı), sıfır mekanik kelime, P0 uyumlu; `E` durağı öncesi §12.1'e bir
cümlelik netlik notu yeter.
