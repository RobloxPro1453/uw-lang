//! Ships what a Pascal project says beside its records (`uw_decomp::project::extras`): its pictures as textures,
//! materials and flat meshes, and the `game` card as the engine's own pictures and `module.ini`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use image::{imageops::FilterType, RgbaImage};
use uw_decomp::project::extras::{Extras, Picture, Shape};
use uw_decomp::project::source::Sources;

/// The resource file our pictures are in.
const RESOURCE: &str = "uw_pictures";
/// The settings the engine knows.
const SETTINGS: &str = include_str!("../../../kit-meta/settings.txt");
/// The pictures the engine itself asks for by name: what the `game` card calls them, the textures, their size.
const ENGINE: [(&str, &[&str], (u32, u32)); 2] =
    [("main_menu", &["main_menu_nord"], (2048, 1024)), ("loading_screen", &["loadscreen", "loadscreen2"], (1024, 1024))];
/// The launcher's picture is a file of the module.
const LAUNCHER: (&str, &str, (u32, u32)) = ("launcher", "main.bmp", (340, 275));
const LARGEST: u32 = 2048;

fn settings() -> impl Iterator<Item = &'static str> {
    SETTINGS.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn is_picture_setting(name: &str) -> bool {
    name == LAUNCHER.0 || ENGINE.iter().any(|(own, ..)| *own == name)
}

/// Where a picture the project names is.
fn find(dir: &Path, file: &str) -> Result<PathBuf, String> {
    let known = [dir.join(file), dir.join("assets").join(file)].into_iter().find(|path| path.is_file());
    known.ok_or_else(|| format!("there is no picture `{file}` in the project's folder or in its `assets` folder"))
}

/// What is wrong with the pictures and settings of a project, each with its file and line.
pub fn problems(dir: &Path, extras: &Extras) -> Vec<String> {
    let mut out = Vec::new();
    let mut names: HashMap<String, &str> = HashMap::new();
    for (picture, (file, line)) in &extras.pictures {
        if let Err(message) = find(dir, &picture.file) {
            out.push(format!("{}: line {line}: {message}", file.display()));
        }
        if let Some(other) = names.insert(picture.name(), &picture.file).filter(|other| *other != picture.file) {
            out.push(format!("{}: line {line}: `{other}` and `{}` are too alike for the game: rename one", file.display(), picture.file));
        }
    }
    for one in &extras.settings {
        let at = format!("{}: line {}", one.file.display(), one.line);
        if is_picture_setting(&one.name) {
            if let Err(message) = find(dir, &one.value) {
                out.push(format!("{at}: {message}"));
            }
        } else if !settings().any(|known| known == one.name) {
            let known = settings().chain(ENGINE.iter().map(|(name, ..)| *name)).chain([LAUNCHER.0]);
            let near = known.map(|name| (distance(name, &one.name), name)).min().filter(|(far, _)| *far <= 3);
            let near = near.map(|(_, name)| format!("; did you mean `{}`?", uw_core::pascal::camel(name, false))).unwrap_or_default();
            out.push(format!("{at}: the game has no setting `{}`{near}", uw_core::pascal::camel(&one.name, false)));
        }
    }
    out
}

/// How many letters apart two names are.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut left = i + 1;
        let mut corner = i;
        for (j, y) in b.bytes().enumerate() {
            let best = (row[j + 1] + 1).min(left + 1).min(corner + usize::from(x != y));
            corner = row[j + 1];
            row[j] = left;
            left = best;
        }
        row[b.len()] = left;
    }
    row[b.len()]
}

/// The pictures and settings of the project in `dir`; only the files that can hold any are read.
fn read(dir: &Path) -> Result<Extras, String> {
    if !uw_decomp::project::source::is_pascal(dir) {
        return Ok(Extras::default());
    }
    let mut files = Vec::new();
    crate::readable::uw_files(dir, &mut files)?;
    files.retain(|file| {
        let text = std::fs::read_to_string(file).unwrap_or_default().to_ascii_lowercase();
        [".png", ".jpg", ".jpeg", ".bmp", ".tga", ".dds"].iter().any(|end| text.contains(&format!("{end}'")) || text.contains(&format!("{end}\"")))
            || text.lines().any(|line| line.trim_end().trim_end_matches([';', ' ']) == "game")
    });
    Ok(Sources::open(dir, &files, None).extras.clone())
}

/// What the project in this folder was last kept with ([`crate::kept`]), when it was taken from there.
static KEPT: std::sync::Mutex<Option<(PathBuf, Extras)>> = std::sync::Mutex::new(None);

pub fn remember(kept: Option<(PathBuf, Extras)>) {
    *KEPT.lock().unwrap_or_else(|last| last.into_inner()) = kept;
}

/// [`read`], from what the build has just checked when nothing else was read since.
pub fn checked(dir: &Path) -> Result<Extras, String> {
    if let Some((_, extras)) = KEPT.lock().unwrap_or_else(|last| last.into_inner()).as_ref().filter(|(of, _)| of == dir) {
        return Ok(extras.clone());
    }
    let mut files = Vec::new();
    crate::readable::uw_files(dir, &mut files)?;
    Sources::last(dir, &files).map_or_else(|| read(dir), |sources| Ok(sources.extras.clone()))
}

/// Writes the project's pictures and settings into the built module `out`. `native`: the game's own module.
pub fn ship(dir: &Path, out: &Path, native: Option<&Path>) -> Result<Vec<String>, String> {
    let extras = checked(dir)?;
    let mut lines = Vec::new();
    let textures = out.join("Textures");
    let mut meshes = Vec::new();
    for picture in extras.pictures.keys() {
        let path = find(dir, &picture.file)?;
        let (width, height) = texture(&path, &textures.join(format!("{}.dds", picture.name())), None)?;
        meshes.push((picture, f64::from(height) / f64::from(width)));
    }
    let mut given: Vec<(&str, &str)> = Vec::new();
    for one in &extras.settings {
        if let Some((_, names, size)) = ENGINE.iter().find(|(name, ..)| *name == one.name) {
            for name in *names {
                texture(&find(dir, &one.value)?, &textures.join(format!("{name}.dds")), Some(*size))?;
            }
        } else if one.name == LAUNCHER.0 {
            let path = find(dir, &one.value)?;
            let small = open(&path)?.resize_exact(LAUNCHER.2 .0, LAUNCHER.2 .1, FilterType::Lanczos3).to_rgb8();
            small.save(out.join(LAUNCHER.1)).map_err(|e| format!("{}: {e}", path.display()))?;
        } else {
            given.push((&one.name, &one.value));
        }
    }
    let replaced = own_textures(dir, &textures, native)?;
    let engine = extras.settings.iter().filter(|one| is_picture_setting(&one.name)).count();
    if meshes.len() + engine + replaced > 0 {
        lines.push(format!("pictures  {} of the project's own, {} in place of the game's", meshes.len(), engine + replaced));
    }
    if !meshes.is_empty() {
        let path = out.join("Resource").join(format!("{RESOURCE}.brf"));
        write(&path, &resource(&meshes))?;
    }
    let Some(ini) = crate::base::own_ini(dir).or_else(|| native.map(|native| native.join("module.ini"))).filter(|path| path.is_file()) else {
        if !(meshes.is_empty() && given.is_empty()) {
            lines.push("warning: Warband was not found, so `module.ini` was not written: pictures and settings need it".into());
        }
        return Ok(lines);
    };
    let before = std::fs::read(&ini).map_err(|e| format!("{}: {e}", ini.display()))?;
    let (after, changed) = module_ini(&before, &given, !meshes.is_empty());
    if after != before || crate::base::own_ini(dir).is_some() {
        write(&out.join("module.ini"), &after)?;
    }
    if !changed.is_empty() {
        lines.push(format!("settings  {}", changed.join(", ")));
    }
    Ok(lines)
}

/// Gives each new scene in `copies` the layout of the one it was made after.
pub fn scenes(copies: &std::collections::BTreeMap<String, String>, dir: &Path, out: &Path, native: Option<&Path>) -> Result<Vec<String>, String> {
    let folders: Vec<PathBuf> = [dir.join("assets/SceneObj")].into_iter().chain(native.map(|native| native.join("SceneObj"))).collect();
    let mut lines = Vec::new();
    let mut done = 0;
    for (scene, source) in copies {
        let layout = |name: &str| folders.iter().map(|folder| folder.join(format!("scn_{name}.sco"))).find(|path| path.is_file());
        // the modder's own layout is copied with the project's files
        if layout(scene).is_some() {
            continue;
        }
        if let Some(path) = layout(source) {
            write(&out.join("SceneObj").join(format!("scn_{scene}.sco")), &std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)?;
            done += 1;
        }
    }
    if done > 0 {
        lines.push(format!("scenes    {done} new, laid out like the game's; your own goes to `assets/SceneObj/scn_<name>.sco`"));
    } else if !copies.is_empty() && native.is_none() {
        lines.push("warning: Warband was not found, so the new scenes have no layout yet".into());
    }
    Ok(lines)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let told = |e: std::io::Error| format!("{}: {e}", path.display());
    path.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(told)?;
    std::fs::write(path, bytes).map_err(told)
}

/// `assets/Textures/<name>.png` takes the place of the game's texture of that name.
fn own_textures(dir: &Path, textures: &Path, native: Option<&Path>) -> Result<usize, String> {
    let Some(from) = ["Textures", "textures"].map(|name| dir.join("assets").join(name)).into_iter().find(|path| path.is_dir()) else { return Ok(0) };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&from).map_err(|e| format!("{}: {e}", from.display()))?.flatten().map(|entry| entry.path()).collect();
    files.sort();
    let mut done = 0;
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !path.is_file() || !uw_decomp::project::extras::is_picture(&name) {
            continue;
        }
        let file = path.with_extension("dds").file_name().unwrap_or_default().to_owned();
        let known = native.into_iter().flat_map(|native| [native.join("Textures"), native.join("../../Textures")]).find_map(|folder| size_of(&folder.join(&file)));
        texture(&path, &textures.join(&file), known)?;
        done += 1;
    }
    Ok(done)
}

/// The size a DDS file says it has.
fn size_of(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 20];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    (&head[..4] == b"DDS ").then(|| (number(16), number(12)))
}

fn open(path: &Path) -> Result<image::DynamicImage, String> {
    let told = |e: String| format!("{}: this picture cannot be read: {e}", path.display());
    image::ImageReader::open(path).and_then(|reader| reader.with_guessed_format()).map_err(|e| told(e.to_string()))?.decode().map_err(|e| told(e.to_string()))
}

/// Writes the picture `from` as the texture `to`, and says how large the picture itself is.
fn texture(from: &Path, to: &Path, size: Option<(u32, u32)>) -> Result<(u32, u32), String> {
    if from.extension().is_some_and(|end| end.eq_ignore_ascii_case("dds")) {
        let bytes = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
        let known = size_of(from).ok_or_else(|| format!("{}: this is not a DDS picture", from.display()))?;
        write(to, &bytes)?;
        return Ok(known);
    }
    let picture = open(from)?;
    let own = (picture.width().max(1), picture.height().max(1));
    // the engine wants powers of two; the mesh gives the picture its own shape back
    let fit = |side: u32| side.next_power_of_two().clamp(4, LARGEST);
    let (width, height) = size.unwrap_or((fit(own.0), fit(own.1)));
    write(to, &dds(&picture.resize_exact(width, height, FilterType::Lanczos3).to_rgba8()))?;
    Ok(own)
}

/// An uncompressed DDS file with its smaller copies.
fn dds(picture: &RgbaImage) -> Vec<u8> {
    let (width, height) = picture.dimensions();
    let levels = 32 - width.max(height).leading_zeros();
    let mut head = [0u32; 31];
    // size; caps, height, width, pitch, pixel format, count of copies
    head[..7].copy_from_slice(&[124, 0x2_100F, height, width, width * 4, 0, levels]);
    // pixel format: size, RGB with alpha, 32 bits and where each colour is
    head[18..26].copy_from_slice(&[32, 0x41, 0, 32, 0x00FF_0000, 0xFF00, 0xFF, 0xFF00_0000]);
    head[26] = 0x40_1008;
    let mut out = b"DDS ".to_vec();
    out.extend(head.iter().flat_map(|number| number.to_le_bytes()));
    let mut level = picture.clone();
    for n in 0..levels {
        if n > 0 {
            level = image::imageops::resize(&level, (width >> n).max(1), (height >> n).max(1), FilterType::Triangle);
        }
        out.extend(level.pixels().flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]]));
    }
    out
}

/// Left, bottom, right and top of a picture on the screen, as Native places its own (`pic_camp`,
/// `pic_arms_swadian`, `flag_project_sw`): inside that place, in its own shape. `high`: height for each width.
fn place(shape: Shape, high: f64) -> [f64; 4] {
    let within: [f64; 4] = match shape {
        Shape::Free => return [0.0, 0.0, 1.0, high],
        Shape::Menu => [0.367, 0.184, 1.0, 0.671],
        Shape::Arms => [-0.283, -0.182, 0.295, 0.232],
        Shape::Flag => [-0.06, 0.0, 0.06, 0.161],
    };
    let (width, height) = (within[2] - within[0], within[3] - within[1]);
    let wide = width.min(height / high);
    let (left, bottom) = (within[0] + (width - wide) / 2.0, within[1] + (height - wide * high) / 2.0);
    [left, bottom, left + wide, bottom + wide * high]
}

/// The resource file (BRF) with a texture, a material and a flat mesh for each picture.
fn resource(pictures: &[(&Picture, f64)]) -> Vec<u8> {
    let mut out = Vec::new();
    let number = |out: &mut Vec<u8>, n: u32| out.extend(n.to_le_bytes());
    let float = |out: &mut Vec<u8>, n: f64| out.extend((n as f32).to_le_bytes());
    let text = |out: &mut Vec<u8>, text: &str| {
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(text.as_bytes());
    };
    let count = pictures.len() as u32;
    text(&mut out, "rfver ");
    number(&mut out, 1);
    text(&mut out, "texture");
    number(&mut out, count);
    for (picture, _) in pictures {
        text(&mut out, &format!("{}.dds", picture.name()));
        number(&mut out, 0);
    }
    text(&mut out, "material");
    number(&mut out, count);
    for (picture, _) in pictures {
        // as Native's own flat pictures with see-through parts (`mp_flag_project`)
        text(&mut out, &picture.name());
        number(&mut out, 0x101);
        for name in ["tex_mul_color_mul_factor_alpha", &picture.name(), "none", "none", "none", "none"] {
            text(&mut out, name);
        }
        [1.0, 0.0, 0.0, 0.0].into_iter().for_each(|n| float(&mut out, n));
    }
    text(&mut out, "mesh");
    number(&mut out, count);
    for (picture, high) in pictures {
        let [left, bottom, right, top] = place(picture.shape, *high);
        text(&mut out, &picture.name());
        number(&mut out, 0x2_0000);
        text(&mut out, &picture.name());
        let corners = [(left, bottom, 0.0, 0.0), (right, bottom, 1.0, 0.0), (right, top, 1.0, 1.0), (left, top, 0.0, 1.0)];
        number(&mut out, 4);
        for (x, y, ..) in corners {
            [x, y, 0.0].into_iter().for_each(|n| float(&mut out, n));
        }
        // no bones, no moving copies
        number(&mut out, 0);
        number(&mut out, 0);
        number(&mut out, 4);
        for (n, (_, _, u, v)) in corners.into_iter().enumerate() {
            number(&mut out, n as u32);
            number(&mut out, 0xFFFF_FFFF);
            [0.0, 0.0, 1.0, u, v].into_iter().for_each(|n| float(&mut out, n));
        }
        number(&mut out, 2);
        [0, 1, 2, 2, 3, 0].into_iter().for_each(|n| number(&mut out, n));
    }
    text(&mut out, "end");
    out
}

/// A line of `module.ini` that sets something: its name and value.
fn setting(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once('=')?;
    let value = value.split('#').next().unwrap_or(value);
    Some((name.trim(), value.trim())).filter(|(name, _)| !name.is_empty() && !name.starts_with('#') && !name.starts_with("load_"))
}

/// Native's `module.ini` with the settings `given`, and what of it is new.
fn module_ini(before: &[u8], given: &[(&str, &str)], pictures: bool) -> (Vec<u8>, Vec<String>) {
    // the file's bytes stay as they are, whatever they are written in
    let text: String = before.iter().map(|byte| char::from(*byte)).collect();
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split(end).map(str::to_owned).collect();
    let mut changed = Vec::new();
    for (name, value) in given {
        let at = lines.iter().rposition(|line| setting(line).is_some_and(|(known, _)| known == *name));
        let said = format!("{name} = {value}");
        match at {
            Some(at) if setting(&lines[at]).is_some_and(|(_, known)| known == *value) => continue,
            Some(at) => lines[at] = said.clone(),
            None => {
                let first = lines.iter().position(|line| line.trim_start().starts_with("load_")).unwrap_or(lines.len());
                lines.insert(first, said.clone());
            }
        }
        changed.push(said);
    }
    if pictures {
        let last = lines.iter().rposition(|line| line.trim_start().starts_with("load_")).map_or(lines.len(), |at| at + 1);
        lines.insert(last, format!("load_mod_resource = {RESOURCE}"));
    }
    (lines.join(end).chars().flat_map(|c| u8::try_from(u32::from(c)).map_or_else(|_| c.to_string().into_bytes(), |byte| vec![byte])).collect(), changed)
}

/// The `game` card of a new project: every setting of the game's own `module.ini`, with its notes.
pub fn game_card(ini: &[u8]) -> Result<String, String> {
    let text = String::from_utf8_lossy(ini);
    let mut plain = String::from(
        "// The game itself. Your own pictures:\n//   mainMenu := 'my_picture.png';        behind the main menu\n//   loadingScreen := 'my_picture.png';\n//   launcher := 'my_picture.png';        the small window that starts the game\n\ngame {\n",
    );
    let mut seen = std::collections::HashSet::new();
    for line in text.lines().map(str::trim) {
        let Some((name, value)) = setting(line).filter(|(name, _)| settings().any(|known| known == *name) && seen.insert(name.to_string())) else { continue };
        if let Some((_, note)) = line.split_once('#').filter(|(_, note)| !note.trim().is_empty()) {
            plain.push_str(&format!("    // {}\n", note.trim_start_matches('#').trim()));
        }
        let number = value.parse::<f64>().is_ok();
        plain.push_str(&if number { format!("    {name} {value}\n") } else { format!("    {name} \"{value}\"\n") });
    }
    plain.push_str("}\n");
    uw_core::pascal::write(&plain, &Default::default()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_a_texture_the_reader_knows() {
        let mut picture = RgbaImage::new(8, 4);
        picture.put_pixel(0, 0, image::Rgba([1, 2, 3, 4]));
        let bytes = dds(&picture);
        assert_eq!(&bytes[..4], b"DDS ");
        assert_eq!(&bytes[128..132], [3, 2, 1, 4]);
        // 8x4, 4x2, 2x1, 1x1
        assert_eq!(bytes.len(), 128 + 4 * (32 + 8 + 2 + 1));
    }

    #[test]
    fn the_resource_file_is_one_the_reader_reads() {
        let picture = Picture { file: "a.png".into(), shape: Shape::Arms };
        let bytes = resource(&[(&picture, 0.5)]);
        let names = uw_emit::brf_names::read_brf_names(&bytes).unwrap();
        assert!(uw_emit::brf_names::render_mesh_ids(&names).contains("own_a_arms"));
    }

    #[test]
    fn a_picture_keeps_its_shape_inside_its_place() {
        for (shape, high) in [(Shape::Menu, 0.5), (Shape::Menu, 3.0), (Shape::Arms, 1.0), (Shape::Flag, 0.1)] {
            let [left, bottom, right, top] = place(shape, high);
            assert!(((top - bottom) / (right - left) - high).abs() < 1e-9);
        }
        assert_eq!(place(Shape::Free, 0.75), [0.0, 0.0, 1.0, 0.75]);
    }

    #[test]
    fn a_projects_pictures_and_settings_are_shipped() {
        let root = std::env::temp_dir().join(format!("uw_extras_{}", std::process::id()));
        let (dir, out, native) = (root.join("mod"), root.join("out"), root.join("Native"));
        for folder in [&dir.join("assets/Textures"), &out, &native] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(dir.join("uw.toml"), "native_text = 4\n").unwrap();
        std::fs::write(native.join("module.ini"), "seeing_range = 6.5\nload_resource = a\n").unwrap();
        std::fs::write(dir.join("game.uw"), "game;\nbegin\n  mainMenu := 'Back.png';\n  launcher := 'Back.png';\n  seeingRange := 7;\nend;\n").unwrap();
        std::fs::write(dir.join("a.uw"), "procedure Show;\nbegin\n  game.backgroundMesh := 'Back.png';\nend;\n").unwrap();
        let picture = RgbaImage::from_pixel(30, 20, image::Rgba([9, 8, 7, 255]));
        picture.save(dir.join("assets/Back.png")).unwrap();
        picture.save(dir.join("assets/Textures/pic_camp.png")).unwrap();

        let extras = read(&dir).unwrap();
        assert_eq!(problems(&dir, &extras), Vec::<String>::new());
        let lines = ship(&dir, &out, Some(&native)).unwrap();
        assert_eq!(lines, ["pictures  1 of the project's own, 3 in place of the game's", "settings  seeing_range = 7"]);
        assert_eq!(size_of(&out.join("Textures/main_menu_nord.dds")), Some((2048, 1024)));
        assert_eq!(size_of(&out.join("Textures/own_back_menu.dds")), Some((32, 32)));
        assert!(out.join("Textures/pic_camp.dds").is_file() && out.join("main.bmp").is_file() && out.join("Resource/uw_pictures.brf").is_file());
        let ini = std::fs::read_to_string(out.join("module.ini")).unwrap();
        assert_eq!(ini, "seeing_range = 7\nload_resource = a\nload_mod_resource = uw_pictures\n");

        // the same, whether the files are read again or what was read last is taken
        let mut files = Vec::new();
        crate::readable::uw_files(&dir, &mut files).unwrap();
        let shipped = |out: &Path| ["Textures/main_menu_nord.dds", "Textures/own_back_menu.dds", "Textures/pic_camp.dds", "main.bmp", "Resource/uw_pictures.brf", "module.ini"].map(|file| std::fs::read(out.join(file)).unwrap());
        for again in [true, false] {
            Sources::open(&dir, if again { &files[..1] } else { &files }, None);
            assert!(!again || Sources::last(&dir, &files).is_none());
            let other = root.join(format!("out_{again}"));
            std::fs::create_dir_all(&other).unwrap();
            assert_eq!(ship(&dir, &other, Some(&native)).unwrap(), lines);
            assert!(shipped(&other) == shipped(&out), "{again}");
        }

        std::fs::write(dir.join("game.uw"), "game;\nbegin\n  mainMenu := 'gone.png';\n  seeingRnge := 7;\nend;\n").unwrap();
        let wrong = problems(&dir, &read(&dir).unwrap()).join("\n");
        assert!(wrong.contains("line 3: there is no picture `gone.png`") && wrong.contains("line 4: the game has no setting `seeingRnge`; did you mean `seeingRange`?"), "{wrong}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_new_projects_card_reads_back() {
        let card = game_card(b"module_name = Calradia\nseeing_range    = 6.5 # how far\nmap_min_x = -180\nload_resource = a\n").unwrap();
        assert!(card.contains("  moduleName := 'Calradia';\n  // how far\n  seeingRange := 6.5;\n  mapMinX := -180;\nend;"), "{card}");
    }

    #[test]
    fn settings_change_only_their_own_lines() {
        let ini = b"a_b = 1 # what\r\nseeing_range    = 6.5\r\n\xe9\r\nload_resource = test\r\nscan = 1\r\n";
        let (same, none) = module_ini(ini, &[("seeing_range", "6.5")], false);
        assert_eq!((same.as_slice(), none.len()), (ini.as_slice(), 0));
        let (new, changed) = module_ini(ini, &[("seeing_range", "9"), ("starting_year", "1300")], true);
        assert_eq!(new, b"a_b = 1 # what\r\nseeing_range = 9\r\n\xe9\r\nstarting_year = 1300\r\nload_resource = test\r\nload_mod_resource = uw_pictures\r\nscan = 1\r\n");
        assert_eq!(changed, ["seeing_range = 9", "starting_year = 1300"]);
    }
}
