//! A mission of the modder's own that is told as it is seen: `mission HonourDuel; begin scene :=
//! currentTown.arena; spawn Player; spawn 3 SwadianFootman; on win do …; end;`. It becomes the game's record, with an entry for each
//! `spawn`, and the procedures that send everybody to their places, open the scene and end it. `HonourDuel.start`,
//! `.win`, `.lose` and `.won` are the words for it ([`said`]).
//!
//! A mission that says none of this (`spawn 0 [visitorSource, team_0] …`) stays the plain record it is.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use super::cards::{blank, is, pieces, word, Made, Piece};
use super::quests::{lines, low, one_line, statement_end, wrong, Lines, Out};
use super::token::{camel, snake, Error, Token};
use super::Things;

/// The line of the made text that tells [`Things`] of the mission.
pub(super) const LIVES: &str = "//{mission} ";
/// What stands in a mission of the modder's own: the word, what it is, and how an editor writes it.
pub const HOLDS: [(&str, &str, &str); 4] = [
    ("scene", "where it happens; without it, the field the party stands in", "scene := ${1:currentTown.arena};"),
    ("spawn", "who is there: how many, where, on which team, with what", "spawn ${1:3} ${2:SwadianFootman};"),
    ("on win", "when no enemy stands any more", "on win do\n  $0"),
    ("on lose", "when the player fell or gave up", "on lose do\n  $0"),
];
/// What stands behind the dot of such a mission.
pub const DOES: [(&str, &str, &str); 4] = [
    ("start", "opens the scene with everybody in it", "start"),
    ("win", "ends it as won", "win"),
    ("lose", "ends it as lost", "lose"),
    ("won", "was it won the last time?", "won"),
];
/// What may follow who is spawned.
const PARTS: [&str; 6] = ["count", "at", "team", "items", "outfit", "ai"];
/// Where a team stands when nothing is said, eight places for each: the game's own duels are 0 against 16.
const PLACES: [i64; 4] = [0, 16, 8, 24];
/// The same in an open field, whose places the game makes itself: its battles there are 0 and 1 against 4.
const FIELD_PLACES: [[i64; 4]; 4] = [[1, 0, 2, 3], [4, 5, 6, 7], [8, 9, 10, 11], [12, 13, 14, 15]];
/// The battlefield of each ground, as the game's own `setup_random_scene` has them; `RandomScene` for the rest.
const FIELDS: [(&str, &str); 9] = [
    ("steppe", "RandomSceneSteppe"),
    ("plain", "RandomScenePlain"),
    ("snow", "RandomSceneSnow"),
    ("desert", "RandomSceneDesert"),
    ("steppeForest", "RandomSceneSteppeForest"),
    ("forest", "RandomScenePlainForest"),
    ("snowForest", "RandomSceneSnowForest"),
    ("desertForest", "RandomSceneDesertForest"),
    ("bridge", "RandomScenePlain"),
];

struct Spawn {
    line: usize,
    who: String,
    count: Option<String>,
    at: Option<i64>,
    team: Option<i64>,
    /// `items`, `outfit` and `ai`, as they are written
    marks: BTreeMap<String, String>,
}

impl Spawn {
    fn is_player(&self) -> bool {
        snake(&self.who) == "player"
    }

    fn team(&self) -> i64 {
        self.team.unwrap_or(i64::from(!self.is_player()))
    }
}

#[derive(Default)]
struct Mission {
    name: String,
    head: String,
    line: usize,
    scene: Option<(String, usize)>,
    spawns: Vec<Spawn>,
    on: BTreeMap<String, (Lines, usize)>,
    /// what else the record says, as it is written
    more: Lines,
    /// its fields and events by name
    says: HashSet<String>,
    /// places of the `spawn 4 [attackers]` among them
    taken: BTreeSet<i64>,
}

/// Is this `spawn 4 [attackers, team_1] …`, an entry as the game keeps it?
fn plain(pieces: &[Piece], n: usize) -> bool {
    let number = pieces.get(n + 1).is_some_and(|piece| word(piece).is_none());
    number && (is(pieces.get(n + 2), "[") || is(pieces.get(n + 2), ";") || matches!(low(pieces.get(n + 2)).as_str(), "count" | "items" | "outfit" | "ai"))
}

fn spawn(text: &str, pieces: &[Piece]) -> Result<Spawn, Error> {
    let line = pieces[0].line;
    let shown = |n: usize| &text[pieces[n].at.clone()];
    let mut starts = Vec::new();
    let mut depth = 0;
    for (n, piece) in pieces.iter().enumerate().skip(1) {
        depth += i32::from(matches!(shown(n), "(" | "[")) - i32::from(matches!(shown(n), ")" | "]"));
        if depth == 0 && word(piece).is_some_and(|word| PARTS.contains(&word.to_ascii_lowercase().as_str())) {
            starts.push(n);
        }
    }
    let end = pieces.len();
    let who = starts.first().copied().unwrap_or(end);
    let mut out = Spawn { line, who: String::new(), count: None, at: None, team: None, marks: BTreeMap::new() };
    let mut from = 1;
    // `spawn 3 SwadianFootman`
    if who > 2 && shown(1).bytes().all(|b| b.is_ascii_digit()) {
        out.count = Some(shown(1).to_owned());
        from = 2;
    }
    if from >= who || from == 1 && who == 2 && word(&pieces[1]).is_none() {
        return wrong(line, "say who: `spawn 3 SwadianFootman;`");
    }
    if who > from + 1 && word(&pieces[from]).is_some() && word(&pieces[from + 1]).is_some() {
        return wrong(line, format!("how many comes behind who when it is not a plain number: `spawn {} count {};`", one_line(text, &pieces[from + 1..who]), shown(from)));
    }
    out.who = one_line(text, &pieces[from..who]);
    for (nth, start) in starts.iter().enumerate() {
        let part = low(pieces.get(*start));
        let value = one_line(text, &pieces[start + 1..starts.get(nth + 1).copied().unwrap_or(end)]);
        if value.is_empty() {
            return wrong(line, format!("a value is missing after `{part}`"));
        }
        let twice = match part.as_str() {
            "count" => out.count.replace(value).is_some(),
            "at" | "team" => {
                let Ok(number) = value.parse::<i64>() else {
                    return wrong(line, format!("`{part}` takes a plain number, for the game reads it before anything runs: `{part} 1`"));
                };
                if part == "team" && !(0..=6).contains(&number) {
                    return wrong(line, "a team is a number from 0 to 6; the player is on team 0");
                }
                if part == "at" { out.at.replace(number) } else { out.team.replace(number) }.is_some()
            }
            _ if !value.starts_with('[') => return wrong(line, format!("`{part}` takes a list: `{part} [{}]`", if part == "items" { "swordMedievalA, arenaTunicBlue" } else { "…" })),
            _ => out.marks.insert(part.clone(), value).is_some(),
        };
        if twice {
            return wrong(line, format!("`{part}` is said twice"));
        }
    }
    if out.is_player() && out.count.is_some() {
        return wrong(line, "there is one player: `spawn Player;`");
    }
    Ok(out)
}

fn read(text: &str, pieces: &[Piece], begin: usize, end: usize, mission: &mut Mission) -> Result<(), Error> {
    let mut n = begin;
    while n < end {
        let (first, line) = (low(pieces.get(n)), pieces[n].line);
        if is(pieces.get(n), ";") {
            n += 1;
            continue;
        }
        let past = statement_end(pieces, n, end);
        if first == "on" && matches!(low(pieces.get(n + 1)).as_str(), "win" | "lose") {
            let event = low(pieces.get(n + 1));
            if low(pieces.get(n + 2)) != "do" {
                return wrong(line, format!("`do` is missing: `on {event} do`"));
            }
            if let Some((_, before)) = mission.on.get(&event) {
                return wrong(line, format!("`on {event} do` stands in line {before} already; put this there too"));
            }
            let past = statement_end(pieces, n + 3, end);
            if past == n + 3 {
                return wrong(line, format!("what happens is missing after `on {event} do`"));
            }
            mission.on.insert(event, (lines(text, &pieces[n + 3..past]), line));
            n = past;
            continue;
        }
        if first == "spawn" && !plain(pieces, n) {
            let last = past - usize::from(is(pieces.get(past - 1), ";"));
            mission.spawns.push(spawn(text, &pieces[n..last])?);
        } else if first == "scene" && is(pieces.get(n + 1), ":=") {
            let value = one_line(text, &pieces[n + 2..past]).trim_end_matches(';').to_owned();
            if let Some((_, before)) = mission.scene.replace((value, line)) {
                return wrong(line, format!("`scene` is said twice, in line {before} too"));
            }
        } else if matches!(first.as_str(), "on" | "every" | "spawn") || is(pieces.get(n + 1), ":=") {
            match first.as_str() {
                "spawn" => mission.taken.extend(text[pieces[n + 1].at.clone()].parse::<i64>()),
                "on" => _ = mission.says.insert(snake(word(&pieces[n + 1]).unwrap_or_default())),
                "every" => {}
                _ => _ = mission.says.insert(snake(word(&pieces[n]).unwrap_or_default())),
            }
            mission.more.extend(lines(text, &pieces[n..past]));
        } else {
            let there = &text[pieces[n].at.clone()];
            return wrong(line, format!("`{there}` cannot stand in a mission; it holds `scene`, `spawn`, `on win do`, `on lose do`, `every 1 second do` and `every frame do`"));
        }
        n = past;
    }
    if mission.spawns.iter().filter(|one| one.is_player()).count() > 1 {
        return wrong(mission.line, "the player is spawned twice");
    }
    Ok(())
}

impl Mission {
    /// The place of each `spawn`: the one it says, or the next free one of its team.
    fn places(&self) -> Result<Vec<i64>, Error> {
        let field = self.scene.as_ref().is_none_or(|(scene, _)| snake(scene).starts_with("random_scene"));
        let mut taken = self.taken.clone();
        for one in &self.spawns {
            if let Some(at) = one.at
                && !taken.insert(at)
            {
                return wrong(one.line, format!("somebody stands at {at} already; each `spawn` needs a place of its own"));
            }
        }
        self.spawns
            .iter()
            .map(|one| {
                if let Some(at) = one.at {
                    return Ok(at);
                }
                let team = one.team() as usize;
                let free = |at: &i64| !taken.contains(at);
                let next = if field { FIELD_PLACES.get(team).and_then(|places| places.iter().copied().find(free)) } else { PLACES.get(team).and_then(|from| (*from..from + 8).find(free)) };
                let Some(at) = next else {
                    return wrong(one.line, "say where they stand, an entry point of the scene: `at 40`");
                };
                taken.insert(at);
                Ok(at)
            })
            .collect()
    }

    fn write(&mut self) -> Result<(String, Vec<usize>), Error> {
        if !self.spawns.iter().any(Spawn::is_player) {
            self.spawns.insert(0, Spawn { line: self.line, who: "Player".into(), count: None, at: None, team: None, marks: BTreeMap::new() });
        }
        let places = self.places()?;
        let side = self.spawns.iter().find(|one| one.is_player()).map_or(0, Spawn::team);
        let fight = !self.taken.is_empty() || self.spawns.iter().any(|one| one.team() != side);
        let own = format!("{}Mission", camel(&snake(&self.name), true));
        let global = format!("global.{}Mission", camel(&snake(&self.name), false));

        let mut out = Out::new(self.line);
        out.put(format!("{LIVES}{}", snake(&self.name)));
        out.put(&self.head);
        out.put("begin");
        for (field, value) in [("flags", "[arenaFight]"), ("mission_type", "-1"), ("description", "'A scene of its own.'")] {
            if !self.says.contains(field) {
                out.put(format!("{} := {value};", camel(field, false)));
            }
        }
        for (one, at) in self.spawns.iter().zip(&places) {
            let mark = |name: &str, usual: &str| one.marks.get(name).cloned().or(Some(usual.to_owned()).filter(|usual| !usual.is_empty())).map(|value| format!(" {name} {value}")).unwrap_or_default();
            out.at = one.line;
            let bare = if one.marks.contains_key("items") { "[overrideAll]" } else { "" };
            out.put(format!("spawn {at} [visitorSource, team_{}]{}{}{};", one.team(), mark("outfit", bare), mark("ai", if fight { "[startAlarmed]" } else { "" }), mark("items", "")));
        }
        out.says(&self.more);
        out.at = self.line;
        // who says what Tab does says all of it
        if !self.says.contains("tab_pressed") && !self.says.contains("question_answered") {
            if fight {
                out.put(format!("on tabPressed do\nif {global}Runs = 1 then dialog.ask('Do you give up?');\non questionAnswered do\nif trigger.param_1 = 0 then {own}Lose;"));
            } else {
                out.put("on tabPressed do\nmission.finish();");
            }
        }
        if fight {
            out.put(format!("every 1 second delay 3 once when game.mainHeroFallen or game.numActiveTeamsLe(1) do\nif game.mainHeroFallen then {own}Lose else {own}Win;"));
        }
        out.put("end;");

        for (event, done, won) in [("win", "Win", 1), ("lose", "Lose", 0)] {
            out.at = self.line;
            if let Some((lines, line)) = self.on.get(event) {
                out.at = *line;
                out.does(&format!("procedure {own}On{done};"), lines);
                out.at = self.line;
            }
            // it ends once, whatever else happens while the scene closes
            out.put(format!("procedure {own}{done};\nbegin\nif {global}Runs = 1 then\nbegin\n{global}Runs := 0;\n{global}Won := {won};"));
            if self.on.contains_key(event) {
                out.put(format!("{own}On{done};"));
            }
            out.put("mission.finish();\nend;\nend;");
        }

        out.put(format!("procedure {own}Start;\nvar\n  missionScene: Scene;\n  missionGround: integer;\nbegin"));
        if let Some((scene, line)) = &self.scene {
            out.at = *line;
            out.put(format!("missionScene := {scene};"));
        } else {
            out.put("missionScene := RandomScene;\nmissionGround := MainParty.currentTerrain;");
            for (ground, scene) in FIELDS {
                out.put(format!("if missionGround = terrain.{ground} then missionScene := {scene};"));
            }
        }
        out.at = self.line;
        out.put(format!("{global}Runs := 1;\n{global}Won := 0;\nmissionScene.modifyVisitors();\ngame.resetVisitors();"));
        for (one, at) in self.spawns.iter().zip(&places) {
            out.at = one.line;
            out.put(match &one.count {
                Some(count) => format!("game.visitors({at}, {}, {count});", one.who),
                None => format!("game.visitor({at}, {});", one.who),
            });
        }
        out.at = self.line;
        out.put(format!("mission.jump := mission.{};\nmissionScene.jump();\nscreen.mission();\nend;", camel(&snake(&self.name), false)));
        Ok(out.done())
    }
}

/// The text without the modder's own missions, and what each stands for. `theirs`: the names the game has.
pub(super) fn lay(file: &Path, text: &str, theirs: &HashSet<String>) -> Result<(String, Vec<Made>), Error> {
    let mut out = text.to_owned();
    let mut made = Vec::new();
    let mut at = 0;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let start = at;
        at += line.len();
        if !line.get(..8).is_some_and(|head| head.eq_ignore_ascii_case("mission ")) {
            continue;
        }
        let pieces = pieces(text, start, n + 1);
        let Some(name) = pieces.get(1).and_then(word) else { continue };
        let Some(begin) = (2..pieces.len().min(6)).find(|at| low(pieces.get(*at)) == "begin") else { continue };
        let mut depth = 0;
        let past = (begin..pieces.len()).find(|at| {
            match low(pieces.get(*at)).as_str() {
                "begin" | "case" => depth += 1,
                "end" => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some(last) = past else { continue };
        // what stands in the mission itself, not in what it does
        let mut lives = None;
        let mut n_piece = begin + 1;
        while n_piece < last && lives.is_none() {
            let said = match low(pieces.get(n_piece)).as_str() {
                "spawn" => !plain(&pieces, n_piece),
                "scene" => is(pieces.get(n_piece + 1), ":="),
                "on" => matches!(low(pieces.get(n_piece + 1)).as_str(), "win" | "lose"),
                _ => false,
            };
            lives = said.then_some(n_piece);
            n_piece = statement_end(&pieces, n_piece, last).max(n_piece + 1);
        }
        let Some(lives) = lives else { continue };
        if theirs.contains(&snake(name)) {
            return wrong(pieces[lives].line, format!("`{name}` is one of the game's own names; a mission of your own needs a name of its own, and the game's are changed with `extend mission {name};`"));
        }
        let mut mission = Mission { name: name.to_owned(), head: format!("{};", one_line(text, &pieces[..begin]).trim_end_matches(';')), line: n + 1, ..Mission::default() };
        read(text, &pieces, begin + 1, last, &mut mission)?;
        let (written, lines) = mission.write()?;
        blank(&mut out, start..super::cards::behind(&pieces, last));
        made.push(Made { card: format!("mission {name}"), used: n + 1, text: written, from: file.to_path_buf(), from_line: 1, lines: Some(lines), kind: String::new(), name: name.to_owned(), says: BTreeMap::new() });
    }
    Ok((out, made))
}

/// `HonourDuel.start`, `.win`, `.lose` and `.won` as what they stand for.
pub(super) fn said(tokens: Vec<(usize, Token)>, things: &Things) -> Result<Vec<(usize, Token)>, Error> {
    if things.missions.is_empty() {
        return Ok(tokens);
    }
    let sign = |n: usize, sign: &str| matches!(tokens.get(n), Some((_, Token::Sign(said))) if *said == sign);
    // `mission.Duel.start`
    let behind = |n: usize| n > 1 && sign(n - 1, ".") && matches!(&tokens[n - 2].1, Token::Word(head) if matches!(head.as_str(), "mission" | "missionTemplate"));
    let mut out: Vec<(usize, Token)> = Vec::with_capacity(tokens.len());
    let mut n = 0;
    while n < tokens.len() {
        let (line, token) = &tokens[n];
        let name = match token {
            Token::Word(name) if sign(n + 1, ".") && (n == 0 || !sign(n - 1, ".") || behind(n)) && things.missions.contains(&snake(name)) => name,
            _ => {
                out.push(tokens[n].clone());
                n += 1;
                continue;
            }
        };
        let what = match tokens.get(n + 2) {
            Some((_, Token::Word(what))) => snake(what),
            _ => String::new(),
        };
        let own = camel(&snake(name), true);
        let sign_of = |sign: &'static str| (*line, Token::Sign(sign));
        let word_of = |word: String| (*line, Token::Word(word));
        let empty = sign(n + 3, "(") && sign(n + 4, ")");
        if behind(n) && matches!(what.as_str(), "start" | "win" | "lose" | "won") {
            out.truncate(out.len() - 2);
        }
        match what.as_str() {
            "start" | "win" | "lose" => {
                if sign(n + 3, "(") && !empty {
                    return wrong(*line, format!("`{name}.{what}` takes nothing between brackets; what changes from time to time can stand in the mission itself: `spawn ArenaTrainingFighter_1 count foes;`"));
                }
                out.extend([word_of(format!("{own}Mission{}", camel(&what, true))), sign_of("("), sign_of(")")]);
            }
            "won" => out.extend([word_of("global".into()), sign_of("."), word_of(format!("{}MissionWon", camel(&snake(name), false)))]),
            _ => {
                out.push(tokens[n].clone());
                n += 1;
                continue;
            }
        }
        n += if empty { 5 } else { 3 };
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> HashSet<String> {
        HashSet::from(["lead_charge".to_owned()])
    }

    fn mission(inner: &str) -> Result<Made, String> {
        lay(Path::new("a.uw"), &format!("mission Duel;\nbegin\n{inner}\nend;\n"), &game()).map(|(_, mut made)| made.remove(0)).map_err(|e| e.to_string())
    }

    #[test]
    fn a_mission_is_a_record_and_the_way_into_it() {
        let made = mission("  scene := currentTown.arena;\n  spawn 3 SwadianFootman;\n  spawn SeaRaider count foes + 1 items [sword, shirt];\n  spawn 2 SwadianKnight team 0;\n  every frame do\n    Look;\n  on win do\n    inc(x);").unwrap();
        for line in [
            // the player comes by themselves, and each side has its own places
            "spawn 0 [visitorSource, team_0] ai [startAlarmed];",
            "spawn 16 [visitorSource, team_1] ai [startAlarmed];",
            "spawn 17 [visitorSource, team_1] outfit [overrideAll] ai [startAlarmed] items [sword, shirt];",
            "spawn 1 [visitorSource, team_0] ai [startAlarmed];",
            "missionScene := currentTown.arena;",
            "game.visitor(0, Player);",
            "game.visitors(16, SwadianFootman, 3);",
            "game.visitors(17, SeaRaider, foes + 1);",
            "mission.jump := mission.duel;",
            "procedure DuelMissionOnWin;",
        ] {
            assert!(made.text.contains(line), "{line}\n{}", made.text);
        }
        assert!(!made.text.contains("OnLose"));
        // each line is the modder's own
        let at = made.text.lines().position(|line| line.trim() == "inc(x);").unwrap();
        assert_eq!((made.line(at + 1), made.text.lines().count()), (10, made.lines.as_ref().unwrap().len()));
        // nobody to fight: a scene to walk in
        let hall = mission("  scene := Hall;\n  spawn KingHarlaus team 0;").unwrap().text;
        assert!(!hall.contains("startAlarmed") && !hall.contains("numActiveTeamsLe") && hall.contains("on tabPressed do\nmission.finish();"), "{hall}");
        // in the open field, where the game's own battles stand
        let field = mission("  spawn 3 SeaRaider;\n  spawn 2 SeaRaider;\n  spawn 2 SwadianKnight team 0;").unwrap().text;
        for line in ["if missionGround = terrain.snow then missionScene := RandomSceneSnow;", "game.visitor(1, Player);", "game.visitors(4, SeaRaider, 3);", "game.visitors(5, SeaRaider, 2);", "game.visitors(0, SwadianKnight, 2);"] {
            assert!(field.contains(line), "{line}\n{field}");
        }
        // who says what Tab does says all of it
        assert!(!mission("  scene := Hall;\n  spawn SeaRaider;\n  on tabPressed do\n    Look;").unwrap().text.contains("give up"));
        // an entry as the game keeps it leaves the record what it is, also beside another word of the game's
        let plain = "mission Duel;\nbegin\n  flags := [arenaFight];\n  spawn 0 [visitorSource, team_0] ai [startAlarmed];\n  every frame do\n    scene := 3;\nend;\n";
        assert_eq!(lay(Path::new("a.uw"), plain, &game()).unwrap(), (plain.to_owned(), Vec::new()));
    }

    #[test]
    fn what_is_wrong_in_a_mission_is_said() {
        let error = |inner: &str| mission(&format!("  scene := Hall;\n{inner}")).unwrap_err();
        assert!(error("  spawn 3 at 5;").starts_with("line 4: say who"), "{}", error("  spawn 3 at 5;"));
        assert!(error("  spawn foes SeaRaider;").contains("`spawn SeaRaider count foes;`"));
        assert!(error("  spawn SeaRaider at here;").contains("`at` takes a plain number"));
        assert!(error("  spawn SeaRaider team 9;").contains("from 0 to 6"));
        assert!(error("  spawn SeaRaider at 4;\n  spawn Looter at 4;").starts_with("line 5: somebody stands at 4 already"));
        assert!(error("  spawn SeaRaider team 5;").contains("say where they stand"));
        assert!(error("  spawn SeaRaider items sword;").contains("`items` takes a list"));
        assert!(error("  spawn Player count 2;").contains("there is one player"));
        assert!(error("  on win do\n    A;\n  on win do\n    B;").starts_with("line 6: `on win do` stands in line 4 already"));
        assert!(error("  if a = 1 then\n    B;").starts_with("line 4: `if` cannot stand in a mission"));
        let theirs = lay(Path::new("a.uw"), "mission LeadCharge;\nbegin\n  scene := Hall;\nend;\n", &game()).unwrap_err().to_string();
        assert!(theirs.starts_with("line 3: `LeadCharge` is one of the game's own names"), "{theirs}");
    }

    #[test]
    fn the_words_for_a_mission() {
        let mut things = Things::default();
        // a line that gives something a value tells of no card
        things.add_pascal("//{mission} duel\nmissionScene := Hall;\n", &str::to_owned);
        assert_eq!(things.kind("hall"), None);
        let of = |line: &str| super::super::read(&format!("procedure X;\nbegin\n  {line}\nend;\n"), &things).map(|text| text.lines().nth(2).unwrap_or_default().trim().replace(" (", "(")).map_err(|e| e.to_string());
        assert_eq!(of("Duel.start;").unwrap(), "duel_mission_start()");
        assert_eq!(of("Duel.lose();").unwrap(), "duel_mission_lose()");
        assert_eq!(of("x := Duel.won;").unwrap(), "x = global.duel_mission_won");
        assert_eq!(of("message('{Duel.won ? \"a\" : \"b\"}');").unwrap(), "message(\"{global.duel_mission_won?a:b}\")");
        assert!(of("Duel.start(3);").unwrap_err().contains("takes nothing between brackets"));
    }
}
