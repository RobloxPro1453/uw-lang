//! Writing a mod in an editor: `uw lsp` on a whole project of `uw new`, asked as VS Code and Zed ask it. Runs where the
//! game's atlas is.

use std::path::Path;

use serde_json::{json, Value};

mod editor;
use editor::{uri, Editor};

const MINE: &str = "// what a town owes
record Town;
  tax: integer;  // each week
  keeper: Troop;
end;

var
  myGoal: Town;

// Gives somebody denars.
procedure Reward(who: Troop; much: integer);
begin
  inc(who.gold, much);
end;

function PriceOf(place: Town): integer;
begin
  return place.tax * 2;
end;

procedure Meet(place: Town);
var
  cost: integer;
begin
  Reward(Player, 5);
  Player.reward(PriceOf(place));
  cost := place.priceOf;
  place.keeper := KingHarlaus;
  myGoal := place;
  message('{place.name}: {place.tax} {cost}');
  // here
end;
";

const OTHER: &str = "menu OldMill;
begin
  text := 'The wheel has not turned for years.';

  option 'Pay the miller.' do
    Reward(Player, 3);

  option 'Look at the ledger.' do
    Ledger.start;
end;

screen Ledger;
begin
  label 'What the mill owes' size 2;
  button 'Done' do
    close;
end;
";

#[test]
fn a_mod_is_written_in_an_editor() {
    let Some((mut editor, dir)) = Editor::on_new_project("modum") else { return };

    names_of_files_that_were_never_saved(&mut editor);
    a_name_is_gone_when_it_is_taken_back(&mut editor);
    what_can_stand_here(&mut editor);
    from_a_name_to_what_it_means(&mut editor);
    another_name(&mut editor, &dir);
    a_name_the_game_has_too(&mut editor, &dir);
    several_mistakes_at_once(&mut editor);
    a_quest_that_was_never_saved(&mut editor);
    a_fight_of_ones_own(&mut editor);
    a_list_and_a_talk_that_remembers(&mut editor);
    a_kind_of_your_own(&mut editor);
    what_the_files_tell_each_other(&mut editor);
    the_words_of_the_language(&mut editor);
    a_trap_is_a_warning(&mut editor);
    a_save_takes_names_away(&mut editor, &dir);

    editor.end();
}

/// What stands in one file is known in the others, or wrong there: the editor says it as the build does, whichever
/// file was typed first.
#[test]
fn the_editor_says_what_the_build_says() {
    let Some((mut editor, _)) = Editor::on_new_project("both") else { return };
    let sky = "type Sky = (Dawn, Dusk);\n";
    let watch = "card Watch(wage, sky := Dusk);\nbegin\n  procedure SelfPay;\n  var s: Sky;\n  begin\n    s := Self.sky;\n    inc(Ymira.gold, s + Sky.count);\n  end;\nend;\n";
    let gate = "watch Gate;\nbegin\n  wage := 5;\nend;\n\nprocedure Look;\nbegin\n  GatePay;\n  inc(Ymira.gold, Watch.count);\nend;\n";
    let none: [&str; 0] = [];

    // what a step writes into the text is there for the other files: constants under one word, the names of a type, the
    // holder of a text, what a card and a list are made into
    let told = "const\n  most = 5;\n  least = 2;\nvar\n  motto: text;\nconst helpers = [Ymira, Rolf];\n";
    let uses = "procedure Ask(n: integer);\nbegin\n  motto := 'Hey';\n  inc(helpers[n].gold, least + most + Dusk);\n  message('{Sky[n]} {motto} {UwTextMotto.name}');\n  GatePay;\nend;\n";
    assert_eq!(editor.as_the_build(&[("told.uw", told), ("uses.uw", uses), ("sky.uw", sky), ("watch.uw", watch), ("gate.uw", gate)]), none);

    // numbers with a fraction
    let rates = "var rate: real := 1.5;\nrecord Town; tax: real; end;\nfunction Half(much: real): real;\nbegin\n  return much / 2;\nend;\n";
    let uses = "procedure Pay;\nbegin\n  Praven.tax := Half(rate) + 1;\n  Player.gold := round(Praven.tax * 3);\n  message('{rate} {Praven.tax}');\nend;\n";
    assert_eq!(editor.as_the_build(&[("rates.uw", rates), ("uses.uw", uses)]), none);
    assert_eq!(editor.as_the_build(&[("rates.uw", rates), ("uses.uw", &uses.replace("round(Praven.tax * 3)", "rate"))]), ["uses.uw: line 4: `gold` is a whole number; write `round(…)`"]);

    // what a procedure is given may come back or be left out, and one may stand inside another
    let deeds = "type Judge = function(gold: integer): integer;\nvar judge: Judge;\n\nfunction Double(gold: integer): integer;\nbegin\n  result := gold * 2;\nend;\n\nprocedure Halves(all: integer; var a: integer; b: integer := 5);\nbegin\n  a := all div 2 + b;\nend;\n";
    let asks = "procedure Feast(guests: integer);\nvar bill, less: integer;\n  procedure Course(price: integer);\n  begin\n    bill := bill + price * guests;\n  end;\nbegin\n  Course(5);\n  Halves(bill, less);\n  Halves(bill, less, b := 2);\n  judge := Double;\n  if judge <> none then message('{judge(less)} {bill}');\nend;\n";
    assert_eq!(editor.as_the_build(&[("deeds.uw", deeds), ("asks.uw", asks)]), none);
    // one slip in an inner one is one mistake, and none where it is called
    let slip = asks.replace("bill + price", "bilt + price");
    assert_eq!(editor.as_the_build(&[("deeds.uw", deeds), ("asks.uw", &slip)]), ["asks.uw: line 5: nothing is called `bilt` here"]);
    assert_eq!(editor.as_the_build(&[("deeds.uw", deeds), ("asks.uw", &asks.replace("bill, less);", "5, 6);"))]), ["asks.uw: line 9: `a` of `Halves` comes back, so a variable stands here, not a value"]);

    // a card, its kind, and a type the kind uses
    assert_eq!(editor.as_the_build(&[("watch.uw", watch), ("sky.uw", sky), ("gate.uw", gate)]), none);
    // the type changes, and with it a kind of card in a file nobody types in
    editor.write("watch.uw", watch);
    editor.write("gate.uw", gate);
    editor.write("sky.uw", sky);
    assert_eq!(editor.write("sky.uw", "type Sky = (Noon);\n"), []);
    let gone = editor.write("gate.uw", &format!("{gate}\n"));
    assert!(gone.iter().any(|(line, told)| *line == 1 && told.starts_with("watch.uw: line ") && told.to_lowercase().contains("dusk")), "{gone:?}");
    editor.write("sky.uw", sky);
    assert_eq!(editor.write("gate.uw", gate), []);
    ["watch.uw", "gate.uw", "sky.uw"].iter().for_each(|file| drop(editor.write(file, "")));

    // a mistake in a kind stands where the kind does
    let kind = "const helpers = [Ymira, Rolf];\ncard Post(who);\nbegin\n  procedure SelfPay;\n  begin\n    inc(helpers[Self.who].gold, 1);\n  end;\nend;\n";
    let card = "post Gate;\nbegin\n  who := 7;\nend;\n";
    let range = "`helpers` goes from `helpers[0]` to `helpers[1]`";
    assert_eq!(editor.as_the_build(&[("a.uw", &format!("{kind}\n{card}"))]), [format!("a.uw: line 6: {range} (in `post Gate`, a.uw line 10)")]);
    assert_eq!(editor.as_the_build(&[("k.uw", kind), ("g.uw", card)]), [format!("k.uw: line 6: {range} (in `post Gate`, g.uw line 1)")]);
    let screen = "const helpers = [Ymira, Rolf];\n\nscreen Led;\nbegin\n  label 'x' size 2;\n  button 'Done' do\n  begin\n    inc(helpers[7].gold, 1);\n    close;\n  end;\nend;\n";
    assert_eq!(editor.as_the_build(&[("a.uw", screen)]), [format!("a.uw: line 8: {range}")]);
    // also when the lines above it are more in the plain text than here
    let above = "procedure Early;\nbegin\n  if Ymira.gold > 3 then begin inc(Ymira.gold, 1); inc(Ymira.gold, 2); end else begin inc(Ymira.gold, 3); inc(Ymira.gold, 4); end;\nend;\n\ntroop Bob like SwadianFootman;\nbegin\n  name := 'B';\nend;\n\n";
    assert_eq!(editor.as_the_build(&[("k.uw", &format!("{above}{kind}")), ("g.uw", card)]), [format!("k.uw: line 16: {range} (in `post Gate`, g.uw line 1)")]);
    let unknown = format!("{above}{}", kind.replace("helpers[Self.who].gold", "Self.who.gld"));
    let said = editor.as_the_build(&[("k.uw", &unknown), ("g.uw", &card.replace('7', "Ymira"))]);
    assert!(said.len() == 1 && said[0].starts_with("k.uw: line 16: "), "{said:?}");
    // and so does one that shows only when what the card stands for is read
    let lost = kind.replace("helpers[Self.who].gold", "Self.who.gld");
    let card = card.replace('7', "Ymira");
    for files in [vec![("a.uw", format!("{lost}\n{card}"))], vec![("k.uw", lost.clone()), ("g.uw", card.clone())]] {
        let files: Vec<(&str, &str)> = files.iter().map(|(file, text)| (*file, text.as_str())).collect();
        let said = editor.as_the_build(&files);
        assert!(said.len() == 1 && said[0].starts_with(&format!("{}: line 6: ", files[0].0)) && said[0].contains("(in `post Gate`"), "{said:?}");
    }

    // a name in a type may be one of the mod's own things, and one of the game's, but no word of the language
    let troop = "troop Dawn like SwadianFootman;\nbegin\n  name := 'D';\nend;\n";
    assert_eq!(editor.as_the_build(&[("t.uw", troop), ("sky.uw", sky)]), none);
    assert_eq!(editor.as_the_build(&[("t.uw", troop), ("sky.uw", "type Sky = (Dawn, Rain);\n")]), none);
    assert_eq!(editor.as_the_build(&[("t.uw", troop), ("sky.uw", "type Sky = (Dawn, End);\n")]), ["sky.uw: line 1: `End` is a word of the language, which nothing can be called; pick another name: `MyEnd`"]);

    // a list of all sorts is told once, where it stands
    let mix = "`mix` is a Party in `Praven` and a Troop in `Ymira`; asked by number it must be the same in all";
    let list = "const mix = [Ymira, Praven];\n";
    let asks = "procedure P(n: integer);\nbegin\n  message('{mix[n].name}');\nend;\n";
    assert_eq!(editor.as_the_build(&[("l.uw", list), ("u.uw", asks)]), [format!("l.uw: line 1: {mix}")]);
    assert_eq!(editor.as_the_build(&[("l.uw", &format!("{list}\n{asks}"))]), [format!("l.uw: line 1: {mix}")]);
    let (own, other) = (editor.write("l.uw", list), editor.write("u.uw", asks));
    assert_eq!((own, other), (vec![], vec![(3, format!("l.uw: line 1: {mix}"))]), "nobody asked before");
    assert_eq!(editor.write("l.uw", &format!("{list}\n")), [(1, mix.to_owned())], "now somebody does");
    ["l.uw", "u.uw"].iter().for_each(|file| drop(editor.write(file, "")));

    // a variable or a field that is refused is a mistake where it is told
    let home = "var home: Town;\n\nprocedure Go;\nbegin\n  home := Praven;\nend;\n";
    let refused = |line: usize| format!("a.uw: line {line}: `real` is a word of the language, which nothing can be called; pick another name: `myReal`");
    assert_eq!(editor.as_the_build(&[("a.uw", &home.replace("home", "real"))]), [refused(1)]);
    let user = "procedure Stay;\nbegin\n  home := Praven;\nend;\n";
    assert_eq!(editor.as_the_build(&[("a.uw", "\nvar real: Town;\n"), ("b.uw", &user.replace("home", "real"))]), [refused(2)]);
    // what the game calls so itself is none
    assert_eq!(editor.as_the_build(&[("a.uw", home), ("b.uw", user)]), none);
    let own = "var coins: integer;\nrecord Town;\n  stock: integer;\nend;\n";
    assert_eq!(editor.as_the_build(&[("a.uw", own), ("b.uw", "procedure P;\nbegin\n  coins := Praven.stock;\nend;\n")]), none);
    assert_eq!(editor.as_the_build(&[("a.uw", own), ("b.uw", "var\n  coins: integer;\n")]), ["b.uw: line 2: there are two `coins`: the first stands in a.uw, line 1; give one of them another name"]);
    let many = "record Town;\n  name: integer;\n  size: Nowhere;\nend;\nvar pay: Nothing;\n";
    assert_eq!(editor.as_the_build(&[("a.uw", many)]).len(), 3);

    // one kind in two files is told in both, and what stands behind it is known all the same
    let second = "type Sky = (Noon);\ntype Wind = (Calm, Storm);\n";
    let wind = "procedure Blow;\nbegin\n  inc(Ymira.gold, Wind.count);\nend;\n";
    let twice = |file: &str, other: &str| format!("{file}: line 1: there is already a kind called `Sky`, in {other}");
    assert_eq!(editor.as_the_build(&[("a.uw", sky), ("b.uw", second), ("c.uw", wind)]), [twice("a.uw", "b.uw"), twice("b.uw", "a.uw")]);
    // the names they share are no further mistake
    assert_eq!(editor.as_the_build(&[("a.uw", sky), ("b.uw", sky)]).len(), 2);
    // nor is a constant in two files hidden
    assert_eq!(editor.as_the_build(&[("a.uw", "const most = 5;\n"), ("b.uw", "const most = 6;\n")]).len(), 1);
    assert_eq!(editor.as_the_build(&[("a.uw", "const\n  least = 1;\n  most = 5;\n  most = 6;\n")]).len(), 1);
    // its new value counts at once
    let list = "var prices: array[1..most] of integer;\nprocedure P;\nbegin\n  prices[4] := 1;\nend;\n";
    editor.write("a.uw", "const most = 5;\n");
    assert_eq!(editor.write("b.uw", list), []);
    assert_eq!(editor.write("a.uw", "const most = 0;\n"), []);
    let short = editor.write("b.uw", &format!("{list}\n"));
    assert!(short.iter().any(|(line, told)| *line == 1 && told.contains("ends before it begins")), "{short:?}");
    ["a.uw", "b.uw"].iter().for_each(|file| drop(editor.write(file, "")));
    let same = "card Post(who);\n";
    let twice = |file: &str, other: &str| format!("{file}: line 1: there is already a kind of card called `Post`, in {other}");
    assert_eq!(editor.as_the_build(&[("a.uw", same), ("b.uw", same)]), [twice("a.uw", "b.uw"), twice("b.uw", "a.uw")]);
    editor.end();
}

/// The same for what the language makes other lines of, beside the test above so that neither waits for the other.
#[test]
fn the_editor_says_what_the_build_says_of_what_is_made() {
    let Some((mut editor, _)) = Editor::on_new_project("made") else { return };
    the_game_is_changed(&mut editor);
    the_words_of_the_engine(&mut editor);
    what_happens_later(&mut editor);

    editor.end();
}

#[test]
fn the_editor_says_what_the_build_says_of_many() {
    let Some((mut editor, _)) = Editor::on_new_project("many") else { return };
    one_for_each(&mut editor);
    what_a_card_wears(&mut editor);
    what_players_tell_each_other(&mut editor);
    what_comes_to_mind_first(&mut editor);

    editor.end();
}

/// Mods as somebody writes them who never read the manual. Each mistake is told once, on its line, and nothing that is
/// right or only follows from another one: typed in, opened from the disk and by `uw check`.
#[test]
fn every_true_mistake_and_no_other() {
    let Some((mut editor, _)) = Editor::on_new_project("slips") else { return };
    // `--- b.uw` begins another file; then what is wrong: the file, the line and a part of what is said
    let cases: &[(&str, &[(&str, usize, &str)])] = &[
        // a `begin` nobody ends is one mistake, in the thing it stands in
        ("procedure A;\nbegin\n  if Player.gold > 5 then\n  begin\n    message('a');\nend;\n\nprocedure B;\nbegin\n  message('b');\nend;\n", &[("a.uw", 6, "`end` is missing for the `begin` in line 4")]),
        ("procedure A;\nbegin\n  message('a');\nprocedure B;\nbegin\n  message('b');\nend;\n", &[("a.uw", 3, "`end` is missing for the `begin` in line 2")]),
        ("menu Camp1;\nbegin\n  text := 'x';\n  option 'A' do\n  begin\n    message('a');\n\n  option 'B' do\n    Camp1.jump;\nend;\n\nmenu Camp2;\nbegin\n  text := 'x';\n  option 'A' do\n    Camp1.jump;\nend;\n", &[("a.uw", 10, "for the `begin` in line 5")]),
        // each on its own line
        ("var\n  goalOne: Twon;\n  goalTwo: Twon;\n", &[("a.uw", 2, "nothing is a `Twon`"), ("a.uw", 3, "nothing is a `Twon`")]),
        // behind a wrong head or a lone statement the rest is read
        ("procedure A;\nbegin\n  if Player.golld > 3 then\n    message('a');\n  foo();\n  for place in twns do\n    message('x');\n  while Player.golld > 3 do\n    zap();\n  Player.strenght := 3;\nend;\n", &[("a.uw", 3, "`.golld`"), ("a.uw", 5, "`foo`"), ("a.uw", 6, "`twns`"), ("a.uw", 8, "`.golld`"), ("a.uw", 9, "`zap`"), ("a.uw", 10, "`.strenght`")]),
        ("menu Camp1;\nbegin\n  text := 'x';\n  option 'A' when Player.golld > 0 do\n    foo();\n  option 'B' do\n    bar();\nend;\n", &[("a.uw", 4, "`.golld`"), ("a.uw", 5, "`foo`"), ("a.uw", 7, "`bar`")]),
        ("on afterMissionStart do foo();\n\non afterMissionStart do bar();\n", &[("a.uw", 1, "nobody would hear"), ("a.uw", 1, "`foo`"), ("a.uw", 3, "nobody would hear"), ("a.uw", 3, "`bar`")]),
        ("extend troop Ymira;\nbegin\n  level := 'x'; zork := 2;\nend;\n", &[("a.uw", 3, "a number for `level`, and this is a text"), ("a.uw", 3, "`.zork`")]),
        ("procedure Q;\nbegin\n  Player.golld := 5; Player.strenght := 3;\nend;\n", &[("a.uw", 3, "`.golld`"), ("a.uw", 3, "`.strenght`")]),
        // what the file tells is known, though there is a mistake in it
        ("var\n  coins: integer;\n\nprocedure Pay(who: Troop; much: integer);\nbegin\n  inc(who.gold, much);\nend;\n\nprocedure Q;\nbegin\n  coins := 5;\n  Pay(Player);\nend;\n\ntroop Bard like Ymira;\nbegin\n  name := 'B';\n  pluralName := 'B';\nend;\n\nprocedure R;\nbegin\n  Bard.gold := coins;\nend;\n", &[("a.uw", 12, "`Pay` takes 2 values")]),
        ("item Lute like PracticeSword;\nbegin\n  name := 'L';\nend;\n--- b.uw\nitem Lute like PracticeSword;\nbegin\n  name := 'M';\nend;\n", &[("b.uw", 1, "`Lute`")]),
        ("talk Hey with Ymira;\nbegin\n  say 'Hi';\n  goto nowhere;\nend;\n", &[("a.uw", 1, "nothing leads to the talk `Hey`"), ("a.uw", 4, "the talk goes on in `nowhere`")]),
        // told with a mistake is told
        ("const rent = twnty;\nprocedure P;\nbegin\n  dec(Player.gold, rent);\nend;\n", &[("a.uw", 1, "`twnty`")]),
        ("record Town;\n  savings: integr;\nend;\n--- b.uw\nprocedure Q(place: Town; much: integer);\nbegin\n  inc(place.savings, much);\nend;\n", &[("a.uw", 2, "nothing is an `integr`")]),
        ("function F(a: integer): integr;\nbegin\n  return a;\nend;\nprocedure P;\nbegin\n  message('{F(3)}');\nend;\n", &[("a.uw", 1, "`integr`")]),
        ("procedure Save(place: Twn; much: integer);\nbegin\n  inc(Player.gold, much);\nend;\n--- b.uw\nprocedure P;\nbegin\n  Save(Praven, 3);\n  Save(Praven);\nend;\n", &[("a.uw", 1, "`Twn`"), ("b.uw", 4, "takes 2 values")]),
        ("procedure P;\nbegin\n  message('a);\nend;\n", &[("a.uw", 3, "no closing `'`")]),
        ("procdure B;\nbegin\n  message('a');\n  foo();\nend;\nprocedure C;\nbegin\n  B;\nend;\n", &[("a.uw", 1, "`procdure` is no kind of record; did you mean `procedure`?"), ("a.uw", 4, "`foo`")]),
        // values of the wrong kind on a quest
        ("quest FindIt;\nbegin\n  name := Find it;\n  description := Praven;\n  reward := Ymira\n  on finish do\n    Player.golld := 5;\nend;\n", &[("a.uw", 3, "`'Find it'`"), ("a.uw", 4, "`'Praven'`"), ("a.uw", 5, "`;` is missing"), ("a.uw", 5, "`reward` is a number, and `Ymira` is a troop"), ("a.uw", 7, "`.golld`")]),
        // a procedure at a wrong place
        ("procedure A;\nbegin\n  procedure B;\n  begin\n    foo();\n  end;\n  B;\nend;\n", &[("a.uw", 3, "`B` cannot stand here: a procedure inside another one stands above its `begin`"), ("a.uw", 5, "`foo`")]),
        // above the `begin` it is right, and what is wrong in one tells nothing false of the other
        ("var kept: integer;\n\nprocedure A;\n  procedure B(kept: integer);\n  begin\n    inc(kept, 1);\n  end;\nbegin\n  B(2);\nend;\n", &[("a.uw", 4, "`kept` is a variable of the whole mod already")]),
        ("procedure A;\n  procedure B;\n  begin\n    dec(Player.gold, 1);\n  end;\nbegin\n  if Player.gold > 3 then\n  begin\n    B;\nend;\n", &[("a.uw", 10, "`end` is missing for the `begin` in line 8")]),
        ("procedure A;\nbegin\n  message('a);\n  dec(Player.gold, 1);\nend;\n", &[("a.uw", 3, "this text has no closing")]),
        ("procedure Outer;\nvar total: integer;\n  procedure Inner(n: integer);\n  begin\n    total := total + m;\n  end;\nbegin\n  Inner('five');\n  Inner(5, 6);\nend;\n", &[("a.uw", 5, "`m`"), ("a.uw", 8, "`n` of `Inner` is an integer"), ("a.uw", 9, "`Inner` takes one value")]),
        // a name is said as it is written, with the right `a` before it
        ("const lev = 5;\nextend troop Ymira;\nbegin\n  level := lev;\nend;\nprocedure P(a: Troop);\nbegin\n  GiveCenterToFactin(Praven, 3);\n  P(Praven);\nend;\n", &[("a.uw", 4, "write the number itself"), ("a.uw", 8, "`GiveCenterToFactin`"), ("a.uw", 9, "is a Troop, and this is a Party")]),
        // what somebody would write who knows other languages
        ("procedure Roll;\nvar dice: integer;\nbegin\n  dice := random(6);\n  case dice of\n    1: message('one');\n    2: Player.gld := 5;\n  end;\n  repeat\n    dice := dise - 1;\n  until dice < 0 or foo;\n  for i = 1 to 5 do\n    boo(dice);\nend;\n", &[("a.uw", 7, "`.gld`"), ("a.uw", 10, "`dise`"), ("a.uw", 11, "`foo`"), ("a.uw", 12, "`for i := 1 to 10 do`"), ("a.uw", 13, "`boo`")]),
        ("talk start with BlakKnight;\nbegin\n  say 'Hi {Player.nam}';\n  reply 'Fight.' when Player.levl > 5 do\n    goto fight;\nend;\n", &[("a.uw", 1, "`BlakKnight`"), ("a.uw", 3, "`.nam`"), ("a.uw", 4, "`.levl`"), ("a.uw", 5, "`fight`")]),
        ("var\n  score;\n  names: list of integer;\n\nprocedure Add(n: integer);\nbegin\n  score := score + n;\n  unknwn := unknwn + 1;\nend;\n", &[("a.uw", 2, "`score: integer;`"), ("a.uw", 8, "`unknwn`")]),
        ("item LongAxe like GreatAxe1;\nbegin\n  name := 'Long Axe';\n  swingDamage := 'heavy';\nend;\n", &[("a.uw", 1, "`GreatAxe1`"), ("a.uw", 4, "`swingDamage`")]),
        // a message between players, and another mistake that is only seen later
        ("message Shout(words: text) to players;\non Shout do\n  Shout.send(all, words);\nprocedure P;\nbegin\n  Player.gld := 5;\nend;\n", &[("a.uw", 3, "only the server can send `Shout`"), ("a.uw", 6, "`.gld`")]),
        // right as it is
        ("party MyCamp like Praven;\nbegin\n  name := 'My Camp';\n  position := (5, 7.5);\nend;\n", &[]),
    ];
    for (text, wanted) in cases {
        let mut files = vec![("a.uw", *text)];
        if let Some((one, other)) = text.split_once("--- b.uw\n") {
            files = vec![("a.uw", one), ("b.uw", other)];
        }
        let told = editor.as_the_build_and_the_disk(&files);
        let mut left = told.clone();
        for (file, line, part) in *wanted {
            // `as_the_build` leaves out what comes behind that
            let part = part.split("; did you mean").next().unwrap_or(part);
            let at = left.iter().position(|said| said.starts_with(&format!("{file}: line {line}: ")) && said.contains(part));
            left.remove(at.unwrap_or_else(|| panic!("{text}\nline {line} of {file}, {part}: {told:#?}")));
        }
        assert_eq!(left, Vec::<String>::new(), "{text}");
    }
    editor.end();
}

/// A mistake is told within about a second, though there are many.
#[test]
fn many_mistakes_are_no_longer_a_wait() {
    let Some((mut editor, _)) = Editor::on_new_project("many") else { return };
    let lines: String = (0..40).map(|n| format!("  if Player.golld{n} > 3 then\n    foo{n}();\n")).collect();
    let text = format!("procedure P;\nbegin\n{lines}end;\n");
    editor.write("a.uw", "");
    let begun = std::time::Instant::now();
    let told = editor.write("a.uw", &text);
    assert!(begun.elapsed() < std::time::Duration::from_secs(4), "{:?}", begun.elapsed());
    assert!(told.len() > 30, "{told:#?}");
    editor.end();
}

/// What a file on the disk tells is its own when somebody types in it, and in those that use it.
#[test]
fn a_file_on_the_disk_may_be_typed_in() {
    let Some((mut editor, dir)) = Editor::on_new_project("disk") else { return };
    let tells = "const\n  most = 5;\n  least = 2;\ntype Sky = (Dawn, Dusk);\nvar prices: array[1..most] of integer;\nconst helpers = [Ymira, Rolf];\n";
    let uses = "const other = [Ymira];\ntype Wind = (Calm, Storm);\nprocedure P(n: integer; s: Sky);\nbegin\n  prices[n] := Wind.count + most;\n  inc(helpers[n].gold, 1);\n  message('{Sky[s]}');\nend;\n";
    for (file, text) in [("tells.uw", tells), ("uses.uw", uses)] {
        std::fs::write(dir.join(file), text).expect("write");
    }
    assert_eq!(editor.write("tells.uw", &format!("{tells}\n")), []);
    // each of these changes something the other file has to do with
    for (from, to) in [("(Dawn, Dusk)", "(Dawn, Noon, Dusk)"), ("[Ymira, Rolf]", "[Ymira]"), ("most = 5", "most = 7"), ("var prices", "var coins: integer;\nvar prices")] {
        assert_eq!(editor.write("tells.uw", &tells.replace(from, to)), [], "{to}");
        assert_eq!(editor.write("uses.uw", &format!("{uses}\n")), [], "{to}");
        assert_eq!(editor.write("uses.uw", uses), [], "{to}");
    }
    let twice = editor.write("uses.uw", &format!("{uses}const most = 1;\n"));
    assert_eq!(twice, [(9, "there are two `most`: the first stands in tells.uw, line 2; give one of them another name".to_owned())]);
    editor.end();
}

/// Two files on the disk tell one variable or field; somebody puts that right in one of them, and types in no other.
#[test]
fn what_two_files_told_is_right_when_one_tells_it_no_more() {
    let Some((mut editor, dir)) = Editor::on_new_project("twice") else { return };
    let town = |is: &str| format!("record Town;\n  tax: {is};\nend;\n");
    let uses = "procedure P;\nbegin\n  motto := 'Hey';\nend;\n";
    // the file that is typed in, what it says then, and the other one
    let cases = [("coins", "var coins: integer;\n".to_owned(), "\n".to_owned(), "var coins: integer;\n".to_owned()), ("tax", town("integer"), town("boolean"), town("boolean")), ("motto", "var motto: integer;\n".into(), "\n".into(), "var motto: text;\n".into()), ("saying", "var saying: text;\n".into(), "\n".into(), "var saying: integer;\n".into())];
    for (name, one, _, two) in &cases {
        std::fs::write(dir.join(format!("{name}_a.uw")), one).expect("write");
        std::fs::write(dir.join(format!("{name}_b.uw")), two).expect("write");
    }
    std::fs::write(dir.join("motto_u.uw"), uses).expect("write");
    let mut left = Vec::new();
    for (name, one, then, two) in &cases {
        let other = format!("{name}_b.uw");
        assert_eq!(editor.write(&other, two).len(), 1, "{name}: it is told twice");
        editor.write(&format!("{name}_a.uw"), then);
        left.extend(editor.write(&other, two).into_iter().map(|said| (other.clone(), said)));
        if *name == "motto" {
            left.extend(editor.write("motto_u.uw", uses).into_iter().map(|said| ("motto_u.uw".to_owned(), said)));
        }
        // and wrong again when it is as it was
        editor.write(&format!("{name}_a.uw"), one);
        assert_eq!(editor.write(&other, two).len(), 1, "{name}: it is told twice again");
        editor.write(&format!("{name}_a.uw"), then);
    }
    assert_eq!(left, []);
    editor.end();
}

/// A type that comes after the kind of card that uses it: what was wrong on the disk is right again, and stays so when
/// it is saved.
#[test]
fn a_mistake_goes_when_another_file_puts_it_right() {
    let Some((mut editor, dir)) = Editor::on_new_project("later") else { return };
    let gate = "watch Gate;\nbegin\n  wage := 5;\nend;\n";
    std::fs::write(dir.join("watch.uw"), "card Watch(wage);\nbegin\n  procedure SelfPay;\n  var s: Sky;\n  begin\n    s := Dusk;\n    inc(Ymira.gold, s);\n  end;\nend;\n").expect("write");
    std::fs::write(dir.join("gate.uw"), gate).expect("write");
    assert_eq!(editor.write("gate.uw", gate).len(), 1);
    let sky = "type Sky = (Dawn, Dusk);\n";
    assert_eq!(editor.write("sky.uw", sky), []);
    assert_eq!(editor.write("gate.uw", &format!("{gate}\n")), []);
    std::fs::write(dir.join("sky.uw"), sky).expect("write");
    editor.save("sky.uw");
    // the project may be read again behind the editor's back meanwhile
    for n in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(editor.write("gate.uw", &format!("{gate}{}", "\n".repeat(n % 2))), []);
    }
    editor.end();
}

fn names_of_files_that_were_never_saved(editor: &mut Editor) {
    assert_eq!(editor.write("mine.uw", MINE), []);
    assert_eq!(editor.write("other.uw", OTHER), [], "`Reward` stands in the other open file");
}

fn a_name_is_gone_when_it_is_taken_back(editor: &mut Editor) {
    let more = format!("{MINE}\nconst toll = 7;\n\nprocedure Passing(who: Troop);\nbegin\n  inc(who.gold, toll);\nend;\n");
    let calls = OTHER.replace("Reward(Player, 3)", "Passing(Player)");
    assert_eq!((editor.write("mine.uw", &more), editor.write("other.uw", &calls)), (vec![], vec![]));
    editor.type_in("mine.uw", MINE);
    let other = uri(&editor.dir.join("other.uw"));
    let told = editor.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["uri"] == other.as_str());
    assert!(told["params"]["diagnostics"][0]["message"].as_str().is_some_and(|told| told.to_lowercase().contains("passing")), "{told}");
    assert_eq!(editor.write("other.uw", OTHER), []);
}

fn what_can_stand_here(editor: &mut Editor) {
    // the mod's own come before the game's
    editor.offers(MINE, "place.|", &["tax", "keeper", "priceOf", "meet"]);
    editor.offers(MINE, "place.keeper.|", &["reward"]);
    editor.offers(MINE, "Player.rew|", &["reward"]);
    editor.offers(MINE, "Rew|", &["Reward"]);
    editor.offers(MINE, "myGo|", &["myGoal"]);
    editor.offers(MINE, "myGoal := |", &["myGoal", "place"]);
    editor.offers(MINE, "Reward(|", &["Player"]);
    editor.offers(MINE, "OldM|", &["OldMill"]);
    editor.offers(MINE, "for other in |", &["towns", "companions"]);
    editor.offers(MINE, "message('You owe {pl|", &["place"]);
    editor.offers(MINE, "message('You owe {place.t|", &["tax"]);
    assert_eq!(editor.offered(MINE, "message('pla|"), Vec::<Value>::new(), "words of a text are the modder's");
    assert_eq!(editor.offered(MINE, "// pla|"), Vec::<Value>::new());
    // the value it is called on is not asked for again
    let reward = editor.offered(MINE, "Player.rew|").remove(0);
    assert_eq!((&reward["labelDetails"]["detail"], &reward["documentation"]["value"]), (&json!("(much: integer)"), &json!("Gives somebody denars.")));
    assert_eq!(reward["textEdit"]["newText"], "reward($0)");
    // what a card, a menu, a screen and a talk hold
    let card = |head: &str| MINE.replace("procedure Meet", &format!("{head};\nbegin\n  // here\nend;\n\nprocedure Meet"));
    editor.offers(&card("quest FindIt"), "|", &["name", "days", "reward", "experience", "giver", "on start", "on finish", "on fail", "every"]);
    editor.offers(&card("quest FindIt"), "on |", &["start", "finish", "fail"]);
    let days = editor.offered(&card("quest FindIt"), "day|").remove(0);
    assert_eq!((&days["textEdit"]["newText"], &days["detail"]), (&json!("days := ${1:10};"), &json!("how long there is time for it")));
    editor.offers(&card("quest FindIt"), "group := |", &["AllQuests"]);
    editor.offers(&card("mission Bridge"), "|", &["scene", "spawn", "on win", "on lose", "every"]);
    editor.offers(&card("mission Bridge"), "on |", &["win", "lose", "afterMissionStart"]);
    editor.offers(&card("menu Gate"), "|", &["option", "text", "on open"]);
    editor.offers(&card("screen Ledger"), "|", &["label", "button", "heading", "column"]);
    for (typed, wanted) in [("li|", "list"), ("ro|", "row"), ("pa|", "page"), ("pa|", "panel"), ("on o|", "open")] {
        editor.offers(&card("screen Ledger"), typed, &[wanted]);
    }
    let on = |line: &str| card("screen Ledger").replace("  // here", &format!("  {line}"));
    editor.offers(&on("page 'One'\n  begin\n    column\n    begin\n      // here\n    end;\n  end;"), "pan|", &["panel"]);
    editor.offers(&on("list place in towns // here"), "|", &["by", "empty"]);
    editor.offers(&on("list place in towns do\n  begin\n    label 'A' // here\n  end;"), "un|", &["under"]);
    editor.offers(&card("talk start"), "|", &["say", "reply", "when"]);
    editor.offers(&card("mission Raid"), "|", &["every", "every frame"]);
    editor.offers(&card("mission Raid"), "on after|", &["afterMissionStart"]);
    editor.offers(&MINE.replace("cost: integer", "cost: // here").replace("  // here\nend;", "end;"), "te|", &["text"]);
    editor.offers(&card("talk start").replace("  // here", "  when game.conversationTroop = KingHarlaus;\n  say 'Yes?';\n\n  questions:\n  reply 'Again.' do\n    // here"), "goto |", &["questions"]);
    assert_eq!(editor.write("mine.uw", MINE), []);
}

fn from_a_name_to_what_it_means(editor: &mut Editor) {
    for (mark, file, line) in [("Player.rew|ard", "mine.uw", 10), ("{place.t|ax}", "mine.uw", 2), ("my|Goal := place", "mine.uw", 7), ("co|st := place", "mine.uw", 22), ("King|Harlaus", "king_harlaus.uw", 1)] {
        let found = editor.at("definition", "mine.uw", MINE, mark, json!({}))["result"].clone();
        assert!(found[0]["uri"].as_str().is_some_and(|uri| uri.ends_with(file)), "{mark}: {found}");
        assert_eq!(found[0]["range"]["start"]["line"], line, "{mark}: {found}");
    }
    for (mark, wanted) in [("Player.rew|ard", "procedure Reward(who: Troop; much: integer)"), ("place.t|ax *", "Town.tax: integer"), ("place.ke|eper", "Town.keeper: Troop"), ("PriceOf(pl|ace))", "place: Town"), ("who.go|ld", "Troop.gold")] {
        let told = editor.at("hover", "mine.uw", MINE, mark, json!({}))["result"]["contents"]["value"].clone();
        assert!(told.as_str().is_some_and(|told| told.contains(&format!("\n{wanted}\n"))), "{mark}: {told}");
    }
    let found = editor.at("definition", "other.uw", OTHER, "Led|ger.start", json!({}))["result"].clone();
    assert_eq!((found.as_array().map(Vec::len), &found[0]["range"]["start"]["line"]), (Some(1), &json!(11)), "a screen of a file nobody saved: {found}");
    let used = editor.at("references", "mine.uw", MINE, "Player.rew|ard", json!({ "context": { "includeDeclaration": true } }))["result"].clone();
    let lines: Vec<(bool, u64)> = used.as_array().expect("places").iter().map(|one| (one["uri"].as_str().is_some_and(|uri| uri.ends_with("other.uw")), one["range"]["start"]["line"].as_u64().unwrap_or(0))).collect();
    assert_eq!(lines, [(false, 10), (false, 24), (false, 25), (true, 5)]);
    let call = editor.at("signatureHelp", "mine.uw", MINE, "Reward(Player,| 5", json!({}))["result"].clone();
    assert_eq!((&call["signatures"][0]["label"], &call["activeParameter"]), (&json!("Reward(who: Troop; much: integer)"), &json!(1)));
    let marks = "procedure Pay(all: integer; var left, more: integer; tip: integer := 5);\nbegin\n  Pay(1);\nend;\n";
    editor.type_in("marks.uw", marks);
    let call = editor.at("signatureHelp", "marks.uw", marks, "  Pay(1|)", json!({}))["result"].clone();
    assert_eq!(call["signatures"][0]["label"], json!("Pay(all: integer; var left: integer; var more: integer; tip: integer := 5)"));
    editor.write("marks.uw", "");
    let found = editor.ask("workspace/symbol", json!({ "query": "reward" }))["result"].clone();
    assert_eq!(found[0]["name"], "Reward", "the modder's own first");
    let outline = editor.at("documentSymbol", "other.uw", OTHER, "|menu", json!({}))["result"].clone();
    assert_eq!((&outline[0]["name"], &outline[0]["children"][0]["name"]), (&json!("OldMill"), &json!("Pay the miller.")));
}

fn another_name(editor: &mut Editor, dir: &Path) {
    let mut rename = |mark: &str, new: &str| editor.at("rename", "mine.uw", MINE, mark, json!({ "newName": new }));
    let done = rename("Player.rew|ard", "Pay")["result"]["changes"].clone();
    let written = |file: &str| -> Vec<String> { done[uri(&dir.join(file))].as_array().map(|edits| edits.iter().map(|edit| edit["newText"].as_str().unwrap_or_default().to_owned()).collect()).unwrap_or_default() };
    // behind a dot it stays small
    assert_eq!((written("mine.uw"), written("other.uw")), (vec!["Pay".to_owned(), "Pay".into(), "pay".into()], vec!["Pay".to_owned()]), "{done}");
    let inside = rename("place.t|ax *", "duty")["result"]["changes"].clone();
    assert_eq!(inside[uri(&dir.join("mine.uw"))].as_array().map(Vec::len), Some(3), "the one in a text, too: {inside}");
    // nothing is changed where that could break something
    for (mark, new, why) in [("King|Harlaus", "Boss", "belongs to the game"), ("who.go|ld", "coins", "word of the game"), ("my|Goal := place", "cost", "something else in mine.uw line"), ("Player.rew|ard", "PriceOf", "means something else"), ("Player.rew|ard", "begin", "word of the language"), ("Player.rew|ard", "a b", "is no name"), ("Player.rew|ard", "goal__OWN", "the compiler's mark")] {
        let told = rename(mark, new);
        assert!(told["error"]["message"].as_str().is_some_and(|told| told.contains(why)), "{mark} -> {new}: {told}");
    }
    // a saved game finds a field by its name
    std::fs::write(dir.join("fields.lock"), "party 300 = tax: integer\n").expect("write");
    let told = rename("place.t|ax *", "duty");
    std::fs::remove_file(dir.join("fields.lock")).expect("remove");
    assert!(told["error"]["message"].as_str().is_some_and(|told| told.contains("saved game")), "{told}");
}

/// `home`, `Charge` and `order` are the game's as well; the editor shows the mod's, by the names they were given.
fn a_name_the_game_has_too(editor: &mut Editor, dir: &Path) {
    let text = "var\n  home: Town;\n\ntype\n  Orders = (Hold, Charge);\n\nprocedure Give(order: Orders);\nbegin\n  home := Praven;\n  if order = Charge then message('{home} {String.Charge}');\n  inc(Ymira.gold, order);\nend;\n";
    assert_eq!(editor.write("own.uw", text), []);
    let shown = |editor: &mut Editor, mark: &str| editor.at("hover", "own.uw", text, mark, json!({}))["result"]["contents"]["value"].as_str().unwrap_or_default().to_owned();
    for (mark, is) in [("ho|me := Praven", "var home: Town"), ("or|der = Charge", "order: Orders"), ("= Cha|rge then", "Orders = (Hold, Charge)")] {
        let told = shown(editor, mark);
        assert!(told.contains(is) && !told.contains("__"), "{mark}: {told}");
    }
    let stands = editor.at("definition", "own.uw", text, "= Cha|rge then", json!({}))["result"].clone();
    assert_eq!((stands.as_array().map(Vec::len), &stands[0]["range"]["start"]["line"]), (Some(1), &json!(4)), "{stands}");
    // two loops that call theirs the same
    let loops = "procedure Go;\nbegin\n  for who in towns do\n    message('{who.name}');\n  for who in lords do\n    who.gold := 5;\nend;\n";
    editor.write("loops.uw", loops);
    for (mark, wanted) in [("{who.|name", "prosperity"), ("    who.|gold", "strength")] {
        let offers = editor.at("completion", "loops.uw", loops, mark, json!({}))["result"].to_string();
        assert!(offers.contains(wanted), "{mark}: {offers}");
    }
    editor.write("loops.uw", "");
    let offers = editor.at("completion", "own.uw", text, "ho|me := Praven", json!({}))["result"].to_string();
    assert!(offers.contains("\"home\"") && !offers.contains("__own"), "{offers}");
    // the game's files have a `home` of their own
    let done = editor.at("rename", "own.uw", text, "ho|me := Praven", json!({ "newName": "names" }));
    let done = &done["result"]["changes"].as_object().cloned().map(Value::from).unwrap_or(done);
    let files = done.as_object().expect("changes");
    assert_eq!((files.len(), done[uri(&dir.join("own.uw"))].as_array().map(Vec::len)), (1, Some(3)), "{done}");
    // a place that means the game's would mean the mod's from then on
    let takes = "var goal: Town;\n\nprocedure Go;\nbegin\n  goal := Praven;\n  message('{currentTown.name}');\nend;\n";
    assert_eq!(editor.write("own.uw", takes), []);
    let told = editor.at("rename", "own.uw", takes, "go|al := Praven", json!({ "newName": "currentTown" })).to_string();
    assert!(told.contains("`currentTown` is the game's in own.uw line 6"), "{told}");
    // a field of one's own that holds a thing, on a card
    assert_eq!(editor.write("own.uw", "record Troop;\n  seat: Town;\n  wage: real;\n  tall: boolean;\nend;\n\ntroop Porter;\nbegin\n  name := 'Porter';\n  faction := Commoners;\n  seat := Praven;\n  wage := 1.5;\n  tall := Yes;\nend;\n"), []);
    // what a procedure inside is given is known there alone
    let inside = "procedure Outer;\nvar kept: integer;\n  procedure Inner(kept: integer);\n  begin\n    message('{kept}');\n  end;\nbegin\n  kept := 7;\n  Inner(kept);\nend;\n";
    assert_eq!(editor.write("own.uw", inside), []);
    for (mark, lines) in [("Inner(ke|pt: integer", vec![2, 4]), ("ke|pt := 7", vec![1, 7, 8])] {
        let done = editor.at("rename", "own.uw", inside, mark, json!({ "newName": "saved" }));
        let mut at: Vec<u64> = done["result"]["changes"][uri(&dir.join("own.uw"))].as_array().unwrap_or_else(|| panic!("{done}")).iter().map(|edit| edit["range"]["start"]["line"].as_u64().unwrap()).collect();
        at.sort_unstable();
        assert_eq!(at, lines, "{mark}");
    }
    let wrong = editor.write("own.uw", &text.replace("Ymira.gold", "home.gld"));
    assert!(wrong.len() == 1 && !wrong[0].1.contains("__"), "{wrong:?}");
    // what the game's procedure is given has the same name
    let hides = "var center: Town;\n\nextend procedure GiveCenterToFaction;\nbegin\n  center := local.center;\nend;\n";
    assert_eq!(editor.write("own.uw", hides), [(5, "`center` here is your own; what `GiveCenterToFaction` is given is `local.center`".to_owned())]);
    let wrong = editor.write("own.uw", &hides.replace("local.center", "game.center"));
    assert!(wrong.iter().any(|(_, told)| told.contains("`game` has no `center` that can stand here; what `GiveCenterToFaction` is given is `local.center`")), "{wrong:?}");
    editor.write("own.uw", "");
}

fn several_mistakes_at_once(editor: &mut Editor) {
    let text = "procedure First;
var
  n: integer;
begin
  Rewrd(Player, 5);
  Player.gold = 5;
  n := 5;
  Reward(Player, n)
  if n > 5
    n := 6;
  Player.gld := n;
end;

procedure Second;
begin
  Ledgr.start;
  Pay(Player, 5);
  message('{Player.gld}');
end;

procedure Third;
begin
  if Player.gold > 5 then
  begin
    Player.gold := 5;
end;

procedure Fourth;
begin
  Player.gold := KingHarlus;
end;
";
    let told = editor.write("wrong.uw", text);
    let lines: Vec<u64> = told.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [5, 6, 8, 9, 11, 16, 17, 18, 26, 30], "{told:#?}");
    let whole = json!({ "textDocument": { "uri": uri(&editor.dir.join("wrong.uw")) }, "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 99, "character": 0 } }, "context": { "diagnostics": [] } });
    let fixes = editor.ask("textDocument/codeAction", whole)["result"].as_array().expect("fixes").clone();
    let mut fix = |title: &str| {
        let edit = fixes.iter().find(|fix| fix["title"] == title).unwrap_or_else(|| panic!("no `{title}`: {fixes:#?}"))["edit"]["changes"].as_object().and_then(|all| all.values().next()).expect("a change")[0].clone();
        let place = |end: &str| {
            let (line, character) = (edit["range"][end]["line"].as_u64().expect("line") as usize, edit["range"][end]["character"].as_u64().expect("character") as usize);
            text.split_inclusive('\n').take(line).map(str::len).sum::<usize>() + character
        };
        let fixed = format!("{}{}{}", &text[..place("start")], edit["newText"].as_str().expect("text"), &text[place("end")..]);
        editor.write("wrong.uw", &fixed)
    };
    // each takes away its own mistake and makes no other
    let gone = [("Change to `Reward`", 5), ("Write `:=`, which gives a value", 6), ("Put a `;` at the end", 8), ("Write `then`", 9), ("Change to `gold`", 11), ("Make the screen `Ledgr`", 16), ("Make the procedure `Pay`", 17), ("Write the missing `end;`", 26)];
    for (title, line) in gone {
        let left = fix(title);
        assert!(!left.iter().any(|(at, _)| *at == line), "`{title}` leaves line {line}: {left:#?}");
        assert_eq!(left.len(), lines.len() - 1, "`{title}`: {left:#?}");
    }
    assert_eq!(editor.write("wrong.uw", ""), []);
}

/// A fight of the modder's own: what stands in it, and what stands behind its name.
fn a_fight_of_ones_own(editor: &mut Editor) {
    let fight = "mission Bridge;\nbegin\n  scene := RandomScenePlain;\n  spawn 3 SeaRaider;\n  // here\n  on lose do\n    message('Lost.');\nend;\n";
    let asks = "menu Shore;\nbegin\n  text := 'The shore.';\n\n  option 'Fight.' do\n    Bridge.start;\n\n  option 'Tell.' when Bridge.won do\n    OldMill.jump;\nend;\n";
    assert_eq!((editor.write("bridge.uw", fight), editor.write("shore.uw", asks)), (vec![], vec![]));
    let told = editor.at("hover", "shore.uw", asks, "Bridge.wo|n", json!({}))["result"]["contents"]["value"].clone();
    assert!(told.as_str().is_some_and(|told| told.contains("Mission.won") && told.contains("won the last time")), "{told}");
    editor.offers(MINE, "Bridge.|", &["start", "win", "lose", "won"]);
    // one that is only half written is a fight all the same
    assert!(!editor.write("bridge.uw", &fight.replace("spawn 3 SeaRaider;", "spawn foes SeaRaider;")).is_empty());
    assert_eq!(editor.write("shore.uw", &format!("{asks}\n")), []);
    editor.write("shore.uw", "");
    editor.write("bridge.uw", "");
    assert_eq!(editor.write("mine.uw", MINE), []);
}

/// `type Market = (Poor, Steady, Good);` before it is saved: its names are known, also in another file.
fn a_kind_of_your_own(editor: &mut Editor) {
    let workshop = include_str!("../../../pieces/workshop/workshop.uw");
    assert_eq!(editor.write("workshop.uw", workshop), []);
    let other = format!("{OTHER}\nprocedure Better;\nbegin\n  if market < Good then\n    market := Good;\n  message('{{Market[market]}} of {{Market.count}}');\nend;\n");
    assert_eq!(editor.write("other.uw", &other), []);
    let wrong = editor.write("workshop.uw", &workshop.replace("(Poor, Steady, Good)", "(Poor, Steady, End)"));
    assert!(wrong.iter().any(|(line, told)| *line == 2 && told.contains("`End` is a word of the language")), "{wrong:?}");
    editor.write("workshop.uw", workshop);
    editor.offers(MINE, "myGoal := Ste|", &["Steady"]);
    editor.write("other.uw", OTHER);
    editor.write("workshop.uw", "");
    editor.write("mine.uw", MINE);
}

/// A kind, a kind of card, a list and a text, each in a file that was never saved, said as the build says it.
fn what_the_files_tell_each_other(editor: &mut Editor) {
    let sky = "type Sky = (Dawn, Dusk);\nconst helpers = [Ymira, Rolf];\nvar motto: text;\n";
    let watch = "card Watch(wage, sky := Dusk);\nbegin\n  procedure SelfPay;\n  var s: Sky;\n  begin\n    s := Self.sky;\n    inc(helpers[s].gold, Self.wage);\n  end;\nend;\n";
    let gate = "watch Gate;\nbegin\n  wage := 5;\nend;\n\nprocedure LookOut;\nbegin\n  motto := 'All is well.';\n  message('{Watch.count} {Sky.count} {motto}');\n  inc(helpers[1].gold, 1);\n  GatePay;\nend;\n";
    assert_eq!((editor.write("sky.uw", sky), editor.write("watch.uw", watch)), (vec![], vec![]));
    assert_eq!(editor.write("gate.uw", gate), []);
    // half of a line is no reason to forget what the file told
    assert!(!editor.write("sky.uw", &sky.replace("Dusk);", "Dusk, ;")).is_empty());
    assert_eq!(editor.write("gate.uw", &format!("{gate}\n")), []);
    editor.write("sky.uw", sky);
    let twice = editor.write("other.uw", &format!("{OTHER}\ntype Sky = (Noon);\n"));
    let line = OTHER.lines().count() as u64 + 2;
    assert_eq!(twice, [(line, "there is already a kind called `Sky`, in sky.uw".to_owned())]);
    let wrong = editor.write("gate.uw", &gate.replace("helpers[1]", "helpers[2]"));
    assert_eq!(wrong, [(10, "`helpers` goes from `helpers[0]` to `helpers[1]`".to_owned())]);
    editor.write("other.uw", OTHER);
    for file in ["gate.uw", "watch.uw", "sky.uw"] {
        editor.write(file, "");
    }
    assert_eq!(editor.write("mine.uw", MINE), []);
}

/// What the piece `rumours` is made of is no mistake in an editor either, and a mistake is told where it stands.
fn a_list_and_a_talk_that_remembers(editor: &mut Editor) {
    let rumours = include_str!("../../../pieces/rumours/rumours.uw");
    assert_eq!(editor.write("rumours.uw", rumours), []);
    let wrong = editor.write("rumours.uw", &rumours.replace("place.name", "place.nome"));
    let line = rumours.lines().position(|line| line.contains("place.name")).expect("it says where");
    assert!(wrong.len() == 1 && wrong[0].0 == line as u64 + 1, "{wrong:?}");
    editor.write("rumours.uw", "");
    assert_eq!(editor.write("mine.uw", MINE), []);
}

/// A quest, a menu and a screen that stand only in the editor are there for the other files.
fn a_quest_that_was_never_saved(editor: &mut Editor) {
    let quest = "quest FindIt;
begin
  name := 'Find it';
  days := 10;
  reward := 200;

  on finish do
    message('Well done.');
end;
";
    let asks = "menu Lane;
begin
  text := 'A lane. {FindIt.daysLeft} days are left.';

  option 'Look for it.' when not FindIt.active do
  begin
    FindIt.start(KingHarlaus);
    FindIt.note('It was lost here.');
  end;

  option 'Here it is.' when FindIt.active do
    FindIt.finish;

  option 'Give up.' do
  begin
    FindIt.fail;
    OldMill.jump;
  end;

  option 'Read.' do
    Ledger.start;
end;
";
    assert_eq!(editor.write("lane.uw", quest.replace("  name := 'Find it';", "").as_str()).len(), 1);
    editor.write("lane.uw", "");
    assert_eq!(editor.write("quest.uw", quest), []);
    assert_eq!(editor.write("lane.uw", asks), []);
    let told = editor.at("hover", "lane.uw", asks, "FindIt.days|Left", json!({}))["result"]["contents"]["value"].clone();
    assert!(told.as_str().is_some_and(|told| told.contains("the days that are left")), "{told}");
    editor.offers(MINE, "FindIt.|", &["start", "finish", "fail", "note", "active", "daysLeft"]);
    // while it is being written it is a quest all the same
    let other = uri(&editor.dir.join("lane.uw"));
    assert!(!editor.write("quest.uw", &quest.replace("days := 10;", "days := 'ten';\n  every")).is_empty());
    let whole = json!({ "textDocument": { "uri": other }, "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 99, "character": 0 } }, "context": { "diagnostics": [] } });
    assert_eq!(editor.ask("textDocument/codeAction", whole)["result"], json!([]));
    assert_eq!(editor.write("lane.uw", &format!("{asks}\n")), []);
    // and when it is gone, it is
    editor.write("quest.uw", "");
    assert!(!editor.write("lane.uw", asks).is_empty());
    assert_eq!((editor.write("lane.uw", ""), editor.write("mine.uw", MINE)), (vec![], vec![]));
}

fn the_words_of_the_language(editor: &mut Editor) {
    let text = "// a way through it
var
  motto: text;
  myHome: Town;

screen Book;
begin
  label 'Read.' at (50, 600);
  panel
  begin
    label 'More.';
  end;
end;

every 7 days do
begin
  motto := 'Pay your debts.';
  myHome := Praven;
end;

talk start;
begin
  when game.conversationTroop = KingHarlaus;
  say 'Yes?';

  questions:
  reply 'Again.' do
  begin
    say 'Again, then.';
    goto questions;
  end;

  reply 'Nothing.' do
    close;
end;
";
    assert_eq!(editor.write("words.uw", text), []);
    for (mark, wanted) in [("scr|een Book", "A page of your own"), ("ev|ery 7", "again and again"), ("myHome: To|wn", "a place on the map"), ("la|bel", "Words on a screen"), ("pan|el", "A frame behind"), ("motto: te|xt", "Words between"), ("go|to questions", "What people say")] {
        let told = editor.at("hover", "words.uw", text, mark, json!({}))["result"]["contents"]["value"].clone();
        let told = told.as_str().unwrap_or_else(|| panic!("nothing is said of {mark}"));
        assert!(told.contains(wanted), "{mark}: {told}");
    }
    let found = editor.at("definition", "words.uw", text, "goto quest|ions", json!({}))["result"].clone();
    assert_eq!(found[0]["range"]["start"]["line"], 25, "{found}");
    let named = editor.at("rename", "words.uw", text, "goto quest|ions", json!({ "newName": "again" }))["result"]["changes"].clone();
    assert_eq!(named.as_object().and_then(|all| all.values().next()).and_then(Value::as_array).map(Vec::len), Some(2), "{named}");
    // everything that is offered is said in English
    let turkish = |c: char| "çğışöüÇĞİŞÖÜ".contains(c);
    for typed in ["|", "Player.|", "troop.|", "scr|"] {
        let shown = Value::from(editor.offered(MINE, typed)).to_string();
        assert!(!shown.contains(turkish), "`{typed}`: {}", &shown[shown.find(turkish).unwrap_or(0).saturating_sub(80)..][..100]);
    }
    assert_eq!((editor.write("words.uw", ""), editor.write("mine.uw", MINE)), (vec![], vec![]));
}

fn a_trap_is_a_warning(editor: &mut Editor) {
    let text = "procedure Look;
begin
  message('A trap.');
end;

menu Stuck;
begin
  text := 'Nothing leads out of here.';

  option 'Wait.' do
    message('You wait.');
end;
";
    editor.type_in("stuck.uw", text);
    let version = editor.version;
    let told = editor.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["version"] == version)["params"]["diagnostics"].clone();
    assert_eq!((told.as_array().map(Vec::len), &told[0]["severity"]), (Some(1), &json!(2)), "{told}");
    assert!(told[0]["range"]["start"]["line"].as_u64().is_some_and(|line| (5..10).contains(&line)), "{told}");
    // a mistake elsewhere takes nothing away from it, and lines left out for that make no new ones
    let told = editor.write("stuck.uw", &text.replace("    message('You wait.');", "    Stuk.jump;"));
    assert_eq!(told.iter().map(|(line, _)| *line).collect::<Vec<_>>(), [11], "{told:?}");
    assert_eq!(editor.write("stuck.uw", ""), []);
}

fn a_save_takes_names_away(editor: &mut Editor, dir: &Path) {
    let less = MINE.replace("procedure Reward", "procedure Bestow").replace("  Reward(Player, 5);\n", "").replace("Player.reward(", "Player.bestow(");
    assert_eq!(editor.write("mine.uw", &less), []);
    std::fs::write(dir.join("mine.uw"), &less).expect("write");
    let saved = json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": uri(&dir.join("mine.uw")) } } });
    editor.send(&saved);
    // the other file still calls it, and hears of that without being touched
    let other = uri(&dir.join("other.uw"));
    let told = editor.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["uri"] == other.as_str() && message["params"]["diagnostics"][0].is_object());
    assert!(told["params"]["diagnostics"][0]["message"].as_str().is_some_and(|told| told.contains("Reward")), "{told}");
}

/// What a mod puts in the place of the game's, adds behind it and takes out: the editor knows it, and what is wrong
/// with it, as the build does.
fn the_game_is_changed(editor: &mut Editor) {
    let none: [&str; 0] = [];
    let renown = "override procedure ChangeTroopRenown(who, much);\nbegin\n  inherited(who, much * 2);\n  inc(who.gold, much);\nend;\n\noverride function GetTroopItemAmount;\nbegin\n  result := inherited + 1;\nend;\n";
    let more = "extend procedure ChangeTroopRenown after;\nbegin\n  message('Well done.');\nend;\n\nextend menu Camp;\nbegin\n  remove option campCheat;\n  replace option campWaitHere 'Sleep.' do\n    ChangeTroopRenown(Player, 5);\nend;\n\nextend mission LeadCharge;\nbegin\n  remove on tabPressed;\nend;\n";
    let gone = "remove menu CampCheat;\n";
    assert_eq!(editor.as_the_build(&[("renown.uw", renown), ("more.uw", more), ("gone.uw", gone)]), none);

    // one slip in each of them
    let slip = |text: &str, from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        text.replace(from, to)
    };
    assert_eq!(editor.as_the_build(&[("a.uw", &slip(renown, "who.gold, much", "who.gold, mch"))]), ["a.uw: line 4: nothing is called `mch` here"]);
    let said = editor.as_the_build(&[("a.uw", &slip(renown, "(who, much);\nbegin", "(who);\nbegin"))]);
    assert!(said.len() == 1 && said[0].starts_with("a.uw: line 1: `ChangeTroopRenown` is given 2 values: `override procedure ChangeTroopRenown(troopNo, renownChange);`"), "{said:?}");
    let said = editor.as_the_build(&[("a.uw", &slip(more, "option campCheat", "option campCheet"))]);
    assert!(said.len() == 1 && said[0].starts_with("a.uw: line 8: there is no `option campCheet` in menu `Camp`"), "{said:?}");
    // two files that each take its place: the second one is told of the first
    let said = editor.as_the_build(&[("a.uw", renown), ("b.uw", "\noverride procedure ChangeTroopRenown;\nbegin\nend;\n")]);
    assert!(said.len() == 1 && said[0].starts_with("b.uw: line 2: procedure `ChangeTroopRenown` is given another body in a.uw line 1 too"), "{said:?}");
    // what may not go, what is gone, and what still uses it
    let said = editor.as_the_build(&[("a.uw", "remove kingdom Nords;\n")]);
    assert!(said.len() == 1 && said[0].contains("Nords.state := factionState.defeated;"), "{said:?}");
    let opens = "\nprocedure Cheat;\nbegin\n  CampCheat.jump;\nend;\n";
    assert_eq!(editor.as_the_build(&[("gone.uw", gone), ("more.uw", more), ("opens.uw", opens)]), ["opens.uw: line 4: uses menu `CampCheat`, which gone.uw line 1 removes"]);
    let said = editor.as_the_build(&[("gone.uw", gone), ("more.uw", more), ("opens.uw", "extend menu CampCheat;\nbegin\n  text := 'Hm.';\nend;\n")]);
    assert!(said.len() == 1 && said[0].starts_with("opens.uw: line 1: menu `CampCheat` is taken out in gone.uw line 1"), "{said:?}");
}

/// Places that are kept, and the words of a fight: right as the build says it, and a first guess is told the word.
fn the_words_of_the_engine(editor: &mut Editor) {
    let none: [&str; 0] = [];
    let guide = include_str!("../../../docs/guide.md");
    let kept = guide.split("### Where things are").nth(1).and_then(|rest| rest.split("```uw\n").nth(1)).and_then(|rest| rest.split("```").next()).expect("the guide's block");
    assert_eq!(editor.as_the_build(&[("a.uw", kept)]), none);
    for (line, part) in [
        ("one.hp := 3", "`hitPoints`"),
        ("one.kill", "`one.hit(who, damage)`"),
        ("one.weapon := 3", "`wieldedItem(0)`"),
        ("MainParty.pos := place", "`Wolves.position := place;`"),
        ("MainParty.attack(MainParty)", "`aiBehavior`"),
        ("MainParty.slot(50) := 3", "`Wolves[50] := 3;`"),
        ("camera.moveTo(entry(5), 4)", "`entryPoint.position(5)`"),
        ("sound.play(SndHorn)", "nothing is called `sound` here"),
        ("scene.spawnProps(Barrel, place)", "`uw words scene`"),
    ] {
        let said = editor.as_the_build(&[("a.uw", &format!("procedure Try(one: Agent; place: Position);\nbegin\n  {line};\nend;\n"))]);
        assert!(said.len() == 1 && said[0].starts_with("a.uw: line 3: ") && said[0].contains(part), "{line}: {said:?}");
    }
}

fn what_happens_later(editor: &mut Editor) {
    let none: [&str; 0] = [];
    let guide = include_str!("../../../docs/guide.md");
    let lent = guide.split("### Later").nth(1).and_then(|rest| rest.split("```uw\n").nth(1)).and_then(|rest| rest.split("```").next()).expect("the guide's block");
    assert_eq!(editor.as_the_build(&[("a.uw", lent)]), none);
    // the mistake is told on its line, and nothing of what was made of the lines around it
    let inside = "procedure Try(who: Troop; much: integer);\nbegin\n  after 1 day do\n  begin\n    who.golld := much;\n    message('{whoo.name}');\n  end;\n  wait 2 hours;\n  foo();\nend;\n";
    let said = editor.as_the_build(&[("a.uw", inside)]);
    assert_eq!(said.iter().map(|one| one.split(": ").nth(1).unwrap_or_default()).collect::<Vec<_>>(), ["line 5", "line 6", "line 9"], "{said:?}");
    for (text, part) in [
        ("every 1 hour do\nbegin\n  wait 3 seconds;\n  message('x');\nend;\n", "time stands still here; write `after 3 hours do`"),
        ("procedure P;\nbegin\n  wait(3);\n  message('x');\nend;\n", "say how long: `wait 3 seconds;`"),
        ("procedure P;\nbegin\n  wait;\n  message('x');\nend;\n", "say how long: `wait 3 seconds;`"),
        ("procedure P;\nbegin\n  wait 3;\n  message('x');\nend;\n", "say how long: `wait 3 seconds;`"),
        ("procedure P;\nbegin\n  after 3 do message('x');\nend;\n", "say when: `after 2 seconds do …` in a fight"),
        ("function F: integer;\nbegin\n  wait 1 second;\n  result := 1;\nend;\n", "a function has to answer at once"),
        ("procedure P;\nbegin\n  for one in agents do\n  begin\n    wait 1 second;\n    one.hitPoints := 50;\n  end;\nend;\n", "may be another one after a `wait`"),
    ] {
        let said = editor.as_the_build(&[("a.uw", text)]);
        assert!(said.len() == 1 && said[0].starts_with("a.uw: line 3: ") && said[0].contains(part), "{text}: {said:?}");
    }
}

/// An option, an answer and a part of a screen for each of several things: the editor says what the build says.
fn one_for_each(editor: &mut Editor) {
    let none: [&str; 0] = [];
    let guide = include_str!("../../../docs/guide.md");
    for title in ["### Parts in a loop", "### One for each"] {
        let block = guide.split(title).nth(1).and_then(|rest| rest.split("```uw\n").nth(1)).and_then(|rest| rest.split("```").next()).expect("the guide's block");
        assert_eq!(editor.as_the_build(&[("a.uw", block)]), none, "{title}");
    }
    // a list another file tells
    let guests = "var\n  guests: list[20] of Troop;\n";
    let asks = "extend menu Camp;\nbegin\n  option for one in guests '{one.name}' do dec(one.gold, 1);\nend;\n";
    assert_eq!(editor.as_the_build(&[("a.uw", asks), ("b.uw", guests)]), none);
    // each on its line, and nothing of what was made
    let inside = "extend menu Camp;\nbegin\n  option for place in towns 'To {place.nme}.' do\n  begin\n    message('a');\n    place.foo := 3;\n  end;\nend;\n";
    let said = editor.as_the_build(&[("a.uw", inside)]);
    assert_eq!(said.iter().map(|one| one.split(": ").nth(1).unwrap_or_default()).collect::<Vec<_>>(), ["line 3", "line 6"], "{said:?}");
    for (text, part) in [
        ("extend menu Camp;\nbegin\n  option for one in stuff '{one.name}' do message('x');\nend;\n", "nothing says what `stuff` holds"),
        ("extend menu Camp;\nbegin\n  option for place in towns do message('x');\nend;\n", "say what stands there"),
        ("talk start with Watchman;\nbegin\n  case Player.level of\n    1: say 'a';\n  end;\nend;\n", "`else say '…';`"),
        ("screen A;\nbegin\n  if Player.gold > 3 then message('x');\nend;\n", "cannot stand in an `if` on a screen"),
    ] {
        let said = editor.as_the_build(&[("a.uw", text)]);
        assert!(said.len() == 1 && said[0].starts_with("a.uw: line 3: ") && said[0].contains(part), "{text}: {said:?}");
    }
}

/// A model and a picture out of `assets`.
fn what_a_card_wears(editor: &mut Editor) {
    let card = "item Horn like Torch;\nbegin\n  |\nend;\n";
    let offered = editor.offered("// here", card);
    editor.write("mine.uw", "");
    for word in ["model", "texture"] {
        assert!(Value::from(offered.clone()).to_string().contains(&format!("\"{word}\"")), "`{word}` is offered");
    }
    let said = editor.as_the_build(&[("a.uw", "item Horn like Torch;\nbegin\n  name := 'Horn';\n  model := 'horn.obj';\nend;\n")]);
    assert!(said.len() == 1 && said[0].starts_with("a.uw: line 4: there is no model `horn.obj`"), "{said:?}");
    let said = editor.as_the_build(&[("a.uw", "item Horn like Torch;\nbegin\n  model := 'club';\n  texture := 'horn.png';\nend;\n")]);
    assert!(said.len() == 1 && said[0].starts_with("a.uw: line 4: "), "{said:?}");
}

/// What goes over many things in one line.
fn what_comes_to_mind_first(editor: &mut Editor) {
    let none: [&str; 0] = [];
    let guide = include_str!("../../../docs/guide.md");
    let block = guide.split("What takes a loop elsewhere").nth(1).and_then(|rest| rest.split("```uw\n").nth(1)).and_then(|rest| rest.split("```").next()).expect("the guide's block");
    assert_eq!(editor.as_the_build(&[("a.uw", block)]), none);
    let said = editor.as_the_build(&[("a.uw", &block.replace("by prosperity", "by prosperty"))]);
    assert!(said.len() == 1 && said[0].starts_with("a.uw: line 5: ") && said[0].contains("`.prosperty`"), "{said:?}");
    let said = editor.as_the_build(&[("a.uw", &block.replace("step 25", "step 0"))]);
    assert!(said.len() == 1 && said[0].contains(": a step is 1 or more"), "{said:?}");
}

/// A message told in one file, heard in another and sent in a third.
fn what_players_tell_each_other(editor: &mut Editor) {
    let none: [&str; 0] = [];
    let guide = include_str!("../../../docs/guide.md");
    let block = guide.split("## Playing together").nth(1).and_then(|rest| rest.split("```uw\n").nth(1)).and_then(|rest| rest.split("```").next()).expect("the guide's block");
    assert_eq!(editor.as_the_build(&[("a.uw", block)]), none);
    let tells = "message Scored(who: Agent; points: integer) to players;\n";
    let hears = "on Scored do\n  message('{who.name}: {points}');\n";
    let sends = "procedure Won(who: Agent);\nbegin\n  Scored.send(all, who, 5);\nend;\n";
    assert_eq!(editor.as_the_build(&[("a.uw", tells), ("b.uw", hears), ("c.uw", sends)]), none);
    let said = editor.as_the_build(&[("a.uw", tells), ("b.uw", &hears.replace("points}", "pionts}"))]);
    assert!(said.len() == 1 && said[0].starts_with("b.uw: line 2: "), "{said:?}");
    let said = editor.as_the_build(&[("a.uw", tells), ("b.uw", hears), ("c.uw", &sends.replace("all, ", ""))]);
    assert!(said.len() == 1 && said[0].starts_with("c.uw: line 3: "), "{said:?}");
    let said = editor.as_the_build(&[("a.uw", "message Scored(who: Agentt) to server;\n\non Scored do\n  message('x');\n")]);
    assert!(said.iter().any(|one| one.starts_with("a.uw: line 1: ") || one.starts_with("a.uw: line 3: ")), "{said:?}");
}
