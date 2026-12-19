//! Synthetic writer/edit tests for `uw_sco` (S19b). Every byte is produced
//! in-test; no real mod files are copied into the repository.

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

fn build_magic(
    version: ScoVersion,
    objects: &[ObjSpec],
    ai: Option<&[u8]>,
    terrain: Option<&[u8]>,
) -> Vec<u8> {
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

fn u8_payload() -> Vec<u8> {
    // 3x2: cells [0, 10, 20, 0, 30, 40]
    let mut p = Vec::new();
    u32w(&mut p, 1);
    u32w(&mut p, 2);
    p.extend_from_slice(&[10u8, 20]);
    u32w(&mut p, 1);
    u32w(&mut p, 2);
    p.extend_from_slice(&[30u8, 40]);
    p
}

fn elev_payload() -> Vec<u8> {
    // 3x2: [-1.5, 2.25, 0, 0, 0, 0]
    let mut p = Vec::new();
    u32w(&mut p, 0);
    u32w(&mut p, 2);
    f32w(&mut p, -1.5);
    f32w(&mut p, 2.25);
    u32w(&mut p, 4);
    p
}

fn color_payload() -> Vec<u8> {
    // 3x2: [white, 0x00112233, white, white, white, white]
    let mut p = Vec::new();
    u32w(&mut p, 1);
    u32w(&mut p, 1);
    u32w(&mut p, 0x0011_2233);
    u32w(&mut p, 4);
    p
}

fn sample_ai() -> Vec<u8> {
    let verts = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 4.0, 0.5], [0.0, 4.0, 0.5]];
    let edges = [
        [-1, 0, 1, -1, -1],
        [1, 1, 2, 0, -10000],
        [1, 2, 3, 0, -10000],
        [-1, 3, 0, -1, -1],
    ];
    let faces = [(vec![0, 1, 2, 3], vec![0, 1, 2, 3], 1, Some(0))];
    ai_section(&verts, &edges, &faces)
}

fn sample_terrain() -> Vec<u8> {
    terrain_section(
        3,
        2,
        &[
            RawLayer::Known(2, "turf", 1, Some(u8_payload())),
            RawLayer::Known(-7793, "ground_elevation", 1, Some(elev_payload())),
            RawLayer::Known(-12565, "ground_leveling", 1, Some(color_payload())),
            RawLayer::Known(4, "snow", 0, None),
        ],
    )
}

fn sample_v4() -> Vec<u8> {
    let mut prop = ObjSpec::simple(0, 17, "spr_camp_tent_a");
    prop.scale = Some([1.0, -1.0, 1.0]);
    let entry = ObjSpec::simple(1, 0, "");
    let plant = ObjSpec::simple(4, 5, "flr_birch");
    build_magic(
        ScoVersion::V4,
        &[prop, entry, plant],
        Some(&sample_ai()),
        Some(&sample_terrain()),
    )
}

fn sample_v2() -> Vec<u8> {
    let mut a = ObjSpec::simple(0, 3, "spr_Gate");
    a.v1 = 3;
    a.v2 = 9;
    let b = ObjSpec::simple(5, 0, "");
    let terrain = terrain_section(
        3,
        2,
        &[
            RawLayer::Known(2, "turf", 1, Some(u8_payload())),
            RawLayer::Known(-12565, "ground_leveling", 1, Some(color_payload())),
        ],
    );
    build_magic(ScoVersion::V2, &[a, b], None, Some(&terrain))
}

fn sample_v3() -> Vec<u8> {
    let mut a = ObjSpec::simple(2, 4, "itm_sword");
    a.scale = Some([1.25, 0.5, 0.75]);
    build_magic(ScoVersion::V3, &[a], None, None)
}

fn diff_positions(a: &[u8], b: &[u8]) -> Vec<usize> {
    a.iter()
        .zip(b.iter())
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .map(|(i, _)| i)
        .collect()
}

// ---------------------------------------------------------------------------
// Golden byte-identity
// ---------------------------------------------------------------------------

#[test]
fn unchanged_documents_write_byte_identical() {
    for (name, bytes) in [
        ("v2", sample_v2()),
        ("v3", sample_v3()),
        ("v4", sample_v4()),
    ] {
        let doc = EditDoc::from_bytes(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let out = doc.build_candidate().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(out, bytes, "{name}: unchanged document must be byte-identical");
    }
}

#[test]
fn zero_layer_header_and_opaque_terrain_and_empty_ai_survive() {
    // 0-layer terrain header (20 bytes) + non-empty AI with has_more / fc=-1.
    let empty_terrain = terrain_section(109, 109, &[]);
    let bytes = build_magic(
        ScoVersion::V4,
        &[ObjSpec::simple(1, 0, "")],
        Some(&sample_ai()),
        Some(&empty_terrain),
    );
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    doc.set_positions(&[0], Some([9.0, 8.0, 7.0]), None).unwrap();
    assert_eq!(doc.objects()[0].pos, [9.0, 8.0, 7.0]);
    let out = doc.build_candidate().unwrap();
    assert_eq!(&out[out.len() - empty_terrain.len()..], &empty_terrain[..]);
    let parsed = parse_sco(&out);
    assert!(parsed.findings.iter().any(|f| f.code == "SCO-I-TERRAIN-EMPTY"));
    let ai = parsed.ai_mesh.as_ref().unwrap();
    assert_eq!(ai.edges[0][0], -1);
    assert_eq!(ai.faces[0].has_more, 1);
    assert_eq!(ai.faces[0].extra, Some(0));
    let ai_raw = sample_ai();
    assert_eq!(&out[out.len() - empty_terrain.len() - ai_raw.len()..out.len() - empty_terrain.len()], &ai_raw[..]);
    assert_eq!(parsed.objects[0].pos, [9.0, 8.0, 7.0]);

    // Opaque unknown layer: whole terrain section stays raw.
    let opaque = terrain_section(
        2,
        2,
        &[
            RawLayer::Known(2, "turf", 1, Some(u32w_bytes(4))),
            RawLayer::Unknown(-999, "mystery", 1),
        ],
    );
    let bytes = build_magic(
        ScoVersion::V4,
        &[ObjSpec::simple(1, 0, ""), ObjSpec::simple(1, 0, "")],
        Some(&sample_ai()),
        Some(&opaque),
    );
    let doc0 = EditDoc::from_bytes(&bytes).unwrap();
    assert!(doc0.terrain_opaque());
    let mut doc = doc0.clone();
    doc.set_fields(&[1], &FieldPatch { variation_1: Some(42), ..Default::default() }).unwrap();
    let out = doc.build_candidate().unwrap();
    assert_eq!(&out[out.len() - opaque.len()..], &opaque[..]);
}

fn u32w_bytes(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

// ---------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------

#[test]
fn v0_not_sco_malformed_tail_and_structural_errors_are_refused() {
    // v0
    let mut v0 = Vec::new();
    u32w(&mut v0, 1);
    u32w(&mut v0, 1);
    u32w(&mut v0, 0);
    u32w(&mut v0, 0);
    for v in identity() {
        f32w(&mut v0, v);
    }
    for v in [1.0f32, 2.0, 3.0, 0.0] {
        f32w(&mut v0, v);
    }
    u32w(&mut v0, 7);
    assert_eq!(EditDoc::from_bytes(&v0).err().unwrap().code, "SCO-E-READONLY-V0");

    // text stub
    let stub = b"UW SAL-D05 TEST DATA - not a binary scene file";
    assert_eq!(EditDoc::from_bytes(stub).err().unwrap().code, "SCO-E-NOT-SCO");

    // truncated magic header
    assert_eq!(
        EditDoc::from_bytes(&[0x33, 0xfd, 0xff, 0xff, 4, 0]).err().unwrap().code,
        "SCO-E-TRUNCATED"
    );

    // tail bytes after terrain
    let mut with_tail = sample_v4();
    with_tail.extend_from_slice(&[1, 2, 3]);
    let err = EditDoc::from_bytes(&with_tail).err().unwrap();
    assert_eq!(err.code, "SCO-E-READONLY-TAIL");
    let parsed = parse_sco(&with_tail);
    assert!(parsed.tail_bytes > 0);
    // Parsed tail is visible as a warning; editing stays closed.
    assert!(parsed.is_parseable());

    // structural error in an object (zero scale) closes editing.
    let mut zero = ObjSpec::simple(0, 0, "");
    zero.scale = Some([1.0, 0.0, 1.0]);
    let bytes = build_magic(ScoVersion::V4, &[zero], Some(&ai_section(&[], &[], &[])), None);
    let err = EditDoc::from_bytes(&bytes).err().unwrap();
    assert_eq!(err.code, "SCO-E-SCALE-ZERO");
}

// ---------------------------------------------------------------------------
// Single-field edits touch only the target bytes
// ---------------------------------------------------------------------------

#[test]
fn single_field_change_touches_only_target_object_bytes() {
    let bytes = sample_v4();
    let doc0 = EditDoc::from_bytes(&bytes).unwrap();
    let obj1 = doc0.objects()[1].clone();
    assert_eq!(obj1.uid, 1);
    let mut doc = doc0.clone();
    let new_x = 11.123_456_f32;
    doc.set_positions(&[1], Some([new_x, obj1.pos[1], obj1.pos[2]]), None).unwrap();
    let out = doc.build_candidate().unwrap();
    assert_eq!(out.len(), bytes.len());
    let diffs = diff_positions(&bytes, &out);
    // pos.x sits at raw_offset + 12 + 36 + 0.
    let pos_x = obj1.raw_offset_hint(&bytes, &parsed_first_index(&bytes, 1));
    assert!(!diffs.is_empty());
    for &d in &diffs {
        assert!((pos_x..pos_x + 4).contains(&d), "diff outside pos.x at {d}");
    }
    assert_eq!(&out[pos_x..pos_x + 4], &new_x.to_le_bytes());
    let parsed = parse_sco(&out);
    assert_eq!(parsed.objects[1].pos, [new_x, obj1.pos[1], obj1.pos[2]]);
    // Everything after the edited record is byte-identical.
    let ai_start = parsed.ai_span.unwrap().0;
    assert_eq!(&out[ai_start..], &bytes[ai_start..]);
    // Header version unchanged.
    assert_eq!(&out[0..8], &bytes[0..8]);
}

trait RawHint {
    fn raw_offset_hint(&self, bytes: &[u8], parsed: &MissionObject) -> usize;
}
impl RawHint for EditObject {
    fn raw_offset_hint(&self, _bytes: &[u8], parsed: &MissionObject) -> usize {
        parsed.raw_offset + 48
    }
}
fn parsed_first_index(bytes: &[u8], i: usize) -> MissionObject {
    parse_sco(bytes).objects[i].clone()
}

#[test]
fn v2_and_v3_versions_are_preserved_on_edit() {
    // v2: variation edit keeps version 2 and record size 72+tag.
    let v2 = sample_v2();
    let mut doc = EditDoc::from_bytes(&v2).unwrap();
    assert_eq!(doc.version(), ScoVersion::V2);
    let p0 = parse_sco(&v2).objects[0].clone();
    doc.set_fields(
        &[0],
        &FieldPatch { variation_2: Some(77), ..Default::default() },
    )
    .unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.version, Some(ScoVersion::V2));
    assert_eq!(parsed.objects[0].variation_2, Some(77));
    assert_eq!(parsed.objects[0].scale, None);
    assert_eq!(parsed.objects[0].raw_len, 72 + p0.tag_raw.len());
    let diffs = diff_positions(&v2, &out);
    let v2_off = p0.raw_offset + 60 + 4 + p0.tag_raw.len() + 4;
    assert!(!diffs.is_empty());
    for &d in &diffs {
        assert!((v2_off..v2_off + 4).contains(&d), "diff outside variation_2 at {d}");
    }
    assert_eq!(&out[v2_off..v2_off + 4], &77u32.to_le_bytes());
    // terrain untouched
    let t0 = parse_sco(&v2).terrain_span.unwrap();
    let t1 = parsed.terrain_span.unwrap();
    assert_eq!(&out[t1.0..t1.1], &v2[t0.0..t0.1]);

    // v3: scale edit keeps version 3.
    let v3 = sample_v3();
    let mut doc = EditDoc::from_bytes(&v3).unwrap();
    doc.set_scale(&[0], [2.0, 0.5, 0.75]).unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.version, Some(ScoVersion::V3));
    assert_eq!(parsed.objects[0].scale, Some([2.0, 0.5, 0.75]));
    assert!(parsed.ai_mesh.is_none());
    // header and first 12 bytes identical
    assert_eq!(&out[..12], &v3[..12]);
    // Only the first scale component bytes differ (unchanged components keep bits).
    let o3 = &parse_sco(&v3).objects[0];
    let off = o3.raw_offset + o3.raw_len - 12;
    let diffs = diff_positions(&v3, &out);
    assert!(!diffs.is_empty());
    for &d in &diffs {
        assert!((off..off + 4).contains(&d), "diff outside scale.x at {d}");
    }
    assert_eq!(&out[off..off + 4], &2.0f32.to_le_bytes());

    // v4: edit keeps version 4 and AI/terrain raw.
    let v4 = sample_v4();
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    let ai_span = parse_sco(&v4).ai_span.unwrap();
    let t_span = parse_sco(&v4).terrain_span.unwrap();
    doc.rotate(&[1], RotationAxis::Y, 30.0).unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.version, Some(ScoVersion::V4));
    assert_eq!(&out[parsed.ai_span.unwrap().0..parsed.ai_span.unwrap().1], &v4[ai_span.0..ai_span.1]);
    assert_eq!(&out[parsed.terrain_span.unwrap().0..parsed.terrain_span.unwrap().1], &v4[t_span.0..t_span.1]);
    // untouched objects stay raw
    let p0 = parse_sco(&v4).objects[0].raw_offset;
    let p1 = parse_sco(&v4).objects[1].raw_offset;
    assert_eq!(&out[p0..p1], &v4[p0..p1]);
}

#[test]
fn unk_is_never_invented_and_new_objects_inherit_file_unk() {
    let bytes = sample_v4();
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert_eq!(doc.file_unk(), Some(0x0930_f6c4));
    let spec = AddObjectSpec {
        type_raw: 0,
        id: 42,
        pos: [5.0, 6.0, 7.0],
        matrix: identity(),
        tag_raw: b"spr_yeni".to_vec(),
        variation_1: 1,
        variation_2: 2,
        scale: Some([1.5, 1.5, 1.5]),
        allow_unk_zero: false,
    };
    let uid = doc.add_object(&spec).unwrap();
    assert_eq!(uid, 3);
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.objects.len(), 4);
    assert_eq!(parsed.objects[3].unk, 0x0930_f6c4);
    assert_ne!(parsed.objects[3].unk, 0x1337);
    assert_eq!(parsed.objects[3].pos, [5.0, 6.0, 7.0]);
    assert_eq!(parsed.objects[3].scale, Some([1.5, 1.5, 1.5]));
    assert_eq!(parsed.objects[3].tag_lossy(), "spr_yeni");
    assert_eq!(parsed.objects[3].variation_2, Some(2));
    assert_eq!(parsed.version, Some(ScoVersion::V4));
    // Original three object records remain untouched in the output (only the
    // object count at bytes 8..12 and the appended record differ).
    let p_end = parsed.objects[3].raw_offset;
    let orig_end = parse_sco(&bytes).ai_span.unwrap().0;
    assert_eq!(&out[12..p_end], &bytes[12..orig_end]);
    assert_eq!(&out[0..8], &bytes[0..8]);
    assert_eq!(&out[8..12], &4u32.to_le_bytes());

    // 0-object v4: first add requires explicit confirmation and writes 0.
    let empty = build_magic(ScoVersion::V4, &[], Some(&ai_section(&[], &[], &[])), None);
    let mut doc = EditDoc::from_bytes(&empty).unwrap();
    assert_eq!(doc.file_unk(), None);
    let mut spec0 = spec.clone();
    spec0.scale = Some([1.0, 1.0, 1.0]);
    assert_eq!(doc.add_object(&spec0).err().unwrap().code, "SCO-E-UNK-NO-SAMPLE");
    assert!(doc.objects().is_empty(), "failed add must not mutate the model");
    spec0.allow_unk_zero = true;
    let uid = doc.add_object(&spec0).unwrap();
    assert_eq!(uid, 0);
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.objects[0].unk, 0);
    assert_ne!(parsed.objects[0].unk, 0x1337);
}

// ---------------------------------------------------------------------------
// Scale rules (negative scale write disabled pending game proof)
// ---------------------------------------------------------------------------

#[test]
fn scale_guards_reject_negative_zero_and_v2() {
    // Fresh positive object.
    let bytes = build_magic(
        ScoVersion::V4,
        &[ObjSpec::simple(0, 1, "spr_a")],
        Some(&ai_section(&[], &[], &[])),
        None,
    );
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    let before = doc.objects().to_vec();
    assert_eq!(doc.set_scale(&[0], [-1.0, 1.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-NEGATIVE");
    assert_eq!(doc.set_scale(&[0], [1.0, 0.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-ZERO");
    assert_eq!(doc.set_scale(&[0], [1.0, 0.00001, 1.0]).err().unwrap().code, "SCO-E-SCALE-ZERO");
    assert_eq!(doc.set_scale(&[0], [f32::NAN, 1.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-NONFINITE");
    assert_eq!(doc.scale_by(&[0], [-2.0, 1.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-NEGATIVE");
    assert_eq!(doc.scale_by(&[0], [1.0, 0.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-NEGATIVE");
    assert_eq!(doc.objects(), before.as_slice(), "failed scale ops must not mutate");

    // Existing negative scale: preserved when untouched; cannot become more negative.
    let v4 = sample_v4();
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    assert!(doc.objects()[0].has_negative_scale());
    doc.set_positions(&[0], None, Some([1.0, 0.0, 0.0])).unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.objects[0].scale, Some([1.0, -1.0, 1.0]));
    assert_eq!(parsed.objects[0].unk, 0x0930_f6c4);
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    assert_eq!(doc.set_scale(&[0], [1.0, -2.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-NEGATIVE");
    assert_eq!(doc.scale_by(&[0], [2.0, 1.0, 1.0]).err().unwrap().code, "SCO-E-SCALE-NEGATIVE");
    // Keeping the identical existing negative component while changing others is allowed.
    doc.set_scale(&[0], [2.0, -1.0, 1.0]).unwrap();
    // Resetting a negative scale to positive is allowed.
    doc.reset_scale(&[0]).unwrap();
    assert_eq!(doc.objects()[0].scale, Some([1.0, 1.0, 1.0]));
    // Duplicating a negative-scale object is refused (would write a new negative scale).
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    assert_eq!(doc.duplicate_objects(&[0], [0.0, 0.0, 0.0]).err().unwrap().code, "SCO-E-SCALE-NEGATIVE");
    assert_eq!(doc.objects().len(), 3);

    // v2 has no scale field at all.
    let v2 = sample_v2();
    let mut doc = EditDoc::from_bytes(&v2).unwrap();
    assert_eq!(doc.set_scale(&[0], [2.0, 2.0, 2.0]).err().unwrap().code, "SCO-E-V2-NO-SCALE");
    assert_eq!(doc.scale_by(&[0], [2.0, 2.0, 2.0]).err().unwrap().code, "SCO-E-V2-NO-SCALE");
    assert_eq!(doc.reset_scale(&[0]).err().unwrap().code, "SCO-E-V2-NO-SCALE");
    let mut spec = AddObjectSpec {
        type_raw: 1,
        id: 0,
        pos: [0.0, 0.0, 0.0],
        matrix: identity(),
        tag_raw: Vec::new(),
        variation_1: 1,
        variation_2: 0,
        scale: Some([2.0, 2.0, 2.0]),
        allow_unk_zero: false,
    };
    assert_eq!(doc.add_object(&spec).err().unwrap().code, "SCO-E-V2-NO-SCALE");
    spec.scale = None;
    let uid = doc.add_object(&spec).unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.version, Some(ScoVersion::V2));
    assert_eq!(parsed.objects.last().unwrap().uid_placeholder(), uid as usize);
    assert_eq!(parsed.objects.last().unwrap().scale, None);
    // negative scale randomize on existing negative is refused for scale range.
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    assert_eq!(
        doc.randomize(&[0], Some([0.0, 360.0]), Some([0.5, 2.0]), 7).err().unwrap().code,
        "SCO-E-SCALE-NEGATIVE"
    );
    // rotation-only randomize on negative-scale object is allowed; scale untouched.
    doc.randomize(&[0], Some([0.0, 360.0]), None, 7).unwrap();
    assert_eq!(doc.objects()[0].scale, Some([1.0, -1.0, 1.0]));
}

trait UidPlaceholder {
    fn uid_placeholder(&self) -> usize;
}
impl UidPlaceholder for MissionObject {
    fn uid_placeholder(&self) -> usize {
        self.index as usize
    }
}

// ---------------------------------------------------------------------------
// Fields, delete, duplicate, randomize, undo snapshots
// ---------------------------------------------------------------------------

#[test]
fn set_fields_delete_duplicate_and_snapshot_undo() {
    let v4 = sample_v4();
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    let snap = doc.snapshot();

    // Normalize object 0's existing negative scale to positive so it can be duplicated.
    doc.set_scale(&[0], [1.0, 1.0, 1.0]).unwrap();
    // Field edits: type, id, tag (UTF-8 bytes), variations.
    doc.set_fields(
        &[2],
        &FieldPatch {
            type_raw: Some(2),
            id: Some(9),
            tag_raw: Some("itm_üç".as_bytes().to_vec()),
            variation_1: Some(11),
            variation_2: Some(12),
        },
    )
    .unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.objects[2].type_raw, 2);
    assert_eq!(parsed.objects[2].id, 9);
    assert_eq!(parsed.objects[2].tag_raw, "itm_üç".as_bytes());
    assert_eq!(parsed.objects[2].variation_1, 11);
    assert_eq!(parsed.objects[2].variation_2, Some(12));
    assert_eq!(parsed.objects[2].scale, Some([1.0, 1.0, 1.0]));
    assert_eq!(parsed.objects[2].unk, 0x0930_f6c4);
    // Tag change updates the record length and total length correctly
    // (original tag "flr_birch" = 9 bytes, new "itm_üç" = 8 bytes).
    assert_eq!(out.len(), v4.len() - 1);
    // Unknown type rejected.
    assert_eq!(
        doc.set_fields(&[0], &FieldPatch { type_raw: Some(9), ..Default::default() }).err().unwrap().code,
        "SCO-E-BAD-TYPE"
    );

    // Delete keeps remaining uids stable; add gets a fresh uid; duplicate appends.
    doc.delete_objects(&[1]).unwrap();
    assert_eq!(doc.objects().iter().map(|o| o.uid).collect::<Vec<_>>(), vec![0, 2]);
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(parsed.objects.len(), 2);
    assert_eq!(parsed.object_count_raw, 2);
    // AI + terrain still identical to original.
    let orig = parse_sco(&v4);
    let o_ai = orig.ai_span.unwrap();
    let n_ai = parsed.ai_span.unwrap();
    assert_eq!(&out[n_ai.0..n_ai.1], &v4[o_ai.0..o_ai.1]);
    let o_t = orig.terrain_span.unwrap();
    let n_t = parsed.terrain_span.unwrap();
    assert_eq!(&out[n_t.0..n_t.1], &v4[o_t.0..o_t.1]);

    let new_uid = doc
        .add_object(&AddObjectSpec {
            type_raw: 1,
            id: 0,
            pos: [0.0, 0.0, 0.0],
            matrix: identity(),
            tag_raw: Vec::new(),
            variation_1: 9,
            variation_2: 0,
            scale: Some([1.0, 1.0, 1.0]),
            allow_unk_zero: false,
        })
        .unwrap();
    assert_eq!(new_uid, 3);
    let copies = doc.duplicate_objects(&[0, 2], [1.0, 2.0, 3.0]).unwrap();
    assert_eq!(copies, vec![4, 5]);
    let parsed = parse_sco(&doc.build_candidate().unwrap());
    assert_eq!(parsed.objects.len(), 5);
    // Order: uid0 (prop), uid2 (edited plant), uid3 (new entry), uid4 (copy0), uid5 (copy2).
    assert_eq!(parsed.objects[2].type_raw, 1);
    assert_eq!(parsed.objects[2].pos, [0.0, 0.0, 0.0]);
    assert_eq!(parsed.objects[3].pos, [2.5, -0.25, 3.75]);
    assert_eq!(parsed.objects[3].tag_lossy(), "spr_camp_tent_a");
    assert_eq!(parsed.objects[3].scale, Some([1.0, 1.0, 1.0]));
    assert_eq!(parsed.objects[3].unk, 0x0930_f6c4);
    assert_eq!(parsed.objects[4].tag_lossy(), "itm_üç");
    assert_eq!(parsed.objects[4].variation_2, Some(12));
    assert_eq!(parsed.objects[4].scale, Some([1.0, 1.0, 1.0]));
    assert_eq!(parsed.objects[4].unk, 0x0930_f6c4);
    assert_eq!(parsed.objects[1].tag_lossy(), "itm_üç");

    // Unknown uid leaves the model untouched.
    let before = doc.snapshot();
    assert_eq!(doc.delete_objects(&[999]).err().unwrap().code, "SCO-E-BAD-UID");
    assert_eq!(doc.set_positions(&[999], Some([0.0; 3]), None).err().unwrap().code, "SCO-E-BAD-UID");
    assert_eq!(doc.snapshot(), before);

    // Undo via snapshot restores the exact original model and bytes.
    doc.restore(snap);
    assert_eq!(doc.build_candidate().unwrap(), v4);
}

#[test]
fn randomize_is_deterministic_and_transactional() {
    let v3 = sample_v3();
    let mut a = EditDoc::from_bytes(&v3).unwrap();
    let mut b = EditDoc::from_bytes(&v3).unwrap();
    a.randomize(&[0], Some([-45.0, 45.0]), Some([0.75, 1.5]), 12345).unwrap();
    b.randomize(&[0], Some([-45.0, 45.0]), Some([0.75, 1.5]), 12345).unwrap();
    assert_eq!(a.build_candidate().unwrap(), b.build_candidate().unwrap());
    let parsed = parse_sco(&a.build_candidate().unwrap());
    let s = parsed.objects[0].scale.unwrap();
    assert!((0.75 * 1.25 - 1e-3..=1.5 * 1.25 + 1e-3).contains(&s[0]));
    // Same seed different range differs.
    let mut c = EditDoc::from_bytes(&v3).unwrap();
    c.randomize(&[0], Some([-45.0, 45.0]), Some([0.75, 1.5]), 54321).unwrap();
    assert_ne!(a.build_candidate().unwrap(), c.build_candidate().unwrap());
    // Invalid ranges must not mutate anything.
    let mut d = EditDoc::from_bytes(&v3).unwrap();
    let before = d.snapshot();
    assert_eq!(d.randomize(&[0], Some([10.0, 5.0]), None, 1).err().unwrap().code, "SCO-E-BAD-RANGE");
    assert_eq!(d.randomize(&[0], None, Some([0.0, 2.0]), 1).err().unwrap().code, "SCO-E-BAD-RANGE");
    assert_eq!(d.randomize(&[0], None, None, 1).err().unwrap().code, "SCO-E-BAD-OP");
    assert_eq!(d.snapshot(), before);
    // Randomized output re-parses and keeps all invariants.
    let out = a.build_candidate().unwrap();
    assert_eq!(parse_sco(&out).objects.len(), 1);
}

#[test]
fn rotation_convention_and_reset() {
    let m = euler_zyx_to_matrix(0.0, 60.0, 0.0);
    let (e, gimbal) = matrix_to_euler_zyx(&m);
    assert!(!gimbal);
    assert!((e[1] - 60.0).abs() < 0.01);
    assert!(e[0].abs() < 0.01 && e[2].abs() < 0.01);
    // Exact 90 degrees is a gimbal lock and is reported as such.
    let (_, gimbal90) = matrix_to_euler_zyx(&euler_zyx_to_matrix(0.0, 90.0, 0.0));
    assert!(gimbal90);

    let v4 = sample_v4();
    let mut doc = EditDoc::from_bytes(&v4).unwrap();
    doc.rotate(&[1], RotationAxis::X, 45.0).unwrap();
    let m1 = doc.objects()[1].matrix;
    let expect = axis_rotation(RotationAxis::X, 45.0);
    for i in 0..9 {
        assert!((m1[i] - expect[i]).abs() < 1e-6, "index {i}: {} vs {}", m1[i], expect[i]);
    }
    // Second rotation composes: R_new = R_inc * R_old.
    doc.rotate(&[1], RotationAxis::Z, 30.0).unwrap();
    let m2 = doc.objects()[1].matrix;
    let rz = axis_rotation(RotationAxis::Z, 30.0);
    let mut expect2 = [0f32; 9];
    for i in 0..3 {
        for j in 0..3 {
            expect2[i * 3 + j] = (0..3).map(|k| rz[i * 3 + k] as f64 * m1[k * 3 + j] as f64).sum::<f64>() as f32;
        }
    }
    for i in 0..9 {
        assert!((m2[i] - expect2[i]).abs() < 1e-5);
    }
    doc.set_rotation_euler(&[1], [0.0, 0.0, 90.0]).unwrap();
    assert!((doc.objects()[1].matrix[0]).abs() < 1e-6);
    assert!((doc.objects()[1].matrix[1] + 1.0).abs() < 1e-6);
    doc.reset_rotation(&[1]).unwrap();
    assert_eq!(doc.objects()[1].matrix, identity());
    // Non-finite input rejected without mutation.
    assert_eq!(doc.rotate(&[1], RotationAxis::X, f32::INFINITY).err().unwrap().code, "SCO-E-NONFINITE");
    assert!(doc.build_candidate().is_ok());
}

#[test]
fn snap_to_ground_uses_bilinear_elevation() {
    let v4 = sample_v4();
    // Grid is 3x2: row0 [-1.5, 2.25, 0], row1 [0,0,0] (flat row 1).
    // At (0,0): height -1.5. At (1,0): 2.25. At (0.5, 0): 0.375.
    let mut d2 = EditDoc::from_bytes(&v4).unwrap();
    d2.set_positions(&[1], Some([0.0, 0.0, 9.0]), None).unwrap();
    d2.snap_to_ground(&[1], 0.0).unwrap();
    assert!((d2.objects()[1].pos[2] + 1.5).abs() < 1e-5);
    let mut d3 = EditDoc::from_bytes(&v4).unwrap();
    d3.set_positions(&[1], Some([1.0, 0.0, 9.0]), None).unwrap();
    d3.snap_to_ground(&[1], 0.0).unwrap();
    assert!((d3.objects()[1].pos[2] - 2.25).abs() < 1e-5);
    let mut d4 = EditDoc::from_bytes(&v4).unwrap();
    d4.set_positions(&[1], Some([0.5, 0.0, 9.0]), None).unwrap();
    d4.snap_to_ground(&[1], 0.5).unwrap();
    assert!((d4.objects()[1].pos[2] - 0.875).abs() < 1e-5);
    assert!(d2.build_candidate().is_ok());

    // No elevation layer -> error, no mutation.
    let no_elev = build_magic(
        ScoVersion::V4,
        &[ObjSpec::simple(1, 0, "")],
        Some(&ai_section(&[], &[], &[])),
        Some(&terrain_section(3, 2, &[RawLayer::Known(2, "turf", 1, Some(u8_payload()))])),
    );
    let mut doc = EditDoc::from_bytes(&no_elev).unwrap();
    let pos = doc.objects()[0].pos;
    assert_eq!(doc.snap_to_ground(&[0], 0.0).err().unwrap().code, "SCO-E-NO-ELEVATION");
    assert_eq!(doc.objects()[0].pos, pos);
}

// ---------------------------------------------------------------------------
// RLE encoder
// ---------------------------------------------------------------------------

#[test]
fn rle_encoder_reproduces_synthetic_canonical_payloads() {
    // U8: [0,10,20,0,30,40] -> matches u8_payload() exactly.
    let u8_cells = LayerCells::U8(vec![0, 10, 20, 0, 30, 40]);
    assert_eq!(encode_rle(LayerKind::U8, &u8_cells, 3, 2).unwrap(), u8_payload());
    // Elevation: matches elev_payload().
    let f_cells = LayerCells::F32(vec![-1.5, 2.25, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(encode_rle(LayerKind::F32Elevation, &f_cells, 3, 2).unwrap(), elev_payload());
    // Color: matches color_payload().
    let c_cells = LayerCells::U32(vec![
        COLOR_DEFAULT_HINT,
        0x0011_2233,
        COLOR_DEFAULT_HINT,
        COLOR_DEFAULT_HINT,
        COLOR_DEFAULT_HINT,
        COLOR_DEFAULT_HINT,
    ]);
    assert_eq!(encode_rle(LayerKind::U32Color, &c_cells, 3, 2).unwrap(), color_payload());

    // All empty -> a single rle block.
    let empty = LayerCells::U8(vec![0; 6]);
    assert_eq!(encode_rle(LayerKind::U8, &empty, 3, 2).unwrap(), u32w_ret(6));
    // All filled -> rle=0 + elems=6 + cells.
    let full = LayerCells::U8(vec![1, 2, 3, 4, 5, 6]);
    let mut expect = u32w_ret(0);
    expect.extend_from_slice(&u32w_ret(6));
    expect.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
    assert_eq!(encode_rle(LayerKind::U8, &full, 3, 2).unwrap(), expect);
    // Negative zero is not treated as an empty elevation cell.
    let neg_zero = LayerCells::F32(vec![-0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    let enc = encode_rle(LayerKind::F32Elevation, &neg_zero, 3, 2).unwrap();
    let mut expect = u32w_ret(0);
    expect.extend_from_slice(&u32w_ret(1));
    expect.extend_from_slice(&(-0.0f32).to_le_bytes());
    expect.extend_from_slice(&u32w_ret(5));
    assert_eq!(enc, expect);

    // Size/kind/type mismatches are errors.
    assert_eq!(encode_rle(LayerKind::U8, &empty, 3, 3).err().unwrap().code, "SCO-E-RLE-SIZE");
    assert_eq!(encode_rle(LayerKind::F32Elevation, &empty, 3, 2).err().unwrap().code, "SCO-E-RLE-KIND");
    assert_eq!(encode_rle(LayerKind::U8, &empty, 0, 2).err().unwrap().code, "SCO-E-RLE-SIZE");

    // Decode(encode(cells)) == cells through the parser.
    let mut payload = enc.clone();
    let terrain = terrain_section(3, 2, &[RawLayer::Known(-7793, "ground_elevation", 1, Some(payload.clone()))]);
    payload.clear();
    let bytes = build_magic(ScoVersion::V4, &[], Some(&ai_section(&[], &[], &[])), Some(&terrain));
    let parsed = parse_sco(&bytes);
    let layer = &parsed.terrain.as_ref().unwrap().layers[0];
    assert_eq!(layer.cells, Some(neg_zero));
}

fn u32w_ret(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

// ---------------------------------------------------------------------------
// Deterministic operation fuzz
// ---------------------------------------------------------------------------

#[test]
fn random_operation_sequences_keep_writer_invariants() {
    let fixtures = [sample_v2(), sample_v3(), sample_v4()];
    for fixture in &fixtures {
        let mut doc = EditDoc::from_bytes(fixture).unwrap();
        let mut state = 0x1234_5678u32;
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state
        };
        let mut snaps = Vec::new();
        for step in 0..80 {
            let uids: Vec<u32> = doc.objects().iter().map(|o| o.uid).collect();
            let pick = |next: &mut dyn FnMut() -> u32, uids: &[u32]| -> Option<u32> {
                if uids.is_empty() {
                    None
                } else {
                    Some(uids[next() as usize % uids.len()])
                }
            };
            let before = doc.snapshot();
            let res: Result<(), EditError> = match next() % 9 {
                0 => match pick(&mut next, &uids) {
                    Some(u) => doc.set_positions(&[u], None, Some([0.5, -0.25, 0.0])),
                    None => Ok(()),
                },
                1 => match pick(&mut next, &uids) {
                    Some(u) => doc.rotate(&[u], RotationAxis::Z, 15.0),
                    None => Ok(()),
                },
                2 => match pick(&mut next, &uids) {
                    Some(u) => doc.set_scale(&[u], [1.1, 1.0, 0.9]),
                    None => Ok(()),
                },
                3 => match pick(&mut next, &uids) {
                    Some(u) => doc.reset_scale(&[u]),
                    None => Ok(()),
                },
                4 => match pick(&mut next, &uids) {
                    Some(u) => doc.delete_objects(&[u]).map(|_| ()),
                    None => Ok(()),
                },
                5 => {
                    let mut spec = AddObjectSpec {
                        type_raw: next() % 6,
                        id: next() % 100,
                        pos: [step as f32, 0.0, 1.0],
                        matrix: identity(),
                        tag_raw: format!("spr_t{step}").into_bytes(),
                        variation_1: 0,
                        variation_2: 0,
                        scale: Some([1.0, 1.0, 1.0]),
                        allow_unk_zero: true,
                    };
                    if doc.version() == ScoVersion::V2 {
                        spec.scale = None;
                    }
                    doc.add_object(&spec).map(|_| ())
                }
                6 => match pick(&mut next, &uids) {
                    Some(u) => doc.duplicate_objects(&[u], [1.0, 0.0, 0.0]).map(|_| ()),
                    None => Ok(()),
                },
                7 => {
                    let sel: Vec<u32> = uids.iter().take(2).copied().collect();
                    if doc.version() == ScoVersion::V2 {
                        doc.randomize(&sel, Some([0.0, 180.0]), None, step as u64).or_else(|e| {
                            if e.code == "SCO-E-NO-SELECTION" { Ok(()) } else { Err(e) }
                        })
                    } else {
                        doc.randomize(&sel, Some([0.0, 180.0]), Some([0.8, 1.2]), step as u64).or_else(|e| {
                            if e.code == "SCO-E-NO-SELECTION" { Ok(()) } else { Err(e) }
                        })
                    }
                }
                _ => match pick(&mut next, &uids) {
                    Some(u) => doc.reset_rotation(&[u]),
                    None => Ok(()),
                },
            };
            if res.is_err() {
                // Failed ops must not mutate the model.
                assert_eq!(doc.snapshot(), before, "failed op mutated model");
            }
            let bytes = doc.build_candidate().unwrap_or_else(|e| {
                panic!("fixture step {step}: {e}");
            });
            let parsed = parse_sco(&bytes);
            assert!(parsed.is_parseable());
            assert_eq!(parsed.tail_bytes, 0);
            if step % 10 == 0 {
                snaps.push(doc.snapshot());
            }
        }
    }
}
