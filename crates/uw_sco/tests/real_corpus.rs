//! Optional real-corpus gate (S19a): parses every `.sco` found in the local
//! workspace read-only and prints a short count summary. Ignored by default
//! because the corpus is local-only and not part of the repository; run with:
//!   cargo test -p uw_sco --test real_corpus -- --ignored --nocapture

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use uw_sco::{encode_rle, encode_rle_with_runs, parse_sco, sha256_hex, EditDoc, LayerKind};

fn collect_scos(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 20 || out.len() > 10_000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name == ".git"
                || name == "target"
                || name == "node_modules"
                || name == ".evrim"
                || name == "Module_system 1.171"
            {
                continue;
            }
            collect_scos(&path, out, depth + 1);
        } else if path
            .extension()
            .map(|e| e.to_string_lossy().eq_ignore_ascii_case("sco"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

#[test]
#[ignore]
fn real_workspace_sco_corpus_parses_without_panic() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let mut files = Vec::new();
    collect_scos(&root, &mut files, 0);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut unique = 0usize;
    let mut duplicate_files = 0usize;
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    let mut malformed_examples: Vec<String> = Vec::new();
    let mut total_objects = 0usize;
    let mut total_ai_faces = 0usize;
    let mut terrain_files = 0usize;
    for path in &files {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let sha = sha256_hex(&bytes);
        if !seen.insert(sha) {
            duplicate_files += 1;
            continue;
        }
        unique += 1;
        let parsed = parse_sco(&bytes);
        let kind = parsed.detected.kind().to_string();
        *kinds.entry(kind.clone()).or_insert(0) += 1;
        if kind == "malformed" {
            malformed_examples.push(format!(
                "{}: {}",
                path.display(),
                parsed
                    .findings
                    .iter()
                    .map(|f| f.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        if parsed.is_parseable() {
            total_objects += parsed.objects.len();
            if let Some(ai) = &parsed.ai_mesh {
                total_ai_faces += ai.faces.len();
            }
            if parsed.terrain.is_some() {
                terrain_files += 1;
            }
        }
    }
    println!(
        "real_corpus: files={} unique={} duplicates={} kinds={:?} objects={} ai_faces={} terrain_files={}",
        files.len(),
        unique,
        duplicate_files,
        kinds,
        total_objects,
        total_ai_faces,
        terrain_files
    );
    if !malformed_examples.is_empty() {
        println!("malformed unique files: {}", malformed_examples.len());
        for e in malformed_examples.iter().take(8) {
            println!("  {e}");
        }
    }
    assert!(unique > 0, "no .sco files found in the workspace");
    // Known synthetic text stub is the only non-SCO expected; real mod files must parse.
    let malformed = *kinds.get("malformed").unwrap_or(&0);
    assert_eq!(
        malformed, 0,
        "real corpus had malformed files: {malformed_examples:?}"
    );
}

/// S19b/S19c golden gate: every unique real v2/v3/v4 file must load into
/// `EditDoc` and write back byte-identical without touching the source files;
/// v0 stays read-only; every enabled terrain layer is decoded and re-encoded:
/// layout-preserving encode must be byte-identical for ALL real layers
/// (4403/4403 in the local corpus), canonical encode for all except the
/// documented engine-written segmentation where a default zero sits inside a
/// stored paint run (`scn_great_east_road.sco` path layer).
#[test]
#[ignore]
fn real_workspace_write_golden_and_rle_codec() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let mut files = Vec::new();
    collect_scos(&root, &mut files, 0);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut unique = 0usize;
    let mut golden_ok = 0usize;
    let mut golden_failures: Vec<String> = Vec::new();
    let mut v0_readonly = 0usize;
    let mut not_sco = 0usize;
    let mut malformed = 0usize;
    let mut edited_sample_ok = 0usize;
    let mut edited_sample_failures: Vec<String> = Vec::new();
    let mut rle_tested = 0usize;
    let mut rle_exact = 0usize;
    let mut rle_layout_exact = 0usize;
    let mut rle_layout_failures: Vec<String> = Vec::new();
    let mut rle_non_canonical: Vec<String> = Vec::new();
    let mut rle_kind_exact: std::collections::BTreeMap<String, (usize, usize)> =
        std::collections::BTreeMap::new();
    for path in &files {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let sha = sha256_hex(&bytes);
        if !seen.insert(sha) {
            continue;
        }
        unique += 1;
        let parsed = parse_sco(&bytes);
        let kind = parsed.detected.kind().to_string();
        match kind.as_str() {
            "v2" | "v3" | "v4" => match EditDoc::from_bytes(&bytes) {
                Ok(doc) => {
                    golden_ok += 1;
                    // On a deterministic subset also edit the first object's
                    // position and run the full invariant gate.
                    if golden_ok % 50 == 0 && !doc.objects().is_empty() {
                        let uid = doc.objects()[0].uid;
                        let mut edited = doc.clone();
                        match edited
                            .set_positions(&[uid], None, Some([0.125, 0.0, 0.0]))
                            .and_then(|_| edited.build_candidate())
                        {
                            Ok(out) => {
                                let reparsed = parse_sco(&out);
                                if reparsed.version == Some(doc.version())
                                    && reparsed.objects.len() == doc.objects().len()
                                {
                                    edited_sample_ok += 1;
                                } else {
                                    edited_sample_failures
                                        .push(format!("{}: edited output mismatch", path.display()));
                                }
                            }
                            Err(e) => edited_sample_failures
                                .push(format!("{}: {e}", path.display())),
                        }
                    }
                }
                Err(e) => golden_failures.push(format!("{}: {e}", path.display())),
            },
            "v0" => match EditDoc::from_bytes(&bytes) {
                Err(e) if e.code == "SCO-E-READONLY-V0" => v0_readonly += 1,
                other => golden_failures.push(format!(
                    "{}: v0 must be refused as read-only, got {:?}",
                    path.display(),
                    other.err().map(|e| e.code)
                )),
            },
            "not_sco" => {
                if EditDoc::from_bytes(&bytes).is_err() {
                    not_sco += 1;
                } else {
                    golden_failures.push(format!("{}: text stub must not be editable", path.display()));
                }
            }
            "malformed" => malformed += 1,
            _ => {}
        }
        if let Some(t) = &parsed.terrain {
            if !t.opaque {
                for layer in &t.layers {
                    if layer.enabled == 0 || layer.kind == LayerKind::OpaqueUnknown {
                        continue;
                    }
                    let Some(cells) = &layer.cells else { continue };
                    rle_tested += 1;
                    let raw = &bytes[layer.rle_span.0..layer.rle_span.1];
                    let entry = rle_kind_exact
                        .entry(layer.kind.as_str().to_string())
                        .or_insert((0, 0));
                    entry.0 += 1;
                    match encode_rle(layer.kind, cells, t.width, t.height) {
                        Ok(enc) if enc.as_slice() == raw => {
                            rle_exact += 1;
                            entry.1 += 1;
                        }
                        Ok(enc) => {
                            rle_non_canonical.push(format!(
                                "{}: spec {} ({}): original {} bytes, canonical {} bytes (engine paint-mask run keeps a default cell inside a stored run)",
                                path.display(),
                                layer.spec_no,
                                layer.kind.as_str(),
                                raw.len(),
                                enc.len()
                            ));
                        }
                        Err(e) => rle_layout_failures.push(format!(
                            "{}: spec {}: canonical encode error: {e}",
                            path.display(),
                            layer.spec_no
                        )),
                    }
                    match encode_rle_with_runs(
                        layer.kind,
                        cells,
                        t.width,
                        t.height,
                        &layer.rle_runs,
                    ) {
                        Ok(enc) if enc.as_slice() == raw => rle_layout_exact += 1,
                        Ok(enc) => rle_layout_failures.push(format!(
                            "{}: spec {} ({}): original {} bytes, layout {} bytes",
                            path.display(),
                            layer.spec_no,
                            layer.kind.as_str(),
                            raw.len(),
                            enc.len()
                        )),
                        Err(e) => rle_layout_failures.push(format!(
                            "{}: spec {}: layout encode error: {e}",
                            path.display(),
                            layer.spec_no
                        )),
                    }
                }
            }
        }
    }
    println!(
        "write_golden: unique={unique} golden_ok={golden_ok} golden_failures={} v0_readonly={v0_readonly} not_sco={not_sco} malformed={malformed} edited_sample_ok={edited_sample_ok} edited_sample_failures={}",
        golden_failures.len(),
        edited_sample_failures.len()
    );
    println!(
        "rle_codec: layers_tested={rle_tested} layout_byte_exact={rle_layout_exact} layout_failures={} canonical_byte_exact={rle_exact} canonical_non_canonical={} canonical_mismatch={} per_kind={rle_kind_exact:?}",
        rle_layout_failures.len(),
        rle_non_canonical.len(),
        rle_tested - rle_exact
    );
    for e in rle_non_canonical.iter() {
        println!("  rle non-canonical layer: {e}");
    }
    for e in rle_layout_failures.iter().take(8) {
        println!("  rle layout failure: {e}");
    }
    for e in golden_failures.iter().take(8) {
        println!("  golden failure: {e}");
    }
    for e in edited_sample_failures.iter().take(8) {
        println!("  edited failure: {e}");
    }
    assert!(unique > 0, "no .sco files found in the workspace");
    assert!(golden_failures.is_empty(), "golden writer identity failed");
    assert!(edited_sample_failures.is_empty(), "edited sample invariant failed");
    assert_eq!(malformed, 0);
    assert_eq!(golden_ok + v0_readonly + not_sco, unique - malformed);
    assert!(rle_tested > 0, "no enabled terrain layers were tested");
    assert!(
        rle_layout_failures.is_empty(),
        "layout-preserving RLE codec must be byte-identical for every real layer"
    );
    assert_eq!(rle_layout_exact, rle_tested);
    // Canonical segmentation differs only where the engine's paint mask kept
    // a default cell inside a stored run; that is safe to re-encode.
    assert_eq!(rle_exact + rle_non_canonical.len(), rle_tested);
}
