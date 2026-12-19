//! Panic-free parser for `.sco` v0/v2/v3/v4 (read-only; no writer in this slice).
//!
//! Every counter is checked against the remaining bytes before any slice or
//! allocation, arithmetic uses checked/u64 helpers, and every loop makes
//! progress or returns a `ParseFail`. See S18 `SCO_BICIMI.md` for the layout.

use crate::types::*;

struct ParseFail {
    code: &'static str,
    message: String,
}

fn fail(code: &'static str, message: impl Into<String>) -> ParseFail {
    ParseFail {
        code,
        message: message.into(),
    }
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, ParseFail> {
    let end = at
        .checked_add(4)
        .ok_or_else(|| fail("SCO-E-TRUNCATED", "okuma konumu taştı"))?;
    if end > bytes.len() {
        return Err(fail(
            "SCO-E-TRUNCATED",
            format!("beklenmedik dosya sonu: {at}. bayttan u32 okunamadı"),
        ));
    }
    Ok(u32::from_le_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
    ]))
}

fn read_i32(bytes: &[u8], at: usize) -> Result<i32, ParseFail> {
    Ok(read_u32(bytes, at)? as i32)
}

fn read_f32(bytes: &[u8], at: usize) -> Result<f32, ParseFail> {
    Ok(f32::from_bits(read_u32(bytes, at)?))
}

fn malformed(file: &mut ScoFile, code: &'static str, message: impl Into<String>) {
    let finding = Finding::new(code, Severity::Error, message);
    file.findings.push(finding.clone());
    file.detected = Detect::Malformed {
        findings: vec![finding],
    };
}

fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(128).any(|&b| b == 0)
}

/// Parses a complete `.sco` byte buffer. Never panics and never writes.
pub fn parse_sco(bytes: &[u8]) -> ScoFile {
    let mut file = ScoFile::empty(bytes.len());
    if bytes.len() > MAX_SCO_BYTES {
        return ScoFile::too_large(bytes.len());
    }
    if bytes.len() < 4 {
        file.detected = Detect::NotSco {
            reason: "dosya çok kısa (4 bayttan az)".to_string(),
        };
        return file;
    }
    let first = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if first == SCO_MAGIC {
        if bytes.len() < 8 {
            malformed(
                &mut file,
                "SCO-E-TRUNCATED",
                "SCO başlığı kesik: sürüm alanı yok",
            );
            return file;
        }
        let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        match version {
            2 => {
                file.version = Some(ScoVersion::V2);
                parse_magic(&mut file, bytes, ScoVersion::V2);
            }
            3 => {
                file.version = Some(ScoVersion::V3);
                parse_magic(&mut file, bytes, ScoVersion::V3);
            }
            4 => {
                file.version = Some(ScoVersion::V4);
                parse_magic(&mut file, bytes, ScoVersion::V4);
            }
            other => {
                malformed(
                    &mut file,
                    "SCO-E-VERSION",
                    format!("desteklenmeyen SCO sürümü: {other} (yalnız v0/v2/v3/v4)"),
                );
            }
        }
    } else {
        // No magic: old v0 (`object_count` + 68-byte records) or not SCO at all.
        let count = first;
        let expected = 4u64 + count as u64 * 68;
        if expected == bytes.len() as u64 {
            file.version = Some(ScoVersion::V0);
            parse_v0(&mut file, bytes, count);
        } else if expected > bytes.len() as u64 && count > 0 && count <= 4096 && looks_binary(bytes)
        {
            file.version = Some(ScoVersion::V0);
            malformed(
                &mut file,
                "SCO-E-TRUNCATED",
                format!(
                    "v0 adayı kesik: {count} nesne için {expected} bayt gerekirken dosya {} bayt",
                    bytes.len()
                ),
            );
        } else {
            file.detected = Detect::NotSco {
                reason: "SCO sihri yok (metin ya da bilinmeyen biçim)".to_string(),
            };
            return file;
        }
    }
    if file.is_parseable() {
        post_validate(&mut file);
    }
    file
}

fn parse_v0(file: &mut ScoFile, bytes: &[u8], count: u32) {
    let count_usize = count as usize;
    file.object_count_raw = count;
    file.objects = Vec::with_capacity(count_usize);
    file.detected = Detect::V0;
    let mut at = 4usize;
    file.objects_span = (4, bytes.len());
    for index in 0..count {
        let start = at;
        // Layout: type, id, unk, 9 matrix floats, pos[4], entry_no (68 bytes).
        let parsed = (|| -> Result<MissionObject, ParseFail> {
            let type_raw = read_u32(bytes, start)?;
            let id = read_u32(bytes, start + 4)?;
            let unk = read_u32(bytes, start + 8)?;
            let mut matrix = [0f32; 9];
            for (i, slot) in matrix.iter_mut().enumerate() {
                *slot = read_f32(bytes, start + 12 + i * 4)?;
            }
            let mut pos = [0f32; 3];
            for (i, slot) in pos.iter_mut().enumerate() {
                *slot = read_f32(bytes, start + 48 + i * 4)?;
            }
            let pos_w = read_f32(bytes, start + 60)?;
            let variation_1 = read_u32(bytes, start + 64)?;
            Ok(MissionObject {
                index,
                type_raw,
                id,
                unk,
                matrix,
                pos,
                pos_w_v0: Some(pos_w),
                tag_raw: Vec::new(),
                variation_1,
                variation_2: None,
                scale: None,
                raw_offset: start,
                raw_len: 68,
                has_tag: false,
            })
        })();
        match parsed {
            Ok(obj) => {
                file.objects.push(obj);
                at += 68;
            }
            Err(e) => {
                malformed(file, e.code, e.message);
                return;
            }
        }
    }
    file.objects_span = (4, at);
}

fn parse_magic(file: &mut ScoFile, bytes: &[u8], version: ScoVersion) {
    let len = bytes.len();
    let count = match read_u32(bytes, 8) {
        Ok(v) => v,
        Err(e) => {
            malformed(file, e.code, e.message);
            return;
        }
    };
    file.object_count_raw = count;
    let min_record = match version {
        ScoVersion::V2 => 72usize,
        ScoVersion::V3 | ScoVersion::V4 => 84usize,
        ScoVersion::V0 => 68usize,
    };
    if count > MAX_OBJECTS {
        malformed(
            file,
            "SCO-E-OBJECT-COUNT",
            format!("nesne sayısı {count} güvenlik sınırını ({MAX_OBJECTS}) aşıyor"),
        );
        return;
    }
    let remaining = len.saturating_sub(12) as u64;
    if count as u64 * min_record as u64 > remaining {
        malformed(
            file,
            "SCO-E-TRUNCATED",
            format!(
                "nesne sayısı {count} dosya boyuyla uyuşmuyor: en az {} bayt gerekir, kalan {remaining} bayt",
                count as u64 * min_record as u64
            ),
        );
        return;
    }
    let mut at = 12usize;
    file.objects = Vec::with_capacity(count as usize);
    for index in 0..count {
        match parse_object(bytes, &mut at, version, index) {
            Ok(obj) => file.objects.push(obj),
            Err(e) => {
                malformed(file, e.code, e.message);
                return;
            }
        }
    }
    file.objects_span = (12, at);
    file.detected = match version {
        ScoVersion::V2 => Detect::V2,
        ScoVersion::V3 => Detect::V3,
        ScoVersion::V4 => Detect::V4,
        ScoVersion::V0 => Detect::V0,
    };

    if version == ScoVersion::V4 {
        match parse_ai(bytes, at) {
            Ok(ai) => {
                file.ai_span = Some(ai.span);
                at = ai.span.1;
                file.ai_mesh = Some(ai);
            }
            Err(e) => {
                malformed(file, e.code, e.message);
                return;
            }
        }
    }

    if at < len {
        let remaining = len - at;
        if remaining >= 4 {
            if let Ok(magic) = read_u32(bytes, at) {
                if magic == TERRAIN_MAGIC {
                    if version == ScoVersion::V3 {
                        file.findings.push(Finding::new(
                            "SCO-W-V3-TERRAIN",
                            Severity::Info,
                            "v3 dosyasında zemin bölümü var; gerçek örnek gözlenmedi, yalnız inceleme",
                        ));
                    }
                    match parse_terrain(bytes, at) {
                        Ok((terrain, end)) => {
                            file.terrain_span = Some((at, end));
                            if end < len {
                                file.tail_bytes = len - end;
                                file.findings.push(Finding::new(
                                    "SCO-W-TAIL",
                                    Severity::Warning,
                                    format!(
                                        "zemin bölümünden sonra {} bayt tanınmayan veri var (ham)",
                                        len - end
                                    ),
                                ));
                            }
                            file.terrain = Some(terrain);
                        }
                        Err(e) => {
                            malformed(file, e.code, e.message);
                            return;
                        }
                    }
                } else {
                    file.tail_bytes = remaining;
                    file.findings.push(Finding::new(
                        "SCO-W-TAIL",
                        Severity::Warning,
                        format!("dosya sonunda {remaining} bayt tanınmayan veri var (ham)"),
                    ));
                }
            }
        } else {
            file.tail_bytes = remaining;
            file.findings.push(Finding::new(
                "SCO-W-TAIL",
                Severity::Warning,
                format!("dosya sonunda {remaining} bayt tanınmayan veri var (ham)"),
            ));
        }
    }
}

fn parse_object(
    bytes: &[u8],
    at: &mut usize,
    version: ScoVersion,
    index: u32,
) -> Result<MissionObject, ParseFail> {
    let start = *at;
    let type_raw = read_u32(bytes, start)?;
    let id = read_u32(bytes, start + 4)?;
    let unk = read_u32(bytes, start + 8)?;
    let mut matrix = [0f32; 9];
    let mut pos = [0f32; 3];
    let base = start + 12;
    for (i, slot) in matrix.iter_mut().enumerate() {
        *slot = read_f32(bytes, base + i * 4)?;
    }
    for (i, slot) in pos.iter_mut().enumerate() {
        *slot = read_f32(bytes, base + 36 + i * 4)?;
    }
    let mut cursor = base + 48; // = start + 60
    let tag_len = read_u32(bytes, cursor)?;
    cursor += 4;
    if tag_len as u64 > bytes.len().saturating_sub(cursor) as u64 {
        return Err(fail(
            "SCO-E-TAG-LEN",
            format!(
                "nesne #{index}: etiket uzunluğu {tag_len} kalan {} bayta sığmıyor",
                bytes.len().saturating_sub(cursor)
            ),
        ));
    }
    if tag_len > 1_000_000 {
        return Err(fail(
            "SCO-E-TAG-LEN",
            format!("nesne #{index}: etiket uzunluğu {tag_len} makul sınırı aşıyor"),
        ));
    }
    let tag_end = cursor + tag_len as usize;
    if tag_end > bytes.len() {
        return Err(fail(
            "SCO-E-TRUNCATED",
            format!("nesne #{index}: etiket dosya sonunu aşıyor"),
        ));
    }
    let tag_raw = bytes[cursor..tag_end].to_vec();
    cursor = tag_end;
    let variation_1 = read_u32(bytes, cursor)?;
    cursor += 4;
    let (variation_2, scale) = if version == ScoVersion::V2 {
        let v2 = read_u32(bytes, cursor)?;
        cursor += 4;
        (Some(v2), None)
    } else {
        let v2 = read_u32(bytes, cursor)?;
        cursor += 4;
        let mut s = [0f32; 3];
        for (i, slot) in s.iter_mut().enumerate() {
            *slot = read_f32(bytes, cursor + i * 4)?;
        }
        cursor += 12;
        (Some(v2), Some(s))
    };
    if cursor > bytes.len() {
        return Err(fail(
            "SCO-E-TRUNCATED",
            format!("nesne #{index}: kayıt dosya sonunu aşıyor"),
        ));
    }
    *at = cursor;
    Ok(MissionObject {
        index,
        type_raw,
        id,
        unk,
        matrix,
        pos,
        pos_w_v0: None,
        tag_raw,
        variation_1,
        variation_2,
        scale,
        raw_offset: start,
        raw_len: cursor - start,
        has_tag: true,
    })
}

fn parse_ai(bytes: &[u8], start: usize) -> Result<AiMesh, ParseFail> {
    let len = bytes.len();
    let size = read_u32(bytes, start).map_err(|_| {
        fail(
            "SCO-E-AI-TRUNC",
            "v4 dosyasında AI mesh bölümü yok (nesnelerden sonra veri bitiyor)",
        )
    })?;
    let end = start
        .checked_add(4)
        .and_then(|v| v.checked_add(size as usize))
        .ok_or_else(|| fail("SCO-E-AI-SIZE", "AI mesh bölüm boyu taşıyor"))?;
    if end > len {
        return Err(fail(
            "SCO-E-AI-SIZE",
            format!(
                "AI mesh bölüm boyu {size} dosya sonunu aşıyor ({end} > {len})"
            ),
        ));
    }
    let mut at = start + 4;
    if at + 4 > end {
        return Err(fail("SCO-E-AI-TRUNC", "AI mesh köşe sayısı alanı kesik"));
    }
    let vc = read_u32(bytes, at)?;
    at += 4;
    if vc as u64 > end.saturating_sub(at) as u64 / 12 {
        return Err(fail(
            "SCO-E-AI-TRUNC",
            format!("AI köşe sayısı {vc} bölüme sığmıyor"),
        ));
    }
    let mut vertices = Vec::with_capacity(vc as usize);
    for _ in 0..vc {
        let x = read_f32(bytes, at)?;
        let y = read_f32(bytes, at + 4)?;
        let z = read_f32(bytes, at + 8)?;
        at += 12;
        vertices.push([x, y, z]);
    }
    if at + 4 > end {
        return Err(fail("SCO-E-AI-TRUNC", "AI mesh kenar sayısı alanı kesik"));
    }
    let ec = read_u32(bytes, at)?;
    at += 4;
    if ec as u64 > end.saturating_sub(at) as u64 / 20 {
        return Err(fail(
            "SCO-E-AI-TRUNC",
            format!("AI kenar sayısı {ec} bölüme sığmıyor"),
        ));
    }
    let mut edges = Vec::with_capacity(ec as usize);
    for _ in 0..ec {
        let mut edge = [0i32; 5];
        for slot in &mut edge {
            *slot = read_i32(bytes, at)?;
            at += 4;
        }
        edges.push(edge);
    }
    if at + 4 > end {
        return Err(fail("SCO-E-AI-TRUNC", "AI mesh yüz sayısı alanı kesik"));
    }
    let fc = read_u32(bytes, at)?;
    at += 4;
    if fc as u64 > end.saturating_sub(at) as u64 / 8 {
        return Err(fail(
            "SCO-E-AI-TRUNC",
            format!("AI yüz sayısı {fc} bölüme sığmıyor"),
        ));
    }
    let mut faces = Vec::with_capacity(fc as usize);
    for face_index in 0..fc {
        if at + 4 > end {
            return Err(fail("SCO-E-AI-TRUNC", "AI yüz kaydı kesik"));
        }
        let k = read_u32(bytes, at)?;
        at += 4;
        if k > MAX_AI_FACE_VERTS {
            return Err(fail(
                "SCO-E-AI-K",
                format!(
                    "yüz #{face_index}: köşe sayısı {k} makul sınırı ({MAX_AI_FACE_VERTS}) aşıyor"
                ),
            ));
        }
        let need = k as u64 * 8 + 4;
        if need > (end - at) as u64 {
            return Err(fail(
                "SCO-E-AI-TRUNC",
                format!("yüz #{face_index}: {k} köşe için yer yok"),
            ));
        }
        let mut vertex_indices = Vec::with_capacity(k as usize);
        for _ in 0..k {
            vertex_indices.push(read_u32(bytes, at)?);
            at += 4;
        }
        let mut edge_indices = Vec::with_capacity(k as usize);
        for _ in 0..k {
            edge_indices.push(read_u32(bytes, at)?);
            at += 4;
        }
        let has_more = read_u32(bytes, at)?;
        at += 4;
        let extra = if has_more != 0 {
            if at + 4 > end {
                return Err(fail(
                    "SCO-E-AI-TRUNC",
                    format!("yüz #{face_index}: has_more ek alanı kesik"),
                ));
            }
            let v = read_u32(bytes, at)?;
            at += 4;
            Some(v)
        } else {
            None
        };
        faces.push(AiFace {
            vertex_indices,
            edge_indices,
            has_more,
            extra,
        });
    }
    if at != end {
        return Err(fail(
            "SCO-E-AI-SIZE",
            format!(
                "AI mesh bölüm boyu uyuşmuyor: okunan {at}, bölüm sonu {end} (section_size {size})"
            ),
        ));
    }
    Ok(AiMesh {
        section_size: size,
        vertices,
        edges,
        faces,
        span: (start, end),
    })
}

fn parse_terrain(bytes: &[u8], start: usize) -> Result<(TerrainSection, usize), ParseFail> {
    let len = bytes.len();
    let magic = read_u32(bytes, start)?;
    if magic != TERRAIN_MAGIC {
        return Err(fail("SCO-E-TERRAIN-MAGIC", "zemin bölümü sihri uyuşmuyor"));
    }
    let size = read_u32(bytes, start + 4)?;
    let end = start
        .checked_add(8)
        .and_then(|v| v.checked_add(size as usize))
        .ok_or_else(|| fail("SCO-E-TERRAIN-SIZE", "zemin bölüm boyu taşıyor"))?;
    if end > len {
        return Err(fail(
            "SCO-E-TERRAIN-SIZE",
            format!("zemin bölüm boyu {size} dosya sonunu aşıyor ({end} > {len})"),
        ));
    }
    let mut at = start + 8;
    if end.saturating_sub(at) < 12 {
        return Err(fail(
            "SCO-E-TERRAIN-TRUNC",
            "zemin bölüm başlığı kesik (katman/size alanları yok)",
        ));
    }
    let num_layers = read_u32(bytes, at)?;
    let width = read_u32(bytes, at + 4)?;
    let height = read_u32(bytes, at + 8)?;
    at += 12;
    if num_layers as u64 * 12 > (end - at) as u64 {
        return Err(fail(
            "SCO-E-TERRAIN-SIZE",
            format!("katman sayısı {num_layers} zemin bölümüne sığmıyor"),
        ));
    }
    if width == 0 || height == 0 {
        return Err(fail(
            "SCO-E-TERRAIN-SIZE",
            format!("zemin boyutu geçersiz: {width} x {height}"),
        ));
    }
    let cells_total = width as u64 * height as u64;
    let mut terrain = TerrainSection {
        declared_size: size,
        width,
        height,
        layers: Vec::new(),
        opaque: false,
        span: (start, end),
    };
    if cells_total > MAX_CELLS {
        terrain.opaque = true;
        // Handled by caller via findings added here through a side channel is
        // not possible without the file, so return a special marker finding
        // appended in parse_magic below through `terrain_overflow` field.
        return Ok((terrain, end));
    }
    for _ in 0..num_layers {
        if at + 12 > end {
            return Err(fail("SCO-E-TERRAIN-TRUNC", "katman başlığı kesik"));
        }
        let spec_no = read_i32(bytes, at)?;
        let name_len = read_u32(bytes, at + 4)?;
        at += 8;
        if name_len as u64 > (end - at) as u64 {
            return Err(fail(
                "SCO-E-TERRAIN-TRUNC",
                format!("katman adı ({name_len} bayt) bölüm sonunu aşıyor"),
            ));
        }
        let name_raw = bytes[at..at + name_len as usize].to_vec();
        at += name_len as usize;
        if at + 4 > end {
            return Err(fail("SCO-E-TERRAIN-TRUNC", "katman enabled alanı kesik"));
        }
        let enabled = read_u32(bytes, at)?;
        at += 4;
        let kind = LayerKind::spec(spec_no);
        if kind == LayerKind::OpaqueUnknown {
            terrain.opaque = true;
            terrain.layers.push(TerrainLayer {
                spec_no,
                name_raw,
                enabled,
                kind,
                cells: None,
                rle_blocks: 0,
                rle_runs: Vec::new(),
                rle_span: (at, at),
                cell_count: cells_total,
            });
            return Ok((terrain, end));
        }
        let rle_start = at;
        let (cells, blocks, runs) = if enabled != 0 {
            let (cells, blocks, runs) = decode_rle(bytes, &mut at, end, kind, cells_total, spec_no)?;
            (Some(cells), blocks, runs)
        } else {
            (None, 0, Vec::new())
        };
        terrain.layers.push(TerrainLayer {
            spec_no,
            name_raw,
            enabled,
            kind,
            cells,
            rle_blocks: blocks,
            rle_runs: runs,
            rle_span: (rle_start, at),
            cell_count: cells_total,
        });
    }
    if at != end {
        return Err(fail(
            "SCO-E-TERRAIN-SIZE",
            format!(
                "zemin bölüm boyu uyuşmuyor: {num_layers} katman sonrası {at}, bölüm sonu {end} (size {size})"
            ),
        ));
    }
    Ok((terrain, end))
}

fn decode_rle(
    bytes: &[u8],
    at: &mut usize,
    end: usize,
    kind: LayerKind,
    total: u64,
    spec_no: i32,
) -> Result<(LayerCells, u32, Vec<RleRun>), ParseFail> {
    let total_usize = total as usize;
    let cell_size = kind
        .cell_size()
        .ok_or_else(|| fail("SCO-E-UNKNOWN-LAYER", "bilinmeyen katman türü"))?;
    let mut cells = match kind {
        LayerKind::U8 => LayerCells::U8(vec![0u8; total_usize]),
        LayerKind::F32Elevation => LayerCells::F32(vec![0.0f32; total_usize]),
        LayerKind::U32Color => LayerCells::U32(vec![COLOR_DEFAULT_HINT; total_usize]),
        LayerKind::OpaqueUnknown => {
            return Err(fail("SCO-E-UNKNOWN-LAYER", "bilinmeyen katman türü"));
        }
    };
    let mut cursor = 0usize;
    let mut blocks = 0u32;
    let mut runs: Vec<RleRun> = Vec::new();
    while cursor < total_usize {
        if blocks as u64 > total + 16 {
            return Err(fail(
                "SCO-E-RLE-STALL",
                format!("katman {spec_no}: RLE blok sayısı makul sınırı aştı"),
            ));
        }
        if *at + 4 > end {
            return Err(fail(
                "SCO-E-RLE-TRUNC",
                format!("katman {spec_no}: RLE başlığı bölüm sonunu aşıyor"),
            ));
        }
        let rle = read_u32(bytes, *at)?;
        *at += 4;
        blocks += 1;
        if rle as u64 > (total_usize - cursor) as u64 {
            return Err(fail(
                "SCO-E-RLE-OVERRUN",
                format!(
                    "katman {spec_no}: boş hücre sayısı {rle} kalan {} hücreyi aşıyor",
                    total_usize - cursor
                ),
            ));
        }
        cursor += rle as usize;
        if cursor == total_usize {
            runs.push(RleRun { empty: rle, elems: 0 });
            break;
        }
        if *at + 4 > end {
            return Err(fail(
                "SCO-E-RLE-TRUNC",
                format!("katman {spec_no}: eleman sayısı bölüm sonunu aşıyor"),
            ));
        }
        let elems = read_u32(bytes, *at)?;
        *at += 4;
        if elems == 0 {
            if rle == 0 {
                return Err(fail(
                    "SCO-E-RLE-STALL",
                    format!("katman {spec_no}: RLE ilerlemiyor (rle=0, eleman=0)"),
                ));
            }
            runs.push(RleRun { empty: rle, elems: 0 });
            continue;
        }
        if elems as u64 > (total_usize - cursor) as u64 {
            return Err(fail(
                "SCO-E-RLE-OVERRUN",
                format!(
                    "katman {spec_no}: eleman sayısı {elems} kalan {} hücreyi aşıyor",
                    total_usize - cursor
                ),
            ));
        }
        let need = elems as u64 * cell_size as u64;
        if need > (end - *at) as u64 {
            return Err(fail(
                "SCO-E-RLE-TRUNC",
                format!("katman {spec_no}: {elems} hücre bölüm sonuna sığmıyor"),
            ));
        }
        let count = elems as usize;
        match &mut cells {
            LayerCells::U8(v) => {
                v[cursor..cursor + count].copy_from_slice(&bytes[*at..*at + count]);
                *at += count;
            }
            LayerCells::F32(v) => {
                for i in 0..count {
                    v[cursor + i] = read_f32(bytes, *at + i * 4)?;
                }
                *at += count * 4;
            }
            LayerCells::U32(v) => {
                for i in 0..count {
                    v[cursor + i] = read_u32(bytes, *at + i * 4)?;
                }
                *at += count * 4;
            }
        }
        cursor += count;
        runs.push(RleRun {
            empty: rle,
            elems,
        });
    }
    Ok((cells, blocks, runs))
}

fn post_validate(file: &mut ScoFile) {
    let version = file.version;
    // Terrain limit/opaque findings are derived here from the parsed summary.
    if let Some(terrain) = &file.terrain {
        if terrain.cell_total() > MAX_CELLS {
            file.findings.push(Finding::new(
                "SCO-E-TERRAIN-LIMIT",
                Severity::Error,
                format!(
                    "zemin ızgarası {} x {} = {} hücre güvenlik sınırını ({MAX_CELLS}) aşıyor; zemin incelemesi kapalı",
                    terrain.width,
                    terrain.height,
                    terrain.cell_total()
                ),
            ));
        }
    }
    let mut neg_scale = 0u32;
    let mut empty_tags = 0u32;
    let mut zero_ids_prop = 0u32;
    let mut zero_ids_plant = 0u32;
    let mut zero_ids_item = 0u32;
    let mut unknown_types = 0u32;
    for obj in &file.objects {
        match obj.type_raw {
            0 => {
                if obj.id == 0 {
                    zero_ids_prop += 1;
                }
                if obj.tag_raw.is_empty() {
                    empty_tags += 1;
                }
            }
            1 => {}
            2 => {
                if obj.id == 0 {
                    zero_ids_item += 1;
                }
                if obj.tag_raw.is_empty() {
                    empty_tags += 1;
                }
            }
            3 => {
                file.findings.push(
                    Finding::new(
                        "SCO-W-TYPE-UNUSED",
                        Severity::Warning,
                        "bilinmeyen/az görülen nesne türü 3 (Unused); ham korunuyor",
                    )
                    .object(obj.index),
                );
            }
            4 => {
                if obj.id == 0 {
                    zero_ids_plant += 1;
                }
                if obj.tag_raw.is_empty() {
                    empty_tags += 1;
                }
            }
            5 => {}
            other => {
                unknown_types += 1;
                file.findings.push(
                    Finding::new(
                        "SCO-W-TYPE-UNKNOWN",
                        Severity::Warning,
                        format!("bilinmeyen nesne türü {other}; ham korunuyor, tür değiştirme kapalı"),
                    )
                    .object(obj.index),
                );
            }
        }
        let finite_pos = obj.pos.iter().all(|v| v.is_finite());
        let finite_mat = obj.matrix.iter().all(|v| v.is_finite());
        if !finite_pos || !finite_mat {
            file.findings.push(
                Finding::new(
                    "SCO-E-NONFINITE",
                    Severity::Error,
                    "konum veya dönüş matrisinde NaN/sonsuz değer var",
                )
                .object(obj.index),
            );
        }
        if let Some(scale) = obj.scale {
            if scale.iter().any(|v| !v.is_finite()) {
                file.findings.push(
                    Finding::new(
                        "SCO-E-SCALE-NONFINITE",
                        Severity::Error,
                        "ölçekte NaN/sonsuz değer var",
                    )
                    .object(obj.index),
                );
            } else if scale.iter().any(|v| v.abs() < 1e-4) {
                file.findings.push(
                    Finding::new(
                        "SCO-E-SCALE-ZERO",
                        Severity::Error,
                        format!(
                            "ölçek bileşeni sıfır ya da çok küçük ({:.4}, {:.4}, {:.4})",
                            scale[0], scale[1], scale[2]
                        ),
                    )
                    .object(obj.index),
                );
            } else if scale.iter().any(|v| *v < 0.0) {
                neg_scale += 1;
            }
        }
        if version == Some(ScoVersion::V0) && obj.type_raw != 1 {
            // v0 layout for other types is unverified (S18); keep it visible.
            file.findings.push(
                Finding::new(
                    "SCO-I-V0-UNTYPED-LAYOUT",
                    Severity::Info,
                    format!(
                        "v0 dosyasında tür {} (entry dışı) gözlendi; kayıt düzeni doğrulanmadı, salt okur",
                        obj.type_raw
                    ),
                )
                .object(obj.index),
            );
        }
    }
    if neg_scale > 0 {
        file.findings.push(Finding::new(
            "SCO-I-NEG-SCALE",
            Severity::Info,
            format!("{neg_scale} nesnede negatif ölçek var (mevcut veri korunur; negatif yazımı oyun kanıtı bekliyor)"),
        ));
    }
    if empty_tags > 0 {
        file.findings.push(Finding::new(
            "SCO-W-TAG-EMPTY",
            Severity::Warning,
            format!("{empty_tags} prop/item/bitki nesnesinde etiket boş"),
        ));
    }
    if zero_ids_prop > 0 {
        file.findings.push(Finding::new(
            "SCO-W-PROP-ID-ZERO",
            Severity::Warning,
            format!("{zero_ids_prop} prop nesnesinde tablo id'si 0"),
        ));
    }
    if zero_ids_plant > 0 || zero_ids_item > 0 {
        file.findings.push(Finding::new(
            "SCO-I-ZERO-ID",
            Severity::Info,
            format!(
                "id=0 gözlenen nesneler: bitki {zero_ids_plant}, eşya {zero_ids_item} (gerçek veride görülür)"
            ),
        ));
    }
    if unknown_types > 0 {
        // Individual findings already added; keep no duplicate aggregate.
    }

    if let Some(ai) = &file.ai_mesh {
        let vc = ai.vertices.len();
        let ec = ai.edges.len();
        let mut bad_edges = 0u32;
        let mut fc_minus_one = 0u32;
        let mut fc_one = 0u32;
        let mut fc_two = 0u32;
        let mut bad_face_count = 0u32;
        for edge in &ai.edges {
            let (fc, a, b) = (edge[0], edge[1], edge[2]);
            if a < 0 || b < 0 || a as usize >= vc || b as usize >= vc {
                bad_edges += 1;
            }
            match fc {
                -1 => fc_minus_one += 1,
                1 => fc_one += 1,
                2 => fc_two += 1,
                _ => bad_face_count += 1,
            }
        }
        if bad_edges > 0 {
            file.findings.push(Finding::new(
                "SCO-E-AI-INDEX",
                Severity::Error,
                format!("AI mesh: {bad_edges} kenarın köşe indeksi aralık dışı ({vc} köşe)"),
            ));
        }
        if bad_face_count > 0 {
            file.findings.push(Finding::new(
                "SCO-W-AI-FACECOUNT",
                Severity::Warning,
                format!("AI mesh: {bad_face_count} kenarda beklenmeyen face_count değeri (-1/1/2 dışı)"),
            ));
        }
        let mut bad_faces = 0u32;
        let mut non_quad_tri = 0u32;
        let mut has_more_one = 0u32;
        let mut bad_has_more = 0u32;
        let mut nonfinite = 0u32;
        for v in &ai.vertices {
            if v.iter().any(|c| !c.is_finite()) {
                nonfinite += 1;
            }
        }
        for face in &ai.faces {
            let k = face.vertex_indices.len();
            if k != 3 && k != 4 {
                non_quad_tri += 1;
            }
            if face.vertex_indices.iter().any(|&i| i as usize >= vc)
                || face.edge_indices.iter().any(|&i| i as usize >= ec)
            {
                bad_faces += 1;
            }
            match face.has_more {
                0 => {}
                1 => has_more_one += 1,
                _ => bad_has_more += 1,
            }
        }
        if nonfinite > 0 {
            file.findings.push(Finding::new(
                "SCO-E-AI-NONFINITE",
                Severity::Error,
                format!("AI mesh: {nonfinite} köşede NaN/sonsuz değer var"),
            ));
        }
        if bad_faces > 0 {
            file.findings.push(Finding::new(
                "SCO-E-AI-INDEX",
                Severity::Error,
                format!("AI mesh: {bad_faces} yüzde köşe/kenar indeksi aralık dışı"),
            ));
        }
        if non_quad_tri > 0 {
            file.findings.push(Finding::new(
                "SCO-W-AI-K",
                Severity::Warning,
                format!("AI mesh: {non_quad_tri} yüz üçgen/dörtgen değil; ham korunuyor"),
            ));
        }
        if bad_has_more > 0 {
            file.findings.push(Finding::new(
                "SCO-W-AI-HASMORE",
                Severity::Warning,
                format!("AI mesh: {bad_has_more} yüzde beklenmeyen has_more değeri (0/1 dışı)"),
            ));
        }
        if has_more_one > 0 {
            file.findings.push(Finding::new(
                "SCO-I-AI-HASMORE",
                Severity::Info,
                format!("AI mesh: {has_more_one} yüzde has_more=1 ve ek alanı var (ham korunuyor)"),
            ));
        }
        if fc_minus_one > 0 {
            file.findings.push(Finding::new(
                "SCO-I-AI-FC-MINUS-ONE",
                Severity::Info,
                format!("AI mesh: {fc_minus_one} kenarda face_count=-1 (hesaplanmamış komşuluk; ham korunuyor)"),
            ));
        }
        let _ = (fc_one, fc_two);
        if ai.is_empty() {
            file.findings.push(Finding::new(
                "SCO-I-AI-EMPTY",
                Severity::Info,
                "AI mesh boş (0 köşe, 0 kenar, 0 yüz); bölüm yine de v4'te zorunludur",
            ));
        }
    }

    if let Some(terrain) = &file.terrain {
        if terrain.layers.is_empty() && terrain.cell_total() <= MAX_CELLS {
            file.findings.push(Finding::new(
                "SCO-I-TERRAIN-EMPTY",
                Severity::Info,
                "0 katmanlı zemin başlığı var; 20 baytlık başlık korunuyor",
            ));
        }
        for layer in &terrain.layers {
            if layer.enabled > 1 {
                file.findings.push(
                    Finding::new(
                        "SCO-W-LAYER-ENABLED",
                        Severity::Warning,
                        format!("beklenmeyen enabled değeri {} (0/1 dışı); korunuyor", layer.enabled),
                    )
                    .layer(layer.spec_no),
                );
            }
            match layer.kind {
                LayerKind::OpaqueUnknown => {
                    file.findings.push(
                        Finding::new(
                            "SCO-W-TERRAIN-OPAQUE",
                            Severity::Warning,
                            format!(
                                "tanınmayan katman indeksi {}: zemin bölümü ham/opak kabul edildi, zemin düzenlemesi kapalı",
                                layer.spec_no
                            ),
                        )
                        .layer(layer.spec_no),
                    );
                }
                LayerKind::U32Color => {
                    file.findings.push(
                        Finding::new(
                            "SCO-W-COLOR-UNVERIFIED",
                            Severity::Info,
                            "renk katmanı (ground_spec_no=-12565) hücreleri ham u32; kanal sırası doğrulanmadı",
                        )
                        .layer(layer.spec_no),
                    );
                }
                _ => {}
            }
            if let Some(known) = known_layer_name(layer.spec_no) {
                let name = layer.name_lossy();
                if !name.is_empty() && name != known {
                    file.findings.push(
                        Finding::new(
                            "SCO-I-LAYER-NAME",
                            Severity::Info,
                            format!(
                                "katman adı '{name}' spec ({}) için bilinen adla ('{known}') uyuşmuyor; ham korunuyor",
                                layer.spec_no
                            ),
                        )
                        .layer(layer.spec_no),
                    );
                }
            }
        }
    }
}
