//! Lossless, raw-preserving BRF model, editor and atomic writer (S21).
//!
//! Format source: `docs/bilgi/studio_tasarim/BRF_BICIMI.md` (field template is
//! Swyter's Unlicense `mab_brf_file.bt`; no GPL OpenBRF code copied). Unlike
//! [`crate::brf`] (a read-only summary parser that decodes names lossily and
//! flattens sections), this module keeps:
//!
//! - every section in file order, including duplicates and the original tag
//!   bytes (`rfver ` trailing space, casing, ...);
//! - every name/string as raw bytes (`Vec<u8>`), so Latin-1 names survive;
//! - every `f32` as its raw `u32` bit pattern (`to_bits`), so NaN payloads,
//!   signed zeros and untouched geometry round-trip byte-for-byte;
//! - full shader options, material fields, skinning groups, extra vertex
//!   frames, vertices/triangles, bodies, skeletons and animation tracks.
//!
//! Unknown section tags and unknown body types are hard errors: sections carry
//! no byte length, so an unknown block cannot be skipped or preserved safely.
//! Files with missing `end`, trailing bytes after `end`, or truncated/corrupt
//! counts are rejected without creating a document. `write_brf` validates the
//! whole document before touching disk, then [`save_atomic`] writes a sibling
//! temporary file, fsyncs it and renames it over the target; on any failure
//! the temporary file is removed and an existing target is left untouched.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::brf::{
    MAX_BRF_BYTES, MESH_FLAG_HAS_TANGENT, MESH_FLAG_WARBAND_FORMAT,
};

/// Longest string/name accepted by OpenBRF's `LoadString` (`char[255]`).
pub const MAX_TAG_NAME: usize = 255;
/// OpenBRF's legacy bone-name compatibility window (`LoadStringMaybe`):
/// names outside `1..=98` bytes take the old anonymous-bone branch, so a
/// modern skeleton must keep bone names inside this range.
pub const MAX_BONE_NAME: usize = 98;
/// Maximum nested `composite` body depth accepted (matches the summary reader).
pub const MAX_BODY_DEPTH: usize = 32;

// ---------------------------------------------------------------------------
// Raw-preserving data model
// ---------------------------------------------------------------------------

/// A complete BRF document: sections in original file order, ending in `End`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrfDoc {
    pub sections: Vec<Section>,
}

/// One section: original rgltag bytes (e.g. `b"rfver "`) plus typed body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub tag_raw: Vec<u8>,
    pub body: SectionBody,
}

/// Typed section body. Every name string is raw bytes, every float is raw
/// `u32` bits. Counts are implied by the `Vec` lengths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SectionBody {
    Rfver(u32),
    Texture(Vec<TextureEntry>),
    Shader(Vec<ShaderEntry>),
    Material(Vec<MaterialEntry>),
    Mesh(Vec<MeshEntry>),
    Skeleton(Vec<SkeletonEntry>),
    SkeletonAnim(Vec<AnimationEntry>),
    Body(Vec<BodyEntry>),
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureEntry {
    pub name_raw: Vec<u8>,
    pub flags: u32,
}

impl TextureEntry {
    pub fn new(name: &[u8], flags: u32) -> Self {
        TextureEntry {
            name_raw: name.to_vec(),
            flags,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderOption {
    pub map: i32,
    pub color_op: u32,
    pub alpha_op: u32,
    pub flags: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderEntry {
    pub name_raw: Vec<u8>,
    pub flags: u32,
    /// Template `unk_zero`; OpenBRF calls it `requirements` and real files
    /// have non-zero values (66/349), so it is kept raw.
    pub requirements: u32,
    pub technique_raw: Vec<u8>,
    /// Fallback shader names (OpenBRF supports at most one).
    pub alternates_raw: Vec<Vec<u8>>,
    pub options: Vec<ShaderOption>,
}

impl ShaderEntry {
    pub fn new(name: &[u8]) -> Self {
        ShaderEntry {
            name_raw: name.to_vec(),
            flags: 0,
            requirements: 0,
            technique_raw: name.to_vec(),
            alternates_raw: Vec::new(),
            options: vec![ShaderOption {
                map: 0,
                color_op: 2,
                alpha_op: 1,
                flags: 0,
            }],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialSlot {
    DiffuseA,
    DiffuseB,
    Bump,
    Environ,
    Specular,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialEntry {
    pub name_raw: Vec<u8>,
    pub flags: u32,
    pub shader_raw: Vec<u8>,
    pub diffuse_a_raw: Vec<u8>,
    pub diffuse_b_raw: Vec<u8>,
    pub bump_raw: Vec<u8>,
    pub environ_raw: Vec<u8>,
    pub specular_raw: Vec<u8>,
    pub coeff_bits: u32,
    pub spec_rgb_bits: [u32; 3],
}

impl MaterialEntry {
    /// New material with unused texture slots set to `"none"` and
    /// `specular = "none"` (never a zero-length string).
    pub fn new(name: &[u8], flags: u32, shader: &[u8], diffuse_a: &[u8]) -> Self {
        let slot = |s: &[u8]| {
            if s.is_empty() {
                b"none".to_vec()
            } else {
                s.to_vec()
            }
        };
        MaterialEntry {
            name_raw: name.to_vec(),
            flags,
            shader_raw: shader.to_vec(),
            diffuse_a_raw: slot(diffuse_a),
            diffuse_b_raw: b"none".to_vec(),
            bump_raw: b"none".to_vec(),
            environ_raw: b"none".to_vec(),
            specular_raw: b"none".to_vec(),
            coeff_bits: 0f32.to_bits(),
            spec_rgb_bits: [0f32.to_bits(); 3],
        }
    }

    pub fn coeff(&self) -> f32 {
        f32::from_bits(self.coeff_bits)
    }

    pub fn specular_rgb(&self) -> [f32; 3] {
        [
            f32::from_bits(self.spec_rgb_bits[0]),
            f32::from_bits(self.spec_rgb_bits[1]),
            f32::from_bits(self.spec_rgb_bits[2]),
        ]
    }

    pub fn slot_raw(&self, slot: MaterialSlot) -> &[u8] {
        match slot {
            MaterialSlot::DiffuseA => &self.diffuse_a_raw,
            MaterialSlot::DiffuseB => &self.diffuse_b_raw,
            MaterialSlot::Bump => &self.bump_raw,
            MaterialSlot::Environ => &self.environ_raw,
            MaterialSlot::Specular => &self.specular_raw,
        }
    }

    pub fn slot_raw_mut(&mut self, slot: MaterialSlot) -> &mut Vec<u8> {
        match slot {
            MaterialSlot::DiffuseA => &mut self.diffuse_a_raw,
            MaterialSlot::DiffuseB => &mut self.diffuse_b_raw,
            MaterialSlot::Bump => &mut self.bump_raw,
            MaterialSlot::Environ => &mut self.environ_raw,
            MaterialSlot::Specular => &mut self.specular_raw,
        }
    }
}

/// One skinning group: per-bone sparse list of vertex influences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoneGroup {
    pub bone_id: u32,
    pub entries: Vec<BoneInfluence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoneInfluence {
    /// Index into the mesh vertex array (not the position array).
    pub vertex_idx: i32,
    /// Raw `f32` weight bits; negative and >1 weights exist in real files.
    pub weight_bits: u32,
}

/// One extra vertex frame (morph target).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraFrame {
    pub time: i32,
    pub positions: Vec<[u32; 3]>,
    pub normals: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vertex {
    pub pos_idx: i32,
    /// Raw colour word (channel order is unresolved; never reinterpret).
    pub color: u32,
    pub normal: [u32; 3],
    pub payload: VertexPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VertexPayload {
    /// 1.011 layout (36-byte record): UV pair + second UV pair.
    Legacy { uv: [u32; 2], uv2: [u32; 2] },
    /// Warband non-tangent layout (28-byte record): UV pair only.
    Uv { uv: [u32; 2] },
    /// Warband tangent layout (41-byte record): tangent, handedness byte
    /// (raw, `255` preserved), UV pair.
    Tangent {
        tangent: [u32; 3],
        handedness: u8,
        uv: [u32; 2],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum VertexLayout {
    Legacy,
    Uv,
    Tangent,
}

impl VertexPayload {
    pub(crate) fn layout(&self) -> VertexLayout {
        match self {
            VertexPayload::Legacy { .. } => VertexLayout::Legacy,
            VertexPayload::Uv { .. } => VertexLayout::Uv,
            VertexPayload::Tangent { .. } => VertexLayout::Tangent,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeshEntry {
    pub name_raw: Vec<u8>,
    pub flags: u32,
    pub material_raw: Vec<u8>,
    pub positions: Vec<[u32; 3]>,
    pub bone_groups: Vec<BoneGroup>,
    pub extra_frames: Vec<ExtraFrame>,
    pub vertices: Vec<Vertex>,
    /// Triangle corner vertex indices (`i32` on disk; validated non-negative
    /// and in range of `vertices` by parser and writer).
    pub triangles: Vec<[i32; 3]>,
}

impl MeshEntry {
    /// Empty mesh shell; caller adds positions/vertices/triangles (or leaves
    /// it empty, which is valid BRF).
    pub fn new(name: &[u8], material: &[u8], flags: u32) -> Self {
        MeshEntry {
            name_raw: name.to_vec(),
            flags,
            material_raw: material.to_vec(),
            positions: Vec::new(),
            bone_groups: Vec::new(),
            extra_frames: Vec::new(),
            vertices: Vec::new(),
            triangles: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkeletonEntry {
    pub name_raw: Vec<u8>,
    pub bones: Vec<Bone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bone {
    pub parent: i32,
    pub name_raw: Vec<u8>,
    /// Template `flag_zero`; real files carry 0 or 1936 — keep raw.
    pub flag_b: i32,
    /// On-disk 3×3 basis read as x, z, y vectors (raw float bits).
    pub axis_x: [u32; 3],
    pub axis_z: [u32; 3],
    pub axis_y: [u32; 3],
    pub translation: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimationEntry {
    pub name_raw: Vec<u8>,
    pub bone_tracks: Vec<Vec<KeyRot>>,
    pub root_translation: Vec<KeyTrans>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRot {
    pub frame_index: i32,
    /// Four raw float words; component order is unverified — never reorder.
    pub quaternion: [u32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyTrans {
    pub frame_index: i32,
    pub translation: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyEntry {
    pub name_raw: Vec<u8>,
    pub root: BodyPart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyPart {
    Composite(Vec<BodyPart>),
    Sphere {
        radius_bits: u32,
        center: [u32; 3],
        flags: u32,
    },
    Capsule {
        radius_bits: u32,
        end_a: [u32; 3],
        end_b: [u32; 3],
        flags: u32,
    },
    Face {
        vertices: Vec<[u32; 3]>,
        flags: u32,
    },
    Manifold {
        vertices: Vec<[u32; 3]>,
        polygons: Vec<Polygon>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Polygon {
    /// Template `minus_one`; real files contain both -1 and +1.
    pub orientation: i32,
    pub flags: u32,
    pub indices: Vec<i32>,
}

// ---------------------------------------------------------------------------
// Byte reader
// ---------------------------------------------------------------------------

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, pos: 0 }
    }

    fn offset(&self) -> usize {
        self.pos
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn read_exact(&mut self, n: usize, ctx: &str) -> Result<&'a [u8], String> {
        if n > self.remaining() {
            return Err(format!(
                "truncated BRF at offset {}: wanted {n} bytes for {ctx}, only {} left",
                self.pos,
                self.remaining()
            ));
        }
        let out = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    fn u8(&mut self, ctx: &str) -> Result<u8, String> {
        Ok(self.read_exact(1, ctx)?[0])
    }

    fn u32(&mut self, ctx: &str) -> Result<u32, String> {
        let b = self.read_exact(4, ctx)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self, ctx: &str) -> Result<i32, String> {
        Ok(self.u32(ctx)? as i32)
    }

    fn tag_raw(&mut self, ctx: &str) -> Result<Vec<u8>, String> {
        let at = self.pos;
        let len = self.u32(ctx)? as usize;
        if len > self.remaining() {
            return Err(format!(
                "truncated BRF at offset {at}: rgltag length {len} for {ctx} exceeds {} remaining bytes",
                self.remaining()
            ));
        }
        let raw = self.read_exact(len, ctx)?;
        Ok(raw.to_vec())
    }

    fn vec3_bits(&mut self, ctx: &str) -> Result<[u32; 3], String> {
        Ok([self.u32(ctx)?, self.u32(ctx)?, self.u32(ctx)?])
    }

    /// Validate `count × min_each` against the remaining bytes before any
    /// allocation sized by the count.
    fn ensure_count(&self, count: u32, min_each: usize, ctx: &str) -> Result<usize, String> {
        let count = usize::try_from(count)
            .map_err(|_| format!("count {count} for {ctx} does not fit usize"))?;
        let need = (count as u64)
            .checked_mul(min_each as u64)
            .ok_or_else(|| format!("count {count} for {ctx} overflows byte size"))?;
        if need > self.remaining() as u64 {
            return Err(format!(
                "truncated BRF at offset {}: count {count} for {ctx} needs at least {need} bytes \
                 ({min_each} each), only {} left",
                self.pos,
                self.remaining()
            ));
        }
        Ok(count)
    }
}

fn trim_tag_end(tag: &[u8]) -> &[u8] {
    let mut end = tag.len();
    while end > 0 && tag[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &tag[..end]
}

fn eq_ascii_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.eq_ignore_ascii_case(y))
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn section_kind(tag: &[u8]) -> Option<SectionKind> {
    let t = trim_tag_end(tag);
    if eq_ascii_ci(t, b"rfver") {
        Some(SectionKind::Rfver)
    } else if eq_ascii_ci(t, b"texture") {
        Some(SectionKind::Texture)
    } else if eq_ascii_ci(t, b"shader") {
        Some(SectionKind::Shader)
    } else if eq_ascii_ci(t, b"material") {
        Some(SectionKind::Material)
    } else if eq_ascii_ci(t, b"mesh") {
        Some(SectionKind::Mesh)
    } else if eq_ascii_ci(t, b"skeleton") {
        Some(SectionKind::Skeleton)
    } else if eq_ascii_ci(t, b"skeleton_anim") {
        Some(SectionKind::SkeletonAnim)
    } else if eq_ascii_ci(t, b"body") {
        Some(SectionKind::Body)
    } else if eq_ascii_ci(t, b"end") {
        Some(SectionKind::End)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum SectionKind {
    Rfver,
    Texture,
    Shader,
    Material,
    Mesh,
    Skeleton,
    SkeletonAnim,
    Body,
    End,
}

impl SectionBody {
    fn kind(&self) -> SectionKind {
        match self {
            SectionBody::Rfver(_) => SectionKind::Rfver,
            SectionBody::Texture(_) => SectionKind::Texture,
            SectionBody::Shader(_) => SectionKind::Shader,
            SectionBody::Material(_) => SectionKind::Material,
            SectionBody::Mesh(_) => SectionKind::Mesh,
            SectionBody::Skeleton(_) => SectionKind::Skeleton,
            SectionBody::SkeletonAnim(_) => SectionKind::SkeletonAnim,
            SectionBody::Body(_) => SectionKind::Body,
            SectionBody::End => SectionKind::End,
        }
    }

    pub fn canonical_tag(&self) -> &'static [u8] {
        match self {
            SectionBody::Rfver(_) => b"rfver ",
            SectionBody::Texture(_) => b"texture",
            SectionBody::Shader(_) => b"shader",
            SectionBody::Material(_) => b"material",
            SectionBody::Mesh(_) => b"mesh",
            SectionBody::Skeleton(_) => b"skeleton",
            SectionBody::SkeletonAnim(_) => b"skeleton_anim",
            SectionBody::Body(_) => b"body",
            SectionBody::End => b"end",
        }
    }

    /// True when `tag_raw` names this body's section kind (same trimming and
    /// ASCII-case-insensitive comparison the parser/writer use).
    pub fn matches_tag(&self, tag_raw: &[u8]) -> bool {
        match section_kind(tag_raw) {
            Some(kind) => kind == self.kind(),
            None => false,
        }
    }

    fn rank(&self) -> u8 {
        match self {
            SectionBody::Rfver(_) => 0,
            SectionBody::Texture(_) => 1,
            SectionBody::Shader(_) => 2,
            SectionBody::Material(_) => 3,
            SectionBody::Mesh(_) => 4,
            SectionBody::Skeleton(_) => 5,
            SectionBody::SkeletonAnim(_) => 6,
            SectionBody::Body(_) => 7,
            SectionBody::End => 8,
        }
    }
}

// ---------------------------------------------------------------------------
// Section body parsers
// ---------------------------------------------------------------------------

fn parse_textures(r: &mut Reader<'_>) -> Result<Vec<TextureEntry>, String> {
    let count = r.u32("texture count")?;
    let count = r.ensure_count(count, 8, "texture entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("texture name")?;
        let flags = r.u32("texture flags")?;
        out.push(TextureEntry { name_raw, flags });
    }
    Ok(out)
}

fn parse_shaders(r: &mut Reader<'_>) -> Result<Vec<ShaderEntry>, String> {
    let count = r.u32("shader count")?;
    let count = r.ensure_count(count, 24, "shader entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("shader name")?;
        let flags = r.u32("shader flags")?;
        let requirements = r.u32("shader requirements")?;
        let technique_raw = r.tag_raw("shader technique")?;
        let alt_count = r.u32("shader alt count")?;
        let alt_count = r.ensure_count(alt_count, 4, "shader alt names")?;
        let mut alternates_raw = Vec::with_capacity(alt_count);
        for _ in 0..alt_count {
            alternates_raw.push(r.tag_raw("shader alt name")?);
        }
        let option_count = r.u32("shader option count")?;
        let option_count = r.ensure_count(option_count, 16, "shader options")?;
        let mut options = Vec::with_capacity(option_count);
        for _ in 0..option_count {
            options.push(ShaderOption {
                map: r.i32("shader option map")?,
                color_op: r.u32("shader option color_op")?,
                alpha_op: r.u32("shader option alpha_op")?,
                flags: r.u32("shader option flags")?,
            });
        }
        out.push(ShaderEntry {
            name_raw,
            flags,
            requirements,
            technique_raw,
            alternates_raw,
            options,
        });
    }
    Ok(out)
}

fn parse_materials(r: &mut Reader<'_>) -> Result<Vec<MaterialEntry>, String> {
    let count = r.u32("material count")?;
    // Minimum entry: name tag, flags, shader tag, 5 slot tags (7×4 = 28) +
    // flags 4 + coeff/spec rgb 16 = 48 bytes.
    let count = r.ensure_count(count, 48, "material entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("material name")?;
        let flags = r.u32("material flags")?;
        let shader_raw = r.tag_raw("material shader")?;
        let diffuse_a_raw = r.tag_raw("material diffuse_a")?;
        let diffuse_b_raw = r.tag_raw("material diffuse_b")?;
        let bump_raw = r.tag_raw("material bump")?;
        let environ_raw = r.tag_raw("material environ")?;
        let specular_raw = r.tag_raw("material specular")?;
        let coeff_bits = r.u32("material specular coeff")?;
        let spec_rgb_bits = [
            r.u32("material specular r")?,
            r.u32("material specular g")?,
            r.u32("material specular b")?,
        ];
        out.push(MaterialEntry {
            name_raw,
            flags,
            shader_raw,
            diffuse_a_raw,
            diffuse_b_raw,
            bump_raw,
            environ_raw,
            specular_raw,
            coeff_bits,
            spec_rgb_bits,
        });
    }
    Ok(out)
}

fn parse_meshes(r: &mut Reader<'_>, rfver_state: Option<u32>) -> Result<Vec<MeshEntry>, String> {
    let count = r.u32("mesh count")?;
    // Minimum mesh: name tag, flags, material tag, five count words = 32 bytes.
    let count = r.ensure_count(count, 32, "mesh entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("mesh name")?;
        let flags = r.u32("mesh flags")?;
        let material_raw = r.tag_raw("mesh material")?;

        let pos_count = r.u32("mesh position count")?;
        let pos_count = r.ensure_count(pos_count, 12, "mesh positions")?;
        let mut positions = Vec::with_capacity(pos_count);
        for _ in 0..pos_count {
            positions.push(r.vec3_bits("mesh position")?);
        }

        let group_count = r.u32("mesh bone-group count")?;
        let group_count = r.ensure_count(group_count, 8, "mesh bone groups")?;
        let mut bone_groups = Vec::with_capacity(group_count);
        for _ in 0..group_count {
            let bone_id = r.u32("mesh bone-group bone id")?;
            let entry_count = r.u32("mesh bone-group entry count")?;
            let entry_count = r.ensure_count(entry_count, 8, "mesh bone-group entries")?;
            let mut entries = Vec::with_capacity(entry_count);
            for _ in 0..entry_count {
                entries.push(BoneInfluence {
                    vertex_idx: r.i32("mesh bone-group vertex index")?,
                    weight_bits: r.u32("mesh bone-group weight")?,
                });
            }
            bone_groups.push(BoneGroup { bone_id, entries });
        }

        let frame_count = r.u32("mesh extra-frame count")?;
        let frame_count = r.ensure_count(frame_count, 12, "mesh extra frames")?;
        let mut extra_frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let time = r.i32("mesh extra-frame time")?;
            let p_count = r.u32("mesh extra-frame position count")?;
            let p_count = r.ensure_count(p_count, 12, "mesh extra-frame positions")?;
            let mut f_positions = Vec::with_capacity(p_count);
            for _ in 0..p_count {
                f_positions.push(r.vec3_bits("mesh extra-frame position")?);
            }
            let n_count = r.u32("mesh extra-frame normal count")?;
            let n_count = r.ensure_count(n_count, 12, "mesh extra-frame normals")?;
            let mut f_normals = Vec::with_capacity(n_count);
            for _ in 0..n_count {
                f_normals.push(r.vec3_bits("mesh extra-frame normal")?);
            }
            extra_frames.push(ExtraFrame {
                time,
                positions: f_positions,
                normals: f_normals,
            });
        }

        // Same layout rule as the summary reader (and all 22,793 measured
        // real meshes): rfver 1 + Warband format bit = Warband UV layout, and
        // tangent bit adds tangent + handedness. A file without rfver 1 is
        // 1.011 even when mod-exported flags carry the Warband bits.
        let warband_format = rfver_state == Some(1) && flags & MESH_FLAG_WARBAND_FORMAT != 0;
        let has_tangent = warband_format && flags & MESH_FLAG_HAS_TANGENT != 0;
        let min_vertex: usize = 16
            + if warband_format {
                (if has_tangent { 13 } else { 0 }) + 8
            } else {
                16
            };
        let vtx_count = r.u32("mesh vertex count")?;
        let vtx_count = r.ensure_count(vtx_count, min_vertex, "mesh vertices")?;
        let mut vertices = Vec::with_capacity(vtx_count);
        for _ in 0..vtx_count {
            let at = r.offset();
            let pos_idx = r.i32("vertex pos_idx")?;
            if pos_idx < 0 || pos_idx as usize >= positions.len() {
                return Err(format!(
                    "invalid BRF at offset {at}: mesh `{}` vertex pos_idx {pos_idx} out of range ({} positions)",
                    lossy(&name_raw),
                    positions.len()
                ));
            }
            let color = r.u32("vertex color")?;
            let normal = r.vec3_bits("vertex normal")?;
            let payload = if has_tangent {
                let tangent = r.vec3_bits("vertex tangent")?;
                let handedness = r.u8("vertex tangent handedness")?;
                let uv = [r.u32("vertex u")?, r.u32("vertex v")?];
                VertexPayload::Tangent {
                    tangent,
                    handedness,
                    uv,
                }
            } else if warband_format {
                let uv = [r.u32("vertex u")?, r.u32("vertex v")?];
                VertexPayload::Uv { uv }
            } else {
                let uv = [r.u32("vertex u")?, r.u32("vertex v")?];
                let uv2 = [r.u32("vertex u2")?, r.u32("vertex v2")?];
                VertexPayload::Legacy { uv, uv2 }
            };
            vertices.push(Vertex {
                pos_idx,
                color,
                normal,
                payload,
            });
        }

        let tri_count_at = r.offset();
        let tri_count = r.i32("mesh triangle count")?;
        if tri_count < 0 {
            return Err(format!(
                "invalid BRF at offset {tri_count_at}: mesh `{}` has negative triangle count {tri_count}",
                lossy(&name_raw)
            ));
        }
        let tri_count = r.ensure_count(tri_count as u32, 12, "mesh triangles")?;
        let mut triangles = Vec::with_capacity(tri_count);
        for _ in 0..tri_count {
            let at = r.offset();
            let mut tri = [0i32; 3];
            for slot in &mut tri {
                let idx = r.i32("triangle vertex index")?;
                if idx < 0 || idx as usize >= vertices.len() {
                    return Err(format!(
                        "invalid BRF at offset {at}: mesh `{}` triangle index {idx} out of range ({} vertices)",
                        lossy(&name_raw),
                        vertices.len()
                    ));
                }
                *slot = idx;
            }
            triangles.push(tri);
        }

        out.push(MeshEntry {
            name_raw,
            flags,
            material_raw,
            positions,
            bone_groups,
            extra_frames,
            vertices,
            triangles,
        });
    }
    Ok(out)
}

fn parse_body_part(r: &mut Reader<'_>, depth: usize) -> Result<BodyPart, String> {
    if depth > MAX_BODY_DEPTH {
        return Err(format!(
            "invalid BRF at offset {}: body composite nesting deeper than {MAX_BODY_DEPTH}",
            r.offset()
        ));
    }
    let at = r.offset();
    let kind = r.tag_raw("body type")?;
    if kind == b"composite" {
        let count = r.u32("body composite count")?;
        let count = r.ensure_count(count, 8, "body composite entries")?;
        let mut children = Vec::with_capacity(count);
        for _ in 0..count {
            children.push(parse_body_part(r, depth + 1)?);
        }
        Ok(BodyPart::Composite(children))
    } else if kind == b"sphere" {
        let radius_bits = r.u32("body sphere radius")?;
        let center = r.vec3_bits("body sphere center")?;
        let flags = r.u32("body sphere flags")?;
        Ok(BodyPart::Sphere {
            radius_bits,
            center,
            flags,
        })
    } else if kind == b"capsule" {
        let radius_bits = r.u32("body capsule radius")?;
        let end_a = r.vec3_bits("body capsule end_a")?;
        let end_b = r.vec3_bits("body capsule end_b")?;
        let flags = r.u32("body capsule flags")?;
        Ok(BodyPart::Capsule {
            radius_bits,
            end_a,
            end_b,
            flags,
        })
    } else if kind == b"face" {
        let n = r.u32("body face vertex count")?;
        let n = r.ensure_count(n, 12, "body face vertices")?;
        let mut vertices = Vec::with_capacity(n);
        for _ in 0..n {
            vertices.push(r.vec3_bits("body face vertex")?);
        }
        let flags = r.u32("body face flags")?;
        Ok(BodyPart::Face { vertices, flags })
    } else if kind == b"manifold" {
        let n = r.u32("body manifold vertex count")?;
        let n = r.ensure_count(n, 12, "body manifold vertices")?;
        let mut vertices = Vec::with_capacity(n);
        for _ in 0..n {
            vertices.push(r.vec3_bits("body manifold vertex")?);
        }
        let poly_count = r.u32("body manifold polygon count")?;
        let poly_count = r.ensure_count(poly_count, 12, "body manifold polygons")?;
        let mut polygons = Vec::with_capacity(poly_count);
        for _ in 0..poly_count {
            let orientation = r.i32("body manifold polygon orientation")?;
            let flags = r.u32("body manifold polygon flags")?;
            let idx_count = r.u32("body manifold polygon index count")?;
            let idx_count = r.ensure_count(idx_count, 4, "body manifold polygon indices")?;
            let mut indices = Vec::with_capacity(idx_count);
            for _ in 0..idx_count {
                indices.push(r.i32("body manifold polygon index")?);
            }
            polygons.push(Polygon {
                orientation,
                flags,
                indices,
            });
        }
        Ok(BodyPart::Manifold { vertices, polygons })
    } else {
        Err(format!(
            "unknown BRF body type `{}` at offset {at}",
            lossy(&kind)
        ))
    }
}

fn parse_bodies(r: &mut Reader<'_>) -> Result<Vec<BodyEntry>, String> {
    let count = r.u32("body count")?;
    let count = r.ensure_count(count, 8, "body entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("body name")?;
        let root = parse_body_part(r, 0)?;
        out.push(BodyEntry { name_raw, root });
    }
    Ok(out)
}

fn parse_skeletons(r: &mut Reader<'_>) -> Result<Vec<SkeletonEntry>, String> {
    let count = r.u32("skeleton count")?;
    let count = r.ensure_count(count, 8, "skeleton entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("skeleton name")?;
        let bone_count = r.u32("skeleton bone count")?;
        let bone_count = r.ensure_count(bone_count, 61, "skeleton bones")?;
        let mut bones = Vec::with_capacity(bone_count);
        for bone_idx in 0..bone_count {
            let parent = r.i32("skeleton bone parent")?;
            // Modern record: rgltag name (1..=98 bytes) + flag word + 48 bytes
            // of axes/position. OpenBRF's legacy anonymous-bone branch treats
            // any other length word (e.g. a float bit pattern, 0 or >98) as
            // "no name, no flag word"; that older layout is not modeled, so
            // reject it explicitly instead of desynchronising (R9).
            let name_len_at = r.offset();
            let name_len = r.u32("skeleton bone name length")?;
            if name_len == 0 || name_len as usize > MAX_BONE_NAME {
                return Err(format!(
                    "unsupported legacy or corrupt skeleton bone record at offset {name_len_at}: \
                     skeleton `{}` bone {bone_idx} name length word is {name_len}, outside 1..={MAX_BONE_NAME}; \
                     old anonymous-bone skeletons are not modeled and OpenBRF's LoadStringMaybe would \
                     take its legacy branch for this value",
                    lossy(&name_raw)
                ));
            }
            let bone_name = r
                .read_exact(name_len as usize, "skeleton bone name")?
                .to_vec();
            let flag_b = r.i32("skeleton bone flag")?;
            let axis_x = r.vec3_bits("skeleton bone x axis")?;
            let axis_z = r.vec3_bits("skeleton bone z axis")?;
            let axis_y = r.vec3_bits("skeleton bone y axis")?;
            let translation = r.vec3_bits("skeleton bone position")?;
            bones.push(Bone {
                parent,
                name_raw: bone_name,
                flag_b,
                axis_x,
                axis_z,
                axis_y,
                translation,
            });
        }
        out.push(SkeletonEntry { name_raw, bones });
    }
    Ok(out)
}

fn parse_skeleton_anims(r: &mut Reader<'_>) -> Result<Vec<AnimationEntry>, String> {
    let count = r.u32("skeleton_anim count")?;
    let count = r.ensure_count(count, 12, "skeleton_anim entries")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_raw = r.tag_raw("skeleton_anim name")?;
        let bone_count = r.u32("skeleton_anim bone count")?;
        let bone_count = r.ensure_count(bone_count, 4, "skeleton_anim bones")?;
        let mut bone_tracks = Vec::with_capacity(bone_count);
        for _ in 0..bone_count {
            let key_count = r.u32("skeleton_anim bone frame count")?;
            let key_count = r.ensure_count(key_count, 20, "skeleton_anim bone frames")?;
            let mut keys = Vec::with_capacity(key_count);
            for _ in 0..key_count {
                keys.push(KeyRot {
                    frame_index: r.i32("skeleton_anim frame index")?,
                    quaternion: [
                        r.u32("skeleton_anim quaternion")?,
                        r.u32("skeleton_anim quaternion")?,
                        r.u32("skeleton_anim quaternion")?,
                        r.u32("skeleton_anim quaternion")?,
                    ],
                });
            }
            bone_tracks.push(keys);
        }
        let root_count = r.u32("skeleton_anim root frame count")?;
        let root_count = r.ensure_count(root_count, 16, "skeleton_anim root frames")?;
        let mut root_translation = Vec::with_capacity(root_count);
        for _ in 0..root_count {
            root_translation.push(KeyTrans {
                frame_index: r.i32("skeleton_anim root frame index")?,
                translation: r.vec3_bits("skeleton_anim root translation")?,
            });
        }
        out.push(AnimationEntry {
            name_raw,
            bone_tracks,
            root_translation,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Parse entry point
// ---------------------------------------------------------------------------

/// Parse a complete BRF file into the lossless model. Rejects unknown
/// sections/types, missing `end`, trailing bytes after `end`, and all
/// truncation/count errors — the caller never gets a partially understood
/// document that could be written back with data loss.
pub fn parse_brf_lossless(bytes: &[u8]) -> Result<BrfDoc, String> {
    if bytes.len() as u64 > MAX_BRF_BYTES {
        return Err(format!(
            "BRF file is {} bytes, over the {}-byte (256 MB) limit",
            bytes.len(),
            MAX_BRF_BYTES
        ));
    }
    if bytes.is_empty() {
        return Err("empty BRF file".to_string());
    }
    let mut r = Reader::new(bytes);
    let mut sections = Vec::new();
    let mut rfver_state: Option<u32> = None;
    let mut seen_end = false;
    while r.remaining() > 0 {
        let at = r.offset();
        let tag_raw = r.tag_raw("section tag")?;
        let Some(kind) = section_kind(&tag_raw) else {
            return Err(format!(
                "unknown BRF section tag `{}` at offset {at} (sections have no length, so an unknown section cannot be skipped)",
                lossy(trim_tag_end(&tag_raw))
            ));
        };
        let body = match kind {
            SectionKind::Rfver => {
                let value = r.u32("rfver value")?;
                rfver_state = Some(value);
                SectionBody::Rfver(value)
            }
            SectionKind::Texture => SectionBody::Texture(parse_textures(&mut r)?),
            SectionKind::Shader => SectionBody::Shader(parse_shaders(&mut r)?),
            SectionKind::Material => SectionBody::Material(parse_materials(&mut r)?),
            SectionKind::Mesh => SectionBody::Mesh(parse_meshes(&mut r, rfver_state)?),
            SectionKind::Skeleton => SectionBody::Skeleton(parse_skeletons(&mut r)?),
            SectionKind::SkeletonAnim => {
                SectionBody::SkeletonAnim(parse_skeleton_anims(&mut r)?)
            }
            SectionKind::Body => SectionBody::Body(parse_bodies(&mut r)?),
            SectionKind::End => SectionBody::End,
        };
        let is_end = matches!(body, SectionBody::End);
        sections.push(Section { tag_raw, body });
        if is_end {
            seen_end = true;
            if r.remaining() > 0 {
                return Err(format!(
                    "invalid BRF at offset {}: {} trailing byte(s) after `end` section",
                    r.offset(),
                    r.remaining()
                ));
            }
        }
    }
    if !seen_end {
        return Err("invalid BRF: file ends without an `end` section".to_string());
    }
    Ok(BrfDoc { sections })
}

// ---------------------------------------------------------------------------
// Writer & validation
// ---------------------------------------------------------------------------

fn check_tag_len(bytes: &[u8], ctx: &str) -> Result<(), String> {
    if bytes.len() > MAX_TAG_NAME {
        return Err(format!(
            "invalid BRF: {ctx} is {} bytes; OpenBRF rejects strings of {MAX_TAG_NAME}+ bytes",
            bytes.len()
        ));
    }
    Ok(())
}

fn check_bone_name(bytes: &[u8], ctx: &str) -> Result<(), String> {
    if bytes.is_empty() || bytes.len() > MAX_BONE_NAME {
        return Err(format!(
            "invalid BRF: {ctx} is {} bytes; OpenBRF legacy-compatible bone names must be 1..={MAX_BONE_NAME} bytes",
            bytes.len()
        ));
    }
    Ok(())
}

fn count_u32(n: usize, ctx: &str) -> Result<u32, String> {
    u32::try_from(n).map_err(|_| format!("invalid BRF: {ctx} count {n} exceeds u32"))
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_tag(out: &mut Vec<u8>, bytes: &[u8]) {
    put_u32(out, bytes.len() as u32);
    out.extend_from_slice(bytes);
}

fn put_vec3(out: &mut Vec<u8>, v: [u32; 3]) {
    for word in v {
        put_u32(out, word);
    }
}

fn put_vec3s(out: &mut Vec<u8>, values: &[[u32; 3]]) -> Result<(), String> {
    let count = count_u32(values.len(), "vector list")?;
    put_u32(out, count);
    for v in values {
        put_vec3(out, *v);
    }
    Ok(())
}

pub(crate) fn expected_layout(
    rfver_state: Option<u32>,
    flags: u32,
    mesh: &str,
) -> Result<VertexLayout, String> {
    if rfver_state == Some(1) {
        if flags & MESH_FLAG_HAS_TANGENT != 0 && flags & MESH_FLAG_WARBAND_FORMAT == 0 {
            return Err(format!(
                "invalid BRF: mesh `{mesh}` has tangent flag 0x10000 without Warband format flag 0x20000 in an rfver 1 file; OpenBRF would read 41-byte records while 1.011 readers disagree"
            ));
        }
        if flags & MESH_FLAG_WARBAND_FORMAT != 0 {
            return Ok(if flags & MESH_FLAG_HAS_TANGENT != 0 {
                VertexLayout::Tangent
            } else {
                VertexLayout::Uv
            });
        }
    }
    Ok(VertexLayout::Legacy)
}

fn write_material_slot(
    out: &mut Vec<u8>,
    mat: &MaterialEntry,
    slot: MaterialSlot,
    label: &str,
) -> Result<(), String> {
    let raw = mat.slot_raw(slot);
    if raw.is_empty() {
        return Err(format!(
            "invalid BRF: material `{}` has an empty {label} slot; OpenBRF's LoadStringMaybe desynchronises on length 0 — write `none` instead",
            lossy(&mat.name_raw)
        ));
    }
    check_tag_len(raw, &format!("material `{}` {label} slot", lossy(&mat.name_raw)))?;
    put_tag(out, raw);
    Ok(())
}

fn write_body_part(out: &mut Vec<u8>, part: &BodyPart, depth: usize) -> Result<(), String> {
    if depth > MAX_BODY_DEPTH {
        return Err(format!(
            "invalid BRF: body composite nesting deeper than {MAX_BODY_DEPTH}"
        ));
    }
    match part {
        BodyPart::Composite(children) => {
            put_tag(out, b"composite");
            put_u32(out, count_u32(children.len(), "body composite")?);
            for child in children {
                write_body_part(out, child, depth + 1)?;
            }
        }
        BodyPart::Sphere {
            radius_bits,
            center,
            flags,
        } => {
            put_tag(out, b"sphere");
            put_u32(out, *radius_bits);
            put_vec3(out, *center);
            put_u32(out, *flags);
        }
        BodyPart::Capsule {
            radius_bits,
            end_a,
            end_b,
            flags,
        } => {
            put_tag(out, b"capsule");
            put_u32(out, *radius_bits);
            put_vec3(out, *end_a);
            put_vec3(out, *end_b);
            put_u32(out, *flags);
        }
        BodyPart::Face { vertices, flags } => {
            put_tag(out, b"face");
            put_vec3s(out, vertices)?;
            put_u32(out, *flags);
        }
        BodyPart::Manifold { vertices, polygons } => {
            put_tag(out, b"manifold");
            put_vec3s(out, vertices)?;
            put_u32(out, count_u32(polygons.len(), "body manifold polygons")?);
            for poly in polygons {
                put_i32(out, poly.orientation);
                put_u32(out, poly.flags);
                put_u32(out, count_u32(poly.indices.len(), "body manifold indices")?);
                for idx in &poly.indices {
                    put_i32(out, *idx);
                }
            }
        }
    }
    Ok(())
}

/// Validate and serialize a complete document. Returns an error (and no
/// bytes) for any inconsistency or OpenBRF hazard: mismatched section
/// tag/body, empty material slots (notably `specular`), shader with >1
/// alternates, bone name outside 1..=98 bytes, string >255 bytes, a missing
/// or misplaced `end`, layout flags disagreeing with vertex records, or an
/// out-of-range vertex/triangle index.
pub fn write_brf(doc: &BrfDoc) -> Result<Vec<u8>, String> {
    if doc.sections.is_empty() {
        return Err("invalid BRF: document has no sections".to_string());
    }
    let mut out = Vec::new();
    let mut rfver_state: Option<u32> = None;
    let last_idx = doc.sections.len() - 1;
    for (idx, sec) in doc.sections.iter().enumerate() {
        let expected_kind = sec.body.kind();
        let Some(kind) = section_kind(&sec.tag_raw) else {
            return Err(format!(
                "invalid BRF: section {idx} has unknown tag `{}`",
                lossy(trim_tag_end(&sec.tag_raw))
            ));
        };
        if kind != expected_kind {
            return Err(format!(
                "invalid BRF: section {idx} tag `{}` does not match its body type `{}`",
                lossy(trim_tag_end(&sec.tag_raw)),
                lossy(sec.body.canonical_tag())
            ));
        }
        if matches!(sec.body, SectionBody::End) && idx != last_idx {
            return Err(format!(
                "invalid BRF: `end` section at index {idx} is not last"
            ));
        }
        check_tag_len(&sec.tag_raw, "section tag")?;
        put_tag(&mut out, &sec.tag_raw);
        match &sec.body {
            SectionBody::Rfver(value) => {
                put_u32(&mut out, *value);
                rfver_state = Some(*value);
            }
            SectionBody::Texture(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "texture")?);
                for e in entries {
                    check_tag_len(&e.name_raw, "texture name")?;
                    put_tag(&mut out, &e.name_raw);
                    put_u32(&mut out, e.flags);
                }
            }
            SectionBody::Shader(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "shader")?);
                for e in entries {
                    check_tag_len(&e.name_raw, "shader name")?;
                    if e.alternates_raw.len() > 1 {
                        return Err(format!(
                            "invalid BRF: shader `{}` has {} alternates; OpenBRF supports at most 1 fallback",
                            lossy(&e.name_raw),
                            e.alternates_raw.len()
                        ));
                    }
                    check_tag_len(&e.technique_raw, "shader technique")?;
                    put_tag(&mut out, &e.name_raw);
                    put_u32(&mut out, e.flags);
                    put_u32(&mut out, e.requirements);
                    put_tag(&mut out, &e.technique_raw);
                    put_u32(&mut out, count_u32(e.alternates_raw.len(), "shader alternates")?);
                    for alt in &e.alternates_raw {
                        check_tag_len(alt, "shader alternate name")?;
                        put_tag(&mut out, alt);
                    }
                    put_u32(&mut out, count_u32(e.options.len(), "shader options")?);
                    for opt in &e.options {
                        put_i32(&mut out, opt.map);
                        put_u32(&mut out, opt.color_op);
                        put_u32(&mut out, opt.alpha_op);
                        put_u32(&mut out, opt.flags);
                    }
                }
            }
            SectionBody::Material(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "material")?);
                for m in entries {
                    check_tag_len(&m.name_raw, "material name")?;
                    put_tag(&mut out, &m.name_raw);
                    put_u32(&mut out, m.flags);
                    if m.shader_raw.is_empty() {
                        return Err(format!(
                            "invalid BRF: material `{}` has an empty shader name",
                            lossy(&m.name_raw)
                        ));
                    }
                    check_tag_len(&m.shader_raw, "material shader name")?;
                    put_tag(&mut out, &m.shader_raw);
                    write_material_slot(&mut out, m, MaterialSlot::DiffuseA, "diffuse_a")?;
                    write_material_slot(&mut out, m, MaterialSlot::DiffuseB, "diffuse_b")?;
                    write_material_slot(&mut out, m, MaterialSlot::Bump, "bump")?;
                    write_material_slot(&mut out, m, MaterialSlot::Environ, "environ")?;
                    write_material_slot(&mut out, m, MaterialSlot::Specular, "specular")?;
                    put_u32(&mut out, m.coeff_bits);
                    put_u32(&mut out, m.spec_rgb_bits[0]);
                    put_u32(&mut out, m.spec_rgb_bits[1]);
                    put_u32(&mut out, m.spec_rgb_bits[2]);
                }
            }
            SectionBody::Mesh(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "mesh")?);
                for (mesh_i, m) in entries.iter().enumerate() {
                    let mesh_label = format!("{}[{mesh_i}]", lossy(&m.name_raw));
                    check_tag_len(&m.name_raw, "mesh name")?;
                    check_tag_len(&m.material_raw, "mesh material name")?;
                    let layout = expected_layout(rfver_state, m.flags, &mesh_label)?;
                    put_tag(&mut out, &m.name_raw);
                    put_u32(&mut out, m.flags);
                    put_tag(&mut out, &m.material_raw);
                    put_vec3s(&mut out, &m.positions)?;

                    put_u32(&mut out, count_u32(m.bone_groups.len(), "bone groups")?);
                    for (gi, group) in m.bone_groups.iter().enumerate() {
                        put_u32(&mut out, group.bone_id);
                        put_u32(&mut out, count_u32(group.entries.len(), "bone-group entries")?);
                        for (ei, inf) in group.entries.iter().enumerate() {
                            if inf.vertex_idx < 0 || inf.vertex_idx as usize >= m.vertices.len() {
                                return Err(format!(
                                    "invalid BRF: mesh `{mesh_label}` bone group {gi} entry {ei} vertex_idx {} out of range ({} vertices)",
                                    inf.vertex_idx,
                                    m.vertices.len()
                                ));
                            }
                            put_i32(&mut out, inf.vertex_idx);
                            put_u32(&mut out, inf.weight_bits);
                        }
                    }

                    put_u32(&mut out, count_u32(m.extra_frames.len(), "extra frames")?);
                    for frame in &m.extra_frames {
                        put_i32(&mut out, frame.time);
                        put_vec3s(&mut out, &frame.positions)?;
                        put_vec3s(&mut out, &frame.normals)?;
                    }

                    if rfver_state != Some(1)
                        && m.flags & (MESH_FLAG_HAS_TANGENT | MESH_FLAG_WARBAND_FORMAT) != 0
                        && m.vertices.iter().any(|v| v.payload.layout() != VertexLayout::Legacy)
                    {
                        return Err(format!(
                            "invalid BRF: mesh `{mesh_label}` is in a file without rfver 1 but stores non-1.011 vertex records"
                        ));
                    }
                    put_u32(&mut out, count_u32(m.vertices.len(), "vertices")?);
                    for (vi, v) in m.vertices.iter().enumerate() {
                        if v.pos_idx < 0 || v.pos_idx as usize >= m.positions.len() {
                            return Err(format!(
                                "invalid BRF: mesh `{mesh_label}` vertex {vi} pos_idx {} out of range ({} positions)",
                                v.pos_idx,
                                m.positions.len()
                            ));
                        }
                        if v.payload.layout() != layout {
                            return Err(format!(
                                "invalid BRF: mesh `{mesh_label}` flags/rfver select {:?} vertex layout but vertex {vi} stores {:?} records",
                                layout,
                                v.payload.layout()
                            ));
                        }
                        put_i32(&mut out, v.pos_idx);
                        put_u32(&mut out, v.color);
                        put_vec3(&mut out, v.normal);
                        match &v.payload {
                            VertexPayload::Legacy { uv, uv2 } => {
                                put_u32(&mut out, uv[0]);
                                put_u32(&mut out, uv[1]);
                                put_u32(&mut out, uv2[0]);
                                put_u32(&mut out, uv2[1]);
                            }
                            VertexPayload::Uv { uv } => {
                                put_u32(&mut out, uv[0]);
                                put_u32(&mut out, uv[1]);
                            }
                            VertexPayload::Tangent {
                                tangent,
                                handedness,
                                uv,
                            } => {
                                put_vec3(&mut out, *tangent);
                                out.push(*handedness);
                                put_u32(&mut out, uv[0]);
                                put_u32(&mut out, uv[1]);
                            }
                        }
                    }

                    if m.triangles.len() > i32::MAX as usize {
                        return Err(format!(
                            "invalid BRF: mesh `{mesh_label}` has more than i32::MAX triangles"
                        ));
                    }
                    put_i32(&mut out, m.triangles.len() as i32);
                    for (ti, tri) in m.triangles.iter().enumerate() {
                        for &idx in tri {
                            if idx < 0 || idx as usize >= m.vertices.len() {
                                return Err(format!(
                                    "invalid BRF: mesh `{mesh_label}` triangle {ti} index {idx} out of range ({} vertices)",
                                    m.vertices.len()
                                ));
                            }
                            put_i32(&mut out, idx);
                        }
                    }
                }
            }
            SectionBody::Skeleton(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "skeleton")?);
                for s in entries {
                    check_tag_len(&s.name_raw, "skeleton name")?;
                    let bone_count = s.bones.len();
                    for (bi, bone) in s.bones.iter().enumerate() {
                        if bone.parent != -1
                            && (bone.parent < -1 || bone.parent as usize >= bone_count)
                        {
                            return Err(format!(
                                "invalid BRF: skeleton `{}` bone {bi} parent {} is outside -1..{bone_count}",
                                lossy(&s.name_raw),
                                bone.parent
                            ));
                        }
                    }
                    if s.has_cycle() {
                        return Err(format!(
                            "invalid BRF: skeleton `{}` bone parent links contain a cycle",
                            lossy(&s.name_raw)
                        ));
                    }
                    put_tag(&mut out, &s.name_raw);
                    put_u32(&mut out, count_u32(bone_count, "skeleton bones")?);
                    for bone in &s.bones {
                        put_i32(&mut out, bone.parent);
                        check_bone_name(
                            &bone.name_raw,
                            &format!("skeleton `{}` bone name", lossy(&s.name_raw)),
                        )?;
                        put_tag(&mut out, &bone.name_raw);
                        put_i32(&mut out, bone.flag_b);
                        put_vec3(&mut out, bone.axis_x);
                        put_vec3(&mut out, bone.axis_z);
                        put_vec3(&mut out, bone.axis_y);
                        put_vec3(&mut out, bone.translation);
                    }
                }
            }
            SectionBody::SkeletonAnim(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "skeleton_anim")?);
                for a in entries {
                    check_tag_len(&a.name_raw, "skeleton_anim name")?;
                    put_tag(&mut out, &a.name_raw);
                    put_u32(&mut out, count_u32(a.bone_tracks.len(), "skeleton_anim bones")?);
                    for track in &a.bone_tracks {
                        put_u32(&mut out, count_u32(track.len(), "skeleton_anim key frames")?);
                        for key in track {
                            put_i32(&mut out, key.frame_index);
                            for word in key.quaternion {
                                put_u32(&mut out, word);
                            }
                        }
                    }
                    put_u32(
                        &mut out,
                        count_u32(a.root_translation.len(), "skeleton_anim root frames")?,
                    );
                    for key in &a.root_translation {
                        put_i32(&mut out, key.frame_index);
                        put_vec3(&mut out, key.translation);
                    }
                }
            }
            SectionBody::Body(entries) => {
                put_u32(&mut out, count_u32(entries.len(), "body")?);
                for b in entries {
                    check_tag_len(&b.name_raw, "body name")?;
                    put_tag(&mut out, &b.name_raw);
                    write_body_part(&mut out, &b.root, 0)?;
                }
            }
            SectionBody::End => {}
        }
    }
    if !matches!(doc.sections.last().map(|s| &s.body), Some(SectionBody::End)) {
        return Err("invalid BRF: document does not end with an `end` section".to_string());
    }
    if out.len() as u64 > MAX_BRF_BYTES {
        return Err(format!(
            "invalid BRF: serialized size {} exceeds the {}-byte (256 MB) limit",
            out.len(),
            MAX_BRF_BYTES
        ));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Editing helpers
// ---------------------------------------------------------------------------

fn validate_new_name(name: &[u8], max: usize, ctx: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(format!("{ctx} must not be empty"));
    }
    if name.len() > max {
        return Err(format!("{ctx} is {} bytes; maximum is {max}", name.len()));
    }
    Ok(())
}

fn insert_new_section(doc: &mut BrfDoc, body: SectionBody) {
    let tag = body.canonical_tag().to_vec();
    let rank = body.rank();
    let idx = doc
        .sections
        .iter()
        .position(|s| s.body.rank() > rank)
        .unwrap_or(doc.sections.len());
    doc.sections.insert(idx, Section { tag_raw: tag, body });
}

impl BrfDoc {
    /// New Warband document: canonical `rfver ` 1 first section + `end`.
    pub fn new_warband() -> Self {
        BrfDoc {
            sections: vec![
                Section {
                    tag_raw: b"rfver ".to_vec(),
                    body: SectionBody::Rfver(1),
                },
                Section {
                    tag_raw: b"end".to_vec(),
                    body: SectionBody::End,
                },
            ],
        }
    }

    /// New 1.011 document without `rfver`: just `end` until records are added.
    pub fn new_legacy() -> Self {
        BrfDoc {
            sections: vec![Section {
                tag_raw: b"end".to_vec(),
                body: SectionBody::End,
            }],
        }
    }

    pub fn texture(&self, name: &[u8]) -> Option<&TextureEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::Texture(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn shader(&self, name: &[u8]) -> Option<&ShaderEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::Shader(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn material(&self, name: &[u8]) -> Option<&MaterialEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::Material(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn mesh(&self, name: &[u8]) -> Option<&MeshEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::Mesh(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn skeleton(&self, name: &[u8]) -> Option<&SkeletonEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::Skeleton(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn animation(&self, name: &[u8]) -> Option<&AnimationEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::SkeletonAnim(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn body(&self, name: &[u8]) -> Option<&BodyEntry> {
        self.sections.iter().find_map(|s| match &s.body {
            SectionBody::Body(v) => v.iter().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn mesh_mut(&mut self, name: &[u8]) -> Option<&mut MeshEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::Mesh(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn material_mut(&mut self, name: &[u8]) -> Option<&mut MaterialEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::Material(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn texture_mut(&mut self, name: &[u8]) -> Option<&mut TextureEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::Texture(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn shader_mut(&mut self, name: &[u8]) -> Option<&mut ShaderEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::Shader(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn skeleton_mut(&mut self, name: &[u8]) -> Option<&mut SkeletonEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::Skeleton(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn animation_mut(&mut self, name: &[u8]) -> Option<&mut AnimationEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::SkeletonAnim(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    pub fn body_mut(&mut self, name: &[u8]) -> Option<&mut BodyEntry> {
        self.sections.iter_mut().find_map(|s| match &mut s.body {
            SectionBody::Body(v) => v.iter_mut().find(|e| e.name_raw == name),
            _ => None,
        })
    }

    // -- rename ------------------------------------------------------------

    pub fn rename_mesh(&mut self, old: &[u8], new: &[u8]) -> Result<(), String> {
        validate_new_name(new, MAX_TAG_NAME, "mesh name")?;
        if old != new && self.mesh(new).is_some() {
            return Err(format!("mesh `{}` already exists", lossy(new)));
        }
        let m = self
            .mesh_mut(old)
            .ok_or_else(|| format!("mesh `{}` not found", lossy(old)))?;
        m.name_raw = new.to_vec();
        Ok(())
    }

    /// Rename a material and update every mesh `material` reference holding
    /// the old name. Returns the number of mesh references updated.
    pub fn rename_material(&mut self, old: &[u8], new: &[u8]) -> Result<usize, String> {
        validate_new_name(new, MAX_TAG_NAME, "material name")?;
        if old != new && self.material(new).is_some() {
            return Err(format!("material `{}` already exists", lossy(new)));
        }
        let m = self
            .material_mut(old)
            .ok_or_else(|| format!("material `{}` not found", lossy(old)))?;
        m.name_raw = new.to_vec();
        let mut updated = 0usize;
        if old != new {
            for sec in &mut self.sections {
                if let SectionBody::Mesh(meshes) = &mut sec.body {
                    for mesh in meshes {
                        if mesh.material_raw == old {
                            mesh.material_raw = new.to_vec();
                            updated += 1;
                        }
                    }
                }
            }
        }
        Ok(updated)
    }

    /// Rename a texture and update material slot references. Returns the
    /// number of material slot references updated.
    pub fn rename_texture(&mut self, old: &[u8], new: &[u8]) -> Result<usize, String> {
        validate_new_name(new, MAX_TAG_NAME, "texture name")?;
        if old != new && self.texture(new).is_some() {
            return Err(format!("texture `{}` already exists", lossy(new)));
        }
        let t = self
            .texture_mut(old)
            .ok_or_else(|| format!("texture `{}` not found", lossy(old)))?;
        t.name_raw = new.to_vec();
        let mut updated = 0usize;
        if old != new {
            for sec in &mut self.sections {
                if let SectionBody::Material(mats) = &mut sec.body {
                    for mat in mats {
                        for slot in [
                            MaterialSlot::DiffuseA,
                            MaterialSlot::DiffuseB,
                            MaterialSlot::Bump,
                            MaterialSlot::Environ,
                            MaterialSlot::Specular,
                        ] {
                            let value = mat.slot_raw_mut(slot);
                            if value.as_slice() == old {
                                *value = new.to_vec();
                                updated += 1;
                            }
                        }
                    }
                }
            }
        }
        Ok(updated)
    }

    /// Rename a shader and update material `shader` references. Returns the
    /// number of material references updated.
    pub fn rename_shader(&mut self, old: &[u8], new: &[u8]) -> Result<usize, String> {
        validate_new_name(new, MAX_TAG_NAME, "shader name")?;
        if old != new && self.shader(new).is_some() {
            return Err(format!("shader `{}` already exists", lossy(new)));
        }
        let s = self
            .shader_mut(old)
            .ok_or_else(|| format!("shader `{}` not found", lossy(old)))?;
        s.name_raw = new.to_vec();
        let mut updated = 0usize;
        if old != new {
            for sec in &mut self.sections {
                if let SectionBody::Material(mats) = &mut sec.body {
                    for mat in mats {
                        if mat.shader_raw == old {
                            mat.shader_raw = new.to_vec();
                            updated += 1;
                        }
                    }
                }
            }
        }
        Ok(updated)
    }

    pub fn rename_skeleton(&mut self, old: &[u8], new: &[u8]) -> Result<(), String> {
        validate_new_name(new, MAX_TAG_NAME, "skeleton name")?;
        if old != new && self.skeleton(new).is_some() {
            return Err(format!("skeleton `{}` already exists", lossy(new)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Skeleton(v) = &mut sec.body {
                if let Some(e) = v.iter_mut().find(|e| e.name_raw == old) {
                    e.name_raw = new.to_vec();
                    return Ok(());
                }
            }
        }
        Err(format!("skeleton `{}` not found", lossy(old)))
    }

    pub fn rename_animation(&mut self, old: &[u8], new: &[u8]) -> Result<(), String> {
        validate_new_name(new, MAX_TAG_NAME, "skeleton_anim name")?;
        if old != new && self.animation(new).is_some() {
            return Err(format!("skeleton_anim `{}` already exists", lossy(new)));
        }
        for sec in &mut self.sections {
            if let SectionBody::SkeletonAnim(v) = &mut sec.body {
                if let Some(e) = v.iter_mut().find(|e| e.name_raw == old) {
                    e.name_raw = new.to_vec();
                    return Ok(());
                }
            }
        }
        Err(format!("skeleton_anim `{}` not found", lossy(old)))
    }

    pub fn rename_body(&mut self, old: &[u8], new: &[u8]) -> Result<(), String> {
        validate_new_name(new, MAX_TAG_NAME, "body name")?;
        if old != new && self.body(new).is_some() {
            return Err(format!("body `{}` already exists", lossy(new)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Body(v) = &mut sec.body {
                if let Some(e) = v.iter_mut().find(|e| e.name_raw == old) {
                    e.name_raw = new.to_vec();
                    return Ok(());
                }
            }
        }
        Err(format!("body `{}` not found", lossy(old)))
    }

    // -- flags -------------------------------------------------------------

    fn rfver_before_section(&self, section_idx: usize) -> Option<u32> {
        let mut state = None;
        for sec in &self.sections[..section_idx] {
            if let SectionBody::Rfver(v) = sec.body {
                state = Some(v);
            }
        }
        state
    }

    /// Change mesh flags. Layout bits (`0x10000`/`0x20000`) may only change
    /// when the stored vertex records already match the new layout; use this
    /// to toggle user/unknown bits safely — layout conversion is intentionally
    /// explicit, not silent.
    pub fn set_mesh_flags(&mut self, name: &[u8], new_flags: u32) -> Result<(), String> {
        let mut found: Option<(usize, usize)> = None;
        'outer: for (si, sec) in self.sections.iter().enumerate() {
            if let SectionBody::Mesh(meshes) = &sec.body {
                for (mi, mesh) in meshes.iter().enumerate() {
                    if mesh.name_raw == name {
                        found = Some((si, mi));
                        break 'outer;
                    }
                }
            }
        }
        let (si, mi) = found.ok_or_else(|| format!("mesh `{}` not found", lossy(name)))?;
        let rfver_state = self.rfver_before_section(si);
        let layout = expected_layout(rfver_state, new_flags, &lossy(name))?;
        if let SectionBody::Mesh(meshes) = &mut self.sections[si].body {
            let mesh = &mut meshes[mi];
            if let Some((vi, v)) = mesh
                .vertices
                .iter()
                .enumerate()
                .find(|(_, v)| v.payload.layout() != layout)
            {
                return Err(format!(
                    "mesh `{}` flags 0x{:08X} select {:?} vertex layout but vertex {vi} stores {:?} records; vertex payload conversion is required",
                    lossy(name),
                    new_flags,
                    layout,
                    v.payload.layout()
                ));
            }
            mesh.flags = new_flags;
        }
        Ok(())
    }

    pub fn set_material_flags(&mut self, name: &[u8], flags: u32) -> Result<(), String> {
        let m = self
            .material_mut(name)
            .ok_or_else(|| format!("material `{}` not found", lossy(name)))?;
        m.flags = flags;
        Ok(())
    }

    pub fn set_texture_flags(&mut self, name: &[u8], flags: u32) -> Result<(), String> {
        let t = self
            .texture_mut(name)
            .ok_or_else(|| format!("texture `{}` not found", lossy(name)))?;
        t.flags = flags;
        Ok(())
    }

    pub fn set_shader_flags(&mut self, name: &[u8], flags: u32) -> Result<(), String> {
        let s = self
            .shader_mut(name)
            .ok_or_else(|| format!("shader `{}` not found", lossy(name)))?;
        s.flags = flags;
        Ok(())
    }

    // -- material edits ----------------------------------------------------

    pub fn set_material_shader(&mut self, name: &[u8], shader: &[u8]) -> Result<(), String> {
        validate_new_name(shader, MAX_TAG_NAME, "material shader name")?;
        let m = self
            .material_mut(name)
            .ok_or_else(|| format!("material `{}` not found", lossy(name)))?;
        m.shader_raw = shader.to_vec();
        Ok(())
    }

    /// Replace one material texture slot. Empty values are rejected: unused
    /// slots are the literal `none`, and `specular` must never be length 0.
    pub fn set_material_slot(
        &mut self,
        name: &[u8],
        slot: MaterialSlot,
        value: &[u8],
    ) -> Result<(), String> {
        if value.is_empty() {
            return Err("material slot value must not be empty; use `none` for an unused slot".to_string());
        }
        validate_new_name(value, MAX_TAG_NAME, "material slot value")?;
        let m = self
            .material_mut(name)
            .ok_or_else(|| format!("material `{}` not found", lossy(name)))?;
        *m.slot_raw_mut(slot) = value.to_vec();
        Ok(())
    }

    pub fn set_material_specular_values(
        &mut self,
        name: &[u8],
        coeff: f32,
        rgb: [f32; 3],
    ) -> Result<(), String> {
        let m = self
            .material_mut(name)
            .ok_or_else(|| format!("material `{}` not found", lossy(name)))?;
        m.coeff_bits = coeff.to_bits();
        m.spec_rgb_bits = [rgb[0].to_bits(), rgb[1].to_bits(), rgb[2].to_bits()];
        Ok(())
    }

    /// Repair parsed legacy fixtures that contain zero-length material slots:
    /// replaces every empty texture slot (including `specular`) with `none`.
    /// Returns the number of slots changed.
    pub fn fill_empty_material_slots_with_none(&mut self) -> usize {
        let mut changed = 0usize;
        for sec in &mut self.sections {
            if let SectionBody::Material(mats) = &mut sec.body {
                for mat in mats {
                    for slot in [
                        MaterialSlot::DiffuseA,
                        MaterialSlot::DiffuseB,
                        MaterialSlot::Bump,
                        MaterialSlot::Environ,
                        MaterialSlot::Specular,
                    ] {
                        let value = mat.slot_raw_mut(slot);
                        if value.is_empty() {
                            *value = b"none".to_vec();
                            changed += 1;
                        }
                    }
                }
            }
        }
        changed
    }

    // -- add ---------------------------------------------------------------

    pub fn add_texture(&mut self, entry: TextureEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "texture name")?;
        if self.texture(&entry.name_raw).is_some() {
            return Err(format!("texture `{}` already exists", lossy(&entry.name_raw)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Texture(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::Texture(vec![entry]));
        Ok(())
    }

    pub fn add_shader(&mut self, entry: ShaderEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "shader name")?;
        if self.shader(&entry.name_raw).is_some() {
            return Err(format!("shader `{}` already exists", lossy(&entry.name_raw)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Shader(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::Shader(vec![entry]));
        Ok(())
    }

    pub fn add_material(&mut self, mut entry: MaterialEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "material name")?;
        if self.material(&entry.name_raw).is_some() {
            return Err(format!("material `{}` already exists", lossy(&entry.name_raw)));
        }
        // New materials use `none` for empty texture slots; never write length 0.
        for slot in [
            MaterialSlot::DiffuseA,
            MaterialSlot::DiffuseB,
            MaterialSlot::Bump,
            MaterialSlot::Environ,
            MaterialSlot::Specular,
        ] {
            if entry.slot_raw(slot).is_empty() {
                *entry.slot_raw_mut(slot) = b"none".to_vec();
            }
        }
        for sec in &mut self.sections {
            if let SectionBody::Material(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::Material(vec![entry]));
        Ok(())
    }

    pub fn add_mesh(&mut self, entry: MeshEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "mesh name")?;
        if self.mesh(&entry.name_raw).is_some() {
            return Err(format!("mesh `{}` already exists", lossy(&entry.name_raw)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Mesh(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::Mesh(vec![entry]));
        Ok(())
    }

    pub fn add_skeleton(&mut self, entry: SkeletonEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "skeleton name")?;
        if self.skeleton(&entry.name_raw).is_some() {
            return Err(format!("skeleton `{}` already exists", lossy(&entry.name_raw)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Skeleton(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::Skeleton(vec![entry]));
        Ok(())
    }

    pub fn add_animation(&mut self, entry: AnimationEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "skeleton_anim name")?;
        if self.animation(&entry.name_raw).is_some() {
            return Err(format!("skeleton_anim `{}` already exists", lossy(&entry.name_raw)));
        }
        for sec in &mut self.sections {
            if let SectionBody::SkeletonAnim(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::SkeletonAnim(vec![entry]));
        Ok(())
    }

    pub fn add_body(&mut self, entry: BodyEntry) -> Result<(), String> {
        validate_new_name(&entry.name_raw, MAX_TAG_NAME, "body name")?;
        if self.body(&entry.name_raw).is_some() {
            return Err(format!("body `{}` already exists", lossy(&entry.name_raw)));
        }
        for sec in &mut self.sections {
            if let SectionBody::Body(v) = &mut sec.body {
                v.push(entry);
                return Ok(());
            }
        }
        insert_new_section(self, SectionBody::Body(vec![entry]));
        Ok(())
    }

    // -- remove ------------------------------------------------------------

    pub fn remove_texture(&mut self, name: &[u8]) -> Result<TextureEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::Texture(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("texture `{}` not found", lossy(name)))
    }

    pub fn remove_shader(&mut self, name: &[u8]) -> Result<ShaderEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::Shader(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("shader `{}` not found", lossy(name)))
    }

    pub fn remove_material(&mut self, name: &[u8]) -> Result<MaterialEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::Material(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("material `{}` not found", lossy(name)))
    }

    pub fn remove_mesh(&mut self, name: &[u8]) -> Result<MeshEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::Mesh(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("mesh `{}` not found", lossy(name)))
    }

    pub fn remove_skeleton(&mut self, name: &[u8]) -> Result<SkeletonEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::Skeleton(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("skeleton `{}` not found", lossy(name)))
    }

    pub fn remove_animation(&mut self, name: &[u8]) -> Result<AnimationEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::SkeletonAnim(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("skeleton_anim `{}` not found", lossy(name)))
    }

    pub fn remove_body(&mut self, name: &[u8]) -> Result<BodyEntry, String> {
        for sec in &mut self.sections {
            if let SectionBody::Body(v) = &mut sec.body {
                if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                    return Ok(v.remove(pos));
                }
            }
        }
        Err(format!("body `{}` not found", lossy(name)))
    }

}

// -- duplicate --------------------------------------------------------------
macro_rules! duplicate_record {
    ($method:ident, $variant:ident, $ty:ty, $kind:literal) => {
        pub fn $method(&mut self, name: &[u8], new_name: &[u8]) -> Result<(), String> {
            validate_new_name(new_name, MAX_TAG_NAME, concat!($kind, " name"))?;
            if name != new_name {
                let exists = self.sections.iter().any(|s| match &s.body {
                    SectionBody::$variant(v) => {
                        v.iter().any(|e| e.name_raw == new_name)
                    }
                    _ => false,
                });
                if exists {
                    return Err(format!(
                        "{} `{}` already exists",
                        $kind,
                        lossy(new_name)
                    ));
                }
            }
            for sec in &mut self.sections {
                if let SectionBody::$variant(v) = &mut sec.body {
                    if let Some(pos) = v.iter().position(|e| e.name_raw == name) {
                        let mut copy = v[pos].clone();
                        copy.name_raw = new_name.to_vec();
                        v.insert(pos + 1, copy);
                        return Ok(());
                    }
                }
            }
            Err(format!("{} `{}` not found", $kind, lossy(name)))
        }
    };
}

impl BrfDoc {
    duplicate_record!(duplicate_texture, Texture, TextureEntry, "texture");
    duplicate_record!(duplicate_shader, Shader, ShaderEntry, "shader");
    duplicate_record!(duplicate_material, Material, MaterialEntry, "material");
    duplicate_record!(duplicate_mesh, Mesh, MeshEntry, "mesh");
    duplicate_record!(duplicate_skeleton, Skeleton, SkeletonEntry, "skeleton");
    duplicate_record!(
        duplicate_animation,
        SkeletonAnim,
        AnimationEntry,
        "skeleton_anim"
    );
    duplicate_record!(duplicate_body, Body, BodyEntry, "body");
}

// ---------------------------------------------------------------------------
// File I/O
// ---------------------------------------------------------------------------

/// Read and parse a BRF file, rejecting files over [`MAX_BRF_BYTES`] from
/// metadata before allocating.
pub fn read_brf_file(path: &Path) -> Result<BrfDoc, String> {
    let meta = fs::metadata(path)
        .map_err(|e| format!("cannot stat `{}`: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("`{}` is not a regular file", path.display()));
    }
    if meta.len() > MAX_BRF_BYTES {
        return Err(format!(
            "BRF file `{}` is {} bytes, over the {}-byte (256 MB) limit",
            path.display(),
            meta.len(),
            MAX_BRF_BYTES
        ));
    }
    let bytes = fs::read(path)
        .map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
    parse_brf_lossless(&bytes)
        .map_err(|e| format!("{}: {e}", path.display()))
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_sibling_path(parent: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = std::ffi::OsString::from(".");
    name.push(file_name);
    name.push(format!(
        ".uw-brf-{}-{counter}.tmp",
        std::process::id()
    ));
    parent.join(name)
}

/// Atomically save `doc` to `path`.
///
/// 1. The entire document is validated and serialized in memory first; a
///    validation error returns before touching the filesystem at all.
/// 2. Bytes go to a freshly created temp file in the same directory, which
///    is flushed and `sync_all`ed.
/// 3. The temp file is renamed over `path` (atomic same-volume replace).
/// 4. Any failure removes the temp file, leaving an existing `path` untouched
///    and never leaving a `.tmp` sibling behind.
pub fn save_atomic(doc: &BrfDoc, path: &Path) -> Result<(), String> {
    let bytes = write_brf(doc)?;
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("save target `{}` has no file name", path.display()))?;
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.is_dir() {
        return Err(format!(
            "save target directory `{}` does not exist",
            parent.display()
        ));
    }
    // Refuse to rename over an existing directory up front (also keeps the
    // error message clear); a racing directory is still handled by the
    // cleanup path below.
    if path.is_dir() {
        return Err(format!(
            "save target `{}` is a directory",
            path.display()
        ));
    }
    let tmp = temp_sibling_path(parent, file_name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("cannot create temp file `{}`: {e}", tmp.display()))?;
    let write_result = (|| -> std::io::Result<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if let Err(e) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "failed writing temp file `{}` for `{}`: {e}",
            tmp.display(),
            path.display()
        ));
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "failed replacing `{}` atomically: {e}",
            path.display()
        ));
    }
    Ok(())
}
