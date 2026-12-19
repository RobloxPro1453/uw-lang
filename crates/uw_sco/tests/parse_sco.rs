//! Synthetic fixture tests for `uw_sco` (all bytes are produced in-test; no
//! real mod `.sco` files are copied into the repository).

use uw_sco::*;

fn u32w(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn i32w(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn f32w(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn tag(out: &mut Vec<u8>, s: &str) {
    u32w(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn identity() -> [f32; 9] {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
}

#[derive(Clone)]
struct ObjSpec {
    ty: u32,
    id: u32,
    unk: u32,
    pos: [f32; 3],
    tag: &'static str,
    v1: u32,
    v2: u32,
    scale: Option<[f32; 3]>,
    matrix: Option<[f32; 9]>,
}

impl ObjSpec {
    fn simple(ty: u32, id: u32, tag: &'static str) -> Self {
        ObjSpec {
            ty,
            id,
            unk: 0x0930_f6c4,
            pos: [1.5, -2.25, 0.75],
            tag,
            v1: 0,
            v2: 0,
            scale: None,
            matrix: None,
        }
    }
}

fn write_object(out: &mut Vec<u8>, version: ScoVersion, obj: &ObjSpec) {
    u32w(out, obj.ty);
    u32w(out, obj.id);
    u32w(out, obj.unk);
    for v in obj.matrix.unwrap_or_else(identity) {
        f32w(out, v);
    }
    for v in obj.pos {
        f32w(out, v);
    }
    if version == ScoVersion::V0 {
        f32w(out, 0.0);
        u32w(out, obj.v1);
        return;
    }
    tag(out, obj.tag);
    u32w(out, obj.v1);
    u32w(out, obj.v2);
    if version != ScoVersion::V2 {
        for v in obj.scale.unwrap_or([1.0, 1.0, 1.0]) {
            f32w(out, v);
        }
    }
}

fn build_magic(version: ScoVersion, objects: &[ObjSpec], ai: Option<&[u8]>, terrain: Option<&[u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    u32w(&mut out, SCO_MAGIC);
    u32w(&mut out, version.code());
    u32w(&mut out, objects.len() as u32);
    for obj in objects {
        write_object(&mut out, version, obj);
    }
    if let Some(ai) = ai {
        out.extend_from_slice(ai);
    }
    if let Some(t) = terrain {
        out.extend_from_slice(t);
    }
    out
}

fn build_v0(objects: &[ObjSpec]) -> Vec<u8> {
    let mut out = Vec::new();
    u32w(&mut out, objects.len() as u32);
    for obj in objects {
        write_object(&mut out, ScoVersion::V0, obj);
    }
    out
}

fn ai_section(
    verts: &[[f32; 3]],
    edges: &[[i32; 5]],
    faces: &[(Vec<u32>, Vec<u32>, u32, Option<u32>)],
) -> Vec<u8> {
    let mut content = Vec::new();
    u32w(&mut content, verts.len() as u32);
    for v in verts {
        for c in v {
            f32w(&mut content, *c);
        }
    }
    u32w(&mut content, edges.len() as u32);
    for e in edges {
        for v in e {
            i32w(&mut content, *v);
        }
    }
    u32w(&mut content, faces.len() as u32);
    for (vs, es, hm, extra) in faces {
        u32w(&mut content, vs.len() as u32);
        for v in vs {
            u32w(&mut content, *v);
        }
        for e in es {
            u32w(&mut content, *e);
        }
        u32w(&mut content, *hm);
        if let Some(x) = extra {
            u32w(&mut content, *x);
        }
    }
    let mut out = Vec::new();
    u32w(&mut out, content.len() as u32);
    out.extend_from_slice(&content);
    out
}

enum RawLayer {
    /// spec, name, enabled, raw RLE payload (None = no payload)
    Known(i32, &'static str, u32, Option<Vec<u8>>),
    Unknown(i32, &'static str, u32),
}

fn terrain_section(w: u32, h: u32, layers: &[RawLayer]) -> Vec<u8> {
    let mut content = Vec::new();
    u32w(&mut content, layers.len() as u32);
    u32w(&mut content, w);
    u32w(&mut content, h);
    for layer in layers {
        match layer {
            RawLayer::Known(spec, name, enabled, payload) => {
                i32w(&mut content, *spec);
                tag(&mut content, name);
                u32w(&mut content, *enabled);
                if let Some(p) = payload {
                    content.extend_from_slice(p);
                }
            }
            RawLayer::Unknown(spec, name, enabled) => {
                i32w(&mut content, *spec);
                tag(&mut content, name);
                u32w(&mut content, *enabled);
            }
        }
    }
    let mut out = Vec::new();
    u32w(&mut out, TERRAIN_MAGIC);
    u32w(&mut out, content.len() as u32);
    out.extend_from_slice(&content);
    out
}

fn rle_block_header(rle: u32, elems: Option<u32>) -> Vec<u8> {
    let mut out = Vec::new();
    u32w(&mut out, rle);
    if let Some(e) = elems {
        u32w(&mut out, e);
    }
    out
}

fn sample_v4() -> Vec<u8> {
    let mut prop = ObjSpec::simple(0, 17, "spr_camp_tent_a");
    prop.scale = Some([1.0, -1.0, 1.0]);
    let entry = ObjSpec::simple(1, 0, "");
    let plant = ObjSpec::simple(4, 5, "flr_birch");
    let verts = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 4.0, 0.5], [0.0, 4.0, 0.5]];
    let edges = [
        [-1, 0, 1, -1, -1],
        [1, 1, 2, 0, -10000],
        [1, 2, 3, 0, -10000],
        [-1, 3, 0, -1, -1],
    ];
    let faces = [(vec![0, 1, 2, 3], vec![0, 1, 2, 3], 1, Some(0))];
    let ai = ai_section(&verts, &edges, &faces);
    let terrain = terrain_section(109, 109, &[]);
    build_magic(ScoVersion::V4, &[prop, entry, plant], Some(&ai), Some(&terrain))
}

#[test]
fn v0_objects_parse_without_magic() {
    let mut a = ObjSpec::simple(1, 0, "");
    a.pos = [0.5, 1.5, 2.5];
    a.v1 = 7;
    let mut b = ObjSpec::simple(1, 0, "");
    b.pos = [3.25, -4.0, 0.0];
    b.v1 = 8;
    let bytes = build_v0(&[a, b]);
    assert_eq!(bytes.len(), 4 + 2 * 68);
    let file = parse_sco(&bytes);
    assert_eq!(file.detected, Detect::V0);
    assert_eq!(file.version, Some(ScoVersion::V0));
    assert_eq!(file.objects.len(), 2);
    assert_eq!(file.object_count_raw, 2);
    assert_eq!(file.objects[0].pos, [0.5, 1.5, 2.5]);
    assert_eq!(file.objects[0].pos_w_v0, Some(0.0));
    assert_eq!(file.objects[0].variation_1, 7);
    assert_eq!(file.objects[0].variation_2, None);
    assert_eq!(file.objects[0].scale, None);
    assert!(!file.objects[0].has_tag);
    assert!(file.objects[0].tag_raw.is_empty());
    assert_eq!(file.objects[0].unk, 0x0930_f6c4);
    assert_eq!(file.objects_span, (4, bytes.len()));
    assert!(file.ai_mesh.is_none());
    assert!(file.terrain.is_none());
    assert_eq!(file.tail_bytes, 0);
}

#[test]
fn v0_truncated_binary_is_malformed_but_text_is_not_sco() {
    let bytes = build_v0(&[ObjSpec::simple(1, 0, "")]);
    let cut = &bytes[..bytes.len() - 10];
    let file = parse_sco(cut);
    assert!(matches!(file.detected, Detect::Malformed { .. }));
    assert!(file.findings.iter().any(|f| f.code == "SCO-E-TRUNCATED"));

    let text = b"UW SAL-D05 TEST DATA - this is not a binary scene file\n";
    let file = parse_sco(text);
    assert!(matches!(file.detected, Detect::NotSco { .. }));
    assert_eq!(file.detected.kind(), "not_sco");
    assert!(file.objects.is_empty());
}

#[test]
fn v2_objects_have_tag_and_variation_two_but_no_scale() {
    let mut a = ObjSpec::simple(0, 17, "spr_Gate");
    a.v1 = 3;
    a.v2 = 9;
    let b = ObjSpec::simple(5, 0, "");
    let bytes = build_magic(ScoVersion::V2, &[a, b], None, None);
    let file = parse_sco(&bytes);
    assert_eq!(file.detected, Detect::V2);
    assert_eq!(file.objects.len(), 2);
    assert_eq!(file.objects[0].tag_lossy(), "spr_Gate");
    assert_eq!(file.objects[0].variation_1, 3);
    assert_eq!(file.objects[0].variation_2, Some(9));
    assert_eq!(file.objects[0].scale, None);
    assert_eq!(file.objects[0].effective_scale(), [1.0, 1.0, 1.0]);
    assert_eq!(file.objects[0].raw_len, 72 + 8);
    assert!(file.ai_mesh.is_none());
    assert!(file.terrain.is_none());
    assert_eq!(file.tail_bytes, 0);
    assert!(file.is_parseable());
}

#[test]
fn v2_terrain_decodes_u8_elevation_and_color_layers() {
    // 3x2 = 6 cells.
    let mut u8_payload = Vec::new();
    u8_payload.extend(rle_block_header(1, Some(2)));
    u8_payload.extend_from_slice(&[10u8, 20]);
    u8_payload.extend(rle_block_header(1, Some(2)));
    u8_payload.extend_from_slice(&[30u8, 40]);

    // 6 f32 cells: two values at positions 0,1 then rest default 0.0.
    let elev_payload = {
        let mut p = Vec::new();
        u32w(&mut p, 0);
        u32w(&mut p, 2);
        f32w(&mut p, -1.5);
        f32w(&mut p, 2.25);
        u32w(&mut p, 4);
        p
    };

    // Color: one empty (white hypothesis), one explicit value, four empty.
    let color_payload = {
        let mut p = Vec::new();
        u32w(&mut p, 1);
        u32w(&mut p, 1);
        u32w(&mut p, 0x0011_2233);
        u32w(&mut p, 4);
        p
    };

    let layers = vec![
        RawLayer::Known(2, "turf", 1, Some(u8_payload)),
        RawLayer::Known(-7793, "ground_elevation", 1, Some(elev_payload)),
        RawLayer::Known(-12565, "ground_leveling", 1, Some(color_payload)),
        RawLayer::Known(4, "snow", 0, None),
    ];
    let terrain = terrain_section(3, 2, &layers);
    let bytes = build_magic(ScoVersion::V2, &[ObjSpec::simple(1, 0, "")], None, Some(&terrain));
    let file = parse_sco(&bytes);
    assert_eq!(file.detected, Detect::V2);
    assert_eq!(file.tail_bytes, 0);
    let t = file.terrain.as_ref().expect("terrain");
    assert_eq!((t.width, t.height), (3, 2));
    assert!(!t.opaque);
    assert_eq!(t.layers.len(), 4);
    assert_eq!(t.layers[0].kind, LayerKind::U8);
    assert_eq!(
        t.layers[0].cells,
        Some(LayerCells::U8(vec![0, 10, 20, 0, 30, 40]))
    );
    assert_eq!(t.layers[1].kind, LayerKind::F32Elevation);
    match t.layers[1].cells.as_ref().unwrap() {
        LayerCells::F32(v) => assert_eq!(v, &vec![-1.5, 2.25, 0.0, 0.0, 0.0, 0.0]),
        _ => panic!("wrong elevation cells"),
    }
    assert_eq!(t.layers[2].kind, LayerKind::U32Color);
    assert_eq!(
        t.layers[2].cells,
        Some(LayerCells::U32(vec![
            COLOR_DEFAULT_HINT,
            0x0011_2233,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF
        ]))
    );
    assert_eq!(t.layers[3].enabled, 0);
    assert_eq!(t.layers[3].cells, None);
    assert!(file.findings.iter().any(|f| f.code == "SCO-W-COLOR-UNVERIFIED"));
}

#[test]
fn v3_scale_parsed_and_terrain_flagged_suspect() {
    let mut a = ObjSpec::simple(2, 4, "itm_sword");
    a.scale = Some([1.25, 0.5, -0.75]);
    let terrain = terrain_section(2, 2, &[RawLayer::Known(2, "turf", 0, None)]);
    let bytes = build_magic(ScoVersion::V3, &[a], None, Some(&terrain));
    let file = parse_sco(&bytes);
    assert_eq!(file.detected, Detect::V3);
    assert_eq!(file.version, Some(ScoVersion::V3));
    assert_eq!(file.objects[0].scale, Some([1.25, 0.5, -0.75]));
    assert!(file.ai_mesh.is_none());
    assert!(file.findings.iter().any(|f| f.code == "SCO-W-V3-TERRAIN"));
    assert!(file.terrain.is_some());
    // Negative scale is info only and read-only data stays intact.
    assert_eq!(file.negative_scale_count(), 1);
    assert!(file.findings.iter().any(|f| f.code == "SCO-I-NEG-SCALE"));
}

#[test]
fn v4_full_fixture_objects_ai_and_empty_terrain_header() {
    let bytes = sample_v4();
    let file = parse_sco(&bytes);
    assert_eq!(file.detected, Detect::V4);
    assert_eq!(file.version, Some(ScoVersion::V4));
    assert_eq!(file.objects.len(), 3);
    assert_eq!(file.objects[0].unk, 0x0930_f6c4);
    assert_eq!(file.objects[0].tag_lossy(), "spr_camp_tent_a");
    assert_eq!(file.objects[0].scale, Some([1.0, -1.0, 1.0]));
    assert_eq!(file.tail_bytes, 0);
    let ai = file.ai_mesh.as_ref().expect("ai");
    assert_eq!(ai.vertices.len(), 4);
    assert_eq!(ai.edges.len(), 4);
    assert_eq!(ai.faces.len(), 1);
    assert_eq!(ai.faces[0].vertex_indices, vec![0, 1, 2, 3]);
    assert_eq!(ai.faces[0].has_more, 1);
    assert_eq!(ai.faces[0].extra, Some(0));
    assert_eq!(ai.edge_encoding(), "mixed");
    assert!(file.findings.iter().any(|f| f.code == "SCO-I-AI-FC-MINUS-ONE"));
    assert!(file.findings.iter().any(|f| f.code == "SCO-I-AI-HASMORE"));
    let t = file.terrain.as_ref().expect("terrain");
    assert_eq!((t.width, t.height), (109, 109));
    assert!(t.layers.is_empty());
    assert!(file.findings.iter().any(|f| f.code == "SCO-I-TERRAIN-EMPTY"));
    assert_eq!(file.type_counts().prop, 1);
    assert_eq!(file.type_counts().entry, 1);
    assert_eq!(file.type_counts().plant, 1);
    assert_eq!(file.objects_span.0, 12);
    assert!(file.ai_span.is_some());
    assert!(file.terrain_span.is_some());
}

#[test]
fn malformed_headers_and_counters_never_panic() {
    // Header cut after magic.
    let f = parse_sco(&SCO_MAGIC.to_le_bytes());
    assert!(matches!(f.detected, Detect::Malformed { .. }));
    // Unsupported version.
    let mut b = Vec::new();
    u32w(&mut b, SCO_MAGIC);
    u32w(&mut b, 5);
    let f = parse_sco(&b);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-VERSION"));
    // Huge object count with a tiny file must fail before allocation.
    let mut b = Vec::new();
    u32w(&mut b, SCO_MAGIC);
    u32w(&mut b, 4);
    u32w(&mut b, 0xFFFF_FFFF);
    let f = parse_sco(&b);
    assert!(matches!(f.detected, Detect::Malformed { .. }));
    assert!(f.objects.is_empty());
    // Tag length that runs past EOF.
    let mut b = Vec::new();
    u32w(&mut b, SCO_MAGIC);
    u32w(&mut b, 2);
    u32w(&mut b, 1);
    u32w(&mut b, 0);
    u32w(&mut b, 0);
    u32w(&mut b, 0);
    for _ in 0..12 {
        f32w(&mut b, 0.0);
    }
    u32w(&mut b, 0x7FFF_FFFF);
    let f = parse_sco(&b);
    assert!(matches!(f.detected, Detect::Malformed { .. }));
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-TAG-LEN" || x.code == "SCO-E-TRUNCATED"));
    // Empty input is not SCO.
    assert!(matches!(parse_sco(&[]).detected, Detect::NotSco { .. }));
}

#[test]
fn malformed_v4_ai_variants() {
    let base = build_magic(ScoVersion::V4, &[ObjSpec::simple(1, 0, "")], None, None);
    let f = parse_sco(&base);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-AI-TRUNC"));

    // section_size larger than the file.
    let mut bad = base.clone();
    let mut ai = ai_section(&[[0.0, 0.0, 0.0]], &[], &[]);
    ai[0..4].copy_from_slice(&9999u32.to_le_bytes());
    bad.extend_from_slice(&ai);
    let f = parse_sco(&bad);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-AI-SIZE"));

    // Face corner count above the safety bound.
    let mut ai = Vec::new();
    let mut content = Vec::new();
    u32w(&mut content, 0); // vc
    u32w(&mut content, 0); // ec
    u32w(&mut content, 1); // fc
    u32w(&mut content, 5000); // k
    u32w(&mut content, 0); // enough remaining bytes for the minimum face size check
    u32w(&mut ai, content.len() as u32);
    ai.extend_from_slice(&content);
    let mut bytes = build_magic(ScoVersion::V4, &[], None, None);
    bytes.extend_from_slice(&ai);
    let f = parse_sco(&bytes);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-AI-K"));

    // Extra bytes inside the declared AI section.
    let mut ai = ai_section(&[[0.0, 0.0, 0.0]], &[], &[]);
    ai.push(0);
    let size = u32::from_le_bytes([ai[0], ai[1], ai[2], ai[3]]);
    ai[0..4].copy_from_slice(&(size + 1).to_le_bytes());
    let mut bytes = build_magic(ScoVersion::V4, &[], None, None);
    bytes.extend_from_slice(&ai);
    let f = parse_sco(&bytes);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-AI-SIZE"));
}

#[test]
fn malformed_terrain_and_rle_errors() {
    let ai = ai_section(&[], &[], &[]);
    // RLE overrun: claims to skip more cells than exist.
    let bad = terrain_section(
        2,
        2,
        &[RawLayer::Known(2, "turf", 1, Some(rle_block_header(5, None)))],
    );
    let bytes = build_magic(ScoVersion::V4, &[], Some(&ai), Some(&bad));
    let f = parse_sco(&bytes);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-RLE-OVERRUN"));

    // RLE stall: zero progress.
    let bad = terrain_section(
        2,
        2,
        &[RawLayer::Known(2, "turf", 1, Some(rle_block_header(0, Some(0))))],
    );
    let bytes = build_magic(ScoVersion::V4, &[], Some(&ai), Some(&bad));
    let f = parse_sco(&bytes);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-RLE-STALL"));

    // Section size larger than the file.
    let mut bad = terrain_section(2, 2, &[]);
    bad[4..8].copy_from_slice(&5000u32.to_le_bytes());
    let bytes = build_magic(ScoVersion::V4, &[], Some(&ai), Some(&bad));
    let f = parse_sco(&bytes);
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-TERRAIN-SIZE"));
}

#[test]
fn unknown_layer_index_makes_terrain_opaque_not_broken_objects() {
    let ai = ai_section(&[], &[], &[]);
    let terrain = terrain_section(
        2,
        2,
        &[
            RawLayer::Known(2, "turf", 1, Some(rle_block_header(4, None))),
            RawLayer::Unknown(-999, "mystery", 1),
        ],
    );
    let bytes = build_magic(
        ScoVersion::V4,
        &[ObjSpec::simple(1, 0, "")],
        Some(&ai),
        Some(&terrain),
    );
    let f = parse_sco(&bytes);
    assert_eq!(f.detected, Detect::V4);
    assert_eq!(f.objects.len(), 1);
    let t = f.terrain.as_ref().expect("terrain");
    assert!(t.opaque);
    assert!(f.findings.iter().any(|x| x.code == "SCO-W-TERRAIN-OPAQUE"));
}

#[test]
fn semantic_findings_zero_scale_unknown_type_empty_tag() {
    let ai = ai_section(&[], &[], &[]);
    let mut zero = ObjSpec::simple(0, 0, "");
    zero.scale = Some([1.0, 0.0, 1.0]);
    let unknown = ObjSpec::simple(7, 3, "odd");
    let bytes = build_magic(ScoVersion::V4, &[zero, unknown], Some(&ai), None);
    let f = parse_sco(&bytes);
    assert_eq!(f.detected, Detect::V4);
    assert!(f.has_structural_error());
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-SCALE-ZERO" && x.object_index == Some(0)));
    assert!(f.findings.iter().any(|x| x.code == "SCO-W-TYPE-UNKNOWN" && x.object_index == Some(1)));
    assert!(f.findings.iter().any(|x| x.code == "SCO-W-TAG-EMPTY"));
    assert!(f.findings.iter().any(|x| x.code == "SCO-W-PROP-ID-ZERO"));
}

#[test]
fn too_large_is_refused_with_diagnostic() {
    let f = ScoFile::too_large(MAX_SCO_BYTES + 1);
    assert!(matches!(f.detected, Detect::Malformed { .. }));
    assert!(f.findings.iter().any(|x| x.code == "SCO-E-TOO-LARGE"));
    assert!(!f.is_parseable());
}

#[test]
fn every_prefix_and_deterministic_mutations_never_panic() {
    let fixtures = [
        build_v0(&[ObjSpec::simple(1, 0, ""), ObjSpec::simple(1, 0, "")]),
        build_magic(
            ScoVersion::V2,
            &[ObjSpec::simple(0, 3, "spr_a")],
            None,
            Some(&terrain_section(
                2,
                2,
                &[RawLayer::Known(2, "turf", 1, Some(rle_block_header(4, None)))],
            )),
        ),
        sample_v4(),
    ];
    for fixture in &fixtures {
        for len in 0..fixture.len() {
            let _ = parse_sco(&fixture[..len]);
        }
        let mut seed = 0x1234_5678u32;
        for _ in 0..300 {
            let mut mutated = fixture.clone();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let idx = (seed as usize) % mutated.len();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            mutated[idx] ^= (seed >> 24) as u8;
            let _ = parse_sco(&mutated);
        }
    }
}

#[test]
fn unknown_positive_spec_is_opaque_too() {
    let ai = ai_section(&[], &[], &[]);
    let terrain = terrain_section(2, 2, &[RawLayer::Known(42, "weird", 1, Some(vec![0; 8]))]);
    let bytes = build_magic(ScoVersion::V4, &[], Some(&ai), Some(&terrain));
    let f = parse_sco(&bytes);
    assert_eq!(f.detected, Detect::V4);
    assert!(f.terrain.as_ref().unwrap().opaque);
    assert!(f.findings.iter().any(|x| x.code == "SCO-W-TERRAIN-OPAQUE"));
}
