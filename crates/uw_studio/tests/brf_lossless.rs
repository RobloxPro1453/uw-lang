//! S21 acceptance tests: lossless BRF round-trip, editing operations and
//! atomic save. The native corpus sweep is `#[ignore]` (heavy) and scans the
//! `.brf` files of the installed game read-only; it is skipped cleanly when
//! no installation exists. `UW_BRF_DIR` overrides the scan roots (`;`-separated
//! list of directories, searched recursively).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use uw_studio::brf::parse_brf;
use uw_studio::brf_lossless::{
    parse_brf_lossless, save_atomic, write_brf, AnimationEntry, BodyEntry, BodyPart, Bone,
    BoneGroup, BoneInfluence, BrfDoc, ExtraFrame, KeyRot, KeyTrans, MaterialEntry, MaterialSlot,
    MeshEntry, Polygon, SectionBody, ShaderEntry, ShaderOption, SkeletonEntry, TextureEntry,
    Vertex, VertexPayload,
};

// ---------------------------------------------------------------------------
// Fixture writer (our own bytes, never a copied game file)
// ---------------------------------------------------------------------------

struct W(Vec<u8>);

impl W {
    fn new() -> Self {
        W(Vec::new())
    }
    fn tag(&mut self, bytes: &[u8]) {
        self.u32(bytes.len() as u32);
        self.0.extend_from_slice(bytes);
    }
    fn tag_str(&mut self, s: &str) {
        self.tag(s.as_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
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

const LATIN1_MESH_NAME: &[u8] = b"outer_terrain_pe\xE9iscola";

fn write_vertex_writer(w: &mut W, layout: &str, pos_idx: i32, hand: u8) {
    w.i32(pos_idx);
    w.u32(0xAA_BB_CC_DD);
    w.u32(0x7FC0_0001); // NaN payload normal x — raw bit preservation
    w.f32(0.0);
    w.f32(1.0);
    match layout {
        "legacy" => {
            w.f32(0.25);
            w.f32(0.5);
            w.f32(9.0);
            w.f32(8.0);
        }
        "uv" => {
            w.u32(0x8000_0000); // -0.0 raw
            w.f32(0.75);
        }
        "tangent" => {
            w.f32(1.0);
            w.f32(0.0);
            w.f32(0.0);
            w.0.push(hand);
            w.f32(0.25);
            w.u32(0x7F80_0000); // +inf raw
        }
        _ => unreachable!(),
    }
}

/// Comprehensive synthetic BRF: non-canonical section order, duplicate
/// `mesh` and `material` sections, raw Latin-1 name, tangent/UV layouts,
/// skinning weights negative/>1, large extra-frame time, all four body part
/// kinds, b=1936, requirements!=0, handedness=255, sparse frame index 100000.
fn sample_brf() -> Vec<u8> {
    let mut w = W::new();

    // 1. rfver (with the real trailing-space tag)
    w.tag_str("rfver ");
    w.u32(1);

    // 2. mesh section #1 (Warband tangent layout, flags 0x30000)
    w.tag_str("mesh");
    w.u32(1);
    w.tag(LATIN1_MESH_NAME);
    w.u32(0x0003_0001);
    w.tag_str("mat_alpha");
    w.u32(3);
    w.vec3([0.0, 0.0, 0.0]);
    w.vec3([1.0, 0.0, 0.0]);
    w.vec3([0.0, 1.0, 0.0]);
    // skinning: one bone group with a negative and a >1 weight
    w.u32(1);
    w.u32(3); // bone id
    w.u32(2); // entries
    w.i32(0);
    w.f32(-0.5);
    w.i32(1);
    w.f32(1.25);
    // extra frames: 1 frame, huge non-monotonic time, pos/nrm counts = base
    w.u32(1);
    w.i32(286_635_888);
    w.u32(3);
    for i in 0..3 {
        w.vec3([i as f32, 0.5, -1.0]);
    }
    w.u32(3);
    for i in 0..3 {
        w.vec3([0.0, 1.0, i as f32]);
    }
    w.u32(3); // vertices
    write_vertex_writer(&mut w, "tangent", 0, 0);
    write_vertex_writer(&mut w, "tangent", 1, 255);
    write_vertex_writer(&mut w, "tangent", 2, 7);
    w.i32(1); // triangles
    w.i32(0);
    w.i32(1);
    w.i32(2);

    // 3. material section #1
    w.tag_str("material");
    w.u32(1);
    w.tag_str("mat_alpha");
    w.u32(0x0000_0020);
    w.tag_str("shader_std");
    w.tag_str("tex_a");
    w.tag_str("none");
    w.tag_str("none");
    w.tag_str("none");
    w.tag_str("none");
    w.u32(0x3F80_0000); // coeff 1.0
    w.u32(0x3E80_0000); // 0.25
    w.u32(0x3F00_0000); // 0.5
    w.u32(0x8000_0000); // -0.0 raw

    // 4. texture section (Latin-1 name kept raw too)
    w.tag_str("texture");
    w.u32(2);
    w.tag_str("tex_a");
    w.u32(0);
    w.tag(b"tex_\xE9");
    w.u32(0x0A50_0001);

    // 5. shader section
    w.tag_str("shader");
    w.u32(1);
    w.tag_str("shader_std");
    w.u32(0x2000_0080);
    w.u32(7); // requirements != 0
    w.tag_str("techA");
    w.u32(1); // alternates
    w.tag_str("alt_shader");
    w.u32(2); // options
    w.i32(3);
    w.u32(1);
    w.u32(2);
    w.u32(0);
    w.i32(-9);
    w.u32(4);
    w.u32(5);
    w.u32(6);

    // 6. mesh section #2 (Warband UV layout flags 0x20001)
    w.tag_str("mesh");
    w.u32(1);
    w.tag_str("wb_uv_mesh");
    w.u32(0x0002_0001);
    w.tag_str("mat_alpha");
    w.u32(1);
    w.vec3([4.0, 5.0, 6.0]);
    w.u32(0); // bone groups
    w.u32(0); // extra frames
    w.u32(1);
    write_vertex_writer(&mut w, "uv", 0, 0);
    w.i32(0); // triangles

    // 7. body section: composite + all part kinds
    w.tag_str("body");
    w.u32(2);
    w.tag_str("bo_complex");
    w.tag_str("composite");
    w.u32(4);
    w.tag_str("sphere");
    w.f32(1.5);
    w.vec3([0.0, 0.0, 0.0]);
    w.u32(0x0000_0002);
    w.tag_str("capsule");
    w.f32(0.75);
    w.vec3([0.0, 0.0, 0.0]);
    w.vec3([0.0, 2.0, 0.0]);
    w.u32(0x0001_0000);
    w.tag_str("face");
    w.u32(3);
    w.vec3([0.0, 0.0, 0.0]);
    w.vec3([2.0, 0.0, 0.0]);
    w.vec3([0.0, 3.0, 0.0]);
    w.u32(0x0000_0004);
    w.tag_str("manifold");
    w.u32(4);
    for i in 0..4 {
        w.vec3([i as f32, 0.0, 1.0]);
    }
    w.u32(2); // polygons: ori -1 and +1, flags 0 and 7
    w.i32(-1);
    w.u32(0);
    w.u32(3);
    w.i32(0);
    w.i32(1);
    w.i32(2);
    w.i32(1);
    w.u32(7);
    w.u32(4);
    w.i32(0);
    w.i32(1);
    w.i32(2);
    w.i32(3);
    // second body: sphere
    w.tag(b"bo_\xE9sphere");
    w.tag_str("sphere");
    w.f32(2.0);
    w.vec3([1.0, 2.0, 3.0]);
    w.u32(0x0000_0001);

    // 8. skeleton: modern bones, b = 0 and 1936
    w.tag_str("skeleton");
    w.u32(1);
    w.tag_str("skel_alpha");
    w.u32(2);
    w.i32(-1);
    w.tag_str("root");
    w.i32(0);
    for k in 0..9 {
        w.f32(if k % 4 == 0 { 1.0 } else { 0.0 });
    }
    w.vec3([0.0, 0.0, 0.0]);
    w.i32(0);
    w.tag_str("upperarm.L");
    w.i32(1936);
    for k in 0..9 {
        w.f32(k as f32);
    }
    w.vec3([1.0, 2.0, 3.0]);

    // 9. skeleton_anim: sparse frame index 100000, quaternion raw words
    w.tag_str("skeleton_anim");
    w.u32(1);
    w.tag_str("anim_walk");
    w.u32(2);
    w.u32(2); // bone 0 keys
    w.i32(0);
    w.u32(0x3F80_0000);
    w.u32(0);
    w.u32(0);
    w.u32(0);
    w.i32(100_000);
    w.u32(0x7FC0_0002);
    w.u32(0x8000_0000);
    w.u32(0);
    w.u32(0x3F35_04F3);
    w.u32(0); // bone 1 keys
    w.u32(2); // root keys
    w.i32(5);
    w.vec3([0.0, 0.0, 0.1]);
    w.i32(100_000);
    w.vec3([1.0, 2.0, 3.0]);

    // 10. material section #2 (duplicate section tag kept separate)
    w.tag_str("material");
    w.u32(1);
    w.tag_str("mat_beta");
    w.u32(0);
    w.tag_str("shader_std");
    w.tag_str("none");
    w.tag_str("none");
    w.tag_str("none");
    w.tag_str("none");
    w.tag_str("none");
    w.u32(0);
    w.u32(0);
    w.u32(0);
    w.u32(0);

    w.tag_str("end");
    w.done()
}

fn slot_count(doc: &BrfDoc) -> usize {
    doc.sections
        .iter()
        .map(|s| match &s.body {
            SectionBody::Texture(v) => v.len(),
            SectionBody::Shader(v) => v.len(),
            SectionBody::Material(v) => v.len(),
            SectionBody::Mesh(v) => v.len(),
            SectionBody::Skeleton(v) => v.len(),
            SectionBody::SkeletonAnim(v) => v.len(),
            SectionBody::Body(v) => v.len(),
            _ => 0,
        })
        .sum()
}

fn roundtrip_eq(doc: &BrfDoc) -> Vec<u8> {
    let bytes = write_brf(doc).expect("write_brf must succeed");
    let reparsed = parse_brf_lossless(&bytes).expect("serialized BRF must reparse");
    assert_eq!(&reparsed, doc, "parse(write(doc)) must equal doc");
    assert_eq!(write_brf(&reparsed).unwrap(), bytes);
    bytes
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn sample_roundtrip_is_byte_identical_and_preserves_raw_values() {
    let bytes = sample_brf();
    let doc = parse_brf_lossless(&bytes).expect("sample must parse");
    let out = write_brf(&doc).expect("sample must write");
    assert_eq!(out.len(), bytes.len());
    assert_eq!(out, bytes, "read -> write must be byte-for-byte identical");

    // Section order, tags (including `rfver ` trailing space) and duplicate
    // section instances all survive.
    let tags: Vec<&[u8]> = doc.sections.iter().map(|s| s.tag_raw.as_slice()).collect();
    assert_eq!(
        tags,
        vec![
            &b"rfver "[..],
            b"mesh",
            b"material",
            b"texture",
            b"shader",
            b"mesh",
            b"body",
            b"skeleton",
            b"skeleton_anim",
            b"material",
            b"end",
        ]
    );

    // Raw Latin-1 names are not lossily decoded.
    let mesh = doc.mesh(LATIN1_MESH_NAME).expect("latin1 mesh name");
    assert_eq!(mesh.name_raw, LATIN1_MESH_NAME);
    assert_eq!(mesh.bone_groups.len(), 1);
    assert_eq!(mesh.bone_groups[0].bone_id, 3);
    assert_eq!(mesh.bone_groups[0].entries.len(), 2);
    assert_eq!(mesh.bone_groups[0].entries[0].vertex_idx, 0);
    assert_eq!(f32::from_bits(mesh.bone_groups[0].entries[0].weight_bits), -0.5);
    assert_eq!(f32::from_bits(mesh.bone_groups[0].entries[1].weight_bits), 1.25);
    assert_eq!(mesh.extra_frames.len(), 1);
    assert_eq!(mesh.extra_frames[0].time, 286_635_888);
    assert_eq!(mesh.extra_frames[0].positions.len(), 3);
    assert_eq!(mesh.extra_frames[0].normals.len(), 3);
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(mesh.vertices[0].normal[0], 0x7FC0_0001);
    assert!(matches!(
        mesh.vertices[1].payload,
        VertexPayload::Tangent {
            handedness: 255,
            ..
        }
    ));
    assert_eq!(mesh.triangles, vec![[0, 1, 2]]);

    let uv_mesh = doc.mesh(b"wb_uv_mesh").expect("uv mesh");
    assert_eq!(uv_mesh.flags, 0x0002_0001);
    assert!(matches!(uv_mesh.vertices[0].payload, VertexPayload::Uv { .. }));
    assert!(uv_mesh.triangles.is_empty());

    let mat = doc.material(b"mat_alpha").expect("mat_alpha");
    assert_eq!(mat.specular_raw, b"none");
    assert_eq!(mat.spec_rgb_bits, [0x3E80_0000, 0x3F00_0000, 0x8000_0000]);

    let shader = doc.shader(b"shader_std").expect("shader_std");
    assert_eq!(shader.requirements, 7);
    assert_eq!(shader.alternates_raw, vec![b"alt_shader".to_vec()]);
    assert_eq!(shader.options.len(), 2);
    assert_eq!(shader.options[1].map, -9);
    assert_eq!(shader.options[1].flags, 6);

    let tex = doc.texture(b"tex_\xE9").expect("latin1 texture");
    assert_eq!(tex.flags, 0x0A50_0001);

    let body = doc.body(b"bo_complex").expect("body");
    assert_eq!(doc.body(b"bo_\xE9sphere").is_some(), true);
    match &body.root {
        BodyPart::Composite(parts) => {
            assert_eq!(parts.len(), 4);
            assert!(matches!(parts[0], BodyPart::Sphere { flags: 2, .. }));
            assert!(matches!(parts[1], BodyPart::Capsule { flags: 0x10000, .. }));
            assert!(matches!(parts[2], BodyPart::Face { flags: 4, .. }));
            match &parts[3] {
                BodyPart::Manifold { polygons, .. } => {
                    assert_eq!(polygons.len(), 2);
                    assert_eq!(polygons[0].orientation, -1);
                    assert_eq!(polygons[1].orientation, 1);
                    assert_eq!(polygons[1].flags, 7);
                    assert_eq!(polygons[1].indices, vec![0, 1, 2, 3]);
                }
                other => panic!("expected manifold, got {other:?}"),
            }
        }
        other => panic!("expected composite, got {other:?}"),
    }

    let skel = doc.skeleton(b"skel_alpha").expect("skeleton");
    assert_eq!(skel.bones.len(), 2);
    assert_eq!(skel.bones[0].parent, -1);
    assert_eq!(skel.bones[1].flag_b, 1936);
    assert_eq!(skel.bones[1].name_raw, b"upperarm.L");

    let anim = doc.animation(b"anim_walk").expect("anim");
    assert_eq!(anim.bone_tracks.len(), 2);
    assert_eq!(anim.bone_tracks[0].len(), 2);
    assert_eq!(anim.bone_tracks[0][1].frame_index, 100_000);
    assert_eq!(anim.bone_tracks[0][1].quaternion[0], 0x7FC0_0002);
    assert!(anim.bone_tracks[1].is_empty());
    assert_eq!(anim.root_translation.len(), 2);
    assert_eq!(anim.root_translation[1].frame_index, 100_000);

    // The summary reader also accepts the serialized bytes.
    let summary = parse_brf(&out).expect("legacy summary reader must parse sample");
    assert_eq!(summary.meshes.len(), 2);
    assert!(summary.materials.iter().any(|m| m.name == "mat_alpha"));
}

#[test]
fn structural_errors_reject_without_lossy_document() {
    // Unknown section (e.g. WSE2 physics_material): offset + tag in the error.
    let mut w = W::new();
    w.tag_str("rfver ");
    w.u32(1);
    let at = w.0.len();
    w.tag_str("physics_material");
    w.u32(1);
    w.tag_str("default");
    w.f32(0.5);
    w.tag_str("end");
    let err = parse_brf_lossless(&w.done()).unwrap_err();
    assert!(err.contains("physics_material"), "{err}");
    assert!(err.contains(&format!("offset {at}")), "{err}");

    // Missing `end`.
    let mut no_end = sample_brf();
    no_end.truncate(no_end.len() - 7); // drop u32 len + "end"
    let err = parse_brf_lossless(&no_end).unwrap_err();
    assert!(err.contains("without an `end`"), "{err}");

    // Trailing bytes after `end`.
    let mut trailing = sample_brf();
    trailing.extend_from_slice(b"X");
    let err = parse_brf_lossless(&trailing).unwrap_err();
    assert!(err.contains("trailing"), "{err}");

    // Truncated file mid-section.
    let cut = &sample_brf()[..67];
    let err = parse_brf_lossless(cut).unwrap_err();
    assert!(err.contains("truncated"), "{err}");

    // Empty input.
    let err = parse_brf_lossless(&[]).unwrap_err();
    assert!(err.contains("empty"), "{err}");

    // Negative triangle count.
    let mut w = W::new();
    w.tag_str("rfver ");
    w.u32(1);
    w.tag_str("mesh");
    w.u32(1);
    w.tag_str("m");
    w.u32(0x30000);
    w.tag_str("mat");
    w.u32(0); // positions
    w.u32(0); // bone groups
    w.u32(0); // extra frames
    w.u32(0); // vertices
    let at = w.0.len();
    w.i32(-1);
    w.tag_str("end");
    let err = parse_brf_lossless(&w.done()).unwrap_err();
    assert!(err.contains("negative triangle count"), "{err}");
    assert!(err.contains(&format!("offset {at}")), "{err}");

    // Implausible count is rejected before allocation.
    let mut w = W::new();
    w.tag_str("mesh");
    w.u32(1);
    w.tag_str("huge");
    w.u32(0x20000);
    w.tag_str("mat");
    w.u32(u32::MAX);
    let err = parse_brf_lossless(&w.done()).unwrap_err();
    assert!(err.contains("truncated"), "{err}");

    // Out-of-range vertex pos_idx.
    let mut w = W::new();
    w.tag_str("rfver ");
    w.u32(1);
    w.tag_str("mesh");
    w.u32(1);
    w.tag_str("bad");
    w.u32(0x20000);
    w.tag_str("mat");
    w.u32(1);
    w.vec3([0.0, 0.0, 0.0]);
    w.u32(0);
    w.u32(0);
    w.u32(1);
    write_vertex_writer(&mut w, "uv", 7, 0);
    w.i32(0);
    w.tag_str("end");
    let err = parse_brf_lossless(&w.done()).unwrap_err();
    assert!(err.contains("pos_idx"), "{err}");
}

#[test]
fn empty_material_slots_arm_writer_and_repair_normalizes_to_none() {
    // Existing synthetic fixture has zero-length material slots.
    let mini_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../uw_emit/tests/brf_names_golden/mini.brf");
    let bytes = std::fs::read(&mini_path).expect("mini.brf fixture present");
    let mut doc = parse_brf_lossless(&bytes).expect("mini fixture parses losslessly");
    let err = write_brf(&doc).expect_err("zero-length specular must refuse to save");
    assert!(err.contains("empty") && err.contains("none"), "{err}");

    let changed = doc.fill_empty_material_slots_with_none();
    assert!(changed > 0);
    let out = write_brf(&doc).expect("repaired fixture writes");
    let reparsed = parse_brf_lossless(&out).expect("reparsed");
    assert_eq!(reparsed, doc);
    let summary = parse_brf(&out).expect("summary reader accepts repaired fixture");
    for mat in &summary.materials {
        for slot in [&mat.diffuse_a, &mat.diffuse_b, &mat.bump, &mat.environ, &mat.specular] {
            assert!(!slot.is_empty(), "material {} still has empty slot", mat.name);
        }
    }

    // Slot setter refuses empty values and accepts `none`.
    let mut sample = parse_brf_lossless(&sample_brf()).unwrap();
    let err = sample
        .set_material_slot(b"mat_alpha", MaterialSlot::Specular, b"")
        .unwrap_err();
    assert!(err.contains("none"), "{err}");
    sample
        .set_material_slot(b"mat_alpha", MaterialSlot::Specular, b"none")
        .unwrap();
    roundtrip_eq(&sample);
}

#[test]
fn editing_names_flags_materials_add_delete_copy() {
    let original = parse_brf_lossless(&sample_brf()).unwrap();
    let mut doc = original.clone();

    // Rename mesh (Latin-1 raw old name).
    doc.rename_mesh(LATIN1_MESH_NAME, b"renamed_mesh").unwrap();
    assert!(doc.mesh(LATIN1_MESH_NAME).is_none());
    assert!(doc.mesh(b"renamed_mesh").is_some());
    assert!(doc.rename_mesh(b"renamed_mesh", b"wb_uv_mesh").is_err());
    assert!(doc.rename_mesh(b"nope", b"x").is_err());

    // Rename material updates all mesh references.
    let updated = doc.rename_material(b"mat_alpha", b"mat_renamed").unwrap();
    assert_eq!(updated, 2);
    assert_eq!(doc.mesh(b"renamed_mesh").unwrap().material_raw, b"mat_renamed");
    assert_eq!(doc.mesh(b"wb_uv_mesh").unwrap().material_raw, b"mat_renamed");
    assert!(doc.material(b"mat_renamed").is_some());
    assert!(doc.rename_material(b"mat_renamed", b"mat_beta").is_err());

    // Rename texture updates material slot references.
    assert_eq!(doc.rename_texture(b"tex_a", b"tex_new").unwrap(), 1);
    assert_eq!(doc.material(b"mat_renamed").unwrap().diffuse_a_raw, b"tex_new");
    // Rename shader updates material shader references.
    assert_eq!(doc.rename_shader(b"shader_std", b"shader_new").unwrap(), 2);
    assert_eq!(doc.material(b"mat_renamed").unwrap().shader_raw, b"shader_new");
    assert_eq!(doc.material(b"mat_beta").unwrap().shader_raw, b"shader_new");

    // Flags: non-layout mesh bits can change; layout bits cannot silently.
    doc.set_mesh_flags(b"renamed_mesh", 0x0003_0001 | 0x0100_0000).unwrap();
    let err = doc.set_mesh_flags(b"renamed_mesh", 0x0002_0000).unwrap_err();
    assert!(err.contains("layout"), "{err}");
    assert_eq!(doc.mesh(b"renamed_mesh").unwrap().flags, 0x0103_0001);
    doc.set_material_flags(b"mat_renamed", 0x0000_0120).unwrap();
    doc.set_texture_flags(b"tex_new", 0x0000_0008).unwrap();
    doc.set_shader_flags(b"shader_new", 0x0000_0080).unwrap();

    // Material fields.
    doc.set_material_shader(b"mat_renamed", b"shader_new").unwrap();
    doc.set_material_slot(b"mat_renamed", MaterialSlot::DiffuseB, b"tex_b")
        .unwrap();
    doc.set_material_slot(b"mat_renamed", MaterialSlot::Environ, b"tex_env")
        .unwrap();
    doc.set_material_specular_values(b"mat_renamed", 12.5, [0.25, 0.5, 0.75])
        .unwrap();
    let m = doc.material(b"mat_renamed").unwrap();
    assert_eq!(m.flags, 0x120);
    assert_eq!(m.diffuse_b_raw, b"tex_b");
    assert_eq!(m.environ_raw, b"tex_env");
    assert_eq!(m.specular_rgb(), [0.25, 0.5, 0.75]);
    assert_eq!(m.coeff(), 12.5);

    // Everything survives write/parse and the summary reader.
    let out = roundtrip_eq(&doc);
    let summary = parse_brf(&out).unwrap();
    assert_eq!(summary.meshes.len(), 2);
    assert_eq!(summary.textures.len(), 2);
    assert_eq!(summary.shaders.len(), 1);
    assert_eq!(summary.materials.len(), 2);
    // Unchanged body/skeleton/anim sections stayed equal.
    assert_eq!(doc.body(b"bo_complex"), original.body(b"bo_complex"));
    assert_eq!(doc.skeleton(b"skel_alpha"), original.skeleton(b"skel_alpha"));
    assert_eq!(doc.animation(b"anim_walk"), original.animation(b"anim_walk"));
}

#[test]
fn canonical_new_document_add_remove_and_duplicate_all_record_types() {
    let mut doc = BrfDoc::new_warband();
    assert_eq!(doc.sections.len(), 2);

    doc.add_texture(TextureEntry::new(b"t0", 0)).unwrap();
    doc.add_shader(ShaderEntry::new(b"s0")).unwrap();
    doc.add_material(MaterialEntry::new(b"m0", 0, b"s0", b"t0"))
        .unwrap();
    // New material auto-fills any empty slot with `none`.
    let mut raw_mat = MaterialEntry::new(b"m1", 0, b"s0", b"t0");
    raw_mat.diffuse_b_raw.clear();
    raw_mat.specular_raw.clear();
    doc.add_material(raw_mat).unwrap();
    assert_eq!(doc.material(b"m1").unwrap().specular_raw, b"none");
    doc.add_mesh(MeshEntry::new(b"me0", b"m0", 0x0003_0000))
        .unwrap();
    doc.add_skeleton(SkeletonEntry {
        name_raw: b"sk0".to_vec(),
        bones: vec![Bone {
            parent: -1,
            name_raw: b"root".to_vec(),
            flag_b: 0,
            axis_x: [1.0f32.to_bits(), 0, 0],
            axis_z: [0, 1.0f32.to_bits(), 0],
            axis_y: [0, 0, 1.0f32.to_bits()],
            translation: [0; 3],
        }],
    })
    .unwrap();
    doc.add_animation(AnimationEntry {
        name_raw: b"an0".to_vec(),
        bone_tracks: vec![vec![KeyRot {
            frame_index: 0,
            quaternion: [0, 0, 0, 1.0f32.to_bits()],
        }]],
        root_translation: vec![KeyTrans {
            frame_index: 0,
            translation: [0; 3],
        }],
    })
    .unwrap();
    doc.add_body(BodyEntry {
        name_raw: b"bo0".to_vec(),
        root: BodyPart::Sphere {
            radius_bits: 1.0f32.to_bits(),
            center: [0; 3],
            flags: 0,
        },
    })
    .unwrap();

    let tags: Vec<&[u8]> = doc.sections.iter().map(|s| s.tag_raw.as_slice()).collect();
    assert_eq!(
        tags,
        vec![
            &b"rfver "[..],
            b"texture",
            b"shader",
            b"material",
            b"mesh",
            b"skeleton",
            b"skeleton_anim",
            b"body",
            b"end",
        ],
        "new sections follow canonical OpenBRF order and omit nothing added"
    );
    let bytes = roundtrip_eq(&doc);
    parse_brf(&bytes).expect("summary reader accepts new canonical doc");

    // Duplicate every record type with a fresh name.
    doc.duplicate_texture(b"t0", b"t1").unwrap();
    doc.duplicate_shader(b"s0", b"s1").unwrap();
    doc.duplicate_material(b"m0", b"m0_copy").unwrap();
    doc.duplicate_mesh(b"me0", b"me0_copy").unwrap();
    doc.duplicate_skeleton(b"sk0", b"sk0_copy").unwrap();
    doc.duplicate_animation(b"an0", b"an0_copy").unwrap();
    doc.duplicate_body(b"bo0", b"bo0_copy").unwrap();
    assert_eq!(doc.texture(b"t1").unwrap().name_raw, b"t1");
    assert_eq!(doc.mesh(b"me0_copy").unwrap().flags, 0x0003_0000);
    assert_eq!(doc.material(b"m0_copy").unwrap().specular_raw, b"none");
    assert_eq!(doc.skeleton(b"sk0_copy").unwrap().bones[0].name_raw, b"root");
    assert_eq!(doc.animation(b"an0_copy").unwrap().bone_tracks.len(), 1);
    assert_eq!(doc.body(b"bo0_copy").unwrap().name_raw, b"bo0_copy");
    // Duplicate existing name refused.
    assert!(doc.duplicate_mesh(b"me0", b"me0_copy").is_err());
    // Add duplicate refused.
    assert!(doc.add_texture(TextureEntry::new(b"t0", 0)).is_err());
    assert!(doc.add_mesh(MeshEntry::new(b"me0", b"m0", 0)).is_err());
    // Invalid new names refused.
    assert!(doc.add_texture(TextureEntry::new(b"", 0)).is_err());
    let long = vec![b'A'; 256];
    assert!(doc.add_texture(TextureEntry::new(&long, 0)).is_err());
    let orig_len = slot_count(&doc);
    roundtrip_eq(&doc);

    // Remove every duplicate type.
    assert_eq!(doc.remove_texture(b"t1").unwrap().name_raw, b"t1");
    assert_eq!(doc.remove_shader(b"s1").unwrap().name_raw, b"s1");
    assert_eq!(doc.remove_material(b"m0_copy").unwrap().name_raw, b"m0_copy");
    assert_eq!(doc.remove_mesh(b"me0_copy").unwrap().name_raw, b"me0_copy");
    assert_eq!(doc.remove_skeleton(b"sk0_copy").unwrap().name_raw, b"sk0_copy");
    assert_eq!(doc.remove_animation(b"an0_copy").unwrap().name_raw, b"an0_copy");
    assert_eq!(doc.remove_body(b"bo0_copy").unwrap().name_raw, b"bo0_copy");
    assert_eq!(slot_count(&doc), orig_len - 7);
    assert!(doc.remove_mesh(b"me0_copy").is_err());
    roundtrip_eq(&doc);

    // Emptying all record sections still writes/reads validly.
    for name in [&b"t0"[..], b"s0", b"m0", b"m1", b"me0", b"sk0", b"an0", b"bo0"] {
        let _ = doc.remove_texture(name);
        let _ = doc.remove_shader(name);
        let _ = doc.remove_material(name);
        let _ = doc.remove_mesh(name);
        let _ = doc.remove_skeleton(name);
        let _ = doc.remove_animation(name);
        let _ = doc.remove_body(name);
    }
    assert_eq!(slot_count(&doc), 0);
    let empty_sec_bytes = roundtrip_eq(&doc);
    parse_brf(&empty_sec_bytes).expect("summary reader accepts zero-count sections");
}

#[test]
fn legacy_1011_no_rfver_uses_legacy_layout_and_writer_validates_it() {
    let mut doc = BrfDoc::new_legacy();
    let mut mesh = MeshEntry::new(b"legacy_mesh", b"mat", 0x0003_0000); // flags ignored without rfver
    mesh.positions.push([0, 0, 0]);
    mesh.vertices.push(Vertex {
        pos_idx: 0,
        color: 0xFFFF_FFFF,
        normal: [0, 0, 1.0f32.to_bits()],
        payload: VertexPayload::Legacy {
            uv: [0, 0],
            uv2: [9.0f32.to_bits(), 8.0f32.to_bits()],
        },
    });
    doc.add_mesh(mesh).unwrap();
    let bytes = roundtrip_eq(&doc);
    let summary = parse_brf(&bytes).unwrap();
    assert!(!summary.warband());
    assert_eq!(summary.meshes[0].vertices[0].uv2, Some([9.0, 8.0]));
    assert!(summary.meshes[0].vertices[0].uv2.is_some());

    // rfver 1 + tangent flag without Warband format flag is an OpenBRF/1.011
    // ambiguity: writer refuses.
    let mut bad = BrfDoc::new_warband();
    bad.add_mesh(MeshEntry::new(b"bad", b"mat", 0x0001_0000))
        .unwrap();
    let err = write_brf(&bad).unwrap_err();
    assert!(err.contains("tangent flag"), "{err}");

    // rfver 1 + flags 0x20000 expects 28-byte UV vertices; a Legacy record is
    // refused rather than written with a layout mismatch.
    let mut bad = BrfDoc::new_warband();
    let mut mesh = MeshEntry::new(b"bad", b"mat", 0x0002_0000);
    mesh.positions.push([0, 0, 0]);
    mesh.vertices.push(Vertex {
        pos_idx: 0,
        color: 0,
        normal: [0; 3],
        payload: VertexPayload::Legacy {
            uv: [0, 0],
            uv2: [0, 0],
        },
    });
    bad.add_mesh(mesh).unwrap();
    let err = write_brf(&bad).unwrap_err();
    assert!(err.contains("layout"), "{err}");

    // A mesh with an invalid triangle index is refused on write.
    let mut bad = BrfDoc::new_warband();
    let mut mesh = MeshEntry::new(b"bad", b"mat", 0x0003_0000);
    mesh.positions.push([0, 0, 0]);
    mesh.vertices.push(Vertex {
        pos_idx: 0,
        color: 0,
        normal: [0; 3],
        payload: VertexPayload::Tangent {
            tangent: [0; 3],
            handedness: 0,
            uv: [0, 0],
        },
    });
    mesh.triangles.push([0, 1, 0]);
    bad.add_mesh(mesh).unwrap();
    let err = write_brf(&bad).unwrap_err();
    assert!(err.contains("triangle 0"), "{err}");
}

#[test]
fn writer_refuses_bad_shader_alternates_and_bone_names() {
    let mut doc = BrfDoc::new_warband();
    let mut shader = ShaderEntry::new(b"s");
    shader.alternates_raw = vec![b"a".to_vec(), b"b".to_vec()];
    doc.add_shader(shader).unwrap();
    let err = write_brf(&doc).unwrap_err();
    assert!(err.contains("alternates"), "{err}");

    let mut doc = BrfDoc::new_warband();
    doc.add_skeleton(SkeletonEntry {
        name_raw: b"sk".to_vec(),
        bones: vec![Bone {
            parent: -1,
            name_raw: vec![b'x'; 99],
            flag_b: 0,
            axis_x: [0; 3],
            axis_z: [0; 3],
            axis_y: [0; 3],
            translation: [0; 3],
        }],
    })
    .unwrap();
    let err = write_brf(&doc).unwrap_err();
    assert!(err.contains("bone names"), "{err}");

    // Section tag/body mismatch is refused.
    let mut doc = BrfDoc::new_warband();
    doc.sections[0].tag_raw = b"mesh".to_vec();
    let err = write_brf(&doc).unwrap_err();
    assert!(err.contains("does not match"), "{err}");
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "uw_brf_s21_{tag}_{}_{n}",
            std::process::id()
        ));
        let _ = fs_remove(&path);
        std::fs::create_dir_all(&path).expect("create temp test dir");
        TempDir(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn names(&self) -> BTreeSet<String> {
        std::fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs_remove(&self.0);
    }
}

fn fs_remove(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

#[test]
fn atomic_save_replaces_existing_and_leaves_no_temp_on_errors() {
    let dir = TempDir::new("atomic");
    let target = dir.path().join("target.brf");
    let doc = parse_brf_lossless(&sample_brf()).unwrap();
    let bytes = write_brf(&doc).unwrap();

    // 1. Save new file.
    save_atomic(&doc, &target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), bytes);
    assert_eq!(dir.names(), BTreeSet::from(["target.brf".to_string()]));

    // 2. Overwrite existing file with edited content atomically.
    let mut edited = doc.clone();
    edited.rename_mesh(LATIN1_MESH_NAME, b"renamed_mesh").unwrap();
    let edited_bytes = write_brf(&edited).unwrap();
    save_atomic(&edited, &target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), edited_bytes);
    assert_eq!(dir.names(), BTreeSet::from(["target.brf".to_string()]));

    // 3. Validation failure happens before any disk write; old file intact.
    let mut broken = edited.clone();
    broken.material_mut_for_test(b"mat_alpha").specular_raw.clear();
    let err = save_atomic(&broken, &target).unwrap_err();
    assert!(err.contains("specular") || err.contains("empty"), "{err}");
    assert_eq!(std::fs::read(&target).unwrap(), edited_bytes);
    assert_eq!(dir.names(), BTreeSet::from(["target.brf".to_string()]));

    // 4. Target is a directory: error, no temp leftovers, directory intact.
    let target_dir = dir.path().join("as_dir.brf");
    std::fs::create_dir(&target_dir).unwrap();
    let err = save_atomic(&doc, &target_dir).unwrap_err();
    assert!(err.contains("directory"), "{err}");
    assert!(target_dir.is_dir());
    assert!(!dir.names().iter().any(|n| n.contains(".tmp")));

    // 5. Missing parent directory: error before temp creation.
    let missing = dir.path().join("no_such_dir").join("x.brf");
    assert!(save_atomic(&doc, &missing).is_err());
    assert!(!dir.names().iter().any(|n| n.contains(".tmp")));

    // 6. Nonexistent target in existing directory works and cleans nothing.
    let fresh = dir.path().join("fresh.brf");
    save_atomic(&doc, &fresh).unwrap();
    assert_eq!(std::fs::read(&fresh).unwrap(), bytes);
    assert!(!dir.names().iter().any(|n| n.contains(".tmp")));
}

trait MaterialMutProbe {
    fn material_mut_for_test(&mut self, name: &[u8]) -> &mut MaterialEntry;
}

impl MaterialMutProbe for BrfDoc {
    fn material_mut_for_test(&mut self, name: &[u8]) -> &mut MaterialEntry {
        for sec in &mut self.sections {
            if let SectionBody::Material(v) = &mut sec.body {
                if let Some(m) = v.iter_mut().find(|m| m.name_raw == name) {
                    return m;
                }
            }
        }
        panic!("material not found");
    }
}

// Unused-import guard: ExtraFrame/BoneGroup/BoneInfluence/ShaderOption are
// part of the public model surface documented here.
#[test]
fn model_helper_types_are_constructible() {
    let f = ExtraFrame {
        time: 0,
        positions: vec![],
        normals: vec![],
    };
    let g = BoneGroup {
        bone_id: 0,
        entries: vec![BoneInfluence {
            vertex_idx: 0,
            weight_bits: 1.0f32.to_bits(),
        }],
    };
    let o = ShaderOption {
        map: 0,
        color_op: 2,
        alpha_op: 1,
        flags: 0,
    };
    assert_eq!(f.time, 0);
    assert_eq!(g.entries.len(), 1);
    assert_eq!(o.alpha_op, 1);

    let mut doc = BrfDoc::new_warband();
    doc.add_body(BodyEntry {
        name_raw: b"bo".to_vec(),
        root: BodyPart::Manifold {
            vertices: vec![[0, 0, 0]],
            polygons: vec![Polygon {
                orientation: -1,
                flags: 0,
                indices: vec![0],
            }],
        },
    })
    .unwrap();
    roundtrip_eq(&doc);
}

// ---------------------------------------------------------------------------
// Native corpus sweep (read-only, heavy/ignored)
// ---------------------------------------------------------------------------

fn default_native_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    for root in [
        r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband",
        r"C:\Program Files\Steam\steamapps\common\MountBlade Warband",
    ] {
        for sub in ["CommonRes", r"Modules\Native\Resource"] {
            bases.push(PathBuf::from(root).join(sub));
        }
    }
    bases
}

fn resolve_scan_bases() -> Vec<PathBuf> {
    if let Ok(raw) = std::env::var("UW_BRF_DIR")
        && !raw.trim().is_empty()
    {
        return raw
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();
    }
    default_native_bases()
        .into_iter()
        .filter(|p| p.is_dir())
        .collect()
}

fn collect_brf(base: &Path, out: &mut BTreeSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_brf(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("brf"))
        {
            out.insert(path);
        }
    }
}

#[test]
#[ignore = "heavy: sweeps every .brf of the installed game read-only; run with -- --ignored --nocapture"]
fn native_brf_roundtrip_is_byte_identical() {
    let bases = resolve_scan_bases();
    let existing: Vec<PathBuf> = bases.into_iter().filter(|p| p.is_dir()).collect();
    if existing.is_empty() {
        eprintln!(
            "skipped: no Native BRF directory found (UW_BRF_DIR unset and no default Mount & Blade: Warband location exists)"
        );
        return;
    }
    let mut found: BTreeSet<PathBuf> = BTreeSet::new();
    for base in &existing {
        collect_brf(base, &mut found);
    }
    if found.is_empty() {
        eprintln!("skipped: no .brf files under the resolved scan roots");
        return;
    }

    let mut ok = 0usize;
    let mut total_bytes = 0u64;
    let mut largest: (u64, PathBuf) = (0, PathBuf::new());
    let mut failures: Vec<String> = Vec::new();
    for path in &found {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{}: read error: {e}", path.display()));
                continue;
            }
        };
        let len = bytes.len() as u64;
        match parse_brf_lossless(&bytes).and_then(|doc| write_brf(&doc)) {
            Ok(out) => {
                if out.len() != bytes.len() {
                    failures.push(format!(
                        "{}: size mismatch in {} vs out {}",
                        path.display(),
                        bytes.len(),
                        out.len()
                    ));
                } else if out != bytes {
                    let first = out
                        .iter()
                        .zip(&bytes)
                        .position(|(a, b)| a != b)
                        .unwrap_or(0);
                    failures.push(format!(
                        "{}: byte mismatch at offset {first} (of {})",
                        path.display(),
                        bytes.len()
                    ));
                } else {
                    ok += 1;
                    total_bytes += len;
                    if len > largest.0 {
                        largest = (len, path.clone());
                    }
                }
            }
            Err(e) => failures.push(format!("{}: {e}", path.display())),
        }
    }
    eprintln!(
        "native_brf_roundtrip: {} .brf found under {}; byte-identical: {ok}; total {total_bytes} bytes; largest {} ({} bytes); failures: {}",
        found.len(),
        existing
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("; "),
        largest.1.display(),
        largest.0,
        failures.len()
    );
    for f in &failures {
        eprintln!("FAIL {f}");
    }
    assert!(
        failures.is_empty(),
        "{} file(s) failed lossless round-trip:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!(ok, found.len());
}

/// What `uw build` makes of a mod's own models is read here by code that knows nothing of its writer.
#[test]
fn a_written_model_reads_back_the_same() {
    use uw_emit::brf_write::{Body, Corner, Material, Mesh, Resource};
    let points = vec![[0.0, 0.0, 0.0], [1.5, 0.0, 0.0], [0.0, -2.25, 0.5]];
    let faces = vec![[0, 1, 2]];
    let corners: Vec<Corner> = (0..3).map(|point| Corner { point, normal: [0.0, 0.0, 1.0], place: [point as f32 / 4.0, 0.5] }).collect();
    let bytes = Resource {
        textures: vec!["own_horn.dds".into()],
        materials: vec![Material::new("own_horn", 0, "simple_shader", "own_horn")],
        meshes: vec![Mesh { name: "horn".into(), material: "own_horn".into(), points: points.clone(), corners, faces: faces.clone() }],
        bodies: vec![Body { name: "bo_horn".into(), points, faces }],
    }
    .write();
    let doc = parse_brf_lossless(&bytes).expect("it reads");
    assert_eq!(write_brf(&doc).expect("it writes"), bytes);
    let bits = |all: [f32; 3]| all.map(f32::to_bits);
    let mesh = doc.mesh(b"horn").expect("the mesh");
    assert_eq!((mesh.positions.len(), mesh.positions[2], mesh.triangles.clone()), (3, bits([0.0, -2.25, 0.5]), vec![[0, 1, 2]]));
    assert_eq!((mesh.vertices[1].pos_idx, mesh.vertices[1].payload), (1, VertexPayload::Uv { uv: [0.25f32.to_bits(), 0.5f32.to_bits()] }));
    assert_eq!(doc.material(b"own_horn").expect("the material").diffuse_a_raw, b"own_horn");
    let BodyPart::Manifold { vertices, polygons } = &doc.body(b"bo_horn").expect("the body").root else { panic!("one piece") };
    assert_eq!((vertices.len(), polygons[0].indices.clone()), (3, vec![0, 1, 2]));
}
