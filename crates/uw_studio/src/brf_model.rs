//! Semantic layer for the lossless BRF model (S22).
//!
//! [`crate::brf_lossless`] keeps every raw byte of a `.brf`: raw names, raw
//! `f32` bit patterns, section order and every field of every known section.
//! This module adds the parts needed to actually *use* that full model:
//!
//! - name encoding helpers (UTF-8 fast path, lossless Latin-1 fallback for
//!   display, strict UTF-8 encoding for newly written names);
//! - decoded texture / shader / material / mesh / body-part flag views and
//!   named constants (template names from Swyter's Unlicense
//!   `mab_brf_file.bt`, see `docs/bilgi/studio_tasarim/BRF_BICIMI.md`);
//! - typed `f32` read views over the raw bit storage (positions, extra
//!   frames, bone axes, animation keys, material specular, body geometry),
//!   bounding boxes, skinning/skeleton tree helpers, document statistics;
//! - `validate_doc`: structural checks mirroring the writer plus semantic
//!   warnings over the whole document (rfver, layout hazards, extra-frame
//!   counts/time order, skinning order/range/weights, skeleton parents,
//!   roots, cycles, animation frame indices and bone-track counts, manifold
//!   polygon indices/orientation/flags, non-finite floats, non-UTF-8 names,
//!   duplicate record names);
//! - `NameIndex` + `check_references`: reference resolution for mesh ->
//!   material -> shader/texture and skinning/animation -> skeleton, across
//!   one document or a set of sibling documents (the format is name-based
//!   and skeletons may live in another `.brf` of the same module).
//!
//! Nothing here mutates raw values on read: conversions are views. Editing
//! helpers validate their inputs before changing the document and the
//! existing `write_brf` remains the final authority before disk I/O.

use std::collections::{BTreeMap, BTreeSet};

use crate::brf::{
    BrfBbox, MESH_FLAG_HAS_TANGENT, MESH_FLAG_WARBAND_FORMAT, STANDARD_MESH_FLAG,
    STANDARD_MESH_FLAG_BUILDING,
};
use crate::brf_lossless::{
    expected_layout, AnimationEntry, BodyEntry, BodyPart, Bone, BoneGroup, BrfDoc, ExtraFrame,
    KeyRot, KeyTrans, MaterialEntry, MeshEntry, ShaderEntry, SkeletonEntry, TextureEntry, Vertex,
    VertexLayout, VertexPayload, MAX_BODY_DEPTH, MAX_BONE_NAME, MAX_TAG_NAME,
};

/// OpenBRF keeps at most this many bone influences per vertex in memory
/// (`BrfSkinning::boneIndex[4]`); the measured corpus also never exceeds 4.
pub const MAX_INFLUENCES_PER_VERTEX: usize = 4;

/// A vertex's skin weights are expected to sum to ~1. The measured corpus
/// stays within 0.999999..=1.001; this tolerance only silences tiny float
/// noise, larger deviations are reported as warnings (raw weights are never
/// clamped or normalised).
pub const SKIN_WEIGHT_SUM_TOLERANCE: f64 = 0.005;

// ---------------------------------------------------------------------------
// Name encoding / decoding
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameEncoding {
    Ascii,
    Utf8,
    /// Not valid UTF-8; real files contain Latin-1 bytes (e.g. `0xE9` = `é`).
    NonUtf8,
}

pub fn name_encoding(raw: &[u8]) -> NameEncoding {
    if raw.is_ascii() {
        NameEncoding::Ascii
    } else if std::str::from_utf8(raw).is_ok() {
        NameEncoding::Utf8
    } else {
        NameEncoding::NonUtf8
    }
}

/// Decode a raw BRF name for display: valid UTF-8 is used as-is; otherwise
/// every byte maps to the Unicode code point with the same value (Latin-1 /
/// ISO-8859-1), so `0xE9` displays as `é`. Never used for round-trip writing:
/// the raw `Vec<u8>` stays the source of truth.
pub fn decode_name(raw: &[u8]) -> String {
    match std::str::from_utf8(raw) {
        Ok(text) => text.to_string(),
        Err(_) => raw.iter().map(|&b| char::from(b)).collect(),
    }
}

/// Always interpret bytes as Latin-1, even if they happen to be valid UTF-8.
pub fn decode_name_latin1(raw: &[u8]) -> String {
    raw.iter().map(|&b| char::from(b)).collect()
}

/// Encode a user-supplied name for a new/edited record: UTF-8 bytes,
/// non-empty, at most 255 bytes, no NUL (OpenBRF stores names in
/// NUL-terminated C buffers). Existing raw names are never rewritten through
/// this function.
pub fn encode_utf8_name(name: &str, ctx: &str) -> Result<Vec<u8>, String> {
    if name.is_empty() {
        return Err(format!("{ctx} must not be empty"));
    }
    if name.as_bytes().contains(&0) {
        return Err(format!("{ctx} must not contain NUL bytes"));
    }
    if name.len() > MAX_TAG_NAME {
        return Err(format!(
            "{ctx} is {} bytes; maximum is {MAX_TAG_NAME}",
            name.len()
        ));
    }
    Ok(name.as_bytes().to_vec())
}

fn check_new_raw_name(raw: &[u8], ctx: &str) -> Result<(), String> {
    if raw.is_empty() {
        return Err(format!("{ctx} must not be empty"));
    }
    if raw.contains(&0) {
        return Err(format!("{ctx} must not contain NUL bytes"));
    }
    if raw.len() > MAX_TAG_NAME {
        return Err(format!(
            "{ctx} is {} bytes; maximum is {MAX_TAG_NAME}",
            raw.len()
        ));
    }
    Ok(())
}

/// Common interface for every named record in the lossless model.
pub trait RawName {
    fn raw_name(&self) -> &[u8];
    fn display_name(&self) -> String {
        decode_name(self.raw_name())
    }
}

macro_rules! impl_raw_name {
    ($ty:ty) => {
        impl RawName for $ty {
            fn raw_name(&self) -> &[u8] {
                &self.name_raw
            }
        }
    };
}

impl_raw_name!(TextureEntry);
impl_raw_name!(ShaderEntry);
impl_raw_name!(MaterialEntry);
impl_raw_name!(MeshEntry);
impl_raw_name!(SkeletonEntry);
impl_raw_name!(AnimationEntry);
impl_raw_name!(BodyEntry);
impl_raw_name!(Bone);

// ---------------------------------------------------------------------------
// Flag constants and decoders (BRF_BICIMI.md sections 3-7)
// ---------------------------------------------------------------------------

// -- texture flags ----------------------------------------------------------

pub const TEXTURE_FLAG_UNK0: u32 = 0x0000_0001;
pub const TEXTURE_FLAG_FORCE_HI_RES: u32 = 0x0000_0002;
pub const TEXTURE_FLAG_UNK2: u32 = 0x0000_0004;
pub const TEXTURE_FLAG_LANGUAGE_DEPENDENT: u32 = 0x0000_0008;
pub const TEXTURE_FLAG_HDR_ONLY: u32 = 0x0000_0010;
pub const TEXTURE_FLAG_NO_HDR: u32 = 0x0000_0020;
pub const TEXTURE_FLAG_UNK7: u32 = 0x0000_0080;
pub const TEXTURE_SIZE_U_SHIFT: u32 = 12;
pub const TEXTURE_SIZE_U_MASK: u32 = 0x0000_F000;
pub const TEXTURE_SIZE_V_SHIFT: u32 = 16;
pub const TEXTURE_SIZE_V_MASK: u32 = 0x000F_0000;
pub const TEXTURE_FLAG_CLAMP_U: u32 = 0x0010_0000;
pub const TEXTURE_FLAG_CLAMP_V: u32 = 0x0020_0000;
pub const TEXTURE_ANIMATION_FRAMES_SHIFT: u32 = 24;
pub const TEXTURE_ANIMATION_FRAMES_MASK: u32 = 0x0F00_0000;
/// OpenBRF interprets the 4-bit frame nibble as `nibble * 4` frames.
pub const TEXTURE_ANIMATION_FRAMES_PER_NIBBLE: u32 = 4;
/// Union of every documented / measured texture flag bit.
pub const TEXTURE_FLAGS_KNOWN_MASK: u32 = 0x0F3F_F0BF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedTextureFlags {
    pub force_hi_res: bool,
    pub language_dependent: bool,
    pub hdr_only: bool,
    pub no_hdr: bool,
    pub clamp_u: bool,
    pub clamp_v: bool,
    pub size_u: u32,
    pub size_v: u32,
    pub animation_frames_nibble: u32,
    /// `animation_frames_nibble * 4` (OpenBRF `NFrames`).
    pub animation_frame_count: u32,
    /// Bits outside [`TEXTURE_FLAGS_KNOWN_MASK`]; kept raw, never rejected.
    pub other_bits: u32,
}

pub fn texture_animation_frames_nibble(flags: u32) -> u32 {
    (flags & TEXTURE_ANIMATION_FRAMES_MASK) >> TEXTURE_ANIMATION_FRAMES_SHIFT
}

pub fn texture_animation_frame_count(flags: u32) -> u32 {
    texture_animation_frames_nibble(flags) * TEXTURE_ANIMATION_FRAMES_PER_NIBBLE
}

pub fn decode_texture_flags(flags: u32) -> DecodedTextureFlags {
    let nibble = texture_animation_frames_nibble(flags);
    DecodedTextureFlags {
        force_hi_res: flags & TEXTURE_FLAG_FORCE_HI_RES != 0,
        language_dependent: flags & TEXTURE_FLAG_LANGUAGE_DEPENDENT != 0,
        hdr_only: flags & TEXTURE_FLAG_HDR_ONLY != 0,
        no_hdr: flags & TEXTURE_FLAG_NO_HDR != 0,
        clamp_u: flags & TEXTURE_FLAG_CLAMP_U != 0,
        clamp_v: flags & TEXTURE_FLAG_CLAMP_V != 0,
        size_u: (flags & TEXTURE_SIZE_U_MASK) >> TEXTURE_SIZE_U_SHIFT,
        size_v: (flags & TEXTURE_SIZE_V_MASK) >> TEXTURE_SIZE_V_SHIFT,
        animation_frames_nibble: nibble,
        animation_frame_count: nibble * TEXTURE_ANIMATION_FRAMES_PER_NIBBLE,
        other_bits: flags & !TEXTURE_FLAGS_KNOWN_MASK,
    }
}

// -- shader flags -----------------------------------------------------------

pub const SHADER_FLAG_SPECULAR_ENABLE: u32 = 0x0000_0020;
pub const SHADER_FLAG_STATIC_LIGHTING: u32 = 0x0000_0080;
pub const SHADER_FLAG_USES_ENVMAP: u32 = 0x0000_0100;
pub const SHADER_FLAG_PRESHADED: u32 = 0x0000_1000;
pub const SHADER_FLAG_USES_INSTANCING: u32 = 0x0000_2000;
pub const SHADER_FLAG_BIASED: u32 = 0x0000_8000;
pub const SHADER_FLAG_USES_PIXEL_SHADER: u32 = 0x1000_0000;
pub const SHADER_FLAG_USES_HLSL: u32 = 0x2000_0000;
pub const SHADER_FLAG_USES_NORMAL_MAP: u32 = 0x4000_0000;
pub const SHADER_FLAG_USES_SKINNING: u32 = 0x8000_0000;
pub const SHADER_FLAGS_KNOWN_MASK: u32 = 0xF000_B1A0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedShaderFlags {
    pub specular_enable: bool,
    pub static_lighting: bool,
    pub uses_envmap: bool,
    pub preshaded: bool,
    pub uses_instancing: bool,
    pub biased: bool,
    pub uses_pixel_shader: bool,
    pub uses_hlsl: bool,
    pub uses_normal_map: bool,
    pub uses_skinning: bool,
    /// Bits the template marks unused/unknown; kept raw, never rejected.
    pub other_bits: u32,
}

pub fn decode_shader_flags(flags: u32) -> DecodedShaderFlags {
    DecodedShaderFlags {
        specular_enable: flags & SHADER_FLAG_SPECULAR_ENABLE != 0,
        static_lighting: flags & SHADER_FLAG_STATIC_LIGHTING != 0,
        uses_envmap: flags & SHADER_FLAG_USES_ENVMAP != 0,
        preshaded: flags & SHADER_FLAG_PRESHADED != 0,
        uses_instancing: flags & SHADER_FLAG_USES_INSTANCING != 0,
        biased: flags & SHADER_FLAG_BIASED != 0,
        uses_pixel_shader: flags & SHADER_FLAG_USES_PIXEL_SHADER != 0,
        uses_hlsl: flags & SHADER_FLAG_USES_HLSL != 0,
        uses_normal_map: flags & SHADER_FLAG_USES_NORMAL_MAP != 0,
        uses_skinning: flags & SHADER_FLAG_USES_SKINNING != 0,
        other_bits: flags & !SHADER_FLAGS_KNOWN_MASK,
    }
}

// -- material flags ---------------------------------------------------------

pub const MATERIAL_FLAG_NO_FOG: u32 = 0x0000_0001;
pub const MATERIAL_FLAG_NO_LIGHTING: u32 = 0x0000_0002;
pub const MATERIAL_FLAG_DONT_BLOCK_LIGHT: u32 = 0x0000_0004;
pub const MATERIAL_FLAG_NO_Z_WRITE: u32 = 0x0000_0008;
pub const MATERIAL_FLAG_NO_DEPTH_TEST: u32 = 0x0000_0010;
pub const MATERIAL_FLAG_SPECULAR_ENABLE: u32 = 0x0000_0020;
pub const MATERIAL_FLAG_UNIFORM_LIGHTING: u32 = 0x0000_0040;
/// Hidden in the template, but open in 15 measured real materials; preserved.
pub const MATERIAL_FLAG_BIT7: u32 = 0x0000_0080;
pub const MATERIAL_TRANSPARENCY_SHIFT: u32 = 8;
pub const MATERIAL_TRANSPARENCY_MASK: u32 = 0x0000_0700;
pub const MATERIAL_FLAG_AUTO_NORMALIZE_NORMALS: u32 = 0x0000_0800;
pub const MATERIAL_ALPHA_TEST_SHIFT: u32 = 12;
pub const MATERIAL_ALPHA_TEST_MASK: u32 = 0x0000_3000;
pub const MATERIAL_FLAG_RENDER_FIRST: u32 = 0x0001_0000;
pub const MATERIAL_FLAG_ORIGIN_AT_CAMERA: u32 = 0x0002_0000;
pub const MATERIAL_FLAG_COMBINE_MESHES: u32 = 0x0004_0000;
pub const MATERIAL_FLAG_WARBAND_COMBINE_LOW_POLY_MESHES: u32 = 0x0008_0000;
pub const MATERIAL_RENDER_ORDER_SHIFT: u32 = 24;
pub const MATERIAL_RENDER_ORDER_MASK: u32 = 0x0F00_0000;
pub const MATERIAL_FLAG_INVERT_BUMPMAP: u32 = 0x1000_0000;
pub const MATERIAL_FLAGS_KNOWN_MASK: u32 = 0x1F0F_3FFF;

pub const MATERIAL_TRANSPARENCY_OPAQUE: u32 = 0;
pub const MATERIAL_TRANSPARENCY_BLEND_ALPHA: u32 = 1;
pub const MATERIAL_TRANSPARENCY_ADDITIVE_ALPHA: u32 = 2;
pub const MATERIAL_TRANSPARENCY_MULTIPLY: u32 = 3;
pub const MATERIAL_TRANSPARENCY_ADDITIVE_NO_ALPHA: u32 = 4;
pub const MATERIAL_TRANSPARENCY_AUTO: u32 = 7;

pub const MATERIAL_ALPHA_TEST_NONE: u32 = 0;
pub const MATERIAL_ALPHA_TEST_LARGE_MARGIN: u32 = 1;
pub const MATERIAL_ALPHA_TEST_NORMAL: u32 = 2;
pub const MATERIAL_ALPHA_TEST_TIGHT: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedMaterialFlags {
    pub no_fog: bool,
    pub no_lighting: bool,
    pub dont_block_light: bool,
    pub no_z_write: bool,
    pub no_depth_test: bool,
    pub specular_enable: bool,
    pub uniform_lighting: bool,
    pub auto_normalize_normals: bool,
    pub render_first: bool,
    pub origin_at_camera: bool,
    pub combine_meshes: bool,
    pub warband_combine_low_poly_meshes: bool,
    pub invert_bumpmap: bool,
    /// 3-bit blend mode (0..=7; see `MATERIAL_TRANSPARENCY_*`).
    pub transparency: u32,
    /// 2-bit alpha-test mode (see `MATERIAL_ALPHA_TEST_*`).
    pub alpha_test: u32,
    /// Signed 4-bit render order (-8..=+7), decoded the OpenBRF way.
    pub render_order: i32,
    /// Bits outside [`MATERIAL_FLAGS_KNOWN_MASK`]; kept raw.
    pub other_bits: u32,
}

pub fn decode_material_flags(flags: u32) -> DecodedMaterialFlags {
    let raw_order = ((flags & MATERIAL_RENDER_ORDER_MASK) >> MATERIAL_RENDER_ORDER_SHIFT) as i32;
    let render_order = if raw_order > 7 {
        raw_order - 16
    } else {
        raw_order
    };
    DecodedMaterialFlags {
        no_fog: flags & MATERIAL_FLAG_NO_FOG != 0,
        no_lighting: flags & MATERIAL_FLAG_NO_LIGHTING != 0,
        dont_block_light: flags & MATERIAL_FLAG_DONT_BLOCK_LIGHT != 0,
        no_z_write: flags & MATERIAL_FLAG_NO_Z_WRITE != 0,
        no_depth_test: flags & MATERIAL_FLAG_NO_DEPTH_TEST != 0,
        specular_enable: flags & MATERIAL_FLAG_SPECULAR_ENABLE != 0,
        uniform_lighting: flags & MATERIAL_FLAG_UNIFORM_LIGHTING != 0,
        auto_normalize_normals: flags & MATERIAL_FLAG_AUTO_NORMALIZE_NORMALS != 0,
        render_first: flags & MATERIAL_FLAG_RENDER_FIRST != 0,
        origin_at_camera: flags & MATERIAL_FLAG_ORIGIN_AT_CAMERA != 0,
        combine_meshes: flags & MATERIAL_FLAG_COMBINE_MESHES != 0,
        warband_combine_low_poly_meshes: flags
            & MATERIAL_FLAG_WARBAND_COMBINE_LOW_POLY_MESHES
            != 0,
        invert_bumpmap: flags & MATERIAL_FLAG_INVERT_BUMPMAP != 0,
        transparency: (flags & MATERIAL_TRANSPARENCY_MASK) >> MATERIAL_TRANSPARENCY_SHIFT,
        alpha_test: (flags & MATERIAL_ALPHA_TEST_MASK) >> MATERIAL_ALPHA_TEST_SHIFT,
        render_order,
        other_bits: flags & !MATERIAL_FLAGS_KNOWN_MASK,
    }
}

/// Replace the signed render-order nibble (order must be -8..=7).
pub fn encode_material_render_order(flags: u32, render_order: i32) -> Result<u32, String> {
    if !(-8..=7).contains(&render_order) {
        return Err(format!(
            "material render order {render_order} is outside the signed 4-bit range -8..=7"
        ));
    }
    let nibble = (render_order & 0x0F) as u32;
    Ok((flags & !MATERIAL_RENDER_ORDER_MASK) | (nibble << MATERIAL_RENDER_ORDER_SHIFT))
}

// -- mesh flags -------------------------------------------------------------

pub const MESH_FLAG_UNK_PROPS: u32 = 0x0000_0001;
pub const MESH_FLAG_UNK_PARTICLES: u32 = 0x0000_0002;
pub const MESH_FLAG_UNK_PLANTS: u32 = 0x0000_0004;
pub const MESH_FLAG_UNK_PARTICLES_B: u32 = 0x0000_0008;
pub const MESH_FLAG_UNK_HAIR_AND_BODY_PARTS: u32 = 0x0000_0020;
/// Template's second `unk_particles` bit (bit 8).
pub const MESH_FLAG_UNK_PARTICLES_ALT: u32 = 0x0000_0100;
pub const MESH_FLAG_UNK_SCREEN_SPACE: u32 = 0x0000_0200;
pub const MESH_FLAG_PRE_EXPONENTIATE_COLORS: u32 = 0x0100_0000;
pub const MESH_FLAG_UNK_PARTICLES_C: u32 = 0x0400_0000;
/// The two bits that describe the vertex-record layout (`0x0001_0000` and
/// `0x0002_0000`).
pub const MESH_FORMAT_FLAG_MASK: u32 = MESH_FLAG_HAS_TANGENT | MESH_FLAG_WARBAND_FORMAT;

/// Mesh flags with the two vertex-layout bits cleared (the "user flag base").
pub fn mesh_flag_base(flags: u32) -> u32 {
    flags & !MESH_FORMAT_FLAG_MASK
}

/// Real shipped meshes have a base of 0 or 1 once the layout bits are
/// cleared; anything else is kept raw but reported as a warning.
pub fn mesh_flags_have_standard_base(flags: u32) -> bool {
    let base = mesh_flag_base(flags);
    base == STANDARD_MESH_FLAG || base == STANDARD_MESH_FLAG_BUILDING
}

// -- body part flags --------------------------------------------------------

/// Bit 0 is hidden in the template; OpenBRF uses it as a hitbox flag.
pub const BODY_PART_FLAG_0X1: u32 = 0x0000_0001;
/// OpenBRF hitbox flag name for bit 0.
pub const BODY_PART_FLAG_HITBOX: u32 = 0x0000_0001;
pub const BF_NO_COLLISION: u32 = 0x0000_0002;
pub const BF_INVISIBLE: u32 = 0x0000_0004;
pub const BF_INDESTRUCTIBLE: u32 = 0x0000_0008;
pub const BF_TERRAIN_QUAD: u32 = 0x0000_0010;
pub const BF_BARRIER_AI: u32 = 0x0000_0100;
pub const BF_TREE: u32 = 0x0000_0200;
pub const BF_DUSTY: u32 = 0x0000_4000;
pub const BF_UNKNOWN: u32 = 0x0000_8000;
pub const BF_BARRIER_2D: u32 = 0x0001_0000;
pub const BF_DYNAMIC: u32 = 0x0002_0000;
pub const BF_MOVEABLE: u32 = 0x0004_0000;
pub const BF_LADDER: u32 = 0x0008_0000;
pub const BF_BARRIER_3D: u32 = 0x0010_0000;
pub const BF_BARRIER_PLAYER: u32 = 0x0020_0000;
pub const BF_STATIC_MOVEMENT: u32 = 0x0080_0000;
pub const BF_BARRIER_AI_3D: u32 = 0x0100_0000;
pub const BODY_PART_FLAGS_KNOWN_MASK: u32 = 0x01BF_C31F;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedBodyPartFlags {
    pub no_collision: bool,
    pub invisible: bool,
    pub indestructible: bool,
    pub terrain_quad: bool,
    pub barrier_ai: bool,
    pub tree: bool,
    pub dusty: bool,
    pub unknown: bool,
    pub barrier_2d: bool,
    pub dynamic: bool,
    pub moveable: bool,
    pub ladder: bool,
    pub barrier_3d: bool,
    pub barrier_player: bool,
    pub static_movement: bool,
    pub barrier_ai_3d: bool,
    /// Other bits, including hitbox skeleton-name bytes in the upper bytes.
    pub other_bits: u32,
}

pub fn decode_body_part_flags(flags: u32) -> DecodedBodyPartFlags {
    DecodedBodyPartFlags {
        no_collision: flags & BF_NO_COLLISION != 0,
        invisible: flags & BF_INVISIBLE != 0,
        indestructible: flags & BF_INDESTRUCTIBLE != 0,
        terrain_quad: flags & BF_TERRAIN_QUAD != 0,
        barrier_ai: flags & BF_BARRIER_AI != 0,
        tree: flags & BF_TREE != 0,
        dusty: flags & BF_DUSTY != 0,
        unknown: flags & BF_UNKNOWN != 0,
        barrier_2d: flags & BF_BARRIER_2D != 0,
        dynamic: flags & BF_DYNAMIC != 0,
        moveable: flags & BF_MOVEABLE != 0,
        ladder: flags & BF_LADDER != 0,
        barrier_3d: flags & BF_BARRIER_3D != 0,
        barrier_player: flags & BF_BARRIER_PLAYER != 0,
        static_movement: flags & BF_STATIC_MOVEMENT != 0,
        barrier_ai_3d: flags & BF_BARRIER_AI_3D != 0,
        other_bits: flags & !BODY_PART_FLAGS_KNOWN_MASK,
    }
}

// ---------------------------------------------------------------------------
// Typed f32 views and geometry helpers
// ---------------------------------------------------------------------------

pub fn bits_to_f32(bits: u32) -> f32 {
    f32::from_bits(bits)
}

pub fn vec3_f32(v: [u32; 3]) -> [f32; 3] {
    [
        f32::from_bits(v[0]),
        f32::from_bits(v[1]),
        f32::from_bits(v[2]),
    ]
}

pub fn vec3_bits(v: [f32; 3]) -> [u32; 3] {
    [v[0].to_bits(), v[1].to_bits(), v[2].to_bits()]
}

pub fn vec2_f32(v: [u32; 2]) -> [f32; 2] {
    [f32::from_bits(v[0]), f32::from_bits(v[1])]
}

pub fn vec2_bits(v: [f32; 2]) -> [u32; 2] {
    [v[0].to_bits(), v[1].to_bits()]
}

/// True for the raw bit pattern of any NaN or +/-Infinity.
pub fn bits_are_non_finite(bits: u32) -> bool {
    bits & 0x7F80_0000 == 0x7F80_0000
}

pub fn vec3_has_non_finite(v: [u32; 3]) -> bool {
    v.iter().any(|&b| bits_are_non_finite(b))
}

impl ExtraFrame {
    pub fn positions_f32(&self) -> Vec<[f32; 3]> {
        self.positions.iter().map(|&v| vec3_f32(v)).collect()
    }

    pub fn normals_f32(&self) -> Vec<[f32; 3]> {
        self.normals.iter().map(|&v| vec3_f32(v)).collect()
    }
}

impl Vertex {
    pub fn legacy(
        pos_idx: i32,
        color: u32,
        normal: [f32; 3],
        uv: [f32; 2],
        uv2: [f32; 2],
    ) -> Self {
        Vertex {
            pos_idx,
            color,
            normal: vec3_bits(normal),
            payload: VertexPayload::Legacy {
                uv: vec2_bits(uv),
                uv2: vec2_bits(uv2),
            },
        }
    }

    pub fn uv(pos_idx: i32, color: u32, normal: [f32; 3], uv: [f32; 2]) -> Self {
        Vertex {
            pos_idx,
            color,
            normal: vec3_bits(normal),
            payload: VertexPayload::Uv { uv: vec2_bits(uv) },
        }
    }

    pub fn tangent(
        pos_idx: i32,
        color: u32,
        normal: [f32; 3],
        tangent: [f32; 3],
        handedness: u8,
        uv: [f32; 2],
    ) -> Self {
        Vertex {
            pos_idx,
            color,
            normal: vec3_bits(normal),
            payload: VertexPayload::Tangent {
                tangent: vec3_bits(tangent),
                handedness,
                uv: vec2_bits(uv),
            },
        }
    }

    pub fn normal_f32(&self) -> [f32; 3] {
        vec3_f32(self.normal)
    }

    pub fn tangent_f32(&self) -> Option<([f32; 3], u8)> {
        match &self.payload {
            VertexPayload::Tangent {
                tangent, handedness, ..
            } => Some((vec3_f32(*tangent), *handedness)),
            _ => None,
        }
    }

    pub fn uv_bits(&self) -> [u32; 2] {
        match &self.payload {
            VertexPayload::Legacy { uv, .. }
            | VertexPayload::Uv { uv }
            | VertexPayload::Tangent { uv, .. } => *uv,
        }
    }

    pub fn uv_f32(&self) -> [f32; 2] {
        vec2_f32(self.uv_bits())
    }

    pub fn uv2_f32(&self) -> Option<[f32; 2]> {
        match &self.payload {
            VertexPayload::Legacy { uv2, .. } => Some(vec2_f32(*uv2)),
            _ => None,
        }
    }

    /// Human-readable on-disk record layout of this vertex.
    pub fn layout_name(&self) -> &'static str {
        match &self.payload {
            VertexPayload::Legacy { .. } => "1.011 (36-byte)",
            VertexPayload::Uv { .. } => "Warband UV (28-byte)",
            VertexPayload::Tangent { .. } => "Warband tangent (41-byte)",
        }
    }
}

fn bounds_of_positions(positions: &[[u32; 3]]) -> Option<BrfBbox> {
    let mut out: Option<BrfBbox> = None;
    for &raw in positions {
        let p = vec3_f32(raw);
        if p.iter().any(|c| !c.is_finite()) {
            continue;
        }
        out = Some(match out {
            None => BrfBbox { min: p, max: p },
            Some(mut b) => {
                for i in 0..3 {
                    if p[i] < b.min[i] {
                        b.min[i] = p[i];
                    }
                    if p[i] > b.max[i] {
                        b.max[i] = p[i];
                    }
                }
                b
            }
        });
    }
    out
}

fn union_bounds(target: &mut Option<BrfBbox>, other: BrfBbox) {
    *target = Some(match *target {
        None => other,
        Some(mut b) => {
            for i in 0..3 {
                if other.min[i] < b.min[i] {
                    b.min[i] = other.min[i];
                }
                if other.max[i] > b.max[i] {
                    b.max[i] = other.max[i];
                }
            }
            b
        }
    });
}

impl MeshEntry {
    pub fn positions_f32(&self) -> Vec<[f32; 3]> {
        self.positions.iter().map(|&v| vec3_f32(v)).collect()
    }

    pub fn position_f32(&self, idx: usize) -> Option<[f32; 3]> {
        self.positions.get(idx).map(|&v| vec3_f32(v))
    }

    /// Resolve a vertex's `pos_idx` to its base position.
    pub fn vertex_position_f32(&self, vertex_idx: usize) -> Option<[f32; 3]> {
        let v = self.vertices.get(vertex_idx)?;
        if v.pos_idx < 0 {
            return None;
        }
        self.position_f32(v.pos_idx as usize)
    }

    /// Bounding box over the deduplicated position list; non-finite values
    /// are skipped, `None` when no finite position exists.
    pub fn bbox(&self) -> Option<BrfBbox> {
        bounds_of_positions(&self.positions)
    }

    /// Triangle indices as validated by the caller: returns the first
    /// out-of-range index, if any.
    pub fn first_invalid_triangle_index(&self) -> Option<(usize, usize, i32)> {
        for (ti, tri) in self.triangles.iter().enumerate() {
            for (corner, &idx) in tri.iter().enumerate() {
                if idx < 0 || idx as usize >= self.vertices.len() {
                    return Some((ti, corner, idx));
                }
            }
        }
        None
    }

    /// Replace one base position (f32 -> raw bits).
    pub fn set_position(&mut self, index: usize, position: [f32; 3]) -> Result<(), String> {
        let len = self.positions.len();
        let slot = self
            .positions
            .get_mut(index)
            .ok_or_else(|| format!("position index {index} out of range ({len} positions)"))?;
        *slot = vec3_bits(position);
        Ok(())
    }

    /// Append one base position and return its index.
    pub fn push_position(&mut self, position: [f32; 3]) -> Result<usize, String> {
        let idx = self.positions.len();
        if idx > u32::MAX as usize {
            return Err("position count exceeds u32".to_string());
        }
        self.positions.push(vec3_bits(position));
        Ok(idx)
    }

    pub fn set_vertex_normal(&mut self, vertex: usize, normal: [f32; 3]) -> Result<(), String> {
        let len = self.vertices.len();
        let v = self
            .vertices
            .get_mut(vertex)
            .ok_or_else(|| format!("vertex index {vertex} out of range ({len} vertices)"))?;
        v.normal = vec3_bits(normal);
        Ok(())
    }

    /// Append a vertex after checking its `pos_idx`; returns its index.
    pub fn push_vertex(&mut self, vertex: Vertex) -> Result<usize, String> {
        if vertex.pos_idx < 0 || vertex.pos_idx as usize >= self.positions.len() {
            return Err(format!(
                "vertex pos_idx {} out of range ({} positions)",
                vertex.pos_idx,
                self.positions.len()
            ));
        }
        let idx = self.vertices.len();
        if idx > u32::MAX as usize {
            return Err("vertex count exceeds u32".to_string());
        }
        self.vertices.push(vertex);
        Ok(idx)
    }

    /// Append a triangle after checking all three vertex indices.
    pub fn push_triangle(&mut self, tri: [i32; 3]) -> Result<usize, String> {
        for &idx in &tri {
            if idx < 0 || idx as usize >= self.vertices.len() {
                return Err(format!(
                    "triangle index {idx} out of range ({} vertices)",
                    self.vertices.len()
                ));
            }
        }
        if self.triangles.len() >= i32::MAX as usize {
            return Err("triangle count exceeds i32::MAX".to_string());
        }
        let idx = self.triangles.len();
        self.triangles.push(tri);
        Ok(idx)
    }
}

impl Bone {
    pub fn axis_x_f32(&self) -> [f32; 3] {
        vec3_f32(self.axis_x)
    }

    pub fn axis_z_f32(&self) -> [f32; 3] {
        vec3_f32(self.axis_z)
    }

    pub fn axis_y_f32(&self) -> [f32; 3] {
        vec3_f32(self.axis_y)
    }

    pub fn translation_f32(&self) -> [f32; 3] {
        vec3_f32(self.translation)
    }
}

impl SkeletonEntry {
    /// Bone indices whose parent is `-1` (roots).
    pub fn roots(&self) -> Vec<usize> {
        self.bones
            .iter()
            .enumerate()
            .filter(|(_, b)| b.parent == -1)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn children_of(&self, bone: usize) -> Vec<usize> {
        self.bones
            .iter()
            .enumerate()
            .filter(|(_, b)| b.parent == bone as i32)
            .map(|(i, _)| i)
            .collect()
    }

    /// True when the parent links contain a cycle (self-parent included).
    /// Out-of-range parents are not cycles; see [`Self::topological_order`].
    pub fn has_cycle(&self) -> bool {
        let n = self.bones.len();
        let mut state = vec![0u8; n]; // 0 unvisited, 1 on current walk, 2 done
        for start in 0..n {
            if state[start] != 0 {
                continue;
            }
            let mut path = Vec::new();
            let mut cur = start;
            loop {
                if state[cur] == 1 {
                    return true;
                }
                if state[cur] == 2 {
                    break;
                }
                state[cur] = 1;
                path.push(cur);
                let p = self.bones[cur].parent;
                if p == -1 || p < -1 || p as usize >= n {
                    break;
                }
                cur = p as usize;
            }
            for i in path {
                state[i] = 2;
            }
        }
        false
    }

    /// Parents-before-children order, or `None` when a parent index is out
    /// of range or the links contain a cycle (forests with multiple roots
    /// are ordered fine, roots first in index order).
    pub fn topological_order(&self) -> Option<Vec<usize>> {
        let n = self.bones.len();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut roots = Vec::new();
        for (i, b) in self.bones.iter().enumerate() {
            if b.parent == -1 {
                roots.push(i);
            } else if b.parent < -1 || b.parent as usize >= n {
                return None;
            } else {
                children[b.parent as usize].push(i);
            }
        }
        let mut order = Vec::with_capacity(n);
        let mut stack: Vec<usize> = roots.into_iter().rev().collect();
        while let Some(i) = stack.pop() {
            order.push(i);
            for &c in children[i].iter().rev() {
                stack.push(c);
            }
        }
        if order.len() == n {
            Some(order)
        } else {
            None
        }
    }

    /// Every parent index is `-1` or in `0..bones.len()`.
    pub fn parents_in_range(&self) -> bool {
        let n = self.bones.len();
        self.bones
            .iter()
            .all(|b| b.parent == -1 || (b.parent >= 0 && (b.parent as usize) < n))
    }
}

impl KeyRot {
    pub fn quaternion_f32(&self) -> [f32; 4] {
        [
            f32::from_bits(self.quaternion[0]),
            f32::from_bits(self.quaternion[1]),
            f32::from_bits(self.quaternion[2]),
            f32::from_bits(self.quaternion[3]),
        ]
    }
}

impl KeyTrans {
    pub fn translation_f32(&self) -> [f32; 3] {
        vec3_f32(self.translation)
    }
}

impl AnimationEntry {
    pub fn min_frame_index(&self) -> Option<i32> {
        let mut out: Option<i32> = None;
        for track in &self.bone_tracks {
            for key in track {
                out = Some(match out {
                    Some(v) => v.min(key.frame_index),
                    None => key.frame_index,
                });
            }
        }
        for key in &self.root_translation {
            out = Some(match out {
                Some(v) => v.min(key.frame_index),
                None => key.frame_index,
            });
        }
        out
    }

    pub fn max_frame_index(&self) -> Option<i32> {
        let mut out: Option<i32> = None;
        for track in &self.bone_tracks {
            for key in track {
                out = Some(match out {
                    Some(v) => v.max(key.frame_index),
                    None => key.frame_index,
                });
            }
        }
        for key in &self.root_translation {
            out = Some(match out {
                Some(v) => v.max(key.frame_index),
                None => key.frame_index,
            });
        }
        out
    }

    /// `(bone rotation keys, root translation keys)` totals.
    pub fn key_counts(&self) -> (usize, usize) {
        let rot = self.bone_tracks.iter().map(|t| t.len()).sum();
        (rot, self.root_translation.len())
    }
}

impl BodyPart {
    pub fn kind_name(&self) -> &'static str {
        match self {
            BodyPart::Composite(_) => "composite",
            BodyPart::Sphere { .. } => "sphere",
            BodyPart::Capsule { .. } => "capsule",
            BodyPart::Face { .. } => "face",
            BodyPart::Manifold { .. } => "manifold",
        }
    }

    /// Number of body-part nodes in this subtree (composite nodes included).
    pub fn part_count(&self) -> usize {
        match self {
            BodyPart::Composite(children) => {
                1 + children.iter().map(Self::part_count).sum::<usize>()
            }
            _ => 1,
        }
    }

    /// Total manifold polygons in this subtree.
    pub fn polygon_count(&self) -> usize {
        match self {
            BodyPart::Composite(children) => children.iter().map(Self::polygon_count).sum(),
            BodyPart::Manifold { polygons, .. } => polygons.len(),
            _ => 0,
        }
    }

    /// Leaf flags (`None` for composite; manifold keeps per-polygon flags).
    pub fn flags(&self) -> Option<u32> {
        match self {
            BodyPart::Sphere { flags, .. }
            | BodyPart::Capsule { flags, .. }
            | BodyPart::Face { flags, .. } => Some(*flags),
            BodyPart::Composite(_) | BodyPart::Manifold { .. } => None,
        }
    }

    /// Bounding box over the collision geometry; non-finite values are
    /// skipped and `None` means no finite geometry.
    pub fn bbox(&self) -> Option<BrfBbox> {
        match self {
            BodyPart::Composite(children) => {
                let mut out = None;
                for child in children {
                    if let Some(b) = child.bbox() {
                        union_bounds(&mut out, b);
                    }
                }
                out
            }
            BodyPart::Sphere {
                radius_bits, center, ..
            } => {
                let r = f32::from_bits(*radius_bits).abs();
                let c = vec3_f32(*center);
                if !r.is_finite() || c.iter().any(|v| !v.is_finite()) {
                    return None;
                }
                Some(BrfBbox {
                    min: [c[0] - r, c[1] - r, c[2] - r],
                    max: [c[0] + r, c[1] + r, c[2] + r],
                })
            }
            BodyPart::Capsule {
                radius_bits,
                end_a,
                end_b,
                ..
            } => {
                let r = f32::from_bits(*radius_bits).abs();
                let a = vec3_f32(*end_a);
                let b = vec3_f32(*end_b);
                if !r.is_finite()
                    || a.iter().any(|v| !v.is_finite())
                    || b.iter().any(|v| !v.is_finite())
                {
                    return None;
                }
                Some(BrfBbox {
                    min: [
                        a[0].min(b[0]) - r,
                        a[1].min(b[1]) - r,
                        a[2].min(b[2]) - r,
                    ],
                    max: [
                        a[0].max(b[0]) + r,
                        a[1].max(b[1]) + r,
                        a[2].max(b[2]) + r,
                    ],
                })
            }
            BodyPart::Face { vertices, .. } => bounds_of_positions(vertices),
            BodyPart::Manifold { vertices, .. } => bounds_of_positions(vertices),
        }
    }
}

impl BodyEntry {
    pub fn bbox(&self) -> Option<BrfBbox> {
        self.root.bbox()
    }
}

/// Aggregate counts over a document (for summaries, tests and corpus stats).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrfStats {
    pub sections: usize,
    pub rfver: Option<u32>,
    pub textures: usize,
    pub shaders: usize,
    pub shader_alternates: usize,
    pub shader_options: usize,
    pub materials: usize,
    pub meshes: usize,
    pub mesh_positions: usize,
    pub mesh_vertices: usize,
    pub mesh_triangles: usize,
    pub bone_groups: usize,
    pub bone_influences: usize,
    pub extra_frames: usize,
    pub skeletons: usize,
    pub bones: usize,
    pub animations: usize,
    pub animation_bone_tracks: usize,
    pub animation_rotation_keys: usize,
    pub animation_root_keys: usize,
    pub bodies: usize,
    pub body_parts: usize,
    pub body_polygons: usize,
}

impl BrfDoc {
    /// First `rfver` section value, if any (1 = Warband, `None` = 1.011).
    pub fn rfver(&self) -> Option<u32> {
        self.sections.iter().find_map(|s| match &s.body {
            crate::brf_lossless::SectionBody::Rfver(v) => Some(*v),
            _ => None,
        })
    }

    pub fn is_warband(&self) -> bool {
        self.rfver() == Some(1)
    }

    pub fn stats(&self) -> BrfStats {
        let mut st = BrfStats::default();
        st.sections = self.sections.len();
        st.rfver = self.rfver();
        for sec in &self.sections {
            match &sec.body {
                crate::brf_lossless::SectionBody::Rfver(_) | crate::brf_lossless::SectionBody::End => {}
                crate::brf_lossless::SectionBody::Texture(v) => st.textures += v.len(),
                crate::brf_lossless::SectionBody::Shader(v) => {
                    for s in v {
                        st.shaders += 1;
                        st.shader_alternates += s.alternates_raw.len();
                        st.shader_options += s.options.len();
                    }
                }
                crate::brf_lossless::SectionBody::Material(v) => st.materials += v.len(),
                crate::brf_lossless::SectionBody::Mesh(v) => {
                    for m in v {
                        st.meshes += 1;
                        st.mesh_positions += m.positions.len();
                        st.mesh_vertices += m.vertices.len();
                        st.mesh_triangles += m.triangles.len();
                        st.bone_groups += m.bone_groups.len();
                        st.bone_influences += m
                            .bone_groups
                            .iter()
                            .map(|g| g.entries.len())
                            .sum::<usize>();
                        st.extra_frames += m.extra_frames.len();
                    }
                }
                crate::brf_lossless::SectionBody::Skeleton(v) => {
                    for s in v {
                        st.skeletons += 1;
                        st.bones += s.bones.len();
                    }
                }
                crate::brf_lossless::SectionBody::SkeletonAnim(v) => {
                    for a in v {
                        st.animations += 1;
                        st.animation_bone_tracks += a.bone_tracks.len();
                        let rot: usize = a.bone_tracks.iter().map(|t| t.len()).sum();
                        st.animation_rotation_keys += rot;
                        st.animation_root_keys += a.root_translation.len();
                    }
                }
                crate::brf_lossless::SectionBody::Body(v) => {
                    for b in v {
                        st.bodies += 1;
                        st.body_parts += b.root.part_count();
                        st.body_polygons += b.root.polygon_count();
                    }
                }
            }
        }
        st
    }
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    pub code: &'static str,
    pub section_index: Option<usize>,
    pub message: String,
}

impl Issue {
    pub fn error(code: &'static str, section_index: Option<usize>, message: impl Into<String>) -> Self {
        Issue {
            severity: Severity::Error,
            code,
            section_index,
            message: message.into(),
        }
    }

    pub fn warning(code: &'static str, section_index: Option<usize>, message: impl Into<String>) -> Self {
        Issue {
            severity: Severity::Warning,
            code,
            section_index,
            message: message.into(),
        }
    }

    pub fn info(code: &'static str, section_index: Option<usize>, message: impl Into<String>) -> Self {
        Issue {
            severity: Severity::Info,
            code,
            section_index,
            message: message.into(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    pub fn is_warning(&self) -> bool {
        self.severity == Severity::Warning
    }
}

pub fn issues_have_errors(issues: &[Issue]) -> bool {
    issues.iter().any(Issue::is_error)
}

fn trimmed_ascii(tag: &[u8]) -> &[u8] {
    let mut end = tag.len();
    while end > 0 && tag[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &tag[..end]
}

fn push_issue(
    issues: &mut Vec<Issue>,
    severity: Severity,
    code: &'static str,
    si: Option<usize>,
    message: String,
) {
    issues.push(Issue {
        severity,
        code,
        section_index: si,
        message,
    });
}

fn check_name_len(issues: &mut Vec<Issue>, raw: &[u8], si: usize, ctx: &str) {
    if raw.len() > MAX_TAG_NAME {
        push_issue(
            issues,
            Severity::Error,
            "E_NAME_TOO_LONG",
            Some(si),
            format!(
                "{ctx} is {} bytes; OpenBRF rejects strings of {MAX_TAG_NAME}+ bytes",
                raw.len()
            ),
        );
    }
    if raw.contains(&0) {
        push_issue(
            issues,
            Severity::Warning,
            "W_NAME_NUL",
            Some(si),
            format!(
                "{ctx} contains a NUL byte; OpenBRF stores names in C buffers and would truncate it"
            ),
        );
    }
}

fn check_name_encoding_info(issues: &mut Vec<Issue>, raw: &[u8], si: usize, ctx: &str) {
    if name_encoding(raw) == NameEncoding::NonUtf8 {
        push_issue(
            issues,
            Severity::Info,
            "I_NAME_NON_UTF8",
            Some(si),
            format!(
                "{ctx} has raw bytes that are not valid UTF-8 (preserved losslessly, displayed as `{}`); {:?}",
                decode_name(raw),
                raw
            ),
        );
    }
}

fn count_non_finite_vec3(v: [u32; 3]) -> usize {
    v.iter().filter(|&&b| bits_are_non_finite(b)).count()
}

fn count_non_finite_list(list: &[[u32; 3]]) -> usize {
    list.iter().map(|&v| count_non_finite_vec3(v)).sum()
}

fn vertex_non_finite_count(v: &Vertex) -> usize {
    let mut count = count_non_finite_vec3(v.normal);
    match &v.payload {
        VertexPayload::Legacy { uv, uv2 } => {
            count += uv.iter().filter(|&&b| bits_are_non_finite(b)).count();
            count += uv2.iter().filter(|&&b| bits_are_non_finite(b)).count();
        }
        VertexPayload::Uv { uv } => {
            count += uv.iter().filter(|&&b| bits_are_non_finite(b)).count();
        }
        VertexPayload::Tangent {
            tangent, uv, ..
        } => {
            count += count_non_finite_vec3(*tangent);
            count += uv.iter().filter(|&&b| bits_are_non_finite(b)).count();
        }
    }
    count
}

fn layout_label(layout: VertexLayout) -> &'static str {
    match layout {
        VertexLayout::Legacy => "1.011 (36-byte)",
        VertexLayout::Uv => "Warband UV (28-byte)",
        VertexLayout::Tangent => "Warband tangent (41-byte)",
    }
}

/// Validate a document and report every structural error and semantic
/// warning collected in one pass. Structural errors mirror `write_brf`;
/// warnings flag legal-but-suspicious data (unknown/odd flags, weight range,
/// count mismatches, ...) that must still round-trip byte-for-byte.
pub fn validate_doc(doc: &BrfDoc) -> Vec<Issue> {
    let mut issues = Vec::new();
    if doc.sections.is_empty() {
        issues.push(Issue::error(
            "E_DOC_EMPTY",
            None,
            "document has no sections",
        ));
        return issues;
    }

    // Pre-scan skeletons so animations are checked regardless of section order.
    let mut doc_skeleton_bone_counts: Vec<usize> = Vec::new();
    for sec in &doc.sections {
        if let crate::brf_lossless::SectionBody::Skeleton(v) = &sec.body {
            for s in v {
                doc_skeleton_bone_counts.push(s.bones.len());
            }
        }
    }

    let last_idx = doc.sections.len() - 1;
    let mut rfver_seen: Option<u32> = None;
    let mut rfver_count = 0usize;

    for (si, sec) in doc.sections.iter().enumerate() {
        let body = &sec.body;
        if !body.matches_tag(&sec.tag_raw) {
            push_issue(
                &mut issues,
                Severity::Error,
                "E_SECTION_TAG_MISMATCH",
                Some(si),
                format!(
                    "section {si} tag `{}` does not match body type `{}`",
                    decode_name(trimmed_ascii(&sec.tag_raw)),
                    decode_name(body.canonical_tag())
                ),
            );
        }
        if sec.tag_raw.len() > MAX_TAG_NAME {
            push_issue(
                &mut issues,
                Severity::Error,
                "E_TAG_TOO_LONG",
                Some(si),
                format!(
                    "section {si} tag is {} bytes; maximum is {MAX_TAG_NAME}",
                    sec.tag_raw.len()
                ),
            );
        }
        match body {
            crate::brf_lossless::SectionBody::Rfver(value) => {
                rfver_count += 1;
                if *value != 1 {
                    push_issue(
                        &mut issues,
                        Severity::Warning,
                        "W_RFVER_VALUE",
                        Some(si),
                        format!(
                            "rfver value {value} is not the Warband value 1; only rfver 1 enables Warband vertex layouts"
                        ),
                    );
                }
                if rfver_count > 1 {
                    push_issue(
                        &mut issues,
                        Severity::Warning,
                        "W_RFVER_MULTIPLE",
                        Some(si),
                        format!("duplicate rfver section at index {si} (value {value}); last preceding rfver decides mesh layout"),
                    );
                }
                rfver_seen = Some(*value);
            }
            crate::brf_lossless::SectionBody::Texture(entries) => {
                for (i, e) in entries.iter().enumerate() {
                    let ctx = format!("texture `{}`[{i}]", decode_name(&e.name_raw));
                    check_name_len(&mut issues, &e.name_raw, si, &format!("{ctx} name"));
                    check_name_encoding_info(&mut issues, &e.name_raw, si, &ctx);
                }
            }
            crate::brf_lossless::SectionBody::Shader(entries) => {
                for (i, e) in entries.iter().enumerate() {
                    let ctx = format!("shader `{}`[{i}]", decode_name(&e.name_raw));
                    check_name_len(&mut issues, &e.name_raw, si, &format!("{ctx} name"));
                    check_name_encoding_info(&mut issues, &e.name_raw, si, &ctx);
                    check_name_len(&mut issues, &e.technique_raw, si, &format!("{ctx} technique"));
                    if e.alternates_raw.len() > 1 {
                        push_issue(
                            &mut issues,
                            Severity::Error,
                            "E_SHADER_ALTERNATES",
                            Some(si),
                            format!(
                                "{ctx} has {} alternates; OpenBRF supports at most 1 fallback",
                                e.alternates_raw.len()
                            ),
                        );
                    }
                    for (ai, alt) in e.alternates_raw.iter().enumerate() {
                        check_name_len(
                            &mut issues,
                            alt,
                            si,
                            &format!("{ctx} alternate[{ai}]"),
                        );
                    }
                }
            }
            crate::brf_lossless::SectionBody::Material(entries) => {
                for (i, m) in entries.iter().enumerate() {
                    let ctx = format!("material `{}`[{i}]", decode_name(&m.name_raw));
                    check_name_len(&mut issues, &m.name_raw, si, &format!("{ctx} name"));
                    check_name_encoding_info(&mut issues, &m.name_raw, si, &ctx);
                    if m.shader_raw.is_empty() {
                        push_issue(
                            &mut issues,
                            Severity::Error,
                            "E_MATERIAL_EMPTY_SHADER",
                            Some(si),
                            format!("{ctx} has an empty shader name"),
                        );
                    } else {
                        check_name_len(&mut issues, &m.shader_raw, si, &format!("{ctx} shader name"));
                    }
                    for (label, raw) in [
                        ("diffuse_a", &m.diffuse_a_raw),
                        ("diffuse_b", &m.diffuse_b_raw),
                        ("bump", &m.bump_raw),
                        ("environ", &m.environ_raw),
                        ("specular", &m.specular_raw),
                    ] {
                        if raw.is_empty() {
                            let extra = if label == "specular" {
                                " (OpenBRF's LoadStringMaybe rewinds 4 bytes on length 0 and desynchronises)"
                            } else {
                                ""
                            };
                            push_issue(
                                &mut issues,
                                Severity::Error,
                                "E_MATERIAL_EMPTY_SLOT",
                                Some(si),
                                format!(
                                    "{ctx} has an empty {label} slot; write `none` instead{extra}"
                                ),
                            );
                        } else {
                            check_name_len(
                                &mut issues,
                                raw,
                                si,
                                &format!("{ctx} {label} slot"),
                            );
                        }
                    }
                    let mut non_finite = 0usize;
                    if bits_are_non_finite(m.coeff_bits) {
                        non_finite += 1;
                    }
                    non_finite += m
                        .spec_rgb_bits
                        .iter()
                        .filter(|&&b| bits_are_non_finite(b))
                        .count();
                    if non_finite > 0 {
                        push_issue(
                            &mut issues,
                            Severity::Warning,
                            "W_NON_FINITE_FLOAT",
                            Some(si),
                            format!(
                                "{ctx} contains {non_finite} non-finite specular float(s) (NaN/Inf); raw bits preserved"
                            ),
                        );
                    }
                }
            }
            crate::brf_lossless::SectionBody::Mesh(entries) => {
                for (mi, m) in entries.iter().enumerate() {
                    validate_mesh(&mut issues, si, mi, m, rfver_seen);
                }
            }
            crate::brf_lossless::SectionBody::Skeleton(entries) => {
                for (i, s) in entries.iter().enumerate() {
                    validate_skeleton(&mut issues, si, i, s);
                }
            }
            crate::brf_lossless::SectionBody::SkeletonAnim(entries) => {
                for (i, a) in entries.iter().enumerate() {
                    validate_animation(&mut issues, si, i, a, &doc_skeleton_bone_counts);
                }
            }
            crate::brf_lossless::SectionBody::Body(entries) => {
                for (i, b) in entries.iter().enumerate() {
                    validate_body(&mut issues, si, i, b);
                }
            }
            crate::brf_lossless::SectionBody::End => {
                if si != last_idx {
                    push_issue(
                        &mut issues,
                        Severity::Error,
                        "E_END_NOT_LAST",
                        Some(si),
                        format!("`end` section at index {si} is not last"),
                    );
                }
            }
        }
    }

    if !matches!(
        doc.sections.last().map(|s| &s.body),
        Some(crate::brf_lossless::SectionBody::End)
    ) {
        issues.push(Issue::error(
            "E_END_MISSING",
            None,
            "document does not end with an `end` section",
        ));
    }

    check_duplicate_names(&mut issues, doc);
    issues
}

fn validate_mesh(
    issues: &mut Vec<Issue>,
    si: usize,
    mi: usize,
    m: &MeshEntry,
    rfver_state: Option<u32>,
) {
    let label = format!("mesh `{}`[{mi}]", decode_name(&m.name_raw));
    check_name_len(issues, &m.name_raw, si, &format!("{label} name"));
    check_name_encoding_info(issues, &m.name_raw, si, &label);
    check_name_len(
        issues,
        &m.material_raw,
        si,
        &format!("{label} material name"),
    );

    if !mesh_flags_have_standard_base(m.flags) {
        push_issue(
            issues,
            Severity::Warning,
            "W_MESH_FLAGS",
            Some(si),
            format!(
                "{label} flags 0x{:08X} have base 0x{:08X} after clearing the layout bits (standard is 0 or 1); kept raw",
                m.flags,
                mesh_flag_base(m.flags)
            ),
        );
    }

    let expected = expected_layout(rfver_state, m.flags, &label);
    let layout = match expected {
        Ok(layout) => Some(layout),
        Err(err) => {
            push_issue(issues, Severity::Error, "E_MESH_LAYOUT", Some(si), err);
            None
        }
    };
    if let Some(expected_layout) = layout {
        if let Some((vi, v)) = m
            .vertices
            .iter()
            .enumerate()
            .find(|(_, v)| v.payload.layout() != expected_layout)
        {
            push_issue(
                issues,
                Severity::Error,
                "E_VERTEX_LAYOUT",
                Some(si),
                format!(
                    "{label} flags/rfver select {} vertex layout but vertex {vi} stores {} records",
                    layout_label(expected_layout),
                    v.layout_name()
                ),
            );
        }
        if rfver_state == Some(1)
            && m.flags & MESH_FLAG_WARBAND_FORMAT == 0
            && expected_layout == VertexLayout::Legacy
            && m.flags & MESH_FLAG_HAS_TANGENT == 0
        {
            push_issue(
                issues,
                Severity::Warning,
                "W_MESH_OPENBRF_LAYOUT_HAZARD",
                Some(si),
                format!(
                    "{label} is in an rfver 1 file without Warband format bit 0x20000 and stores 1.011 (36-byte) vertex records; OpenBRF's reader would consume 28-byte records (R3)"
                ),
            );
        }
    }

    let mut non_finite = 0usize;
    let mut bad_pos_idx = 0usize;
    let mut first_bad_pos: Option<(usize, i32)> = None;
    for (vi, v) in m.vertices.iter().enumerate() {
        if v.pos_idx < 0 || v.pos_idx as usize >= m.positions.len() {
            bad_pos_idx += 1;
            if first_bad_pos.is_none() {
                first_bad_pos = Some((vi, v.pos_idx));
            }
        }
        non_finite += vertex_non_finite_count(v);
    }
    if bad_pos_idx > 0 {
        let (vi, idx) = first_bad_pos.unwrap_or((0, 0));
        push_issue(
            issues,
            Severity::Error,
            "E_VERTEX_POS_IDX",
            Some(si),
            format!(
                "{label} has {bad_pos_idx} vertex pos_idx value(s) out of range ({} positions); first at vertex {vi}: {idx}",
                m.positions.len()
            ),
        );
    }
    if let Some((ti, corner, idx)) = m.first_invalid_triangle_index() {
        push_issue(
            issues,
            Severity::Error,
            "E_TRIANGLE_INDEX",
            Some(si),
            format!(
                "{label} triangle {ti} corner {corner} vertex index {idx} out of range ({} vertices)",
                m.vertices.len()
            ),
        );
    }

    // Extra vertex frames (morph targets).
    non_finite += count_non_finite_list(&m.positions);
    let mut frame_pos_mismatch = 0usize;
    let mut frame_nrm_mismatch = 0usize;
    let mut time_non_monotonic = 0usize;
    let mut time_negative = 0usize;
    let mut prev_time: Option<i32> = None;
    for frame in &m.extra_frames {
        if frame.positions.len() != m.positions.len() {
            frame_pos_mismatch += 1;
        }
        if frame.normals.len() != m.vertices.len() {
            frame_nrm_mismatch += 1;
        }
        if frame.time < 0 {
            time_negative += 1;
        }
        if let Some(prev) = prev_time {
            if frame.time < prev {
                time_non_monotonic += 1;
            }
        }
        prev_time = Some(frame.time);
        non_finite += count_non_finite_list(&frame.positions);
        non_finite += count_non_finite_list(&frame.normals);
    }
    if frame_pos_mismatch > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_EXTRA_FRAME_POS_COUNT",
            Some(si),
            format!(
                "{label} has {frame_pos_mismatch} extra frame(s) whose position count differs from the base position count {}",
                m.positions.len()
            ),
        );
    }
    if frame_nrm_mismatch > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_EXTRA_FRAME_NRM_COUNT",
            Some(si),
            format!(
                "{label} has {frame_nrm_mismatch} extra frame(s) whose normal count differs from the base vertex count {}",
                m.vertices.len()
            ),
        );
    }
    if time_negative > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_EXTRA_FRAME_TIME_NEGATIVE",
            Some(si),
            format!("{label} has {time_negative} extra frame(s) with a negative time"),
        );
    }
    if time_non_monotonic > 0 {
        push_issue(
            issues,
            Severity::Info,
            "I_EXTRA_FRAME_TIME_ORDER",
            Some(si),
            format!(
                "{label} has {time_non_monotonic} extra frame(s) whose time is smaller than the previous frame (times are kept raw)"
            ),
        );
    }

    // Skinning groups (bone influences).
    let vtx_count = m.vertices.len();
    let mut group_duplicates = 0usize;
    let mut group_unsorted = 0usize;
    let mut first_duplicate_bone: Option<u32> = None;
    let mut first_unsorted: Option<(u32, u32)> = None;
    let mut prev_bone: Option<u32> = None;
    let mut invalid_vertex_refs = 0usize;
    let mut first_invalid_ref: Option<(usize, usize, i32)> = None;
    let mut weight_out_of_range = 0usize;
    let mut non_finite_weights = 0usize;
    let mut influence_counts: Vec<u8> = vec![0; vtx_count];
    let mut weight_sums: Vec<f64> = vec![0.0; vtx_count];
    let mut weight_sum_valid: Vec<bool> = vec![true; vtx_count];
    for (gi, group) in m.bone_groups.iter().enumerate() {
        if let Some(prev) = prev_bone {
            if group.bone_id == prev {
                group_duplicates += 1;
                if first_duplicate_bone.is_none() {
                    first_duplicate_bone = Some(group.bone_id);
                }
            } else if group.bone_id < prev {
                group_unsorted += 1;
                if first_unsorted.is_none() {
                    first_unsorted = Some((prev, group.bone_id));
                }
            }
        }
        prev_bone = Some(group.bone_id);
        for (ei, inf) in group.entries.iter().enumerate() {
            if inf.vertex_idx < 0 || inf.vertex_idx as usize >= vtx_count {
                invalid_vertex_refs += 1;
                if first_invalid_ref.is_none() {
                    first_invalid_ref = Some((gi, ei, inf.vertex_idx));
                }
                continue;
            }
            let vi = inf.vertex_idx as usize;
            influence_counts[vi] = influence_counts[vi].saturating_add(1);
            let w = f32::from_bits(inf.weight_bits);
            if !w.is_finite() {
                non_finite_weights += 1;
                weight_sum_valid[vi] = false;
            } else {
                if w < 0.0 || w > 1.0 {
                    weight_out_of_range += 1;
                }
                weight_sums[vi] += w as f64;
            }
        }
    }
    if group_duplicates > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_SKIN_BONE_GROUP_DUPLICATE",
            Some(si),
            format!(
                "{label} has {group_duplicates} duplicate bone_id group(s) (e.g. bone_id {} repeated); each bone_id should appear once",
                first_duplicate_bone.unwrap_or(0)
            ),
        );
    }
    if group_unsorted > 0 {
        let (prev, cur) = first_unsorted.unwrap_or((0, 0));
        push_issue(
            issues,
            Severity::Warning,
            "W_SKIN_BONE_GROUP_ORDER",
            Some(si),
            format!(
                "{label} has {group_unsorted} bone group(s) out of ascending bone_id order (e.g. bone_id {prev} followed by {cur}); kept raw"
            ),
        );
    }
    if invalid_vertex_refs > 0 {
        let (gi, ei, idx) = first_invalid_ref.unwrap_or((0, 0, 0));
        push_issue(
            issues,
            Severity::Error,
            "E_SKIN_VERTEX_INDEX",
            Some(si),
            format!(
                "{label} has {invalid_vertex_refs} bone influence vertex_idx value(s) out of range ({vtx_count} vertices); first at group {gi} entry {ei}: {idx}"
            ),
        );
    }
    if weight_out_of_range > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_SKIN_WEIGHT_RANGE",
            Some(si),
            format!(
                "{label} has {weight_out_of_range} skin weight(s) outside [0, 1]; kept raw (negative and >1 weights exist in mods)"
            ),
        );
    }
    let too_many = influence_counts
        .iter()
        .filter(|&&c| c as usize > MAX_INFLUENCES_PER_VERTEX)
        .count();
    if too_many > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_SKIN_TOO_MANY_INFLUENCES",
            Some(si),
            format!(
                "{label} has {too_many} vertex/vertices with more than {MAX_INFLUENCES_PER_VERTEX} bone influences"
            ),
        );
    }
    let mut bad_sum = 0usize;
    let mut first_bad_sum: Option<(usize, f64)> = None;
    for vi in 0..vtx_count {
        if influence_counts[vi] > 0
            && weight_sum_valid[vi]
            && (weight_sums[vi] - 1.0).abs() > SKIN_WEIGHT_SUM_TOLERANCE
        {
            bad_sum += 1;
            if first_bad_sum.is_none() {
                first_bad_sum = Some((vi, weight_sums[vi]));
            }
        }
    }
    if bad_sum > 0 {
        let (vi, sum) = first_bad_sum.unwrap_or((0, 0.0));
        push_issue(
            issues,
            Severity::Warning,
            "W_SKIN_WEIGHT_SUM",
            Some(si),
            format!(
                "{label} has {bad_sum} weighted vertex/vertices whose weights deviate from 1 by more than {SKIN_WEIGHT_SUM_TOLERANCE} (e.g. vertex {vi} sums to {sum:.4}); kept raw"
            ),
        );
    }
    non_finite += non_finite_weights;

    if non_finite > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_NON_FINITE_FLOAT",
            Some(si),
            format!("{label} contains {non_finite} non-finite float bit pattern(s) (NaN/Inf); raw bits preserved"),
        );
    }
}

fn validate_skeleton(issues: &mut Vec<Issue>, si: usize, i: usize, s: &SkeletonEntry) {
    let label = format!("skeleton `{}`[{i}]", decode_name(&s.name_raw));
    check_name_len(issues, &s.name_raw, si, &format!("{label} name"));
    check_name_encoding_info(issues, &s.name_raw, si, &label);
    let n = s.bones.len();
    let mut roots = 0usize;
    let mut bad_parents = 0usize;
    let mut bad_names = 0usize;
    let mut non_finite = 0usize;
    for b in &s.bones {
        if b.parent == -1 {
            roots += 1;
        } else if b.parent < -1 || b.parent as usize >= n {
            bad_parents += 1;
        }
        if b.name_raw.is_empty() || b.name_raw.len() > MAX_BONE_NAME {
            bad_names += 1;
        }
        non_finite += count_non_finite_vec3(b.axis_x);
        non_finite += count_non_finite_vec3(b.axis_z);
        non_finite += count_non_finite_vec3(b.axis_y);
        non_finite += count_non_finite_vec3(b.translation);
    }
    if bad_names > 0 {
        push_issue(
            issues,
            Severity::Error,
            "E_BONE_NAME_LEN",
            Some(si),
            format!(
                "{label} has {bad_names} bone name(s) outside 1..={MAX_BONE_NAME} bytes; OpenBRF's LoadStringMaybe would take its legacy anonymous-bone branch"
            ),
        );
    }
    if bad_parents > 0 {
        push_issue(
            issues,
            Severity::Error,
            "E_SKELETON_PARENT_RANGE",
            Some(si),
            format!(
                "{label} has {bad_parents} bone parent index(es) outside -1..{n}"
            ),
        );
    }
    if n > 0 && roots == 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_SKELETON_NO_ROOT",
            Some(si),
            format!("{label} with {n} bone(s) has no root bone (parent == -1)"),
        );
    }
    if roots > 1 {
        push_issue(
            issues,
            Severity::Warning,
            "W_SKELETON_MULTI_ROOT",
            Some(si),
            format!("{label} has {roots} root bones; measured skeletons have exactly one"),
        );
    }
    if s.has_cycle() {
        push_issue(
            issues,
            Severity::Error,
            "E_SKELETON_CYCLE",
            Some(si),
            format!("{label} bone parent links contain a cycle"),
        );
    }
    if non_finite > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_NON_FINITE_FLOAT",
            Some(si),
            format!(
                "{label} contains {non_finite} non-finite float bit pattern(s) in bone axes/positions; raw bits preserved"
            ),
        );
    }
    // Duplicate bone names within one skeleton (analytics only).
    let mut counts: BTreeMap<&[u8], usize> = BTreeMap::new();
    for b in &s.bones {
        *counts.entry(b.name_raw.as_slice()).or_insert(0) += 1;
    }
    let dups: Vec<(String, usize)> = counts
        .into_iter()
        .filter(|(_, c)| *c > 1)
        .map(|(name, c)| (decode_name(name), c))
        .collect();
    if !dups.is_empty() {
        let list: Vec<String> = dups
            .iter()
            .take(4)
            .map(|(name, c)| format!("`{name}` x{c}"))
            .collect();
        push_issue(
            issues,
            Severity::Info,
            "I_BONE_DUPLICATE_NAME",
            Some(si),
            format!(
                "{label} has {} duplicated bone name(s): {}{}",
                dups.len(),
                list.join(", "),
                if dups.len() > 4 { ", ..." } else { "" }
            ),
        );
    }
}

fn validate_animation(
    issues: &mut Vec<Issue>,
    si: usize,
    i: usize,
    a: &AnimationEntry,
    doc_skeleton_bone_counts: &[usize],
) {
    let label = format!("skeleton_anim `{}`[{i}]", decode_name(&a.name_raw));
    check_name_len(issues, &a.name_raw, si, &format!("{label} name"));
    check_name_encoding_info(issues, &a.name_raw, si, &label);
    let mut non_finite = 0usize;
    let mut negative_frames = 0usize;
    let mut duplicate_frames = 0usize;
    for track in &a.bone_tracks {
        let mut seen: BTreeSet<i32> = BTreeSet::new();
        for key in track {
            if key.frame_index < 0 {
                negative_frames += 1;
            }
            if !seen.insert(key.frame_index) {
                duplicate_frames += 1;
            }
            non_finite += key
                .quaternion
                .iter()
                .filter(|&&b| bits_are_non_finite(b))
                .count();
        }
    }
    let mut root_seen: BTreeSet<i32> = BTreeSet::new();
    for key in &a.root_translation {
        if key.frame_index < 0 {
            negative_frames += 1;
        }
        if !root_seen.insert(key.frame_index) {
            duplicate_frames += 1;
        }
        non_finite += count_non_finite_vec3(key.translation);
    }
    if negative_frames > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_ANIM_NEGATIVE_FRAME",
            Some(si),
            format!("{label} has {negative_frames} negative key frame index/indices"),
        );
    }
    if duplicate_frames > 0 {
        push_issue(
            issues,
            Severity::Info,
            "I_ANIM_DUPLICATE_FRAME",
            Some(si),
            format!(
                "{label} has {duplicate_frames} repeated key frame index/indices within a track (kept raw; OpenBRF counts them separately)"
            ),
        );
    }
    if !doc_skeleton_bone_counts.is_empty()
        && !doc_skeleton_bone_counts.contains(&a.bone_tracks.len())
    {
        let mut counts = doc_skeleton_bone_counts.to_vec();
        counts.sort_unstable();
        counts.dedup();
        push_issue(
            issues,
            Severity::Warning,
            "W_ANIM_BONE_COUNT_MISMATCH",
            Some(si),
            format!(
                "{label} has {} bone track(s) but skeleton(s) in this document have bone counts {counts:?}",
                a.bone_tracks.len()
            ),
        );
    }
    if non_finite > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_NON_FINITE_FLOAT",
            Some(si),
            format!(
                "{label} contains {non_finite} non-finite float bit pattern(s) in keys; raw bits preserved"
            ),
        );
    }
}

struct BodyCheck {
    non_finite: usize,
    bad_indices: usize,
    bad_orientations: usize,
    nonzero_polygon_flags: usize,
    short_polygons: usize,
    depth_exceeded: bool,
}

fn check_body_part(part: &BodyPart, depth: usize, check: &mut BodyCheck) {
    if depth > MAX_BODY_DEPTH {
        check.depth_exceeded = true;
        return;
    }
    match part {
        BodyPart::Composite(children) => {
            for child in children {
                check_body_part(child, depth + 1, check);
            }
        }
        BodyPart::Sphere {
            radius_bits, center, ..
        } => {
            if bits_are_non_finite(*radius_bits) {
                check.non_finite += 1;
            }
            check.non_finite += count_non_finite_vec3(*center);
        }
        BodyPart::Capsule {
            radius_bits,
            end_a,
            end_b,
            ..
        } => {
            if bits_are_non_finite(*radius_bits) {
                check.non_finite += 1;
            }
            check.non_finite += count_non_finite_vec3(*end_a);
            check.non_finite += count_non_finite_vec3(*end_b);
        }
        BodyPart::Face { vertices, .. } => {
            check.non_finite += count_non_finite_list(vertices);
        }
        BodyPart::Manifold { vertices, polygons } => {
            check.non_finite += count_non_finite_list(vertices);
            for poly in polygons {
                if poly.orientation != -1 && poly.orientation != 1 {
                    check.bad_orientations += 1;
                }
                if poly.flags != 0 {
                    check.nonzero_polygon_flags += 1;
                }
                if poly.indices.len() < 3 {
                    check.short_polygons += 1;
                }
                for &idx in &poly.indices {
                    if idx < 0 || idx as usize >= vertices.len() {
                        check.bad_indices += 1;
                    }
                }
            }
        }
    }
}

fn validate_body(issues: &mut Vec<Issue>, si: usize, i: usize, b: &BodyEntry) {
    let label = format!("body `{}`[{i}]", decode_name(&b.name_raw));
    check_name_len(issues, &b.name_raw, si, &format!("{label} name"));
    check_name_encoding_info(issues, &b.name_raw, si, &label);
    let mut check = BodyCheck {
        non_finite: 0,
        bad_indices: 0,
        bad_orientations: 0,
        nonzero_polygon_flags: 0,
        short_polygons: 0,
        depth_exceeded: false,
    };
    check_body_part(&b.root, 0, &mut check);
    if check.depth_exceeded {
        push_issue(
            issues,
            Severity::Error,
            "E_BODY_DEPTH",
            Some(si),
            format!("{label} composite nesting is deeper than {MAX_BODY_DEPTH}"),
        );
    }
    if check.bad_indices > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_MANIFOLD_INDEX",
            Some(si),
            format!("{label} manifold polygon(s) reference {bad} vertex index/indices out of range", bad = check.bad_indices),
        );
    }
    if check.bad_orientations > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_MANIFOLD_ORIENTATION",
            Some(si),
            format!(
                "{label} has {} manifold polygon(s) whose orientation is neither -1 nor +1",
                check.bad_orientations
            ),
        );
    }
    if check.nonzero_polygon_flags > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_MANIFOLD_FLAGS",
            Some(si),
            format!(
                "{label} has {} manifold polygon(s) with non-zero flags (all 464,143 measured polygons are 0)",
                check.nonzero_polygon_flags
            ),
        );
    }
    if check.short_polygons > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_MANIFOLD_SHORT_POLYGON",
            Some(si),
            format!(
                "{label} has {} manifold polygon(s) with fewer than 3 indices",
                check.short_polygons
            ),
        );
    }
    if check.non_finite > 0 {
        push_issue(
            issues,
            Severity::Warning,
            "W_NON_FINITE_FLOAT",
            Some(si),
            format!(
                "{label} contains {} non-finite float bit pattern(s) in collision geometry; raw bits preserved",
                check.non_finite
            ),
        );
    }
}

fn check_duplicate_names(issues: &mut Vec<Issue>, doc: &BrfDoc) {
    let mut maps: BTreeMap<&'static str, BTreeMap<Vec<u8>, usize>> = BTreeMap::new();
    let mut note = |kind: &'static str, name: &[u8]| {
        *maps.entry(kind).or_default().entry(name.to_vec()).or_insert(0) += 1;
    };
    for sec in &doc.sections {
        match &sec.body {
            crate::brf_lossless::SectionBody::Texture(v) => {
                for e in v {
                    note("texture", &e.name_raw);
                }
            }
            crate::brf_lossless::SectionBody::Shader(v) => {
                for e in v {
                    note("shader", &e.name_raw);
                }
            }
            crate::brf_lossless::SectionBody::Material(v) => {
                for e in v {
                    note("material", &e.name_raw);
                }
            }
            crate::brf_lossless::SectionBody::Mesh(v) => {
                for e in v {
                    note("mesh", &e.name_raw);
                }
            }
            crate::brf_lossless::SectionBody::Skeleton(v) => {
                for e in v {
                    note("skeleton", &e.name_raw);
                }
            }
            crate::brf_lossless::SectionBody::SkeletonAnim(v) => {
                for e in v {
                    note("skeleton_anim", &e.name_raw);
                }
            }
            crate::brf_lossless::SectionBody::Body(v) => {
                for e in v {
                    note("body", &e.name_raw);
                }
            }
            _ => {}
        }
    }
    for (kind, map) in maps {
        for (name, count) in map {
            if count > 1 {
                push_issue(
                    issues,
                    Severity::Warning,
                    "W_DUPLICATE_RECORD_NAME",
                    None,
                    format!(
                        "duplicate {kind} name `{}` appears {count} times; name lookups return the first entry",
                        decode_name(&name)
                    ),
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Reference resolution (local + sibling BRFs)
// ---------------------------------------------------------------------------

/// Union of record names from one or more sibling BRF documents. The format
/// links records by name (not index), and a module may spread materials,
/// textures, skeletons and meshes over separate `.brf` files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameIndex {
    pub textures: BTreeSet<Vec<u8>>,
    pub shaders: BTreeSet<Vec<u8>>,
    pub materials: BTreeSet<Vec<u8>>,
    pub meshes: BTreeSet<Vec<u8>>,
    /// Skeleton name -> bone count (first record wins on duplicate names).
    pub skeletons: BTreeMap<Vec<u8>, usize>,
    pub animations: BTreeSet<Vec<u8>>,
    pub bodies: BTreeSet<Vec<u8>>,
}

impl NameIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_doc(&mut self, doc: &BrfDoc) {
        for sec in &doc.sections {
            match &sec.body {
                crate::brf_lossless::SectionBody::Texture(v) => {
                    for e in v {
                        self.textures.insert(e.name_raw.clone());
                    }
                }
                crate::brf_lossless::SectionBody::Shader(v) => {
                    for e in v {
                        self.shaders.insert(e.name_raw.clone());
                    }
                }
                crate::brf_lossless::SectionBody::Material(v) => {
                    for e in v {
                        self.materials.insert(e.name_raw.clone());
                    }
                }
                crate::brf_lossless::SectionBody::Mesh(v) => {
                    for e in v {
                        self.meshes.insert(e.name_raw.clone());
                    }
                }
                crate::brf_lossless::SectionBody::Skeleton(v) => {
                    for e in v {
                        self.skeletons
                            .entry(e.name_raw.clone())
                            .or_insert(e.bones.len());
                    }
                }
                crate::brf_lossless::SectionBody::SkeletonAnim(v) => {
                    for e in v {
                        self.animations.insert(e.name_raw.clone());
                    }
                }
                crate::brf_lossless::SectionBody::Body(v) => {
                    for e in v {
                        self.bodies.insert(e.name_raw.clone());
                    }
                }
                _ => {}
            }
        }
    }

    pub fn from_doc(doc: &BrfDoc) -> Self {
        let mut index = Self::new();
        index.add_doc(doc);
        index
    }

    pub fn from_docs<'a>(docs: impl IntoIterator<Item = &'a BrfDoc>) -> Self {
        let mut index = Self::new();
        for doc in docs {
            index.add_doc(doc);
        }
        index
    }

    /// Sorted unique bone counts of every skeleton in the index.
    pub fn skeleton_bone_counts(&self) -> Vec<usize> {
        let mut counts: Vec<usize> = self.skeletons.values().copied().collect();
        counts.sort_unstable();
        counts.dedup();
        counts
    }

    pub fn max_skeleton_bones(&self) -> Option<usize> {
        self.skeletons.values().copied().max()
    }
}

/// Check every name-based reference of `doc` against `index`. Usually the
/// index is built with `NameIndex::from_doc` for local resolution or with
/// `NameIndex::from_docs([doc, sibling, ...])` for module-wide resolution.
pub fn check_references(doc: &BrfDoc, index: &NameIndex) -> Vec<Issue> {
    let mut issues = Vec::new();
    let max_bones = index.max_skeleton_bones();
    let bone_counts = index.skeleton_bone_counts();
    for (si, sec) in doc.sections.iter().enumerate() {
        match &sec.body {
            crate::brf_lossless::SectionBody::Mesh(meshes) => {
                for (mi, m) in meshes.iter().enumerate() {
                    let label = format!("mesh `{}`[{mi}]", decode_name(&m.name_raw));
                    if m.material_raw.is_empty() {
                        push_issue(
                            &mut issues,
                            Severity::Warning,
                            "W_MESH_EMPTY_MATERIAL",
                            Some(si),
                            format!("{label} has an empty material reference"),
                        );
                    } else if !index.materials.contains(&m.material_raw) {
                        push_issue(
                            &mut issues,
                            Severity::Warning,
                            "W_MISSING_MATERIAL",
                            Some(si),
                            format!(
                                "{label} references material `{}` which is not in the index ({} materials)",
                                decode_name(&m.material_raw),
                                index.materials.len()
                            ),
                        );
                    }
                    if let Some(max_bones) = max_bones {
                        if let Some(group) = m
                            .bone_groups
                            .iter()
                            .find(|g| g.bone_id as usize >= max_bones)
                        {
                            push_issue(
                                &mut issues,
                                Severity::Warning,
                                "W_SKIN_BONE_ID_UNRESOLVED",
                                Some(si),
                                format!(
                                    "{label} bone group id {} exceeds every skeleton in the index (largest skeleton has {max_bones} bones: {:?})",
                                    group.bone_id, bone_counts
                                ),
                            );
                        }
                    }
                }
            }
            crate::brf_lossless::SectionBody::Material(mats) => {
                for (mi, m) in mats.iter().enumerate() {
                    let label = format!("material `{}`[{mi}]", decode_name(&m.name_raw));
                    if m.shader_raw.is_empty() {
                        push_issue(
                            &mut issues,
                            Severity::Warning,
                            "W_REF_EMPTY_SHADER",
                            Some(si),
                            format!("{label} has an empty shader reference"),
                        );
                    } else if !index.shaders.contains(&m.shader_raw) {
                        push_issue(
                            &mut issues,
                            Severity::Warning,
                            "W_MISSING_SHADER",
                            Some(si),
                            format!(
                                "{label} references shader `{}` which is not in the index ({} shaders)",
                                decode_name(&m.shader_raw),
                                index.shaders.len()
                            ),
                        );
                    }
                    let slots: [(&str, &[u8]); 5] = [
                        ("diffuse_a", &m.diffuse_a_raw),
                        ("diffuse_b", &m.diffuse_b_raw),
                        ("bump", &m.bump_raw),
                        ("environ", &m.environ_raw),
                        ("specular", &m.specular_raw),
                    ];
                    for (slot, raw) in slots {
                        if raw.is_empty() {
                            push_issue(
                                &mut issues,
                                Severity::Warning,
                                "W_REF_EMPTY_TEXTURE_SLOT",
                                Some(si),
                                format!("{label} has an empty {slot} texture slot (expected `none`)"),
                            );
                        } else if raw != b"none" && !index.textures.contains(raw) {
                            push_issue(
                                &mut issues,
                                Severity::Warning,
                                "W_MISSING_TEXTURE",
                                Some(si),
                                format!(
                                    "{label} {slot} references texture `{}` which is not in the index ({} textures)",
                                    decode_name(raw),
                                    index.textures.len()
                                ),
                            );
                        }
                    }
                }
            }
            crate::brf_lossless::SectionBody::SkeletonAnim(anims) => {
                for (ai, a) in anims.iter().enumerate() {
                    if !bone_counts.is_empty() && !bone_counts.contains(&a.bone_tracks.len()) {
                        push_issue(
                            &mut issues,
                            Severity::Warning,
                            "W_ANIM_BONE_COUNT_MISMATCH",
                            Some(si),
                            format!(
                                "skeleton_anim `{}`[{ai}] has {} bone track(s); no skeleton in the index has that bone count {bone_counts:?}",
                                decode_name(&a.name_raw),
                                a.bone_tracks.len()
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    issues
}

/// Convenience: [`validate_doc`] plus [`check_references`] against `index`.
pub fn validate_all(doc: &BrfDoc, index: &NameIndex) -> Vec<Issue> {
    let mut issues = validate_doc(doc);
    issues.extend(check_references(doc, index));
    issues
}

// ---------------------------------------------------------------------------
// Editing helpers for the full model
// ---------------------------------------------------------------------------

/// Validate skinning groups against a mesh's vertex count using canonical
/// rules: strictly ascending unique `bone_id`, `0 <= vertex_idx < vtx_cnt`,
/// at most 4 influences per vertex (OpenBRF's in-memory limit). Weights are
/// raw bits and may be negative or >1 (real mods contain both).
pub fn validate_skinning_groups(
    groups: &[BoneGroup],
    vertex_count: usize,
    mesh_label: &str,
) -> Result<(), String> {
    let mut prev: Option<u32> = None;
    let mut counts: Vec<u8> = vec![0; vertex_count];
    for (gi, group) in groups.iter().enumerate() {
        if let Some(prev) = prev {
            if group.bone_id == prev {
                return Err(format!(
                    "mesh `{mesh_label}` has duplicate bone group for bone_id {prev} (group {gi}); each bone_id must appear once"
                ));
            }
            if group.bone_id < prev {
                return Err(format!(
                    "mesh `{mesh_label}` bone groups are not sorted ascending: group {gi} has bone_id {} after {prev}",
                    group.bone_id
                ));
            }
        }
        prev = Some(group.bone_id);
        for (ei, inf) in group.entries.iter().enumerate() {
            if inf.vertex_idx < 0 || inf.vertex_idx as usize >= vertex_count {
                return Err(format!(
                    "mesh `{mesh_label}` bone group {gi} entry {ei} vertex_idx {} out of range ({vertex_count} vertices)",
                    inf.vertex_idx
                ));
            }
            let slot = &mut counts[inf.vertex_idx as usize];
            *slot = slot.saturating_add(1);
            if *slot as usize > MAX_INFLUENCES_PER_VERTEX {
                return Err(format!(
                    "mesh `{mesh_label}` vertex {} has more than {MAX_INFLUENCES_PER_VERTEX} bone influences (OpenBRF keeps at most {MAX_INFLUENCES_PER_VERTEX})",
                    inf.vertex_idx
                ));
            }
        }
    }
    Ok(())
}

impl BrfDoc {
    /// Replace a mesh's material reference (raw bytes, validated name).
    pub fn set_mesh_material(&mut self, mesh: &[u8], material: &[u8]) -> Result<(), String> {
        check_new_raw_name(material, "mesh material name")?;
        let m = self
            .mesh_mut(mesh)
            .ok_or_else(|| format!("mesh `{}` not found", decode_name(mesh)))?;
        m.material_raw = material.to_vec();
        Ok(())
    }

    /// Append an extra vertex frame cloned from the base frame: base
    /// position list + each vertex's base normal (raw bits). Without an
    /// explicit time the canonical OpenBRF rule `last_time + 10` is used
    /// (base frame time 0, so the first extra frame gets 10) with overflow
    /// checked. Returns the frame's time.
    pub fn push_extra_frame_from_base(
        &mut self,
        mesh: &[u8],
        explicit_time: Option<i32>,
    ) -> Result<i32, String> {
        let m = self
            .mesh_mut(mesh)
            .ok_or_else(|| format!("mesh `{}` not found", decode_name(mesh)))?;
        let time = match explicit_time {
            Some(t) => t,
            None => {
                let last = m.extra_frames.last().map(|f| f.time).unwrap_or(0);
                last.checked_add(10).ok_or_else(|| {
                    format!(
                        "mesh `{}` extra-frame time {last} + 10 overflows i32",
                        decode_name(mesh)
                    )
                })?
            }
        };
        let positions = m.positions.clone();
        let normals = m.vertices.iter().map(|v| v.normal).collect();
        m.extra_frames.push(ExtraFrame {
            time,
            positions,
            normals,
        });
        Ok(time)
    }

    pub fn remove_extra_frame(&mut self, mesh: &[u8], index: usize) -> Result<ExtraFrame, String> {
        let m = self
            .mesh_mut(mesh)
            .ok_or_else(|| format!("mesh `{}` not found", decode_name(mesh)))?;
        if index >= m.extra_frames.len() {
            return Err(format!(
                "mesh `{}` has no extra frame {index} ({} frames)",
                decode_name(mesh),
                m.extra_frames.len()
            ));
        }
        Ok(m.extra_frames.remove(index))
    }

    /// Replace a mesh's skinning groups after [`validate_skinning_groups`].
    pub fn set_mesh_skinning(&mut self, mesh: &[u8], groups: Vec<BoneGroup>) -> Result<(), String> {
        let mesh_label = decode_name(mesh);
        let m = self
            .mesh_mut(mesh)
            .ok_or_else(|| format!("mesh `{mesh_label}` not found"))?;
        validate_skinning_groups(&groups, m.vertices.len(), &mesh_label)?;
        m.bone_groups = groups;
        Ok(())
    }

    /// Remove all skinning groups; returns how many groups were removed.
    pub fn clear_mesh_skinning(&mut self, mesh: &[u8]) -> Result<usize, String> {
        let m = self
            .mesh_mut(mesh)
            .ok_or_else(|| format!("mesh `{}` not found", decode_name(mesh)))?;
        let removed = m.bone_groups.len();
        m.bone_groups.clear();
        Ok(removed)
    }

    /// Re-parent one bone after checking the new parent is in range, is not
    /// the bone itself and does not introduce a cycle.
    pub fn set_bone_parent(
        &mut self,
        skeleton: &[u8],
        bone: usize,
        parent: i32,
    ) -> Result<(), String> {
        let s = self
            .skeleton_mut(skeleton)
            .ok_or_else(|| format!("skeleton `{}` not found", decode_name(skeleton)))?;
        let n = s.bones.len();
        if bone >= n {
            return Err(format!(
                "skeleton `{}` has no bone {bone} ({n} bones)",
                decode_name(skeleton)
            ));
        }
        if parent < -1 || (parent >= 0 && parent as usize >= n) {
            return Err(format!(
                "parent {parent} out of range -1..{n} for skeleton `{}`",
                decode_name(skeleton)
            ));
        }
        if parent == bone as i32 {
            return Err(format!(
                "skeleton `{}` bone {bone} cannot be its own parent",
                decode_name(skeleton)
            ));
        }
        let mut cur = parent;
        let mut steps = 0usize;
        while cur != -1 {
            if cur == bone as i32 {
                return Err(format!(
                    "setting skeleton `{}` bone {bone} parent to {parent} would create a cycle",
                    decode_name(skeleton)
                ));
            }
            let p = s.bones[cur as usize].parent;
            if p < -1 || p as usize >= n {
                break;
            }
            cur = p;
            steps += 1;
            if steps > n {
                return Err(format!(
                    "skeleton `{}` parent chain already contains a cycle",
                    decode_name(skeleton)
                ));
            }
        }
        s.bones[bone].parent = parent;
        Ok(())
    }
}
