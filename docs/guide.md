# Writing a mod in UW

UW looks like Pascal and reads like English. Every example here is built and tested with each change to the compiler.
(The older syntax, with `{ }` and `fn`, is described in [guide-classic.md](guide-classic.md).)

## Begin

```text
uw new mymod          the whole game as text you can read and change
cd mymod
uw check              are there mistakes?
uw play               play its menus, talks and days here, without the game
uw test               a robot plays it and looks for faults
uw build              make the mod and put it in the game's Modules folder
```

Put your own files anywhere in the folder, under any name that ends in `.uw`. There is nothing to register.

## A first change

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

`extend` adds to something the game already has. Without it you make something new:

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

- `:=` gives a value, `=` asks whether two are the same, `<>` whether they differ.
- A text stands between `'`. `{ }` in it shows a value.
- `begin … end;` holds several lines together; one line needs none.
- `//` begins a note.
- Names are written in one word: `Praven`, `SwadianFootman`, `Player`. Capitals do not matter to the compiler.

## Values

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

An `integer` is a whole number: `div` divides, `mod` gives what is left. A `real` has a fraction, three digits of it:
`rate: real := 1.5`, `rate * 3`, `7 / 2` is 3.5, `sqrt(rate)`, `sin(30)` in degrees. It is shown as `{rate}` and kept in a saved
game; where whole numbers are counted it is rounded: `Player.gold := round(30 * rate)`. A value given in `var` is set when a new game begins; in a
game saved before the mod had it, it is 0.

`var motto: text;` keeps a text, in the save too: `motto := 'For {Player.name}!';`. A list, a `record` and what every town
has may hold texts too. Two texts cannot be compared, the game has no way to: keep a number or a thing beside it.

The text of a menu is worked out when the menu opens. If an option changes what it says, end with `OldMill.jump;`.

Several constants may stand under one `const`, and many numbers under one name:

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

A `list` grows, up to as many as you say. A `record` of your own holds several values under one name, and a list may hold
records:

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

`debts.removeAt(1)`, `debts.clear`, `sort backwards`, `guests.has(Ymira)`, `if Ymira in guests` and `Random(guests)` work
as well. A full list takes no more. A place that is not there reads as 0, or as an empty text, and nothing is written.
A procedure may have lists of its own in its `var`, but not of texts. All the towns together, or all the troops, have room for 200 texts in each
of their fields.

When a number stands for one of a few things, give them names with `type`:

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

They count from 0. `Sky[sky]` is the name as a text (`Heavy storm`), `Sky.count` how many there are, `Random(Sky)` one of
them, and `for each in Sky do` goes over them all. Fields and parameters may be of the kind too.

Give the things of the game fields of your own with `record`:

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

## Deciding and repeating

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

A variable of a procedure stands before its `begin` and may have its first value there: `var best: integer := 7;`. Among
the lines it can stand too, where it is needed first.

The things the game has in a row (`towns`, `castles`, `villages`, `lords`, `kingdoms`) and a list of your own are asked the
same way. They count from 0:

```uw
const songs = ['Three Sisters', 'The Drunken Knight', 'Home'];

procedure Sing;
begin
  var place: Town := Random(towns);
  message('In {place.name} they sing: {Random(songs)}');
  message('The first town of {towns.count} is {towns[0].name}, the last song {songs[songs.count - 1]}.');
end;
```

`break` leaves a loop, `continue` goes to the next one, `return` ends the procedure. `for n := 1 to 3` takes 1, 2 and 3;
`for n in 0..3` leaves the last one out: 0, 1, 2.

What takes a loop elsewhere is often one line here:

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

Behind `where` and `by` a word like `prosperity` is asked of each of them. `Random(towns where prosperity < 40)` takes any of
those that fit. When none fits, the answer is `none`; ask for that before you go on with it. `MainParty.prisoners` and
`Player.equipment` (what is worn) are gone over the same way. These stand in lines of code, not in the head of an `option`
or an `every`.

## Your own words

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

What a procedure takes may come back changed (`var`) or be left out (`:=`), and a procedure may stand inside another:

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

In place of a `var` stands a variable, never a value: it gets what comes back. `parts := 3` names what is given, which reads
well where there are many. An inner procedure stands above the `begin`; the other files do not know it, and a mistake or
`uw play` calls this one `LootTake`. It can show a text of the outer one, not change it.

A variable can hold a procedure, to be run later or picked from several:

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

`type Deed = procedure(place: Town);` is one that answers nothing. A mod may hand one over (`Try(ByRank)`), keep it in a
field of a `record` or go over a list of them (`for deed in [Pay, Rest] do`). Ask for `none` first where nobody may have given one.

Call your things what you like. When the game has something of the same name, yours comes first in your files, and the game
goes on using its own:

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

`String.Charge` is the game's, said with its kind, and `game.currentTown` a variable of the game's. Here capitals matter: with
`const charge = 7;`, `charge` is yours and `Charge` the game's. Only words of the language, like `begin`, cannot be names.

## Changing what the game works out

Prices, wages and limits are functions of the game. `extend` adds lines to one, right before it gives its answer, and
`result` is that answer:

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

The game asks for a number or for a text: `result := 150;` or `result := 'Gold';`, and `uw check` says when it is the wrong one. Where it asks
nothing, keep numbers in a variable of your own.

The functions are in the folder `functions` of the mod. To change the lines the game already has there, edit its file.

## Time and events

```uw
every 7 days do
begin
  inc(Player.gold, 10);
  message('A week has gone by.');
end;

every 3 hours when Player.gold < 10 do
  message('Your purse is nearly empty.');
```

What an event gives may be named, and what it is comes with it: `on agentKilledOrWounded(dead, killer) do`, then
`dead.troop.name`.

Changing one of these names does nothing in the game, and `uw check` says so. A blow is the exception:
`on agentHit(victim, attacker, damage) when attacker.troop = Player do damage := damage * 2;` makes you hit twice as hard,
and `damage := 0` stops the blow. A key the game listens to as well (`on tabPressed do`) is kept from it by `result := 1`.

What happens on the map the game does in procedures of its own. Add your lines to them:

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

| what happens | extend |
|---|---|
| a town, castle or village changes hands | `GiveCenterToFaction` (`center`, `factionNo`) |
| you win a battle | `EventPlayerDefeatedEnemyParty` |
| any battle is over | `GameEventBattleEnd` |
| you are taken prisoner | `EventPlayerCapturedAsPrisoner` |
| you take a lord prisoner | `EventHeroTakenPrisonerByPlayer` (`troopNo`) |
| a war begins | `DiplomacyStartWarBetweenKingdoms` (`kingdomA`, `kingdomB`) |
| peace is made | `EventKingdomMakePeaceWithKingdom` (`sourceKingdom`, `targetKingdom`) |
| something is bought or sold | `GameEventBuyItem`, `GameEventSellItem` (`itemKind`) |
| a new game starts | `GameStart` |

### Later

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

`after 3 days do` goes on at once with the line below, and does its own when the time has come. What it needs is kept as it
is now: two loans to two people do not mix. `wait 1 second;` holds up all that stands behind it, in a loop as well; who
called the procedure goes on. Hours, days and weeks pass on the map, in the save too; seconds and minutes pass in a fight,
and what still waits when it ends is forgotten. Seconds said on the map would never pass: `uw check` says so in an event of
the map or a menu, and a procedure with seconds in it is for calling in a fight. Each of these lines remembers up to 32 at a
time; one more is not taken, and `uw play` tells you. A `function` answers at once and cannot `wait`.

### Days

`game.currentDay` is 0 on the first day. A variable that remembers a day and has not been set yet should begin with -1.

## Changing what the game has

Your own files can change anything of the game's; its files stay as they are.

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

`extend` runs your lines ahead of the game's, or right before it answers. With `after` they run when the game's are over,
however they ended. `override` puts yours in their place: `inherited` is what the game did, with the values it was given or
with yours, and it has the answer too: `result := inherited * 2;`. Two overrides of one procedure cannot both run, and
`uw check` names the two files.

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

An option is called by its name in the game's file; a wrong one is answered with the nearest. `remove menu CampCheat;`,
`remove item ManualOfArms;` take a whole thing out, and `uw check` lists every line that still uses it. Kingdoms, towns and
lords are counted on by the game and stay; the message says what to write instead.

## Screens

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

What is on it, from the top down: `label`, `button`, `link`, `image`, `portrait`, `slider`, `number`, `bar`,
`checkbox`, `choice`, `edit`, `list`. Behind a part you may say `at (x, y)`, `size`, `color`, `tip`, `when`. The
screen is 1000 wide and 750 high, and (0, 0) is at the bottom left. A `hud` is written the same way and stays while you
play: `hud Breath over LeadCharge;` shows it in the battles you name, `Breath.start;` where you ask for it. Something
must open a screen; `uw check` tells you of one that nothing opens.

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

`list` makes a row for each thing and scrolls; in a row one number after `at` is how far from the left a part stands.
`slider`, `number`, `checkbox` and `choice` change the variable they name; `choice` gives 0 for the first. `edit
Player.name;` lets the player type a name.

Nobody has to count where things stand:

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

- `column begin … end;`: columns that follow one another stand side by side and share the width. `width 300` gives one its
  own width, `left` begins its parts at its left edge.
- `row begin … end;`: single parts side by side.
- `page 'Name' begin … end;`: pages that follow one another get tabs. The first is open at the beginning; the chosen one
  stays while the screen is open.
- In a column or a page a `list` stands under what is above it, 300 high, or as you say with `size (400, 200)`.
- `by place.prosperity` puts the highest first; `by 0 - place.prosperity` the lowest. `under 'Town'` is the heading over
  that part of the rows, and `empty 'There are none.'` is shown when there are no rows.

At most two lists can be seen at once; the game's own screens never show more than one, so a `page` for each is the safe
way. What leaves the screen or stands on a list is told with its line.

Words, a frame around them, and something to write:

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

- `panel begin … end;` draws a frame behind what is in it, as wide as there is room or `width 600`; `color silver` is its ground.
- `heading` is a larger `label`.
- `label '…' width 540` goes on in the next line. With `height 60` it is no higher than that, and longer words scroll.
- `edit watchword;` lets the player write into a `text` of the mod, `edit Player.name;` into a name. It shows what was there
  when the screen opened.
- `background := …;` is the picture behind everything. `LoadWindow` (when you say nothing) and `CbUiMain` are made for
  whole screens; others are drawn as large as they are.

What stands on an open screen follows your variables by itself: words, colours, tips, places, pictures. A changed picture
builds the screen anew, so a list on it goes back to its top. Only the texts of a `choice` cannot change, and that is told.

### Parts in a loop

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

- `for … do` puts parts where you say: each needs an `at (…, …)`. It goes over numbers, `towns`, `lords`, a list of yours,
  and may stand in another `for`. What you write behind it lies on top of it. A `list` needs no places and scrolls.
- `if … then … else …` shows one or the other in the same place. What to *do* when the screen opens goes in `on open do`.
- `choice homeTown of towns;` lets one of them be chosen; the first is chosen from the start. `towns where …` leaves some out.

## New things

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

`like` begins with everything the other one has; say only what is different. Open one of the game's own files
(`troops/`, `items/`) to see what else can be said. `faceCode` is the face: take the code of somebody who looks right
from their file, or turn the game's edit mode on and press Ctrl+E while you make a face. With `faceCode_2` too, each soldier gets a face between the two.

A soldier carries his `inventory`, and becomes what `upgrade_1` and `upgrade_2` say. An item has its `value`, `kilos`,
`swingDamage`, `bodyArmor`. A sound of your own is `sound MyHorn; begin file := 'horn.ogg'; volume := 9; end;`, a step of an
animation `step := (duration: 3.0; resource: animHuman; first: 50; last: 80)`. When a word does not fit, `uw check` says which one does.

A kind of thing the game does not know is a `card`. You say once what each one has:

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

`Omen.count` is how many there are, `Omen[1]` the first. `Random(6)` gives 0 to 5, `RandomRange(2, 5)` gives 2 to 4.

### Your own models, pictures and sounds

Put the files into a folder `assets` of your mod, in folders of it if you like, and say their names:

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

- `model` is a file `.obj`, a mesh of a `.brf` in `assets` (`'iron_bird'`), or one of the game's (`'club'`). A `.brf` is
  loaded by itself. The pictures of an `.obj` are those its `.mtl` names.
- `texture` puts another picture on what the thing looks like. A `.png` is made into what the game reads.
- A thing of a scene is solid where its model is. `physicsObjectName := '0';` lets people walk through it.
- Sizes are metres: x goes right, y ahead, z up. Blender's export has `Forward: Y` and `Up: Z` for that.
- An `.obj` stands still. What has bones (armour that bends, animals, movements) comes as a `.brf`, made with OpenBRF.
- `image 'my_map.png' at (100, 300)` shows a picture on a screen. A `track` with your file is music.
- `uw check` tells which file is missing or broken, and in which line. Where Warband is not installed it cannot know the
  game's own meshes, so it only warns.

The files are read back and checked, but how a model stands in the hand was not seen in the game yet: look at yours there first.

## Quests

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

- `start` writes it into the quest book; between the brackets stands who gave it. Without anybody: `FindTheRing.start;`,
  or `giver := KingHarlaus;` in the quest.
- `finish` pays `reward` (denars) and `experience`, and does what stands under `on finish do`. `fail` does what stands
  under `on fail do`, and so does the last of the `days`.
- `note` shows a line in the quest book; the next one takes its place. `FindTheRing.note(2, '…')` is a second line, up
  to 4.
- Ask with `FindTheRing.active` and `FindTheRing.daysLeft`.
- Starting a quest that runs changes nothing, and neither does ending one that does not. Once it is over it can start
  again.
- Only `name` has to be there. A quest needs no `group`: with one the game counts the days, not the quest.

## Talking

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

When the talk ends is said by `close`, or by nothing more to say. A name with a `:` behind it is a place to come back
to, and `if` chooses what is said:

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

- `with` says who it is: a troop, or a kind of party (`with partyTemplate.looters`). For one party of yours write
  `when game.encounteredParty = myCaravan;`.
- What a `reply` or a `say` does stands under it, among what is said next.
- Several `say … when …;` under one another are a choice too: the first that fits is said. Let the last one have no
  `when`; if none fits, the talk is stuck.
- The names of the places (`questions:`) hold in their own talk only. `goto` also goes to another talk: `talk Business;`
  is reached with `goto business;`.

To add to one of the game's own talks, name it: `talk tavernkeeperTalk;`. What a talk has to remember from one line to
the next is a `var` in it:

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

### One for each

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

- `option for … in … 'text' do` stands in a menu once for each. The game's menus are short, so eight are shown at a time,
  and `More...` goes on to the next ones.
- `reply for … in … 'text' do` is an answer for each, a hundred at most.
- What it goes over: `towns`, `castles`, `villages`, `lords`, `kingdoms`, numbers (`1..5`), a list of yours. `where` says which.
- `case` in a talk says one thing or another. With `say` in it, it needs an `else`.

## In a battle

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

Each kind of fight is a mission of its own in `missions/`: extend those you want. `over` takes several,
`hud BreathBar over LeadCharge, VillageRaid;`. The game shows one screen at a time, so the bar goes away while the
orders are open and comes back after them.

The game keeps its own use of a key you ask about: Shift looks closer and R turns the camera, so choose another.

### Where things are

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

A `Position` is a value like any other: a variable, a field of a `record`, a list and a parameter hold one, and the save
keeps it. `(12, 7)` is a place by its numbers, in metres; `x`, `y` and `z` read and set them, `move` goes right, forward
and up from where it looks, and `rotate(0, 0, 90)` turns it. `distanceTo` counts centimetres. A place you keep is exact
to the centimetre and to the degree, up to 2600 metres from the middle of the map; which way it leans is not kept.

Everything the engine can do has a word of this kind: `uw words agent` lists what an agent has, and `uw words` with the
Module System's name of an operation, `uw words agent_set_scripted_destination`, says how it is written here.

## A fight of your own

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

It happens in the field your party stands in: snow in the north, sand in the desert. `scene := currentTown.arena;`, or
the name of a scene, takes it somewhere else.

`spawn` says who is there. The player is on team 0 and everybody else on team 1, against you, unless `team` says
otherwise. Everyone comes as they are; with `items` they wear and carry only those. How many goes in front when it is a
plain number, and behind `count` when it is worked out. They stand where the game's own battles and duels stand; `at 5` names
another entry point of the scene, and each `spawn` needs its own. Not every scene has the same points, so look at yours
in the game once.

You win when no enemy stands any more and lose when you fall, or when you press Tab and give up. `BridgeFight.win;` and
`BridgeFight.lose;` end it yourself, for example in `every 60 seconds once do`. Then the menu you came from is open
again; `on win do Reward.jump;` leads to another. With nobody against you it is a scene to walk in, and Tab leaves it.

The keys and moments of the chapter before work here too.

## Playing together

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

In multiplayer the mod runs on every machine by itself: on the server, which decides, and on that of each player, who
sees what he is told. A `message` goes from one to the other.

- `to players` is sent by the server: `Scored.send(all, …)`, or `Scored.send(one, …)` to one `Player`.
- `to server` is sent by a player: `AskGold.send(50)`. In its `on` the `sender` is who sent it.
- `message('…') to players;` shows a line to all of them, `to sender` to one.
- A message carries up to six values and one text: numbers, `boolean`, `real`, things (`Item`, `Agent`, `Player` …). They go as
  whole numbers up to two thousand millions; a `Position` does not fit.
- Never believe what comes to the server: somebody may have changed their game. A value that is none of its kind stops the
  message, but whether 5000 is too much gold only you can say.
- `if number in Item then` asks if there is such an item; it works with every kind.
- Everybody needs the same version of the mod. Who hosts the game gets the messages to the players too, and so do you when
  you play alone.

This was not tried between two machines yet.

## Trying it

A file that ends in `.play` is a test. `uw test` runs all of them, and then lets a robot loose in your mod.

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

| In a `.play` file | |
|---|---|
| `menu Name`, `camp`, `go praven`, `talk king_harlaus` | go somewhere, speak to somebody |
| `pick "words of it"` | an option, a reply, or something to click on a screen; in a list `pick "Name of the row: words"` |
| `put 2 50` | give the second thing on a screen a value |
| `wait 5 days`, `wait 3 hours` | time goes by on the map; you leave the menu for it |
| `ride praven`, `peace on` | rides hour by hour, and you can be caught; with `peace on` nobody hunts you |
| `fight`, `press r`, `hold left_shift`, `wait 5 seconds` | in a battle: fight it out, keys, time (a rough model of the real thing) |
| `run Name 5 Swadia` | one of your procedures |
| `set gold 500`, `set $yourVariable 3` | change something |
| `expect gold = 505`, `expect $yourVariable >= 3` | `=`, `!=`, `<`, `>`, `<=`, `>=` |
| `expect text "…"`, `expect no text "…"` | what was shown |
| `expect option "…"`, `expect no option "…"` | what can be picked |
| `expect menu = Name` | where you are |

Then the robot plays by itself. It makes every choice, answers every talk, uses everything on your screens, fights your
missions with the keys they ask about, begins and ends your quests, and lets days pass. Last it counts:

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

Reached means that it ran, not that it does what you want: only `expect` lines tell that. What the robot does not reach
you can reach for it with a `.play` file. It plays the same way every time; `uw test --longer 3` lets it play three
times as much.

What `uw test` lists under *Not verified* has no effect outside the game: look at that in the game itself.

## Whole examples

`uw add` lists small, finished pieces: a bank, a caravan, a ferry, fights in the arena. `uw add bank` copies one into
your mod, where you can read and change it. They are in [pieces/](../pieces/README.md).

`uw explain Praven` tells what a name is and where it is used. `uw words gold` finds the words that have to do with
something.
