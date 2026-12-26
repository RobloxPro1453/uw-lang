//! Writes `.brf` files: the pictures and the models a project brings itself. The format is in `docs/bilgi/brf-formati.md`;
//! [`crate::brf_names`] reads it back.

/// How a mesh of Warband's own format is marked: a corner has one place in the picture.
const WARBAND: u32 = 0x2_0000;

/// One `.brf`: a material shows a texture, a mesh wears a material.
#[derive(Debug, Clone, Default)]
pub struct Resource {
    /// file names, `horn.dds`
    pub textures: Vec<String>,
    pub materials: Vec<Material>,
    pub meshes: Vec<Mesh>,
    /// what is solid of a thing in a scene
    pub bodies: Vec<Body>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    pub flags: u32,
    pub shader: String,
    /// its picture, a second one, bumps, what it mirrors, what shines
    pub pictures: [String; 5],
    /// how much it shines, and in which colour
    pub shine: [f32; 4],
}

impl Material {
    pub fn new(name: &str, flags: u32, shader: &str, picture: &str) -> Material {
        let none = || "none".to_owned();
        Material { name: name.to_owned(), flags, shader: shader.to_owned(), pictures: [picture.to_owned(), none(), none(), none(), none()], shine: [1.0, 0.0, 0.0, 0.0] }
    }
}

/// A corner of a mesh: which point it is at, which way it looks, and its place in the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub point: u32,
    pub normal: [f32; 3],
    pub place: [f32; 2],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub material: String,
    pub points: Vec<[f32; 3]>,
    pub corners: Vec<Corner>,
    /// three corners each
    pub faces: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Body {
    pub name: String,
    pub points: Vec<[f32; 3]>,
    pub faces: Vec<[u32; 3]>,
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn number(&mut self, n: u32) {
        self.0.extend(n.to_le_bytes());
    }

    fn floats(&mut self, all: &[f32]) {
        all.iter().for_each(|n| self.0.extend(n.to_le_bytes()));
    }

    fn text(&mut self, text: &str) {
        self.number(text.len() as u32);
        self.0.extend(text.as_bytes());
    }

    fn points(&mut self, points: &[[f32; 3]]) {
        self.number(points.len() as u32);
        points.iter().for_each(|point| self.floats(point));
    }

    /// The head of a part; `false` when nothing is in it.
    fn part(&mut self, name: &str, count: usize) -> bool {
        if count > 0 {
            self.text(name);
            self.number(count as u32);
        }
        count > 0
    }
}

impl Resource {
    pub fn write(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.text("rfver ");
        out.number(1);
        out.part("texture", self.textures.len());
        for name in &self.textures {
            out.text(name);
            out.number(0);
        }
        out.part("material", self.materials.len());
        for one in &self.materials {
            out.text(&one.name);
            out.number(one.flags);
            out.text(&one.shader);
            one.pictures.iter().for_each(|name| out.text(name));
            out.floats(&one.shine);
        }
        out.part("mesh", self.meshes.len());
        for mesh in &self.meshes {
            out.text(&mesh.name);
            out.number(WARBAND);
            out.text(&mesh.material);
            out.points(&mesh.points);
            // no bones, no moving copies
            out.number(0);
            out.number(0);
            out.number(mesh.corners.len() as u32);
            for corner in &mesh.corners {
                out.number(corner.point);
                out.number(0xFFFF_FFFF);
                out.floats(&corner.normal);
                out.floats(&corner.place);
            }
            out.number(mesh.faces.len() as u32);
            mesh.faces.iter().flatten().for_each(|n| out.number(*n));
        }
        out.part("body", self.bodies.len());
        for body in &self.bodies {
            out.text(&body.name);
            out.text("manifold");
            out.points(&body.points);
            out.number(body.faces.len() as u32);
            for face in &body.faces {
                out.number(u32::MAX);
                out.number(0);
                out.number(3);
                face.iter().for_each(|n| out.number(*n));
            }
        }
        out.text("end");
        out.0
    }
}
