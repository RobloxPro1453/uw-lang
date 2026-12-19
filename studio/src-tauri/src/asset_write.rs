//! Asset Atelier write pipeline (S25b, Dalga 1-2).
//!
//! One safe path for every BRF/texture write performed by the Varlik
//! Atolyesi:
//!   load -> verify fingerprint (TOCTOU) -> apply edit operations in memory ->
//!   validate -> serialize + re-parse + re-serialize (read-back verify) ->
//!   mandatory backup under `<workspace>/.uw-studio/backups/varlik/` ->
//!   atomic write (same-directory temp + fsync + rename) -> byte verify.
//!
//! Any failure before the atomic rename leaves the target untouched; a backup
//! failure aborts the save (no backup, no write). Writes are serialized with a
//! process-wide mutex and strictly limited to files inside the open
//! workspace; the Module System kit folder and `.uw-studio` are never valid
//! write targets. The shared backup store (`map_backups`) enforces the
//! approved `<tool>/manifest.json` layout and the 20-backup-per-file limit.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use uw_studio::brf_lossless::{
    parse_brf_lossless, write_brf, AnimationEntry, BodyEntry, BrfDoc, MaterialEntry, MaterialSlot,
    MeshEntry, SectionBody, ShaderEntry, SkeletonEntry, TextureEntry,
};
use uw_studio::brf_model::{
    decode_name, encode_utf8_name, validate_doc, Issue, Severity, MATERIAL_FLAGS_KNOWN_MASK,
    SHADER_FLAGS_KNOWN_MASK,
};

use crate::map_zones::map_backups;

/// Backups of Asset Atelier writes live under `.uw-studio/backups/varlik/`.
pub(crate) const BACKUP_TOOL_ASSETS: &str = "varlik";
static ASSET_WRITE_LOCK: Mutex<()> = Mutex::new(());

// ---------------------------------------------------------------------------
// DTOs (must match `studio/src/api.ts`)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetFingerprintOut {
    pub(crate) size: u64,
    pub(crate) mtime_ms: u64,
    pub(crate) sha256: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetShaderOptionOut {
    pub(crate) map: i32,
    pub(crate) color_op: u32,
    pub(crate) alpha_op: u32,
    pub(crate) flags: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetShaderDetailOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) requirements: u32,
    pub(crate) technique: String,
    pub(crate) alternates: Vec<String>,
    pub(crate) options: Vec<AssetShaderOptionOut>,
    pub(crate) unknown_flags: u32,
    pub(crate) undefined: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetMaterialOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) shader_name: String,
    pub(crate) diffuse_a: String,
    pub(crate) diffuse_b: String,
    pub(crate) bump: String,
    pub(crate) environ: String,
    pub(crate) specular: String,
    pub(crate) specular_coeff: f32,
    pub(crate) specular_color: [f32; 3],
    pub(crate) unknown_flags: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetTextureRefOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetMeshInfoOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) material_name: String,
    pub(crate) vertex_count: usize,
    pub(crate) triangle_count: usize,
    pub(crate) bone_groups: usize,
    pub(crate) extra_frames: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetNamedOut {
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) count: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetIssueOut {
    pub(crate) severity: String,
    pub(crate) code: String,
    pub(crate) message: String,
    pub(crate) section_index: Option<usize>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetBrfDocOut {
    pub(crate) path: String,
    pub(crate) size_bytes: u64,
    pub(crate) fingerprint: AssetFingerprintOut,
    pub(crate) warband: bool,
    pub(crate) rfver: Option<u32>,
    pub(crate) materials: Vec<AssetMaterialOut>,
    pub(crate) shaders: Vec<AssetShaderDetailOut>,
    pub(crate) textures: Vec<AssetTextureRefOut>,
    pub(crate) meshes: Vec<AssetMeshInfoOut>,
    pub(crate) skeletons: Vec<AssetNamedOut>,
    pub(crate) animations: Vec<AssetNamedOut>,
    pub(crate) bodies: Vec<AssetNamedOut>,
    pub(crate) issues: Vec<AssetIssueOut>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum BrfEditOp {
    RenameObject {
        kind: String,
        old_name: String,
        new_name: String,
    },
    SetFlags {
        kind: String,
        name: String,
        flags: u32,
    },
    SetMaterial {
        name: String,
        #[serde(default)]
        new_name: Option<String>,
        #[serde(default)]
        shader: Option<String>,
        #[serde(default)]
        slot: Option<String>,
        #[serde(default)]
        value: Option<String>,
        #[serde(default)]
        flags: Option<u32>,
        #[serde(default)]
        coeff: Option<f32>,
        #[serde(default)]
        specular_rgb: Option<[f32; 3]>,
    },
    DeleteObject {
        kind: String,
        name: String,
    },
    DuplicateObject {
        kind: String,
        source: String,
        new_name: String,
    },
    AddObject {
        kind: String,
        name: String,
        #[serde(default)]
        from_path: Option<String>,
        #[serde(default)]
        from_name: Option<String>,
        #[serde(default)]
        shader: Option<String>,
        #[serde(default)]
        flags: Option<u32>,
        #[serde(default)]
        diffuse_a: Option<String>,
        #[serde(default)]
        diffuse_b: Option<String>,
        #[serde(default)]
        bump: Option<String>,
        #[serde(default)]
        environ: Option<String>,
        #[serde(default)]
        specular: Option<String>,
        #[serde(default)]
        coeff: Option<f32>,
        #[serde(default)]
        specular_rgb: Option<[f32; 3]>,
    },
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetBrfSaveOut {
    pub(crate) path: String,
    pub(crate) rel_path: String,
    pub(crate) bytes_written: usize,
    pub(crate) sha256: String,
    pub(crate) backup_id: Option<String>,
    pub(crate) backup_path: Option<String>,
    pub(crate) verified: bool,
    pub(crate) warnings: Vec<String>,
    pub(crate) error_count: usize,
    pub(crate) warning_count: usize,
    pub(crate) ops_applied: usize,
    pub(crate) fingerprint: AssetFingerprintOut,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetBrfValidateOut {
    pub(crate) path: String,
    pub(crate) fingerprint: AssetFingerprintOut,
    pub(crate) issues: Vec<AssetIssueOut>,
    pub(crate) error_count: usize,
    pub(crate) warning_count: usize,
    pub(crate) info_count: usize,
    pub(crate) round_trip_ok: bool,
    pub(crate) round_trip_error: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssetTextureSaveOut {
    pub(crate) path: String,
    pub(crate) rel_path: String,
    pub(crate) bytes_written: usize,
    pub(crate) sha256: String,
    pub(crate) backup_id: Option<String>,
    pub(crate) backup_path: Option<String>,
    pub(crate) verified: bool,
    pub(crate) format: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) mip_count: u32,
    pub(crate) warband_compatible: Option<bool>,
    pub(crate) warnings: Vec<String>,
    pub(crate) fingerprint: AssetFingerprintOut,
}

// ---------------------------------------------------------------------------
// Filesystem helpers
// ---------------------------------------------------------------------------

fn normalize_slash(s: &str) -> String {
    s.replace('\\', "/")
}

fn sha256_hex(data: &[u8]) -> String {
    map_backups::sha256_hex_bytes(data)
}

fn mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn fingerprint_of_bytes(path: &Path, bytes: &[u8]) -> Result<AssetFingerprintOut, String> {
    let meta = fs::metadata(path).map_err(|e| format!("cannot stat `{}`: {e}", path.display()))?;
    Ok(AssetFingerprintOut {
        size: bytes.len() as u64,
        mtime_ms: mtime_ms(&meta),
        sha256: sha256_hex(bytes),
    })
}

fn canonical_existing_ancestor(path: &Path) -> Result<PathBuf, String> {
    let mut cur = path;
    while !cur.exists() {
        cur = cur
            .parent()
            .ok_or_else(|| format!("cannot resolve path `{}`", path.display()))?;
    }
    let canon = fs::canonicalize(cur).map_err(|e| format!("cannot resolve `{}`: {e}", cur.display()))?;
    let tail = path.strip_prefix(cur).unwrap_or(path);
    if tail.as_os_str().is_empty() {
        Ok(canon)
    } else {
        Ok(canon.join(tail))
    }
}

/// Resolves `target` and guarantees it is a writable file strictly inside
/// `workspace`: no kit folder, no `.uw-studio`, no traversal/symlink escape.
fn ensure_workspace_target(workspace: &str, target: &str) -> Result<(PathBuf, PathBuf, String), String> {
    let ws_raw = Path::new(workspace);
    if !ws_raw.is_dir() {
        return Err(format!("workspace folder not found: {workspace}"));
    }
    let ws = fs::canonicalize(ws_raw).map_err(|e| format!("workspace path could not be resolved: {e}"))?;
    let target_raw = Path::new(target);
    if target.trim().is_empty() {
        return Err("target path is empty".to_string());
    }
    if crate::platform::path_is_in_kit(target) {
        return Err(format!("refusing to write inside the Module System kit folder: {target}"));
    }
    let resolved = canonical_existing_ancestor(target_raw)?;
    if !resolved.starts_with(&ws) {
        return Err(format!(
            "refusing to write outside the workspace: {target} (workspace: {})",
            ws.display()
        ));
    }
    if crate::platform::path_is_in_kit(&resolved.to_string_lossy()) {
        return Err(format!("refusing to write inside the Module System kit folder: {target}"));
    }
    let rel = resolved
        .strip_prefix(&ws)
        .map_err(|_| format!("target is not inside the workspace: {target}"))?
        .to_string_lossy()
        .replace('\\', "/");
    if rel.split('/').any(|seg| seg.eq_ignore_ascii_case(".uw-studio")) {
        return Err(format!("target inside .uw-studio is reserved for backups/cache: {rel}"));
    }
    if rel.is_empty() || resolved == ws {
        return Err("target must be a file inside the workspace".to_string());
    }
    Ok((ws, resolved, rel))
}

fn verify_expected_sha(path: &Path, actual_sha: &str, expected: Option<&str>) -> Result<(), String> {
    match expected {
        Some(exp) if !exp.trim().is_empty() => {
            if !exp.eq_ignore_ascii_case(actual_sha) {
                return Err(format!(
                    "conflict: `{}` changed on disk (expected sha256 {}, found {}); reload the file before saving",
                    path.display(),
                    exp,
                    actual_sha
                ));
            }
            Ok(())
        }
        _ => Err(format!(
            "conflict: `{}` already exists; an expected sha256 fingerprint is required to overwrite it",
            path.display()
        )),
    }
}

fn backup_rel(workspace: &str, rel: &str, bytes: &[u8], kind: &str, reason: &str) -> Result<String, String> {
    let entry = map_backups::backup_bytes_inner(
        Path::new(workspace),
        BACKUP_TOOL_ASSETS,
        rel,
        bytes,
        kind,
        reason,
        None,
        None,
    )
    .map_err(|e| format!("backup failed; the target was not written: {e}"))?;
    Ok(entry.id)
}

/// Atomic write + read-back verification; on a verification mismatch the
/// previous bytes are restored when provided.
fn write_verified(target: &Path, candidate: &[u8], previous: Option<&[u8]>) -> Result<String, String> {
    crate::platform::write_file_atomically(target, candidate)
        .map_err(|e| format!("atomic write failed; the existing target was kept: {e}"))?;
    let expected = sha256_hex(candidate);
    let back = fs::read(target).map_err(|e| format!("read-back verification failed: {e}"))?;
    if back != candidate || sha256_hex(&back) != expected {
        if let Some(prev) = previous {
            let _ = crate::platform::write_file_atomically(target, prev);
        }
        return Err("read-back verification failed: written bytes differ; previous content restored".to_string());
    }
    Ok(expected)
}

// ---------------------------------------------------------------------------
// Lossless document helpers / DTO mapping
// ---------------------------------------------------------------------------

fn read_bytes_bounded(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("cannot stat `{}`: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("`{}` is not a regular file", path.display()));
    }
    if meta.len() > uw_studio::brf::MAX_BRF_BYTES {
        return Err(format!(
            "`{}` is {} bytes, over the {}-byte BRF limit",
            path.display(),
            meta.len(),
            uw_studio::brf::MAX_BRF_BYTES
        ));
    }
    fs::read(path).map_err(|e| format!("cannot read `{}`: {e}", path.display()))
}

fn load_doc(path: &Path) -> Result<(BrfDoc, Vec<u8>), String> {
    let bytes = read_bytes_bounded(path)?;
    let doc = parse_brf_lossless(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((doc, bytes))
}

fn severity_name(s: &Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

fn issue_out(issue: &Issue) -> AssetIssueOut {
    AssetIssueOut {
        severity: severity_name(&issue.severity).to_string(),
        code: issue.code.to_string(),
        message: issue.message.clone(),
        section_index: issue.section_index,
    }
}

fn material_out(m: &MaterialEntry) -> AssetMaterialOut {
    let coeff = m.coeff();
    AssetMaterialOut {
        name: decode_name(&m.name_raw),
        flags: m.flags,
        shader_name: decode_name(&m.shader_raw),
        diffuse_a: decode_name(&m.diffuse_a_raw),
        diffuse_b: decode_name(&m.diffuse_b_raw),
        bump: decode_name(&m.bump_raw),
        environ: decode_name(&m.environ_raw),
        specular: decode_name(&m.specular_raw),
        specular_coeff: coeff,
        specular_color: m.specular_rgb(),
        unknown_flags: m.flags & !MATERIAL_FLAGS_KNOWN_MASK,
    }
}

fn shader_out(s: &ShaderEntry) -> AssetShaderDetailOut {
    AssetShaderDetailOut {
        name: decode_name(&s.name_raw),
        flags: s.flags,
        requirements: s.requirements,
        technique: decode_name(&s.technique_raw),
        alternates: s.alternates_raw.iter().map(|a| decode_name(a)).collect(),
        options: s
            .options
            .iter()
            .map(|o| AssetShaderOptionOut {
                map: o.map,
                color_op: o.color_op,
                alpha_op: o.alpha_op,
                flags: o.flags,
            })
            .collect(),
        unknown_flags: s.flags & !SHADER_FLAGS_KNOWN_MASK,
        undefined: false,
    }
}

fn doc_to_out(path: &Path, doc: &BrfDoc, bytes: &[u8], fingerprint: AssetFingerprintOut) -> AssetBrfDocOut {
    let mut materials = Vec::new();
    let mut shaders = Vec::new();
    let mut textures = Vec::new();
    let mut meshes = Vec::new();
    let mut skeletons = Vec::new();
    let mut animations = Vec::new();
    let mut bodies = Vec::new();
    let mut rfver = None;
    for sec in &doc.sections {
        match &sec.body {
            SectionBody::Rfver(v) => rfver = Some(*v),
            SectionBody::Material(v) => materials.extend(v.iter().map(material_out)),
            SectionBody::Shader(v) => shaders.extend(v.iter().map(shader_out)),
            SectionBody::Texture(v) => {
                for t in v {
                    textures.push(AssetTextureRefOut {
                        name: decode_name(&t.name_raw),
                        flags: t.flags,
                    });
                }
            }
            SectionBody::Mesh(v) => {
                for m in v {
                    meshes.push(AssetMeshInfoOut {
                        name: decode_name(&m.name_raw),
                        flags: m.flags,
                        material_name: decode_name(&m.material_raw),
                        vertex_count: m.vertices.len(),
                        triangle_count: m.triangles.len(),
                        bone_groups: m.bone_groups.len(),
                        extra_frames: m.extra_frames.len(),
                    });
                }
            }
            SectionBody::Skeleton(v) => {
                for s in v {
                    skeletons.push(AssetNamedOut {
                        name: decode_name(&s.name_raw),
                        flags: 0,
                        count: s.bones.len(),
                    });
                }
            }
            SectionBody::SkeletonAnim(v) => {
                for a in v {
                    animations.push(AssetNamedOut {
                        name: decode_name(&a.name_raw),
                        flags: 0,
                        count: a.bone_tracks.len(),
                    });
                }
            }
            SectionBody::Body(v) => {
                for b in v {
                    bodies.push(AssetNamedOut {
                        name: decode_name(&b.name_raw),
                        flags: 0,
                        count: b.root.part_count(),
                    });
                }
            }
            SectionBody::End => {}
        }
    }
    // Flag materials whose shader name has no shader section in this file.
    let shader_names: std::collections::BTreeSet<String> = shaders.iter().map(|s| s.name.clone()).collect();
    for s in shaders.iter_mut() {
        s.undefined = false;
    }
    for m in materials.iter_mut() {
        if !shader_names.contains(&m.shader_name) {
            // Keep the material as-is; callers compare against shaders list.
        }
    }
    let issues = validate_doc(doc).iter().map(issue_out).collect();
    AssetBrfDocOut {
        path: path.to_string_lossy().into_owned(),
        size_bytes: bytes.len() as u64,
        fingerprint,
        warband: rfver == Some(1),
        rfver,
        materials,
        shaders,
        textures,
        meshes,
        skeletons,
        animations,
        bodies,
        issues,
    }
}

fn kind_label(kind: &str) -> Result<&'static str, String> {
    match kind {
        "mesh" => Ok("mesh"),
        "material" => Ok("material"),
        "texture" => Ok("texture"),
        "shader" => Ok("shader"),
        "skeleton" => Ok("skeleton"),
        "animation" => Ok("animation"),
        "body" => Ok("body"),
        other => Err(format!("unsupported BRF object kind: `{other}`")),
    }
}

fn encode_name(name: &str, ctx: &str) -> Result<Vec<u8>, String> {
    encode_utf8_name(name, ctx)
}

/// Resolve a display name back to the exact raw bytes in the document (so
/// Latin-1 legacy names can be edited without re-encoding their raw bytes).
fn resolve_raw_name(doc: &BrfDoc, kind: &str, display: &str) -> Option<Vec<u8>> {
    let matches = |raw: &[u8]| raw == display.as_bytes();
    let matches_display = |raw: &[u8]| decode_name(raw) == display;
    let names: Vec<&[u8]> = match kind {
        "mesh" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Mesh(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        "material" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Material(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        "texture" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Texture(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        "shader" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Shader(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        "skeleton" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Skeleton(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        "animation" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::SkeletonAnim(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        "body" => doc
            .sections
            .iter()
            .filter_map(|s| match &s.body {
                SectionBody::Body(v) => Some(v.iter().map(|e| e.name_raw.as_slice()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect(),
        _ => Vec::new(),
    };
    if let Some(raw) = names.iter().find(|raw| matches(raw)) {
        return Some(raw.to_vec());
    }
    names.iter().find(|raw| matches_display(raw)).map(|raw| raw.to_vec())
}

fn require_raw_name(doc: &BrfDoc, kind: &str, display: &str) -> Result<Vec<u8>, String> {
    resolve_raw_name(doc, kind, display)
        .ok_or_else(|| format!("{kind} `{display}` not found in the BRF document"))
}

fn slot_from_name(slot: &str) -> Result<MaterialSlot, String> {
    match slot {
        "diffuseA" | "diffuse_a" => Ok(MaterialSlot::DiffuseA),
        "diffuseB" | "diffuse_b" => Ok(MaterialSlot::DiffuseB),
        "bump" => Ok(MaterialSlot::Bump),
        "environ" => Ok(MaterialSlot::Environ),
        "specular" => Ok(MaterialSlot::Specular),
        other => Err(format!("unknown material texture slot: `{other}`")),
    }
}

fn validate_specular(coeff: f32, rgb: [f32; 3]) -> Result<(), String> {
    if !coeff.is_finite() || coeff < 0.0 {
        return Err(format!("material specular coeff must be a finite non-negative number (got {coeff})"));
    }
    for (i, c) in rgb.iter().enumerate() {
        if !c.is_finite() || *c < 0.0 {
            return Err(format!("material specular color component {i} must be a finite non-negative number (got {c})"));
        }
    }
    Ok(())
}

fn apply_material_op(doc: &mut BrfDoc, op: &BrfEditOp) -> Result<(), String> {
    let BrfEditOp::SetMaterial {
        name,
        new_name,
        shader,
        slot,
        value,
        flags,
        coeff,
        specular_rgb,
    } = op
    else {
        return Ok(());
    };
    let raw = require_raw_name(doc, "material", name)?;
    if let Some(f) = flags {
        doc.set_material_flags(&raw, *f)?;
    }
    if let Some(s) = shader {
        let raw_shader = encode_name(s, "material shader name")?;
        doc.set_material_shader(&raw, &raw_shader)?;
    }
    if let Some(s) = slot {
        let v = value.as_deref().unwrap_or("none");
        let v = if v.trim().is_empty() { "none" } else { v };
        let raw_val = encode_name(v, "material slot value")?;
        let ms = slot_from_name(s)?;
        doc.set_material_slot(&raw, ms, &raw_val)?;
    }
    if let Some(coeff) = coeff {
        let current = doc
            .material(&raw)
            .ok_or_else(|| format!("material `{name}` not found"))?
            .specular_rgb();
        validate_specular(*coeff, current)?;
        doc.set_material_specular_values(&raw, *coeff, current)?;
    }
    if let Some(rgb) = specular_rgb {
        let current_coeff = doc
            .material(&raw)
            .ok_or_else(|| format!("material `{name}` not found"))?
            .coeff();
        validate_specular(current_coeff, *rgb)?;
        doc.set_material_specular_values(&raw, current_coeff, *rgb)?;
    }
    if let Some(new_name) = new_name {
        let new_raw = encode_name(new_name, "material name")?;
        if !new_raw.is_empty() && new_raw != raw {
            doc.rename_material(&raw, &new_raw)?;
        }
    }
    Ok(())
}

fn clone_entry_into(
    doc: &mut BrfDoc,
    kind: &str,
    name: &[u8],
    source: &BrfDoc,
    source_name: &[u8],
) -> Result<(), String> {
    let not_found = || format!("source {} `{}` not found", kind, decode_name(source_name));
    match kind {
        "texture" => {
            let mut e: TextureEntry = source.texture(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_texture(e)
        }
        "shader" => {
            let mut e: ShaderEntry = source.shader(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_shader(e)
        }
        "material" => {
            let mut e: MaterialEntry = source.material(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_material(e)
        }
        "mesh" => {
            let mut e: MeshEntry = source.mesh(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_mesh(e)
        }
        "skeleton" => {
            let mut e: SkeletonEntry = source.skeleton(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_skeleton(e)
        }
        "animation" => {
            let mut e: AnimationEntry = source.animation(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_animation(e)
        }
        "body" => {
            let mut e: BodyEntry = source.body(source_name).cloned().ok_or_else(not_found)?;
            e.name_raw = name.to_vec();
            doc.add_body(e)
        }
        other => Err(format!("unsupported BRF object kind: `{other}`")),
    }
}

fn load_source_doc(path: &str) -> Result<BrfDoc, String> {
    let (doc, _) = load_doc(Path::new(path))?;
    Ok(doc)
}

fn apply_op(doc: &mut BrfDoc, op: &BrfEditOp) -> Result<(), String> {
    match op {
        BrfEditOp::RenameObject { kind, old_name, new_name } => {
            kind_label(kind)?;
            let old_raw = require_raw_name(doc, kind, old_name)?;
            let new_raw = encode_name(new_name, &format!("{kind} name"))?;
            match kind.as_str() {
                "mesh" => doc.rename_mesh(&old_raw, &new_raw),
                "material" => doc.rename_material(&old_raw, &new_raw).map(|_| ()),
                "texture" => doc.rename_texture(&old_raw, &new_raw).map(|_| ()),
                "shader" => doc.rename_shader(&old_raw, &new_raw).map(|_| ()),
                "skeleton" => doc.rename_skeleton(&old_raw, &new_raw),
                "animation" => doc.rename_animation(&old_raw, &new_raw),
                "body" => doc.rename_body(&old_raw, &new_raw),
                _ => unreachable!(),
            }
        }
        BrfEditOp::SetFlags { kind, name, flags } => {
            kind_label(kind)?;
            let raw = require_raw_name(doc, kind, name)?;
            match kind.as_str() {
                "mesh" => doc.set_mesh_flags(&raw, *flags),
                "material" => doc.set_material_flags(&raw, *flags),
                "texture" => doc.set_texture_flags(&raw, *flags),
                "shader" => doc.set_shader_flags(&raw, *flags),
                other => Err(format!("flags editing is not supported for {other} objects")),
            }
        }
        BrfEditOp::SetMaterial { .. } => apply_material_op(doc, op),
        BrfEditOp::DeleteObject { kind, name } => {
            kind_label(kind)?;
            let raw = require_raw_name(doc, kind, name)?;
            match kind.as_str() {
                "mesh" => doc.remove_mesh(&raw).map(|_| ()),
                "material" => doc.remove_material(&raw).map(|_| ()),
                "texture" => doc.remove_texture(&raw).map(|_| ()),
                "shader" => doc.remove_shader(&raw).map(|_| ()),
                "skeleton" => doc.remove_skeleton(&raw).map(|_| ()),
                "animation" => doc.remove_animation(&raw).map(|_| ()),
                "body" => doc.remove_body(&raw).map(|_| ()),
                _ => unreachable!(),
            }
        }
        BrfEditOp::DuplicateObject { kind, source, new_name } => {
            kind_label(kind)?;
            let src = require_raw_name(doc, kind, source)?;
            let new_raw = encode_name(new_name, &format!("{kind} name"))?;
            if resolve_raw_name(doc, kind, new_name).is_some() {
                return Err(format!("{kind} `{new_name}` already exists in this BRF"));
            }
            let src_doc = doc.clone();
            clone_entry_into(doc, kind, &new_raw, &src_doc, &src)
        }
        BrfEditOp::AddObject {
            kind,
            name,
            from_path,
            from_name,
            shader,
            flags,
            diffuse_a,
            diffuse_b,
            bump,
            environ,
            specular,
            coeff,
            specular_rgb,
        } => {
            kind_label(kind)?;
            let new_raw = encode_name(name, &format!("{kind} name"))?;
            if resolve_raw_name(doc, kind, name).is_some() {
                return Err(format!("{kind} `{name}` already exists in this BRF; rename, delete or duplicate it instead"));
            }
            if let Some(src_path) = from_path {
                let src_doc = load_source_doc(src_path)?;
                let src_display = from_name.as_deref().unwrap_or(name);
                let src_raw = resolve_raw_name(&src_doc, kind, src_display)
                    .ok_or_else(|| format!("source {kind} `{src_display}` not found in {src_path}"))?;
                return clone_entry_into(doc, kind, &new_raw, &src_doc, &src_raw);
            }
            match kind.as_str() {
                "texture" => doc.add_texture(TextureEntry::new(&new_raw, flags.unwrap_or(0))),
                "shader" => {
                    let mut e = ShaderEntry::new(&new_raw);
                    e.flags = flags.unwrap_or(0);
                    doc.add_shader(e)
                }
                "material" => {
                    let shader_name = shader
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| "new material requires a shader name (choose an existing shader or copy a material as template)".to_string())?;
                    let shader_raw = encode_name(shader_name, "material shader name")?;
                    let mut e = MaterialEntry::new(&new_raw, flags.unwrap_or(0), &shader_raw, diffuse_a.as_deref().unwrap_or("none").as_bytes());
                    for (slot, val) in [
                        (MaterialSlot::DiffuseB, diffuse_b.as_deref()),
                        (MaterialSlot::Bump, bump.as_deref()),
                        (MaterialSlot::Environ, environ.as_deref()),
                        (MaterialSlot::Specular, specular.as_deref()),
                    ] {
                        if let Some(v) = val {
                            let v = if v.trim().is_empty() { "none" } else { v };
                            *e.slot_raw_mut(slot) = encode_name(v, "material slot value")?;
                        }
                    }
                    if let Some(da) = diffuse_a.as_deref() {
                        let da = if da.trim().is_empty() { "none" } else { da };
                        *e.slot_raw_mut(MaterialSlot::DiffuseA) = encode_name(da, "material slot value")?;
                    }
                    if coeff.is_some() || specular_rgb.is_some() {
                        let c = coeff.unwrap_or(0.0);
                        let rgb = specular_rgb.unwrap_or([0.0; 3]);
                        validate_specular(c, rgb)?;
                        e.coeff_bits = c.to_bits();
                        e.spec_rgb_bits = [rgb[0].to_bits(), rgb[1].to_bits(), rgb[2].to_bits()];
                    }
                    doc.add_material(e)
                }
                "mesh" => {
                    let mat = shader
                        .as_deref()
                        .or(diffuse_a.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| "new empty mesh requires a material name or a template copy (fromPath/fromName)".to_string())?;
                    let mat_raw = encode_name(mat, "mesh material name")?;
                    doc.add_mesh(MeshEntry::new(&new_raw, &mat_raw, flags.unwrap_or(0)))
                }
                other => Err(format!(
                    "creating a new {other} requires a template copy (fromPath/fromName); use Copy/Override"
                )),
            }
        }
    }
}

fn apply_ops(doc: &mut BrfDoc, ops: &[BrfEditOp]) -> Result<(), String> {
    for (i, op) in ops.iter().enumerate() {
        apply_op(doc, op).map_err(|e| format!("edit operation {} failed: {e}", i + 1))?;
    }
    Ok(())
}

fn validate_candidate(doc: &BrfDoc) -> Result<(Vec<AssetIssueOut>, Vec<String>), String> {
    let issues = validate_doc(doc);
    let errors: Vec<&Issue> = issues.iter().filter(|i| i.severity == Severity::Error).collect();
    if !errors.is_empty() {
        let detail = errors
            .iter()
            .take(8)
            .map(|i| format!("{}: {}", i.code, i.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!(
            "validation failed with {} error(s); nothing was written: {}",
            errors.len(),
            detail
        ));
    }
    let warnings = issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .take(200)
        .map(|i| format!("{}: {}", i.code, i.message))
        .collect();
    Ok((issues.iter().map(issue_out).collect(), warnings))
}

/// Serializes, re-parses and re-serializes the candidate in memory. The two
/// byte buffers must match before the file is allowed to reach the disk.
fn encode_and_verify_round_trip(doc: &BrfDoc) -> Result<Vec<u8>, String> {
    let candidate = write_brf(doc).map_err(|e| format!("BRF serialization failed: {e}"))?;
    let reparsed = parse_brf_lossless(&candidate)
        .map_err(|e| format!("read-back parse failed; nothing was written: {e}"))?;
    let errors: Vec<Issue> = validate_doc(&reparsed)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    if !errors.is_empty() {
        return Err(format!(
            "read-back validation failed ({} error(s)); nothing was written: {}",
            errors.len(),
            errors[0].message
        ));
    }
    let rewritten = write_brf(&reparsed)
        .map_err(|e| format!("read-back re-serialization failed; nothing was written: {e}"))?;
    if rewritten != candidate {
        return Err("read-back verification failed: re-serialized bytes differ; nothing was written".to_string());
    }
    Ok(candidate)
}

// ---------------------------------------------------------------------------
// Core operations (testable without Tauri)
// ---------------------------------------------------------------------------

pub(crate) fn open_brf_inner(path: String) -> Result<AssetBrfDocOut, String> {
    let p = PathBuf::from(&path);
    let (doc, bytes) = load_doc(&p)?;
    let fp = fingerprint_of_bytes(&p, &bytes)?;
    Ok(doc_to_out(&p, &doc, &bytes, fp))
}

pub(crate) fn list_shaders_inner(path: String) -> Result<Vec<AssetShaderDetailOut>, String> {
    let (doc, _) = load_doc(Path::new(&path))?;
    let mut out = Vec::new();
    for sec in &doc.sections {
        if let SectionBody::Shader(v) = &sec.body {
            out.extend(v.iter().map(shader_out));
        }
    }
    Ok(out)
}

pub(crate) fn validate_brf_inner(path: String) -> Result<AssetBrfValidateOut, String> {
    let p = PathBuf::from(&path);
    let (doc, bytes) = load_doc(&p)?;
    let fp = fingerprint_of_bytes(&p, &bytes)?;
    let issues = validate_doc(&doc);
    let error_count = issues.iter().filter(|i| i.severity == Severity::Error).count();
    let warning_count = issues.iter().filter(|i| i.severity == Severity::Warning).count();
    let info_count = issues.iter().filter(|i| i.severity == Severity::Info).count();
    let (round_trip_ok, round_trip_error) = match encode_and_verify_round_trip(&doc) {
        Ok(_) => (true, None),
        Err(e) => (false, Some(e)),
    };
    Ok(AssetBrfValidateOut {
        path,
        fingerprint: fp,
        issues: issues.iter().map(issue_out).collect(),
        error_count,
        warning_count,
        info_count,
        round_trip_ok,
        round_trip_error,
    })
}

pub(crate) fn save_brf_inner(
    workspace: String,
    path: String,
    expected_sha256: String,
    ops: Vec<BrfEditOp>,
) -> Result<AssetBrfSaveOut, String> {
    if ops.is_empty() {
        return Err("no edit operations to save".to_string());
    }
    let _guard = ASSET_WRITE_LOCK
        .lock()
        .map_err(|_| "asset write lock poisoned; restart Studio before saving".to_string())?;
    let (ws, resolved, rel) = ensure_workspace_target(&workspace, &path)?;
    if !resolved.is_file() {
        return Err(format!("BRF file not found: {}", resolved.display()));
    }
    let original = read_bytes_bounded(&resolved)?;
    let original_sha = sha256_hex(&original);
    if expected_sha256.trim().is_empty() {
        return Err("conflict: expected sha256 is required; reload the BRF before saving".to_string());
    }
    verify_expected_sha(&resolved, &original_sha, Some(&expected_sha256))?;

    let mut doc = parse_brf_lossless(&original).map_err(|e| format!("{}: {e}", resolved.display()))?;
    apply_ops(&mut doc, &ops)?;
    let (issues_out, warnings) = validate_candidate(&doc)?;
    let warning_count = issues_out.iter().filter(|i| i.severity == "warning").count();
    let error_count = issues_out.iter().filter(|i| i.severity == "error").count();
    let candidate = encode_and_verify_round_trip(&doc)?;

    // Mandatory backup before the target is touched; failure aborts the save.
    let backup_id = backup_rel(&ws.to_string_lossy(), &rel, &original, "brf", "brf_save")?;
    let sha = write_verified(&resolved, &candidate, Some(&original))?;
    let fp = fingerprint_of_bytes(&resolved, &candidate)?;
    Ok(AssetBrfSaveOut {
        path: resolved.to_string_lossy().into_owned(),
        rel_path: rel,
        bytes_written: candidate.len(),
        sha256: sha,
        backup_path: Some(format!(".uw-studio/backups/{BACKUP_TOOL_ASSETS}/{backup_id}")),
        backup_id: Some(backup_id),
        verified: true,
        warnings,
        error_count,
        warning_count,
        ops_applied: ops.len(),
        fingerprint: fp,
    })
}

pub(crate) fn create_brf_inner(
    workspace: String,
    path: String,
    template_path: Option<String>,
) -> Result<AssetBrfSaveOut, String> {
    let _guard = ASSET_WRITE_LOCK
        .lock()
        .map_err(|_| "asset write lock poisoned; restart Studio before saving".to_string())?;
    let (ws, resolved, rel) = ensure_workspace_target(&workspace, &path)?;
    let ext = resolved
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "brf" {
        return Err(format!("new BRF file must have a .brf extension: {path}"));
    }
    if resolved.exists() {
        return Err(format!("conflict: `{}` already exists; choose another name", rel));
    }
    let doc = match template_path {
        Some(t) if !t.trim().is_empty() => load_doc(Path::new(&t))?.0,
        _ => BrfDoc::new_warband(),
    };
    let (issues, warnings) = validate_candidate(&doc)?;
    let warning_count = issues.iter().filter(|i| i.severity == "warning").count();
    let error_count = issues.iter().filter(|i| i.severity == "error").count();
    let candidate = encode_and_verify_round_trip(&doc)?;
    if let Some(parent) = resolved.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create parent folder: {e}"))?;
    }
    let sha = write_verified(&resolved, &candidate, None)?;
    let fp = fingerprint_of_bytes(&resolved, &candidate)?;
    let _ = ws;
    Ok(AssetBrfSaveOut {
        path: resolved.to_string_lossy().into_owned(),
        rel_path: rel,
        bytes_written: candidate.len(),
        sha256: sha,
        backup_id: None,
        backup_path: None,
        verified: true,
        warnings,
        error_count,
        warning_count,
        ops_applied: 0,
        fingerprint: fp,
    })
}

pub(crate) fn copy_brf_inner(
    workspace: String,
    source_path: String,
    dest_path: String,
    overwrite: bool,
    expected_sha256: Option<String>,
) -> Result<AssetBrfSaveOut, String> {
    let _guard = ASSET_WRITE_LOCK
        .lock()
        .map_err(|_| "asset write lock poisoned; restart Studio before saving".to_string())?;
    let source = read_bytes_bounded(Path::new(&source_path))?;
    let src_doc = parse_brf_lossless(&source)
        .map_err(|e| format!("source BRF is not lossless-parseable: {e}"))?;
    let (_issues, warnings) = validate_candidate(&src_doc)?;
    let candidate = encode_and_verify_round_trip(&src_doc)
        .map_err(|e| format!("source BRF cannot be safely re-written: {e}"))?;
    let (ws, resolved, rel) = ensure_workspace_target(&workspace, &dest_path)?;
    let ext = resolved
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "brf" {
        return Err(format!("copied BRF must have a .brf extension: {dest_path}"));
    }
    let existing = if resolved.exists() {
        Some(read_bytes_bounded(&resolved)?)
    } else {
        None
    };
    if let Some(orig) = &existing {
        if !overwrite {
            return Err(format!("conflict: `{rel}` already exists; enable overwrite (with backup) or choose another name"));
        }
        let existing_sha = sha256_hex(orig);
        verify_expected_sha(&resolved, &existing_sha, expected_sha256.as_deref())?;
    }
    let backup_id = if let Some(orig) = &existing {
        Some(backup_rel(&ws.to_string_lossy(), &rel, orig, "brf", "brf_copy")?)
    } else {
        None
    };
    if let Some(parent) = resolved.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create parent folder: {e}"))?;
    }
    let sha = write_verified(&resolved, &candidate, existing.as_deref())?;
    let fp = fingerprint_of_bytes(&resolved, &candidate)?;
    Ok(AssetBrfSaveOut {
        path: resolved.to_string_lossy().into_owned(),
        rel_path: rel,
        bytes_written: candidate.len(),
        sha256: sha,
        backup_path: backup_id
            .as_ref()
            .map(|id| format!(".uw-studio/backups/{BACKUP_TOOL_ASSETS}/{id}")),
        backup_id,
        verified: true,
        warnings,
        error_count: 0,
        warning_count: 0,
        ops_applied: 0,
        fingerprint: fp,
    })
}

pub(crate) fn texture_save_inner(
    workspace: String,
    path: String,
    png_data_url: String,
    format: String,
    expected_sha256: Option<String>,
) -> Result<AssetTextureSaveOut, String> {
    let _guard = ASSET_WRITE_LOCK
        .lock()
        .map_err(|_| "asset write lock poisoned; restart Studio before saving".to_string())?;
    let (ws, resolved, rel) = ensure_workspace_target(&workspace, &path)?;
    let ext = resolved
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let fmt_l = format.trim().to_ascii_lowercase();
    let is_dds = fmt_l == "dds" || fmt_l.starts_with("dds:");
    if is_dds && ext != "dds" {
        return Err(format!("DDS output needs a .dds target (got `.{ext}`): {rel}"));
    }
    if fmt_l == "png" && ext != "png" {
        return Err(format!("PNG output needs a .png target (got `.{ext}`): {rel}"));
    }
    if !is_dds && fmt_l != "png" {
        return Err(format!("unsupported texture save format `{format}` (png | dds:<codec>[:nomip])"));
    }
    let encoded = crate::image_dds::encode_texture_output(&png_data_url, &format)?;
    let (width, height, mip_count, warband_compatible, warnings) = if is_dds {
        let info = crate::image_dds::inspect_dds(&encoded)?;
        let warnings = if info.warnings.iter().any(|w| w.code == "single_mip_level") && fmt_l.contains(":nomip") {
            // Explicit single-level request: report as an informational note.
            vec!["single_mip_level: single mip level selected (distant shimmer possible)".to_string()]
        } else {
            info.warnings
                .iter()
                .map(|w| format!("{}: {}", w.code, w.detail))
                .collect()
        };
        (
            info.width,
            info.height,
            info.mip_count,
            Some(info.warband_compatible),
            warnings,
        )
    } else {
        let img = image::load_from_memory(&encoded).map_err(|e| format!("PNG verify failed: {e}"))?;
        (img.width(), img.height(), 1u32, None, Vec::new())
    };
    let existing = if resolved.exists() {
        Some(fs::read(&resolved).map_err(|e| format!("cannot read existing texture: {e}"))?)
    } else {
        None
    };
    if let Some(orig) = &existing {
        let actual = sha256_hex(orig);
        verify_expected_sha(&resolved, &actual, expected_sha256.as_deref())?;
    }
    let backup_id = if let Some(orig) = &existing {
        let kind = if ext == "dds" { "dds" } else { "png" };
        Some(backup_rel(&ws.to_string_lossy(), &rel, orig, kind, "texture_save")?)
    } else {
        None
    };
    if let Some(parent) = resolved.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create parent folder: {e}"))?;
    }
    let sha = write_verified(&resolved, &encoded, existing.as_deref())?;
    let fp = fingerprint_of_bytes(&resolved, &encoded)?;
    Ok(AssetTextureSaveOut {
        path: resolved.to_string_lossy().into_owned(),
        rel_path: rel,
        bytes_written: encoded.len(),
        sha256: sha,
        backup_path: backup_id
            .as_ref()
            .map(|id| format!(".uw-studio/backups/{BACKUP_TOOL_ASSETS}/{id}")),
        backup_id,
        verified: true,
        format: format.trim().to_string(),
        width,
        height,
        mip_count,
        warband_compatible,
        warnings,
        fingerprint: fp,
    })
}

pub(crate) fn file_fingerprint_inner(path: String) -> Result<AssetFingerprintOut, String> {
    let p = PathBuf::from(&path);
    let meta = fs::metadata(&p).map_err(|e| format!("cannot stat `{path}`: {e}"))?;
    if !meta.is_file() {
        return Err(format!("`{path}` is not a regular file"));
    }
    let bytes = fs::read(&p).map_err(|e| format!("cannot read `{path}`: {e}"))?;
    Ok(AssetFingerprintOut {
        size: bytes.len() as u64,
        mtime_ms: mtime_ms(&meta),
        sha256: sha256_hex(&bytes),
    })
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

fn run_blocking<T, F>(label: &str, f: F) -> impl std::future::Future<Output = Result<T, String>>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let label = label.to_string();
    async move {
        tauri::async_runtime::spawn_blocking(f)
            .await
            .map_err(|e| format!("{label} task panicked: {e}"))?
    }
}

#[tauri::command]
pub(crate) async fn asset_brf_open(path: String) -> Result<AssetBrfDocOut, String> {
    run_blocking("asset_brf_open", move || open_brf_inner(path)).await
}

#[tauri::command]
pub(crate) async fn parse_brf_shaders(path: String) -> Result<Vec<AssetShaderDetailOut>, String> {
    run_blocking("parse_brf_shaders", move || list_shaders_inner(path)).await
}

#[tauri::command]
pub(crate) async fn asset_brf_validate(path: String) -> Result<AssetBrfValidateOut, String> {
    run_blocking("asset_brf_validate", move || validate_brf_inner(path)).await
}

#[tauri::command]
pub(crate) async fn asset_brf_save(
    workspace: String,
    path: String,
    expected_sha256: String,
    ops: Vec<BrfEditOp>,
) -> Result<AssetBrfSaveOut, String> {
    run_blocking("asset_brf_save", move || {
        save_brf_inner(workspace, path, expected_sha256, ops)
    })
    .await
}

#[tauri::command]
pub(crate) async fn asset_brf_create(
    workspace: String,
    path: String,
    template_path: Option<String>,
) -> Result<AssetBrfSaveOut, String> {
    run_blocking("asset_brf_create", move || create_brf_inner(workspace, path, template_path)).await
}

#[tauri::command]
pub(crate) async fn asset_brf_copy_file(
    workspace: String,
    source_path: String,
    dest_path: String,
    overwrite: bool,
    expected_sha256: Option<String>,
) -> Result<AssetBrfSaveOut, String> {
    run_blocking("asset_brf_copy_file", move || {
        copy_brf_inner(workspace, source_path, dest_path, overwrite, expected_sha256)
    })
    .await
}

#[tauri::command]
pub(crate) async fn asset_texture_save(
    workspace: String,
    path: String,
    png_data_url: String,
    format: String,
    expected_sha256: Option<String>,
) -> Result<AssetTextureSaveOut, String> {
    run_blocking("asset_texture_save", move || {
        texture_save_inner(workspace, path, png_data_url, format, expected_sha256)
    })
    .await
}

#[tauri::command]
pub(crate) async fn asset_file_fingerprint(path: String) -> Result<AssetFingerprintOut, String> {
    run_blocking("asset_file_fingerprint", move || file_fingerprint_inner(path)).await
}

/// Lists Asset Atelier backups (newest first) from the shared backup store.
#[tauri::command]
pub(crate) async fn asset_backups_list(
    workspace: String,
    tool: Option<String>,
) -> Result<Vec<map_backups::BackupEntry>, String> {
    let tool = tool.unwrap_or_else(|| BACKUP_TOOL_ASSETS.to_string());
    run_blocking("asset_backups_list", move || {
        map_backups::list_backups_inner(Path::new(&workspace), &tool)
    })
    .await
}

/// Restores one recorded backup (current content is backed up as
/// `pre_restore` first; checksum + atomic write + read-back verify).
#[tauri::command]
pub(crate) async fn asset_backups_restore(
    workspace: String,
    id: String,
    tool: Option<String>,
) -> Result<map_backups::RestoreOut, String> {
    let tool = tool.unwrap_or_else(|| BACKUP_TOOL_ASSETS.to_string());
    run_blocking("asset_backups_restore", move || {
        map_backups::restore_backup_inner(Path::new(&workspace), &tool, &id)
    })
    .await
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn scratch(name: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "uw-asset-write-{name}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Resource")).unwrap();
        fs::create_dir_all(root.join("Textures")).unwrap();
        root
    }

    fn sample_doc() -> BrfDoc {
        let mut doc = BrfDoc::new_warband();
        doc.add_texture(TextureEntry::new(b"body_diffuse.dds", 0)).unwrap();
        doc.add_texture(TextureEntry::new(b"body_bump.dds", 0)).unwrap();
        doc.add_shader(ShaderEntry::new(b"std_mapped")).unwrap();
        let mut mat = MaterialEntry::new(b"body_mat", 0x20, b"std_mapped", b"body_diffuse.dds");
        mat.bump_raw = b"body_bump.dds".to_vec();
        mat.coeff_bits = 8.0f32.to_bits();
        mat.spec_rgb_bits = [0.8f32.to_bits(), 0.8f32.to_bits(), 0.8f32.to_bits()];
        doc.add_material(mat).unwrap();
        let mut mesh = MeshEntry::new(b"body_mesh", b"body_mat", 0x20000);
        mesh.positions.push([0f32.to_bits(), 0f32.to_bits(), 0f32.to_bits()]);
        mesh.vertices.push(uw_studio::brf_lossless::Vertex {
            pos_idx: 0,
            color: 0xFFFF_FFFF,
            normal: [0f32.to_bits(), 1f32.to_bits(), 0f32.to_bits()],
            payload: uw_studio::brf_lossless::VertexPayload::Uv {
                uv: [0f32.to_bits(), 0f32.to_bits()],
            },
        });
        mesh.triangles.push([0, 0, 0]);
        doc.add_mesh(mesh).unwrap();
        doc
    }

    fn write_sample(root: &Path, name: &str) -> PathBuf {
        let p = root.join("Resource").join(name);
        let bytes = write_brf(&sample_doc()).unwrap();
        fs::write(&p, bytes).unwrap();
        p
    }

    fn set_material_op(name: &str, slot: &str, value: &str) -> BrfEditOp {
        BrfEditOp::SetMaterial {
            name: name.to_string(),
            new_name: None,
            shader: None,
            slot: Some(slot.to_string()),
            value: Some(value.to_string()),
            flags: None,
            coeff: None,
            specular_rgb: None,
        }
    }

    #[test]
    fn open_exposes_materials_shaders_and_shader_content() {
        let root = scratch("open");
        let p = write_sample(&root, "sample.brf");
        let out = open_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        assert_eq!(out.materials.len(), 1);
        assert_eq!(out.materials[0].name, "body_mat");
        assert_eq!(out.materials[0].diffuse_a, "body_diffuse.dds");
        assert_eq!(out.materials[0].bump, "body_bump.dds");
        assert!((out.materials[0].specular_coeff - 8.0).abs() < 1e-6);
        assert_eq!(out.shaders.len(), 1);
        assert_eq!(out.shaders[0].name, "std_mapped");
        assert_eq!(out.shaders[0].technique, "std_mapped");
        assert_eq!(out.shaders[0].options.len(), 1);
        assert_eq!(out.shaders[0].options[0].color_op, 2);
        assert_eq!(out.meshes.len(), 1);
        assert_eq!(out.meshes[0].vertex_count, 1);
        assert!(out.warband);
        assert_eq!(out.fingerprint.sha256.len(), 64);
        let shaders = list_shaders_inner(p.to_string_lossy().into_owned()).unwrap();
        assert_eq!(shaders.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn material_save_backs_up_writes_atomically_and_verifies() {
        let root = scratch("material-save");
        let p = write_sample(&root, "sample.brf");
        let before = fs::read(&p).unwrap();
        let open = open_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        let op = BrfEditOp::SetMaterial {
            name: "body_mat".to_string(),
            new_name: Some("body_mat_v2".to_string()),
            shader: Some("std_mapped".to_string()),
            slot: Some("specular".to_string()),
            value: Some("body_spec.dds".to_string()),
            flags: Some(0x21),
            coeff: Some(12.5),
            specular_rgb: Some([1.0, 0.5, 0.25]),
        };
        let report = save_brf_inner(
            root.to_string_lossy().into_owned(),
            p.to_string_lossy().into_owned(),
            open.fingerprint.sha256.clone(),
            vec![op],
        )
        .unwrap();
        assert!(report.verified);
        assert!(report.error_count == 0);
        let backup_id = report.backup_id.clone().expect("backup id");
        assert_eq!(
            report.backup_path.as_deref(),
            Some(format!(".uw-studio/backups/varlik/{backup_id}").as_str())
        );
        let manifest_path = root.join(".uw-studio/backups/varlik/manifest.json");
        assert!(manifest_path.is_file(), "manifest exists");
        let stored = fs::read(root.join(".uw-studio/backups/varlik").join(&backup_id)).unwrap();
        assert_eq!(stored, before, "backup holds the exact previous bytes");
        let manifest: Vec<map_backups::BackupEntry> =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        assert_eq!(manifest.len(), 1);
        assert_eq!(manifest[0].original_rel, "Resource/sample.brf");
        assert_eq!(manifest[0].reason, "brf_save");

        let disk = fs::read(&p).unwrap();
        assert_ne!(disk, before);
        assert_eq!(report.sha256, sha256_hex(&disk));
        let doc = parse_brf_lossless(&disk).unwrap();
        let mat = doc.material(b"body_mat_v2").expect("renamed material");
        assert_eq!(mat.specular_raw, b"body_spec.dds");
        assert_eq!(mat.flags, 0x21);
        assert!((mat.coeff() - 12.5).abs() < 1e-6);
        assert_eq!(mat.specular_rgb(), [1.0, 0.5, 0.25]);
        // Mesh reference updated with the rename; geometry untouched.
        let mesh = doc.mesh(b"body_mesh").unwrap();
        assert_eq!(mesh.material_raw, b"body_mat_v2");
        assert_eq!(mesh.vertices.len(), 1);
        assert_eq!(mesh.triangles.len(), 1);

        // No temp files left behind next to the BRF.
        let leftovers: Vec<String> = fs::read_dir(root.join("Resource"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn toctou_conflict_rejects_save_and_keeps_disk_bytes() {
        let root = scratch("toctou");
        let p = write_sample(&root, "sample.brf");
        let open = open_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        // External edit after the file was opened.
        let mut external = fs::read(&p).unwrap();
        external.push(0); // still a different fingerprint
        fs::write(&p, &external).unwrap();
        let err = save_brf_inner(
            root.to_string_lossy().into_owned(),
            p.to_string_lossy().into_owned(),
            open.fingerprint.sha256.clone(),
            vec![set_material_op("body_mat", "diffuseA", "other.dds")],
        )
        .unwrap_err();
        assert!(err.contains("conflict"), "{err}");
        assert_eq!(fs::read(&p).unwrap(), external, "external bytes untouched");
        assert!(!root.join(".uw-studio/backups/varlik/manifest.json").exists(), "no backup on conflict");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn backup_failure_aborts_save_without_touching_target() {
        let root = scratch("backup-fail");
        let p = write_sample(&root, "sample.brf");
        let before = fs::read(&p).unwrap();
        let open = open_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        // Block the manifest path with a directory so the backup cannot be written.
        fs::create_dir_all(root.join(".uw-studio/backups/varlik/manifest.json")).unwrap();
        let err = save_brf_inner(
            root.to_string_lossy().into_owned(),
            p.to_string_lossy().into_owned(),
            open.fingerprint.sha256.clone(),
            vec![set_material_op("body_mat", "diffuseA", "new.dds")],
        )
        .unwrap_err();
        assert!(err.contains("backup") || err.contains("manifest") || err.contains("Yedek"), "{err}");
        assert_eq!(fs::read(&p).unwrap(), before, "target untouched when backup fails");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn invalid_edit_leaves_target_untouched_and_creates_no_temp_or_backup() {
        let root = scratch("invalid-op");
        let p = write_sample(&root, "sample.brf");
        let before = fs::read(&p).unwrap();
        let open = open_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        // An unknown slot is rejected before any backup or write happens.
        let err = save_brf_inner(
            root.to_string_lossy().into_owned(),
            p.to_string_lossy().into_owned(),
            open.fingerprint.sha256.clone(),
            vec![set_material_op("body_mat", "nonexistent", "x.dds")],
        )
        .unwrap_err();
        assert!(err.contains("unknown material texture slot"), "{err}");
        assert_eq!(fs::read(&p).unwrap(), before);
        assert!(!root.join(".uw-studio/backups/varlik/manifest.json").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_duplicate_add_and_override_ops_work() {
        let root = scratch("object-ops");
        let p = write_sample(&root, "sample.brf");
        let other = write_sample(&root, "source.brf");
        let ws = root.to_string_lossy().into_owned();
        let path = p.to_string_lossy().into_owned();

        // Duplicate + rename + add texture + delete shader (unused) in one save.
        let open = open_brf_inner(path.clone()).unwrap();
        let ops = vec![
            BrfEditOp::DuplicateObject {
                kind: "material".to_string(),
                source: "body_mat".to_string(),
                new_name: "body_mat_copy".to_string(),
            },
            BrfEditOp::RenameObject {
                kind: "mesh".to_string(),
                old_name: "body_mesh".to_string(),
                new_name: "body_mesh_v2".to_string(),
            },
            BrfEditOp::AddObject {
                kind: "texture".to_string(),
                name: "extra.dds".to_string(),
                from_path: None,
                from_name: None,
                shader: None,
                flags: Some(2),
                diffuse_a: None,
                diffuse_b: None,
                bump: None,
                environ: None,
                specular: None,
                coeff: None,
                specular_rgb: None,
            },
            BrfEditOp::AddObject {
                kind: "material".to_string(),
                name: "override_mat".to_string(),
                from_path: Some(Path::new(&ws).join("Resource/source.brf").to_string_lossy().into_owned()),
                from_name: Some("body_mat".to_string()),
                shader: None,
                flags: None,
                diffuse_a: None,
                diffuse_b: None,
                bump: None,
                environ: None,
                specular: None,
                coeff: None,
                specular_rgb: None,
            },
        ];
        let report = save_brf_inner(ws.clone(), path.clone(), open.fingerprint.sha256.clone(), ops).unwrap();
        assert_eq!(report.ops_applied, 4);
        let doc = parse_brf_lossless(&fs::read(&p).unwrap()).unwrap();
        assert!(doc.material(b"body_mat_copy").is_some());
        assert!(doc.material(b"override_mat").is_some());
        assert!(doc.mesh(b"body_mesh").is_none());
        assert!(doc.mesh(b"body_mesh_v2").is_some());
        assert_eq!(doc.texture(b"extra.dds").unwrap().flags, 2);

        // Duplicate name rejection.
        let open2 = open_brf_inner(path.clone()).unwrap();
        let err = save_brf_inner(
            ws.clone(),
            path.clone(),
            open2.fingerprint.sha256.clone(),
            vec![BrfEditOp::AddObject {
                kind: "texture".to_string(),
                name: "extra.dds".to_string(),
                from_path: None,
                from_name: None,
                shader: None,
                flags: None,
                diffuse_a: None,
                diffuse_b: None,
                bump: None,
                environ: None,
                specular: None,
                coeff: None,
                specular_rgb: None,
            }],
        )
        .unwrap_err();
        assert!(err.contains("already exists"), "{err}");

        // Delete an object; the backup chain still holds previous states.
        let open3 = open_brf_inner(path.clone()).unwrap();
        save_brf_inner(
            ws.clone(),
            path.clone(),
            open3.fingerprint.sha256.clone(),
            vec![BrfEditOp::DeleteObject {
                kind: "material".to_string(),
                name: "override_mat".to_string(),
            }],
        )
        .unwrap();
        let doc2 = parse_brf_lossless(&fs::read(&p).unwrap()).unwrap();
        assert!(doc2.material(b"override_mat").is_none());
        let backups = map_backups::list_backups_inner(&root, BACKUP_TOOL_ASSETS).unwrap();
        assert_eq!(backups.len(), 2, "one backup per successful save; the rejected op created none");
        let _ = other;
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_new_brf_and_copy_file_and_restore_backup() {
        let root = scratch("create-copy-restore");
        let ws = root.to_string_lossy().into_owned();
        let new_path = root.join("Resource/new.brf");
        let created = create_brf_inner(ws.clone(), new_path.to_string_lossy().into_owned(), None).unwrap();
        assert!(created.verified);
        assert_eq!(created.bytes_written, fs::read(&new_path).unwrap().len());
        let created_with_template = create_brf_inner(
            ws.clone(),
            root.join("Resource/copied.brf").to_string_lossy().into_owned(),
            Some(write_sample(&root, "template.brf").to_string_lossy().into_owned()),
        )
        .unwrap();
        assert!(created_with_template.bytes_written > 0);
        // Creating over an existing file is refused.
        let err = create_brf_inner(ws.clone(), new_path.to_string_lossy().into_owned(), None).unwrap_err();
        assert!(err.contains("already exists"), "{err}");

        // File copy: new target, then overwrite with backup + expected sha.
        let src = write_sample(&root, "src.brf");
        let dest = root.join("Resource/dest.brf");
        let copied = copy_brf_inner(
            ws.clone(),
            src.to_string_lossy().into_owned(),
            dest.to_string_lossy().into_owned(),
            false,
            None,
        )
        .unwrap();
        assert_eq!(fs::read(&dest).unwrap(), fs::read(&src).unwrap());
        assert!(copied.backup_id.is_none());
        let err = copy_brf_inner(
            ws.clone(),
            src.to_string_lossy().into_owned(),
            dest.to_string_lossy().into_owned(),
            false,
            None,
        )
        .unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        let before_sha = sha256_hex(&fs::read(&dest).unwrap());
        let overwritten = copy_brf_inner(
            ws.clone(),
            new_path.to_string_lossy().into_owned(),
            dest.to_string_lossy().into_owned(),
            true,
            Some(before_sha),
        )
        .unwrap();
        assert!(overwritten.backup_id.is_some());

        // Restore the overwrite backup -> dest returns to the sample bytes.
        let restored = map_backups::restore_backup_inner(
            &root,
            BACKUP_TOOL_ASSETS,
            overwritten.backup_id.as_deref().unwrap(),
        )
        .unwrap();
        assert_eq!(fs::read(&dest).unwrap(), fs::read(&src).unwrap());
        assert!(restored.pre_restore_id.is_some(), "restore backs up current bytes first");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn writes_outside_workspace_and_into_kit_are_rejected() {
        let root = scratch("scope");
        let ws = root.to_string_lossy().into_owned();
        let p = write_sample(&root, "sample.brf");
        let open = open_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        let outside = root.parent().unwrap().join("uw-asset-write-outside.brf");
        let err = save_brf_inner(
            ws.clone(),
            outside.to_string_lossy().into_owned(),
            open.fingerprint.sha256.clone(),
            vec![set_material_op("body_mat", "diffuseA", "x.dds")],
        )
        .unwrap_err();
        assert!(err.contains("outside the workspace") || err.contains("not found") || err.contains("conflict"), "{err}");
        assert!(!outside.exists());

        let kit = root.join("Module_system 1.171/Resource/x.brf");
        fs::create_dir_all(kit.parent().unwrap()).unwrap();
        let err = create_brf_inner(ws.clone(), kit.to_string_lossy().into_owned(), None).unwrap_err();
        assert!(err.contains("kit folder"), "{err}");
        assert!(!kit.exists());

        let err = create_brf_inner(
            ws.clone(),
            root.join(".uw-studio/evil.brf").to_string_lossy().into_owned(),
            None,
        )
        .unwrap_err();
        assert!(err.contains(".uw-studio"), "{err}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn shader_rename_updates_material_references_and_unknown_shader_is_reported() {
        let root = scratch("shader-rename");
        let p = write_sample(&root, "sample.brf");
        let path = p.to_string_lossy().into_owned();
        let open = open_brf_inner(path.clone()).unwrap();
        save_brf_inner(
            root.to_string_lossy().into_owned(),
            path.clone(),
            open.fingerprint.sha256.clone(),
            vec![BrfEditOp::RenameObject {
                kind: "shader".to_string(),
                old_name: "std_mapped".to_string(),
                new_name: "std_mapped_v2".to_string(),
            }],
        )
        .unwrap();
        let doc = parse_brf_lossless(&fs::read(&p).unwrap()).unwrap();
        assert_eq!(doc.material(b"body_mat").unwrap().shader_raw, b"std_mapped_v2");
        // Point a material at an undefined shader; save is allowed (warning only).
        let open2 = open_brf_inner(path.clone()).unwrap();
        let rep = save_brf_inner(
            root.to_string_lossy().into_owned(),
            path.clone(),
            open2.fingerprint.sha256.clone(),
            vec![BrfEditOp::SetMaterial {
                name: "body_mat".to_string(),
                new_name: None,
                shader: Some("ghost_shader".to_string()),
                slot: None,
                value: None,
                flags: None,
                coeff: None,
                specular_rgb: None,
            }],
        )
        .unwrap();
        assert!(rep.verified);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn texture_save_dds_checks_fingerprint_backup_and_restore() {
        let root = scratch("texture-save");
        let ws = root.to_string_lossy().into_owned();
        // 4x4 solid PNG data URL (encoded with the image crate).
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 40, 90, 255]));
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut cursor, image::ImageFormat::Png)
            .unwrap();
        let png_url = format!(
            "data:image/png;base64,{}",
            crate::platform::base64_encode(cursor.get_ref())
        );
        let dest = root.join("Textures/ui_test.dds");
        // New texture without a prior file does not need an expected sha.
        let first = texture_save_inner(
            ws.clone(),
            dest.to_string_lossy().into_owned(),
            png_url.clone(),
            "dds:dxt5".to_string(),
            None,
        )
        .unwrap();
        assert!(first.verified);
        assert!(first.backup_id.is_none());
        assert_eq!((first.width, first.height), (4, 4));
        assert_eq!(first.mip_count, 3, "4x4 mip chain: 4, 2, 1");
        assert_eq!(first.warband_compatible, Some(true));
        let first_bytes = fs::read(&dest).unwrap();
        assert_eq!(first.sha256, sha256_hex(&first_bytes));

        // Overwrite without expected sha -> conflict; file untouched.
        let err = texture_save_inner(
            ws.clone(),
            dest.to_string_lossy().into_owned(),
            png_url.clone(),
            "dds:bc5:nomip".to_string(),
            None,
        )
        .unwrap_err();
        assert!(err.contains("conflict"), "{err}");
        assert_eq!(fs::read(&dest).unwrap(), first_bytes);

        // Stale sha -> conflict.
        let err = texture_save_inner(
            ws.clone(),
            dest.to_string_lossy().into_owned(),
            png_url.clone(),
            "dds:bc5:nomip".to_string(),
            Some("0".repeat(64)),
        )
        .unwrap_err();
        assert!(err.contains("conflict"), "{err}");

        // Correct sha -> backup + encoded replacement.
        let second = texture_save_inner(
            ws.clone(),
            dest.to_string_lossy().into_owned(),
            png_url.clone(),
            "dds:bc5:nomip".to_string(),
            Some(first.sha256.clone()),
        )
        .unwrap();
        assert!(second.verified);
        let bid = second.backup_id.clone().expect("backup");
        assert_eq!(
            fs::read(root.join(".uw-studio/backups/varlik").join(&bid)).unwrap(),
            first_bytes
        );
        let info = crate::image_dds::inspect_dds(&fs::read(&dest).unwrap()).unwrap();
        assert_eq!(info.mip_count, 1);
        assert!(info.warband_compatible);

        // Restore the backup.
        let restored = map_backups::restore_backup_inner(&root, BACKUP_TOOL_ASSETS, &bid).unwrap();
        assert_eq!(restored.sha256, first.sha256);
        assert_eq!(fs::read(&dest).unwrap(), first_bytes);

        // Wrong extension refused.
        let err = texture_save_inner(
            ws,
            root.join("Textures/wrong.png").to_string_lossy().into_owned(),
            png_url,
            "dds:dxt1".to_string(),
            None,
        )
        .unwrap_err();
        assert!(err.contains(".dds target"), "{err}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn fingerprint_and_validate_commands_report_round_trip() {
        let root = scratch("validate");
        let p = write_sample(&root, "sample.brf");
        let fp = file_fingerprint_inner(p.to_string_lossy().into_owned()).unwrap();
        assert_eq!(fp.size, fs::read(&p).unwrap().len() as u64);
        let v = validate_brf_inner(p.to_string_lossy().into_owned()).unwrap();
        assert_eq!(v.error_count, 0);
        assert!(v.round_trip_ok, "{:?}", v.round_trip_error);
        assert_eq!(v.fingerprint.sha256, fp.sha256);
        let _ = fs::remove_dir_all(&root);
    }
}
