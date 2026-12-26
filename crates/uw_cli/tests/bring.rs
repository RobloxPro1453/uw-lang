//! Models, pictures and sounds of a mod's own, from its `assets` folder into the built mod, beside a game that is made
//! up here: its one resource file holds a mesh and what it wears. Runs where the game's atlas is.

use std::path::{Path, PathBuf};
use std::process::Command;

use uw_emit::brf_names::read_brf_names;
use uw_emit::brf_write::{Corner, Material, Mesh, Resource};

const ROCK: &str = "mtllib rock.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0.5\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl Stone\nf 1/1 2/2 3/3\nusemtl Moss\nf 1/1 3/3 4/4\n";

struct Mod {
    root: PathBuf,
    atlas: PathBuf,
}

impl Mod {
    fn new(name: &str) -> Option<Mod> {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|home| Path::new(&home).join(".uw/atlas.json"));
        let Some(atlas) = std::env::var_os("UW_ATLAS").map(PathBuf::from).into_iter().chain(home).find(|path| path.is_file()) else {
            eprintln!("skipped: no atlas of the game here, so nothing was tried");
            return None;
        };
        let root = std::env::temp_dir().join(format!("uw-bring-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("folder");
        let own = Mod { root, atlas };
        let (ok, text) = own.uw(&["new", "m"], false);
        assert!(ok, "{text}");
        let red = image::RgbaImage::from_pixel(4, 8, image::Rgba([200, 0, 0, 255]));
        std::fs::create_dir_all(own.root.join("m/assets/art")).expect("folder");
        for file in ["Moss Green.png", "red.png"] {
            red.save(own.root.join("m/assets/art").join(file)).expect("a picture");
        }
        let triangle = |name: &str, material: &str| Mesh {
            name: name.into(),
            material: material.into(),
            points: vec![[0.0; 3]; 3],
            corners: (0..3).map(|point| Corner { point, normal: [0.0, 0.0, 1.0], place: [0.0, 0.0] }).collect(),
            faces: vec![[0, 1, 2]],
        };
        let mut look = Material::new("jerkin_look", 7, "shader_of_the_game", "jerkin_picture");
        look.pictures[2] = "jerkin_bumps".into();
        let game = Resource { materials: vec![look], meshes: vec![triangle("ragged_leather_jerkin", "jerkin_look"), triangle("Game_Only", "jerkin_look")], ..Resource::default() };
        own.put("game/CommonRes/all.brf", &game.write());
        own.put("game/Sounds/game_only.ogg", b"OggS");
        own.put("game/Modules/Native/module.ini", b"scan_module_sounds = 0\nload_resource = all\n");
        Some(own)
    }

    fn put(&self, file: &str, bytes: &[u8]) {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, bytes).expect("write");
    }

    fn uw(&self, args: &[&str], game: bool) -> (bool, String) {
        let modules = if game { self.root.join("game/Modules") } else { PathBuf::new() };
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &self.atlas).env("UW_MODULES", modules).current_dir(&self.root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn built(&self, file: &str) -> Vec<u8> {
        let path = self.root.join("target/uw-build/m/staging/out").join(file);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }
}

impl Drop for Mod {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn an_obj_becomes_a_mesh() {
    let Some(own) = Mod::new("obj") else { return };
    own.put("m/assets/rocks/Big Rock.obj", ROCK.as_bytes());
    own.put("m/assets/rocks/rock.mtl", b"newmtl Stone\nKd 0.5 0.5 0.5\nnewmtl Moss\nmap_Kd C:\\art\\Moss Green.png\n");
    own.put("m/assets/calls/horn.ogg", b"OggS horn");
    own.put("m/assets/wind.ogg", b"OggS wind");
    own.put(
        "m/mine.uw",
        b"sceneProp BigRock;\nbegin\n  model := 'Big Rock.obj';\nend;\nitem RedJerkin like RaggedOutfit;\nbegin\n  meshes := ['ragged_leather_jerkin'];\n  texture := 'red.png';\nend;\nsound Horn;\nbegin\n  file := 'horn.ogg';\nend;\ntrack Wind;\nbegin\n  file := 'wind.ogg';\nend;\n",
    );
    let (ok, text) = own.uw(&["build", "m", "--no-install"], true);
    assert!(ok && !text.contains("warning: "), "{text}");
    let names = read_brf_names(&own.built("Resource/uw_models.brf")).expect("the game can read it");
    assert_eq!(names.meshes, ["big_rock", "big_rock.1"]);
    let coat = names.looks.last().expect("a material");
    assert_eq!((coat.flags, coat.shader.as_str()), (7, "shader_of_the_game"), "it looks as the game's own does");
    assert_eq!((coat.name.as_str(), coat.pictures[0].as_str(), coat.pictures[2].as_str()), ("own_red_on_red_jerkin", "own_red_on_red_jerkin", "jerkin_bumps"));
    for picture in names.looks.iter().map(|look| &look.pictures[0]) {
        assert!(own.built(&format!("Textures/{picture}.dds")).starts_with(b"DDS "));
    }
    assert_eq!(names.looks[1].pictures[0], "own_rocks_moss_green".replace("rocks", "art"));
    assert_eq!((own.built("Sounds/horn.ogg"), own.built("Music/wind.ogg")), (b"OggS horn".to_vec(), b"OggS wind".to_vec()));
    let of = |file: &str| String::from_utf8_lossy(&own.built(file)).into_owned();
    assert_eq!(of("module.ini"), "scan_module_sounds = 1\nload_resource = all\nload_mod_resource = uw_models\n");
    assert!(of("scene_props.txt").contains("spr_big_rock 0 0 big_rock bo_big_rock 0"));
    assert!(of("music.txt").contains("wind.ogg 268435456"), "the game looks for it in the mod's own folder");
}

#[test]
fn a_resource_file_is_loaded_as_it_is() {
    let Some(own) = Mod::new("brf") else { return };
    let mesh = Mesh { name: "Iron_Bird".into(), material: "none".into(), ..Mesh::default() };
    let bytes = Resource { meshes: vec![mesh], ..Resource::default() }.write();
    own.put("m/assets/birds.brf", &bytes);
    own.put("m/mine.uw", b"item Bird like Torch;\nbegin\n  model := 'iron_bird';\nend;\nitem Other like Torch;\nbegin\n  model := 'game_only';\nend;\n");
    let (ok, text) = own.uw(&["build", "m", "--no-install"], true);
    assert!(ok && !text.contains("warning: "), "{text}");
    assert_eq!(own.built("Resource/birds.brf"), bytes);
    assert!(String::from_utf8_lossy(&own.built("module.ini")).contains("load_mod_resource = birds\n"));
}

#[test]
fn a_mesh_nobody_brings_is_told() {
    let Some(own) = Mod::new("told") else { return };
    own.put("m/mine.uw", b"item Ghost like Torch;\nbegin\n  meshes := ['my_horn'];\nend;\nsound Call;\nbegin\n  file := 'call.ogg';\nend;\nitem Other like Torch;\nbegin\n  model := 'other.obj';\nend;\n");
    let (ok, text) = own.uw(&["check", "m"], true);
    let says = |said: &str| assert!(text.contains(said), "`{said}`\n{text}");
    assert!(!ok);
    says("mine.uw: line 3: there is no mesh called `my_horn`; put my_horn.obj or a .brf that has it into the project's `assets` folder");
    says("mine.uw: line 7: there is no sound file `call.ogg`");
    says("mine.uw: line 11: there is no model `other.obj`");
    // without the game it may be one of its own
    own.put("m/mine.uw", b"item Ghost like Torch;\nbegin\n  meshes := ['my_horn'];\nend;\n");
    let (ok, text) = own.uw(&["check", "m"], false);
    assert!(ok && text.contains("warning: ") && text.contains("line 3: there is no mesh called `my_horn`"), "{text}");
}

#[test]
fn a_broken_obj_is_told_by_line() {
    let Some(own) = Mod::new("broken") else { return };
    own.put("m/assets/horn.obj", b"v 0 0 0\nv 1 0 0\nf 1 2 9\n");
    own.put("m/assets/rock.obj", ROCK.as_bytes());
    own.put("m/assets/rock.mtl", b"newmtl Moss\nmap_Kd gone.png\n");
    own.put("m/assets/one/bird.obj", ROCK.replace("mtllib", "#").as_bytes());
    own.put("m/assets/two/Bird.obj", ROCK.replace("mtllib", "#").as_bytes());
    let (ok, text) = own.uw(&["check", "m"], false);
    assert!(!ok);
    for said in ["assets/horn.obj: line 3: there is no point 9", "its material `Moss` shows `gone.png`", "its mesh is called `bird`"] {
        assert!(text.contains(said), "`{said}`\n{text}");
    }
}
