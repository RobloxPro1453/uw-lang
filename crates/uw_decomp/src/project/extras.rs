//! What a Pascal project says beside its records: pictures (`'my_arms.png'` wherever a mesh stands), models
//! (`'my_horn.obj'`), what else it names that is a file, and the `game` card (the engine's own pictures and the
//! settings of `module.ini`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use uw_core::pascal::brought::{is_model, mesh_of, MODELS};
use uw_core::pascal::{camel, Error};

/// Where a picture is shown, which is what its size on the screen follows from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    /// one wide, as high as the picture asks for: what a screen's code sizes itself
    Free,
    /// beside the text of a menu
    Menu,
    /// a kingdom's arms on its page of notes
    Arms,
    /// a kingdom's flag in multiplayer
    Flag,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Picture {
    /// as the project says it, from the project's folder or its `assets`
    pub file: String,
    pub shape: Shape,
}

impl Picture {
    /// What the mesh, its material and its texture are called.
    pub fn name(&self) -> String {
        let stem = self.file.rsplit_once('.').map_or(self.file.as_str(), |(stem, _)| stem);
        let mut out = String::from("own");
        for part in stem.split(|c: char| !c.is_ascii_alphanumeric()).filter(|part| !part.is_empty()) {
            out.push('_');
            out.push_str(&part.to_ascii_lowercase());
        }
        out + match self.shape {
            Shape::Free => "",
            Shape::Menu => "_menu",
            Shape::Arms => "_arms",
            Shape::Flag => "_flag",
        }
    }
}

/// What a card names that has to be somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum What {
    /// a file with a mesh in it
    Model,
    Mesh,
    Sound,
    Music,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Named {
    pub what: What,
    pub name: String,
    pub file: PathBuf,
    pub line: usize,
}

/// A picture that goes over a model in place of its own: a material.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Coat {
    /// what the material is called
    pub name: String,
    /// the picture's file
    pub picture: String,
    /// the item that wears it
    pub item: Option<String>,
    pub file: PathBuf,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Setting {
    pub name: String,
    pub value: String,
    pub file: PathBuf,
    pub line: usize,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Extras {
    /// each once, with the file and line that says it first
    #[serde(with = "pairs")]
    pub pictures: BTreeMap<Picture, (PathBuf, usize)>,
    pub settings: Vec<Setting>,
    /// the meshes, sounds and music the cards name
    #[serde(default)]
    pub named: Vec<Named>,
    #[serde(default)]
    pub coats: Vec<Coat>,
    /// those code speaks of: they need a record
    meshes: BTreeSet<Picture>,
}

/// A map as a list: JSON has only texts for keys.
mod pairs {
    use super::{BTreeMap, PathBuf, Picture};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(map: &BTreeMap<Picture, (PathBuf, usize)>, to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq(map)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<Picture, (PathBuf, usize)>, D::Error> {
        Vec::deserialize(from).map(|pairs: Vec<_>| pairs.into_iter().collect())
    }
}

const ENDINGS: [&str; 6] = [".png", ".jpg", ".jpeg", ".bmp", ".tga", ".dds"];

pub fn is_picture(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    ENDINGS.iter().any(|end| low.len() > end.len() && low.ends_with(end)) && !text.contains(['{', '\\', '\n', '@', '^'])
}

/// The fields of a card that name a mesh or a file of sound; `file` is a sound's or a track's.
const FIELDS: [(&str, What); 7] = [
    ("meshes ", What::Mesh),
    ("mesh_name ", What::Mesh),
    ("resource_name ", What::Mesh),
    ("files ", What::Sound),
    ("field_3 ", What::Sound),
    ("track_file ", What::Music),
    ("file ", What::Music),
];

impl Extras {
    /// Takes the pictures and the `game` card out of a file's plain text. Every other line stays where it was.
    pub fn take(&mut self, plain: &str, file: &Path) -> Result<String, Error> {
        let low = plain.to_ascii_lowercase();
        let ends = ENDINGS.map(|end| format!("{end}\""));
        let pictured = |low: &str| ends.iter().any(|end| low.contains(end.as_str()));
        // most files have neither
        let any = pictured(&low);
        let models = MODELS.iter().any(|end| low.contains(&format!("{end}\"")));
        if !any && !models && !plain.contains("game {") && !FIELDS.iter().any(|(field, _)| plain.contains(field)) {
            return Ok(plain.to_owned());
        }
        let (mut item, mut sound) = (None, false);
        let mut out = String::with_capacity(plain.len());
        let mut card = false;
        for (n, line) in plain.split('\n').enumerate() {
            if n > 0 {
                out.push('\n');
            }
            if let Some(head) = line.strip_suffix('{') {
                let mut words = head.split_whitespace().skip_while(|word| *word == "extend");
                let kind = words.next();
                if !line.starts_with(' ') {
                    sound = kind == Some("sound");
                }
                item = kind.filter(|kind| *kind == "item").and_then(|_| words.next()).map(str::to_owned).or(item.filter(|_| line.starts_with(' ')));
            }
            let models = models && MODELS.iter().any(|end| line.to_ascii_lowercase().contains(&format!("{end}\"")));
            let line = &*if models { self.modelled(line, file, n + 1) } else { std::borrow::Cow::Borrowed(line) };
            if let Some((_, what)) = FIELDS.iter().find(|(field, _)| line.trim_start().starts_with(field)) {
                self.names(line, if sound { What::Sound } else { *what }, file, n + 1);
            }
            if line.trim_end() == "game {" {
                card = true;
            } else if card && line.trim_end() == "}" {
                card = false;
            } else if card {
                self.setting(line, file, n + 1)?;
            } else if any && pictured(&line.to_ascii_lowercase()) {
                self.line(line, item.as_deref(), file, n + 1, &mut out);
            } else {
                out.push_str(line);
            }
        }
        Ok(out)
    }

    fn setting(&mut self, line: &str, file: &Path, at: usize) -> Result<(), Error> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(());
        }
        let (name, value) = line.split_once(' ').ok_or_else(|| Error {
            line: at,
            message: "the `game` card holds settings: `seeingRange := 6.5;`, `mainMenu := 'my_picture.png';`".into(),
        })?;
        if let Some(first) = self.settings.iter().find(|known| known.name == name) {
            return Err(Error { line: at, message: format!("`{}` is already set in {}, line {}", camel(name, false), first.file.display(), first.line) });
        }
        let value = value.trim().trim_matches('"').to_owned();
        self.settings.push(Setting { name: name.trim().to_owned(), value, file: file.to_path_buf(), line: at });
        Ok(())
    }

    /// The line with the mesh's name in place of a model's file.
    fn modelled<'l>(&mut self, line: &'l str, file: &Path, at: usize) -> std::borrow::Cow<'l, str> {
        let mut parts: Vec<String> = line.split('"').map(str::to_owned).collect();
        for part in parts.iter_mut().skip(1).step_by(2).filter(|part| is_model(part)) {
            let mesh = mesh_of(part);
            self.named.push(Named { what: What::Model, name: std::mem::replace(part, mesh), file: file.to_path_buf(), line: at });
        }
        parts.join("\"").into()
    }

    /// Remembers what a field of a card names.
    fn names(&mut self, line: &str, what: What, file: &Path, at: usize) {
        for name in line.split('"').skip(1).step_by(2).filter(|name| !matches!(*name, "" | "0" | "none") && !is_picture(name)) {
            self.named.push(Named { what, name: name.to_owned(), file: file.to_path_buf(), line: at });
        }
    }

    fn line(&mut self, line: &str, item: Option<&str>, file: &Path, at: usize, out: &mut String) {
        let mut rest = line;
        while let Some(open) = rest.find('"') {
            let Some(len) = end_of_text(&rest[open + 1..]) else { break };
            let (before, inside) = (&rest[..open], &rest[open + 1..open + 1 + len]);
            out.push_str(before);
            if is_picture(inside) && before.trim_end().ends_with(['(', ',']) && before.rsplit('(').nth(1).is_some_and(|call| call.trim_end().ends_with("set_material")) {
                let picture = Picture { file: inside.to_owned(), shape: Shape::Free };
                let name = item.map_or_else(|| format!("{}_coat", picture.name()), |item| format!("{}_on_{item}", picture.name()));
                out.push_str(&format!("\"{name}\""));
                if self.coats.iter().all(|coat| coat.name != name) {
                    self.coats.push(Coat { name, picture: inside.to_owned(), item: item.map(str::to_owned), file: file.to_path_buf(), line: at });
                }
            } else if is_picture(inside) {
                // `arms "a.png"` of a card, `game.background_mesh = "a.png"` in code
                let shape = match before.trim().trim_end_matches('=').trim_end().rsplit('.').next().unwrap_or_default() {
                    "arms" => Shape::Arms,
                    "background_mesh" => Shape::Menu,
                    "flag_picture" | "taken_flag_picture" => Shape::Flag,
                    _ => Shape::Free,
                };
                let picture = Picture { file: inside.to_owned(), shape };
                // a card says what the picture's file is called, code says which mesh
                let card = before.trim().chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !before.trim().is_empty() && rest[open + len + 2..].trim().is_empty();
                if card {
                    out.push_str(&format!("\"{}\"", picture.name()));
                } else {
                    out.push_str(&format!("mesh.{}", picture.name()));
                    self.meshes.insert(picture.clone());
                }
                self.pictures.entry(picture).or_insert_with(|| (file.to_path_buf(), at));
            } else {
                out.push_str(&rest[open..open + len + 2]);
            }
            rest = &rest[open + len + 2..];
        }
        out.push_str(rest);
    }

    /// The mesh records of the pictures `file` was the first to say.
    pub fn records(&self, file: &Path) -> String {
        let own = self.pictures.iter().filter(|(picture, (first, _))| first == file && self.meshes.contains(picture));
        own.map(|(picture, _)| format!("\nmesh {0} {{\n    resource_name {0}\n}}\n", picture.name())).collect()
    }
}

/// How long the text is whose opening `"` stands right before `rest`.
fn end_of_text(rest: &str) -> Option<usize> {
    let mut behind = false;
    rest.char_indices().find_map(|(n, c)| {
        let end = c == '"' && !behind;
        behind = c == '\\' && !behind;
        end.then_some(n)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_card_names_is_known_with_its_line() {
        let mut extras = Extras::default();
        let plain = "item red_cloak like jerkin {\n    meshes [[\"art/My Horn.obj\", 0], [\"sheath\", carry]]\n    on init_item(a, b) {\n        cur_item_set_material(\"red.png\", 0)\n    }\n}\nsound horn {\n    file \"horn.ogg\"\n}\nfn f() {\n    prop_instance_set_material(p, -1, \"red.png\")\n}";
        let out = extras.take(plain, Path::new("a.uw")).unwrap();
        assert!(out.contains("[[\"my_horn\", 0], [\"sheath\", carry]]"), "{out}");
        assert!(out.contains("cur_item_set_material(\"own_red_on_red_cloak\", 0)"), "{out}");
        assert!(out.contains("prop_instance_set_material(p, -1, \"own_red_coat\")"), "{out}");
        let named: Vec<_> = extras.named.iter().map(|one| (one.what, one.name.as_str(), one.line)).collect();
        assert_eq!(named, [(What::Model, "art/My Horn.obj", 2), (What::Mesh, "my_horn", 2), (What::Mesh, "sheath", 2), (What::Sound, "horn.ogg", 8)]);
        assert_eq!(extras.coats.iter().map(|coat| (coat.item.as_deref(), coat.line)).collect::<Vec<_>>(), [(Some("red_cloak"), 4), (None, 11)]);
        assert!(extras.pictures.is_empty());
    }

    #[test]
    fn pictures_and_the_game_card_leave_the_plain_text() {
        let mut extras = Extras::default();
        let file = Path::new("a.uw");
        let plain = "game {\n    main_menu \"art/Back.png\"\n    map_min_x -20.5\n}\nfaction x {\n    name \"no.png here\"\n    arms \"art/My arms.png\"\n}\nfn f() {\n    game.background_mesh = \"art/My arms.png\"\n    x = ui.mesh(\"b.PNG\", 1)\n}";
        let out = extras.take(plain, file).unwrap();
        assert_eq!(
            out,
            "\n\n\n\nfaction x {\n    name \"no.png here\"\n    arms \"own_art_my_arms_arms\"\n}\nfn f() {\n    game.background_mesh = mesh.own_art_my_arms_menu\n    x = ui.mesh(mesh.own_b, 1)\n}"
        );
        let settings: Vec<(&str, &str)> = extras.settings.iter().map(|one| (one.name.as_str(), one.value.as_str())).collect();
        assert_eq!(settings, [("main_menu", "art/Back.png"), ("map_min_x", "-20.5")]);
        assert_eq!(extras.pictures.len(), 3);
        assert!(extras.records(file).contains("mesh own_b {"));
        assert!(extras.take("game {\n    main_menu 1\n}", file).unwrap_err().to_string().contains("line 2: `mainMenu` is already set"));
    }
}
