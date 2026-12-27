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

`integer` tamsayıdır: `div` böler, `mod` kalanı verir. `real` kesirlidir, üç basamağı tutulur: `rate: real := 1.5`, `rate * 3`,
`7 / 2` 3.5'tir, `sqrt(rate)`, derece olarak `sin(30)`. Ekranda `{rate}` ile görünür, kayıtta kalır; tam sayı istenen yerde
yuvarlanır: `Player.gold := round(30 * rate)`. `var`da verilen değer yeni oyun başlarken konur; mod eklenmeden
önce kaydedilmiş oyunda 0'dır.

`var motto: text;` yazı tutar, kayıtta da kalır: `motto := 'Yaşasın {Player.name}!';`. Listede,
`record` içinde ve her şehrin kendi alanında da yazı durabilir. İki yazı karşılaştırılamaz, oyunda yolu yok: yanında bir sayı ya da şey tut.

Menünün yazısı menü açılırken hazırlanır. Bir seçenek onu değiştiriyorsa `OldMill.jump;` ile bitir.

Tek `const` altına birkaç sabit, tek ad altına birçok sayı koyabilirsin:

```uw
const
  shelves = 5;
  shelfPrice = 40;

var
  stock: array[1..shelves] of integer;

procedure FillShelf(which: integer);
begin
  if Player.gold < shelfPrice or stock[which] > 0 then
    return;
  dec(Player.gold, shelfPrice);
  stock[which] := 10;
end;
```

`list` söylediğin sayıya kadar büyür. Kendi `record`un birkaç değeri tek ad altında tutar; listede de durabilir:

```uw
type
  Debt = record
    who: Troop;
    much: integer;
    why: text;
  end;

var
  debts: list[20] of Debt;
  board: array[1..8, 1..8] of integer;

procedure Lend(who: Troop; much: integer);
begin
  debts.add(Debt(who, much, 'a loan'));
  debts.sort by much;
  for debt in debts where debt.much = 0 do
    debts.remove(debt);
  message('{debts.count} owe you; {debts[1].who.name} for {debts[1].why}.');
  board[2, 3] := much;
end;
```

`debts.removeAt(1)`, `debts.clear`, `sort backwards`, `guests.has(Ymira)`, `if Ymira in guests` ve `Random(guests)` da
çalışır. Dolu liste yenisini almaz. Olmayan bir yer 0 ya da boş yazı olarak okunur, oraya bir şey yazılmaz. Yordamın `var`ında da liste
olabilir, yalnız yazı listesi olamaz. Bütün şehirlerin (ya da bütün askerlerin) bir alanında toplam 200 yazıya yer vardır.

Bir sayı birkaç durumdan birini anlatıyorsa, `type` ile onlara ad ver:

```uw
type Sky = (Clear, Rainy, HeavyStorm);

var
  sky: Sky := Clear;

every 24 hours do
begin
  sky := Random(Sky);
  case sky of
    Clear: message('A fine day.', green);
    HeavyStorm: inc(MainParty.morale, -2);
  end;
  message('{Sky[sky]} today.');
end;
```

Sıra 0'dan başlar. `Sky[sky]` adı yazı olarak verir (`Heavy storm`), `Sky.count` kaç tane olduğunu, `Random(Sky)` rastgele
birini; `for each in Sky do` hepsini dolaşır. Alanlar ve parametreler de bu türden olabilir.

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

Yordamın değişkeni `begin`den önce durur, ilk değerini orada alabilir: `var best: integer := 7;`. İlk
gerektiği satırda da yazılabilir.

Oyunda sıra sıra duran şeyler (`towns`, `castles`, `villages`, `lords`, `kingdoms`) ile kendi listen aynı yolla sorulur.
Sayma 0'dan başlar:

```uw
const songs = ['Three Sisters', 'The Drunken Knight', 'Home'];

procedure Sing;
begin
  var place: Town := Random(towns);
  message('In {place.name} they sing: {Random(songs)}');
  message('The first town of {towns.count} is {towns[0].name}, the last song {songs[songs.count - 1]}.');
end;
```

`break` döngüden çıkar, `continue` sıradakine geçer, `return` yordamı bitirir. `for n := 1 to 3` 1, 2 ve 3'ü
alır; `for n in 0..3` sonuncuyu almaz: 0, 1, 2.

Başka yerde döngü isteyen şey burada çoğu zaman tek satırdır:

```uw
procedure TakeStock;
var
  richest, near: Town;
begin
  richest := towns.best by prosperity where faction = Swadia;
  near := towns.least by distanceTo(MainParty);
  message('Swadia is proud of {richest.name}; {near.name} is not far.');
  message('{count(towns where prosperity > 70)} towns are rich.');

  for one in MainParty.troops do
    message('{one.name} rides with you.');
  for thing in Player.inventory where value > 500 do
    message('{thing.name} is worth a lot.');
  for n := 100 downto 0 step 25 do
    message('{n}');
end;
```

`where` ile `by`ın arkasındaki `prosperity` gibi bir sözcük, sıradakilerin her birine sorulur.
`Random(towns where prosperity < 40)` uyanlardan herhangi birini alır. Hiçbiri uymuyorsa cevap `none` olur; onunla devam
etmeden önce bunu sor. `MainParty.prisoners` ve `Player.equipment` (üstündekiler) de aynı yolla dolaşılır. Bunlar kod
satırında durur, bir `option`ın ya da `every`nin başında değil.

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

Bir yordama verilen değişken değişmiş olarak geri dönebilir (`var`), bir değer boş bırakılabilir (`:=`), bir yordamın içinde başka bir yordam durabilir:

```uw
procedure Share(all: integer; var mine, theirs: integer; parts: integer := 2);
begin
  mine := all div parts;
  theirs := all - mine;
end;

procedure Loot(gold: integer);
var
  mine, theirs: integer;

  procedure Take(much: integer);
  begin
    inc(gold, much);            // the variables of the one around it are its own, too
  end;

begin
  Take(50);
  Share(gold, mine, theirs);
  message('{mine} for you, {theirs} for your men.');
  Share(gold, mine, theirs, parts := 3);
end;
```

`var` olan yere değer değil değişken yazılır; geri gelen ona konur. `parts := 3` hangi değeri verdiğini adıyla söyler, değer çoksa okuması kolaylaşır. İçteki yordam `begin`'in üstünde durur ve dıştakinin değişkenlerini kullanıp değiştirir. Öbür dosyalar onu bilmez; hata iletisinde ve `uw play`'de adı `LootTake` diye geçer. Dıştakinin yazısını gösterebilir, değiştiremez.

Bir değişken yordam da tutabilir; sonra çalıştırırsın ya da birkaçı arasından seçersin:

```uw
type Judge = function(who: Troop): integer;

var
  judge: Judge;

function ByRank(who: Troop): integer;
begin
  return who.level;
end;

function ByPurse(who: Troop): integer;
begin
  return who.gold;
end;

procedure Weigh(who: Troop);
begin
  judge := ByRank;
  if Player.gold > 1000 then
    judge := ByPurse;
  if judge <> none then
    message('{who.name} is worth {judge(who)}.');
end;
```

`type Deed = procedure(place: Town);` cevap vermeyen bir yordamdır. Böyle bir yordam başka bir yordama verilebilir (`Try(ByRank)`), `record` alanında durabilir, listesi gezilebilir (`for deed in [Pay, Rest] do`). Boş kalmış olabilecek yerde önce `none` mı diye sor.

Kendi şeylerine istediğin adı ver. Oyunda aynı adda bir şey varsa senin dosyalarında seninki geçerlidir; oyun kendininkini kullanmayı sürdürür:

```uw
type Order = (Hold, Charge);

var
  names: integer;

procedure Say(order: Order);
begin
  inc(names);
  if order = Charge then
    message('{names}: {String.Charge}');
end;
```

`String.Charge` oyununkidir, türüyle söylenir; `game.currentTown` oyunun bir değişkenidir. Büyük küçük harf burada önemlidir: `const charge = 7;` yazdıysan `charge` senin, `Charge` oyunundur. Yalnız dilin kendi sözcükleri (`begin` gibi) ad olamaz.

## Oyunun hesapladığını değiştirmek

Fiyatlar, maaşlar ve sınırlar oyunun birer fonksiyonudur. `extend` birine satır ekler; satırların, cevap verilmeden hemen
önce çalışır ve `result` o cevaptır:

```uw
extend function GameGetTroopWage(troopId: Troop);
begin
  if troopId = SwadianKnight then
    result := result * 2;
end;

extend function GameGetPartyCompanionLimit;
begin
  inc(result, 20);
end;
```

Oyun ya sayı ister ya yazı: `result := 150;` ya da `result := 'Gold';`. Yanlışını verirsen `uw check` söyler. Oyunun cevap istemediği yerde sayıyı kendi değişkeninde tut.

Fonksiyonlar modunun `functions` klasöründedir. Oyunun orada zaten yazılı satırlarını değiştirmek için dosyasını düzenle.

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

Bir olayın verdiklerine ad koyabilirsin, ne oldukları kendiliğinden bilinir: `on agentKilledOrWounded(dead, killer) do`,
sonra `dead.troop.name`.

Bu adlardan birini değiştirmek oyunda bir şey yapmaz, `uw check` bunu söyler. Vuruş ayrıdır:
`on agentHit(victim, attacker, damage) when attacker.troop = Player do damage := damage * 2;` seni iki kat sert vurdurur,
`damage := 0` vuruşu durdurur. Oyunun da dinlediği bir tuşu (`on tabPressed do`) `result := 1` ondan saklar.

Haritada olanları oyun kendi yordamlarında yapar. Onlara satır ekle:

```uw
extend procedure GiveCenterToFaction;
begin
  message('{center.name} belongs to {factionNo.name} now.');
end;

extend procedure EventPlayerDefeatedEnemyParty;
begin
  inc(Player.gold, 5);
end;
```

| ne olunca | `extend` edilecek |
|---|---|
| kale, kasaba ya da köy el değiştirince | `GiveCenterToFaction` (`center`, `factionNo`) |
| sen bir savaş kazanınca | `EventPlayerDefeatedEnemyParty` |
| herhangi bir savaş bitince | `GameEventBattleEnd` |
| sen tutsak düşünce | `EventPlayerCapturedAsPrisoner` |
| sen bir lordu tutsak alınca | `EventHeroTakenPrisonerByPlayer` (`troopNo`) |
| savaş ilan edilince | `DiplomacyStartWarBetweenKingdoms` (`kingdomA`, `kingdomB`) |
| barış yapılınca | `EventKingdomMakePeaceWithKingdom` (`sourceKingdom`, `targetKingdom`) |
| bir şey alınıp satılınca | `GameEventBuyItem`, `GameEventSellItem` (`itemKind`) |
| yeni oyun başlayınca | `GameStart` |

### Sonra

```uw
procedure LendForAWhile(who: Troop; much: integer);
begin
  inc(who.gold, much);
  after 3 days do
  begin
    dec(who.gold, much);
    message('{who.name} pays {much} back.');
  end;
end;

procedure CountToTheFight;
var
  n: integer;
begin
  for n := 3 downto 1 do
  begin
    message('{n} …');
    wait 1 second;
  end;
  message('Fight!');
end;

extend mission LeadCharge;
begin
  on agentKnockedDown(who, striker) do
    after 2.5 seconds do
      message('{who.troop.name} lies in the mud.');
end;
```

`after 3 days do` hemen alttaki satırla devam eder, kendi işini vakti gelince yapar. Gereken değerler şu anki hâliyle saklanır:
iki kişiye verilen iki borç karışmaz. `wait 1 second;` arkasındaki her şeyi bekletir, döngünün içinde de; yordamı çağıran ise
devam eder. Saat, gün ve hafta haritada geçer ve kayıtta da durur; saniye ve dakika savaşta geçer, savaş bitince bekleyenler
unutulur. Haritada söylenen saniye hiç geçmezdi: `uw check` bunu harita olayında ve menüde söyler; içinde saniye olan yordam
savaşta çağrılmak içindir. Bu satırların her biri aynı anda en çok 32 iş hatırlar; fazlası alınmaz ve `uw play` bunu söyler.
Bir `function` hemen cevap verir, `wait` diyemez.

### Günler

`game.currentDay` ilk gün 0'dır. Gün saklayan bir değişken henüz değer almadıysa -1 ile başlasın.

## Oyunda olanı değiştirmek

Oyunun her şeyini kendi dosyandan değiştirebilirsin; oyunun dosyaları olduğu gibi kalır.

```uw
extend procedure ChangeTroopRenown after;
begin
  message('Your renown is {Player.renown}.');
end;

override procedure ChangePlayerHonor(change);
begin
  inherited(change * 2);
end;
```

`extend` senin satırlarını oyununkilerden önce, cevap veriliyorsa cevaptan hemen önce çalıştırır. `after` yazarsan oyununkiler
nasıl biterse bitsin, onlardan sonra çalışır. `override` seninkileri onların yerine koyar: `inherited` oyunun yaptığıdır, ona
gelen değerlerle ya da senin verdiklerinle; cevabı da odur: `result := inherited * 2;`. Bir yordamın yerine iki ayrı dosyadan
geçilemez, `uw check` iki dosyayı da söyler.

```uw
extend menu Camp;
begin
  remove option campAction;
  replace option campWaitHere 'Sleep.' do
    message('You sleep well.');
end;

extend mission LeadCharge;
begin
  remove on tabPressed;
end;
```

Bir seçenek, oyunun dosyasındaki adıyla söylenir; yanlış yazarsan en yakını gösterilir. `remove menu CampCheat;`,
`remove item ManualOfArms;` bir şeyi bütünüyle çıkarır, `uw check` onu hâlâ kullanan her satırı sayar. Krallıklar, şehirler ve
lordlar oyunun saydığı şeylerdir, çıkmazlar; mesaj yerine ne yazacağını söyler.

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
boyundadır; (0, 0) sol alttır. `hud` da aynı yazılır, sen oynarken ekranda kalır:
`hud Breath over LeadCharge;` adını verdiğin savaşlarda, `Breath.start;` istediğin yerde açar. Her ekranı bir şey açmalıdır;
hiçbir şeyin açmadığı ekranı `uw check` söyler.

```uw
var
  bid: integer := 10;
  loud: boolean;
  tone: integer;

screen Kings;
begin
  on open do
    tone := 0;

  label 'The kings of Calradia' at (50, 690) size 2;
  list court in npcKingdoms where court.leader <> Player at (50, 250) size (900, 400) do
  begin
    label '{court.name}';
    label '{court.leader.name}' at 350;
    link 'Send a gift' at 700 when Player.gold >= bid do
    begin
      dec(Player.gold, bid);
      message('{court.leader.name} has your gift.');
    end;
  end;
  number bid from 10 to 500 at (50, 180);
  checkbox loud 'Tell everybody' at (50, 130);
  choice tone of 'Humble', 'Proud' at (400, 130);
  button 'Done' at (800, 60) do
    close;
end;
```

`list` her şey için bir satır yapar ve kayar; satırın içinde `at`in ardından gelen tek sayı soldan uzaklıktır. `slider`,
`number`, `checkbox` ve `choice` adını verdiğin değişkeni değiştirir; `choice`ta ilk seçenek 0'dır. `edit Player.name;`
oyuncuya bir ad yazdırır.

Neyin nerede duracağını saymana gerek yok:

```uw
screen Atlas;
begin
  label 'Calradia' size 2;

  page 'Towns'
  begin
    list place in towns by place.prosperity do
    begin
      label '{place.name}' at 0 under 'Town';
      label '{place.prosperity}' at 400 under 'Wealth';
    end;
  end;

  page 'Me'
  begin
    column width 300
    begin
      label 'Purse';
      label '{Player.gold} denars';
    end;
    column
    begin
      label 'Towns with nobody in them';
      list place in towns where place.lord < 0 empty 'There are none.' do
      begin
        label '{place.name}';
      end;
    end;
  end;

  row
  begin
    button 'Rest' do
      close;
    button 'Done' do
      close;
  end;
end;
```

- `column begin … end;`: art arda gelen sütunlar yan yana durur, eni paylaşır. `width 300` birine kendi enini verir,
  `left` parçalarını sol kenarından başlatır.
- `row begin … end;`: tek tek parçalar yan yana.
- `page 'Ad' begin … end;`: art arda gelen sayfaların sekmeleri olur. İlk açılan birincisidir; seçilen sayfa, ekran açık
  kaldıkça seçili kalır.
- Sütunda ve sayfada `list` üstündekinin altına yerleşir; boyu 300'dür, `size (400, 200)` ile değişir.
- `by place.prosperity` en yükseği başa koyar, `by 0 - place.prosperity` en düşüğü. `under 'Town'` satırların o parçasının
  üstündeki başlıktır; `empty 'There are none.'` hiç satır yokken görünür.

Aynı anda en çok iki liste görünebilir; oyunun kendi ekranları hep tek liste gösterir, en güvenlisi her birine ayrı `page`. Ekrandan taşan ya da listenin üstüne binen parça, satırıyla söylenir.

Uzun yazı, çevresine bir çerçeve ve yazılacak bir kutu:

```uw
var
  watchword: text := 'Pay your debts.';
  daring: integer := 30;

function Advice: text;
begin
  if daring > 60 then
    return 'Ride out at dawn.';
  return 'Stay behind the walls.';
end;

screen Creed;
begin
  background := CbUiMain;

  panel width 600
  begin
    heading 'What you live by';
    label 'A lord is remembered for his words as much as for his deeds. Write down yours, and say how daring you are.' width 540;
    edit watchword;
    slider daring from 0 to 100;
    label Advice;
    label 'It is said of you: {watchword}' width 540 height 60;
  end;

  button 'Done' do
    close;
end;
```

- `panel begin … end;` içindekilerin arkasına çerçeve çizer; yer kadar ya da `width 600` enindedir, `color silver` zeminidir.
- `heading` daha büyük bir `label`dır.
- `label '…' width 540` alt satırdan devam eder. `height 60` ile boyu bundan fazla olmaz, uzun yazı kayar.
- `edit watchword;` oyuncuya modun bir `text` değişkenini, `edit Player.name;` bir adı yazdırır. Ekran açıldığında ne varsa
  onu gösterir.
- `background := …;` her şeyin arkasındaki resimdir. `LoadWindow` (bir şey demezsen) ve `CbUiMain` bütün ekran içindir;
  ötekiler kendi boylarında çizilir.

Açık ekrandaki her şey değişkenlerini kendiliğinden izler: yazı, renk, ipucu, yer, resim. Resim değişince ekran baştan
kurulur, içindeki liste başa döner. Yalnız `choice`un yazıları değişemez; o da söylenir.

### Döngüyle dizilen parçalar

```uw
var
  stones: array[1..3, 1..3] of integer;
  homeTown: Town;

screen StoneGame;
begin
  for row := 1 to 3 do
    for n := 1 to 3 do
      link '{stones[row, n]}' at (400 + n * 50, 300 + row * 50) do
        inc(stones[row, n]);

  if Player.gold > 1000 then
    label 'You play for silver.'
  else
    label 'You play for honour.';

  choice homeTown of towns;
  button 'Done' do
    close;
end;

extend menu Camp;
begin
  option 'Play with stones.' do
    StoneGame.start;
end;
```

- `for … do` parçaları söylediğin yere koyar: her birine `at (…, …)` gerekir. Sayılar, `towns`, `lords` ya da senin bir
  listen üstünden döner; başka bir `for`un içinde de durabilir. Arkasına yazdığın onun üstünde görünür. `list` ise yer
  istemez, kendisi alt alta dizer ve kayar.
- `if … then … else …` aynı yerde birini ya da ötekini gösterir. Ekran açılınca *yapılacak* iş `on open do`ya yazılır.
- `choice homeTown of towns;` şehirlerden birini seçtirir; baştan ilki seçilidir. `towns where …` bazılarını dışarıda bırakır.

## Yeni şeyler

```uw
troop RoadWarden like SwadianFootman;
begin
  name := 'Road Warden';
  pluralName := 'Road Wardens';
  level := 18;
  faceCode := 0xd00000001124000000020000000000000001c00800000000000000000;
end;

item WardenSword like SwordMedievalA;
begin
  name := 'Warden Sword';
  value := 700;
  swingDamage := 38;
end;
```

`like` ötekinin her şeyiyle başlar; yalnız farklı olanı yaz. Başka neler yazılabildiğini görmek için oyunun kendi
dosyalarından birini aç (`troops/`, `items/`). `faceCode` yüzdür: beğendiğin birinin dosyasından kodunu al ya da oyunun
düzenleme kipini (edit mode) açıp yüz yaparken Ctrl+E'ye bas.
`faceCode_2` de yazarsan her askerin yüzü ikisinin arasında olur.

Bir asker `inventory`sindekileri taşır, `upgrade_1` ve `upgrade_2`nin söylediğine yükselir. Bir eşyanın `value`su (fiyat),
`kilos`u, `swingDamage`i, `bodyArmor`ı vardır. Sözcük uymazsa `uw check` uyanı söyler.

Oyunun bilmediği bir şey türü `card`dır. Her birinde ne bulunduğunu bir kez söylersin:

```uw
card Omen(says, luck := 0);

Omen Crow;
begin
  says := 'A crow looks at you for a long time.';
end;

Omen Rainbow;
begin
  says := 'A rainbow stands over the road.';
  luck := 5;
end;

every 9 days do
var
  seen: integer;
begin
  seen := Random(Omen.count) + 1;
  message('{Omen[seen].says}');
  inc(Player.gold, Omen[seen].luck);
end;
```

`Omen.count` kaç tane olduğudur, `Omen[1]` ilki. `Random(6)` 0 ile 5 arası, `RandomRange(2, 5)` 2 ile 4 arası bir sayı verir.

### Kendi modelin, resmin, sesin

Dosyaları modunun `assets` klasörüne koy (istersen içinde klasörlere ayır), adlarını söyle:

```uw
item HuntingHorn like Torch;
begin
  name := 'Hunting Horn';
  model := 'hunting_horn.obj';
end;

item RedJerkin like RaggedOutfit;
begin
  name := 'Red Jerkin';
  texture := 'red_jerkin.png';
end;

sceneProp StandingStone;
begin
  model := 'standing_stone.obj';
end;

sound HornCall;
begin
  file := 'horn_call.ogg';
end;
```

- `model` bir `.obj` dosyası, `assets` içindeki bir `.brf`'nin modeli (`'iron_bird'`) ya da oyunun kendi modelidir (`'club'`).
  `.brf` kendiliğinden yüklenir. `.obj`'nin resimleri `.mtl` dosyasında yazanlardır.
- `texture` şeyin üstüne başka bir resim giydirir. `.png`, oyunun okuduğu biçime çevrilir.
- Sahneye konan şey, modeli neredeyse orada katıdır. `physicsObjectName := '0';` içinden geçilmesini sağlar.
- Ölçü metredir: x sağa, y ileri, z yukarı. Blender'dan verirken `Forward: Y`, `Up: Z` seç.
- `.obj` kıpırdamaz. Kemikli olan (bükülen zırh, hayvan, hareket) OpenBRF ile yapılmış `.brf` olarak gelir.
- `image 'my_map.png' at (100, 300)` ekranda resim gösterir. Kendi dosyanı söyleyen bir `track` müziktir.
- `uw check` eksik ya da bozuk dosyayı satırıyla söyler. Warband kurulu değilse oyunun kendi modellerini bilemez, yalnız uyarır.

Dosyalar geri okunup denetlendi, ama modelin elde nasıl durduğu henüz oyunda görülmedi: önce orada bir bak.

## Görevler

```uw
var
  ringTown: Town;

quest FindTheRing;
begin
  name := 'Find the ring';
  description := 'It was lost near the old mill. Bring it to {ringTown.name}.';
  days := 10;
  reward := 200;
  experience := 50;

  on start do
    ringTown := Suno;

  every 1 day when Player.gold < 10 do
    FindTheRing.note('You cannot even pay for a bed any more.');

  on finish do
    message('The whole of {ringTown.name} has heard of it.', gold);

  on fail do
    message('Somebody else has found the ring.', red);
end;

extend menu OldMill;
begin
  option 'Ask about the ring.' when not FindTheRing.active do
  begin
    FindTheRing.start(currentTown.elder);
    message('{FindTheRing.daysLeft} days to find it.');
  end;

  option 'Look under the wheel.' when FindTheRing.active do
    FindTheRing.finish;
end;
```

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

Konuşma `close` ile ya da söylenecek bir şey kalmayınca biter. Arkasında `:` olan ad, geri dönülecek bir yerdir; `if`
ne söyleneceğini seçer:

```uw
troop Miller like Farmer;
begin
  name := 'Miller';
end;

extend menu OldMill;
begin
  option 'Speak to the miller.' do
    Miller.startMapConversation;
end;

talk start with Miller;
begin
  if FindTheRing.active then
    say 'Have you looked under the wheel?'
  else if Player.gold > 1000 then
    say 'Such a fine guest!'
  else
    say 'Good day.';

  questions:
  reply 'Whose mill is this?' do
  begin
    say 'Mine, and my father''s before me.';
    goto questions;
  end;

  reply 'Can I help you?' when not FindTheRing.active do
  begin
    FindTheRing.start(Miller);
    say 'Oh, yes!' when Player.level > 10;
    say 'You? Well, why not.';
    say 'My ring is gone. Find it within {FindTheRing.daysLeft} days.';
  end;

  reply 'Show me the town.' do
  begin
    Town.jump;
    close;
  end;

  reply 'Good day.';
end;
```

- `with` kiminle konuşulduğunu söyler: bir asker ya da bir birlik türü (`with partyTemplate.looters`). Kendi tek bir
  birliğin için `when game.encounteredParty = myCaravan;` yaz.
- Bir `reply` ya da `say` ne yapıyorsa onun altında, sonra söylenenlerin arasında durur.
- Alt alta birkaç `say … when …;` de bir seçimdir: ilk uyan söylenir. Sonuncusunda `when` olmasın; hiçbiri uymazsa
  konuşma takılır.
- Yer adları (`questions:`) yalnız kendi konuşmasında geçer. `goto` başka bir konuşmaya da gider: `talk Business;`
  için `goto business;`.

Oyunun kendi konuşmalarından birine eklemek için onun adını yaz: `talk tavernkeeperTalk;`. Konuşmanın bir satırdan
ötekine aklında tutacağı şey, içindeki bir `var`dır:

```uw
talk tavernkeeperTalk;
begin
  reply 'Where should I ride?' do
  begin
    var place: Town := Random(towns);
    say 'To {place.name}, if you ask me.';
    goto tavernkeeperPretalk;
  end;
end;
```

### Her biri için bir tane

```uw
var
  letters: integer;

extend menu Camp;
begin
  option for place in towns where place.faction = PlayerFaction 'Write to {place.name}.' do
  begin
    inc(letters);
    message('A rider leaves for {place.name}.');
  end;
end;

talk tavernkeeperTalk;
begin
  reply for place in towns where place.lord = Player 'How is my town of {place.name}?' do
  begin
    case place.prosperity of
      0..30: say 'They starve in {place.name}.';
      31..60: say 'They get by.';
    else
      say 'They eat white bread there!';
    end;
    goto tavernkeeperPretalk;
  end;
end;
```

- `option for … in … 'yazı' do` menüde her biri için bir seçenek olur. Oyunun menüleri kısadır: bir seferde sekizi
  görünür, `More...` sonrakilere geçer.
- `reply for … in … 'yazı' do` her biri için bir cevaptır, en çok yüz tane.
- Üstünden dönülebilenler: `towns`, `castles`, `villages`, `lords`, `kingdoms`, sayılar (`1..5`), senin bir listen.
  Hangileri olduğunu `where` söyler.
- Konuşmada `case` birini ya da ötekini söyletir. İçinde `say` varsa `else` de ister.

## Savaşta

```uw
var
  breath: integer;

extend mission LeadCharge;                // the battles in the open field
begin
  on afterMissionStart do
    breath := 100;

  every 1 seconds do
  begin
    if key.leftAlt.isDown and breath > 0 then
      dec(breath, 10)
    else if breath < 100 then
      inc(breath, 5);
  end;

  every frame do
    if key.b.clicked then
      message('Breath: {breath}');
end;

hud BreathBar over LeadCharge;
begin
  bar breath from 0 to 100 at (40, 60) size (200, 18) color green when breath > 0;
end;
```

Her dövüş türü `missions/` içinde ayrı bir görevdir; istediklerine `extend` ile ekle. `over` birkaç dövüş alır:
`hud BreathBar over LeadCharge, VillageRaid;`. Oyun aynı anda tek ekran gösterir; emir ekranı açıkken çubuk kaybolur,
kapanınca geri gelir.

Oyun, sorduğun tuşu kendi işi için de kullanmaya devam eder: Shift yakınlaştırır, R kamerayı çevirir; başka tuş seç.

### Bir şeyin yeri

```uw
var
  camp: Position;
  posts: list[10] of Position;

extend mission LeadCharge;
begin
  on afterMissionStart do
  begin
    camp := Player.agent.position;
    camp.move(0, 5, 0);                   // five metres forward
    posts.add(camp);
    scene.spawnProp(Barrel, camp);
  end;

  every 60 seconds once do
    spawn 3 SwadianFootman at camp team 0;

  every 1 seconds do
    if key.leftMouse.isDown and Player.agent.position.distanceTo(camp) < 500 then
      particle.burst(GameHoofDust, camp, 10);

  every 5 seconds do
    for barrel in props of Barrel do
      for one in agents where one.isHuman and one.position.distanceTo(barrel.position) < 300 do
        one.moveTo(posts[1]);
end;
```

`Position` (yer) öteki değerler gibidir: değişkende, `record` alanında, listede ve yordam parametresinde durur, kayıtta da saklanır. `(12, 7)` metre olarak bir yerdir; `x`, `y`, `z` okunur ve yazılır, `move` baktığı yöne göre sağa, ileri ve yukarı götürür, `rotate(0, 0, 90)` döndürür. `distanceTo` santimetre sayar. Sakladığın yer santimetresine ve derecesine kadar doğrudur, haritanın ortasından 2600 metreye kadar; eğimi saklanmaz.

Motorun yapabildiği her şeyin böyle bir sözcüğü var: `uw words agent` bir askerin nesi olduğunu sıralar. Module System'deki adını biliyorsan `uw words agent_set_scripted_destination` burada nasıl yazıldığını söyler.

## Kendi savaşın

```uw
var
  raiders: integer := 4;

mission BridgeFight;
begin
  spawn Player;
  spawn 5 SwadianFootman team 0;          // on your side
  spawn SeaRaider count raiders items [swordMedievalA, leatherJerkin];

  on win do
  begin
    inc(Player.gold, 100);
    inc(raiders, 2);
  end;

  on lose do
    message('They left you for dead.');
end;

extend menu Camp;
begin
  option 'Hold the bridge.' do
    BridgeFight.start;

  option 'Tell of the bridge.' when BridgeFight.won do
    message('The next time there will be {raiders} of them.');
end;
```

Savaş, birliğinin durduğu arazide geçer: kuzeyde karda, çölde kumda. `scene := currentTown.arena;` ya da bir sahnenin adı
onu başka yere taşır.

`spawn` orada kimin olduğunu söyler. Oyuncu 0. takımdadır; `team` ile başka bir şey söylemezsen geri kalan herkes 1.
takımda, yani sana karşıdır. Herkes kendi eşyasıyla gelir; `items` yazarsan yalnız onları giyer ve taşır. Sayı düz bir
sayıysa öne, hesaplanıyorsa `count` sözcüğünün arkasına yazılır. Oyunun kendi savaş ve düellolarındaki yerlerde dururlar; `at 5`
sahnenin başka bir giriş noktasını seçer ve her `spawn` kendi yerini ister. Her sahnede aynı noktalar yoktur, kendi
sahnene oyunda bir kez bak.

Ayakta düşman kalmayınca kazanırsın; düşersen ya da Tab'a basıp vazgeçersen kaybedersin. `BridgeFight.win;` ve
`BridgeFight.lose;` savaşı kendin bitirmen içindir, örneğin `every 60 seconds once do` içinde. Sonra geldiğin menü yeniden
açılır; `on win do Reward.jump;` başka bir menüye götürür. Karşında kimse yoksa orası gezilecek bir sahnedir, Tab ile
çıkılır.

Önceki bölümdeki tuşlar ve anlar burada da çalışır.

## Birlikte oynarken

```uw
message Scored(who: Agent; points: integer) to players;

on Scored do
  message('{who.name} has {points} more.');

message AskGold(much: integer) to server;

on AskGold do
  if much > 0 and much <= 100 then
  begin
    sender.gold := sender.gold + much;
    message('Here you are.') to sender;
  end;

extend mission MultiplayerDm;
begin
  on agentKilledOrWounded(dead, killer) do
    Scored.send(all, killer, 5);

  every 300 seconds do
    message('Five more minutes.') to players;

  every frame do
    if key.g.clicked then
      AskGold.send(50);
end;
```

Çok oyunculuda mod her bilgisayarda ayrı çalışır: kararı veren sunucuda ve her oyuncunun kendisinde. `message` birinden
ötekine gider.

- `to players` olanı sunucu yollar: herkese `Scored.send(all, …)`, tek bir `Player`a `Scored.send(one, …)`.
- `to server` olanı oyuncu yollar: `AskGold.send(50)`. Onun `on` bölümünde `sender`, yollayan oyuncudur.
- `message('…') to players;` herkese, `to sender` tek kişiye bir satır gösterir.
- Bir ileti en çok altı değer ve bir yazı taşır: sayı, `boolean`, `real`, oyundaki şeyler (`Item`, `Agent`, `Player` …). Sayılar iki
  milyara kadar gider; `Position` sığmaz.
- Sunucuya gelene güvenme: biri oyununu değiştirmiş olabilir. Türüne uymayan değer iletiyi durdurur, ama 5000 altının çok olup
  olmadığını ancak sen bilirsin.
- `if number in Item then` böyle bir eşya var mı diye sorar; her türle olur.
- Herkeste modun aynı sürümü olmalı. Oyunu kuran kişi oyunculara gideni de alır; tek başına oynarken sen de alırsın.

İki bilgisayar arasında henüz denenmedi.

## Denemek

Sonu `.play` olan dosya bir denemedir. `uw test` hepsini çalıştırır, sonra modun içine bir robot salar.

```text
set gold 500
go praven
pick "Walk to the old mill."
expect text "The wheel has not turned"
pick "Search the sacks."
expect gold = 505
pick "Walk to the old mill."
pick "Speak to the miller."
pick "Whose mill is this?"
pick "Can I help you?"
expect text "You? Well, why not."
expect text "within 10 days"
expect quest find_the_ring = 1
pick "Speak to the miller."
expect text "Have you looked under the wheel?"
pick "Good day."
pick "Look under the wheel."
expect gold = 705
expect text "The whole of Suno"
```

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
