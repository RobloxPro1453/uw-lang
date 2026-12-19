//! S19d tests: AI vertex moves/gate/OBJ, heightmap PNG+JSON, prefab, bulk
//! elevation offset. Synthetic files only; no real mod data is copied.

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

fn one_object(out: &mut Vec<u8>, pos: [f32; 3], tag: &str) {
    u32w(out, 0);
    u32w(out, 7);
    u32w(out, 0x1234_5678);
    for v in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
        f32w(out, v);
    }
    for v in pos {
        f32w(out, v);
    }
    u32w(out, tag.len() as u32);
    out.extend_from_slice(tag.as_bytes());
    u32w(out, 0);
    u32w(out, 0);
    for v in [1.0f32, 1.0, 1.0] {
        f32w(out, v);
    }
}

/// AI mesh with 4 vertices, 5 edges (encoding mixture: `-1` uncomputed edge,
/// `1` single-face with -10000, `2` shared) and 2 faces (one triangle with
/// has_more=1 + extra=0, one quad with has_more=0).
fn ai_section() -> Vec<u8> {
    let mut body = Vec::new();
    u32w(&mut body, 4);
    for v in [
        [0.0f32, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 2.0, 0.0],
        [0.0, 2.0, 1.0],
    ] {
        for c in v {
            f32w(&mut body, c);
        }
    }
    u32w(&mut body, 5);
    for e in [
        [-1, 0, 1, -1, -1],
        [1, 1, 2, -10000, 0],
        [2, 2, 3, 0, -10000],
        [2, 3, 0, 0, -10000],
        [1, 0, 2, -10000, 1],
    ] {
        for x in e {
            i32w(&mut body, x);
        }
    }
    u32w(&mut body, 2);
    // face 0: triangle, has_more = 1, extra = 0
    u32w(&mut body, 3);
    for i in [0u32, 1, 2] {
        u32w(&mut body, i);
    }
    for e in [0u32, 1, 4] {
        u32w(&mut body, e);
    }
    u32w(&mut body, 1);
    u32w(&mut body, 0);
    // face 1: quad, has_more = 0
    u32w(&mut body, 4);
    for i in [0u32, 1, 2, 3] {
        u32w(&mut body, i);
    }
    for e in [1u32, 2, 3, 4] {
        u32w(&mut body, e);
    }
    u32w(&mut body, 0);
    let mut out = Vec::new();
    u32w(&mut out, body.len() as u32);
    out.extend_from_slice(&body);
    out
}

/// Terrain: 3x2 grid with one enabled elevation layer (spec -7793).
fn terrain_section() -> Vec<u8> {
    let mut body = Vec::new();
    u32w(&mut body, 1); // layers
    u32w(&mut body, 3); // w
    u32w(&mut body, 2); // h
    i32w(&mut body, SPEC_ELEVATION);
    let name = "ground_elevation";
    u32w(&mut body, name.len() as u32);
    body.extend_from_slice(name.as_bytes());
    u32w(&mut body, 1); // enabled
    let cells = [0.5f32, 1.0, 1.5, 2.0, 2.5, 3.0];
    // layout: rle=0 then elem_count=6 cells
    u32w(&mut body, 0);
    u32w(&mut body, 6);
    for c in cells {
        f32w(&mut body, c);
    }
    let mut out = Vec::new();
    u32w(&mut out, TERRAIN_MAGIC);
    u32w(&mut out, body.len() as u32);
    out.extend_from_slice(&body);
    out
}

fn synthetic_v4(terrain: bool) -> Vec<u8> {
    let mut out = Vec::new();
    u32w(&mut out, SCO_MAGIC);
    u32w(&mut out, 4);
    u32w(&mut out, 1);
    one_object(&mut out, [4.0, 5.0, 6.0], "prop_a");
    out.extend_from_slice(&ai_section());
    if terrain {
        out.extend_from_slice(&terrain_section());
    }
    out
}

fn identity() -> [f32; 9] {
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
}

#[test]
fn ai_vertex_move_preserves_edges_faces_and_size() {
    let bytes = synthetic_v4(true);
    let parsed = parse_sco(&bytes);
    assert_eq!(parsed.ai_mesh.as_ref().unwrap().vertices.len(), 4);
    assert_eq!(parsed.ai_mesh.as_ref().unwrap().edge_encoding(), "mixed");
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert!(!doc.ai_dirty());
    assert!(doc.has_ai_mesh());
    assert_eq!(doc.ai_vertices().unwrap()[1], [2.0, 0.0, 0.0]);
    let orig_snap = doc.snapshot();

    let changed = doc.ai_move_vertices(&[1, 3], [0.5, -1.25, 2.0]).unwrap();
    assert_eq!(changed, 2);
    assert!(doc.ai_dirty());
    let candidate = doc.build_candidate().unwrap();
    assert_eq!(candidate.len(), bytes.len());
    let re = parse_sco(&candidate);
    assert!(re.is_parseable());
    let ai = re.ai_mesh.as_ref().unwrap();
    assert_eq!(ai.vertices[0], [0.0, 0.0, 0.0]);
    assert_eq!(ai.vertices[1], [2.5, -1.25, 2.0]);
    assert_eq!(ai.vertices[2], [2.0, 2.0, 0.0]);
    assert_eq!(ai.vertices[3], [0.5, 0.75, 3.0]);
    // Topology / encoding and extra ints are unchanged.
    assert_eq!(ai.edges, parsed.ai_mesh.as_ref().unwrap().edges);
    assert_eq!(ai.faces, parsed.ai_mesh.as_ref().unwrap().faces);
    assert_eq!(ai.section_size, parsed.ai_mesh.as_ref().unwrap().section_size);
    assert_eq!(ai.faces[0].has_more, 1);
    assert_eq!(ai.faces[0].extra, Some(0));
    // Bytes outside the two moved vertex records are byte-identical.
    let ai_span = parsed.ai_span.unwrap();
    let verts_start = ai_span.0 + 8;
    let mut expected = bytes.clone();
    for (idx, newv) in [(1usize, [2.5f32, -1.25, 2.0]), (3usize, [0.5, 0.75, 3.0])] {
        let at = verts_start + idx * 12;
        for (i, c) in newv.iter().enumerate() {
            expected[at + i * 4..at + i * 4 + 4].copy_from_slice(&c.to_le_bytes());
        }
    }
    assert_eq!(candidate, expected);
    // Terrain and objects untouched.
    assert_eq!(&candidate[..ai_span.0], &bytes[..ai_span.0]);
    assert_eq!(&candidate[ai_span.1..], &bytes[ai_span.1..]);

    // Snapshot/restore undoes the AI move and rewrites the original bytes.
    doc.ai_move_vertices(&[0], [1.0, 1.0, 1.0]).unwrap();
    doc.restore(orig_snap);
    assert!(!doc.ai_dirty());
    assert_eq!(doc.build_candidate().unwrap(), bytes);
}

#[test]
fn ai_vertex_validation_never_mutates() {
    let bytes = synthetic_v4(false);
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    let err = doc.ai_move_vertices(&[], [1.0, 0.0, 0.0]).unwrap_err();
    assert_eq!(err.code, "SCO-E-NO-SELECTION");
    let err = doc.ai_move_vertices(&[9], [1.0, 0.0, 0.0]).unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-INDEX");
    let err = doc.ai_move_vertices(&[1, 1], [1.0, 0.0, 0.0]).unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-INDEX");
    let err = doc.ai_move_vertices(&[1], [f32::NAN, 0.0, 0.0]).unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-NONFINITE");
    let err = doc.ai_move_vertices(&[1], [100000.0, 0.0, 0.0]).unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-BOUNDS");
    let err = doc.ai_set_vertices(&[0, 1], &[[0.0, 0.0, 0.0]]).unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-SELECTION");
    assert!(!doc.ai_dirty());
    assert_eq!(doc.build_candidate().unwrap(), bytes);
    // Zero delta: no dirty flag, no history step.
    assert_eq!(doc.ai_move_vertices(&[2], [0.0, 0.0, 0.0]).unwrap(), 0);
    assert!(!doc.ai_dirty());
}

#[test]
fn ai_topology_gate_and_diagnostics() {
    let bytes = synthetic_v4(false);
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    let err = doc.ai_apply_topology("weld").unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-TOPOLOGY-GATED");
    assert!(err.message.contains("CHECKUP #11"));
    assert_eq!(doc.build_candidate().unwrap(), bytes);

    let diag = doc.ai_diagnostics().unwrap();
    assert_eq!(diag.vertices, 4);
    assert_eq!(diag.edges, 5);
    assert_eq!(diag.faces, 2);
    assert_eq!(diag.encoding, "mixed");
    assert_eq!(diag.face_count_minus_one, 1);
    assert_eq!(diag.has_more_faces, 1);
    assert!(diag.topology_data_eligible);
    assert!(diag.topology_gate_reason.contains("CHECKUP #11"));
    // Face-edge incidence: e0, e2, e3 once; e1, e4 twice => 3 boundary, 0 non-manifold.
    assert_eq!(diag.boundary_edges, 3);
    assert_eq!(diag.non_manifold_edges, 0);
    assert_eq!(diag.components, 1);
    assert_eq!(diag.zero_area_faces, 0);
    assert_eq!(diag.duplicate_vertices, 0);

    // Collapse vertex 2 onto vertex 1: duplicate vertex + zero-area face.
    doc.ai_move_vertices(&[2], [0.0, -2.0, 0.0]).unwrap();
    let diag2 = doc.ai_diagnostics().unwrap();
    assert_eq!(diag2.duplicate_vertices, 1);
    assert!(diag2.zero_area_faces >= 1);
}

#[test]
fn ai_obj_export_import_and_topology_gate() {
    let bytes = synthetic_v4(false);
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    doc.ai_move_vertices(&[2], [0.25, 0.5, 1.25]).unwrap();
    let obj = doc.export_ai_obj_text().unwrap();
    assert!(obj.contains("\nv 2.25 2.5 1.25\n"));
    assert!(obj.contains("f 1 2 3\n"));
    assert!(obj.contains("f 1 2 3 4\n"));

    // Same topology import: only coordinates change.
    let reimport = obj.replace("v 2.25 2.5 1.25", "v 3.0 3.0 3.0");
    let (changed, ignored) = doc.import_ai_obj_positions(&reimport).unwrap();
    assert_eq!(changed, 1);
    assert_eq!(ignored, 0);
    assert_eq!(doc.ai_vertices().unwrap()[2], [3.0, 3.0, 3.0]);
    let candidate = doc.build_candidate().unwrap();
    let re = parse_sco(&candidate);
    assert_eq!(re.ai_mesh.as_ref().unwrap().vertices[2], [3.0, 3.0, 3.0]);
    assert_eq!(re.ai_mesh.as_ref().unwrap().edges.len(), 5);

    // Different topology is refused and leaves the document untouched.
    let snap = doc.snapshot();
    let changed_topology = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    let err = doc.import_ai_obj_positions(changed_topology).unwrap_err();
    assert_eq!(err.code, "SCO-E-AI-OBJ-TOPOLOGY");
    assert!(err.message.contains("CHECKUP #11"));
    assert_eq!(doc.snapshot(), snap);

    // Safe parser: negative indices, vt/vn slashes, comments; rejects junk.
    let parsed = parse_ai_obj(
        "# c\no obj\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\nf -3/1/1 -2/1/1 -1/1/1\n",
    )
    .unwrap();
    assert_eq!(parsed.vertices.len(), 3);
    assert_eq!(parsed.faces, vec![vec![0, 1, 2]]);
    assert_eq!(parsed.ignored_records, 3);
    for bad in [
        "f 1 2 3\n",
        "v 0 0 nan\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3 1 2\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 0\n",
        "garbage line\n",
        "v 0 0 0\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0\nv 2 2 0\nf 1 2 3 4 5\n",
    ] {
        let err = parse_ai_obj(bad).unwrap_err();
        assert!(
            err.code.starts_with("SCO-E-AI-OBJ"),
            "{bad:?} -> {}",
            err.code
        );
    }
    let huge = "v 0 0 0\n".repeat(MAX_AI_OBJ_BYTES / 8 + 2);
    assert_eq!(parse_ai_obj(&huge).unwrap_err().code, "SCO-E-AI-OBJ-SIZE");
}

#[test]
fn heightmap_export_import_roundtrip_and_errors() {
    let bytes = synthetic_v4(true);
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    let (png, meta_json) = doc.export_heightmap().unwrap();
    assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let meta = parse_heightmap_meta(&meta_json).unwrap();
    assert_eq!(meta.width, 3);
    assert_eq!(meta.height, 2);
    assert_eq!(meta.min_height, 0.5);
    assert_eq!(meta.max_height, 3.0);
    let decoded = decode_png_gray(&png).unwrap();
    assert_eq!(decoded.width, 3);
    assert_eq!(decoded.height, 2);
    assert_eq!(decoded.bit_depth, 16);
    assert_eq!(decoded.samples[0], 0);
    assert_eq!(decoded.samples[5], 65535);

    // Re-import the same heightmap: quantization within 1e-4 m, layer dirty.
    let mut doc2 = EditDoc::from_bytes(&bytes).unwrap();
    doc2.apply_elevation_offset(0.25).unwrap();
    let (changed, clipped) = doc2.import_heightmap(&png, &meta_json).unwrap();
    assert_eq!(changed, 6);
    assert_eq!(clipped, 0);
    // Re-importing the untouched data back is a no-op (no dirty flag).
    let mut doc3 = EditDoc::from_bytes(&bytes).unwrap();
    let (changed_same, _) = doc3.import_heightmap(&png, &meta_json).unwrap();
    assert_eq!(changed_same, 0);
    assert!(!doc3.terrain_dirty());
    match doc2.terrain_cells(SPEC_ELEVATION).unwrap() {
        LayerCells::F32(cells) => {
            for (orig, got) in [0.5f32, 1.0, 1.5, 2.0, 2.5, 3.0].iter().zip(cells.iter()) {
                assert!((orig - got).abs() < 1e-3, "{orig} vs {got}");
            }
        }
        _ => panic!("elevation cells"),
    }
    let cand = doc2.build_candidate().unwrap();
    assert!(parse_sco(&cand).is_parseable());
    // AI and objects untouched by heightmap import.
    let orig_parsed = parse_sco(&bytes);
    let new_parsed = parse_sco(&cand);
    assert_eq!(new_parsed.ai_mesh, orig_parsed.ai_mesh);
    assert_eq!(&cand[..orig_parsed.ai_span.unwrap().1], &bytes[..orig_parsed.ai_span.unwrap().1]);

    // Importing into a no-terrain scene fails cleanly.
    let mut no_terrain = EditDoc::from_bytes(&synthetic_v4(false)).unwrap();
    let err = no_terrain.import_heightmap(&png, &meta_json).unwrap_err();
    assert_eq!(err.code, "SCO-E-NO-ELEVATION");
    let err = no_terrain.export_heightmap().unwrap_err();
    assert_eq!(err.code, "SCO-E-NO-TERRAIN");

    // Wrong metadata is rejected, target doc unchanged.
    let before = doc2.build_candidate().unwrap();
    let err = doc2
        .import_heightmap(&png, &meta_json.replace("\"width\": 3", "\"width\": 4"))
        .unwrap_err();
    assert_eq!(err.code, "SCO-E-HEIGHTMAP-SIZE");
    let err = doc2
        .import_heightmap(&png, &meta_json.replace("\"minHeight\": 0.5", "\"minHeight\": 4.0"))
        .unwrap_err();
    assert_eq!(err.code, "SCO-E-HEIGHTMAP-META");
    assert_eq!(doc2.build_candidate().unwrap(), before);
    let err = doc2.import_heightmap(&png[..png.len() - 5], &meta_json).unwrap_err();
    assert_eq!(err.code, "SCO-E-HEIGHTMAP-PNG");
    let mut corrupt = png.clone();
    corrupt[30] ^= 0xFF;
    assert_eq!(
        doc2.import_heightmap(&corrupt, &meta_json).unwrap_err().code,
        "SCO-E-HEIGHTMAP-PNG"
    );
    assert_eq!(
        doc2.import_heightmap(b"not a png at all", &meta_json).unwrap_err().code,
        "SCO-E-HEIGHTMAP-PNG"
    );
    // Metadata malformed -> structured error, no panic.
    for bad in ["", "{}", "{\"width\":0}", "{\"width\":3,\"height\":2,\"minHeight\":\"x\"}"] {
        assert!(parse_heightmap_meta(bad).is_err());
    }
}

#[test]
fn elevation_offset_clamps_to_safe_bounds() {
    let mut doc = EditDoc::from_bytes(&synthetic_v4(true)).unwrap();
    let changed = doc.apply_elevation_offset(1.0).unwrap();
    assert_eq!(changed, 6);
    match doc.terrain_cells(SPEC_ELEVATION).unwrap() {
        LayerCells::F32(c) => assert_eq!(c[0], 1.5),
        _ => panic!(),
    }
    let huge = doc.apply_elevation_offset(99999.0).unwrap();
    assert_eq!(huge, 6);
    match doc.terrain_cells(SPEC_ELEVATION).unwrap() {
        LayerCells::F32(c) => assert!(c.iter().all(|v| *v == ELEV_MAX)),
        _ => panic!(),
    }
    assert!(doc.build_candidate().is_ok());
    let mut doc2 = EditDoc::from_bytes(&synthetic_v4(true)).unwrap();
    assert_eq!(doc2.apply_elevation_offset(f32::INFINITY).unwrap_err().code, "SCO-E-TERRAIN-NONFINITE");
    assert_eq!(doc2.apply_elevation_offset(0.0).unwrap(), 0);
    assert!(!doc2.terrain_dirty());
}

#[test]
fn prefab_export_apply_relative_anchor_and_rollback() {
    let mut doc = EditDoc::from_bytes(&bytes_with_two_objects()).unwrap();
    doc.set_positions(&[1], Some([10.0, 20.0, 3.0]), None).unwrap();
    let json = doc.export_prefab(&[0, 1], "duvar", Some([4.0, 5.0, 6.0])).unwrap();
    assert!(json.contains("\"format\": \"uw-prefab/1\""));
    let parsed = prefab_from_json(&json).unwrap();
    assert_eq!(parsed.objects.len(), 2);
    assert_eq!(parsed.objects[0].rel_pos, [0.0, 0.0, 0.0]);
    assert_eq!(parsed.objects[1].rel_pos, [6.0, 15.0, -3.0]);
    assert_eq!(parsed.objects[0].tag_raw, b"prop_a");
    // Legacy non-JSON tag text is preserved byte-for-byte through hex.
    let round = prefab_to_json(&parsed).unwrap();
    assert_eq!(prefab_from_json(&round).unwrap(), parsed);

    // Apply at a new anchor as one edit.
    let added = doc.apply_prefab(&json, [100.0, 200.0, 10.0]).unwrap();
    assert_eq!(added.len(), 2);
    assert_eq!(doc.objects().len(), 4);
    let a = doc.find(added[0]).unwrap();
    let b = doc.find(added[1]).unwrap();
    assert_eq!(a.pos, [100.0, 200.0, 10.0]);
    assert_eq!(b.pos, [106.0, 215.0, 7.0]);
    assert_eq!(a.tag_raw, b"prop_a");
    assert_eq!(a.unk, 0x1234_5678);
    let cand = doc.build_candidate().unwrap();
    assert_eq!(parse_sco(&cand).objects.len(), 4);

    // Invalid prefab: no mutation, no panic.
    let before = doc.snapshot();
    for bad in [
        "",
        "not json",
        "{}",
        "{\"format\":\"uw-prefab/1\",\"objects\":[]}",
        "{\"format\":\"uw-prefab/2\",\"objects\":[{}]}",
        "{\"format\":\"uw-prefab/1\",\"objects\":[{\"typeRaw\":0,\"id\":1,\"tagHex\":\"zz\",\"variation1\":0,\"variation2\":0,\"relPos\":[0,0,0],\"matrix\":[1,0,0,0,1,0,0,0,1],\"scale\":null}]}",
        "{\"format\":\"uw-prefab/1\",\"objects\":[{\"typeRaw\":0,\"id\":1,\"tagHex\":\"\",\"variation1\":0,\"variation2\":0,\"relPos\":[0,0,0],\"matrix\":[1,0,0],\"scale\":null}]}",
    ] {
        let err = doc.apply_prefab(bad, [0.0, 0.0, 0.0]);
        assert!(err.is_err(), "{bad} should fail");
        assert_eq!(doc.snapshot(), before);
    }
    // Unknown type fails during the add loop: earlier additions roll back.
    let bad_type = json.replace("\"typeRaw\": 0", "\"typeRaw\": 9");
    let err = doc.apply_prefab(&bad_type, [1.0, 1.0, 1.0]).unwrap_err();
    assert_eq!(err.code, "SCO-E-BAD-TYPE");
    assert_eq!(doc.snapshot(), before);
    assert_eq!(doc.objects().len(), 4);
    let deep = format!("{}0{}", "[".repeat(80), "]".repeat(80));
    assert!(prefab_from_json(&deep).is_err());
}

fn bytes_with_two_objects() -> Vec<u8> {
    let mut out = Vec::new();
    u32w(&mut out, SCO_MAGIC);
    u32w(&mut out, 4);
    u32w(&mut out, 2);
    one_object(&mut out, [4.0, 5.0, 6.0], "prop_a");
    one_object(&mut out, [1.0, 2.0, 3.0], "prop_b");
    out.extend_from_slice(&ai_section());
    out
}

#[test]
fn v3_without_ai_refuses_ai_ops() {
    let mut bytes = Vec::new();
    u32w(&mut bytes, SCO_MAGIC);
    u32w(&mut bytes, 3);
    u32w(&mut bytes, 1);
    one_object(&mut bytes, [4.0, 5.0, 6.0], "prop_a");
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert!(!doc.has_ai_mesh());
    assert!(doc.ai_mesh().is_none());
    assert_eq!(
        doc.ai_move_vertices(&[0], [1.0, 0.0, 0.0]).unwrap_err().code,
        "SCO-E-NO-AI"
    );
    assert_eq!(doc.export_ai_obj_text().unwrap_err().code, "SCO-E-NO-AI");
    // Objects still editable; untouched write stays identical.
    doc.set_positions(&[0], Some([1.0, 1.0, 1.0]), None).unwrap();
    assert!(doc.build_candidate().is_ok());
}

#[test]
fn empty_ai_obj_export_still_works() {
    let mesh = AiMesh {
        section_size: 12,
        vertices: vec![],
        edges: vec![],
        faces: vec![],
        span: (0, 16),
    };
    let obj = export_ai_obj(&mesh);
    assert!(obj.contains("# vertices: 0 edges: 0 faces: 0"));
    assert!(identity()[0] == 1.0);
}
