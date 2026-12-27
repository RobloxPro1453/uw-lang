//! Reads a model as every 3D program saves it (`.obj`, with its colours in a `.mtl`).
//!
//! The numbers stay as they are in the file: 1 is one metre, and the axes are the game's (x to the right, y ahead, z up).
//! A program that saves another axis as "up" has to be told so when it saves.

use std::collections::HashMap;

use crate::brf_write::{Corner, Mesh};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    /// the `.mtl` files it names
    pub libraries: Vec<String>,
    /// one for each material it wears; `material` is the name the file has for it, empty when it has none
    pub parts: Vec<Mesh>,
}

/// What a material of a `.mtl` looks like.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    pub picture: Option<String>,
    pub colour: Option<[f32; 3]>,
}

fn numbers<const N: usize>(words: &[&str], what: &str) -> Result<[f32; N], String> {
    let mut out = [0.0; N];
    if words.len() < N {
        return Err(format!("{what} has {N} numbers, here are {}", words.len()));
    }
    for (to, word) in out.iter_mut().zip(words) {
        *to = word.parse().ok().filter(|n: &f32| n.is_finite()).ok_or_else(|| format!("`{word}` is no number"))?;
    }
    Ok(out)
}

/// `7` is the seventh, `-1` the last one so far.
fn at(word: &str, count: usize, what: &str) -> Result<usize, String> {
    let n: i64 = word.parse().map_err(|_| format!("`{word}` is no number of {what}"))?;
    let at = if n < 0 { count as i64 + n } else { n - 1 };
    usize::try_from(at).ok().filter(|at| *at < count).ok_or_else(|| format!("there is no {what} {n}: the file has {count} up to here"))
}

fn normal([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let from = |p: [f32; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let (u, v) = (from(b), from(c));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let long = n.iter().map(|x| x * x).sum::<f32>().sqrt();
    if long > 0.0 { n.map(|x| x / long) } else { [0.0, 0.0, 1.0] }
}

/// One part as it is put together, and which of its points and corners are there already.
#[derive(Default)]
struct Part {
    mesh: Mesh,
    points: HashMap<usize, u32>,
    corners: HashMap<(u32, [u32; 5]), u32>,
}

impl Part {
    fn corner(&mut self, point: usize, points: &[[f32; 3]], normal: [f32; 3], place: [f32; 2]) -> u32 {
        let mesh = &mut self.mesh;
        let point = *self.points.entry(point).or_insert_with(|| {
            mesh.points.push(points[point]);
            mesh.points.len() as u32 - 1
        });
        let [x, y, z] = normal.map(f32::to_bits);
        let [u, v] = place.map(f32::to_bits);
        *self.corners.entry((point, [x, y, z, u, v])).or_insert_with(|| {
            mesh.corners.push(Corner { point, normal, place });
            mesh.corners.len() as u32 - 1
        })
    }
}

/// The lines of a file, those that end in `\` with the next one, each with its number.
fn lines(text: &str) -> impl Iterator<Item = (usize, String)> + '_ {
    let mut all = text.lines().enumerate();
    std::iter::from_fn(move || {
        let (n, line) = all.next()?;
        let mut line = line.to_owned();
        while line.trim_end().ends_with('\\') {
            line.truncate(line.trim_end().len() - 1);
            line.push(' ');
            line.push_str(all.next()?.1);
        }
        Some((n + 1, line))
    })
}

/// The model, or its first mistake with the line it is on.
pub fn read(text: &str) -> Result<Model, (usize, String)> {
    let (mut points, mut places, mut normals) = (Vec::new(), Vec::new(), Vec::new());
    let mut model = Model::default();
    let mut parts: Vec<Part> = Vec::new();
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut material = String::new();
    let mut last = 1;
    for (n, line) in lines(text) {
        last = n;
        let line = line.split('#').next().unwrap_or_default();
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((first, rest)) = words.split_first() else { continue };
        let told = |message: String| (n, message);
        match *first {
            "v" => points.push(numbers::<3>(rest, "a point").map_err(told)?),
            "vt" => {
                let u = numbers::<1>(rest, "a place in the picture").map_err(told)?[0];
                let v = rest.get(1).map_or(Ok([0.0]), |word| numbers::<1>(&[word], "")).map_err(told)?[0];
                places.push([u, v]);
            }
            "vn" => normals.push(numbers::<3>(rest, "a direction").map_err(told)?),
            "mtllib" => model.libraries.push(line.trim().trim_start_matches("mtllib").trim().to_owned()),
            "usemtl" => material = rest.join(" "),
            "f" => {
                if rest.len() < 3 {
                    return Err(told(format!("a face has three corners or more, here are {}", rest.len())));
                }
                let mut corners = Vec::new();
                for word in rest {
                    let mut said = word.split('/');
                    let mut next = |count: usize, what: &str| said.next().filter(|word| !word.is_empty()).map(|word| at(word, count, what)).transpose();
                    let point = next(points.len(), "point").map_err(told)?.ok_or_else(|| told(format!("`{word}` names no point")))?;
                    let place = next(places.len(), "place in the picture").map_err(told)?;
                    corners.push((point, place, next(normals.len(), "direction").map_err(told)?));
                }
                let part = *names.entry(material.clone()).or_insert_with(|| {
                    parts.push(Part { mesh: Mesh { material: material.clone(), ..Mesh::default() }, ..Part::default() });
                    parts.len() - 1
                });
                let part = &mut parts[part];
                let flat = normal([points[corners[0].0], points[corners[1].0], points[corners[2].0]]);
                let corners: Vec<u32> = corners
                    .into_iter()
                    .map(|(point, place, turned)| part.corner(point, &points, turned.map_or(flat, |n| normals[n]), place.map_or([0.0, 0.0], |n| places[n])))
                    .collect();
                part.mesh.faces.extend(corners.windows(2).skip(1).map(|two| [corners[0], two[0], two[1]]));
            }
            // names of its parts, smoothing, lines and curves: nothing the game shows
            _ => {}
        }
    }
    if parts.is_empty() {
        return Err((last, "there is no face in this model".to_owned()));
    }
    model.parts = parts.into_iter().map(|part| part.mesh).collect();
    Ok(model)
}

/// How many words an option of a picture's line takes with it.
fn taken(option: &str, rest: &[&str]) -> usize {
    let most = match option {
        "-o" | "-s" | "-t" => return 1 + rest.iter().skip(1).take(3).take_while(|word| word.parse::<f32>().is_ok()).count(),
        "-mm" => 2,
        _ => 1,
    };
    most + 1
}

/// The materials of a `.mtl`.
pub fn looks(text: &str) -> HashMap<String, Look> {
    let mut out = HashMap::new();
    let mut name = None;
    for (_, line) in lines(text) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((first, mut rest)) = words.split_first() else { continue };
        if *first == "newmtl" {
            let said = rest.join(" ");
            out.insert(said.clone(), Look::default());
            name = Some(said);
        }
        let Some(look) = name.as_ref().and_then(|name| out.get_mut(name)) else { continue };
        match *first {
            "Kd" => look.colour = numbers::<3>(rest, "").ok(),
            "map_Kd" => {
                while let Some(option) = rest.first().filter(|word| word.starts_with('-') && word.len() > 1) {
                    rest = &rest[taken(option, rest).min(rest.len())..];
                }
                look.picture = Some(rest.join(" ")).filter(|file| !file.is_empty());
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brf_write::{Body, Material, Resource};

    const CUBE: &str = "# a box\nmtllib box.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvn 0 0 -1\nusemtl Wood\nf 1/1/1 2/2/1 3/3/1 4/4/1\nusemtl Old Iron\nf -5 -4 -1\n";

    #[test]
    fn a_model_is_read_part_by_part() {
        let model = read(CUBE).unwrap();
        assert_eq!(model.libraries, ["box.mtl"]);
        let of = |n: usize| (model.parts[n].material.as_str(), model.parts[n].points.len(), model.parts[n].corners.len(), model.parts[n].faces.clone());
        assert_eq!(of(0), ("Wood", 4, 4, vec![[0, 1, 2], [0, 2, 3]]));
        assert_eq!(of(1), ("Old Iron", 3, 3, vec![[0, 1, 2]]));
        assert_eq!(model.parts[0].corners[2], Corner { point: 2, normal: [0.0, 0.0, -1.0], place: [1.0, 1.0] });
        assert_eq!(model.parts[1].corners[0].normal, [0.0, -1.0, 0.0], "a face without a direction looks straight away from itself");
    }

    #[test]
    fn a_mistake_has_its_line() {
        for (text, line, said) in [
            ("v 0 0 0\nv 1 0\n", 2, "3 numbers, here are 2"),
            ("v 0 0 zero\n", 1, "`zero` is no number"),
            ("v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 9\n", 4, "no point 9: the file has 3"),
            ("v 0 0 0\nv 1 0 0\nf 1 2\n", 3, "three corners"),
            ("v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1/1 2/1 3/1\n", 4, "place in the picture"),
            ("v 0 0 0\n", 1, "no face"),
            ("", 1, "no face"),
            ("v 0 0 0\nf 1 1 0\n", 2, "no point 0"),
        ] {
            let (at, message) = read(text).unwrap_err();
            assert_eq!(at, line, "{message}");
            assert!(message.contains(said), "{message}");
        }
    }

    #[test]
    fn a_material_has_a_picture_or_a_colour() {
        let looks = looks("newmtl Wood\nKd 0.8 0.8 0.8\nmap_Kd -s 1 1 1 -clamp on art/My Wood.png\nnewmtl Old Iron\nKd 0.1 0.2 0.3\n");
        assert_eq!(looks["Wood"].picture.as_deref(), Some("art/My Wood.png"));
        assert_eq!(looks["Old Iron"], Look { picture: None, colour: Some([0.1, 0.2, 0.3]) });
    }

    #[test]
    fn what_is_written_is_read_back() {
        let model = read(CUBE).unwrap();
        let mut meshes = model.parts.clone();
        for (n, mesh) in meshes.iter_mut().enumerate() {
            mesh.name = format!("box.{n}");
        }
        let body = Body { name: "bo_box".into(), points: meshes[0].points.clone(), faces: vec![[0, 1, 2], [0, 2, 3]] };
        let resource = Resource { textures: vec!["wood.dds".into()], materials: vec![Material::new("wood", 0, "simple_shader", "wood")], meshes, bodies: vec![body] };
        let names = crate::brf_names::read_brf_names(&resource.write()).unwrap();
        assert_eq!((names.meshes, names.materials), (vec!["box.0".to_owned(), "box.1".to_owned()], vec!["wood".to_owned()]));
    }
}
