//! BRF (Binary Resource File) reader for Mount & Blade 1.011 / Warband
//! `.brf` files — pure, std-only byte-cursor parser (no I/O, no window code).
//!
//! Format facts and field templates: `docs/bilgi/brf-formati.md` (night BRF
//! audit cross-checked against Swyter's Unlicense 010-Editor template
//! `mab_brf_file.bt`; no GPL OpenBRF code copied). Sections are rgltag-named
//! (`u32` length + bytes, little-endian) with **no per-section length**, so an
//! unknown tag is an error carrying its byte offset — there is no safe way to
//! skip past a section we do not model.
//!
//! Shader/body/skeleton/skeleton_anim sections are parsed-and-skipped: names
//! are kept, and skipping consumes the exact field bytes of each template, so
//! a corrupt count fails as a truncation error instead of silently
//! desynchronising. Every count is validated against the remaining bytes
//! before any allocation sized by it.
//!
//! [`parse_brf_materials_fast`] is the materials-only sibling scan: it walks
//! the same section/count framing but bulk-skips every non-material body
//! (mesh positions/vertices/triangles included) without decoding it, and
//! returns only the materials map. Its validation gaps relative to
//! [`parse_brf`] are documented on the function itself.

use std::collections::BTreeMap;

/// Hard size ceiling for a `.brf` handed to the parser (256 MB). Checked both
/// by the Tauri commands (from file metadata, before reading) and here.
pub const MAX_BRF_BYTES: u64 = 256 * 1024 * 1024;

/// Mesh flag bit: vertex records carry a tangent (3×`f32` + 1 handedness byte)
/// before the UV pair (Warband tangent-space meshes).
pub const MESH_FLAG_HAS_TANGENT: u32 = 0x1_0000;
/// Mesh flag bit: Warband vertex layout (UV pair only). Without it the 1.011
/// layout applies (UV pair plus a second, unused UV pair).
pub const MESH_FLAG_WARBAND_FORMAT: u32 = 0x2_0000;
/// The standard mesh-flag bases once the two Warband format bits are cleared.
/// Measured over all 18,539 Native/Viking Conquest meshes (2026-12-11): the
/// masked base is always 0 or 1 — decimal 30000 never occurs (the old note
/// confused hex `0x30000`, which is exactly the two format bits, with decimal).
pub const STANDARD_MESH_FLAG: u32 = 0;
/// Building variant of [`STANDARD_MESH_FLAG`].
pub const STANDARD_MESH_FLAG_BUILDING: u32 = 1;

/// Axis-aligned bounding box over a mesh's position list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrfBbox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// One `texture` entry: a reference from a material to a `.dds` file on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct BrfTextureRef {
    pub name: String,
    pub flags: u32,
}

/// One `shader` entry (name/flags kept; the rest is parsed-and-skipped).
#[derive(Debug, Clone, PartialEq)]
pub struct BrfShaderRef {
    pub name: String,
    pub flags: u32,
}

/// One `material` entry with its texture-slot names (empty string = unused).
#[derive(Debug, Clone, PartialEq)]
pub struct BrfMaterial {
    pub name: String,
    pub flags: u32,
    pub shader_name: String,
    pub diffuse_a: String,
    pub diffuse_b: String,
    pub bump: String,
    pub environ: String,
    pub specular: String,
    pub specular_coeff: f32,
    pub specular_color: [f32; 3],
}

/// One vertex record. `pos_idx` indexes into [`BrfMesh::positions`]; the
/// stored position is expanded by the DTO layer. `uv2` is the 1.011 second
/// UV pair (parsed for layout, unused by the DTOs).
#[derive(Debug, Clone, PartialEq)]
pub struct BrfVertex {
    pub pos_idx: i32,
    /// Raw stored color word (bytes R,G,B,A in file order).
    pub color: u32,
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub uv2: Option<[f32; 2]>,
    /// Warband tangent-space field: tangent vector + handedness byte.
    pub tangent: Option<([f32; 3], u8)>,
}

/// One `mesh` entry (base frame only; extra frames and skinning weights are
/// parsed-and-skipped, their counts kept).
#[derive(Debug, Clone, PartialEq)]
pub struct BrfMesh {
    pub name: String,
    pub flags: u32,
    pub material_name: String,
    /// Deduplicated position list (`pos_cnt` × 3×`f32`).
    pub positions: Vec<[f32; 3]>,
    pub vertices: Vec<BrfVertex>,
    /// Triangle vertex indices (into `vertices`), validated at parse time.
    pub triangles: Vec<[u32; 3]>,
    /// Number of extra vertex frames (morph targets) present but not expanded.
    pub extra_frames: u32,
    /// Number of skinning bone-influence groups present but not expanded.
    pub bone_groups: u32,
    /// Vertex layout actually consumed at parse time: Warband (UV pair,
    /// optional tangent) only when the file carries `rfver` 1 *and* the mesh
    /// flag bit is set; otherwise the 1.011 layout (two UV pairs). Some mod
    /// files omit `rfver` yet set the Warband flag bits while storing
    /// 1.011-layout vertices (owner evidence 2026-12-13: Light & Darkness
    /// `wb_plus_blackjack_item.brf`, 59 meshes) — flags alone desynchronise.
    pub warband_layout: bool,
}

impl BrfMesh {
    /// Bounding box over the deduplicated position list (`None` when empty).
    pub fn bbox(&self) -> Option<BrfBbox> {
        let first = *self.positions.first()?;
        let (mut min, mut max) = (first, first);
        for p in &self.positions[1..] {
            for i in 0..3 {
                if p[i] < min[i] {
                    min[i] = p[i];
                }
                if p[i] > max[i] {
                    max[i] = p[i];
                }
            }
        }
        Some(BrfBbox { min, max })
    }

    /// True when the vertices were actually stored in the Warband layout
    /// (see [`BrfMesh::warband_layout`]; the raw flag bit alone does not
    /// decide it — a file without `rfver` 1 stores the 1.011 layout even
    /// when the bit is set).
    pub fn warband_format(&self) -> bool {
        self.warband_layout
    }

    /// True when vertices carry a tangent field (only meaningful together
    /// with [`BrfMesh::warband_format`]).
    pub fn has_tangents(&self) -> bool {
        self.warband_format() && self.flags & MESH_FLAG_HAS_TANGENT != 0
    }
}

/// The standard-flag warning for one mesh, if any. The comparison ignores the
/// two Warband format bits (tangent-space / Warband layout): those describe
/// the on-disk vertex layout, not the user-facing flag base, so any mesh whose
/// base (flags with the format bits cleared) is 0 or 1 is standard — which is
/// every mesh in the shipped games (measured 2026-12-11). Single source for
/// both the summary and the mesh-detail DTOs.
pub fn mesh_flag_warning(mesh: &BrfMesh) -> Option<String> {
    let base = mesh.flags & !(MESH_FLAG_HAS_TANGENT | MESH_FLAG_WARBAND_FORMAT);
    if base == STANDARD_MESH_FLAG || base == STANDARD_MESH_FLAG_BUILDING {
        None
    } else {
        Some(format!(
            "mesh '{}' has flags {flags} (0x{flags:08X}); with the Warband format bits \
             cleared that is {base}, not the standard {STANDARD} (or {BUILDING} for buildings)",
            mesh.name,
            flags = mesh.flags,
            base = base,
            STANDARD = STANDARD_MESH_FLAG,
            BUILDING = STANDARD_MESH_FLAG_BUILDING,
        ))
    }
}

/// A fully parsed `.brf` file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BrfFile {
    /// `rfver` section value (`None` = 1.011 file without the section).
    pub rfver: Option<u32>,
    pub textures: Vec<BrfTextureRef>,
    pub shaders: Vec<BrfShaderRef>,
    pub materials: Vec<BrfMaterial>,
    pub meshes: Vec<BrfMesh>,
    /// Collision-body names (`body` section, bodies parsed-and-skipped).
    pub bodies: Vec<String>,
    pub skeletons: Vec<String>,
    pub skeleton_anims: Vec<String>,
    /// Non-fatal findings (unexpected `rfver` value, missing `end`, mesh
    /// standard-flag warnings).
    pub warnings: Vec<String>,
}

impl BrfFile {
    /// True when an `rfver` section with the Warband value (1) was present.
    pub fn warband(&self) -> bool {
        self.rfver == Some(1)
    }

    pub fn material(&self, name: &str) -> Option<&BrfMaterial> {
        self.materials.iter().find(|m| m.name == name)
    }

    pub fn mesh(&self, name: &str) -> Option<&BrfMesh> {
        self.meshes.iter().find(|m| m.name == name)
    }
}

// ---------------------------------------------------------------------------
// Byte cursor
// ---------------------------------------------------------------------------

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Cursor { bytes, pos: 0 }
    }

    fn offset(&self) -> usize {
        self.pos
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn read_bytes(&mut self, n: usize, ctx: &str) -> Result<&'a [u8], String> {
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

    fn skip(&mut self, n: usize, ctx: &str) -> Result<(), String> {
        self.read_bytes(n, ctx)?;
        Ok(())
    }

    fn read_u8(&mut self, ctx: &str) -> Result<u8, String> {
        Ok(self.read_bytes(1, ctx)?[0])
    }

    fn read_u32(&mut self, ctx: &str) -> Result<u32, String> {
        let b = self.read_bytes(4, ctx)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self, ctx: &str) -> Result<i32, String> {
        Ok(self.read_u32(ctx)? as i32)
    }

    fn read_f32(&mut self, ctx: &str) -> Result<f32, String> {
        Ok(f32::from_bits(self.read_u32(ctx)?))
    }

    fn read_vec3(&mut self, ctx: &str) -> Result<[f32; 3], String> {
        Ok([
            self.read_f32(ctx)?,
            self.read_f32(ctx)?,
            self.read_f32(ctx)?,
        ])
    }

    /// rgltag: `u32` length + that many bytes, decoded lossily (names in the
    /// wild are ASCII; a lossy decode keeps a stray byte from aborting a
    /// whole file, and the length check still bounds the slice).
    fn read_tag(&mut self, ctx: &str) -> Result<String, String> {
        let at = self.pos;
        let len = self.read_u32(ctx)? as usize;
        if len > self.remaining() {
            return Err(format!(
                "truncated BRF at offset {at}: rgltag length {len} for {ctx} exceeds {} remaining bytes",
                self.remaining()
            ));
        }
        let raw = self.read_bytes(len, ctx)?;
        Ok(String::from_utf8_lossy(raw).into_owned())
    }

    /// rgltag framing without allocating or decoding the bytes: the length
    /// word is validated against the remaining bytes exactly as in
    /// [`Cursor::read_tag`], then the payload is skipped in bulk. Used by the
    /// materials-only fast scan for names it does not need.
    fn skip_tag(&mut self, ctx: &str) -> Result<(), String> {
        let at = self.pos;
        let len = self.read_u32(ctx)? as usize;
        if len > self.remaining() {
            return Err(format!(
                "truncated BRF at offset {at}: rgltag length {len} for {ctx} exceeds {} remaining bytes",
                self.remaining()
            ));
        }
        self.skip(len, ctx)
    }

    /// Validate a `u32` count against the remaining bytes (as
    /// [`Cursor::ensure_count`]) and bulk-skip `count × each` bytes without
    /// decoding them. Returns the validated count for callers that also need
    /// it (none today beyond the skip itself).
    fn skip_counted(&mut self, count: u32, each: usize, ctx: &str) -> Result<usize, String> {
        let count = self.ensure_count(count, each, ctx)?;
        self.skip(count * each, ctx)?;
        Ok(count)
    }

    /// Validate a `u32` count against the remaining bytes *before* allocating
    /// or looping: `count × min_each` must fit in what is left of the file.
    fn ensure_count(&self, count: u32, min_each: usize, ctx: &str) -> Result<usize, String> {
        let count = count as usize;
        let need = (count as u64) * (min_each as u64);
        if need > self.remaining() as u64 {
            return Err(format!(
                "truncated BRF at offset {}: count {count} for {ctx} needs at least {need} bytes \
                 ({} each), only {} left",
                self.pos,
                min_each,
                self.remaining()
            ));
        }
        Ok(count)
    }

    fn skip_vec3s(&mut self, count: u32, ctx: &str) -> Result<(), String> {
        let count = self.ensure_count(count, 12, ctx)?;
        self.skip(count * 12, ctx)
    }
}

// ---------------------------------------------------------------------------
// Section parsers
// ---------------------------------------------------------------------------

fn parse_textures(cur: &mut Cursor<'_>, out: &mut Vec<BrfTextureRef>) -> Result<(), String> {
    let count = cur.read_u32("texture count")?;
    let count = cur.ensure_count(count, 8, "texture entries")?;
    for _ in 0..count {
        let name = cur.read_tag("texture name")?;
        let flags = cur.read_u32("texture flags")?;
        out.push(BrfTextureRef { name, flags });
    }
    Ok(())
}

fn parse_shaders(cur: &mut Cursor<'_>, out: &mut Vec<BrfShaderRef>) -> Result<(), String> {
    let count = cur.read_u32("shader count")?;
    // Per shader at minimum: name tag, flags, unk_zero, technique tag,
    // alt_count, entry count — the entry/alt bodies are validated as read.
    let count = cur.ensure_count(count, 24, "shader entries")?;
    for _ in 0..count {
        let name = cur.read_tag("shader name")?;
        let flags = cur.read_u32("shader flags")?;
        cur.read_u32("shader unk_zero")?;
        let _technique = cur.read_tag("shader technique")?;
        let alt_count = cur.read_u32("shader alt-texture count")?;
        let alt_count = cur.ensure_count(alt_count, 4, "shader alt names")?;
        for _ in 0..alt_count {
            cur.read_tag("shader alt name")?;
        }
        let entry_count = cur.read_u32("shader option count")?;
        let entry_count = cur.ensure_count(entry_count, 16, "shader options")?;
        cur.skip(entry_count * 16, "shader options")?;
        out.push(BrfShaderRef { name, flags });
    }
    Ok(())
}

fn parse_materials(cur: &mut Cursor<'_>, out: &mut Vec<BrfMaterial>) -> Result<(), String> {
    let count = cur.read_u32("material count")?;
    // Per material at minimum: name+flags+5 slot tags (28) + coeff/spec (16).
    let count = cur.ensure_count(count, 44, "material entries")?;
    for _ in 0..count {
        let name = cur.read_tag("material name")?;
        let flags = cur.read_u32("material flags")?;
        let shader_name = cur.read_tag("material shader name")?;
        let diffuse_a = cur.read_tag("material diffuse_a")?;
        let diffuse_b = cur.read_tag("material diffuse_b")?;
        let bump = cur.read_tag("material bump")?;
        let environ = cur.read_tag("material environ")?;
        let specular = cur.read_tag("material specular")?;
        let specular_coeff = cur.read_f32("material specular coeff")?;
        let specular_color = [
            cur.read_f32("material specular color")?,
            cur.read_f32("material specular color")?,
            cur.read_f32("material specular color")?,
        ];
        out.push(BrfMaterial {
            name,
            flags,
            shader_name,
            diffuse_a,
            diffuse_b,
            bump,
            environ,
            specular,
            specular_coeff,
            specular_color,
        });
    }
    Ok(())
}

fn parse_meshes(cur: &mut Cursor<'_>, warband_file: bool) -> Result<Vec<BrfMesh>, String> {
    let count = cur.read_u32("mesh count")?;
    // Per mesh at minimum: name+flags+material tags and the five count words.
    let count = cur.ensure_count(count, 36, "mesh entries")?;
    let mut meshes = Vec::with_capacity(count);
    for _ in 0..count {
        let name = cur.read_tag("mesh name")?;
        let flags = cur.read_u32("mesh flags")?;
        let material_name = cur.read_tag("mesh material name")?;

        let pos_count = cur.read_u32("mesh position count")?;
        let pos_count = cur.ensure_count(pos_count, 12, "mesh positions")?;
        let mut positions = Vec::with_capacity(pos_count);
        for _ in 0..pos_count {
            positions.push(cur.read_vec3("mesh position")?);
        }

        // Skinning bone-influence groups: parsed-and-skipped.
        let bone_groups = cur.read_u32("mesh bone-group count")?;
        let bone_groups = cur.ensure_count(bone_groups, 8, "mesh bone groups")?;
        for _ in 0..bone_groups {
            cur.read_u32("mesh bone-group bone id")?;
            let inner = cur.read_u32("mesh bone-group entry count")?;
            let inner = cur.ensure_count(inner, 8, "mesh bone-group entries")?;
            cur.skip(inner * 8, "mesh bone-group entries")?;
        }

        // Extra vertex frames (morph targets): parsed-and-skipped.
        let extra_frames = cur.read_u32("mesh extra-frame count")?;
        let extra_frames = cur.ensure_count(extra_frames, 12, "mesh extra frames")?;
        for _ in 0..extra_frames {
            cur.read_u32("mesh extra-frame time")?;
            let n = cur.read_u32("mesh extra-frame position count")?;
            cur.skip_vec3s(n, "mesh extra-frame positions")?;
            let n = cur.read_u32("mesh extra-frame normal count")?;
            cur.skip_vec3s(n, "mesh extra-frame normals")?;
        }

        // Layout family is decided by the file version first: only an
        // `rfver` 1 file stores Warband-layout vertices. A file without
        // `rfver` is 1.011-layout even when mesh flags carry the Warband
        // bits (mod-exported files do exactly that; see `warband_layout`).
        let warband_format = warband_file && flags & MESH_FLAG_WARBAND_FORMAT != 0;
        let has_tangent = warband_format && flags & MESH_FLAG_HAS_TANGENT != 0;
        // Smallest possible vertex record for this layout.
        let min_vertex: usize = 4 /* pos_idx */ + 4 /* color */ + 12 /* normal */
            + if warband_format {
                (if has_tangent { 13 } else { 0 }) + 8 /* uv */
            } else {
                16 /* uv + uv2 */
            };
        let vtx_count = cur.read_u32("mesh vertex count")?;
        let vtx_count = cur.ensure_count(vtx_count, min_vertex, "mesh vertices")?;
        let mut vertices = Vec::with_capacity(vtx_count);
        for _ in 0..vtx_count {
            let at = cur.offset();
            let pos_idx = cur.read_i32("vertex pos_idx")?;
            if pos_idx < 0 || pos_idx as usize >= positions.len() {
                return Err(format!(
                    "invalid BRF at offset {at}: mesh '{name}' vertex pos_idx {pos_idx} \
                     out of range ({} positions)",
                    positions.len()
                ));
            }
            let color = cur.read_u32("vertex color")?;
            let normal = cur.read_vec3("vertex normal")?;
            let (tangent, uv, uv2) = if warband_format {
                let tangent = if has_tangent {
                    let t = cur.read_vec3("vertex tangent")?;
                    let handedness = cur.read_u8("vertex tangent handedness")?;
                    Some((t, handedness))
                } else {
                    None
                };
                let uv = [cur.read_f32("vertex u")?, cur.read_f32("vertex v")?];
                (tangent, uv, None)
            } else {
                let uv = [cur.read_f32("vertex u")?, cur.read_f32("vertex v")?];
                let uv2 = [cur.read_f32("vertex u2")?, cur.read_f32("vertex v2")?];
                (None, uv, Some(uv2))
            };
            vertices.push(BrfVertex {
                pos_idx,
                color,
                normal,
                uv,
                uv2,
                tangent,
            });
        }

        let tri_count_at = cur.offset();
        let tri_count = cur.read_i32("mesh triangle count")?;
        if tri_count < 0 {
            return Err(format!(
                "invalid BRF at offset {tri_count_at}: mesh '{name}' has negative triangle count {tri_count}"
            ));
        }
        let tri_count = cur.ensure_count(tri_count as u32, 12, "mesh triangles")?;
        let mut triangles = Vec::with_capacity(tri_count);
        for _ in 0..tri_count {
            let at = cur.offset();
            let mut tri = [0u32; 3];
            for slot in &mut tri {
                let idx = cur.read_i32("triangle vertex index")?;
                if idx < 0 || idx as usize >= vertices.len() {
                    return Err(format!(
                        "invalid BRF at offset {at}: mesh '{name}' triangle index {idx} \
                         out of range ({} vertices)",
                        vertices.len()
                    ));
                }
                *slot = idx as u32;
            }
            triangles.push(tri);
        }

        meshes.push(BrfMesh {
            name,
            flags,
            material_name,
            positions,
            vertices,
            triangles,
            extra_frames: extra_frames as u32,
            bone_groups: bone_groups as u32,
            warband_layout: warband_format,
        });
    }
    Ok(meshes)
}

/// Collision-body recursion depth cap: `composite` bodies nest, and a corrupt
/// count must not be able to overflow the stack.
const MAX_BODY_DEPTH: usize = 32;

fn parse_body_type(cur: &mut Cursor<'_>, depth: usize) -> Result<(), String> {
    if depth > MAX_BODY_DEPTH {
        return Err(format!(
            "invalid BRF at offset {}: body composite nesting deeper than {MAX_BODY_DEPTH}",
            cur.offset()
        ));
    }
    let at = cur.offset();
    let kind = cur.read_tag("body type")?;
    if kind.eq_ignore_ascii_case("composite") {
        let count = cur.read_u32("body composite count")?;
        let count = cur.ensure_count(count, 8, "body composite entries")?;
        for _ in 0..count {
            parse_body_type(cur, depth + 1)?;
        }
    } else if kind.eq_ignore_ascii_case("sphere") {
        // radius + centre (3×f32) + flags
        cur.skip(4 * 4, "body sphere floats")?;
        cur.read_u32("body sphere flags")?;
    } else if kind.eq_ignore_ascii_case("capsule") {
        // radius + two centres (2×3×f32) + flags
        cur.skip(7 * 4, "body capsule floats")?;
        cur.read_u32("body capsule flags")?;
    } else if kind.eq_ignore_ascii_case("face") {
        let n = cur.read_u32("body face vertex count")?;
        cur.skip_vec3s(n, "body face vertices")?;
        cur.read_u32("body face flags")?;
    } else if kind.eq_ignore_ascii_case("manifold") {
        let n = cur.read_u32("body manifold vertex count")?;
        cur.skip_vec3s(n, "body manifold vertices")?;
        let polys = cur.read_u32("body manifold polygon count")?;
        let polys = cur.ensure_count(polys, 12, "body manifold polygons")?;
        for _ in 0..polys {
            cur.read_i32("body manifold polygon marker")?;
            cur.read_u32("body manifold polygon flags")?;
            let idx_count = cur.read_u32("body manifold polygon index count")?;
            let idx_count = cur.ensure_count(idx_count, 4, "body manifold polygon indices")?;
            cur.skip(idx_count * 4, "body manifold polygon indices")?;
        }
    } else {
        return Err(format!("unknown BRF body type `{kind}` at offset {at}"));
    }
    Ok(())
}

fn parse_bodies(cur: &mut Cursor<'_>, out: &mut Vec<String>) -> Result<(), String> {
    let count = cur.read_u32("body count")?;
    let count = cur.ensure_count(count, 8, "body entries")?;
    for _ in 0..count {
        let name = cur.read_tag("body name")?;
        parse_body_type(cur, 0)?;
        out.push(name);
    }
    Ok(())
}

fn parse_skeletons(cur: &mut Cursor<'_>, out: &mut Vec<String>) -> Result<(), String> {
    let count = cur.read_u32("skeleton count")?;
    let count = cur.ensure_count(count, 8, "skeleton entries")?;
    for _ in 0..count {
        let name = cur.read_tag("skeleton name")?;
        let bone_count = cur.read_u32("skeleton bone count")?;
        // Per bone at minimum: parent + name tag + flag + 9 matrix floats +
        // 3 position floats = 60 bytes.
        let bone_count = cur.ensure_count(bone_count, 60, "skeleton bones")?;
        for _ in 0..bone_count {
            cur.read_i32("skeleton bone parent")?;
            cur.read_tag("skeleton bone name")?;
            cur.read_i32("skeleton bone flag")?;
            cur.skip(9 * 4, "skeleton bone matrix")?;
            cur.skip(3 * 4, "skeleton bone position")?;
        }
        out.push(name);
    }
    Ok(())
}

fn parse_skeleton_anims(cur: &mut Cursor<'_>, out: &mut Vec<String>) -> Result<(), String> {
    let count = cur.read_u32("skeleton_anim count")?;
    let count = cur.ensure_count(count, 12, "skeleton_anim entries")?;
    for _ in 0..count {
        let name = cur.read_tag("skeleton_anim name")?;
        let bone_count = cur.read_u32("skeleton_anim bone count")?;
        let bone_count = cur.ensure_count(bone_count, 4, "skeleton_anim bones")?;
        for _ in 0..bone_count {
            let frames = cur.read_u32("skeleton_anim bone frame count")?;
            let frames = cur.ensure_count(frames, 20, "skeleton_anim bone frames")?;
            // idx (u32) + quaternion (4×f32)
            cur.skip(frames * 20, "skeleton_anim bone frames")?;
        }
        // Root-bone translation track: frame count + (frame + 3×f32) records.
        let frames = cur.read_u32("skeleton_anim root frame count")?;
        let frames = cur.ensure_count(frames, 16, "skeleton_anim root frames")?;
        cur.skip(frames * 16, "skeleton_anim root frames")?;
        out.push(name);
    }
    Ok(())
}

/// Parse a whole `.brf` file's bytes. Errors carry the byte offset where
/// parsing failed (truncation, unknown section tag, out-of-range index).
pub fn parse_brf(bytes: &[u8]) -> Result<BrfFile, String> {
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
    let mut cur = Cursor::new(bytes);
    let mut file = BrfFile::default();
    let mut seen_end = false;
    while cur.remaining() > 0 {
        let at = cur.offset();
        // Real TaleWorlds files pad the first section tag with a trailing
        // space (`rfver `, 6 bytes) — verified on every Native/Viking
        // Conquest file sampled 2026-12-10. Trailing whitespace carries no
        // meaning in a section name, so comparison ignores it.
        let tag = cur.read_tag("section tag")?;
        let tag = tag.trim_end();
        if tag.eq_ignore_ascii_case("rfver") {
            let value = cur.read_u32("rfver value")?;
            if file.rfver.is_some() {
                file.warnings
                    .push(format!("duplicate rfver section at offset {at}"));
            }
            if value != 1 {
                file.warnings.push(format!(
                    "rfver value {value} at offset {at} is not 1 (Warband); \
                     treating the file vertex layout per-mesh flags"
                ));
            }
            file.rfver = Some(value);
        } else if tag.eq_ignore_ascii_case("texture") {
            parse_textures(&mut cur, &mut file.textures)?;
        } else if tag.eq_ignore_ascii_case("shader") {
            parse_shaders(&mut cur, &mut file.shaders)?;
        } else if tag.eq_ignore_ascii_case("material") {
            parse_materials(&mut cur, &mut file.materials)?;
        } else if tag.eq_ignore_ascii_case("mesh") {
            let meshes = parse_meshes(&mut cur, file.rfver == Some(1))?;
            for mesh in &meshes {
                if let Some(warning) = mesh_flag_warning(mesh) {
                    file.warnings.push(warning);
                }
            }
            file.meshes.extend(meshes);
        } else if tag.eq_ignore_ascii_case("body") {
            parse_bodies(&mut cur, &mut file.bodies)?;
        } else if tag.eq_ignore_ascii_case("skeleton") {
            parse_skeletons(&mut cur, &mut file.skeletons)?;
        } else if tag.eq_ignore_ascii_case("skeleton_anim") {
            parse_skeleton_anims(&mut cur, &mut file.skeleton_anims)?;
        } else if tag.eq_ignore_ascii_case("end") {
            seen_end = true;
            break;
        } else {
            return Err(format!(
                "unknown BRF section tag `{tag}` at offset {at} (sections have no length, \
                 so an unknown section cannot be skipped)"
            ));
        }
    }
    if !seen_end {
        file.warnings
            .push("file ends without an `end` section".to_string());
    }
    Ok(file)
}

// ---------------------------------------------------------------------------
// Materials-only fast scan (sibling resolution, lane W8-13)
// ---------------------------------------------------------------------------
//
// BRF sections carry **no byte length** (see the module doc), so there is no
// length field to jump by: "skipping a section" means walking its count
// framing exactly like the full parser, but replacing every fixed-size
// record array with one bulk [`Cursor::skip`] of `count × record_size` and
// every name payload with [`Cursor::skip_tag`] (length validated, bytes
// neither decoded nor allocated). Only the nested counts that determine the
// *sizes* of variable-length bodies are still read one by one — mesh bone
// groups and extra frames, body composites/manifolds, shader alt/option
// lists, skeleton bones/frames — because without them the next section tag
// cannot be located. Vertex/triangle/position records, the bulk of a mesh
// file, are never decoded, indexed, or allocated.

fn skip_textures(cur: &mut Cursor<'_>) -> Result<(), String> {
    let count = cur.read_u32("texture count")?;
    let count = cur.ensure_count(count, 8, "texture entries")?;
    for _ in 0..count {
        cur.skip_tag("texture name")?;
        cur.skip(4, "texture flags")?;
    }
    Ok(())
}

fn skip_shaders(cur: &mut Cursor<'_>) -> Result<(), String> {
    let count = cur.read_u32("shader count")?;
    // Same minimum-size guards as `parse_shaders`, so a corrupt count fails
    // with the same truncated error instead of landing mid-section.
    let count = cur.ensure_count(count, 24, "shader entries")?;
    for _ in 0..count {
        cur.skip_tag("shader name")?;
        cur.skip(4, "shader flags")?;
        cur.skip(4, "shader unk_zero")?;
        cur.skip_tag("shader technique")?;
        let alt_count = cur.read_u32("shader alt-texture count")?;
        let alt_count = cur.ensure_count(alt_count, 4, "shader alt names")?;
        for _ in 0..alt_count {
            cur.skip_tag("shader alt name")?;
        }
        let entry_count = cur.read_u32("shader option count")?;
        cur.skip_counted(entry_count, 16, "shader options")?;
    }
    Ok(())
}

fn skip_meshes(cur: &mut Cursor<'_>, warband_file: bool) -> Result<(), String> {
    let count = cur.read_u32("mesh count")?;
    let count = cur.ensure_count(count, 36, "mesh entries")?;
    for _ in 0..count {
        cur.skip_tag("mesh name")?;
        let flags = cur.read_u32("mesh flags")?;
        cur.skip_tag("mesh material name")?;

        // Positions: count × 3×f32, bulk-skipped (never decoded/allocated).
        let pos_count = cur.read_u32("mesh position count")?;
        cur.skip_counted(pos_count, 12, "mesh positions")?;

        // Skinning bone-influence groups: variable inner counts must be read
        // to size each group, but the entry records themselves are bulk.
        let bone_groups = cur.read_u32("mesh bone-group count")?;
        let bone_groups = cur.ensure_count(bone_groups, 8, "mesh bone groups")?;
        for _ in 0..bone_groups {
            cur.skip(4, "mesh bone-group bone id")?;
            let inner = cur.read_u32("mesh bone-group entry count")?;
            cur.skip_counted(inner, 8, "mesh bone-group entries")?;
        }

        // Extra vertex frames (morph targets): per frame two counted vec3
        // arrays, each bulk-skipped.
        let extra_frames = cur.read_u32("mesh extra-frame count")?;
        let extra_frames = cur.ensure_count(extra_frames, 12, "mesh extra frames")?;
        for _ in 0..extra_frames {
            cur.skip(4, "mesh extra-frame time")?;
            let n = cur.read_u32("mesh extra-frame position count")?;
            cur.skip_counted(n, 12, "mesh extra-frame positions")?;
            let n = cur.read_u32("mesh extra-frame normal count")?;
            cur.skip_counted(n, 12, "mesh extra-frame normals")?;
        }

        // Vertex records: the record size is fully determined by the file
        // version + mesh flags (same layout arithmetic as `parse_meshes`),
        // so the whole array is one bulk skip — pos_idx/color/normal/
        // tangent/UV bytes are never decoded and index ranges are not
        // validated.
        let warband_format = warband_file && flags & MESH_FLAG_WARBAND_FORMAT != 0;
        let has_tangent = warband_format && flags & MESH_FLAG_HAS_TANGENT != 0;
        let vertex_size: usize = 4 /* pos_idx */ + 4 /* color */ + 12 /* normal */
            + if warband_format {
                (if has_tangent { 13 } else { 0 }) + 8 /* uv */
            } else {
                16 /* uv + uv2 */
            };
        let vtx_count = cur.read_u32("mesh vertex count")?;
        cur.skip_counted(vtx_count, vertex_size, "mesh vertices")?;

        // Triangles: 3×i32 each, bulk-skipped. The count is an i32 in the
        // file and its sign decides the skip size, so a negative count is a
        // structural error here too (same wording minus the mesh name,
        // which the fast scan skipped without decoding).
        let tri_count_at = cur.offset();
        let tri_count = cur.read_i32("mesh triangle count")?;
        if tri_count < 0 {
            return Err(format!(
                "invalid BRF at offset {tri_count_at}: mesh has negative triangle count {tri_count}"
            ));
        }
        cur.skip_counted(tri_count as u32, 12, "mesh triangles")?;
    }
    Ok(())
}

fn skip_body_type(cur: &mut Cursor<'_>, depth: usize) -> Result<(), String> {
    if depth > MAX_BODY_DEPTH {
        return Err(format!(
            "invalid BRF at offset {}: body composite nesting deeper than {MAX_BODY_DEPTH}",
            cur.offset()
        ));
    }
    let at = cur.offset();
    // The type word decides the body size, so it is decoded (small, one per
    // body); everything after it is bulk-skipped by the same sizes as
    // `parse_body_type`.
    let kind = cur.read_tag("body type")?;
    if kind.eq_ignore_ascii_case("composite") {
        let count = cur.read_u32("body composite count")?;
        let count = cur.ensure_count(count, 8, "body composite entries")?;
        for _ in 0..count {
            skip_body_type(cur, depth + 1)?;
        }
    } else if kind.eq_ignore_ascii_case("sphere") {
        // radius + centre (3×f32) + flags — same two chunks as the full parser.
        cur.skip(4 * 4, "body sphere floats")?;
        cur.skip(4, "body sphere flags")?;
    } else if kind.eq_ignore_ascii_case("capsule") {
        // radius + two centres (2×3×f32) + flags.
        cur.skip(7 * 4, "body capsule floats")?;
        cur.skip(4, "body capsule flags")?;
    } else if kind.eq_ignore_ascii_case("face") {
        let n = cur.read_u32("body face vertex count")?;
        cur.skip_counted(n, 12, "body face vertices")?;
        cur.skip(4, "body face flags")?;
    } else if kind.eq_ignore_ascii_case("manifold") {
        let n = cur.read_u32("body manifold vertex count")?;
        cur.skip_counted(n, 12, "body manifold vertices")?;
        let polys = cur.read_u32("body manifold polygon count")?;
        let polys = cur.ensure_count(polys, 12, "body manifold polygons")?;
        for _ in 0..polys {
            cur.skip(4, "body manifold polygon marker")?;
            cur.skip(4, "body manifold polygon flags")?;
            let idx_count = cur.read_u32("body manifold polygon index count")?;
            cur.skip_counted(idx_count, 4, "body manifold polygon indices")?;
        }
    } else {
        return Err(format!("unknown BRF body type `{kind}` at offset {at}"));
    }
    Ok(())
}

fn skip_bodies(cur: &mut Cursor<'_>) -> Result<(), String> {
    let count = cur.read_u32("body count")?;
    let count = cur.ensure_count(count, 8, "body entries")?;
    for _ in 0..count {
        cur.skip_tag("body name")?;
        skip_body_type(cur, 0)?;
    }
    Ok(())
}

fn skip_skeletons(cur: &mut Cursor<'_>) -> Result<(), String> {
    let count = cur.read_u32("skeleton count")?;
    let count = cur.ensure_count(count, 8, "skeleton entries")?;
    for _ in 0..count {
        cur.skip_tag("skeleton name")?;
        let bone_count = cur.read_u32("skeleton bone count")?;
        let bone_count = cur.ensure_count(bone_count, 60, "skeleton bones")?;
        for _ in 0..bone_count {
            cur.skip(4, "skeleton bone parent")?;
            cur.skip_tag("skeleton bone name")?;
            cur.skip(4, "skeleton bone flag")?;
            cur.skip(9 * 4, "skeleton bone matrix")?;
            cur.skip(3 * 4, "skeleton bone position")?;
        }
    }
    Ok(())
}

fn skip_skeleton_anims(cur: &mut Cursor<'_>) -> Result<(), String> {
    let count = cur.read_u32("skeleton_anim count")?;
    let count = cur.ensure_count(count, 12, "skeleton_anim entries")?;
    for _ in 0..count {
        cur.skip_tag("skeleton_anim name")?;
        let bone_count = cur.read_u32("skeleton_anim bone count")?;
        let bone_count = cur.ensure_count(bone_count, 4, "skeleton_anim bones")?;
        for _ in 0..bone_count {
            let frames = cur.read_u32("skeleton_anim bone frame count")?;
            cur.skip_counted(frames, 20, "skeleton_anim bone frames")?;
        }
        let frames = cur.read_u32("skeleton_anim root frame count")?;
        cur.skip_counted(frames, 16, "skeleton_anim root frames")?;
    }
    Ok(())
}

/// Materials-only fast scan: extract every `material` section of a `.brf`
/// file as a name → [`BrfMaterial`] map, without decoding meshes.
///
/// The result is identical to building the map from [`parse_brf`] the way
/// sibling resolution does (first entry wins on duplicate names, across
/// sections too — matching [`BrfFile::material`]): every `material` section
/// in the file contributes, in file order, until `end` or EOF. Non-material
/// sections are walked by their count framing and bulk-skipped (see the
/// section comment above); no vertex, triangle, position, UV, tangent,
/// bone-group-entry, or animation record is decoded or allocated.
///
/// Validation — what this scan does and does not check:
///
/// - *Same as the full parser:* the 256 MB ceiling and empty-input errors;
///   section-tag framing (rgltag lengths vs. remaining bytes, unknown tags
///   are errors with their offset); the `material` sections themselves,
///   parsed by the very same `parse_materials`, so a truncated/oversized
///   material count, name, or float fails with the same offset-bearing
///   error as [`parse_brf`]; structural counts of skipped sections against
///   the remaining bytes (including nested bone-group/extra-frame/body/
///   shader/skeleton counts); negative triangle counts; unknown body types
///   and the body nesting depth cap.
/// - *Not validated:* the contents of skipped bodies — vertex `pos_idx`
///   and triangle index ranges are never checked, so a file the full
///   parser rejects *solely* for an out-of-range mesh index still yields
///   its materials here. Duplicate `rfver` sections and non-Warband
///   `rfver` values produce no warnings (the value word is read and
///   discarded), mesh standard-flag warnings are not produced, a missing
///   `end` section is silently accepted (as the full parser accepts it
///   with a warning), bytes after `end` are ignored (also as the full
///   parser), and skip-section names/floats are never inspected beyond
///   tag framing. A structurally-skippable but semantically invalid mesh
///   therefore does **not** make this scan fail: success means "these
///   materials were extracted", not "the file is valid".
/// - Counts inside skipped sections are trusted to land on the next
///   section boundary (the format has no section lengths to cross-check);
///   a count that lies within the remaining bytes but is wrong will
///   typically surface as a truncated/unknown-tag error at the mis-landed
///   offset, not as a precise diagnosis.
pub fn parse_brf_materials_fast(bytes: &[u8]) -> Result<BTreeMap<String, BrfMaterial>, String> {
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
    let mut cur = Cursor::new(bytes);
    let mut materials: BTreeMap<String, BrfMaterial> = BTreeMap::new();
    // Same layout rule as `parse_brf`: only an `rfver` 1 file stores
    // Warband-layout vertices, so mesh record sizes follow the version seen
    // so far (files without `rfver` are 1.011-layout).
    let mut rfver: Option<u32> = None;
    while cur.remaining() > 0 {
        let at = cur.offset();
        let tag = cur.read_tag("section tag")?;
        let tag = tag.trim_end();
        if tag.eq_ignore_ascii_case("rfver") {
            rfver = Some(cur.read_u32("rfver value")?);
        } else if tag.eq_ignore_ascii_case("texture") {
            skip_textures(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("shader") {
            skip_shaders(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("material") {
            // Same parser as the full pass: identical errors for a malformed
            // material section. First entry wins on duplicate names,
            // matching `BrfFile::material` and the sibling cache builder.
            let mut section_materials = Vec::new();
            parse_materials(&mut cur, &mut section_materials)?;
            for mat in section_materials {
                materials.entry(mat.name.clone()).or_insert(mat);
            }
        } else if tag.eq_ignore_ascii_case("mesh") {
            skip_meshes(&mut cur, rfver == Some(1))?;
        } else if tag.eq_ignore_ascii_case("body") {
            skip_bodies(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("skeleton") {
            skip_skeletons(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("skeleton_anim") {
            skip_skeleton_anims(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("end") {
            break;
        } else {
            return Err(format!(
                "unknown BRF section tag `{tag}` at offset {at} (sections have no length, \
                 so an unknown section cannot be skipped)"
            ));
        }
    }
    Ok(materials)
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- tiny BRF writer (our own fixture; never a copied TaleWorlds file) --

    struct W(Vec<u8>);

    impl W {
        fn new() -> Self {
            W(Vec::new())
        }
        fn tag(&mut self, s: &str) {
            self.u32(s.len() as u32);
            self.0.extend_from_slice(s.as_bytes());
        }
        fn u32(&mut self, v: u32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn i32(&mut self, v: i32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn f32(&mut self, v: f32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn vec3(&mut self, v: [f32; 3]) {
            for c in v {
                self.f32(c);
            }
        }
        fn done(self) -> Vec<u8> {
            self.0
        }
    }

    /// One-triangle fixture. `base_flags` is the user-facing flag value
    /// (30000 unless a test overrides it); the Warband bit is added on top.
    #[allow(
        clippy::approx_constant,
        reason = "test fixture writes the literal 0.7071 quaternion components into the BRF bytes"
    )]
    fn fixture(warband: bool, with_tangent: bool, base_flags: u32) -> Vec<u8> {
        let mut w = W::new();
        if warband {
            w.tag("rfver");
            w.u32(1);
        }
        // texture
        w.tag("texture");
        w.u32(1);
        w.tag("uw_test_diffuse");
        w.u32(0);
        // shader (parsed-and-skipped in the parser)
        w.tag("shader");
        w.u32(1);
        w.tag("uw_test_shader");
        w.u32(0x20);
        w.u32(0); // unk_zero
        w.tag("uw_test_tech");
        w.u32(1); // alt count
        w.tag("uw_test_alt");
        w.u32(1); // option count
        w.i32(3);
        w.u32(1);
        w.u32(2);
        w.u32(0);
        // material
        w.tag("material");
        w.u32(1);
        w.tag("uw_test_mat");
        w.u32(0);
        w.tag("uw_test_shader");
        w.tag("uw_test_diffuse");
        w.tag("");
        w.tag("uw_test_bump");
        w.tag("");
        w.tag("");
        w.f32(12.5);
        w.f32(0.25);
        w.f32(0.5);
        w.f32(0.75);
        // mesh: 1 triangle, positions (0,0,0) (2,0,0) (0,3,0)
        w.tag("mesh");
        w.u32(1);
        w.tag("uw_test_tri");
        let mut flags = base_flags;
        if warband {
            flags |= MESH_FLAG_WARBAND_FORMAT;
            if with_tangent {
                flags |= MESH_FLAG_HAS_TANGENT;
            }
        }
        w.u32(flags);
        w.tag("uw_test_mat");
        w.u32(3);
        w.vec3([0.0, 0.0, 0.0]);
        w.vec3([2.0, 0.0, 0.0]);
        w.vec3([0.0, 3.0, 0.0]);
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(3); // vertices
        let uvs = [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)];
        let colors = [0xFFFF_80FFu32, 0xFFFF_FFFF, 0xFFFF_FFFF]; // v0 non-white, others opaque white
        for i in 0..3 {
            w.i32(i as i32);
            w.u32(colors[i]);
            w.vec3([0.0, 0.0, 1.0]);
            if warband {
                if with_tangent {
                    w.vec3([1.0, 0.0, 0.0]);
                    w.0.push(0); // handedness byte
                }
                w.f32(uvs[i].0);
                w.f32(uvs[i].1);
            } else {
                w.f32(uvs[i].0);
                w.f32(uvs[i].1);
                w.f32(9.0 + i as f32); // u2 (must be consumed, not read as uv)
                w.f32(8.0);
            }
        }
        w.i32(1);
        w.i32(0);
        w.i32(1);
        w.i32(2);
        // body: sphere + manifold (both parsed-and-skipped)
        w.tag("body");
        w.u32(2);
        w.tag("bo_uw_test_sphere");
        w.tag("sphere");
        w.f32(1.5); // radius
        w.vec3([0.0, 0.0, 0.0]);
        w.u32(0x2);
        w.tag("bo_uw_test_manifold");
        w.tag("manifold");
        w.u32(3);
        w.vec3([0.0, 0.0, 0.0]);
        w.vec3([2.0, 0.0, 0.0]);
        w.vec3([0.0, 3.0, 0.0]);
        w.u32(1); // poly count
        w.i32(-1);
        w.u32(0);
        w.u32(3);
        w.u32(0);
        w.u32(1);
        w.u32(2);
        // skeleton (parsed-and-skipped)
        w.tag("skeleton");
        w.u32(1);
        w.tag("skel_uw_test");
        w.u32(1);
        w.i32(-1);
        w.tag("root");
        w.i32(0);
        for k in 0..9 {
            w.f32(if k % 4 == 0 { 1.0 } else { 0.0 });
        }
        w.vec3([0.0, 0.0, 0.0]);
        // skeleton_anim (parsed-and-skipped)
        w.tag("skeleton_anim");
        w.u32(1);
        w.tag("anim_uw_test");
        w.u32(1); // bone count
        w.u32(2); // frames
        w.u32(0);
        w.f32(0.0);
        w.f32(0.0);
        w.f32(0.0);
        w.f32(1.0);
        w.u32(1);
        w.f32(0.0);
        w.f32(0.0);
        w.f32(0.7071);
        w.f32(0.7071);
        w.u32(1); // root frames
        w.u32(0);
        w.vec3([0.0, 0.0, 0.0]);
        w.tag("end");
        w.done()
    }

    fn expanded(mesh: &BrfMesh, vertex: usize) -> [f32; 3] {
        mesh.positions[mesh.vertices[vertex].pos_idx as usize]
    }

    /// `mesh` section head for one Warband-format mesh (adversarial fixtures).
    fn write_mesh_head(w: &mut W, name: &str, material: &str) {
        w.tag("mesh");
        w.u32(1);
        w.tag(name);
        w.u32(STANDARD_MESH_FLAG | MESH_FLAG_WARBAND_FORMAT);
        w.tag(material);
    }

    /// One Warband vertex record (pos_idx + color + normal + UV pair).
    fn write_vertex_record(w: &mut W, pos_idx: i32) {
        w.i32(pos_idx);
        w.u32(0xFFFF_FFFF);
        w.vec3([0.0, 0.0, 1.0]);
        w.f32(0.0);
        w.f32(0.0);
    }

    /// One-position / one-vertex mesh with a raw triangle count (and, when the
    /// count is positive, one triangle repeating `tri_idx`) for index tests.
    fn one_vertex_mesh_bytes(pos_idx: i32, tri_count_raw: i32, tri_idx: i32) -> Vec<u8> {
        let mut w = W::new();
        // Warband-layout vertex records require an `rfver` 1 section: without
        // it the parser (correctly) reads the 1.011 layout.
        w.tag("rfver");
        w.u32(1);
        write_mesh_head(&mut w, "idx_mesh", "mat");
        w.u32(1);
        w.vec3([0.0, 0.0, 0.0]);
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(1); // vertices
        write_vertex_record(&mut w, pos_idx);
        w.i32(tri_count_raw);
        if tri_count_raw > 0 {
            w.i32(tri_idx);
            w.i32(tri_idx);
            w.i32(tri_idx);
        }
        w.tag("end");
        w.done()
    }

    #[test]
    fn warband_fixture_counts_bbox_first_triangle_and_walked_sections() {
        let bytes = fixture(true, false, STANDARD_MESH_FLAG);
        let file = parse_brf(&bytes).expect("fixture must parse");
        assert!(file.warband());
        assert_eq!(file.rfver, Some(1));
        assert!(file.warnings.is_empty(), "warnings: {:?}", file.warnings);

        assert_eq!(file.textures.len(), 1);
        assert_eq!(file.textures[0].name, "uw_test_diffuse");
        assert_eq!(file.shaders.len(), 1);
        assert_eq!(file.shaders[0].name, "uw_test_shader");

        // material refs
        let mat = file.material("uw_test_mat").expect("material present");
        assert_eq!(mat.shader_name, "uw_test_shader");
        assert_eq!(mat.diffuse_a, "uw_test_diffuse");
        assert_eq!(mat.diffuse_b, "");
        assert_eq!(mat.bump, "uw_test_bump");
        assert_eq!(mat.specular_coeff, 12.5);
        assert_eq!(mat.specular_color, [0.25, 0.5, 0.75]);

        assert_eq!(file.bodies, ["bo_uw_test_sphere", "bo_uw_test_manifold"]);
        assert_eq!(file.skeletons, ["skel_uw_test"]);
        assert_eq!(file.skeleton_anims, ["anim_uw_test"]);

        assert_eq!(file.meshes.len(), 1);
        let mesh = &file.meshes[0];
        assert_eq!(mesh.name, "uw_test_tri");
        assert_eq!(mesh.material_name, "uw_test_mat");
        assert_eq!(mesh.flags, STANDARD_MESH_FLAG | MESH_FLAG_WARBAND_FORMAT);
        assert!(mesh.warband_format() && !mesh.has_tangents());
        assert_eq!(mesh.positions.len(), 3);
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.triangles, [[0, 1, 2]]);
        assert_eq!(mesh.extra_frames, 0);
        assert_eq!(mesh.bone_groups, 0);

        let bbox = mesh.bbox().expect("bbox");
        assert_eq!(bbox.min, [0.0, 0.0, 0.0]);
        assert_eq!(bbox.max, [2.0, 3.0, 0.0]);

        // first-triangle expanded positions walk pos[pos_idx]
        let tri = mesh.triangles[0];
        let got: Vec<[f32; 3]> = tri.iter().map(|&vi| expanded(mesh, vi as usize)).collect();
        assert_eq!(got, [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 3.0, 0.0]]);
        assert_eq!(mesh.vertices[1].uv, [1.0, 0.0]);
        assert_eq!(mesh.vertices[2].uv, [0.0, 1.0]);
        assert_eq!(mesh.vertices[0].normal, [0.0, 0.0, 1.0]);
        assert_eq!(mesh.vertices[0].uv2, None);
        assert_eq!(mesh.vertices[0].tangent, None);
    }

    #[test]
    fn warband_tangent_branch_consumes_tangent_and_handedness_byte() {
        let bytes = fixture(true, true, STANDARD_MESH_FLAG);
        let file = parse_brf(&bytes).expect("tangent fixture must parse");
        let mesh = &file.meshes[0];
        assert!(mesh.has_tangents());
        for v in &mesh.vertices {
            assert_eq!(v.tangent, Some(([1.0, 0.0, 0.0], 0)));
        }
        // the byte must not shift the UVs
        assert_eq!(mesh.vertices[1].uv, [1.0, 0.0]);
        assert!(file.warnings.is_empty(), "warnings: {:?}", file.warnings);
    }

    #[test]
    fn legacy_1011_branch_without_rfver_consumes_second_uv_pair() {
        let bytes = fixture(false, false, STANDARD_MESH_FLAG);
        let file = parse_brf(&bytes).expect("1.011 fixture must parse");
        assert!(!file.warband());
        assert_eq!(file.rfver, None);
        let mesh = &file.meshes[0];
        assert!(!mesh.warband_format());
        assert_eq!(mesh.vertices[0].uv, [0.0, 0.0]);
        assert_eq!(mesh.vertices[0].uv2, Some([9.0, 8.0]));
        assert_eq!(mesh.vertices[1].uv, [1.0, 0.0]);
        assert_eq!(mesh.vertices[1].uv2, Some([10.0, 8.0]));
        // triangle still landed correctly after the wider vertex records
        assert_eq!(mesh.triangles, [[0, 1, 2]]);
        assert!(file.warnings.is_empty(), "warnings: {:?}", file.warnings);
    }

    #[test]
    fn no_rfver_file_with_warband_flag_bits_still_uses_1011_layout() {
        // Regression (owner evidence 2026-12-13, Light & Darkness
        // wb_plus_blackjack_item.brf): mod-exported files omit `rfver` yet
        // set flags 0x30000 while storing 36-byte 1.011 vertex records. The
        // flag-only branch desynchronised at the second vertex (pos_idx
        // 16777215 out of range). Layout follows the file version first.
        let mut w = W::new();
        w.tag("mesh");
        w.u32(1);
        w.tag("uw_test_tri");
        w.u32(STANDARD_MESH_FLAG | MESH_FLAG_WARBAND_FORMAT | MESH_FLAG_HAS_TANGENT);
        w.tag("uw_test_mat");
        w.u32(3);
        w.vec3([0.0, 0.0, 0.0]);
        w.vec3([2.0, 0.0, 0.0]);
        w.vec3([0.0, 3.0, 0.0]);
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(3); // vertices, 1.011 layout despite the Warband flag bits
        let uvs = [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)];
        for (i, (u, v)) in uvs.into_iter().enumerate() {
            w.i32(i as i32);
            w.u32(0xFFFF_FFFF);
            w.vec3([0.0, 0.0, 1.0]);
            w.f32(u);
            w.f32(v);
            w.f32(9.0 + i as f32);
            w.f32(8.0);
        }
        w.i32(1);
        w.i32(0);
        w.i32(1);
        w.i32(2);
        w.tag("end");

        let file = parse_brf(&w.0).expect("no-rfver warband-bits file must parse");
        assert_eq!(file.rfver, None);
        let mesh = &file.meshes[0];
        assert!(!mesh.warband_format(), "layout follows rfver absence, not the flag bits");
        assert!(!mesh.has_tangents());
        assert_eq!(mesh.vertices[1].uv, [1.0, 0.0]);
        assert_eq!(mesh.vertices[1].uv2, Some([10.0, 8.0]));
        assert_eq!(mesh.vertices[0].tangent, None);
        assert_eq!(mesh.triangles, [[0, 1, 2]]);

        // The materials-only fast scan bulk-skips by the same record size;
        // a wrong size desynchronises it into an unknown-tag error.
        let materials = parse_brf_materials_fast(&w.0).expect("fast scan must parse");
        assert!(materials.is_empty());
    }

    #[test]
    fn nonstandard_flag_warns_but_warband_bits_alone_do_not() {
        let bytes = fixture(true, false, 1234);
        let file = parse_brf(&bytes).expect("parse");
        assert_eq!(file.warnings.len(), 1);
        assert!(
            file.warnings[0].contains("uw_test_tri"),
            "{:?}",
            file.warnings
        );
        assert!(file.warnings[0].contains("not the standard 0"), "{:?}", file.warnings);
        // and the direct helper agrees
        assert!(mesh_flag_warning(&file.meshes[0]).is_some());
        let ok = parse_brf(&fixture(true, true, STANDARD_MESH_FLAG_BUILDING)).unwrap();
        assert!(ok.warnings.is_empty(), "{:?}", ok.warnings);
    }

    #[test]
    fn truncated_rgltag_is_an_offset_error() {
        // tag length says 10, only 2 bytes follow
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&10u32.to_le_bytes());
        bytes.extend_from_slice(b"ab");
        let err = parse_brf(&bytes).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
        assert!(err.contains("offset 0"), "{err}");

        // a real fixture cut mid-section (inside the final `end` tag)
        let mut cut = fixture(true, false, STANDARD_MESH_FLAG);
        cut.truncate(cut.len() - 2);
        let err = parse_brf(&cut).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
    }

    #[test]
    fn unknown_section_tag_errors_with_its_offset() {
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        let at = w.0.len();
        w.tag("bogus!");
        w.u32(0);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("bogus!"), "{err}");
        assert!(err.contains(&format!("offset {at}")), "{err}");
    }

    #[test]
    fn space_padded_section_tags_parse() {
        // Real TaleWorlds `.brf` files open with the 6-byte tag `rfver `
        // (trailing space) — reproduced here with our own bytes only.
        let mut w = W::new();
        w.tag("rfver ");
        w.u32(1);
        w.tag("texture");
        w.u32(0);
        w.tag("end");
        let file = parse_brf(&w.done()).expect("space-padded rfver tag must parse");
        assert!(file.warband());
        assert_eq!(file.rfver, Some(1));
        assert!(file.warnings.is_empty(), "warnings: {:?}", file.warnings);
    }

    #[test]
    fn implausible_count_is_rejected_before_allocation() {
        let mut w = W::new();
        w.tag("mesh");
        w.u32(1);
        w.tag("huge");
        w.u32(STANDARD_MESH_FLAG | MESH_FLAG_WARBAND_FORMAT);
        w.tag("mat");
        w.u32(u32::MAX); // pos_cnt: cannot fit in a 30-byte file
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
    }

    #[test]
    fn out_of_range_vertex_index_errors() {
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        w.tag("mesh");
        w.u32(1);
        w.tag("bad_idx");
        w.u32(STANDARD_MESH_FLAG | MESH_FLAG_WARBAND_FORMAT);
        w.tag("mat");
        w.u32(1);
        w.vec3([0.0, 0.0, 0.0]);
        w.u32(0);
        w.u32(0);
        w.u32(1);
        w.i32(7); // pos_idx out of range
        w.u32(0xFFFF_FFFF);
        w.vec3([0.0, 0.0, 1.0]);
        w.f32(0.0);
        w.f32(0.0);
        w.i32(0);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("bad_idx"), "{err}");
        assert!(err.contains("pos_idx"), "{err}");
    }

    #[test]
    fn truncated_section_header_is_an_offset_error() {
        // not even a full u32 length prefix for the first section tag
        let err = parse_brf(&[0x05, 0x00]).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
        assert!(err.contains("offset 0"), "{err}");

        // length prefix promises "texture" (7 bytes), only 3 present
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(b"tex");
        let err = parse_brf(&bytes).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
        assert!(err.contains("offset 0"), "{err}");

        // complete rfver section, then a dangling 3-byte header at EOF
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        let at = w.0.len();
        w.0.extend_from_slice(&[0x07, 0x00, 0x00]);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
        assert!(err.contains(&format!("offset {at}")), "{err}");

        // tag complete but the rfver value word is cut in half
        let mut w = W::new();
        w.tag("rfver");
        w.0.extend_from_slice(&[1, 0]);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
        assert!(err.contains("rfver value"), "{err}");

        // empty input is an error, not an empty file
        let err = parse_brf(&[]).unwrap_err();
        assert!(err.contains("empty"), "{err}");
    }

    #[test]
    fn section_tag_padding_variants_and_bad_magic() {
        // accepted: any trailing whitespace + any case (trim_end + ascii-ci).
        // Real files use one trailing space; the rest pin the lenient edge.
        for header in ["rfver ", "rfver  ", "rfver   ", "rfver\t", "RFVER "] {
            let mut w = W::new();
            w.tag(header);
            w.u32(1);
            w.tag("end");
            let file =
                parse_brf(&w.done()).unwrap_or_else(|e| panic!("{header:?} must parse: {e}"));
            assert!(file.warband(), "{header:?}");
        }
        // trailing space also applies to later sections (including `end`)
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        w.tag("mesh ");
        w.u32(0);
        w.tag("end ");
        let file = parse_brf(&w.done()).expect("trailing-space mesh/end tags");
        assert!(file.meshes.is_empty());
        assert!(file.warnings.is_empty(), "{:?}", file.warnings);

        // rejected: leading space is not padding, typo'd magic, NUL padding
        // (trim_end removes whitespace only, never a NUL byte)
        for (header, shown) in [
            (" rfver", "rfver"),
            ("rfvex ", "rfvex"),
            ("rfver\u{0}", "rfver"),
        ] {
            let mut w = W::new();
            w.tag(header);
            w.u32(1);
            w.tag("end");
            let err = parse_brf(&w.done()).unwrap_err();
            assert!(
                err.contains("unknown BRF section tag"),
                "{header:?}: {err}"
            );
            assert!(err.contains("offset 0"), "{header:?}: {err}");
            assert!(err.contains(shown), "{header:?}: {err}");
        }

        // classic bad magic: first tag is neither rfver nor any known section
        let mut w = W::new();
        w.tag("NOPE");
        w.u32(0);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(
            err.contains("unknown BRF section tag `NOPE` at offset 0"),
            "{err}"
        );

        // raw non-tag bytes: the LE u32 of "BRF\0" is a huge rgltag length
        let err = parse_brf(b"BRF\0garbage").unwrap_err();
        assert!(err.contains("truncated"), "{err}");

        // zero-length section tag
        let mut w = W::new();
        w.u32(0);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("unknown BRF section tag"), "{err}");

        // invalid UTF-8 tag bytes degrade to a lossy unknown-tag error
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&[0xFF, 0xFE, 0xFD]);
        let err = parse_brf(&bytes).unwrap_err();
        assert!(err.contains("unknown BRF section tag"), "{err}");
    }

    #[test]
    fn section_and_nested_counts_claiming_more_than_the_file_has_error() {
        // BRF sections carry no byte size of their own, so a count *is* the
        // size claim: every top-level section count, u32::MAX and merely
        // too-big alike, in a file holding nothing after the count word.
        for section in [
            "texture",
            "shader",
            "material",
            "mesh",
            "body",
            "skeleton",
            "skeleton_anim",
        ] {
            for count in [u32::MAX, 10_000] {
                let mut w = W::new();
                w.tag(section);
                w.u32(count);
                let err = parse_brf(&w.done()).unwrap_err();
                assert!(
                    err.contains("truncated"),
                    "{section} count {count}: {err}"
                );
            }
        }

        // Nested mesh counts, one stage at a time; each must be rejected
        // before any allocation sized by it.
        let mut cases: Vec<Vec<u8>> = Vec::new();
        // positions
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(u32::MAX);
            cases.push(w.done());
        }
        // bone groups
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(0);
            w.u32(u32::MAX);
            cases.push(w.done());
        }
        // bone-group inner entries (pad reaches the inner guard, not the outer)
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(0);
            w.u32(1);
            w.u32(7);
            w.u32(u32::MAX);
            cases.push(w.done());
        }
        // extra frames
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(0);
            w.u32(0);
            w.u32(u32::MAX);
            cases.push(w.done());
        }
        // extra-frame inner positions (pad past the 12-byte frame guard)
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(0);
            w.u32(0);
            w.u32(1);
            w.u32(0);
            w.u32(u32::MAX);
            w.u32(0);
            cases.push(w.done());
        }
        // vertices
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(0);
            w.u32(0);
            w.u32(0);
            w.u32(u32::MAX);
            cases.push(w.done());
        }
        // triangles (i32::MAX survives the i32 read, fails the byte guard)
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "m", "mat");
            w.u32(1);
            w.vec3([0.0, 0.0, 0.0]);
            w.u32(0);
            w.u32(0);
            w.u32(1);
            write_vertex_record(&mut w, 0);
            w.i32(i32::MAX);
            cases.push(w.done());
        }
        for bytes in &cases {
            let err = parse_brf(bytes).unwrap_err();
            assert!(err.contains("truncated"), "{err}");
        }

        // shader alt-name count, then shader option count
        for stage in 0..2 {
            let mut w = W::new();
            w.tag("shader");
            w.u32(1);
            w.tag("s");
            w.u32(0);
            w.u32(0);
            w.tag("tech");
            if stage == 0 {
                w.u32(u32::MAX);
            } else {
                w.u32(0);
                w.u32(u32::MAX);
            }
            let err = parse_brf(&w.done()).unwrap_err();
            assert!(err.contains("truncated"), "shader stage {stage}: {err}");
        }

        // skeleton bone count
        let mut w = W::new();
        w.tag("skeleton");
        w.u32(1);
        w.tag("sk");
        w.u32(u32::MAX);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("truncated"), "{err}");

        // body manifold polygon index count (pad reaches the inner guard)
        let mut w = W::new();
        w.tag("body");
        w.u32(1);
        w.tag("bo");
        w.tag("manifold");
        w.u32(0);
        w.u32(1);
        w.i32(-1);
        w.u32(0);
        w.u32(u32::MAX);
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
    }

    #[test]
    fn zero_meshes_and_zero_counts_parse_cleanly() {
        // explicit mesh section with count 0
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        w.tag("mesh");
        w.u32(0);
        w.tag("end");
        let file = parse_brf(&w.done()).expect("zero mesh count parses");
        assert!(file.meshes.is_empty());
        assert!(
            file.textures.is_empty()
                && file.shaders.is_empty()
                && file.materials.is_empty()
                && file.bodies.is_empty()
                && file.skeletons.is_empty()
                && file.skeleton_anims.is_empty()
        );
        assert!(file.warnings.is_empty(), "{:?}", file.warnings);

        // no mesh section at all, and a bare-`end` file
        for build_end_only in [false, true] {
            let mut w = W::new();
            if !build_end_only {
                w.tag("rfver");
                w.u32(1);
            }
            w.tag("end");
            let file = parse_brf(&w.done()).expect("mesh-less file parses");
            assert!(file.meshes.is_empty());
            assert!(file.warnings.is_empty(), "{:?}", file.warnings);
        }

        // every section present but empty
        let mut w = W::new();
        for section in [
            "texture",
            "shader",
            "material",
            "mesh",
            "body",
            "skeleton",
            "skeleton_anim",
        ] {
            w.tag(section);
            w.u32(0);
        }
        w.tag("end");
        let file = parse_brf(&w.done()).expect("all-zero sections parse");
        assert!(file.meshes.is_empty() && file.materials.is_empty());
        assert!(file.warnings.is_empty(), "{:?}", file.warnings);

        // one mesh with all-zero geometry counts: bbox is None, no panic
        let mut w = W::new();
        write_mesh_head(&mut w, "zero_geo", "mat");
        w.u32(0); // positions
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(0); // vertices
        w.i32(0); // triangles
        w.tag("end");
        let file = parse_brf(&w.done()).expect("zero-geometry mesh parses");
        assert_eq!(file.meshes.len(), 1);
        assert!(file.meshes[0].positions.is_empty());
        assert!(file.meshes[0].vertices.is_empty());
        assert!(file.meshes[0].triangles.is_empty());
        assert_eq!(file.meshes[0].bbox(), None);

        // EOF without `end` is accepted with a warning, still zero meshes
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        w.tag("mesh");
        w.u32(0);
        let file = parse_brf(&w.done()).expect("end-less file parses with warning");
        assert!(file.meshes.is_empty());
        assert!(
            file.warnings.iter().any(|x| x.contains("without an `end`")),
            "{:?}",
            file.warnings
        );
    }

    #[test]
    fn mesh_with_dangling_material_name_parses_and_lookup_misses() {
        // BRF meshes reference materials by rgltag *name*, not a numeric
        // index, so the out-of-range case is a dangling name: the parser
        // keeps it verbatim (the DTO layer turns it into a warning) and
        // lookup by that name must miss cleanly, never panic.
        for material in ["missing_mat", ""] {
            let mut w = W::new();
            w.tag("rfver");
            w.u32(1);
            write_mesh_head(&mut w, "orphan_mesh", material);
            w.u32(1);
            w.vec3([0.0, 0.0, 0.0]);
            w.u32(0);
            w.u32(0);
            w.u32(1);
            write_vertex_record(&mut w, 0);
            w.i32(0);
            w.tag("end");
            let file = parse_brf(&w.done())
                .unwrap_or_else(|e| panic!("material {material:?}: {e}"));
            assert_eq!(file.meshes.len(), 1);
            assert_eq!(file.meshes[0].material_name, material);
            assert!(file.materials.is_empty());
            assert!(file.material(material).is_none());
        }
    }

    #[test]
    fn huge_rgltag_length_prefix_errors_without_allocating() {
        // A length prefix must be compared against the remaining bytes
        // *before* any allocation/copy sized by it. u32::MAX in a handful
        // of bytes must come back as a truncated error immediately; if the
        // parser tried to allocate 4 GiB this test process would abort
        // instead of reaching the assertions.
        let mut cases: Vec<Vec<u8>> = Vec::new();
        // 1) the section tag itself
        cases.push(u32::MAX.to_le_bytes().to_vec());
        // 2) texture name (1 word of padding passes the 8-byte entry guard)
        {
            let mut w = W::new();
            w.tag("texture");
            w.u32(1);
            w.u32(u32::MAX);
            w.u32(0);
            cases.push(w.done());
        }
        // 3) mesh name (padding past the 36-byte entry guard)
        {
            let mut w = W::new();
            w.tag("mesh");
            w.u32(1);
            w.u32(u32::MAX);
            for _ in 0..10 {
                w.u32(0);
            }
            cases.push(w.done());
        }
        // 4) material name (padding past the 44-byte entry guard)
        {
            let mut w = W::new();
            w.tag("material");
            w.u32(1);
            w.u32(u32::MAX);
            for _ in 0..12 {
                w.u32(0);
            }
            cases.push(w.done());
        }
        // 5) body type tag
        {
            let mut w = W::new();
            w.tag("body");
            w.u32(1);
            w.tag("bo");
            w.u32(u32::MAX);
            w.u32(0);
            cases.push(w.done());
        }
        // 6) merely-too-big (1_000_000) in a texture name: same remaining guard
        {
            let mut w = W::new();
            w.tag("texture");
            w.u32(1);
            w.u32(1_000_000);
            w.u32(0);
            cases.push(w.done());
        }
        for bytes in &cases {
            let err = parse_brf(bytes).unwrap_err();
            assert!(err.contains("truncated"), "{err}");
            assert!(err.contains("rgltag length"), "{err}");
        }
    }

    #[test]
    fn negative_and_out_of_range_mesh_indices_error_not_panic() {
        // vertex pos_idx: negative, == len (boundary), and i32::MAX
        for pos_idx in [-1, 1, i32::MAX] {
            let err = parse_brf(&one_vertex_mesh_bytes(pos_idx, 0, 0)).unwrap_err();
            assert!(err.contains("pos_idx"), "pos_idx {pos_idx}: {err}");
            assert!(err.contains("idx_mesh"), "pos_idx {pos_idx}: {err}");
        }
        // triangle vertex index: negative and == vertex count (boundary)
        for tri_idx in [-1, 1] {
            let err = parse_brf(&one_vertex_mesh_bytes(0, 1, tri_idx)).unwrap_err();
            assert!(
                err.contains("triangle index"),
                "tri_idx {tri_idx}: {err}"
            );
        }
        // triangle count: negative values must error as counts, not wrap
        // into a huge u32 allocation attempt
        for tri_count in [-1, i32::MIN] {
            let err = parse_brf(&one_vertex_mesh_bytes(0, tri_count, 0)).unwrap_err();
            assert!(
                err.contains("negative triangle count"),
                "tri_count {tri_count}: {err}"
            );
        }
        // control: the same builder with in-range indices parses
        let file = parse_brf(&one_vertex_mesh_bytes(0, 1, 0)).expect("valid indices parse");
        assert_eq!(file.meshes[0].triangles, [[0, 0, 0]]);
    }

    #[test]
    fn composite_body_nesting_is_depth_capped_not_stack_overflowed() {
        // shallow nesting parses (composite > composite > sphere)
        let mut w = W::new();
        w.tag("body");
        w.u32(1);
        w.tag("bo_ok");
        w.tag("composite");
        w.u32(1);
        w.tag("composite");
        w.u32(1);
        w.tag("sphere");
        for _ in 0..4 {
            w.f32(0.0);
        }
        w.u32(0);
        w.tag("end");
        let file = parse_brf(&w.done()).expect("shallow composite parses");
        assert_eq!(file.bodies, ["bo_ok"]);

        // 40-deep nesting errors past the depth cap instead of recursing
        // until the stack gives out
        let mut w = W::new();
        w.tag("body");
        w.u32(1);
        w.tag("bo_deep");
        for _ in 0..40 {
            w.tag("composite");
            w.u32(1);
        }
        w.tag("sphere");
        for _ in 0..4 {
            w.f32(0.0);
        }
        w.u32(0);
        w.tag("end");
        let err = parse_brf(&w.done()).unwrap_err();
        assert!(err.contains("deeper than 32"), "{err}");
    }

    // -- materials-only fast scan (lane W8-13) ------------------------------
    //
    // Written byte-by-byte with the same `W` writer as the fixtures above;
    // no TaleWorlds file is copied. The equivalence oracle is the full
    // parser: build the name map from `parse_brf` exactly the way sibling
    // resolution does (first entry wins) and require the fast scan to
    // produce the identical map.

    fn write_material_entry(
        w: &mut W,
        name: &str,
        flags: u32,
        shader: &str,
        diffuse_a: &str,
        coeff: f32,
        color: [f32; 3],
    ) {
        w.tag(name);
        w.u32(flags);
        w.tag(shader);
        w.tag(diffuse_a);
        w.tag(""); // diffuse_b
        w.tag("bump_tex");
        w.tag(""); // environ
        w.tag(""); // specular
        w.f32(coeff);
        for c in color {
            w.f32(c);
        }
    }

    fn full_materials_map(file: &BrfFile) -> std::collections::BTreeMap<String, BrfMaterial> {
        let mut map = std::collections::BTreeMap::new();
        for mat in &file.materials {
            map.entry(mat.name.clone()).or_insert_with(|| mat.clone());
        }
        map
    }

    fn assert_fast_matches_full(bytes: &[u8]) -> std::collections::BTreeMap<String, BrfMaterial> {
        let full = parse_brf(bytes).expect("fixture must parse");
        let fast = parse_brf_materials_fast(bytes).expect("fast scan must parse");
        assert_eq!(
            fast,
            full_materials_map(&full),
            "fast materials map must equal the full-parse map"
        );
        fast
    }

    /// Mesh section, material section (2), mesh section, texture section,
    /// second material section (1 new + 1 duplicate of the first), then
    /// body + skeleton_anim after the last material. The first mesh is a
    /// tangent-space Warband mesh with a bone group and an extra frame, so
    /// landing on the first material section proves the variable-size
    /// skip arithmetic (bone groups, extra frames, 41-byte vertices); the
    /// second mesh is a 1.011-layout mesh (36-byte vertices) between the
    /// two material sections.
    fn multi_material_mesh_layout_fixture() -> Vec<u8> {
        let mut w = W::new();
        w.tag("rfver ");
        w.u32(1);
        // mesh 1: tangent Warband, bone group + extra frame
        w.tag("mesh");
        w.u32(1);
        w.tag("mesh_tangent");
        w.u32(STANDARD_MESH_FLAG | MESH_FLAG_WARBAND_FORMAT | MESH_FLAG_HAS_TANGENT);
        w.tag("mat_a");
        w.u32(3);
        w.vec3([0.0, 0.0, 0.0]);
        w.vec3([2.0, 0.0, 0.0]);
        w.vec3([0.0, 3.0, 0.0]);
        w.u32(1); // bone groups
        w.u32(7); // bone id
        w.u32(2); // inner entries
        w.u32(0);
        w.f32(0.5);
        w.u32(1);
        w.f32(0.5);
        w.u32(1); // extra frames
        w.u32(0); // time
        w.u32(2); // frame positions
        w.vec3([0.0, 0.0, 0.0]);
        w.vec3([1.0, 0.0, 0.0]);
        w.u32(1); // frame normals
        w.vec3([0.0, 0.0, 1.0]);
        w.u32(3); // vertices (tangent records)
        for i in 0..3 {
            w.i32(i);
            w.u32(0xFFFF_FFFF);
            w.vec3([0.0, 0.0, 1.0]);
            w.vec3([1.0, 0.0, 0.0]);
            w.0.push(1); // tangent handedness byte
            w.f32(i as f32);
            w.f32(0.0);
        }
        w.i32(1);
        w.i32(0);
        w.i32(1);
        w.i32(2);
        // material section 1
        w.tag("material");
        w.u32(2);
        write_material_entry(
            &mut w,
            "mat_a",
            11,
            "shader_a",
            "tex_a",
            1.5,
            [0.1, 0.2, 0.3],
        );
        write_material_entry(
            &mut w,
            "mat_b",
            22,
            "shader_b",
            "tex_b",
            2.5,
            [0.4, 0.5, 0.6],
        );
        // mesh 2: 1.011 layout between the material sections
        w.tag("mesh");
        w.u32(1);
        w.tag("mesh_legacy");
        w.u32(STANDARD_MESH_FLAG);
        w.tag("mat_b");
        w.u32(1);
        w.vec3([0.0, 0.0, 0.0]);
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(1); // vertices (legacy records: uv + uv2)
        w.i32(0);
        w.u32(0xFFFF_FFFF);
        w.vec3([0.0, 0.0, 1.0]);
        w.f32(0.0);
        w.f32(0.0);
        w.f32(9.0);
        w.f32(8.0);
        w.i32(0); // triangles
        // texture section before the second material section
        w.tag("texture");
        w.u32(1);
        w.tag("tex_c");
        w.u32(3);
        // material section 2: new mat_c + duplicate mat_a (first must win)
        w.tag("material");
        w.u32(2);
        write_material_entry(
            &mut w,
            "mat_c",
            33,
            "shader_c",
            "tex_c",
            3.5,
            [0.7, 0.8, 0.9],
        );
        write_material_entry(
            &mut w,
            "mat_a",
            99,
            "shader_dup",
            "tex_dup",
            9.9,
            [9.0, 9.0, 9.0],
        );
        // trailing body + skeleton_anim after the last material
        w.tag("body");
        w.u32(1);
        w.tag("bo_x");
        w.tag("sphere");
        for _ in 0..4 {
            w.f32(0.0);
        }
        w.u32(0);
        w.tag("skeleton_anim");
        w.u32(1);
        w.tag("anim_x");
        w.u32(1); // bone count
        w.u32(1); // frames
        w.u32(0);
        w.f32(0.0);
        w.f32(0.0);
        w.f32(0.0);
        w.f32(1.0);
        w.u32(0); // root frames
        w.tag("end");
        w.done()
    }

    #[test]
    fn fast_matches_full_on_existing_fixture_layouts() {
        for bytes in [
            fixture(true, false, STANDARD_MESH_FLAG),
            fixture(true, true, STANDARD_MESH_FLAG),
            fixture(false, false, STANDARD_MESH_FLAG),
            fixture(true, false, 1234), // nonstandard flag: warning only
        ] {
            let fast = assert_fast_matches_full(&bytes);
            assert_eq!(fast.len(), 1);
            let mat = fast.get("uw_test_mat").expect("material present");
            assert_eq!(mat.specular_coeff, 12.5);
            assert_eq!(mat.diffuse_a, "uw_test_diffuse");
        }
    }

    #[test]
    fn fast_collects_multi_material_and_second_material_section() {
        let bytes = multi_material_mesh_layout_fixture();
        let full = parse_brf(&bytes).expect("multi fixture must parse");
        let names: Vec<&str> = full.materials.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["mat_a", "mat_b", "mat_c", "mat_a"]);

        let fast = assert_fast_matches_full(&bytes);
        assert_eq!(fast.len(), 3, "duplicate mat_a collapses first-wins");
        let keys: Vec<&str> = fast.keys().map(String::as_str).collect();
        assert_eq!(keys, ["mat_a", "mat_b", "mat_c"]);
        // first mat_a wins over the second section's duplicate
        let mat_a = &fast["mat_a"];
        assert_eq!(mat_a.flags, 11);
        assert_eq!(mat_a.shader_name, "shader_a");
        assert_eq!(mat_a.diffuse_a, "tex_a");
        assert_eq!(mat_a.specular_coeff, 1.5);
        assert_eq!(mat_a.specular_color, [0.1, 0.2, 0.3]);
        assert_eq!(fast["mat_b"].flags, 22);
        assert_eq!(fast["mat_c"].diffuse_a, "tex_c");
        assert_eq!(fast["mat_c"].specular_color, [0.7, 0.8, 0.9]);
    }

    #[test]
    fn fast_empty_map_for_material_less_files() {
        // bare end
        let mut w = W::new();
        w.tag("end");
        assert!(assert_fast_matches_full(&w.done()).is_empty());
        // every section present but empty
        let mut w = W::new();
        for section in [
            "texture",
            "shader",
            "material",
            "mesh",
            "body",
            "skeleton",
            "skeleton_anim",
        ] {
            w.tag(section);
            w.u32(0);
        }
        w.tag("end");
        assert!(assert_fast_matches_full(&w.done()).is_empty());
        // mesh-only file (existing one-vertex builder)
        assert!(assert_fast_matches_full(&one_vertex_mesh_bytes(0, 1, 0)).is_empty());
        // an empty material section followed by a populated one
        let mut w = W::new();
        w.tag("material");
        w.u32(0);
        w.tag("material");
        w.u32(1);
        write_material_entry(&mut w, "late_mat", 5, "s", "d", 1.0, [0.0, 0.0, 0.0]);
        w.tag("end");
        let fast = assert_fast_matches_full(&w.done());
        assert!(fast.contains_key("late_mat"));
    }

    #[test]
    fn fast_material_section_errors_are_identical_to_full_parse() {
        let mut cases: Vec<Vec<u8>> = Vec::new();
        cases.push(Vec::new()); // empty input
        // material count claims more than the file has
        for count in [u32::MAX, 10_000] {
            let mut w = W::new();
            w.tag("rfver");
            w.u32(1);
            w.tag("material");
            w.u32(count);
            cases.push(w.done());
        }
        // huge rgltag length as the first material name
        {
            let mut w = W::new();
            w.tag("material");
            w.u32(1);
            w.u32(u32::MAX);
            for _ in 0..12 {
                w.u32(0);
            }
            cases.push(w.done());
        }
        // truncated inside the specular color floats of a material
        {
            let mut w = W::new();
            w.tag("material");
            w.u32(1);
            w.tag("cut_mat");
            w.u32(0);
            w.tag("s");
            w.tag("d");
            w.tag("");
            w.tag("");
            w.tag("");
            w.tag("");
            w.f32(1.0); // coeff only; the three color floats are missing
            cases.push(w.done());
        }
        // dangling section header after rfver, before any material
        {
            let mut w = W::new();
            w.tag("rfver");
            w.u32(1);
            w.0.extend_from_slice(&[0x07, 0x00, 0x00]);
            cases.push(w.done());
        }
        // valid mesh section, then a material count that lies: proves the
        // skip lands exactly where the full parser is when it errors.
        {
            let mut w = W::new();
            write_mesh_head(&mut w, "idx_mesh", "mat");
            w.u32(1);
            w.vec3([0.0, 0.0, 0.0]);
            w.u32(0);
            w.u32(0);
            w.u32(1);
            write_vertex_record(&mut w, 0);
            w.i32(0);
            w.tag("material");
            w.u32(u32::MAX);
            cases.push(w.done());
        }
        for bytes in &cases {
            let full_err = parse_brf(bytes).unwrap_err();
            let fast_err = parse_brf_materials_fast(bytes).unwrap_err();
            assert_eq!(fast_err, full_err, "bytes: {bytes:02X?}");
        }
    }

    #[test]
    fn fast_structural_errors_stay_loud_outside_materials() {
        // unknown section tag before any material: identical error
        let mut w = W::new();
        w.tag("rfver");
        w.u32(1);
        let at = w.0.len();
        w.tag("bogus!");
        w.u32(0);
        let bytes = w.done();
        assert_eq!(
            parse_brf_materials_fast(&bytes).unwrap_err(),
            parse_brf(&bytes).unwrap_err()
        );
        assert!(at > 0);
        // unknown body type: identical error (type word is still decoded)
        let mut w = W::new();
        w.tag("body");
        w.u32(1);
        w.tag("bo");
        w.tag("bogus_type");
        let bytes = w.done();
        let fast_err = parse_brf_materials_fast(&bytes).unwrap_err();
        assert_eq!(fast_err, parse_brf(&bytes).unwrap_err());
        assert!(fast_err.contains("bogus_type"), "{fast_err}");
        // negative triangle count is structural (it sizes the skip)
        let bytes = one_vertex_mesh_bytes(0, -1, 0);
        let full_err = parse_brf(&bytes).unwrap_err();
        assert!(full_err.contains("negative triangle count"), "{full_err}");
        let fast_err = parse_brf_materials_fast(&bytes).unwrap_err();
        assert!(
            fast_err.contains("negative triangle count -1"),
            "{fast_err}"
        );
        // composite nesting past the depth cap: identical error
        let mut w = W::new();
        w.tag("body");
        w.u32(1);
        w.tag("bo_deep");
        for _ in 0..40 {
            w.tag("composite");
            w.u32(1);
        }
        w.tag("sphere");
        for _ in 0..4 {
            w.f32(0.0);
        }
        w.u32(0);
        w.tag("end");
        let bytes = w.done();
        assert_eq!(
            parse_brf_materials_fast(&bytes).unwrap_err(),
            parse_brf(&bytes).unwrap_err()
        );
    }

    #[test]
    fn fast_does_not_validate_mesh_indices_documented_gap() {
        // The documented gap: vertex/triangle index ranges are semantic
        // checks on skipped bodies. Both files below are rejected by the
        // full parser for exactly that reason, and the fast scan must
        // still deliver the material section that follows the mesh.
        for tri_idx in [None, Some(5)] {
            let mut w = W::new();
            w.tag("rfver");
            w.u32(1);
            write_mesh_head(&mut w, "gap_mesh", "mat_after");
            w.u32(1);
            w.vec3([0.0, 0.0, 0.0]);
            w.u32(0);
            w.u32(0);
            w.u32(1);
            // None => pos_idx 7 out of range; Some => valid vertex, tri 5
            let pos_idx = if tri_idx.is_none() { 7 } else { 0 };
            write_vertex_record(&mut w, pos_idx);
            match tri_idx {
                None => w.i32(0),
                Some(idx) => {
                    w.i32(1);
                    w.i32(idx);
                    w.i32(0);
                    w.i32(0);
                }
            }
            w.tag("material");
            w.u32(1);
            write_material_entry(&mut w, "mat_after", 7, "s", "d", 1.0, [0.0, 0.0, 0.0]);
            w.tag("end");
            let bytes = w.done();
            let full_err = parse_brf(&bytes).unwrap_err();
            assert!(
                full_err.contains("pos_idx") || full_err.contains("triangle index"),
                "{full_err}"
            );
            let fast = parse_brf_materials_fast(&bytes)
                .expect("documented gap: fast scan skips index validation");
            assert!(fast.contains_key("mat_after"), "{fast:?}");
        }
    }

    #[test]
    fn fast_matches_full_with_padded_and_uppercase_tags() {
        let mut w = W::new();
        w.tag("RFVER ");
        w.u32(1);
        w.tag("Material ");
        w.u32(1);
        write_material_entry(&mut w, "pad_mat", 3, "s", "d", 2.0, [1.0, 1.0, 1.0]);
        w.tag("mesh ");
        w.u32(0);
        w.tag("end ");
        let fast = assert_fast_matches_full(&w.done());
        assert!(fast.contains_key("pad_mat"));
    }
}
