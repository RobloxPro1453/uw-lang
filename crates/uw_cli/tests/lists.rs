//! Lists that grow, grids, records of the modder's own and texts in all of them, played on the whole game.

use std::path::Path;
use std::process::Command;

/// Lists and grids of the mod, of a procedure and of every troop; one file for each, as a person would write them.
const LISTS: &str = r#"type
  Deal = record
    price: integer;
    place: Party;
  end;

var
  board: array[1..3, 1..4] of integer;
  names: list of integer;
  small: list[3] of Party;
  deals: list of Deal;
  sum_a, i, n_a: integer;
  last: Party;

procedure Grid;
begin
  board[2, 3] := 7;
  board[3, 1] := 5;
  board[1, 4] := 2;
  inc(board[2, 3]);
  sum_a := board[2, 3] * 100 + board[3, 1] * 10 + board[1, 4];
end;

procedure Lists;
var
  mine: array[1..5] of integer;
begin
  names.clear;
  names.add(5);
  names.add(3);
  names.add(9);
  names.add(3);
  n_a := names.count;
  names.remove(3);
  names.sort;
  sum_a := names[1] * 100 + names[2] * 10 + names[3];
  for k := 1 to 5 do
    mine[k] := k * k;
  i := mine[4];
end;

procedure Places;
begin
  small.add(Praven);
  small.add(Suno);
  small.add(Uxkhal);
  last := small[2];
  if Suno in small then
    n_a := 10;
  for one in small do
    if one = Praven then
      small.remove(one);
  sum_a := small.count;
end;

procedure Records;
begin
  deals.add(Deal(5, Praven));
  deals.add(Deal(2, Suno));
  deals.sort by price;
  for one in deals do
    message('{one.price} {one.place.name}');
  for one in deals where one.price = 2 do
    deals.remove(one);
  sum_a := deals.count;
  last := deals[1].place;
end;
"#;

const MORE: &str = r#"record Troop;
  nickname: text;
  children: list[8] of Troop;
  marks: array[1..2, 1..3] of integer;
  best: Deal;
  owed: list[5] of Deal;
end;

var
  few: list[3] of integer;
  after_: integer;
  sum, n, at, deep: integer;
  guard: array[1..3] of integer;
  tail_: array[1..3] of integer;
  one_: Deal;

procedure Outside(place: integer);
begin
  tail_[1] := 77;
  guard[place] := 99;
  sum := guard[place];
end;

procedure Full;
begin
  few.clear;
  for k := 1 to 5 do
    few.add(k);
  sum := few.count;
  n := few[3];
end;

procedure RemoveAll;
begin
  few.clear;
  few.add(4);
  few.add(4);
  few.add(4);
  sum := 0;
  for x in few do
  begin
    inc(sum, x);
    few.remove(x);
  end;
  n := few.count;
end;

procedure Fact(k: integer);
var
  mine: array[1..3] of integer;
begin
  mine[2] := k;
  if k > 1 then
    Fact(k - 1);
  deep := deep * 10 + mine[2];
end;

procedure Recurse;
begin
  deep := 0;
  Fact(4);
end;

procedure Persons;
var
  d: Deal;
begin
  Ymira.children.add(Rolf);
  Ymira.children.add(Alayen);
  Rolf.children.add(Ymira);
  sum := Ymira.children.count * 10 + Rolf.children.count;
  Ymira.marks[2, 3] := 8;
  Rolf.marks[2, 3] := 1;
  n := Ymira.marks[2, 3];
  d.price := 12;
  d.place := Suno;
  Ymira.best := d;
  Ymira.owed.add(d);
  Ymira.owed.add(Deal(4, Praven));
  one_ := Ymira.owed[2];
  at := one_.price * 100 + Ymira.best.price;
  for x in Ymira.children do
    message('{x.name}');
  for x in Ymira.owed backwards do
    message('{x.price} {x.place.name}');
end;

procedure Chance;
begin
  few.clear;
  few.add(6);
  few.add(6);
  sum := Random(few);
  if few.has(6) and not few.has(7) then
    n := 1;
  few.removeAt(1);
  few.remove(8);
  at := few.count;
end;

procedure Descend;
begin
  few.clear;
  few.add(1);
  few.add(3);
  few.add(2);
  few.sort backwards;
  sum := few[1] * 100 + few[2] * 10 + few[3];
end;
"#;

const TEXTS: &str = r#"const most = 4;

type
  Entry = record
    day: integer;
    words: text;
  end;

record Town;
  nickname: text;
  saying: array[1..2] of text;
end;

var
  sayings: array[1..most] of text;
  lines: list[12] of text;
  diary: list[5] of Entry;
  firstOne: Entry;
  n_t: integer;
  motto: text;

procedure One;
begin
  sayings[1] := 'Iron is dear';
  sayings[2] := 'Salt is cheap';
  sayings[3] := sayings[1];
  sayings[1] := 'Iron is cheap';
  message('1 {sayings[1]}, 2 {sayings[2]}, 3 {sayings[3]}, 4 {sayings[4]}.');
end;

procedure Out(k: integer);
begin
  sayings[k] := 'lost';
  message('out {sayings[k]}.');
  message('still {sayings[2]}.');
end;

procedure Try;
begin
  Out(9);
end;

procedure Many;
begin
  for k := 1 to 14 do
    lines.add('line {k}');
  lines.removeAt(3);
  n_t := lines.count;
  message('{lines[1]} {lines[2]} {lines[3]} {lines[11]}.');
  lines.add('new');
  message('{lines[11]} {lines[12]}.');
  lines.clear;
  lines.add('again');
  for one in lines do
    message('= {one}');
end;

procedure Book;
begin
  diary.add(Entry(3, 'three'));
  diary.add(Entry(1, 'one'));
  diary.add(Entry(2, 'two'));
  diary.sort by day;
  for one in diary do
    message('{one.day} {one.words}');
  firstOne := diary[1];
  diary.remove(1);
  firstOne.words := 'changed';
  message('{firstOne.words} {diary[1].words} {diary.count}');
end;

procedure Towns;
begin
  Praven.nickname := 'Old Stones';
  Swadian_Recruit.nickname := 'Bob';
  Suno.saying[2] := 'hm';
  motto := Praven.nickname;
  message('{Praven.nickname} {motto} {Swadian_Recruit.nickname} {Suno.saying[2]} [{Suno.nickname}]');
end;
"#;

const PLAY: &str = r#"run Grid
expect $sum_a = 852
run Lists
expect $n_a = 4
expect $sum_a = 359
expect $i = 16
run Places
expect $sum_a = 2
expect $n_a = 10
run Records
expect text "2 Suno"
expect $sum_a = 1
run Full
expect $sum = 3
expect $n = 3
run RemoveAll
expect $n = 0
expect $sum = 12
run Outside 9
expect $sum = 0
run Recurse
expect $deep = 1234
run Persons
expect $sum = 21
expect $n = 8
expect $at = 412
run Descend
expect $sum = 321
run Chance
expect $sum = 6
expect $at = 1
run One
expect text "1 Iron is cheap, 2 Salt is cheap, 3 Iron is dear, 4  ."
run Try
expect text "out  ."
expect text "still Salt is cheap."
run Many
expect $n_t = 11
expect text "line 1 line 2 line 4 line 12."
expect text "line 12 new."
expect text "= again"
run Book
expect text "1 one"
expect text "3 three"
expect text "changed two 2"
run Towns
expect text "Old Stones Old Stones Bob hm [ ]"
save
load
run Try
expect text "still Salt is cheap."
quit
"#;

#[test]
fn lists_grids_records_and_their_texts_hold() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let root = std::env::temp_dir().join(format!("uw-lists-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let uw = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &atlas).current_dir(&root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    };
    let (ok, text) = uw(&["new", "modum"]);
    assert!(ok, "{text}");
    for (file, text) in [("lists.uw", LISTS), ("more.uw", MORE), ("texts.uw", TEXTS), ("play.txt", PLAY)] {
        std::fs::write(root.join("modum").join(file), text).expect("write");
    }
    let (ok, text) = uw(&["play", "modum", "--script", "modum/play.txt"]);
    assert!(ok && text.contains(" 0 failed"), "{text}");
    let (ok, text) = uw(&["build", "modum", "--no-install"]);
    assert!(ok, "{text}");

    for (mod_text, said) in [
        ("procedure Own;\nvar\n  mineOnly: list[3] of text;\nbegin\n  mineOnly.add('a');\nend;\n", "a procedure cannot keep a list of texts for itself"),
        ("record Agent; cry: text; end;\n", "`cry` cannot be a text"),
        ("procedure Far;\nbegin\n  board[4, 1] := 2;\nend;\n", "`board` has no 4"),
        ("procedure Same;\nbegin\n  if lines.has('a') then\n    lines.clear;\nend;\n", "two texts cannot be compared"),
    ] {
        std::fs::write(root.join("modum/wrong.uw"), mod_text).expect("write");
        let (ok, text) = uw(&["build", "modum", "--no-install"]);
        assert!(!ok && text.contains(said), "{mod_text}\n{text}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
