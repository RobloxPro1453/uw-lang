# UW ile mod yazmak

UW Pascal'a benzer, İngilizce gibi okunur. Buradaki her örnek, derleyicideki her değişiklikte derlenip denenir.
(Eski `{ }` ve `fn` yazımı: [UW_KILAVUZU.md](UW_KILAVUZU.md).)

## Başlangıç

{{1}}

Sırasıyla: oyunun tamamını okunup değiştirilebilir yazı olarak açar, hata var mı bakar, menüleri ve günleri oyunu
açmadan oynatır, bir robota oynatıp kusur arattırır, modu derleyip oyunun Modules klasörüne koyar.

Kendi dosyalarını klasörün istediğin yerine, istediğin adla koy; sonu `.uw` olsun yeter. Hiçbir yere kaydetmen gerekmez.

## İlk değişiklik

{{2}}

`extend` oyunda zaten olan bir şeye ekler. Onsuz yazarsan yeni bir şey yaparsın:

{{3}}

- `:=` değer verir, `=` ikisi aynı mı diye sorar, `<>` farklı mı diye.
- Yazılar `'` arasında durur. İçindeki `{ }` bir değeri gösterir.
- `begin … end;` birkaç satırı bir arada tutar; tek satıra gerekmez.
- `//` not düşmek içindir.
- Adlar bitişik yazılır: `Praven`, `SwadianFootman`, `Player`. Büyük küçük harf derleyici için fark etmez.

## Değerler

{{4}}

Sayılar tamsayıdır: `div` böler, `mod` kalanı verir. `var`da verilen değer yeni oyun başlarken konur; mod eklenmeden
önce kaydedilmiş oyunda 0'dır.

`var motto: text;` yazı tutar, kayıtta da kalır: `motto := 'Yaşasın {Player.name}!';`. Bütün modun tek değişkenidir; liste
ya da `record` alanı olamaz. İki yazı karşılaştırılamaz, oyunda yolu yok: yanında bir sayı ya da şey tut.

Menünün yazısı menü açılırken hazırlanır. Bir seçenek onu değiştiriyorsa `OldMill.jump;` ile bitir.

Tek `const` altına birkaç sabit, tek ad altına birçok sayı koyabilirsin:

{{5}}

Oyundaki şeylere `record` ile kendi alanlarını ekle:

{{6}}

## Karar vermek ve tekrarlamak

{{7}}

`break` döngüden çıkar, `continue` sıradakine geçer, `return` yordamı bitirir. `for n := 1 to 3` 1, 2 ve 3'ü
alır; `for n in 0..3` sonuncuyu almaz: 0, 1, 2.

## Kendi sözcüklerin

{{8}}

`procedure` iş yapar, `function` cevap verir. İlk değeri öne de yazabilirsin: `Player.reward(100)`.

## Zaman ve olaylar

{{9}}

`game.currentDay` ilk gün 0'dır. Gün saklayan bir değişken henüz değer almadıysa -1 ile başlasın.

## Ekranlar

{{10}}

Yukarıdan aşağı konabilecekler: `label` yazı, `button` düğme, `link` tıklanan yazı, `image` resim, `portrait` yüz,
`slider` sürgü, `number` sayı kutusu, `bar` çubuk, `checkbox` işaret kutusu, `choice` seçenek, `edit` yazı kutusu,
`list` liste. Her parçanın arkasına `at (x, y)`, `size`, `color`, `tip`, `when` yazılabilir. Ekran 1000 eninde, 750
boyundadır; (0, 0) sol alttır. `hud` da aynı yazılır, sen oynarken ekranda kalır.

{{11}}

`list` her şey için bir satır yapar ve kayar; satırın içinde `at`in ardından gelen tek sayı soldan uzaklıktır. `slider`,
`number`, `checkbox` ve `choice` adını verdiğin değişkeni değiştirir; `choice`ta ilk seçenek 0'dır. `edit Player.name;`
oyuncuya bir ad yazdırır.

Neyin nerede duracağını saymana gerek yok:

{{12}}

- `column begin … end;`: art arda gelen sütunlar yan yana durur, eni paylaşır. `width 300` birine kendi enini verir,
  `left` parçalarını sol kenarından başlatır.
- `row begin … end;`: tek tek parçalar yan yana.
- `page 'Ad' begin … end;`: art arda gelen sayfaların sekmeleri olur. İlk açılan birincisidir; seçilen sayfa, ekran açık
  kaldıkça seçili kalır.
- Sütunda ve sayfada `list` üstündekinin altına yerleşir; boyu 300'dür, `size (400, 200)` ile değişir.
- `by place.prosperity` en yükseği başa koyar, `by 0 - place.prosperity` en düşüğü. `under 'Town'` satırların o parçasının
  üstündeki başlıktır; `empty 'There are none.'` hiç satır yokken görünür.

Aynı anda en çok iki liste görünebilir. Ekrandan taşan ya da listenin üstüne binen parça, satırıyla söylenir.

Uzun yazı, çevresine bir çerçeve ve yazılacak bir kutu:

{{13}}

- `panel begin … end;` içindekilerin arkasına çerçeve çizer; yer kadar ya da `width 600` enindedir, `color silver` zeminidir.
- `heading` daha büyük bir `label`dır.
- `label '…' width 540` alt satırdan devam eder. `height 60` ile boyu bundan fazla olmaz, uzun yazı kayar.
- `edit watchword;` oyuncuya modun bir `text` değişkenini, `edit Player.name;` bir adı yazdırır. Ekran açıldığında ne varsa
  onu gösterir.
- `background := …;` her şeyin arkasındaki resimdir. `LoadWindow` (bir şey demezsen) ve `CbUiMain` bütün ekran içindir;
  ötekiler kendi boylarında çizilir.

Açık ekrandaki her şey değişkenlerini kendiliğinden izler: yazı, renk, ipucu, yer, resim. Resim değişince ekran baştan
kurulur, içindeki liste başa döner. Yalnız `choice`un yazıları değişemez; o da söylenir.

## Yeni şeyler

{{14}}

`like` ötekinin her şeyiyle başlar; yalnız farklı olanı yaz. Başka neler yazılabildiğini görmek için oyunun kendi
dosyalarından birini aç (`troops/`, `items/`).

## Görevler

{{15}}

- `start` görevi görev defterine yazar; ayraçların içinde onu kimin verdiği durur. Kimse vermediyse `FindTheRing.start;`
  yaz ya da görevin içinde `giver := KingHarlaus;` de.
- `finish`, `reward` (dinar) ile `experience` kadarını verir ve `on finish do` altındakini yapar. `fail`, `on fail do`
  altındakini yapar; `days` bitince de aynısı olur.
- `note` görev defterinde bir satır gösterir; sonraki onun yerine geçer. `FindTheRing.note(2, '…')` ikinci bir satırdır,
  en çok 4 satır olur.
- `FindTheRing.active` sürüp sürmediğini, `FindTheRing.daysLeft` kaç gün kaldığını söyler.
- Süren bir görevi yeniden başlatmak bir şey değiştirmez; sürmeyeni bitirmek de öyle. Bitince yeniden başlayabilir.
- Yalnız `name` zorunludur. Görevin `group`'a ihtiyacı yoktur: o yazılırsa günleri görev değil oyun sayar.

## Konuşmak

{{16}}

Konuşma `close` ile ya da söylenecek bir şey kalmayınca biter. Arkasında `:` olan ad, geri dönülecek bir yerdir; `if`
ne söyleneceğini seçer:

{{17}}

- `with` kiminle konuşulduğunu söyler: bir asker ya da bir birlik türü (`with partyTemplate.looters`). Kendi tek bir
  birliğin için `when game.encounteredParty = myCaravan;` yaz.
- Bir `reply` ya da `say` ne yapıyorsa onun altında, sonra söylenenlerin arasında durur.
- Alt alta birkaç `say … when …;` de bir seçimdir: ilk uyan söylenir. Sonuncusunda `when` olmasın; hiçbiri uymazsa
  konuşma takılır.
- Yer adları (`questions:`) yalnız kendi konuşmasında geçer. `goto` başka bir konuşmaya da gider: `talk Business;`
  için `goto business;`.

## Savaşta

{{18}}

Her dövüş türü `missions/` içinde ayrı bir görevdir; istediklerine `extend` ile ekle.

## Denemek

Sonu `.play` olan dosya bir denemedir. `uw test` hepsini çalıştırır, sonra modun içine bir robot salar.

{{19}}

| `.play` dosyasında | |
|---|---|
| `menu Ad`, `camp`, `go praven`, `talk king_harlaus` | bir yere git, biriyle konuş |
| `pick "içinden sözler"` | seçenek, cevap ya da ekranda tıklanacak şey; listede `pick "Satırın adı: sözler"` |
| `put 2 50` | ekrandaki ikinci şeye değer ver |
| `wait 5 days`, `wait 3 hours` | haritada zaman geçer; bunun için menüden çıkılır |
| `ride praven`, `peace on` | saat saat yol alır, yakalanabilirsin; `peace on` iken peşine düşen olmaz |
| `fight`, `press r`, `hold left_shift`, `wait 5 seconds` | savaşta: sonuna dek dövüş, tuşlar, süre (gerçeğinin kaba bir taklidi) |
| `run Ad 5 Swadia` | kendi yordamlarından biri |
| `set gold 500`, `set $degisken 3` | bir şeyi değiştir |
| `expect gold = 505`, `expect $degisken >= 3` | `=`, `!=`, `<`, `>`, `<=`, `>=` |
| `expect text "…"`, `expect no text "…"` | ekranda ne yazdı |
| `expect option "…"`, `expect no option "…"` | ne seçilebiliyor |
| `expect menu = Ad` | neredesin |

Sonra robot kendi başına oynar. Her seçimi yapar, her konuşmaya cevap verir, ekranlarındaki her şeyi kullanır,
görevlerinde sordukları tuşlarla dövüşür, işlerini başlatıp bitirir, günleri geçirir. En sonunda sayar:

```
  mill.uw: line 48
    what happens every 24 hours: something is divided by zero
    to see it, in `uw play`:
      menu camp
      2   # Borrow 100 denars.
      wait 1 days

What you wrote, and how much of it the robot reached:
  options          3 of 4
  quests           3 of 3
  timers           1 of 1

Yours, but not reached (nothing led there, or its condition never held), so nothing is known of it:
  mill.uw: line 32: option NeverThere 'Nobody sees this.' when owed = 7 do
```

"Reached" o kodun çalıştığını söyler, istediğini yaptığını değil: onu yalnız `expect` satırları gösterir. Robotun
ulaşamadığı yere sen bir `.play` dosyasıyla ulaşabilirsin. Her seferinde aynı biçimde oynar; `uw test --longer 3` üç kat
uzun oynatır.

`uw test`in *Not verified* altında saydıkları oyunun dışında bir şey yapmaz: onlara oyunun içinde bak.

## Bütün örnekler

`uw add` küçük, bitmiş parçaları listeler: banka, kervan, feribot, arena dövüşleri. `uw add bank` birini moduna kopyalar;
okur, değiştirirsin. Hepsi [pieces/](../../pieces/README.md) içinde.

`uw explain Praven` bir adın ne olduğunu ve nerede kullanıldığını söyler. `uw words gold` bir konuyla ilgili sözcükleri bulur.
