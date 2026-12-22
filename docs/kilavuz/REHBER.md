# UW ile mod yazmak

UW Pascal'a benzer, İngilizce gibi okunur. Buradaki her örnek, derleyicideki her değişiklikte derlenip denenir.
(Eski `{ }` ve `fn` yazımı: [UW_KILAVUZU.md](UW_KILAVUZU.md).)

## Başlangıç

```text
uw new mymod          the whole game as text you can read and change
cd mymod
uw check              are there mistakes?
uw play               play its menus, talks and days here, without the game
uw test               a robot plays it and looks for faults
uw build              make the mod and put it in the game's Modules folder
```

Sırasıyla: oyunun tamamını okunup değiştirilebilir yazı olarak açar, hata var mı bakar, menüleri ve günleri oyunu
açmadan oynatır, bir robota oynatıp kusur arattırır, modu derleyip oyunun Modules klasörüne koyar.

Kendi dosyalarını klasörün istediğin yerine, istediğin adla koy; sonu `.uw` olsun yeter. Hiçbir yere kaydetmen gerekmez.

## İlk değişiklik

```uw
extend menu Town;
begin
  option 'Give a coin to a beggar.' when Player.gold > 0 do
  begin
    dec(Player.gold, 1);
    message('"Bless you!"');
  end;
end;
```

`extend` oyunda zaten olan bir şeye ekler. Onsuz yazarsan yeni bir şey yaparsın:

```uw
menu OldMill;
begin
  text := 'The wheel has not turned for years. You have {Player.gold} denars.';

  option 'Search the sacks.' do
  begin
    inc(Player.gold, 5);
    message('Five denars, and a lot of flour.', gold);
    Town.jump;
  end;

  option 'Leave.' do
    Town.jump;
end;

extend menu Town;
begin
  option 'Walk to the old mill.' when currentTown = Praven do
    OldMill.jump;
end;
```

- `:=` değer verir, `=` ikisi aynı mı diye sorar, `<>` farklı mı diye.
- Yazılar `'` arasında durur. İçindeki `{ }` bir değeri gösterir.
- `begin … end;` birkaç satırı bir arada tutar; tek satıra gerekmez.
- `//` not düşmek içindir.
- Adlar bitişik yazılır: `Praven`, `SwadianFootman`, `Player`. Büyük küçük harf derleyici için fark etmez.

## Değerler

```uw
const rent = 20;

var
  daysToGo: integer := 10;      // the whole mod shares these, and a saved game keeps them
  goal: Town;
  paid: boolean;

procedure CountDown;
var
  half: integer;                // only here
begin
  dec(daysToGo);
  half := daysToGo div 2;
  paid := Player.gold >= rent and daysToGo > 0;
  if not paid then
    message('{half} days, and you owe {rent} denars.', red);
end;
```

Sayılar tamsayıdır: `div` böler, `mod` kalanı verir. `var`da verilen değer yeni oyun başlarken konur; mod eklenmeden
önce kaydedilmiş oyunda 0'dır.

Oyundaki şeylere `record` ile kendi alanlarını ekle:

```uw
record Town;
  savings: integer;
  banker: Troop;
end;

procedure Save(place: Town; much: integer);
begin
  dec(Player.gold, much);
  inc(place.savings, much);
end;
```

## Karar vermek ve tekrarlamak

```uw
procedure Look;
begin
  if Player.gold > 1000 then
    message('Rich.')
  else if Player.gold > 100 then
    message('Not poor.')
  else
    message('Poor.');

  case Player.level of
    1: message('You have just begun.');
    2: message('You learn.');
  else
    message('You know the road.');
  end;

  for place in towns do
    if place.faction = Swadia then
      message('{place.name} is Swadian.');

  for n := 1 to 3 do
    message('{n}');

  while Player.gold > 5000 do
    dec(Player.gold, 1000);
end;
```

`break` döngüden çıkar, `continue` sıradakine geçer, `return` yordamı bitirir.

## Kendi sözcüklerin

```uw
procedure Reward(who: Troop; much: integer);
begin
  inc(who.gold, much);
end;

function PriceOf(place: Town): integer;
begin
  if place.faction = Swadia then
    return 80;
  return 100;
end;

function Rank(who: Troop): text;
begin
  if who.level > 20 then
    return 'veteran';
  return 'recruit';
end;

procedure Meet;
begin
  Reward(Player, 100);
  Player.reward(100);           // the same
  message('A {Player.rank} pays {Praven.priceOf} denars here.');
end;
```

`procedure` iş yapar, `function` cevap verir. İlk değeri öne de yazabilirsin: `Player.reward(100)`.

## Zaman ve olaylar

```uw
every 7 days do
begin
  inc(Player.gold, 10);
  message('A week has gone by.');
end;

every 3 hours when Player.gold < 10 do
  message('Your purse is nearly empty.');
```

## Ekranlar

```uw
var
  share: integer := 50;

screen Ledger;
begin
  label 'Your ledger' size 2;
  label 'You have {Player.gold} denars.';
  slider share from 0 to 100;
  button 'Give {share} away' when Player.gold >= share do
    dec(Player.gold, share);
  button 'Done' do
    close;
end;

extend menu Camp;
begin
  option 'Open the ledger.' do
    Ledger.start;
end;
```

Yukarıdan aşağı konabilecekler: `label` yazı, `button` düğme, `link` tıklanan yazı, `image` resim, `portrait` yüz,
`slider` sürgü, `number` sayı kutusu, `bar` çubuk, `checkbox` işaret kutusu, `choice` seçenek, `edit` yazı kutusu,
`list` liste. Her parçanın arkasına `at (x, y)`, `size`, `color`, `tip`, `when` yazılabilir. Ekran 1000 eninde, 750
boyundadır; (0, 0) sol alttır. `hud` da aynı yazılır, sen oynarken ekranda kalır.

## Yeni şeyler

```uw
troop RoadWarden like SwadianFootman;
begin
  name := 'Road Warden';
  pluralName := 'Road Wardens';
  level := 18;
end;

item WardenSword like SwordMedievalA;
begin
  name := 'Warden Sword';
  value := 700;
end;

quest FindTheRing;
begin
  name := 'Find the ring';
  description := 'It was lost near the old mill.';
  group := AllQuests;
end;
```

`like` ötekinin her şeyiyle başlar; yalnız farklı olanı yaz. Başka neler yazılabildiğini görmek için oyunun kendi
dosyalarından birini aç (`troops/`, `items/`).

## Konuşmak

```uw
talk start;
begin
  when game.conversationTroop = KingHarlaus and Player.gold > 10000;
  say 'You carry a great deal of gold, {playername}.';

  reply 'It is for you, my lord.' do
  begin
    dec(Player.gold, 1000);
    say 'I will remember this.';
  end;

  reply 'It is none of your concern.' do
    say 'We shall see.';
end;
```

## Denemek

Sonu `.play` olan dosya bir denemedir. `uw test` hepsini çalıştırır, sonra modun içine bir robot salar.

```text
set gold 500
go praven
pick "Walk to the old mill."
expect text "The wheel has not turned"
pick "Search the sacks."
expect gold = 505
```

`uw test`in *Not verified* altında saydıkları oyunun dışında bir şey yapmaz: onlara oyunun içinde bak.

## Bütün örnekler

`uw add` küçük, bitmiş parçaları listeler: banka, kervan, feribot, arena dövüşleri. `uw add bank` birini moduna kopyalar;
okur, değiştirirsin. Hepsi [pieces/](../../pieces/README.md) içinde.

`uw explain Praven` bir adın ne olduğunu ve nerede kullanıldığını söyler. `uw words gold` bir konuyla ilgili sözcükleri bulur.
