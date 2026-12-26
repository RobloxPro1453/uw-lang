//! The models, sounds and music a Pascal project has in its `assets` folder, wherever in it they are: a `.obj` becomes a
//! mesh with its material and textures, a `.brf` is loaded as it is, a sound goes where the game looks for it. And what
//! a card names that nobody has.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value as Json;
use uw_atlas::Atlas;
use uw_core::pascal::brought::mesh_of;
use uw_decomp::project::extras::{Coat, Extras, Picture, Shape, What};
use uw_emit::brf_names::{read_brf_names, BrfNames};
use uw_emit::brf_write::{Body, Material, Resource};
use uw_emit::obj;

/// The resource file our models are in.
const RESOURCE: &str = "uw_models";
/// What draws a thing that says nothing more of itself.
const SHADER: &str = "simple_shader";
/// `mtf_module_track`: the game looks for the file in the module's own folder.
const OF_MODULE: i64 = 0x1000_0000;

/// The files of `assets`, by their endings.
#[derive(Default)]
struct Own {
    models: Vec<PathBuf>,
    resources: Vec<PathBuf>,
    sounds: Vec<PathBuf>,
    pictures: Vec<PathBuf>,
}

fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

impl Own {
    fn of(dir: &Path) -> Own {
        let mut own = Own::default();
        own.walk(&dir.join("assets"), 0);
        for files in [&mut own.models, &mut own.resources, &mut own.sounds, &mut own.pictures] {
            files.sort();
        }
        own
    }

    fn walk(&mut self, folder: &Path, deep: usize) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                // a link may lead back to where it stands
                if deep < 20 {
                    self.walk(&path, deep + 1);
                }
                continue;
            }
            match &*ending(&path) {
                "obj" => self.models.push(path),
                "brf" => self.resources.push(path),
                "ogg" | "wav" | "mp3" => self.sounds.push(path),
                "png" | "jpg" | "jpeg" | "bmp" | "tga" | "dds" => self.pictures.push(path),
                _ => {}
            }
        }
    }

    fn sound(&self, said: &str) -> Option<&PathBuf> {
        somewhere(&self.sounds, said)
    }

    fn has(&self, what: What, said: &str) -> bool {
        match what {
            What::Mesh => false,
            What::Model => somewhere(&self.models, said).or_else(|| somewhere(&self.resources, said)).is_some(),
            What::Sound | What::Music => self.sound(said).is_some(),
        }
    }
}

/// `horn.ogg` or `calls/horn.ogg`, wherever in `assets` it is.
fn somewhere<'f>(files: &'f [PathBuf], said: &str) -> Option<&'f PathBuf> {
    let low = |text: &str| text.replace('\\', "/").to_ascii_lowercase();
    let said = low(said);
    files.iter().find(|path| Path::new(&low(&path.to_string_lossy())).ends_with(&said))
}

/// The picture `said`, wherever in `assets` it is.
pub fn picture(dir: &Path, said: &str) -> Option<PathBuf> {
    somewhere(&Own::of(dir).pictures, said).cloned()
}

/// `assets/art/horn.obj`, as a person sees it.
fn shown(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// Where a model's part gets its look from.
enum Skin {
    Picture(PathBuf),
    Colour([f32; 3]),
    Nothing,
}

struct Brought {
    model: obj::Model,
    skins: Vec<Skin>,
}

fn model(dir: &Path, path: &Path, own: &Own) -> Result<Brought, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", shown(dir, path)))?;
    let model = obj::read(&String::from_utf8_lossy(&bytes)).map_err(|(line, message)| format!("{}: line {line}: {message}", shown(dir, path)))?;
    let folder = path.parent().unwrap_or(dir);
    let mut looks = HashMap::new();
    for library in &model.libraries {
        // one that is not there: the model has no colours then
        if let Ok(bytes) = std::fs::read(folder.join(library.replace('\\', "/"))) {
            looks.extend(obj::looks(&String::from_utf8_lossy(&bytes)));
        }
    }
    let find = |said: &str| {
        let said = said.replace('\\', "/");
        let near = folder.join(&said);
        let last = said.rsplit('/').next().unwrap_or_default();
        Some(near).filter(|path| path.is_file()).or_else(|| own.pictures.iter().find(|path| name(path).eq_ignore_ascii_case(last)).cloned())
    };
    let beside = own.pictures.iter().find(|picture| picture.parent() == path.parent() && picture.file_stem() == path.file_stem());
    let mut skins = Vec::new();
    for part in &model.parts {
        let look = looks.get(&part.material).cloned().unwrap_or_default();
        skins.push(match (look.picture, beside, look.colour) {
            (Some(said), ..) => Skin::Picture(find(&said).ok_or_else(|| {
                format!("{}: its material `{}` shows `{said}`, and there is no such picture in `assets`", shown(dir, path), part.material)
            })?),
            (None, Some(picture), _) => Skin::Picture(picture.clone()),
            (None, None, Some(colour)) => Skin::Colour(colour),
            (None, None, None) => Skin::Nothing,
        });
    }
    Ok(Brought { model, skins })
}

fn resource(dir: &Path, path: &Path) -> Result<BrfNames, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", shown(dir, path)))?;
    read_brf_names(&bytes).map_err(|e| format!("{}: {e}", shown(dir, path)))
}

/// What is wrong with the files themselves, and with what the cards name of them when it is sure that nobody has it;
/// then the same when it is not sure: without the game nobody knows what else it has.
pub fn problems(dir: &Path, extras: &Extras, atlas: &Atlas) -> (Vec<String>, Vec<String>) {
    let own = Own::of(dir);
    let mut errors = Vec::new();
    let mut meshes: HashMap<String, String> = HashMap::new();
    let mut brought = |mesh: String, from: String, errors: &mut Vec<String>| {
        if let Some(other) = meshes.insert(mesh.to_ascii_lowercase(), from.clone()).filter(|other| *other != from) {
            errors.push(format!("{from}: its mesh is called `{mesh}`, and so is the one of {other}: rename one"));
        }
    };
    for path in &own.models {
        match model(dir, path, &own) {
            Ok(_) => brought(mesh_of(&name(path)), shown(dir, path), &mut errors),
            Err(message) => errors.push(message),
        }
    }
    for path in &own.resources {
        match resource(dir, path) {
            Ok(names) => names.meshes.into_iter().for_each(|mesh| brought(mesh, shown(dir, path), &mut errors)),
            Err(message) => errors.push(message),
        }
    }
    for coat in &extras.coats {
        if let Err(message) = crate::extras::find(dir, &coat.picture) {
            errors.push(format!("{}: line {}: {message}", coat.file.display(), coat.line));
        }
    }
    let known = Known::of(atlas);
    // a mesh in parts is `sword.1`, `sword.2`
    let parts: HashSet<&str> = meshes.keys().map(|mesh| mesh.split('.').next().unwrap_or(mesh)).collect();
    let left: Vec<_> = extras
        .named
        .iter()
        .filter(|one| {
            let low = one.name.to_ascii_lowercase();
            !(known.has(one.what, &low) || own.has(one.what, &one.name) || one.what == What::Mesh && (meshes.contains_key(&low) || parts.contains(&*low)))
        })
        .collect();
    if left.is_empty() {
        return (errors, Vec::new());
    }
    let game = crate::base::module(dir).and_then(|module| Game::of(dir, &module, left.iter().any(|one| one.what == What::Mesh)));
    let mut unsure = Vec::new();
    // its mesh is said on the same line
    let gone: HashSet<(PathBuf, usize)> = left.iter().filter(|one| one.what == What::Model).map(|one| (one.file.clone(), one.line)).collect();
    for one in left {
        let at = format!("{}: line {}", one.file.display(), one.line);
        if one.what == What::Model {
            errors.push(format!("{at}: there is no model `{}` in the project's `assets` folder", one.name));
            continue;
        }
        if gone.contains(&(one.file.clone(), one.line)) || game.as_ref().is_some_and(|game| game.has(one.what, &one.name.to_ascii_lowercase())) {
            continue;
        }
        let bring = match one.what {
            What::Mesh => format!("there is no mesh called `{0}`; put {0}.obj or a .brf that has it into the project's `assets` folder", one.name),
            _ => format!("there is no sound file `{}`; put it into the project's `assets` folder", one.name),
        };
        if game.is_some() {
            errors.push(format!("{at}: {bring}"));
        } else {
            unsure.push(format!("{at}: {bring} (Warband was not found here; if it is one of the game's own, all is well)"));
        }
    }
    // what is made like another one names the same
    for all in [&mut errors, &mut unsure] {
        let mut seen = HashSet::new();
        all.retain(|one| seen.insert(one.clone()));
    }
    (errors, unsure)
}

/// What the game's own records name.
struct Known {
    meshes: HashSet<String>,
    sounds: HashSet<String>,
    music: HashSet<String>,
}

impl Known {
    fn of(atlas: &Atlas) -> Known {
        fn texts(value: &Json, out: &mut HashSet<String>) {
            match value {
                Json::String(text) => {
                    out.insert(text.to_ascii_lowercase());
                }
                Json::Array(all) => all.iter().for_each(|one| texts(one, out)),
                Json::Object(all) => all.values().for_each(|one| texts(one, out)),
                _ => {}
            }
        }
        let of = |tables: &[&str]| {
            let mut out = HashSet::new();
            tables.iter().filter_map(|table| atlas.tables.get(*table)).flat_map(|table| &table.entries).for_each(|entry| texts(&entry.value, &mut out));
            out
        };
        Known { meshes: of(&["items", "scene_props", "map_icons", "meshes", "particle_systems", "scenes", "skins"]), sounds: of(&["sounds"]), music: of(&["music"]) }
    }

    fn has(&self, what: What, low: &str) -> bool {
        match what {
            What::Model => return false,
            What::Mesh => &self.meshes,
            What::Sound => &self.sounds,
            What::Music => &self.music,
        }
        .contains(low)
    }
}

/// The files of the game, and of the module the project stands on.
struct Game {
    meshes: HashSet<String>,
    files: HashSet<String>,
}

/// The resource files the module can load.
fn resources(module: &Path) -> Vec<PathBuf> {
    let folders = [module.join("../../CommonRes"), module.join("Resource")];
    let mut files: Vec<PathBuf> = folders.iter().flat_map(|folder| std::fs::read_dir(folder).into_iter().flatten().flatten()).map(|entry| entry.path()).filter(|path| ending(path) == "brf").collect();
    files.sort();
    files
}

impl Game {
    /// `None` when the module stands alone, without the game around it.
    fn of(dir: &Path, module: &Path, meshes: bool) -> Option<Game> {
        let files = resources(module);
        if files.is_empty() {
            return None;
        }
        let folders = ["../../Sounds", "Sounds", "../../Music", "Music"].map(|folder| module.join(folder));
        let sounds = folders.iter().flat_map(|folder| std::fs::read_dir(folder).into_iter().flatten().flatten()).map(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase()).collect();
        Some(Game { meshes: if meshes { Game::meshes(dir, &files) } else { HashSet::new() }, files: sounds })
    }

    /// The names of all meshes, kept beside the project: reading them is reading all models of the game.
    fn meshes(dir: &Path, files: &[PathBuf]) -> HashSet<String> {
        let stamp: Vec<String> = files.iter().map(|path| {
            let about = std::fs::metadata(path).ok();
            format!("{}:{}:{:?}", path.display(), about.as_ref().map_or(0, std::fs::Metadata::len), about.and_then(|about| about.modified().ok()))
        }).collect();
        let stamp = crate::tr::sha256_hex(stamp.join("\n").as_bytes());
        let kept = dir.join("target/uw-cache/game-meshes.txt");
        let known = std::fs::read_to_string(&kept).unwrap_or_default();
        if let Some(names) = known.strip_prefix(&stamp) {
            return names.lines().filter(|name| !name.is_empty()).map(str::to_owned).collect();
        }
        let mut names: Vec<String> = files.iter().filter_map(|path| read_brf_names(&std::fs::read(path).ok()?).ok()).flat_map(|names| names.meshes).map(|name| name.to_ascii_lowercase()).collect();
        names.sort();
        names.dedup();
        if kept.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok()) {
            // without it the next check reads them again
            let _ = std::fs::write(&kept, format!("{stamp}\n{}", names.join("\n")));
        }
        names.into_iter().collect()
    }

    fn has(&self, what: What, low: &str) -> bool {
        match what {
            What::Mesh => self.meshes.contains(low) || self.meshes.contains(&format!("{low}.1")),
            _ => self.files.contains(low.rsplit(['/', '\\']).next().unwrap_or(low)),
        }
    }
}

/// Marks the music whose file the project has itself: the game looks for the others in its own folder only.
pub fn mark_music(dir: &Path, records: &mut BTreeMap<String, Vec<Json>>) {
    let own = Own::of(dir);
    if own.sounds.is_empty() {
        return;
    }
    for row in records.get_mut("music").into_iter().flatten() {
        let Some(row) = row.as_array_mut() else { continue };
        if row.get(1).and_then(Json::as_str).is_some_and(|file| own.sound(file).is_some())
            && let Some(flags) = row.get(2).and_then(Json::as_i64)
        {
            row[2] = (flags | OF_MODULE).into();
        }
    }
}

/// What was written, and what `module.ini` has to load for it.
#[derive(Default)]
pub struct Shipped {
    pub lines: Vec<String>,
    pub resources: Vec<String>,
    pub sounds: bool,
}

pub fn ship(dir: &Path, out: &Path, extras: &Extras, native: Option<&Path>) -> Result<Shipped, String> {
    let own = Own::of(dir);
    let mut shipped = Shipped::default();
    let mut file = Resource::default();
    let mut nothing = Vec::new();
    for path in &own.models {
        let mesh = mesh_of(&name(path));
        let Brought { model, skins } = model(dir, path, &own)?;
        let mut body = Body { name: format!("bo_{mesh}"), ..Body::default() };
        for (n, (mut part, skin)) in model.parts.into_iter().zip(skins).enumerate() {
            let first = body.points.len() as u32;
            body.points.extend(&part.points);
            body.faces.extend(part.faces.iter().map(|face| face.map(|corner| first + part.corners[corner as usize].point)));
            // the game puts `horn`, `horn.1` and `horn.2` together
            part.name = if n == 0 { mesh.clone() } else { format!("{mesh}.{n}") };
            part.material = format!("own_{mesh}_{n}");
            let texture = look(dir, out, &part.material, &skin)?;
            if matches!(skin, Skin::Nothing) {
                nothing.push(shown(dir, path));
            }
            if !file.textures.contains(&format!("{texture}.dds")) {
                file.textures.push(format!("{texture}.dds"));
            }
            file.materials.push(Material::new(&part.material, 0, SHADER, &texture));
            file.meshes.push(part);
        }
        file.bodies.push(body);
    }
    if !own.models.is_empty() {
        shipped.lines.push(format!("models    {} of the project's own", own.models.len()));
    }
    nothing.dedup();
    for path in nothing {
        shipped.lines.push(format!("warning: {path} has no picture and no colour, so it is grey; put a picture of the same name beside it"));
    }
    coats(dir, out, &extras.coats, native, &mut file, &mut shipped.lines)?;
    if !file.materials.is_empty() {
        crate::extras::write(&out.join("Resource").join(format!("{RESOURCE}.brf")), &file.write())?;
        shipped.resources.push(RESOURCE.to_owned());
    }
    for path in &own.resources {
        copy(path, &out.join("Resource").join(name(path)))?;
        shipped.resources.push(path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    }
    for one in &extras.named {
        let folder = match one.what {
            What::Mesh | What::Model => continue,
            What::Sound => "Sounds",
            What::Music => "Music",
        };
        if let Some(path) = own.sound(&one.name) {
            copy(path, &out.join(folder).join(&one.name))?;
            shipped.sounds |= one.what == What::Sound;
        }
    }
    // one that takes the place of the game's
    shipped.sounds |= own.sounds.iter().any(|path| shown(dir, path).to_ascii_lowercase().starts_with("assets/sounds/"));
    Ok(shipped)
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    crate::extras::write(to, &std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?)
}

/// The texture of a part, written; what it is called.
fn look(dir: &Path, out: &Path, material: &str, skin: &Skin) -> Result<String, String> {
    let to = |name: &str| out.join("Textures").join(format!("{name}.dds"));
    match skin {
        Skin::Picture(path) => {
            let name = Picture { file: shown(&dir.join("assets"), path), shape: Shape::Free }.name();
            crate::extras::texture(path, &to(&name), None)?;
            Ok(name)
        }
        Skin::Colour(_) | Skin::Nothing => {
            let colour = if let Skin::Colour(colour) = skin { *colour } else { [0.6; 3] };
            // a model says how much light comes back, a picture what the eye makes of it
            let [r, g, b] = colour.map(|n| (n.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8);
            crate::extras::write(&to(material), &crate::extras::dds(&image::RgbaImage::from_pixel(4, 4, image::Rgba([r, g, b, 255]))))?;
            Ok(material.to_owned())
        }
    }
}

/// The materials that go over a model in place of its own: as its own is, with another picture.
fn coats(dir: &Path, out: &Path, coats: &[Coat], native: Option<&Path>, file: &mut Resource, lines: &mut Vec<String>) -> Result<(), String> {
    if coats.is_empty() {
        return Ok(());
    }
    let items = std::fs::read(out.join("item_kinds1.txt")).unwrap_or_default();
    let items = String::from_utf8_lossy(&items);
    // `itm_red_cloak Red_Cloak Red_Cloak 1 leather_jerkin 0 …`
    let mesh_of_item = |item: &str| items.lines().map(|line| line.split_whitespace()).find_map(|mut words| (words.next()? == format!("itm_{item}")).then(|| words.nth(3).map(str::to_ascii_lowercase))?);
    let mut wanted: HashMap<String, Option<Material>> = coats.iter().filter_map(|coat| mesh_of_item(coat.item.as_deref()?)).filter(|mesh| file.meshes.iter().all(|own| own.name != *mesh)).map(|mesh| (mesh, None)).collect();
    if !wanted.is_empty() {
        find_looks(&native.map(resources).unwrap_or_default().into_iter().chain(Own::of(dir).resources).collect::<Vec<_>>(), &mut wanted);
    }
    for coat in coats {
        let path = crate::extras::find(dir, &coat.picture)?;
        crate::extras::texture(&path, &out.join("Textures").join(format!("{}.dds", coat.name)), None)?;
        let own = coat.item.as_deref().and_then(mesh_of_item);
        let mut material = Material::new(&coat.name, 0, SHADER, &coat.name);
        if let Some(known) = own.as_ref().and_then(|mesh| wanted.get(mesh)) {
            match known {
                Some(look) => {
                    material = Material { name: coat.name.clone(), ..look.clone() };
                    material.pictures[0].clone_from(&coat.name);
                }
                None => lines.push(format!("warning: Warband's models were not found, so nobody knows how `{}` shines; build it where the game is", coat.item.as_deref().unwrap_or_default())),
            }
        }
        file.textures.push(format!("{}.dds", coat.name));
        file.materials.push(material);
    }
    Ok(())
}

/// How the wanted meshes look, from the files they are in.
fn find_looks(files: &[PathBuf], wanted: &mut HashMap<String, Option<Material>>) {
    let read = |path: &PathBuf| read_brf_names(&std::fs::read(path).ok()?).ok();
    let mut worn: HashMap<String, String> = HashMap::new();
    let mut looks: HashMap<String, Material> = HashMap::new();
    for names in files.iter().filter_map(read) {
        for (mesh, material) in names.meshes.iter().zip(names.worn) {
            let mesh = mesh.to_ascii_lowercase();
            if let Some(mesh) = [mesh.as_str(), mesh.trim_end_matches(".1")].into_iter().find(|mesh| wanted.contains_key(*mesh)) {
                worn.insert(mesh.to_owned(), material.to_ascii_lowercase());
            }
        }
        looks.extend(names.looks.into_iter().map(|look| (look.name.to_ascii_lowercase(), look)));
    }
    for (mesh, look) in wanted {
        *look = worn.get(mesh).and_then(|material| looks.get(material).cloned());
    }
}
