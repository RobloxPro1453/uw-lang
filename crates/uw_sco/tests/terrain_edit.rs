//! S19c terrain editing, RLE layout codec and terrain_code key tests.
//! Every byte is produced in-test; no real mod files are copied.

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

fn empty_ai() -> Vec<u8> {
    let mut content = Vec::new();
    u32w(&mut content, 0);
    u32w(&mut content, 0);
    u32w(&mut content, 0);
    let mut out = Vec::new();
    u32w(&mut out, content.len() as u32);
    out.extend_from_slice(&content);
    out
}

struct LayerSpec {
    spec: i32,
    name: &'static str,
    enabled: u32,
    payload: Option<Vec<u8>>,
}

fn terrain_section(w: u32, h: u32, layers: &[LayerSpec]) -> Vec<u8> {
    let mut content = Vec::new();
    u32w(&mut content, layers.len() as u32);
    u32w(&mut content, w);
    u32w(&mut content, h);
    for l in layers {
        i32w(&mut content, l.spec);
        tag(&mut content, l.name);
        u32w(&mut content, l.enabled);
        if let Some(p) = &l.payload {
            content.extend_from_slice(p);
        }
    }
    let mut out = Vec::new();
    u32w(&mut out, TERRAIN_MAGIC);
    u32w(&mut out, content.len() as u32);
    out.extend_from_slice(&content);
    out
}

fn build_sco(terrain: Option<&[u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    u32w(&mut out, SCO_MAGIC);
    u32w(&mut out, 4);
    u32w(&mut out, 1);
    // one entry object
    u32w(&mut out, 1);
    u32w(&mut out, 0);
    u32w(&mut out, 0x0930_f6c4);
    for v in identity() {
        f32w(&mut out, v);
    }
    for v in [2.0f32, 3.0, 4.0] {
        f32w(&mut out, v);
    }
    tag(&mut out, "");
    u32w(&mut out, 1);
    u32w(&mut out, 0);
    for v in [1.0f32, 1.0, 1.0] {
        f32w(&mut out, v);
    }
    out.extend_from_slice(&empty_ai());
    if let Some(t) = terrain {
        out.extend_from_slice(t);
    }
    out
}

fn sample_layers(total: usize) -> Vec<LayerSpec> {
    let turf = encode_rle(LayerKind::U8, &LayerCells::U8(vec![0; total]), 5, 4).unwrap();
    let elev = encode_rle(
        LayerKind::F32Elevation,
        &LayerCells::F32(vec![0.0; total]),
        5,
        4,
    )
    .unwrap();
    let color = encode_rle(
        LayerKind::U32Color,
        &LayerCells::U32(vec![COLOR_DEFAULT_HINT; total]),
        5,
        4,
    )
    .unwrap();
    vec![
        LayerSpec { spec: 2, name: "turf", enabled: 1, payload: Some(turf) },
        LayerSpec { spec: -7793, name: "ground_elevation", enabled: 1, payload: Some(elev) },
        LayerSpec { spec: -12565, name: "ground_leveling", enabled: 1, payload: Some(color) },
        LayerSpec { spec: 4, name: "snow", enabled: 0, payload: None },
    ]
}

fn sample_sco() -> Vec<u8> {
    let t = terrain_section(5, 4, &sample_layers(20));
    build_sco(Some(&t))
}

fn stroke(mode: TerrainBrushMode, spec: i32, samples: &[[f32; 2]]) -> TerrainStrokeSpec {
    TerrainStrokeSpec {
        layer_spec: spec,
        mode,
        samples: samples.to_vec(),
        radius: 1.0,
        weight: 1.0,
        hardness: 1.0,
        strength: 1.0,
        target_level: None,
        color: None,
    }
}

// ---------------------------------------------------------------------------
// Terrain code key
// ---------------------------------------------------------------------------

#[test]
fn terrain_code_bit_table_matches_known_real_codes() {
    // examples/scene_new_j5/features/yard.uw
    let yard = "0x0000000030015f2b000350d4000011a4000017ee000054af";
    let dec = decode_terrain_code(yard);
    assert!(dec.valid, "errors: {:?}", dec.errors);
    let f = dec.fields.unwrap();
    assert_eq!(f.seed_1, 0x0000_54af);
    assert_eq!(f.seed_2, 0x0000_17ee);
    assert_eq!(f.deep_water, 0);
    assert_eq!(f.seed_3, 0x0000_11a4);
    assert_eq!(f.size_x, 0x350d4 & 0x3FF);
    assert_eq!(f.size_y, (0x350d4 >> 10) & 0x3FF);
    assert_eq!(f.shade_occluded, 0);
    assert_eq!(f.place_river, 0);
    assert_eq!(f.region_type, 3);
    assert_eq!(f.region_detail, 0);
    assert_eq!(dec.hex, yard);
    assert_eq!(encode_terrain_code(&f).hex, yard);

    // Light & Darkness record: leading zero words omitted (40 hex digits).
    let short = "0x300028000003e8fa0000034e00004b34000059be";
    let dec_short = decode_terrain_code(short);
    assert!(dec_short.valid);
    assert_eq!(dec_short.hex, format!("0x00000000{}", &short[2..]));
    assert_eq!(encode_terrain_code(&dec_short.fields.clone().unwrap()).hex, dec_short.hex);

    // Generator default vector from mab-tools terrain.html documents the
    // expected field extraction: words from right to left.
    let f = TerrainCodeFields {
        seed_1: 0x1324_a9c7,
        seed_2: 0x0005_194a,
        deep_water: 0,
        seed_3: 0x0000_41ef,
        size_x: 0x2e8, // 0x5ae8 & 0x3ff
        size_y: 0x16,  // (0x5ae8 >> 10) & 0x3ff
        shade_occluded: 0,
        place_river: 0,
        valley: 0x55,  // 0x3c55 & 0x7f
        hill_height: 0x78, // (0x3c55 >> 7) & 0x7f
        ruggedness: 0,
        vegetation: 0,
        region_type: 0,
        region_detail: 0,
        disable_grass: 0,
    };
    let enc = encode_terrain_code(&f);
    assert!(enc.valid);
    let decoded = decode_terrain_code(&enc.hex);
    assert_eq!(decoded.fields, Some(f));
    // bit positions
    assert_eq!((0x3c55u32 & 0x7F), 0x55);
    assert_eq!(((0x3c55u32 >> 7) & 0x7F), 0x78);
    // all-ones words exercise every width
    let full = format!("0x{}", "f".repeat(48));
    let d = decode_terrain_code(&full);
    assert!(d.valid);
    let f = d.fields.unwrap();
    assert_eq!(f.seed_1, MAX_SEED);
    assert_eq!(f.deep_water, 1);
    assert_eq!(f.size_x, 1023);
    assert_eq!(f.size_y, 1023);
    assert_eq!(f.shade_occluded, 1);
    assert_eq!(f.place_river, 1);
    assert_eq!(f.valley, 127);
    assert_eq!(f.hill_height, 127);
    assert_eq!(f.ruggedness, 127);
    assert_eq!(f.vegetation, 127);
    assert_eq!(f.region_type, 15);
    assert_eq!(f.region_detail, 3);
    assert_eq!(f.disable_grass, 3);
    // All-ones also sets undocumented bits, which are noted as warnings.
    assert!(!d.warnings.is_empty());
    let re = encode_terrain_code(&f);
    assert!(re.valid);
    assert_eq!(decode_terrain_code(&re.hex).fields, Some(f));
}

#[test]
fn terrain_code_rejects_bad_input_and_out_of_range_fields() {
    let too_long = format!("0x{}", "1".repeat(49));
    for bad in [
        "",
        "0x",
        "0xzz",
        too_long.as_str(),
        "abc ghi",
    ] {
        let r = decode_terrain_code(bad);
        assert!(!r.valid, "input {bad:?} should be invalid");
        assert!(r.fields.is_none());
        assert!(!r.errors.is_empty());
    }
    let zero = decode_terrain_code("0");
    assert!(!zero.valid);
    assert_eq!(zero.errors[0].code, "SCO-E-TC-ZERO");
    assert_eq!(zero.fields.unwrap().size_x, 0);

    let mut f = TerrainCodeFields::default();
    f.seed_1 = 0x8000_0000;
    f.deep_water = 2;
    f.size_x = 1024;
    f.size_y = 1024;
    f.valley = 128;
    f.region_type = 16;
    f.region_detail = 4;
    f.disable_grass = 4;
    let r = encode_terrain_code(&f);
    assert!(!r.valid);
    assert!(r.hex.is_empty());
    let fields: Vec<&str> = r.errors.iter().filter_map(|e| e.field).collect();
    for expect in [
        "seed_1", "deep_water", "size_x", "size_y", "valley", "region_type", "region_detail",
        "disable_grass",
    ] {
        assert!(fields.contains(&expect), "missing error for {expect}");
    }

    // Unused bits set are reported as a warning, not silently dropped
    // (top bit of word5 is outside every documented field).
    let odd_hex = format!("0x8{}", "0".repeat(47));
    let odd = decode_terrain_code(&odd_hex);
    assert!(odd.valid);
    assert!(!odd.warnings.is_empty());
}

// ---------------------------------------------------------------------------
// RLE layout codec
// ---------------------------------------------------------------------------

#[test]
fn rle_layout_encoder_reproduces_engine_zero_inside_run() {
    // 3x1 path layer written by the engine as one run [48, 67, 0] (no empty
    // cells). Canonical greedy encode would split it; layout encode keeps it.
    let cells = LayerCells::U8(vec![48, 67, 0]);
    let mut raw = Vec::new();
    u32w(&mut raw, 0);
    u32w(&mut raw, 3);
    raw.extend_from_slice(&[48, 67, 0]);
    // Wrap into a real SCO and parse to capture the layout.
    let t = terrain_section(
        3,
        1,
        &[LayerSpec { spec: 10, name: "path", enabled: 1, payload: Some(raw.clone()) }],
    );
    let bytes = build_sco(Some(&t));
    let parsed = parse_sco(&bytes);
    let layer = &parsed.terrain.as_ref().unwrap().layers[0];
    assert_eq!(layer.cells, Some(cells.clone()));
    assert_eq!(layer.rle_runs, vec![RleRun { empty: 0, elems: 3 }]);
    assert_eq!(
        encode_rle_with_runs(LayerKind::U8, &cells, 3, 1, &layer.rle_runs).unwrap(),
        raw
    );
    // Canonical encode places the trailing zero into an empty run (different
    // segmentation, same decoded cells).
    let canonical = encode_rle(LayerKind::U8, &cells, 3, 1).unwrap();
    let mut expect = Vec::new();
    u32w(&mut expect, 0);
    u32w(&mut expect, 2);
    expect.extend_from_slice(&[48, 67]);
    u32w(&mut expect, 1);
    assert_eq!(canonical, expect);

    // Layout that is no longer valid (a former empty cell painted) errors.
    let cells2 = LayerCells::U8(vec![0, 0, 5]);
    let mut runs = Vec::new();
    runs.push(RleRun { empty: 3, elems: 0 });
    assert_eq!(
        encode_rle_with_runs(LayerKind::U8, &cells2, 3, 1, &runs).err().unwrap().code,
        "SCO-E-RLE-LAYOUT"
    );
    // Extra/missing runs are rejected with the same stable code.
    assert_eq!(
        encode_rle_with_runs(
            LayerKind::U8,
            &LayerCells::U8(vec![0, 0, 0]),
            3,
            1,
            &[RleRun { empty: 3, elems: 0 }, RleRun { empty: 1, elems: 0 }]
        )
        .err()
        .unwrap()
        .code,
        "SCO-E-RLE-LAYOUT"
    );
    assert_eq!(
        encode_rle_with_runs(
            LayerKind::U8,
            &LayerCells::U8(vec![0, 0, 0]),
            3,
            1,
            &[]
        )
        .err()
        .unwrap()
        .code,
        "SCO-E-RLE-LAYOUT"
    );
    // Canonical edge cases: 1x1 empty/filled, u32/f32 sizes.
    assert_eq!(
        encode_rle(LayerKind::U8, &LayerCells::U8(vec![0]), 1, 1).unwrap(),
        u32w_bytes(1)
    );
    let mut one = u32w_bytes(0);
    one.extend_from_slice(&u32w_bytes(1));
    one.push(7);
    assert_eq!(encode_rle(LayerKind::U8, &LayerCells::U8(vec![7]), 1, 1).unwrap(), one);
    // Size ceiling and zero dimension.
    assert_eq!(
        encode_rle(LayerKind::U8, &LayerCells::U8(vec![]), 0, 1).err().unwrap().code,
        "SCO-E-RLE-SIZE"
    );
    assert_eq!(
        encode_rle(LayerKind::OpaqueUnknown, &LayerCells::U8(vec![0]), 1, 1).err().unwrap().code,
        "SCO-E-RLE-KIND"
    );
}

fn u32w_bytes(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

// ---------------------------------------------------------------------------
// Terrain brush & fill on EditDoc
// ---------------------------------------------------------------------------

#[test]
fn texture_brush_paint_erase_fill_and_layer_guards() {
    let bytes = sample_sco();
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert!(doc.terrain_can_edit_kind(LayerKind::U8));
    assert!(doc.terrain_can_edit_kind(LayerKind::F32Elevation));
    assert!(!doc.terrain_dirty());

    // Paint a stamp: radius 0.6 covers only (2,1); weight 0.5 -> round(127.5)=128.
    let mut s = stroke(TerrainBrushMode::TexturePaint, 2, &[[2.0, 1.0]]);
    s.radius = 0.6;
    s.weight = 0.5;
    let changed = doc.apply_terrain_stroke(&s).unwrap();
    assert_eq!(changed, 1);
    assert!(doc.terrain_dirty());
    match doc.terrain_cells(2).unwrap() {
        LayerCells::U8(v) => {
            assert_eq!(v[1 * 5 + 2], 128);
            assert_eq!(v[0], 0);
        }
        _ => panic!("expected u8"),
    }
    // Two-sample path is interpolated so both endpoint cells fill.
    let mut path = stroke(TerrainBrushMode::TexturePaint, 2, &[[0.0, 0.0], [4.0, 0.0]]);
    path.radius = 0.6;
    doc.apply_terrain_stroke(&path).unwrap();
    match doc.terrain_cells(2).unwrap() {
        LayerCells::U8(v) => {
            for col in 0..5 {
                assert_eq!(v[col], 255, "col {col}");
            }
        }
        _ => unreachable!(),
    }
    // Erase with weight 1.
    let mut erase = stroke(TerrainBrushMode::TextureErase, 2, &[[0.0, 0.0]]);
    erase.radius = 0.6;
    doc.apply_terrain_stroke(&erase).unwrap();
    match doc.terrain_cells(2).unwrap() {
        LayerCells::U8(v) => assert_eq!(v[0], 0),
        _ => unreachable!(),
    }
    // Fill paint/erase whole layer.
    let n = doc
        .apply_terrain_fill(&TerrainFillSpec {
            layer_spec: 2,
            mode: TerrainFillMode::TexturePaint,
            value: 0.0,
            color: None,
        })
        .unwrap();
    // 4 cells already 255 from the path paint survive the erase; the rest change.
    assert_eq!(n, 16);
    match doc.terrain_cells(2).unwrap() {
        LayerCells::U8(v) => assert!(v.iter().all(|c| *c == 255)),
        _ => unreachable!(),
    }
    doc.apply_terrain_fill(&TerrainFillSpec {
        layer_spec: 2,
        mode: TerrainFillMode::TextureErase,
        value: 0.0,
        color: None,
    })
    .unwrap();
    match doc.terrain_cells(2).unwrap() {
        LayerCells::U8(v) => assert!(v.iter().all(|c| *c == 0)),
        _ => unreachable!(),
    }
    // Wrong kind, disabled layer, missing layer.
    let wrong = stroke(TerrainBrushMode::TexturePaint, -7793, &[[0.0, 9.0]]);
    assert_eq!(doc.apply_terrain_stroke(&wrong).err().unwrap().code, "SCO-E-LAYER-KIND");
    let disabled = stroke(TerrainBrushMode::TexturePaint, 4, &[[0.0, 0.0]]);
    assert_eq!(doc.apply_terrain_stroke(&disabled).err().unwrap().code, "SCO-E-LAYER-DISABLED");
    let missing = stroke(TerrainBrushMode::TexturePaint, 9, &[[0.0, 0.0]]);
    assert_eq!(doc.apply_terrain_stroke(&missing).err().unwrap().code, "SCO-E-NO-LAYER");
    // Failed strokes never mutate cells (snapshot stays equal).
    let before = doc.snapshot();
    for mut bad in [
        stroke(TerrainBrushMode::TexturePaint, 2, &[]),
        stroke(TerrainBrushMode::TexturePaint, 2, &[[f32::NAN, 0.0]]),
        stroke(TerrainBrushMode::TexturePaint, 2, &[[0.0, 0.0]]),
    ] {
        if bad.samples == vec![[0.0, 0.0]] {
            bad.weight = 2.0;
        }
        assert!(doc.apply_terrain_stroke(&bad).is_err());
        assert_eq!(doc.snapshot(), before);
    }
}

#[test]
fn elevation_brushes_falloff_smooth_level_and_bounds() {
    // 7x1 elevation grid, all zero.
    let t = terrain_section(
        7,
        1,
        &[LayerSpec {
            spec: -7793,
            name: "ground_elevation",
            enabled: 1,
            payload: Some(
                encode_rle(LayerKind::F32Elevation, &LayerCells::F32(vec![0.0; 7]), 7, 1).unwrap(),
            ),
        }],
    );
    let bytes = build_sco(Some(&t));
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    // Hardness 0: smoothstep falloff at radius 3 from col 3.
    let mut raise = stroke(TerrainBrushMode::Raise, -7793, &[[3.0, 0.0]]);
    raise.radius = 3.0;
    raise.hardness = 0.0;
    raise.strength = 1.0;
    doc.apply_terrain_stroke(&raise).unwrap();
    let vals: Vec<f32> = match doc.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    };
    assert_eq!(vals[0], 0.0);
    assert_eq!(vals[6], 0.0);
    assert!((vals[3] - 1.0).abs() < 1e-6);
    assert!((vals[2] - 0.740741).abs() < 1e-4);
    assert!((vals[4] - 0.740741).abs() < 1e-4);
    assert!((vals[1] - 0.259259).abs() < 1e-4);
    assert!((vals[5] - 0.259259).abs() < 1e-4);
    // Lower with hardness 1 flattens the covered cells uniformly.
    let mut lower = stroke(TerrainBrushMode::Lower, -7793, &[[3.0, 0.0]]);
    lower.radius = 3.0;
    lower.strength = 0.5;
    doc.apply_terrain_stroke(&lower).unwrap();
    let vals: Vec<f32> = match doc.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    };
    assert!((vals[3] - 0.5).abs() < 1e-6);
    assert!((vals[0] + 0.5).abs() < 1e-6); // dist 3 <= radius 3, hardness 1 -> effect 1
    // Smooth: blends cell 2 toward average of neighbours 1 and 3.
    let before2 = vals[2];
    let before_avg = (vals[1] + vals[3]) / 2.0;
    let mut smooth = stroke(TerrainBrushMode::Smooth, -7793, &[[2.0, 0.0]]);
    smooth.radius = 0.6;
    doc.apply_terrain_stroke(&smooth).unwrap();
    let vals: Vec<f32> = match doc.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    };
    assert!((vals[2] - before_avg).abs() < 1e-6);
    assert_ne!(before2, vals[2]);
    // Level with explicit target.
    let mut level = stroke(TerrainBrushMode::Level, -7793, &[[2.0, 0.0]]);
    level.radius = 0.6;
    level.target_level = Some(12.5);
    doc.apply_terrain_stroke(&level).unwrap();
    let vals: Vec<f32> = match doc.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    };
    assert!((vals[2] - 12.5).abs() < 1e-6);
    // Level without target takes the first sample's height; cell stays put.
    let mut level_auto = stroke(TerrainBrushMode::Level, -7793, &[[2.0, 0.0]]);
    level_auto.radius = 0.6;
    doc.apply_terrain_stroke(&level_auto).unwrap();
    let vals: Vec<f32> = match doc.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    };
    assert!((vals[2] - 12.5).abs() < 1e-6);
    // Out-of-range target and huge strength rejected.
    let mut bad_level = stroke(TerrainBrushMode::Level, -7793, &[[0.0, 0.0]]);
    bad_level.target_level = Some(ELEV_MAX + 1.0);
    assert_eq!(doc.apply_terrain_stroke(&bad_level).err().unwrap().code, "SCO-E-ELEV-RANGE");
    let mut bad_strength = stroke(TerrainBrushMode::Raise, -7793, &[[0.0, 0.0]]);
    bad_strength.strength = MAX_BRUSH_STRENGTH + 1.0;
    assert_eq!(doc.apply_terrain_stroke(&bad_strength).err().unwrap().code, "SCO-E-BAD-BRUSH");
    let before = doc.snapshot();
    assert!(doc.apply_terrain_stroke(&bad_level).is_err());
    assert_eq!(doc.snapshot(), before);

    // Clamp to ceiling: fill with 999, raise by 1000 -> clamped at ELEV_MAX.
    doc.apply_terrain_fill(&TerrainFillSpec {
        layer_spec: -7793,
        mode: TerrainFillMode::ElevationLevel,
        value: ELEV_MAX - 1.0,
        color: None,
    })
    .unwrap();
    let mut big = stroke(TerrainBrushMode::Raise, -7793, &[[0.0, 0.0]]);
    big.radius = 0.6;
    big.strength = 800.0;
    doc.apply_terrain_stroke(&big).unwrap();
    let vals: Vec<f32> = match doc.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    };
    assert_eq!(vals[0], ELEV_MAX);
    // Fill level out of range rejected.
    assert_eq!(
        doc.apply_terrain_fill(&TerrainFillSpec {
            layer_spec: -7793,
            mode: TerrainFillMode::ElevationLevel,
            value: ELEV_MIN - 0.1,
            color: None,
        })
        .err()
        .unwrap()
        .code,
        "SCO-E-ELEV-RANGE"
    );
    assert!((falloff(0.0, 2.0, 0.5) - 1.0).abs() < 1e-6);
    assert_eq!(falloff(2.0, 2.0, 0.5), 0.0);
}

#[test]
fn color_brush_and_fill_are_gated_with_clear_reason() {
    let bytes = sample_sco();
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    let mut s = stroke(TerrainBrushMode::ColorPaint, -12565, &[[1.0, 1.0]]);
    s.color = Some(0x0011_2233);
    let err = doc.apply_terrain_stroke(&s).err().unwrap();
    assert_eq!(err.code, "SCO-E-TERRAIN-COLOR-GATED");
    assert!(err.message.contains("CHECKUP #5"));
    let ferr = doc
        .apply_terrain_fill(&TerrainFillSpec {
            layer_spec: -12565,
            mode: TerrainFillMode::ColorPaint,
            value: 0.0,
            color: Some(0x0011_2233),
        })
        .err()
        .unwrap();
    assert_eq!(ferr.code, "SCO-E-TERRAIN-COLOR-GATED");
    assert!(!doc.terrain_dirty());
}

#[test]
fn terrain_edit_writes_only_dirty_layer_and_round_trips() {
    let bytes = sample_sco();
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    let parsed0 = parse_sco(&bytes);
    let t0 = parsed0.terrain.as_ref().unwrap();
    let spans: Vec<(usize, usize)> = t0.layers.iter().map(|l| l.rle_span).collect();
    let elev_raw0 = bytes[spans[1].0..spans[1].1].to_vec();
    let color_raw0 = bytes[spans[2].0..spans[2].1].to_vec();
    let elev_before = doc.snapshots_f32_for_test(-7793);

    // Paint one texture cell: u8 layer RLE grows/changes, others stay raw.
    let mut s = stroke(TerrainBrushMode::TexturePaint, 2, &[[1.0, 1.0]]);
    s.radius = 0.6;
    doc.apply_terrain_stroke(&s).unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert!(parsed.is_parseable());
    let t = parsed.terrain.as_ref().unwrap();
    assert_eq!(t.layers.len(), 4);
    assert_eq!(&out[t.layers[1].rle_span.0..t.layers[1].rle_span.1], &elev_raw0[..]);
    assert_eq!(&out[t.layers[2].rle_span.0..t.layers[2].rle_span.1], &color_raw0[..]);
    assert_ne!(&out[t.layers[0].rle_span.0..t.layers[0].rle_span.1], {
        let p = &parsed0;
        let tp = p.terrain.as_ref().unwrap();
        &bytes[tp.layers[0].rle_span.0..tp.layers[0].rle_span.1]
    });
    match t.layers[0].cells.as_ref().unwrap() {
        LayerCells::U8(v) => assert_eq!(v[1 * 5 + 1], 255),
        _ => unreachable!(),
    }
    // Object bytes and AI bytes unchanged.
    assert_eq!(&out[..parsed.objects_span.1], &bytes[..parsed0.objects_span.1]);
    let ai0 = parsed0.ai_span.unwrap();
    let ai = parsed.ai_span.unwrap();
    assert_eq!(&out[ai.0..ai.1], &bytes[ai0.0..ai0.1]);
    // Section size equals span length - 8.
    let tspan = parsed.terrain_span.unwrap();
    assert_eq!(t.declared_size as usize, tspan.1 - tspan.0 - 8);
    // Candidate reparses to same dirty cells; elevation untouched.
    assert_eq!(doc.snapshots_f32_for_test(-7793), elev_before);
    // A second edit in elevation keeps texture unchanged from previous output.
    let mut e = stroke(TerrainBrushMode::Raise, -7793, &[[2.0, 2.0]]);
    e.radius = 0.6;
    e.strength = 2.0;
    doc.apply_terrain_stroke(&e).unwrap();
    let out2 = doc.build_candidate().unwrap();
    let p2 = parse_sco(&out2);
    let t2 = p2.terrain.as_ref().unwrap();
    assert_eq!(
        &out2[t2.layers[0].rle_span.0..t2.layers[0].rle_span.1],
        &out[t.layers[0].rle_span.0..t.layers[0].rle_span.1]
    );
    // Snapshot/restore brings terrain cells and dirty flags back exactly.
    let mut d = EditDoc::from_bytes(&bytes).unwrap();
    let snap0 = d.snapshot();
    d.apply_terrain_stroke(&s).unwrap();
    let snap_tex = d.snapshot();
    d.apply_terrain_stroke(&e).unwrap();
    assert_ne!(d.snapshot(), snap_tex);
    d.restore(snap_tex);
    assert!(d.terrain_dirty());
    assert_eq!(match d.terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    }, match EditDoc::from_bytes(&bytes).unwrap().terrain_cells(-7793).unwrap() {
        LayerCells::F32(v) => v.clone(),
        _ => unreachable!(),
    });
    d.restore(snap0);
    assert!(!d.terrain_dirty());
    assert_eq!(d.build_candidate().unwrap(), bytes);
    // Zero-change stroke does not mark dirty.
    let mut d = EditDoc::from_bytes(&bytes).unwrap();
    let mut zero = stroke(TerrainBrushMode::Raise, -7793, &[[2.0, 2.0]]);
    zero.strength = 0.0;
    assert_eq!(d.apply_terrain_stroke(&zero).unwrap(), 0);
    assert!(!d.terrain_dirty());
}

/// Small localized helpers kept as extension methods in the test file.
trait TestExt {
    fn snapshots_f32_for_test(&self, spec: i32) -> Vec<u32>;
}
impl TestExt for EditDoc {
    fn snapshots_f32_for_test(&self, spec: i32) -> Vec<u32> {
        match self.terrain_cells(spec) {
            Some(LayerCells::F32(v)) => v.iter().map(|x| x.to_bits()).collect(),
            _ => Vec::new(),
        }
    }
}

#[test]
fn layout_encoding_keeps_zero_inside_run_for_dirty_layer_until_painted() {
    // 3x1 path layer: engine run [48, 67, 0] (layout 0 empty + 3 stored).
    let raw = {
        let mut v = Vec::new();
        u32w(&mut v, 0);
        u32w(&mut v, 3);
        v.extend_from_slice(&[48, 67, 0]);
        v
    };
    let t = terrain_section(
        3,
        1,
        &[LayerSpec { spec: 10, name: "path", enabled: 1, payload: Some(raw.clone()) }],
    );
    let bytes = build_sco(Some(&t));
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    // Edit inside the stored run: layout stays valid, same 3-cell run kept
    // (a default zero may remain inside the run), size unchanged.
    let mut s = stroke(TerrainBrushMode::TexturePaint, 10, &[[0.0, 0.0]]);
    s.radius = 0.6;
    s.weight = 0.1;
    doc.apply_terrain_stroke(&s).unwrap();
    let out = doc.build_candidate().unwrap();
    let parsed = parse_sco(&out);
    assert_eq!(
        parsed.terrain.as_ref().unwrap().layers[0].rle_runs,
        vec![RleRun { empty: 0, elems: 3 }]
    );
    assert_eq!(out.len(), bytes.len());

    // 4x1 layout with a real empty gap: stored [48,67,0] then empty=1.
    let mut raw4 = Vec::new();
    u32w(&mut raw4, 0);
    u32w(&mut raw4, 3);
    raw4.extend_from_slice(&[48, 67, 0]);
    u32w(&mut raw4, 1);
    let t4 = terrain_section(
        4,
        1,
        &[LayerSpec { spec: 10, name: "path", enabled: 1, payload: Some(raw4) }],
    );
    let bytes4 = build_sco(Some(&t4));
    let mut d4 = EditDoc::from_bytes(&bytes4).unwrap();
    // Paint a formerly empty cell: layout becomes invalid -> canonical fallback.
    let mut paint_new = stroke(TerrainBrushMode::TexturePaint, 10, &[[3.0, 0.0]]);
    paint_new.radius = 0.6;
    d4.apply_terrain_stroke(&paint_new).unwrap();
    let out4 = d4.build_candidate().unwrap();
    let p4 = parse_sco(&out4);
    let l4 = &p4.terrain.as_ref().unwrap().layers[0];
    assert_eq!(l4.cells, Some(LayerCells::U8(vec![48, 67, 0, 255])));
    // Canonical segmentation of [48,67,0,255]: empty=0 elems=2 then
    // empty=1 elems=1 (the final block reaches the cell total).
    assert_eq!(
        l4.rle_runs,
        vec![
            RleRun { empty: 0, elems: 2 },
            RleRun { empty: 1, elems: 1 }
        ]
    );
}

#[test]
fn opaque_zero_layer_and_no_terrain_refuse_terrain_edits() {
    // No terrain section: objects still editable, terrain ops fail cleanly.
    let bytes = build_sco(None);
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert!(!doc.has_terrain());
    let s = stroke(TerrainBrushMode::TexturePaint, 2, &[[0.0, 0.0]]);
    assert_eq!(doc.apply_terrain_stroke(&s).err().unwrap().code, "SCO-E-NO-TERRAIN");
    doc.set_positions(&[0], Some([9.0, 8.0, 7.0]), None).unwrap();
    assert!(doc.build_candidate().is_ok());

    // 0-layer header stays raw and refuses layer strokes.
    let empty = terrain_section(109, 109, &[]);
    let bytes = build_sco(Some(&empty));
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert_eq!(doc.apply_terrain_stroke(&s).err().unwrap().code, "SCO-E-NO-LAYER");
    doc.set_positions(&[0], Some([1.0, 1.0, 1.0]), None).unwrap();
    let out = doc.build_candidate().unwrap();
    assert_eq!(&out[out.len() - empty.len()..], &empty[..]);

    // Unknown negative layer makes terrain opaque: no terrain edits, object
    // edits keep terrain raw.
    let opaque = {
        let mut content = Vec::new();
        u32w(&mut content, 1);
        u32w(&mut content, 2);
        u32w(&mut content, 2);
        i32w(&mut content, -999);
        tag(&mut content, "mystery");
        u32w(&mut content, 1);
        content.extend_from_slice(&[1, 2, 3, 4]);
        let mut out = Vec::new();
        u32w(&mut out, TERRAIN_MAGIC);
        u32w(&mut out, content.len() as u32);
        out.extend_from_slice(&content);
        out
    };
    let bytes = build_sco(Some(&opaque));
    let mut doc = EditDoc::from_bytes(&bytes).unwrap();
    assert!(doc.terrain_opaque());
    assert_eq!(doc.apply_terrain_stroke(&s).err().unwrap().code, "SCO-E-TERRAIN-OPAQUE");
    doc.set_positions(&[0], Some([4.0, 5.0, 6.0]), None).unwrap();
    let out = doc.build_candidate().unwrap();
    assert_eq!(&out[out.len() - opaque.len()..], &opaque[..]);
}
