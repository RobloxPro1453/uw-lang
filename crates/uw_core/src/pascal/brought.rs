//! What a card wears from a file of the mod's own:
//!
//! ```text
//! item GlassBlade like SwordMedievalA;
//! begin
//!   model := 'glass_blade.obj';     { meshes := ['glass_blade']; }
//!   texture := 'glass.png';         { on initItem do curItemSetMaterial('glass.png', 0); }
//! end;
//! ```
//!
//! `model` is what each kind calls it: an item has meshes, a thing of a scene and an icon a mesh's name. A thing of a
//! scene is solid where its own model is, unless it says so itself. The files are for `uw_decomp::project::extras`.

use std::path::Path;

use super::cards::{is, pieces, word, Piece};
use super::front::{Front, Laid, Reading, Wrong};
use super::token::{snake, Error, Token};

/// The files a model comes in.
pub const MODELS: [&str; 2] = [".obj", ".brf"];

pub fn is_model(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    MODELS.iter().any(|end| low.len() > end.len() && low.ends_with(end)) && !text.contains(['{', '\\', '\n', '@', '^'])
}

/// Whether a card of this kind (`scene_prop`) can say `model := …` or `texture := …`.
pub fn wears(kind: &str, field: &str) -> bool {
    match field {
        "model" => matches!(kind, "item" | "scene_prop" | "map_icon" | "particle_system" | "mesh"),
        _ => field == "texture" && matches!(kind, "item" | "scene_prop"),
    }
}

/// What the mesh of a model's file is called: `art/My Horn.obj` has `my_horn`.
pub fn mesh_of(file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.split(|c: char| !c.is_ascii_alphanumeric()).filter(|part| !part.is_empty()).map(str::to_ascii_lowercase).collect::<Vec<_>>().join("_")
}

pub(super) fn learn(_: &mut Front, _: &Reading, _: &Laid) -> Result<(), Error> {
    Ok(())
}

pub(super) fn lay(front: &Front, _: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let low = laid.text.to_ascii_lowercase();
    if !low.contains("model") && !low.contains("texture") {
        return Ok(());
    }
    let all = pieces(&laid.text, 0, 1);
    let mut edits = Vec::new();
    for n in 1..all.len() {
        let field = word(&all[n]).unwrap_or_default().to_ascii_lowercase();
        if !matches!(&*field, "model" | "texture") || !is(all.get(n + 1), ":=") || !(is(all.get(n - 1), ";") || low_of(&all, n - 1) == "begin") {
            continue;
        }
        let (Some(Token::Text(said)), true) = (all.get(n + 2).map(|piece| &piece.token), is(all.get(n + 3), ";")) else { continue };
        let Some((kind, from, end)) = card(&all, n) else { continue };
        // a field the mod itself gave to the kind
        if front.fields.iter().any(|told| told.of.as_deref() == Some(&*snake(&kind)) && told.name == field) {
            continue;
        }
        let quoted = &laid.text[all[n + 2].at.clone()];
        let own_solid = || (n..end).chain((0..n).rev().take_while(|n| low_of(&all, *n) != "begin")).any(|n| low_of(&all, n) == "physicsobjectname");
        let new = match (&*field, &*kind) {
            ("model", "item") => format!("meshes := [{quoted}]"),
            ("model", "sceneprop") if is_model(said) && !own_solid() => format!("meshName := {quoted}; physicsObjectName := 'bo_{}'", mesh_of(said)),
            // the game's own model of a thing that is made anew: people walk through it unless the card says what is solid
            ("model", "sceneprop") if !own_solid() && !from => format!("meshName := {quoted}; physicsObjectName := '0'"),
            ("model", "sceneprop" | "mapicon" | "particlesystem") => format!("meshName := {quoted}"),
            ("model", "mesh") => format!("resourceName := {quoted}"),
            ("texture", "item") => format!("on initItem do curItemSetMaterial({quoted}, 0)"),
            ("texture", "sceneprop") => format!("on initSceneProp(uwThing) do propInstanceSetMaterial(uwThing, -1, {quoted})"),
            _ => continue,
        };
        edits.push((all[n].at.start..all[n + 2].at.end, new));
    }
    for (range, new) in edits.into_iter().rev() {
        laid.text.replace_range(range, &new);
    }
    Ok(())
}

fn low_of(all: &[Piece], n: usize) -> String {
    all.get(n).and_then(word).unwrap_or_default().to_ascii_lowercase()
}

/// The kind of the card a line stands right in, whether it has what it does not say from another one, and where it ends.
fn card(all: &[Piece], line: usize) -> Option<(String, bool, usize)> {
    let mut open = 0;
    let begin = (0..line).rev().find(|n| match &*low_of(all, *n) {
        "end" => {
            open += 1;
            false
        }
        "begin" | "case" if open > 0 => {
            open -= 1;
            false
        }
        "begin" => true,
        _ => false,
    })?;
    // `item Horn like Torch;` stands right before it
    let head = (0..begin.checked_sub(1)?).rev().find(|n| is(all.get(*n), ";") || low_of(all, *n) == "end").map_or(0, |n| n + 1);
    let from = (head..begin).any(|n| matches!(&*low_of(all, n), "extend" | "like" | "override"));
    let head = head + usize::from(low_of(all, head) == "extend");
    let past = super::cards::past_end(all, begin).unwrap_or(all.len());
    Some((low_of(all, head), from, past)).filter(|_| is(all.get(begin - 1), ";") || is(all.get(begin - 1), ")"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(text: &str) -> String {
        let mut laid = Laid { text: text.to_owned(), ..Laid::default() };
        lay(&Front::default(), Path::new("a.uw"), &mut laid).unwrap();
        laid.text
    }

    #[test]
    fn a_card_wears_a_file() {
        let item = laid("item Glass like Sword;\nbegin\n  model := 'art/Glass Blade.obj';\n  texture := 'glass.png';\nend;\n");
        assert_eq!(item, "item Glass like Sword;\nbegin\n  meshes := ['art/Glass Blade.obj'];\n  on initItem do curItemSetMaterial('glass.png', 0);\nend;\n");
        assert_eq!(laid("sceneProp Rock;\nbegin\n  model := 'rock.obj';\nend;\n"), "sceneProp Rock;\nbegin\n  meshName := 'rock.obj'; physicsObjectName := 'bo_rock';\nend;\n");
        assert!(laid("sceneProp Rock;\nbegin\n  model := 'club';\nend;\n").contains("meshName := 'club'; physicsObjectName := '0';"));
        assert!(!laid("extend sceneProp Rock;\nbegin\n  model := 'club';\nend;\n").contains("physics"));
        let own = "sceneProp Rock;\nbegin\n  physicsObjectName := 'bo_x';\n  model := 'rock.obj';\nend;\n";
        assert_eq!(laid(own), own.replace("model", "meshName"));
        let code = "procedure F;\nvar\n  model: string;\nbegin\n  model := 'a';\n  if x then\n  begin\n    texture := 'b';\n  end;\nend;\n";
        assert_eq!(laid(code), code, "a variable of a procedure is no field");
        assert_eq!(mesh_of("art\\My Horn.obj"), "my_horn");
    }
}
