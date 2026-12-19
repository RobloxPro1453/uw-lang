//! Public data types for the read-only `.sco` model.
//!
//! Format facts follow `docs/bilgi/studio_tasarim/SCO_BICIMI.md` (S18). All
//! integers in the file are little-endian. Nothing here writes or owns a file
//! handle; `parse_sco` works on a byte slice.

/// SCO magic (`-717` as i32), bytes `33 FD FF FF`.
pub const SCO_MAGIC: u32 = 0xFFFF_FD33;
/// Ground paint / terrain section magic (`-11873882` as i32).
pub const TERRAIN_MAGIC: u32 = 0xFF4A_D1A6;
/// Elevation layer spec number.
pub const SPEC_ELEVATION: i32 = -7793;
/// Color/tint layer spec number (cells are packed little-endian `u32`).
pub const SPEC_COLOR: i32 = -12565;
/// Same upper bound as the BRF reader: review tools never need more.
pub const MAX_SCO_BYTES: usize = 256 * 1024 * 1024;
/// Terrain grid cell ceiling; above this the terrain section stays opaque.
pub const MAX_CELLS: u64 = 4_000_000;
/// Object-count ceiling (well above any observed real scene).
pub const MAX_OBJECTS: u32 = 200_000;
/// Face corner-count ceiling; values above this are treated as corrupt.
pub const MAX_AI_FACE_VERTS: u32 = 1024;
/// Comment-only hypothesis for the color layer's empty cell; never written.
pub const COLOR_DEFAULT_HINT: u32 = 0x00FF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoVersion {
    V0,
    V2,
    V3,
    V4,
}

impl ScoVersion {
    pub fn code(self) -> u32 {
        match self {
            ScoVersion::V0 => 0,
            ScoVersion::V2 => 2,
            ScoVersion::V3 => 3,
            ScoVersion::V4 => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Detect {
    V0,
    V2,
    V3,
    V4,
    NotSco { reason: String },
    Malformed { findings: Vec<Finding> },
}

impl Detect {
    pub fn is_parseable(&self) -> bool {
        matches!(
            self,
            Detect::V0 | Detect::V2 | Detect::V3 | Detect::V4
        )
    }

    /// Stable lowercase discriminator for the Tauri DTO and the UI.
    pub fn kind(&self) -> &'static str {
        match self {
            Detect::V0 => "v0",
            Detect::V2 => "v2",
            Detect::V3 => "v3",
            Detect::V4 => "v4",
            Detect::NotSco { .. } => "not_sco",
            Detect::Malformed { .. } => "malformed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    /// File-order object index (`0`-based) when the finding belongs to one object.
    pub object_index: Option<u32>,
    /// Terrain layer `ground_spec_no` when the finding belongs to one layer.
    pub layer_spec: Option<i32>,
}

impl Finding {
    pub fn new(code: &'static str, severity: Severity, message: impl Into<String>) -> Self {
        Finding {
            code,
            severity,
            message: message.into(),
            object_index: None,
            layer_spec: None,
        }
    }

    pub fn object(mut self, index: u32) -> Self {
        self.object_index = Some(index);
        self
    }

    pub fn layer(mut self, spec: i32) -> Self {
        self.layer_spec = Some(spec);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MissionObject {
    /// 0-based file order; session-stable identity, never written to the file.
    pub index: u32,
    pub type_raw: u32,
    /// Table index (`scene_props`, `item_kinds1`, `flora_kinds`); 0 for entry/passage.
    pub id: u32,
    /// Opaque value; always preserved as read and never interpreted.
    pub unk: u32,
    /// Row-major 3x3 rotation matrix.
    pub matrix: [f32; 9],
    pub pos: [f32; 3],
    /// v0 `pos[4]` (observed 0); `None` for v2+.
    pub pos_w_v0: Option<f32>,
    /// Tag bytes as stored (UTF-8 flush); empty for v0 and for entry/passage.
    pub tag_raw: Vec<u8>,
    /// `entry_no` in the format template.
    pub variation_1: u32,
    /// `menu_item_no`; `None` for v0.
    pub variation_2: Option<u32>,
    /// Present for v3/v4 only.
    pub scale: Option<[f32; 3]>,
    pub raw_offset: usize,
    pub raw_len: usize,
    pub has_tag: bool,
}

impl MissionObject {
    pub fn tag_lossy(&self) -> String {
        String::from_utf8_lossy(&self.tag_raw).into_owned()
    }

    pub fn effective_scale(&self) -> [f32; 3] {
        self.scale.unwrap_or([1.0, 1.0, 1.0])
    }

    pub fn has_negative_scale(&self) -> bool {
        self.effective_scale().iter().any(|s| *s < 0.0)
    }
}

/// `ai_mesh` section (v4); `section_size` counts bytes after its own 4-byte field.
#[derive(Clone, Debug, PartialEq)]
pub struct AiMesh {
    pub section_size: u32,
    pub vertices: Vec<[f32; 3]>,
    /// `[face_count, vtx_a, vtx_b, face_idx_r, face_idx_l]` as stored.
    pub edges: Vec<[i32; 5]>,
    pub faces: Vec<AiFace>,
    pub span: (usize, usize),
}

impl AiMesh {
    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }

    pub fn edge_encoding(&self) -> &'static str {
        if self.edges.is_empty() {
            return "empty";
        }
        let computed = self.edges.iter().any(|e| e[0] == 1 || e[0] == 2);
        let uncomputed = self.edges.iter().any(|e| e[0] == -1);
        match (computed, uncomputed) {
            (true, true) => "mixed",
            (true, false) => "computed",
            (false, true) => "uncomputed",
            (false, false) => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AiFace {
    pub vertex_indices: Vec<u32>,
    pub edge_indices: Vec<u32>,
    pub has_more: u32,
    pub extra: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    U8,
    F32Elevation,
    U32Color,
    OpaqueUnknown,
}

impl LayerKind {
    pub fn spec(spec: i32) -> Self {
        match spec {
            0..=10 => LayerKind::U8,
            SPEC_ELEVATION => LayerKind::F32Elevation,
            SPEC_COLOR => LayerKind::U32Color,
            _ => LayerKind::OpaqueUnknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LayerKind::U8 => "u8",
            LayerKind::F32Elevation => "f32",
            LayerKind::U32Color => "u32",
            LayerKind::OpaqueUnknown => "opaque",
        }
    }

    pub fn cell_size(self) -> Option<usize> {
        match self {
            LayerKind::U8 => Some(1),
            LayerKind::F32Elevation | LayerKind::U32Color => Some(4),
            LayerKind::OpaqueUnknown => None,
        }
    }
}

/// Observed texture-layer names from S18 §2.4; informational only.
pub fn known_layer_name(spec: i32) -> Option<&'static str> {
    match spec {
        0 => Some("gray_stone"),
        1 => Some("brown_stone"),
        2 => Some("turf"),
        3 => Some("steppe"),
        4 => Some("snow"),
        5 => Some("earth"),
        6 => Some("desert"),
        7 => Some("forest"),
        8 => Some("pebbles"),
        9 => Some("village"),
        10 => Some("path"),
        SPEC_ELEVATION => Some("ground_elevation"),
        SPEC_COLOR => Some("ground_leveling"),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LayerCells {
    U8(Vec<u8>),
    F32(Vec<f32>),
    U32(Vec<u32>),
}

impl LayerCells {
    pub fn len(&self) -> usize {
        match self {
            LayerCells::U8(v) => v.len(),
            LayerCells::F32(v) => v.len(),
            LayerCells::U32(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn kind(&self) -> LayerKind {
        match self {
            LayerCells::U8(_) => LayerKind::U8,
            LayerCells::F32(_) => LayerKind::F32Elevation,
            LayerCells::U32(_) => LayerKind::U32Color,
        }
    }
}

/// One observed RLE block: `empty` skipped cells followed (unless the cursor
/// reached the end) by `elems` stored cells. The final block has `elems = 0`.
/// Layout metadata is informational for untouched bytes; it lets the codec
/// reproduce engine-written segmentation where a zero cell sits inside a
/// stored run (see `rle::encode_rle_with_runs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RleRun {
    pub empty: u32,
    pub elems: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainLayer {
    pub spec_no: i32,
    pub name_raw: Vec<u8>,
    pub enabled: u32,
    pub kind: LayerKind,
    /// Decoded `w*h` cells for enabled, recognized layers.
    pub cells: Option<LayerCells>,
    pub rle_blocks: u32,
    /// Original block layout (empty for disabled or opaque layers).
    pub rle_runs: Vec<RleRun>,
    pub rle_span: (usize, usize),
    pub cell_count: u64,
}

impl TerrainLayer {
    pub fn name_lossy(&self) -> String {
        String::from_utf8_lossy(&self.name_raw).into_owned()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainSection {
    pub declared_size: u32,
    pub width: u32,
    pub height: u32,
    pub layers: Vec<TerrainLayer>,
    /// True when an unknown spec or a limit left the rest of the section raw.
    pub opaque: bool,
    pub span: (usize, usize),
}

impl TerrainSection {
    pub fn cell_total(&self) -> u64 {
        self.width as u64 * self.height as u64
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeCounts {
    pub prop: u32,
    pub entry: u32,
    pub item: u32,
    pub unused: u32,
    pub plant: u32,
    pub passage: u32,
    pub unknown: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScoFile {
    pub detected: Detect,
    pub version: Option<ScoVersion>,
    pub byte_len: usize,
    pub object_count_raw: u32,
    pub objects: Vec<MissionObject>,
    pub ai_mesh: Option<AiMesh>,
    pub terrain: Option<TerrainSection>,
    /// Bytes after the last recognized section (0 on clean EOF).
    pub tail_bytes: usize,
    pub findings: Vec<Finding>,
    /// (start, end) byte spans of recognized sections.
    pub objects_span: (usize, usize),
    pub ai_span: Option<(usize, usize)>,
    pub terrain_span: Option<(usize, usize)>,
}

impl ScoFile {
    pub fn empty(byte_len: usize) -> Self {
        ScoFile {
            detected: Detect::NotSco {
                reason: "boş dosya".to_string(),
            },
            version: None,
            byte_len,
            object_count_raw: 0,
            objects: Vec::new(),
            ai_mesh: None,
            terrain: None,
            tail_bytes: 0,
            findings: Vec::new(),
            objects_span: (0, 0),
            ai_span: None,
            terrain_span: None,
        }
    }

    /// Diagnostic-only value for files above `MAX_SCO_BYTES`.
    pub fn too_large(byte_len: usize) -> Self {
        let mut file = ScoFile::empty(byte_len);
        let finding = Finding::new(
            "SCO-E-TOO-LARGE",
            Severity::Error,
            format!(
                "dosya {} bayt; {} bayt (256 MB) inceleme sınırını aşıyor",
                byte_len, MAX_SCO_BYTES
            ),
        );
        file.findings.push(finding.clone());
        file.detected = Detect::Malformed {
            findings: vec![finding],
        };
        file
    }

    pub fn is_parseable(&self) -> bool {
        self.detected.is_parseable()
    }

    pub fn has_structural_error(&self) -> bool {
        !self.is_parseable()
            || self
                .findings
                .iter()
                .any(|f| f.severity == Severity::Error)
    }

    pub fn type_counts(&self) -> TypeCounts {
        let mut counts = TypeCounts::default();
        for obj in &self.objects {
            match obj.type_raw {
                0 => counts.prop += 1,
                1 => counts.entry += 1,
                2 => counts.item += 1,
                3 => counts.unused += 1,
                4 => counts.plant += 1,
                5 => counts.passage += 1,
                _ => counts.unknown += 1,
            }
        }
        counts
    }

    pub fn negative_scale_count(&self) -> u32 {
        self.objects
            .iter()
            .filter(|o| o.has_negative_scale())
            .count() as u32
    }

    pub fn non_unit_scale_count(&self) -> u32 {
        self.objects
            .iter()
            .filter(|o| {
                let s = o.effective_scale();
                (s[0] - 1.0).abs() > 1e-6 || (s[1] - 1.0).abs() > 1e-6 || (s[2] - 1.0).abs() > 1e-6
            })
            .count() as u32
    }
}
