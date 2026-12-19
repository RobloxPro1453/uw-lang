//! S22 acceptance tests: full BRF semantic model over the lossless document:
//! name encoding, flag decoders, typed f32/geometry views, validation and
//! diagnostics, local + sibling reference resolution, JSON round-trip of the
//! raw model, editing helpers, legacy-bone rejection and an ignored Native
//! corpus audit (read-only).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use uw_studio::brf::parse_brf;
use uw_studio::brf_lossless::{
    parse_brf_lossless, write_brf, AnimationEntry, BodyEntry, BodyPart, Bone, BoneGroup,
    BoneInfluence, BrfDoc, ExtraFrame, KeyRot, KeyTrans, MaterialEntry, MeshEntry, Polygon,
    Section, SectionBody, ShaderEntry, SkeletonEntry, TextureEntry, Vertex,
    MAX_BODY_DEPTH,
};
use uw_studio::brf_model::{
    bits_are_non_finite, bits_to_f32, check_references, decode_body_part_flags,
    decode_material_flags, decode_name, decode_name_latin1, decode_shader_flags,
    decode_texture_flags, encode_material_render_order, encode_utf8_name,
    issues_have_errors, mesh_flag_base, mesh_flags_have_standard_base, name_encoding,
    texture_animation_frame_count, texture_animation_frames_nibble, validate_all, validate_doc,
    vec3_bits, vec3_f32, Issue, NameEncoding, NameIndex, RawName,
    Severity, BF_BARRIER_2D, BF_INVISIBLE, BODY_PART_FLAGS_KNOWN_MASK, MATERIAL_ALPHA_TEST_TIGHT,
    MATERIAL_FLAG_NO_FOG, MATERIAL_FLAG_SPECULAR_ENABLE, MATERIAL_FLAGS_KNOWN_MASK,
    MATERIAL_RENDER_ORDER_MASK, MATERIAL_TRANSPARENCY_ADDITIVE_NO_ALPHA,
    MATERIAL_TRANSPARENCY_MASK, MESH_FLAG_UNK_PLANTS, SHADER_FLAGS_KNOWN_MASK,
    SHADER_FLAG_USES_SKINNING, SHADER_FLAG_STATIC_LIGHTING, TEXTURE_FLAGS_KNOWN_MASK,
    TEXTURE_FLAG_CLAMP_U, TEXTURE_FLAG_FORCE_HI_RES, TEXTURE_FLAG_NO_HDR,
    TEXTURE_ANIMATION_FRAMES_MASK, TEXTURE_ANIMATION_FRAMES_SHIFT, TEXTURE_SIZE_U_MASK,
    TEXTURE_SIZE_U_SHIFT, TEXTURE_SIZE_V_MASK, TEXTURE_SIZE_V_SHIFT,
};

// ---------------------------------------------------------------------------
// Fixtures (our own bytes, never a copied game file)
// ---------------------------------------------------------------------------

fn bone(name: &[u8], parent: i32) -> Bone {
    Bone {
        parent,
        name_raw: name.to_vec(),
        flag_b: 0,
        axis_x: vec3_bits([1.0, 0.0, 0.0]),
        axis_z: vec3_bits([0.0, 1.0, 0.0]),
        axis_y: vec3_bits([0.0, 0.0, 1.0]),
        translation: vec3_bits([0.0, 0.0, 0.0]),
    }
}

/// Clean canonical Warband document with every section kind, valid references
/// and valid skeleton/anim/body data. `validate_doc` must report nothing.
fn clean_doc() -> BrfDoc {
    let mut doc = BrfDoc::new_warband();
    doc.add_texture(TextureEntry::new(b"tex_a", 0x0A50_0000))
        .unwrap();
    let mut shader = ShaderEntry::new(b"shader_std");
    shader.requirements = 7;
    shader.alternates_raw = vec![b"fallback_shader".to_vec()];
    shader.options.push(uw_studio::brf_lossless::ShaderOption {
        map: 3,
        color_op: 1,
        alpha_op: 2,
        flags: 0,
    });
    doc.add_shader(shader).unwrap();
    let mut mat = MaterialEntry::new(b"mat_a", MATERIAL_FLAG_SPECULAR_ENABLE, b"shader_std", b"tex_a");
    mat.coeff_bits = 1.0f32.to_bits();
    mat.spec_rgb_bits = [0x3E80_0000, 0x3F00_0000, 0x8000_0000];
    doc.add_material(mat).unwrap();

    let mut mesh = MeshEntry::new(b"mesh_a", b"mat_a", 0x0003_0001);
    mesh.positions.push(vec3_bits([0.0, 0.0, 0.0]));
    mesh.positions.push(vec3_bits([1.0, 0.0, 0.0]));
    mesh.positions.push(vec3_bits([0.0, 1.0, 0.0]));
    for (i, uv) in [[0.0f32, 0.0f32], [1.0, 0.0], [0.0, 1.0]].into_iter().enumerate() {
        mesh.vertices.push(Vertex::tangent(
            i as i32,
            0xFFFF_FFFF,
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            if i == 1 { 255 } else { 0 },
            uv,
        ));
    }
    mesh.triangles.push([0, 1, 2]);
    doc.add_mesh(mesh).unwrap();

    let mut child = bone(b"child", 0);
    child.flag_b = 1936;
    doc.add_skeleton(SkeletonEntry {
        name_raw: b"skel_a".to_vec(),
        bones: vec![bone(b"root", -1), child],
    })
    .unwrap();

    let identity = [0u32, 0, 0, 1.0f32.to_bits()];
    doc.add_animation(AnimationEntry {
        name_raw: b"anim_a".to_vec(),
        bone_tracks: vec![
            vec![KeyRot {
                frame_index: 0,
                quaternion: identity,
            }],
            vec![KeyRot {
                frame_index: 0,
                quaternion: identity,
            }],
        ],
        root_translation: vec![KeyTrans {
            frame_index: 0,
            translation: [0; 3],
        }],
    })
    .unwrap();

    doc.add_body(BodyEntry {
        name_raw: b"bo_a".to_vec(),
        root: BodyPart::Manifold {
            vertices: vec![
                vec3_bits([0.0, 0.0, 0.0]),
                vec3_bits([1.0, 0.0, 0.0]),
                vec3_bits([0.0, 1.0, 0.0]),
            ],
            polygons: vec![Polygon {
                orientation: -1,
                flags: 0,
                indices: vec![0, 1, 2],
            }],
        },
    })
    .unwrap();
    doc
}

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
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    fn done(self) -> Vec<u8> {
        self.0
    }
}

fn codes(issues: &[Issue]) -> BTreeSet<&'static str> {
    issues.iter().map(|i| i.code).collect()
}

fn assert_has(issues: &[Issue], code: &str) {
    assert!(
        issues.iter().any(|i| i.code == code),
        "expected issue {code}, got {:?}",
        issues
            .iter()
            .map(|i| format!("{}:{}", i.severity as u8, i.code))
            .collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// Names and flags
// ---------------------------------------------------------------------------

#[test]
fn name_encoding_helpers_keep_latin1_lossless_and_encode_new_names_strictly() {
    let latin1 = b"outer_terrain_pe\xE9iscola";
    assert_eq!(name_encoding(latin1), NameEncoding::NonUtf8);
    assert_eq!(decode_name(latin1), "outer_terrain_peéiscola");
    assert_eq!(decode_name_latin1(latin1), "outer_terrain_peéiscola");
    assert_eq!(name_encoding(b"ascii_name"), NameEncoding::Ascii);
    let utf8 = "kılıç".as_bytes();
    assert_eq!(name_encoding(utf8), NameEncoding::Utf8);
    assert_eq!(decode_name(utf8), "kılıç");
    // Valid UTF-8 bytes shown as Latin-1 only in the explicit Latin-1 helper.
    assert_eq!(decode_name_latin1(utf8), "kÄ±lÄ±Ã§");
    // Raw name trait uses lossless display decoding.
    let t = TextureEntry::new(latin1, 0);
    assert_eq!(t.display_name(), "outer_terrain_peéiscola");

    assert_eq!(encode_utf8_name("yeni_ad", "name").unwrap(), b"yeni_ad".to_vec());
    assert!(encode_utf8_name("", "name").unwrap_err().contains("empty"));
    assert!(encode_utf8_name("a\0b", "name").unwrap_err().contains("NUL"));
    let long = "a".repeat(256);
    assert!(encode_utf8_name(&long, "name").unwrap_err().contains("255"));
    assert_eq!(encode_utf8_name(&"a".repeat(255), "name").unwrap().len(), 255);
}

#[test]
fn flag_decoders_cover_every_documented_bit_and_report_other_bits() {
    // Texture flags.
    let t = decode_texture_flags(
        TEXTURE_FLAG_FORCE_HI_RES
            | TEXTURE_FLAG_NO_HDR
            | TEXTURE_FLAG_CLAMP_U
            | (10 << TEXTURE_SIZE_U_SHIFT)
            | (11 << TEXTURE_SIZE_V_SHIFT)
            | (5 << TEXTURE_ANIMATION_FRAMES_SHIFT),
    );
    assert!(t.force_hi_res && t.no_hdr && t.clamp_u && !t.clamp_v);
    assert_eq!(t.size_u, 10);
    assert_eq!(t.size_v, 11);
    assert_eq!(t.animation_frames_nibble, 5);
    assert_eq!(t.animation_frame_count, 20);
    assert_eq!(texture_animation_frame_count(5 << TEXTURE_ANIMATION_FRAMES_SHIFT), 20);
    assert_eq!(texture_animation_frames_nibble(5 << TEXTURE_ANIMATION_FRAMES_SHIFT), 5);
    assert_eq!(TEXTURE_SIZE_U_MASK, 0xF000);
    assert_eq!(TEXTURE_SIZE_V_MASK, 0x000F_0000);
    assert_eq!(TEXTURE_ANIMATION_FRAMES_MASK, 0x0F00_0000);
    let all = decode_texture_flags(0xFFFF_FFFF);
    assert_eq!(all.other_bits, 0xFFFF_FFFF & !TEXTURE_FLAGS_KNOWN_MASK);
    assert_eq!(all.other_bits, 0xF0C0_0F40);

    // Shader flags.
    let s = decode_shader_flags(SHADER_FLAG_USES_SKINNING | SHADER_FLAG_STATIC_LIGHTING);
    assert!(s.uses_skinning && s.static_lighting && !s.uses_hlsl && !s.specular_enable);
    assert_eq!(s.other_bits, 0);
    let all = decode_shader_flags(0xFFFF_FFFF);
    assert_eq!(all.other_bits, 0xFFFF_FFFF & !SHADER_FLAGS_KNOWN_MASK);
    assert_eq!(SHADER_FLAGS_KNOWN_MASK, 0xF000_B1A0);

    // Material flags.
    let m = decode_material_flags(
        MATERIAL_FLAG_NO_FOG
            | MATERIAL_FLAG_SPECULAR_ENABLE
            | (MATERIAL_TRANSPARENCY_ADDITIVE_NO_ALPHA << 8)
            | (MATERIAL_ALPHA_TEST_TIGHT << 12)
            | (0x8u32 << 24), // signed -8
    );
    assert!(m.no_fog && m.specular_enable && !m.no_lighting);
    assert_eq!(m.transparency, MATERIAL_TRANSPARENCY_ADDITIVE_NO_ALPHA);
    assert_eq!(m.alpha_test, MATERIAL_ALPHA_TEST_TIGHT);
    assert_eq!(m.render_order, -8);
    let neg1 = decode_material_flags(0x0F00_0000).render_order;
    assert_eq!(neg1, -1);
    assert_eq!(decode_material_flags(0x0700_0000).render_order, 7);
    assert_eq!(
        decode_material_flags(0xFFFF_FFFF).other_bits,
        0xFFFF_FFFF & !MATERIAL_FLAGS_KNOWN_MASK
    );
    assert_eq!(MATERIAL_TRANSPARENCY_MASK, 0x700);
    assert_eq!(MATERIAL_RENDER_ORDER_MASK, 0x0F00_0000);
    let encoded = encode_material_render_order(MATERIAL_FLAG_NO_FOG, -3).unwrap();
    assert_eq!(decode_material_flags(encoded).render_order, -3);
    assert_eq!(encoded & MATERIAL_FLAG_NO_FOG, MATERIAL_FLAG_NO_FOG);
    assert!(encode_material_render_order(0, 8).is_err());
    assert!(encode_material_render_order(0, -9).is_err());

    // Mesh flags.
    assert_eq!(mesh_flag_base(0x0003_0001), 1);
    assert!(mesh_flags_have_standard_base(0x0003_0000));
    assert!(mesh_flags_have_standard_base(0x0003_0001));
    assert!(!mesh_flags_have_standard_base(0x0003_010A));
    assert_eq!(mesh_flag_base(0x0003_010A), 0x10A);
    assert_eq!(MESH_FLAG_UNK_PLANTS, 0x4);

    // Body-part flags.
    let b = decode_body_part_flags(BF_INVISIBLE | BF_BARRIER_2D);
    assert!(b.invisible && b.barrier_2d && !b.no_collision && !b.ladder);
    assert_eq!(b.other_bits, 0);
    let all = decode_body_part_flags(0xFFFF_FFFF);
    assert_eq!(all.other_bits, 0xFFFF_FFFF & !BODY_PART_FLAGS_KNOWN_MASK);

    // Raw f32 helpers.
    assert!(bits_are_non_finite(f32::NAN.to_bits()));
    assert!(bits_are_non_finite(f32::INFINITY.to_bits()));
    assert!(!bits_are_non_finite(0x8000_0000));
    assert_eq!(bits_to_f32(0x3F80_0000), 1.0);
    assert_eq!(vec3_f32(vec3_bits([1.0, -2.0, 0.5])), [1.0, -2.0, 0.5]);
}

// ---------------------------------------------------------------------------
// Typed views, geometry helpers, tree helpers, statistics
// ---------------------------------------------------------------------------

#[test]
fn typed_views_bbox_tree_and_stats_helpers() {
    let mut mesh = MeshEntry::new(b"geo", b"mat", 0x0002_0000);
    let p0 = mesh.push_position([0.0, 0.0, 0.0]).unwrap();
    let p1 = mesh.push_position([2.0, -1.0, 4.0]).unwrap();
    assert_eq!((p0, p1), (0, 1));
    let v0 = mesh
        .push_vertex(Vertex::uv(0, 0xAABB_CCDD, [0.0, 0.0, 1.0], [0.25, 0.75]))
        .unwrap();
    let v1 = mesh
        .push_vertex(Vertex::uv(1, 0xFFFF_FFFF, [0.0, 1.0, 0.0], [0.5, 0.5]))
        .unwrap();
    assert_eq!((v0, v1), (0, 1));
    assert_eq!(mesh.push_triangle([0, 1, 0]).unwrap(), 0);
    assert!(mesh.push_triangle([0, 2, 0]).is_err());
    assert!(mesh.push_vertex(Vertex::uv(9, 0, [0.0; 3], [0.0; 2])).is_err());
    assert_eq!(mesh.positions_f32(), vec![[0.0, 0.0, 0.0], [2.0, -1.0, 4.0]]);
    assert_eq!(mesh.vertex_position_f32(1), Some([2.0, -1.0, 4.0]));
    assert_eq!(mesh.vertices[0].uv_f32(), [0.25, 0.75]);
    assert_eq!(mesh.vertices[0].uv2_f32(), None);
    assert_eq!(mesh.vertices[0].normal_f32(), [0.0, 0.0, 1.0]);
    assert_eq!(mesh.vertices[0].layout_name(), "Warband UV (28-byte)");
    let bbox = mesh.bbox().unwrap();
    assert_eq!(bbox.min, [0.0, -1.0, 0.0]);
    assert_eq!(bbox.max, [2.0, 0.0, 4.0]);
    assert_eq!(mesh.first_invalid_triangle_index(), None);
    mesh.set_position(0, [3.0, 3.0, 3.0]).unwrap();
    assert!(mesh.set_position(9, [0.0; 3]).is_err());
    mesh.set_vertex_normal(0, [1.0, 0.0, 0.0]).unwrap();
    assert!(mesh.set_vertex_normal(9, [0.0; 3]).is_err());
    let legacy = Vertex::legacy(0, 1, [0.0; 3], [1.0, 2.0], [3.0, 4.0]);
    assert_eq!(legacy.uv2_f32(), Some([3.0, 4.0]));
    assert_eq!(legacy.layout_name(), "1.011 (36-byte)");
    let tangent = Vertex::tangent(0, 1, [0.0; 3], [1.0, 0.0, 0.0], 255, [0.0; 2]);
    assert_eq!(tangent.tangent_f32(), Some(([1.0, 0.0, 0.0], 255)));
    assert_eq!(tangent.layout_name(), "Warband tangent (41-byte)");

    // Body geometry views and bounding boxes.
    let sphere = BodyPart::Sphere {
        radius_bits: 2.0f32.to_bits(),
        center: vec3_bits([1.0, 2.0, 3.0]),
        flags: BF_INVISIBLE,
    };
    assert_eq!(sphere.kind_name(), "sphere");
    assert_eq!(sphere.flags(), Some(BF_INVISIBLE));
    let sb = sphere.bbox().unwrap();
    assert_eq!(sb.min, [-1.0, 0.0, 1.0]);
    assert_eq!(sb.max, [3.0, 4.0, 5.0]);
    let capsule = BodyPart::Capsule {
        radius_bits: 0.5f32.to_bits(),
        end_a: vec3_bits([0.0, 0.0, 0.0]),
        end_b: vec3_bits([2.0, 1.0, 0.0]),
        flags: 0,
    };
    let cb = capsule.bbox().unwrap();
    assert_eq!(cb.min, [-0.5, -0.5, -0.5]);
    assert_eq!(cb.max, [2.5, 1.5, 0.5]);
    let face = BodyPart::Face {
        vertices: vec![vec3_bits([0.0, 0.0, 0.0]), vec3_bits([1.0, 1.0, 1.0])],
        flags: 4,
    };
    assert_eq!(face.bbox().unwrap().max, [1.0, 1.0, 1.0]);
    let manifold = BodyPart::Manifold {
        vertices: vec![vec3_bits([-1.0, 0.0, 0.0]), vec3_bits([0.0, 2.0, 0.0])],
        polygons: vec![
            Polygon {
                orientation: -1,
                flags: 0,
                indices: vec![0, 1, 0],
            },
            Polygon {
                orientation: 1,
                flags: 0,
                indices: vec![0, 1, 1],
            },
        ],
    };
    assert_eq!(manifold.kind_name(), "manifold");
    assert_eq!(manifold.flags(), None);
    assert_eq!(manifold.part_count(), 1);
    assert_eq!(manifold.polygon_count(), 2);
    let composite = BodyPart::Composite(vec![sphere, capsule, face, manifold]);
    assert_eq!(composite.kind_name(), "composite");
    assert_eq!(composite.part_count(), 5);
    assert_eq!(composite.polygon_count(), 2);
    assert_eq!(composite.flags(), None);
    let comp_bbox = composite.bbox().unwrap();
    assert_eq!(comp_bbox.min, [-1.0, -0.5, -0.5]);
    assert_eq!(comp_bbox.max, [3.0, 4.0, 5.0]);
    let entry = BodyEntry {
        name_raw: b"bo".to_vec(),
        root: composite,
    };
    assert!(entry.bbox().is_some());

    // Skeleton tree helpers.
    let skel = SkeletonEntry {
        name_raw: b"sk".to_vec(),
        bones: vec![bone(b"root", -1), bone(b"a", 0), bone(b"b", 0), bone(b"leaf", 1)],
    };
    assert_eq!(skel.roots(), vec![0]);
    assert_eq!(skel.children_of(0), vec![1, 2]);
    assert_eq!(skel.children_of(1), vec![3]);
    assert!(skel.parents_in_range());
    assert!(!skel.has_cycle());
    assert_eq!(skel.topological_order(), Some(vec![0, 1, 3, 2]));
    let cyclic = SkeletonEntry {
        name_raw: b"cy".to_vec(),
        bones: vec![bone(b"a", 1), bone(b"b", 0)],
    };
    assert!(cyclic.has_cycle());
    assert_eq!(cyclic.topological_order(), None);
    assert_eq!(cyclic.roots(), Vec::<usize>::new());
    let bad_parent = SkeletonEntry {
        name_raw: b"bp".to_vec(),
        bones: vec![bone(b"a", -1), bone(b"b", 5)],
    };
    assert!(!bad_parent.parents_in_range());
    assert!(!bad_parent.has_cycle());
    assert_eq!(bad_parent.topological_order(), None);
    let forest = SkeletonEntry {
        name_raw: b"fo".to_vec(),
        bones: vec![bone(b"r1", -1), bone(b"r2", -1)],
    };
    assert_eq!(forest.roots(), vec![0, 1]);
    assert_eq!(forest.topological_order(), Some(vec![0, 1]));

    // Animation and bone views.
    let mut anim = AnimationEntry {
        name_raw: b"an".to_vec(),
        bone_tracks: vec![vec![
            KeyRot {
                frame_index: 5,
                quaternion: [0, 0, 0, 1.0f32.to_bits()],
            },
            KeyRot {
                frame_index: 10,
                quaternion: [0, 0, 0, 1.0f32.to_bits()],
            },
        ]],
        root_translation: vec![KeyTrans {
            frame_index: 2,
            translation: vec3_bits([1.0, 2.0, 3.0]),
        }],
    };
    assert_eq!(anim.min_frame_index(), Some(2));
    assert_eq!(anim.max_frame_index(), Some(10));
    assert_eq!(anim.key_counts(), (2, 1));
    assert_eq!(anim.bone_tracks[0][0].quaternion_f32(), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(anim.root_translation[0].translation_f32(), [1.0, 2.0, 3.0]);
    anim.root_translation.pop();
    assert_eq!(anim.max_frame_index(), Some(10));
    anim.bone_tracks.clear();
    assert_eq!(anim.max_frame_index(), None);
    let b = bone(b"b", -1);
    assert_eq!(b.axis_x_f32(), [1.0, 0.0, 0.0]);
    assert_eq!(b.axis_z_f32(), [0.0, 1.0, 0.0]);
    assert_eq!(b.axis_y_f32(), [0.0, 0.0, 1.0]);
    assert_eq!(b.translation_f32(), [0.0, 0.0, 0.0]);

    // Document statistics.
    let doc = clean_doc();
    let st = doc.stats();
    assert_eq!(st.rfver, Some(1));
    assert!(doc.is_warband());
    assert_eq!(st.textures, 1);
    assert_eq!(st.shaders, 1);
    assert_eq!(st.shader_alternates, 1);
    assert_eq!(st.shader_options, 2);
    assert_eq!(st.materials, 1);
    assert_eq!(st.meshes, 1);
    assert_eq!(st.mesh_positions, 3);
    assert_eq!(st.mesh_vertices, 3);
    assert_eq!(st.mesh_triangles, 1);
    assert_eq!(st.skeletons, 1);
    assert_eq!(st.bones, 2);
    assert_eq!(st.animations, 1);
    assert_eq!(st.animation_bone_tracks, 2);
    assert_eq!(st.animation_rotation_keys, 2);
    assert_eq!(st.animation_root_keys, 1);
    assert_eq!(st.bodies, 1);
    assert_eq!(st.body_parts, 1);
    assert_eq!(st.body_polygons, 1);
}

// ---------------------------------------------------------------------------
// Validation: structural errors and semantic warnings
// ---------------------------------------------------------------------------

#[test]
fn clean_document_has_no_diagnostics_and_only_its_own_index_resolves() {
    let doc = clean_doc();
    let issues = validate_doc(&doc);
    assert!(issues.is_empty(), "clean doc issues: {issues:#?}");
    let index = NameIndex::from_doc(&doc);
    assert!(check_references(&doc, &index).is_empty());
    assert!(validate_all(&doc, &index).is_empty());
    let bytes = write_brf(&doc).unwrap();
    let parsed = parse_brf_lossless(&bytes).unwrap();
    assert_eq!(parsed, doc);
    assert_eq!(write_brf(&parsed).unwrap(), bytes);
    parse_brf(&bytes).unwrap();
}

#[test]
fn structural_validation_errors_mirror_writer_hazards() {
    // Empty document.
    let empty = BrfDoc { sections: vec![] };
    assert_has(&validate_doc(&empty), "E_DOC_EMPTY");
    assert!(issues_have_errors(&validate_doc(&empty)));

    // Tag/body mismatch.
    let mut doc = clean_doc();
    doc.sections[1].tag_raw = b"mesh".to_vec();
    assert_has(&validate_doc(&doc), "E_SECTION_TAG_MISMATCH");

    // Too-long section tag and too-long record name.
    let mut doc = clean_doc();
    doc.sections[1].tag_raw = vec![b'a'; 256];
    assert_has(&validate_doc(&doc), "E_TAG_TOO_LONG");
    let mut doc = clean_doc();
    doc.texture_mut(b"tex_a").unwrap().name_raw = vec![b'a'; 256];
    assert_has(&validate_doc(&doc), "E_NAME_TOO_LONG");

    // Missing end / end not last.
    let mut doc = clean_doc();
    doc.sections.pop();
    assert_has(&validate_doc(&doc), "E_END_MISSING");
    let mut doc = clean_doc();
    doc.sections.push(Section {
        tag_raw: b"rfver ".to_vec(),
        body: SectionBody::Rfver(1),
    });
    let issues = validate_doc(&doc);
    assert_has(&issues, "E_END_NOT_LAST");
    assert_has(&issues, "W_RFVER_MULTIPLE");

    // Material empty slot / empty shader.
    let mut doc = clean_doc();
    doc.material_mut(b"mat_a").unwrap().specular_raw.clear();
    let issues = validate_doc(&doc);
    assert_has(&issues, "E_MATERIAL_EMPTY_SLOT");
    assert!(issues.iter().any(|i| i.message.contains("specular")));
    let mut doc = clean_doc();
    doc.material_mut(b"mat_a").unwrap().shader_raw.clear();
    assert_has(&validate_doc(&doc), "E_MATERIAL_EMPTY_SHADER");

    // Shader alternates > 1.
    let mut doc = clean_doc();
    doc.shader_mut(b"shader_std").unwrap().alternates_raw = vec![b"a".to_vec(), b"b".to_vec()];
    assert_has(&validate_doc(&doc), "E_SHADER_ALTERNATES");

    // Bone names outside 1..=98 bytes.
    let mut doc = clean_doc();
    doc.skeleton_mut(b"skel_a").unwrap().bones[0].name_raw = vec![b'x'; 99];
    assert_has(&validate_doc(&doc), "E_BONE_NAME_LEN");
    let mut doc = clean_doc();
    doc.skeleton_mut(b"skel_a").unwrap().bones[1].name_raw.clear();
    assert_has(&validate_doc(&doc), "E_BONE_NAME_LEN");

    // Skeleton parent out of range and cycle.
    let mut doc = clean_doc();
    doc.skeleton_mut(b"skel_a").unwrap().bones[1].parent = 5;
    assert_has(&validate_doc(&doc), "E_SKELETON_PARENT_RANGE");
    let mut doc = clean_doc();
    {
        let sk = doc.skeleton_mut(b"skel_a").unwrap();
        sk.bones[0].parent = 1;
        sk.bones[1].parent = 0;
    }
    let issues = validate_doc(&doc);
    assert_has(&issues, "E_SKELETON_CYCLE");
    assert_has(&issues, "W_SKELETON_NO_ROOT");

    // Mesh layout errors: tangent bit without Warband bit, and payload mismatch.
    let mut doc = clean_doc();
    doc.mesh_mut(b"mesh_a").unwrap().flags = 0x0001_0000;
    assert_has(&validate_doc(&doc), "E_MESH_LAYOUT");
    let mut doc = clean_doc();
    doc.mesh_mut(b"mesh_a").unwrap().flags = 0x0002_0000;
    assert_has(&validate_doc(&doc), "E_VERTEX_LAYOUT");

    // Out-of-range vertex pos_idx and triangle index.
    let mut doc = clean_doc();
    doc.mesh_mut(b"mesh_a").unwrap().vertices[0].pos_idx = 9;
    assert_has(&validate_doc(&doc), "E_VERTEX_POS_IDX");
    let mut doc = clean_doc();
    doc.mesh_mut(b"mesh_a").unwrap().triangles[0] = [0, 1, 9];
    assert_has(&validate_doc(&doc), "E_TRIANGLE_INDEX");

    // Skinning vertex reference out of range.
    let mut doc = clean_doc();
    doc.mesh_mut(b"mesh_a")
        .unwrap()
        .bone_groups
        .push(BoneGroup {
            bone_id: 0,
            entries: vec![BoneInfluence {
                vertex_idx: 9,
                weight_bits: 1.0f32.to_bits(),
            }],
        });
    assert_has(&validate_doc(&doc), "E_SKIN_VERTEX_INDEX");

    // Body composite nesting limit.
    let mut doc = clean_doc();
    let mut part = BodyPart::Sphere {
        radius_bits: 1.0f32.to_bits(),
        center: [0; 3],
        flags: 0,
    };
    for _ in 0..(MAX_BODY_DEPTH + 2) {
        part = BodyPart::Composite(vec![part]);
    }
    doc.body_mut(b"bo_a").unwrap().root = part;
    assert_has(&validate_doc(&doc), "E_BODY_DEPTH");
}

#[test]
fn extra_frame_and_skinning_warnings() {
    let mut doc = clean_doc();
    {
        let mesh = doc.mesh_mut(b"mesh_a").unwrap();
        mesh.extra_frames.push(ExtraFrame {
            time: 10,
            positions: vec![],
            normals: vec![[0; 3]; 3],
        });
        mesh.extra_frames.push(ExtraFrame {
            time: 5,
            positions: vec![[0; 3]; 3],
            normals: vec![],
        });
        mesh.extra_frames.push(ExtraFrame {
            time: -1,
            positions: vec![[f32::NAN.to_bits(), 0, 0]; 3],
            normals: vec![[0; 3]; 3],
        });
        mesh.bone_groups = vec![
            BoneGroup {
                bone_id: 2,
                entries: vec![BoneInfluence {
                    vertex_idx: 0,
                    weight_bits: 1.5f32.to_bits(),
                }],
            },
            BoneGroup {
                bone_id: 1,
                entries: vec![BoneInfluence {
                    vertex_idx: 0,
                    weight_bits: (-0.25f32).to_bits(),
                }],
            },
            BoneGroup {
                bone_id: 1,
                entries: vec![BoneInfluence {
                    vertex_idx: 0,
                    weight_bits: 0.0f32.to_bits(),
                }],
            },
            BoneGroup {
                bone_id: 0,
                entries: vec![BoneInfluence {
                    vertex_idx: 1,
                    weight_bits: f32::NAN.to_bits(),
                }],
            },
        ];
    }
    let issues = validate_doc(&doc);
    let c = codes(&issues);
    for code in [
        "W_EXTRA_FRAME_POS_COUNT",
        "W_EXTRA_FRAME_NRM_COUNT",
        "W_EXTRA_FRAME_TIME_NEGATIVE",
        "I_EXTRA_FRAME_TIME_ORDER",
        "W_SKIN_BONE_GROUP_ORDER",
        "W_SKIN_BONE_GROUP_DUPLICATE",
        "W_SKIN_WEIGHT_RANGE",
        "W_SKIN_WEIGHT_SUM",
        "W_NON_FINITE_FLOAT",
    ] {
        assert!(c.contains(code), "missing {code}, got {c:?}");
    }
    assert!(!issues_have_errors(&issues), "warnings only: {issues:#?}");

    // More than four influences per vertex.
    let mut doc = clean_doc();
    {
        let mesh = doc.mesh_mut(b"mesh_a").unwrap();
        mesh.bone_groups = (0..5u32)
            .map(|b| BoneGroup {
                bone_id: b,
                entries: vec![BoneInfluence {
                    vertex_idx: 0,
                    weight_bits: 0.2f32.to_bits(),
                }],
            })
            .collect();
    }
    let issues = validate_doc(&doc);
    assert_has(&issues, "W_SKIN_TOO_MANY_INFLUENCES");
    assert!(!codes(&issues).contains("W_SKIN_WEIGHT_SUM"));
}

#[test]
fn skeleton_and_animation_diagnostics() {
    // Two roots + duplicated bone name + non-finite bone position.
    let mut doc = clean_doc();
    {
        let sk = doc.skeleton_mut(b"skel_a").unwrap();
        sk.bones[1].parent = -1;
        sk.bones[1].name_raw = b"root".to_vec();
        sk.bones[0].translation[0] = f32::INFINITY.to_bits();
    }
    let issues = validate_doc(&doc);
    let c = codes(&issues);
    for code in [
        "W_SKELETON_MULTI_ROOT",
        "I_BONE_DUPLICATE_NAME",
        "W_NON_FINITE_FLOAT",
    ] {
        assert!(c.contains(code), "missing {code}, got {c:?}");
    }
    assert!(!issues_have_errors(&issues));

    // Animation: negative frame, repeated frame, NaN key, track count mismatch.
    let mut doc = clean_doc();
    {
        let anim = doc.animation_mut(b"anim_a").unwrap();
        anim.bone_tracks.truncate(1);
        anim.bone_tracks[0].push(KeyRot {
            frame_index: 0,
            quaternion: [0, 0, 0x7FC0_0001, 1.0f32.to_bits()],
        });
        anim.bone_tracks[0].push(KeyRot {
            frame_index: -3,
            quaternion: [0, 0, 0, 1.0f32.to_bits()],
        });
        anim.root_translation.push(KeyTrans {
            frame_index: -1,
            translation: [0; 3],
        });
    }
    let issues = validate_doc(&doc);
    let c = codes(&issues);
    for code in [
        "W_ANIM_NEGATIVE_FRAME",
        "I_ANIM_DUPLICATE_FRAME",
        "W_ANIM_BONE_COUNT_MISMATCH",
        "W_NON_FINITE_FLOAT",
    ] {
        assert!(c.contains(code), "missing {code}, got {c:?}");
    }
    assert!(!issues_have_errors(&issues));
}

#[test]
fn body_name_rfver_and_duplicate_diagnostics() {
    // Manifold polygon hazards + non-finite vertices.
    let mut doc = clean_doc();
    doc.body_mut(b"bo_a").unwrap().root = BodyPart::Manifold {
        vertices: vec![
            vec3_bits([0.0, 0.0, 0.0]),
            [f32::NAN.to_bits(), 0, 0],
        ],
        polygons: vec![Polygon {
            orientation: 0,
            flags: 7,
            indices: vec![0, 2],
        }],
    };
    let issues = validate_doc(&doc);
    let c = codes(&issues);
    for code in [
        "W_MANIFOLD_INDEX",
        "W_MANIFOLD_ORIENTATION",
        "W_MANIFOLD_FLAGS",
        "W_MANIFOLD_SHORT_POLYGON",
        "W_NON_FINITE_FLOAT",
    ] {
        assert!(c.contains(code), "missing {code}, got {c:?}");
    }
    assert!(!issues_have_errors(&issues));

    // Non-standard mesh flag base, Latin-1 name, NUL name, duplicate material.
    let mut doc = clean_doc();
    {
        let mesh = doc.mesh_mut(b"mesh_a").unwrap();
        mesh.flags = 0x0003_010A;
        mesh.name_raw = b"mesh_\xE9".to_vec();
    }
    doc.texture_mut(b"tex_a").unwrap().name_raw = b"tex\0a".to_vec();
    let mat_clone = doc.material(b"mat_a").unwrap().clone();
    for sec in &mut doc.sections {
        if let SectionBody::Material(v) = &mut sec.body {
            v.push(mat_clone.clone());
        }
    }
    let issues = validate_doc(&doc);
    let c = codes(&issues);
    for code in [
        "W_MESH_FLAGS",
        "I_NAME_NON_UTF8",
        "W_NAME_NUL",
        "W_DUPLICATE_RECORD_NAME",
    ] {
        assert!(c.contains(code), "missing {code}, got {c:?}");
    }
    assert!(!issues_have_errors(&issues));

    // rfver value != 1 and duplicate rfver.
    let mut doc = clean_doc();
    let end_idx = doc.sections.len() - 1;
    doc.sections.insert(
        end_idx,
        Section {
            tag_raw: b"rfver ".to_vec(),
            body: SectionBody::Rfver(2),
        },
    );
    let issues = validate_doc(&doc);
    let c = codes(&issues);
    assert!(c.contains("W_RFVER_VALUE"), "got {c:?}");
    assert!(c.contains("W_RFVER_MULTIPLE"), "got {c:?}");
}

// ---------------------------------------------------------------------------
// Reference resolution: local and across sibling BRF documents
// ---------------------------------------------------------------------------

#[test]
fn reference_resolution_local_and_across_sibling_documents() {
    // doc_a has one broken reference of each kind and one valid skin group.
    let mut doc_a = clean_doc();
    {
        let mat = doc_a.material_mut(b"mat_a").unwrap();
        mat.shader_raw = b"sh_missing".to_vec();
        mat.diffuse_a_raw = b"tex_missing".to_vec();
        mat.diffuse_b_raw = b"none".to_vec();
    }
    {
        let mesh = doc_a.mesh_mut(b"mesh_a").unwrap();
        mesh.material_raw = b"mat_missing".to_vec();
        mesh.bone_groups.push(BoneGroup {
            bone_id: 1,
            entries: vec![BoneInfluence {
                vertex_idx: 0,
                weight_bits: 1.0f32.to_bits(),
            }],
        });
    }

    // Local index (only doc_a): all three missing references are reported.
    let local = NameIndex::from_doc(&doc_a);
    let issues = check_references(&doc_a, &local);
    let c = codes(&issues);
    for code in ["W_MISSING_MATERIAL", "W_MISSING_SHADER", "W_MISSING_TEXTURE"] {
        assert!(c.contains(code), "missing {code}, got {c:?}");
    }
    // `none` slots are never reported missing.
    assert_eq!(
        issues.iter().filter(|i| i.code == "W_MISSING_TEXTURE").count(),
        1,
        "only diffuse_a tex_missing should be unresolved: {issues:#?}"
    );
    // No skeletons in the local index -> skin bone id is not judged.
    assert!(!c.contains("W_SKIN_BONE_ID_UNRESOLVED"));
    // validate_all includes both structural and reference findings.
    assert!(validate_all(&doc_a, &local)
        .iter()
        .any(|i| i.code == "W_MISSING_MATERIAL"));

    // Sibling doc_b supplies the material, shader, texture and (2-bone) skeleton.
    let mut doc_b = BrfDoc::new_warband();
    doc_b
        .add_texture(TextureEntry::new(b"tex_missing", 0))
        .unwrap();
    doc_b
        .add_shader(ShaderEntry::new(b"sh_missing"))
        .unwrap();
    doc_b
        .add_material(MaterialEntry::new(
            b"mat_missing",
            0,
            b"sh_missing",
            b"tex_missing",
        ))
        .unwrap();
    doc_b
        .add_skeleton(SkeletonEntry {
            name_raw: b"skel_b".to_vec(),
            bones: vec![bone(b"root", -1), bone(b"child", 0)],
        })
        .unwrap();
    // An animation with 2 tracks resolves against the 2-bone skeletons.
    doc_b
        .add_animation(AnimationEntry {
            name_raw: b"anim_b".to_vec(),
            bone_tracks: vec![vec![], vec![]],
            root_translation: vec![],
        })
        .unwrap();

    let module_index = NameIndex::from_docs([&doc_a, &doc_b]);
    assert!(check_references(&doc_a, &module_index).is_empty(), "{:#?}", check_references(&doc_a, &module_index));
    assert!(
        check_references(&doc_b, &module_index).is_empty(),
        "{:#?}",
        check_references(&doc_b, &module_index)
    );

    // A module index whose only skeleton has 1 bone cannot resolve bone_id 1,
    // and an animation track count not matching any skeleton is reported.
    let mut index_small = module_index.clone();
    index_small.skeletons.clear();
    index_small.skeletons.insert(b"tiny".to_vec(), 1);
    let issues = check_references(&doc_a, &index_small);
    assert_has(&issues, "W_SKIN_BONE_ID_UNRESOLVED");
    doc_a.animation_mut(b"anim_a").unwrap().bone_tracks.truncate(1);
    // The two-bone module index no longer matches the single-track animation.
    let issues = check_references(&doc_a, &module_index);
    assert_has(&issues, "W_ANIM_BONE_COUNT_MISMATCH");

    // Empty material/shader references get their own codes.
    let mut doc_empty = clean_doc();
    doc_empty.mesh_mut(b"mesh_a").unwrap().material_raw.clear();
    doc_empty.material_mut(b"mat_a").unwrap().shader_raw.clear();
    doc_empty.material_mut(b"mat_a").unwrap().bump_raw.clear();
    let issues = check_references(&doc_empty, &NameIndex::from_doc(&doc_empty));
    let c = codes(&issues);
    assert!(c.contains("W_MESH_EMPTY_MATERIAL"), "got {c:?}");
    assert!(c.contains("W_REF_EMPTY_SHADER"), "got {c:?}");
    assert!(c.contains("W_REF_EMPTY_TEXTURE_SLOT"), "got {c:?}");
}

// ---------------------------------------------------------------------------
// JSON round-trip of the full raw model
// ---------------------------------------------------------------------------

#[test]
fn serde_json_roundtrip_preserves_raw_model_and_bytes() {
    let mut doc = clean_doc();
    {
        let mesh = doc.mesh_mut(b"mesh_a").unwrap();
        mesh.name_raw = b"mesh_\xE9".to_vec();
        mesh.extra_frames.push(ExtraFrame {
            time: 286_635_888,
            positions: vec![
                [0x7FC0_0001, 0, 0],
                vec3_bits([1.5, 0.0, 0.0]),
                vec3_bits([0.0, 1.5, 0.0]),
            ],
            normals: vec![[0; 3], [0; 3], [0; 3]],
        });
        mesh.bone_groups.push(BoneGroup {
            bone_id: 1,
            entries: vec![BoneInfluence {
                vertex_idx: 0,
                weight_bits: (-0.25f32).to_bits(),
            }],
        });
        // Raw negative weight bit pattern (a warning, but legal raw data) must
        // survive JSON as well.
    }
    let bytes = write_brf(&doc).unwrap();
    let json = serde_json::to_string(&doc).unwrap();
    let restored: BrfDoc = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, doc);
    assert_eq!(restored.mesh(b"mesh_\xE9").unwrap().name_raw, b"mesh_\xE9");
    assert_eq!(
        restored.mesh(b"mesh_\xE9").unwrap().vertices[1].tangent_f32(),
        Some(([1.0, 0.0, 0.0], 255))
    );
    let restored_bytes = write_brf(&restored).unwrap();
    assert_eq!(restored_bytes, bytes, "JSON round-trip must keep exact bytes");
    let reparsed = parse_brf_lossless(&restored_bytes).unwrap();
    assert_eq!(reparsed, doc);
    // Raw bits survive JSON too.
    let mesh = restored.mesh(b"mesh_\xE9").unwrap();
    assert_eq!(mesh.extra_frames[0].positions[0][0], 0x7FC0_0001);
    assert_eq!(mesh.extra_frames[0].time, 286_635_888);
    assert_eq!(
        mesh.bone_groups[0].entries[0].weight_bits,
        (-0.25f32).to_bits()
    );
}

// ---------------------------------------------------------------------------
// Editing helpers
// ---------------------------------------------------------------------------

#[test]
fn editing_helpers_validate_before_mutating_and_keep_roundtrip() {
    let mut doc = clean_doc();
    let baseline = write_brf(&doc).unwrap();

    // Extra frames: canonical time = last + 10 (base frame is 0), raw clones.
    let t1 = doc.push_extra_frame_from_base(b"mesh_a", None).unwrap();
    assert_eq!(t1, 10);
    {
        let mesh = doc.mesh(b"mesh_a").unwrap();
        assert_eq!(mesh.extra_frames[0].time, 10);
        assert_eq!(mesh.extra_frames[0].positions, mesh.positions);
        assert_eq!(
            mesh.extra_frames[0].normals,
            mesh.vertices.iter().map(|v| v.normal).collect::<Vec<_>>()
        );
    }
    assert_eq!(doc.push_extra_frame_from_base(b"mesh_a", None).unwrap(), 20);
    assert_eq!(
        doc.push_extra_frame_from_base(b"mesh_a", Some(-5)).unwrap(),
        -5
    );
    let removed = doc.remove_extra_frame(b"mesh_a", 1).unwrap();
    assert_eq!(removed.time, 20);
    assert!(doc.remove_extra_frame(b"mesh_a", 9).is_err());
    assert!(doc.push_extra_frame_from_base(b"no_such", None).is_err());
    // Overflowing last time + 10 fails without pushing a frame.
    {
        let mesh = doc.mesh_mut(b"mesh_a").unwrap();
        mesh.extra_frames.last_mut().unwrap().time = i32::MAX;
    }
    let before = doc.clone();
    assert!(doc.push_extra_frame_from_base(b"mesh_a", None).is_err());
    assert_eq!(doc, before);
    doc.remove_extra_frame(b"mesh_a", doc.mesh(b"mesh_a").unwrap().extra_frames.len() - 1)
        .unwrap();
    roundtrip_eq(&doc);

    // Skinning setter: canonical order, unique bones, vertex range, <=4.
    let inf = |vi: i32, w: f32| BoneInfluence {
        vertex_idx: vi,
        weight_bits: w.to_bits(),
    };
    let good = vec![
        BoneGroup {
            bone_id: 0,
            entries: vec![inf(0, 0.5), inf(1, 1.0)],
        },
        BoneGroup {
            bone_id: 1,
            entries: vec![inf(0, 0.5)],
        },
    ];
    doc.set_mesh_skinning(b"mesh_a", good.clone()).unwrap();
    assert_eq!(doc.mesh(b"mesh_a").unwrap().bone_groups, good);
    // Unsorted.
    let unsorted = vec![
        BoneGroup {
            bone_id: 1,
            entries: vec![],
        },
        BoneGroup {
            bone_id: 0,
            entries: vec![],
        },
    ];
    let before = doc.clone();
    assert!(doc.set_mesh_skinning(b"mesh_a", unsorted).is_err());
    // Duplicate bone id.
    let dup = vec![
        BoneGroup {
            bone_id: 0,
            entries: vec![],
        },
        BoneGroup {
            bone_id: 0,
            entries: vec![],
        },
    ];
    assert!(doc.set_mesh_skinning(b"mesh_a", dup).is_err());
    // vertex_idx out of range.
    let bad_idx = vec![BoneGroup {
        bone_id: 0,
        entries: vec![inf(9, 1.0)],
    }];
    assert!(doc.set_mesh_skinning(b"mesh_a", bad_idx).is_err());
    // Five influences on vertex 0.
    let too_many: Vec<BoneGroup> = (0..5u32)
        .map(|b| BoneGroup {
            bone_id: b,
            entries: vec![inf(0, 0.2)],
        })
        .collect();
    assert!(doc.set_mesh_skinning(b"mesh_a", too_many).is_err());
    assert_eq!(doc, before, "failed skinning edits must not mutate the doc");
    assert_eq!(doc.clear_mesh_skinning(b"mesh_a").unwrap(), 2);
    assert!(doc.mesh(b"mesh_a").unwrap().bone_groups.is_empty());

    // Bone parent setter: valid reparent, self, range, cycle.
    doc.set_bone_parent(b"skel_a", 1, -1).unwrap();
    assert_eq!(doc.skeleton(b"skel_a").unwrap().roots(), vec![0, 1]);
    doc.set_bone_parent(b"skel_a", 1, 0).unwrap();
    let before = doc.clone();
    assert!(doc.set_bone_parent(b"skel_a", 0, 0).is_err());
    assert!(doc.set_bone_parent(b"skel_a", 0, 9).is_err());
    assert!(doc.set_bone_parent(b"skel_a", 0, -2).is_err());
    assert!(doc.set_bone_parent(b"skel_a", 0, 1).is_err());
    assert!(doc.set_bone_parent(b"skel_a", 9, 0).is_err());
    assert!(doc.set_bone_parent(b"no_such", 0, -1).is_err());
    assert_eq!(doc, before, "failed bone edits must not mutate the doc");

    // Material assignment validates the name and round-trips.
    let mut doc2 = clean_doc();
    assert_eq!(write_brf(&doc2).unwrap(), baseline);
    assert!(doc2.set_mesh_material(b"mesh_a", b"").is_err());
    assert!(doc2.set_mesh_material(b"mesh_a", b"bad\0name").is_err());
    assert!(doc2.set_mesh_material(b"mesh_a", &[b'x'; 256]).is_err());
    assert!(doc2.set_mesh_material(b"no_such", b"mat_a").is_err());
    doc2.add_material(MaterialEntry::new(b"mat_b", 0, b"shader_std", b"tex_a"))
        .unwrap();
    doc2.set_mesh_material(b"mesh_a", b"mat_b").unwrap();
    assert_eq!(doc2.mesh(b"mesh_a").unwrap().material_raw, b"mat_b");
    let out = roundtrip_eq(&doc2);
    assert_eq!(parse_brf(&out).unwrap().meshes[0].material_name, "mat_b");
}

#[test]
fn writer_refuses_out_of_range_skin_refs_and_broken_skeleton_links() {
    // Out-of-range bone influence vertex_idx.
    let mut doc = clean_doc();
    doc.mesh_mut(b"mesh_a")
        .unwrap()
        .bone_groups
        .push(BoneGroup {
            bone_id: 0,
            entries: vec![BoneInfluence {
                vertex_idx: 9,
                weight_bits: 1.0f32.to_bits(),
            }],
        });
    let err = write_brf(&doc).unwrap_err();
    assert!(err.contains("vertex_idx 9") && err.contains("bone group"), "{err}");

    // Out-of-range skeleton parent.
    let mut doc = clean_doc();
    doc.skeleton_mut(b"skel_a").unwrap().bones[1].parent = 5;
    let err = write_brf(&doc).unwrap_err();
    assert!(err.contains("parent 5") && err.contains("outside"), "{err}");

    // Skeleton parent cycle.
    let mut doc = clean_doc();
    {
        let sk = doc.skeleton_mut(b"skel_a").unwrap();
        sk.bones[0].parent = 1;
        sk.bones[1].parent = 0;
    }
    let err = write_brf(&doc).unwrap_err();
    assert!(err.contains("cycle"), "{err}");

    // Multi-root forests and out-of-[0,1] weights remain writable raw data.
    let mut doc = clean_doc();
    doc.skeleton_mut(b"skel_a").unwrap().bones[1].parent = -1;
    doc.mesh_mut(b"mesh_a")
        .unwrap()
        .bone_groups
        .push(BoneGroup {
            bone_id: 0,
            entries: vec![BoneInfluence {
                vertex_idx: 0,
                weight_bits: (-0.07f32).to_bits(),
            }],
        });
    roundtrip_eq(&doc);
}

fn roundtrip_eq(doc: &BrfDoc) -> Vec<u8> {
    let bytes = write_brf(doc).expect("write_brf must succeed");
    let reparsed = parse_brf_lossless(&bytes).expect("serialized BRF must reparse");
    assert_eq!(&reparsed, doc);
    assert_eq!(write_brf(&reparsed).unwrap(), bytes);
    bytes
}

// ---------------------------------------------------------------------------
// Legacy anonymous bone record rejection (R9)
// ---------------------------------------------------------------------------

#[test]
fn legacy_anonymous_or_corrupt_bone_record_is_rejected_explicitly() {
    for (label, name_len_word) in [("zero", 0u32), ("legacy_axis_float", 1.0f32.to_bits())] {
        let mut w = W::new();
        w.tag_str("rfver ");
        w.u32(1);
        w.tag_str("skeleton");
        w.u32(1);
        w.tag_str("old_skel");
        w.u32(1); // one bone
        w.i32(-1); // parent
        // Modern record would store an rgltag name here; legacy records go
        // straight to floats (1.0 bits) or an empty length word.
        let err_at = w.0.len();
        w.u32(name_len_word);
        for _ in 0..12 {
            w.f32(0.0);
        }
        w.tag_str("end");
        let err = parse_brf_lossless(&w.done()).unwrap_err();
        assert!(
            err.contains("legacy") && err.contains("anonymous-bone"),
            "{label}: {err}"
        );
        assert!(err.contains(&format!("offset {err_at}")), "{label}: {err}");
    }

    // A 99-byte bone name is also outside OpenBRF's 1..=98 compatibility window.
    let mut w = W::new();
    w.tag_str("rfver ");
    w.u32(1);
    w.tag_str("skeleton");
    w.u32(1);
    w.tag_str("sk");
    w.u32(1);
    w.i32(-1);
    w.tag(&vec![b'x'; 99]);
    w.i32(0);
    for _ in 0..12 {
        w.f32(0.0);
    }
    w.tag_str("end");
    let err = parse_brf_lossless(&w.done()).unwrap_err();
    assert!(err.contains("legacy") && err.contains("1..=98"), "{err}");

    // A modern 98-byte bone name is accepted and round-trips.
    let mut w = W::new();
    w.tag_str("rfver ");
    w.u32(1);
    w.tag_str("skeleton");
    w.u32(1);
    w.tag_str("sk");
    w.u32(1);
    w.i32(-1);
    w.tag(&vec![b'x'; 98]);
    w.i32(1936);
    for _ in 0..12 {
        w.f32(0.0);
    }
    w.tag_str("end");
    let bytes = w.done();
    let doc = parse_brf_lossless(&bytes).unwrap();
    assert_eq!(doc.skeleton(b"sk").unwrap().bones[0].name_raw.len(), 98);
    assert_eq!(write_brf(&doc).unwrap(), bytes);
    // More than one rfver / value != 1 in a parsed real-shaped file is a
    // warning, not a parse error.
    let mut w = W::new();
    w.tag_str("rfver ");
    w.u32(2);
    w.tag_str("end");
    let doc = parse_brf_lossless(&w.done()).unwrap();
    assert_has(&validate_doc(&doc), "W_RFVER_VALUE");
}

// ---------------------------------------------------------------------------
// Native corpus audit (read-only, heavy/ignored)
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
#[ignore = "heavy: parses/validates/rewrites every .brf of the installed game read-only; run with -- --ignored --nocapture"]
fn native_brf_full_model_corpus_audit() {
    let existing: Vec<PathBuf> = resolve_scan_bases()
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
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

    let mut files_parsed = 0usize;
    let mut byte_identical = 0usize;
    let mut total_bytes = 0u64;
    let mut largest: (u64, PathBuf) = (0, PathBuf::new());
    let mut failures: Vec<String> = Vec::new();
    let mut totals = uw_studio::brf_model::BrfStats::default();
    let mut issue_counts: BTreeMap<(&'static str, Severity), usize> = BTreeMap::new();
    let mut issue_examples: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let mut files_with_issues = 0usize;
    let mut validation_error_examples: Vec<String> = Vec::new();

    for path in &found {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{}: read error: {e}", path.display()));
                continue;
            }
        };
        let len = bytes.len() as u64;
        let doc = match parse_brf_lossless(&bytes) {
            Ok(d) => d,
            Err(e) => {
                failures.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        files_parsed += 1;
        let issues = validate_doc(&doc);
        if !issues.is_empty() {
            files_with_issues += 1;
        }
        for issue in &issues {
            *issue_counts
                .entry((issue.code, issue.severity))
                .or_insert(0) += 1;
            let examples = issue_examples.entry(issue.code).or_default();
            if examples.len() < 3 {
                examples.push(format!("{}: {}", path.display(), issue.message));
            }
            if issue.is_error() && validation_error_examples.len() < 20 {
                validation_error_examples.push(format!("{}: {}", path.display(), issue.message));
            }
        }
        let st = doc.stats();
        totals.sections += st.sections;
        totals.textures += st.textures;
        totals.shaders += st.shaders;
        totals.shader_alternates += st.shader_alternates;
        totals.shader_options += st.shader_options;
        totals.materials += st.materials;
        totals.meshes += st.meshes;
        totals.mesh_positions += st.mesh_positions;
        totals.mesh_vertices += st.mesh_vertices;
        totals.mesh_triangles += st.mesh_triangles;
        totals.bone_groups += st.bone_groups;
        totals.bone_influences += st.bone_influences;
        totals.extra_frames += st.extra_frames;
        totals.skeletons += st.skeletons;
        totals.bones += st.bones;
        totals.animations += st.animations;
        totals.animation_bone_tracks += st.animation_bone_tracks;
        totals.animation_rotation_keys += st.animation_rotation_keys;
        totals.animation_root_keys += st.animation_root_keys;
        totals.bodies += st.bodies;
        totals.body_parts += st.body_parts;
        totals.body_polygons += st.body_polygons;

        match write_brf(&doc) {
            Ok(out) => {
                if out != bytes {
                    let first = out
                        .iter()
                        .zip(&bytes)
                        .position(|(a, b)| a != b)
                        .unwrap_or(0);
                    failures.push(format!(
                        "{}: byte mismatch at offset {first} (in {} out {})",
                        path.display(),
                        bytes.len(),
                        out.len()
                    ));
                } else {
                    byte_identical += 1;
                    total_bytes += len;
                    if len > largest.0 {
                        largest = (len, path.clone());
                    }
                }
            }
            Err(e) => failures.push(format!("{}: write error: {e}", path.display())),
        }
    }

    let error_count: usize = issue_counts
        .iter()
        .filter(|((_, sev), _)| *sev == Severity::Error)
        .map(|(_, n)| *n)
        .sum();
    eprintln!(
        "native_brf_full_model_corpus_audit: {} .brf found under {}; parsed: {files_parsed}; byte-identical: {byte_identical}; total {total_bytes} bytes; largest {} ({} bytes); failures: {}; validation errors: {error_count}; files with any diagnostic: {files_with_issues}",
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
    eprintln!(
        "stats: sections={} textures={} shaders={} (alternates={}, options={}) materials={} meshes={} positions={} vertices={} triangles={} bone_groups={} bone_influences={} extra_frames={} skeletons={} bones={} animations={} (tracks={}, rot_keys={}, root_keys={}) bodies={} (parts={}, polygons={})",
        totals.sections,
        totals.textures,
        totals.shaders,
        totals.shader_alternates,
        totals.shader_options,
        totals.materials,
        totals.meshes,
        totals.mesh_positions,
        totals.mesh_vertices,
        totals.mesh_triangles,
        totals.bone_groups,
        totals.bone_influences,
        totals.extra_frames,
        totals.skeletons,
        totals.bones,
        totals.animations,
        totals.animation_bone_tracks,
        totals.animation_rotation_keys,
        totals.animation_root_keys,
        totals.bodies,
        totals.body_parts,
        totals.body_polygons
    );
    eprintln!("issue histogram (code, severity, count):");
    for ((code, sev), count) in &issue_counts {
        eprintln!("  {code} {:?}: {count}", sev);
        if let Some(examples) = issue_examples.get(code) {
            for ex in examples {
                eprintln!("    e.g. {ex}");
            }
        }
    }
    for ex in &validation_error_examples {
        eprintln!("VALIDATION-ERROR {ex}");
    }
    for f in &failures {
        eprintln!("FAIL {f}");
    }
    assert!(
        failures.is_empty(),
        "{} file(s) failed corpus audit:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!(byte_identical, found.len());
    assert_eq!(
        error_count, 0,
        "real files should not produce structural validation errors: {}",
        validation_error_examples.join("\n")
    );
}
