//! Names-only `.brf` reader (ROADMAP J2, lane SAL-D02): list the mesh and
//! material names stored in a BRF file and render the `mesh.<name>`
//! identities a UW asset reference uses.
//!
//! Clean-room: written from the in-repo format specification
//! (`docs/bilgi/brf-formati.md`), which itself was cross-checked against
//! Swyter's Unlicense 010-Editor template. No GPL OpenBRF code was copied
//! or consulted. This module deliberately does not decode geometry: BRF
//! sections carry no length field, so every section body is *walked* by its
//! own count framing and bulk-skipped, which lands exactly on the next
//! section tag. Only the names (`material` and `mesh` entries) are kept;
//! every other byte is skipped after a count-vs-remaining-bytes check, so
//! a corrupt count fails as a truncation error instead of desynchronising
//! or allocating by an unchecked count.
//!
//! Contract:
//! - Names are returned in file order, duplicates preserved.
//! - A missing `end` section is accepted (names gathered to EOF stand);
//!   bytes after `end` are ignored.
//! - An unknown section tag is an error carrying its byte offset: unknown
//!   sections have no length, so there is no safe way to skip past one.
//! - Names are decoded lossily (the full Studio parser does the same);
//!   callers turning a name into a UW identifier must validate it
//!   themselves (asset-name rule `a-z0-9_`, lane J1).
//!
//! Wired: `uw_cli`'s asset scanner reads BRF names through [`read_brf_names`]
//! (the CLI needs names only; the full geometry parser lives in `uw_studio`).

use crate::brf_write::Material;

/// Hard size ceiling for a `.brf` handed to the reader (256 MB), matching
/// the full Studio parser so both agree on what "too big" means.
pub const MAX_BRF_BYTES: u64 = 256 * 1024 * 1024;

/// Mesh flag bit selecting the Warband vertex layout (UV pair only).
const MESH_FLAG_WARBAND_FORMAT: u32 = 0x2_0000;
/// Mesh flag bit: vertices carry a tangent (3x`f32` + 1 handedness byte)
/// before the UV pair; only meaningful with the Warband layout.
const MESH_FLAG_HAS_TANGENT: u32 = 0x1_0000;
/// Collision-body `composite` nesting cap (a corrupt count must not be
/// able to overflow the stack through recursion).
const MAX_BODY_DEPTH: usize = 32;

/// The names read from one `.brf` file, in file order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BrfNames {
    /// Mesh names from every `mesh` section.
    pub meshes: Vec<String>,
    /// Material names from every `material` section.
    pub materials: Vec<String>,
    /// The material of each mesh, in the order of `meshes`.
    pub worn: Vec<String>,
    /// The materials themselves, in the order of `materials`.
    pub looks: Vec<Material>,
}

impl BrfNames {
    /// The `mesh.<name>` identities for every mesh, in file order.
    pub fn mesh_ids(&self) -> Vec<String> {
        self.meshes
            .iter()
            .map(|name| format!("mesh.{name}"))
            .collect()
    }
}

/// One `mesh.<name>` identity per line (each line `\n`-terminated; an empty
/// list renders as an empty string). This is the golden-file shape the
/// fixture test compares against.
pub fn render_mesh_ids(names: &BrfNames) -> String {
    let mut out = String::new();
    for name in &names.meshes {
        out.push_str("mesh.");
        out.push_str(name);
        out.push('\n');
    }
    out
}

/// Read the mesh and material names from a `.brf` file's bytes. Errors
/// carry the byte offset where scanning failed. Accepted as structurally
/// sound for name purposes: contents of skipped bodies (vertex/triangle
/// indices, floats) are never inspected, only their sizes are consumed.
pub fn read_brf_names(bytes: &[u8]) -> Result<BrfNames, String> {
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
    let mut names = BrfNames::default();
    // without this first part a file is of the older game, whatever its meshes are marked as
    let mut warband = false;
    while cur.remaining() > 0 {
        let at = cur.offset();
        let tag = cur.read_tag("section tag")?;
        // Real files pad the first tag (`rfver `); trailing whitespace in a
        // section name carries no meaning.
        let tag = tag.trim_end();
        if tag.eq_ignore_ascii_case("rfver") {
            warband = cur.read_u32("rfver value")? == 1;
        } else if tag.eq_ignore_ascii_case("texture") {
            skip_textures(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("shader") {
            skip_shaders(&mut cur)?;
        } else if tag.eq_ignore_ascii_case("material") {
            read_material_names(&mut cur, &mut names)?;
        } else if tag.eq_ignore_ascii_case("mesh") {
            read_mesh_names(&mut cur, &mut names, warband)?;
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
    Ok(names)
}

// ---------------------------------------------------------------------------
// Byte cursor (little-endian; every read bounds-checked against the tail)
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

    fn read_u32(&mut self, ctx: &str) -> Result<u32, String> {
        let b = self.read_bytes(4, ctx)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self, ctx: &str) -> Result<i32, String> {
        Ok(self.read_u32(ctx)? as i32)
    }

    /// rgltag bytes: `u32` length word + payload, length validated against
    /// the remaining bytes before the slice is taken.
    fn read_tag_bytes(&mut self, ctx: &str) -> Result<&'a [u8], String> {
        let at = self.pos;
        let len = self.read_u32(ctx)? as usize;
        if len > self.remaining() {
            return Err(format!(
                "truncated BRF at offset {at}: rgltag length {len} for {ctx} exceeds {} remaining bytes",
                self.remaining()
            ));
        }
        self.read_bytes(len, ctx)
    }

    /// rgltag decoded lossily (names in the wild are ASCII).
    fn read_tag(&mut self, ctx: &str) -> Result<String, String> {
        Ok(String::from_utf8_lossy(self.read_tag_bytes(ctx)?).into_owned())
    }

    fn skip_tag(&mut self, ctx: &str) -> Result<(), String> {
        self.read_tag_bytes(ctx)?;
        Ok(())
    }

    /// Validate `count` against the remaining bytes (`count x min_each`
    /// must fit) before any loop or skip sized by it.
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

    /// Validate then bulk-skip `count x each` bytes.
    fn skip_counted(&mut self, count: u32, each: usize, ctx: &str) -> Result<(), String> {
        let count = self.ensure_count(count, each, ctx)?;
        self.skip(count * each, ctx)
    }
}

// ---------------------------------------------------------------------------
// Section walkers. Bodies are consumed field by field (bulk skips for the
// fixed-record arrays); only material/mesh names are retained.
// ---------------------------------------------------------------------------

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
        let option_count = cur.read_u32("shader option count")?;
        cur.skip_counted(option_count, 16, "shader options")?;
    }
    Ok(())
}

fn read_material_names(cur: &mut Cursor<'_>, out: &mut BrfNames) -> Result<(), String> {
    let count = cur.read_u32("material count")?;
    // Per entry at minimum: name tag + flags + five slot tags + coeff/RGB.
    let count = cur.ensure_count(count, 44, "material entries")?;
    for _ in 0..count {
        let name = cur.read_tag("material name")?;
        let flags = cur.read_u32("material flags")?;
        let shader = cur.read_tag("material shader name")?;
        let mut pictures: [String; 5] = Default::default();
        for (to, slot) in pictures.iter_mut().zip(["diffuse_a", "diffuse_b", "bump", "environ", "specular"]) {
            *to = cur.read_tag(&format!("material {slot}"))?;
        }
        // Specular coefficient + specular colour.
        let mut shine = [0.0; 4];
        for to in &mut shine {
            *to = f32::from_bits(cur.read_u32("material specular floats")?);
        }
        out.materials.push(name.clone());
        out.looks.push(Material { name, flags, shader, pictures, shine });
    }
    Ok(())
}

fn read_mesh_names(cur: &mut Cursor<'_>, out: &mut BrfNames, warband: bool) -> Result<(), String> {
    let count = cur.read_u32("mesh count")?;
    // Per entry at minimum: name tag + flags + material tag + five counts.
    let count = cur.ensure_count(count, 32, "mesh entries")?;
    for _ in 0..count {
        let name = cur.read_tag("mesh name")?;
        let flags = cur.read_u32("mesh flags")?;
        let material = cur.read_tag("mesh material name")?;

        let pos_count = cur.read_u32("mesh position count")?;
        cur.skip_counted(pos_count, 12, "mesh positions")?;

        // Skinning bone-influence groups (variable inner counts size them).
        let bone_groups = cur.read_u32("mesh bone-group count")?;
        let bone_groups = cur.ensure_count(bone_groups, 8, "mesh bone groups")?;
        for _ in 0..bone_groups {
            cur.skip(4, "mesh bone-group bone id")?;
            let inner = cur.read_u32("mesh bone-group entry count")?;
            cur.skip_counted(inner, 8, "mesh bone-group entries")?;
        }

        // Extra vertex frames (morph targets).
        let extra_frames = cur.read_u32("mesh extra-frame count")?;
        let extra_frames = cur.ensure_count(extra_frames, 12, "mesh extra frames")?;
        for _ in 0..extra_frames {
            cur.skip(4, "mesh extra-frame time")?;
            let n = cur.read_u32("mesh extra-frame position count")?;
            cur.skip_counted(n, 12, "mesh extra-frame positions")?;
            let n = cur.read_u32("mesh extra-frame normal count")?;
            cur.skip_counted(n, 12, "mesh extra-frame normals")?;
        }

        // Vertex records: the record size is fully determined by the flags.
        let warband_format = warband && flags & MESH_FLAG_WARBAND_FORMAT != 0;
        let has_tangent = warband_format && flags & MESH_FLAG_HAS_TANGENT != 0;
        let vertex_size = 4 /* pos_idx */ + 4 /* colour */ + 12 /* normal */
            + if warband_format {
                (if has_tangent { 13 } else { 0 }) + 8 /* uv */
            } else {
                16 /* uv + uv2 */
            };
        let vtx_count = cur.read_u32("mesh vertex count")?;
        cur.skip_counted(vtx_count, vertex_size, "mesh vertices")?;

        let tri_count_at = cur.offset();
        let tri_count = cur.read_i32("mesh triangle count")?;
        if tri_count < 0 {
            return Err(format!(
                "invalid BRF at offset {tri_count_at}: mesh '{name}' has negative triangle count {tri_count}"
            ));
        }
        cur.skip_counted(tri_count as u32, 12, "mesh triangles")?;

        out.meshes.push(name);
        out.worn.push(material);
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
    let kind = cur.read_tag("body type")?;
    if kind.eq_ignore_ascii_case("composite") {
        let count = cur.read_u32("body composite count")?;
        let count = cur.ensure_count(count, 8, "body composite entries")?;
        for _ in 0..count {
            skip_body_type(cur, depth + 1)?;
        }
    } else if kind.eq_ignore_ascii_case("sphere") {
        // Radius + centre (4 x f32), then flags.
        cur.skip(20, "body sphere")?;
    } else if kind.eq_ignore_ascii_case("capsule") {
        // Radius + two centres (7 x f32), then flags.
        cur.skip(32, "body capsule")?;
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
        // Per bone at minimum: parent + name tag + flag + matrix + position.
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
            // Frame index + quaternion (u32 + 4 x f32).
            cur.skip_counted(frames, 20, "skeleton_anim bone frames")?;
        }
        let frames = cur.read_u32("skeleton_anim root frame count")?;
        // Frame + translation (u32 + 3 x f32).
        cur.skip_counted(frames, 16, "skeleton_anim root frames")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped, self-made fixture (never a TaleWorlds file): rfver +
    /// texture + shader + 2 materials + 2 meshes (Warband plain and
    /// tangent) + body/skeleton/skeleton_anim sections + a second mesh
    /// section (1.011 layout) + `end`. Walking every skipped section
    /// correctly is what lands on the third mesh.
    const FIXTURE: &[u8] = include_bytes!("../tests/brf_names_golden/mini.brf");
    const GOLDEN: &str = include_str!("../tests/brf_names_golden/mini_mesh_ids.golden.txt");

    #[test]
    fn brf_names_golden_fixture_mesh_ids_match() {
        let names = read_brf_names(FIXTURE).expect("fixture must scan");
        assert_eq!(
            names.meshes,
            ["uw_alpha_tri", "uw_beta_tangent", "uw_gamma_1011"]
        );
        assert_eq!(names.materials, ["uw_mat_a", "uw_mat_b"]);
        assert_eq!(
            names.mesh_ids(),
            [
                "mesh.uw_alpha_tri",
                "mesh.uw_beta_tangent",
                "mesh.uw_gamma_1011"
            ]
        );
        // Normalise: a Windows checkout (autocrlf) may turn the golden
        // file's LF endings into CRLF; the renderer's LF shape is the spec.
        assert_eq!(render_mesh_ids(&names), GOLDEN.replace("\r\n", "\n"));
    }

    #[test]
    fn brf_names_empty_input_is_an_error() {
        let err = read_brf_names(&[]).expect_err("empty input must fail");
        assert!(err.contains("empty"), "{err}");
    }

    #[test]
    fn brf_names_unknown_section_reports_its_offset() {
        let mut w = W::new();
        w.tag("bogus_section");
        let err = read_brf_names(&w.done()).expect_err("unknown section must fail");
        assert!(
            err.contains("unknown BRF section tag `bogus_section`"),
            "{err}"
        );
        assert!(err.contains("offset 0"), "{err}");
    }

    #[test]
    fn brf_names_truncated_tag_is_an_error() {
        // rgltag length word says 10 bytes, only 2 are present.
        let mut bytes = 10u32.to_le_bytes().to_vec();
        bytes.extend_from_slice(b"ab");
        let err = read_brf_names(&bytes).expect_err("truncated tag must fail");
        assert!(err.contains("truncated"), "{err}");
    }

    #[test]
    fn brf_names_missing_end_still_yields_names() {
        let mut w = W::new();
        w.tag("mesh");
        w.u32(1);
        w.tag("uw_no_end");
        w.u32(MESH_FLAG_WARBAND_FORMAT);
        w.tag("uw_mat_a");
        w.u32(0); // positions
        w.u32(0); // bone groups
        w.u32(0); // extra frames
        w.u32(0); // vertices
        w.i32(0); // triangles
        let names = read_brf_names(&w.done()).expect("EOF without end must still scan");
        assert_eq!(names.meshes, ["uw_no_end"]);
        assert_eq!(render_mesh_ids(&names), "mesh.uw_no_end\n");
    }

    #[test]
    fn brf_names_negative_triangle_count_is_an_error() {
        let mut w = W::new();
        w.tag("mesh");
        w.u32(1);
        w.tag("uw_bad_tri");
        w.u32(MESH_FLAG_WARBAND_FORMAT);
        w.tag("");
        w.u32(0);
        w.u32(0);
        w.u32(0);
        w.u32(0);
        w.i32(-1);
        let err = read_brf_names(&w.done()).expect_err("negative triangle count must fail");
        assert!(err.contains("negative triangle count -1"), "{err}");
        assert!(err.contains("uw_bad_tri"), "{err}");
    }

    #[test]
    fn brf_names_render_of_no_meshes_is_empty() {
        assert_eq!(render_mesh_ids(&BrfNames::default()), "");
        assert!(BrfNames::default().mesh_ids().is_empty());
    }

    /// Minimal BRF writer for the in-memory error cases (own bytes, built
    /// field by field from the specification in `docs/bilgi/brf-formati.md`).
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
        fn done(self) -> Vec<u8> {
            self.0
        }
    }
}
