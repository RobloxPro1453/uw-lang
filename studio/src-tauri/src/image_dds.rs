//! Image reading, PNG conversion, and DDS encoding/decoding for UW Studio's
//! texture preview, Assets inspector and PhotoCraft bridge.
//!
//! Classic D3D9 (legacy-header) DDS is supported for DXT1/BC1, DXT3/BC2,
//! DXT5/BC3, BC5 (ATI2) and uncompressed RGBA8. The classic header layout
//! below mirrors the game's own textures: flags 0x81007 (no mips) / 0xA1007
//! (mip chain) for block formats, caps 0x1000 / 0x401008, dwMipMapCount 0 or
//! the full level count down to 1x1. Pixel codecs use the `dds` crate
//! (image-rs/image-dds, MIT OR Apache-2.0); the legacy hand-rolled BC1 block
//! encoder is kept so existing DXT1 output stays byte-for-byte identical.

use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::platform::{base64_encode, write_bytes_with_parents};

/// Read an image file as a `data:` URL for direct <img> use (avoids needing
/// the Tauri asset protocol for arbitrary user paths).
#[tauri::command]
pub(crate) async fn read_image_data_url(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || read_image_data_url_inner(path))
        .await
        .map_err(|e| format!("read task panicked: {e}"))?
}

pub(crate) fn read_image_data_url_inner(path: String) -> Result<String, String> {
    let mime = match Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        other => return Err(format!("desteklenmeyen görsel biçimi: .{other}")),
    };
    let meta = std::fs::metadata(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    if meta.len() > 25 * 1024 * 1024 {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    let bytes = read_file_bounded(&path, 25 * 1024 * 1024)?;
    Ok(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

/// Read at most `limit + 1` bytes from `path` (metadata pre-check by the
/// caller stays the fast path; this bounds the read itself so a file that
/// grows after the check cannot exhaust memory).
pub(crate) fn read_file_bounded(path: &str, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let display_path = path.to_string();
    let file = std::fs::File::open(path).map_err(|e| format!("dosya okunamadı ({display_path}): {e}"))?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("dosya okunamadı ({display_path}): {e}"))?;
    if bytes.len() as u64 > limit {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    Ok(bytes)
}

// ---------------------------------------------------------------------------
// Image editor: decode any image to a PNG data URL, write PNG / DDS (BC1)
// ---------------------------------------------------------------------------

const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

/// Decode image bytes (PNG/JPG/BMP/TGA/DDS) via the `image` crate. DDS files
/// go through the full `dds` pipeline first (DXT1/3/5, BC5, uncompressed and
/// more); the legacy mask decoder below stays as a fallback helper.
pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    if bytes.starts_with(b"DDS ") {
        return decode_dds_bytes(bytes, 0).map(DynamicImage::ImageRgba8);
    }
    match image::load_from_memory(bytes) {
        Ok(img) => Ok(img),
        Err(e) => {
            if let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Tga) {
                // TGA has no magic bytes for the format guesser; try it
                // explicitly before giving up.
                Ok(img)
            } else {
                Err(e.to_string())
            }
        }
    }
}

/// Decode any image file (incl. .dds/.tga) to a PNG data URL for the editor.
///
/// Optional arguments keep the original `{ path }` call working:
/// - `mip`: DDS mip level to preview (default 0);
/// - `info`: when `true`, return the DDS header/mip inspection as JSON
///   instead of a PNG data URL (Assets panel inspector).
#[tauri::command]
pub(crate) async fn convert_image_to_png_data_url(
    path: String,
    mip: Option<u32>,
    info: Option<bool>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        convert_image_to_png_data_url_impl(path, mip, info)
    })
    .await
    .map_err(|e| format!("image task panicked: {e}"))?
}

#[cfg(test)]
pub(crate) fn convert_image_to_png_data_url_inner(path: String) -> Result<String, String> {
    convert_image_to_png_data_url_impl(path, None, None)
}

pub(crate) fn convert_image_to_png_data_url_impl(
    path: String,
    mip: Option<u32>,
    info: Option<bool>,
) -> Result<String, String> {
    let meta =
        std::fs::metadata(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    let bytes = read_file_bounded(&path, MAX_IMAGE_BYTES)?;
    if info.unwrap_or(false) {
        let inspected = inspect_dds(&bytes)?;
        return serde_json::to_string(&inspected)
            .map_err(|e| format!("DDS info serialization failed: {e}"));
    }
    let img = if bytes.starts_with(b"DDS ") {
        DynamicImage::ImageRgba8(decode_dds_bytes(&bytes, mip.unwrap_or(0))?)
    } else {
        decode_image_bytes(&bytes)?
    };
    let mut cursor = Cursor::new(Vec::new());
    img.write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| format!("PNG oluşturulamadı: {e}"))?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64_encode(cursor.get_ref())
    ))
}

/// Strip a `data:<mime>;base64,` prefix (if any) and base64-decode.
pub(crate) fn png_bytes_from_data_url(s: &str) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let trimmed = s.trim();
    let payload = match trimmed.strip_prefix("data:") {
        Some(rest) => rest.split_once(',').map(|(_, p)| p).unwrap_or(rest),
        None => trimmed,
    }
    .trim();
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .or_else(|_| {
            // Tolerate missing padding (some canvas encoders omit it).
            let mut padded = payload.to_string();
            while padded.len() % 4 != 0 {
                padded.push('=');
            }
            base64::engine::general_purpose::STANDARD.decode(&padded)
        })
        .map_err(|e| format!("base64 çözülemedi: {e}"))
}


/// Write an edited PNG data URL to disk atomically (temp file + rename):
/// as PNG, or encoded to a classic D3D9 DDS.
///
/// Accepted `format` values:
/// - `"png"`
/// - `"dds"`: legacy DXT1 with a full mip chain (byte-compatible with older Studio saves)
/// - `"dds:<dxt1|dxt3|dxt5|bc5|rgba8>"`: chosen codec with a full mip chain
/// - `"dds:<codec>:nomip"`: single mip level only
#[tauri::command]
pub(crate) async fn write_image_file(path: String, png_data_url: String, format: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || write_image_file_inner(path, png_data_url, format))
        .await
        .map_err(|e| format!("image task panicked: {e}"))?
}

pub(crate) fn write_image_file_inner(path: String, png_data_url: String, format: String) -> Result<(), String> {
    let out = encode_texture_output(&png_data_url, &format)?;
    // Encode fully in memory first: any failure above leaves the target
    // untouched. write_bytes_with_parents uses temp + fsync + rename.
    write_bytes_with_parents(&path, &out)
}

/// Encode a PNG data URL for a texture output format entirely in memory
/// (`png`, `dds`, `dds:<codec>[:nomip]`). Shared by `write_image_file` and the
/// Asset Atelier backup/verify save pipeline (`asset_texture_save`).
pub(crate) fn encode_texture_output(png_data_url: &str, format: &str) -> Result<Vec<u8>, String> {
    let bytes = png_bytes_from_data_url(png_data_url)?;
    match parse_output_format(format)? {
        OutputFormat::Png => Ok(bytes),
        OutputFormat::LegacyDds => {
            let img = decode_png_bytes(&bytes)?;
            Ok(encode_dds_bc1(&img.to_rgba8()))
        }
        OutputFormat::Dds { codec, mips } => {
            let img = decode_png_bytes(&bytes)?;
            encode_dds_codec(&img.to_rgba8(), codec, mips)
        }
    }
}

fn decode_png_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .or_else(|_| image::load_from_memory(bytes))
        .map_err(|e| format!("PNG çözülemedi: {e}"))
}

// --- DDS (classic D3D9 header) encoding/decoding ------------------------------
//
// The legacy comment this replaces blamed the `image_dds` crate for pulling
// `intel_tex_2`. That note was about a different crates.io package; the
// image-rs crate here is `dds` 0.2.0 (deps: astc-decode, bitflags, glam,
// resize, zerocopy) and has no native/intel_tex dependency. The hand-rolled
// BC1 block encoder below is kept only so existing DXT1 output stays
// byte-for-byte identical; DXT3/DXT5/BC5/RGBA8 and all decoding use `dds`.

const MAX_DDS_SIDE: u32 = 16_384;
/// Upper bound for an RGBA8 decode buffer (128 MiB) so a small hostile DDS
/// header cannot force a huge allocation in the preview pipeline.
const MAX_DDS_RGBA_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DdsCodec {
    Dxt1,
    Dxt3,
    Dxt5,
    Bc5,
    Rgba8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputFormat {
    Png,
    LegacyDds,
    Dds { codec: DdsCodec, mips: bool },
}

fn parse_output_format(format: &str) -> Result<OutputFormat, String> {
    let lowered = format.trim().to_ascii_lowercase();
    if lowered == "png" {
        return Ok(OutputFormat::Png);
    }
    if lowered == "dds" {
        return Ok(OutputFormat::LegacyDds);
    }
    let Some(rest) = lowered.strip_prefix("dds:") else {
        return Err(format!(
            "unsupported output format: \"{format}\" (\"png\" | \"dds\" | \"dds:<dxt1|dxt3|dxt5|bc5|rgba8>[:nomip]\")"
        ));
    };
    let mut parts = rest.split(':');
    let codec = match parts.next().unwrap_or("") {
        "dxt1" | "bc1" => DdsCodec::Dxt1,
        "dxt3" | "bc2" => DdsCodec::Dxt3,
        "dxt5" | "bc3" => DdsCodec::Dxt5,
        "bc5" | "ati2" => DdsCodec::Bc5,
        "rgba8" | "r8g8b8a8" | "uncompressed" => DdsCodec::Rgba8,
        other => {
            return Err(format!(
                "unsupported DDS codec \"{other}\" (expected dxt1 | dxt3 | dxt5 | bc5 | rgba8)"
            ))
        }
    };
    let mut mips = true;
    for flag in parts {
        match flag {
            "" => {}
            "nomip" | "no-mip" | "single" | "mips0" => mips = false,
            other => {
                return Err(format!(
                    "unsupported DDS option \"{other}\" (only optional `nomip` is accepted)"
                ))
            }
        }
    }
    Ok(OutputFormat::Dds { codec, mips })
}

fn dds_codec_format(codec: DdsCodec) -> dds::Format {
    match codec {
        DdsCodec::Dxt1 => dds::Format::BC1_UNORM,
        DdsCodec::Dxt3 => dds::Format::BC2_UNORM,
        DdsCodec::Dxt5 => dds::Format::BC3_UNORM,
        DdsCodec::Bc5 => dds::Format::BC5_UNORM,
        DdsCodec::Rgba8 => dds::Format::R8G8B8A8_UNORM,
    }
}

/// Successive 2x downscale chain down to 1x1 (floor-halving per axis — DDS
/// readers derive level sizes by halving, ceiling would shift blocks).
fn build_mip_chain(img: &RgbaImage) -> Vec<RgbaImage> {
    let mut levels: Vec<RgbaImage> = vec![img.clone()];
    loop {
        let cur = levels.last().expect("level 0 exists");
        let (w, h) = (cur.width(), cur.height());
        if w == 1 && h == 1 {
            break;
        }
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        levels.push(image::imageops::resize(
            cur,
            nw,
            nh,
            image::imageops::FilterType::Triangle,
        ));
    }
    levels
}

fn write_classic_dds_header(
    out: &mut Vec<u8>,
    width: u32,
    height: u32,
    codec: DdsCodec,
    level_count: usize,
    top_level_len: u32,
) {
    let has_mips = level_count > 1;
    let compressed = codec != DdsCodec::Rgba8;
    let push32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    out.extend_from_slice(b"DDS ");
    push32(out, 124); // dwSize
    let flags = match (compressed, has_mips) {
        (true, true) => 0x000A_1007,
        (true, false) => 0x0008_1007,
        (false, true) => 0x0002_100F,
        (false, false) => 0x0000_100F,
    };
    push32(out, flags);
    push32(out, height);
    push32(out, width);
    let pitch_or_linear = if compressed {
        top_level_len
    } else {
        width.saturating_mul(4)
    };
    push32(out, pitch_or_linear); // dwPitchOrLinearSize (top level)
    push32(out, 0); // dwDepth
    push32(out, if has_mips { level_count as u32 } else { 0 }); // dwMipMapCount
    out.extend_from_slice(&[0u8; 44]); // dwReserved1
    push32(out, 32); // pixel format dwSize
    if compressed {
        push32(out, 0x4); // DDPF_FOURCC
        let fourcc: &[u8; 4] = match codec {
            DdsCodec::Dxt1 => b"DXT1",
            DdsCodec::Dxt3 => b"DXT3",
            DdsCodec::Dxt5 => b"DXT5",
            DdsCodec::Bc5 => b"ATI2",
            DdsCodec::Rgba8 => unreachable!("RGBA8 is uncompressed"),
        };
        out.extend_from_slice(fourcc);
        push32(out, 0); // dwRGBBitCount
        out.extend_from_slice(&[0u8; 16]); // R/G/B/A masks
    } else {
        push32(out, 0x41); // DDPF_RGB | DDPF_ALPHAPIXELS
        out.extend_from_slice(b"\0\0\0\0"); // no FOURCC
        push32(out, 32);
        push32(out, 0x0000_00FF); // R
        push32(out, 0x0000_FF00); // G
        push32(out, 0x00FF_0000); // B
        push32(out, 0xFF00_0000); // A
    }
    push32(out, if has_mips { 0x0040_1008 } else { 0x0000_1000 }); // dwCaps
    out.extend_from_slice(&[0u8; 16]); // dwCaps2..dwReserved2
    debug_assert_eq!(out.len(), 128);
}

fn encode_dds_level(level: &RgbaImage, codec: DdsCodec) -> Result<Vec<u8>, String> {
    match codec {
        DdsCodec::Dxt1 => Ok(encode_bc1_level(level)),
        other => {
            let size = dds::Size::new(level.width(), level.height());
            let view = dds::ImageView::new(level.as_raw(), size, dds::ColorFormat::RGBA_U8)
                .ok_or_else(|| "invalid RGBA buffer for DDS encoding".to_string())?;
            let mut options = dds::EncodeOptions::default();
            options.parallel = false;
            let mut out = Vec::new();
            dds::encode(
                &mut out,
                view,
                dds_codec_format(other),
                None,
                &options,
            )
            .map_err(|e| format!("DDS encoding failed ({other:?}): {e}"))?;
            Ok(out)
        }
    }
}

/// Encode an RGBA image as a classic D3D9 DDS in the requested codec,
/// optionally with a full mip chain down to 1x1.
pub(crate) fn encode_dds_codec(
    img: &RgbaImage,
    codec: DdsCodec,
    with_mips: bool,
) -> Result<Vec<u8>, String> {
    if img.width() == 0 || img.height() == 0 {
        return Err("cannot encode an empty image as DDS".to_string());
    }
    if img.width() > MAX_DDS_SIDE || img.height() > MAX_DDS_SIDE {
        return Err(format!(
            "image is too large for DDS: {}x{} (maximum side is {MAX_DDS_SIDE})",
            img.width(),
            img.height()
        ));
    }
    let levels = if with_mips {
        build_mip_chain(img)
    } else {
        vec![img.clone()]
    };
    let mut encoded: Vec<Vec<u8>> = Vec::with_capacity(levels.len());
    for level in &levels {
        encoded.push(encode_dds_level(level, codec)?);
    }
    let payload_len: usize = encoded.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(128 + payload_len);
    let top_len = u32::try_from(encoded[0].len())
        .map_err(|_| "encoded DDS surface is too large".to_string())?;
    write_classic_dds_header(&mut out, img.width(), img.height(), codec, encoded.len(), top_len);
    for level in &encoded {
        out.extend_from_slice(level);
    }
    Ok(out)
}

fn le_u32(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn dds_max_mip_count(width: u32, height: u32) -> u32 {
    let longest = width.max(height).max(1);
    32 - longest.leading_zeros()
}

fn validate_dds_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 || width > MAX_DDS_SIDE || height > MAX_DDS_SIDE {
        return Err(format!(
            "invalid DDS dimensions {width}x{height} (each side must be 1..={MAX_DDS_SIDE})"
        ));
    }
    let pixels = width as u64 * height as u64;
    if pixels.saturating_mul(4) > MAX_DDS_RGBA_BYTES {
        return Err(format!(
            "DDS image {width}x{height} exceeds the decoded-size limit ({} MiB)",
            MAX_DDS_RGBA_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}

/// Decode a single 2D DDS texture at `mip` level (0 = largest) to RGBA8.
pub(crate) fn decode_dds_bytes(bytes: &[u8], mip: u32) -> Result<RgbaImage, String> {
    if bytes.len() < 128 || !bytes.starts_with(b"DDS ") {
        return Err("not a valid DDS file: missing 128-byte header or DDS magic".to_string());
    }
    let width = le_u32(bytes, 16);
    let height = le_u32(bytes, 12);
    validate_dds_dimensions(width, height)?;
    let mut decoder = dds::Decoder::new(Cursor::new(bytes))
        .map_err(|e| format!("DDS header could not be parsed: {e}"))?;
    if !decoder.layout().is_texture() {
        return Err(
            "only single 2D texture DDS files can be decoded (cube maps, volumes and arrays are not supported)"
                .to_string(),
        );
    }
    let mip_levels = decoder
        .layout()
        .texture()
        .map(|texture| texture.mipmaps())
        .unwrap_or(1) as u32;
    if mip >= mip_levels {
        return Err(format!(
            "mip level {mip} is out of range (texture has {mip_levels} mip level(s))"
        ));
    }
    for _ in 0..mip {
        decoder
            .skip_surface()
            .map_err(|e| format!("DDS pixel data is truncated or invalid: {e}"))?;
    }
    let info = decoder
        .surface_info()
        .ok_or_else(|| "DDS file contains no surface data".to_string())?;
    let size = info.size();
    let pixels = size.pixels();
    if pixels == 0 || pixels.saturating_mul(4) > MAX_DDS_RGBA_BYTES {
        return Err("DDS mip surface is empty or exceeds the decoded-size limit".to_string());
    }
    let mut rgba = vec![0u8; pixels as usize * 4];
    let view = dds::ImageViewMut::new(&mut rgba, size, dds::ColorFormat::RGBA_U8)
        .ok_or_else(|| "DDS decode buffer size mismatch".to_string())?;
    decoder
        .read_surface(view)
        .map_err(|e| format!("DDS decoding failed: {e}"))?;
    RgbaImage::from_raw(size.width, size.height, rgba)
        .ok_or_else(|| "DDS decoder produced an invalid image buffer".to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DdsLevelInfo {
    pub level: u32,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DdsWarning {
    pub code: String,
    pub detail: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DdsInfo {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub fourcc: Option<String>,
    pub dx10: bool,
    pub flags: u32,
    pub caps: u32,
    pub declared_mip_count: u32,
    pub mip_count: u32,
    pub levels: Vec<DdsLevelInfo>,
    pub data_bytes: u64,
    pub file_bytes: usize,
    pub expected_max_mips: u32,
    pub warband_compatible: bool,
    pub can_preview: bool,
    pub warnings: Vec<DdsWarning>,
}

fn dds_warning(code: &str, detail: impl Into<String>) -> DdsWarning {
    DdsWarning {
        code: code.to_string(),
        detail: detail.into(),
    }
}

fn dds_format_label(format: dds::Format, fourcc: Option<&str>) -> String {
    match format {
        dds::Format::BC1_UNORM => "DXT1 / BC1".to_string(),
        dds::Format::BC2_UNORM | dds::Format::BC2_UNORM_PREMULTIPLIED_ALPHA => {
            "DXT3 / BC2".to_string()
        }
        dds::Format::BC3_UNORM
        | dds::Format::BC3_UNORM_PREMULTIPLIED_ALPHA
        | dds::Format::BC3_UNORM_NORMAL
        | dds::Format::BC3_UNORM_RXGB => "DXT5 / BC3".to_string(),
        dds::Format::BC4_UNORM | dds::Format::BC4_SNORM => "BC4".to_string(),
        dds::Format::BC5_UNORM | dds::Format::BC5_SNORM => "BC5 / ATI2".to_string(),
        dds::Format::BC7_UNORM => "BC7".to_string(),
        dds::Format::R8G8B8A8_UNORM => "RGBA8 (uncompressed)".to_string(),
        dds::Format::B8G8R8A8_UNORM => "BGRA8 (uncompressed)".to_string(),
        dds::Format::B8G8R8X8_UNORM => "BGRX8 (uncompressed)".to_string(),
        dds::Format::R8G8B8_UNORM => "RGB8 (uncompressed)".to_string(),
        dds::Format::B8G8R8_UNORM => "BGR8 (uncompressed)".to_string(),
        other => match fourcc {
            Some(code) => format!("{other:?} ({code})"),
            None => format!("{other:?}"),
        },
    }
}

fn is_classic_warband_format(format: dds::Format) -> bool {
    matches!(
        format,
        dds::Format::BC1_UNORM
            | dds::Format::BC2_UNORM
            | dds::Format::BC3_UNORM
            | dds::Format::BC5_UNORM
            | dds::Format::R8G8B8A8_UNORM
            | dds::Format::B8G8R8A8_UNORM
            | dds::Format::B8G8R8X8_UNORM
            | dds::Format::R8G8B8_UNORM
            | dds::Format::B8G8R8_UNORM
            | dds::Format::B5G6R5_UNORM
            | dds::Format::B5G5R5A1_UNORM
            | dds::Format::B4G4R4A4_UNORM
    )
}

/// Inspect a DDS header, mip levels and payload and report compatibility
/// warnings. Hard errors are reserved for files that are not parseable DDS
/// headers at all; unsupported codecs are reported as warnings with
/// `canPreview = false` so the Assets inspector can still show them.
pub(crate) fn inspect_dds(bytes: &[u8]) -> Result<DdsInfo, String> {
    if bytes.len() < 128 || !bytes.starts_with(b"DDS ") {
        return Err("not a valid DDS file: missing 128-byte header or DDS magic".to_string());
    }
    if le_u32(bytes, 4) != 124 {
        return Err(format!(
            "invalid DDS header size {} (expected 124)",
            le_u32(bytes, 4)
        ));
    }
    if le_u32(bytes, 76) != 32 {
        return Err(format!(
            "invalid DDS pixel format size {} (expected 32)",
            le_u32(bytes, 76)
        ));
    }
    let width = le_u32(bytes, 16);
    let height = le_u32(bytes, 12);
    validate_dds_dimensions(width, height)?;

    let flags = le_u32(bytes, 8);
    let caps = le_u32(bytes, 108);
    let raw_mips = le_u32(bytes, 28);
    let pf_flags = le_u32(bytes, 80);
    let bit_count = le_u32(bytes, 88);
    let fourcc = if pf_flags & 0x4 != 0 {
        Some(String::from_utf8_lossy(&bytes[84..88]).trim_end_matches('\0').to_string())
    } else {
        None
    };
    let dx10 = fourcc.as_deref() == Some("DX10");
    let raw_declared_mips = if flags & 0x2_0000 != 0 || caps & 0x8 != 0 || caps & 0x0040_0000 != 0 {
        raw_mips.max(1)
    } else {
        1
    };
    let expected_max_mips = dds_max_mip_count(width, height);
    // Never echo an absurd header mip count back to callers/frontend.
    let declared_mip_count = raw_declared_mips.min(expected_max_mips.max(1));
    let mut warnings: Vec<DdsWarning> = Vec::new();
    if raw_declared_mips > expected_max_mips {
        warnings.push(dds_warning(
            "mip_count_mismatch",
            format!(
                "header declares {raw_declared_mips} mip level(s), but {width}x{height} allows at most {expected_max_mips}"
            ),
        ));
    }

    match dds::Decoder::new(Cursor::new(bytes)) {
        Ok(mut decoder) => {
            let format = decoder.format();
            let header_mips = decoder.header().mipmap_count().get();
            let header_byte_len = decoder.header().byte_len();
            let layout = decoder.layout();
            let is_texture = layout.is_texture();
            let mut levels: Vec<DdsLevelInfo> = Vec::new();
            if is_texture {
                loop {
                    let Some(surface) = decoder.surface_info() else {
                        break;
                    };
                    let size = surface.size();
                    levels.push(DdsLevelInfo {
                        level: levels.len() as u32,
                        width: size.width,
                        height: size.height,
                        bytes: surface.data_len(),
                    });
                    if levels.len() >= 64 {
                        break;
                    }
                    if let Err(e) = decoder.skip_surface() {
                        return Err(format!("DDS pixel data is truncated or invalid: {e}"));
                    }
                }
            }
            let data_bytes: u64 = levels.iter().map(|level| level.bytes).sum();
            let header_len = 4 + header_byte_len;
            let actual_data = bytes.len().saturating_sub(header_len) as u64;
            if is_texture {
                if actual_data < data_bytes {
                    return Err(format!(
                        "DDS pixel data is truncated: expected {data_bytes} bytes, found {actual_data}"
                    ));
                }
                if actual_data > data_bytes {
                    warnings.push(dds_warning(
                        "trailing_data",
                        format!("{} extra byte(s) after the last level", actual_data - data_bytes),
                    ));
                }
                if header_mips != levels.len() as u32 {
                    warnings.push(dds_warning(
                        "mip_count_mismatch",
                        format!(
                            "header declares {header_mips} mip level(s), data has {}",
                            levels.len()
                        ),
                    ));
                }
                if levels.len() > 1 && levels.len() as u32 != expected_max_mips {
                    warnings.push(dds_warning(
                        "partial_mip_chain",
                        format!(
                            "mip chain has {} of {expected_max_mips} possible level(s)",
                            levels.len()
                        ),
                    ));
                }
                if levels.len() == 1 && expected_max_mips > 1 {
                    warnings.push(dds_warning(
                        "single_mip_level",
                        format!(
                            "texture has no mip chain (full chain for {width}x{height} would be {expected_max_mips} levels)"
                        ),
                    ));
                }
            }
            if !is_texture {
                warnings.push(dds_warning(
                    "not_2d_texture",
                    "cube maps, volumes and texture arrays are not previewable here".to_string(),
                ));
            }
            if dx10 {
                warnings.push(dds_warning(
                    "dx10_header",
                    "DX10 extended header: classic Warband DX9 textures use legacy headers".to_string(),
                ));
            }
            if width & (width - 1) != 0 || height & (height - 1) != 0 {
                warnings.push(dds_warning(
                    "non_power_of_two",
                    format!("{width}x{height} is not a power-of-two size"),
                ));
            }
            let warband_compatible = !dx10 && is_classic_warband_format(format);
            if !warband_compatible && !dx10 {
                warnings.push(dds_warning(
                    "non_classic_format",
                    format!(
                        "{:?} is outside the classic Warband DX9 set (DXT1/DXT3/DXT5/BC5/uncompressed)",
                        format
                    ),
                ));
            }
            Ok(DdsInfo {
                width,
                height,
                format: dds_format_label(format, fourcc.as_deref()),
                fourcc,
                dx10,
                flags,
                caps,
                declared_mip_count,
                mip_count: levels.len() as u32,
                levels,
                data_bytes,
                file_bytes: bytes.len(),
                expected_max_mips,
                warband_compatible,
                can_preview: is_texture,
                warnings,
            })
        }
        Err(e) => {
            let label = match &fourcc {
                Some(code) if code != "DX10" => code.clone(),
                _ if pf_flags & 0x4 == 0 => {
                    format!("uncompressed/masked ({bit_count} bpp)")
                }
                _ => "unknown / DX10".to_string(),
            };
            warnings.push(dds_warning(
                "unsupported_format",
                format!("DDS decoder rejected this header: {e}"),
            ));
            if dx10 {
                warnings.push(dds_warning(
                    "dx10_header",
                    "DX10 extended header: classic Warband DX9 textures use legacy headers".to_string(),
                ));
            }
            if width & (width - 1) != 0 || height & (height - 1) != 0 {
                warnings.push(dds_warning(
                    "non_power_of_two",
                    format!("{width}x{height} is not a power-of-two size"),
                ));
            }
            Ok(DdsInfo {
                width,
                height,
                format: label,
                fourcc,
                dx10,
                flags,
                caps,
                declared_mip_count,
                mip_count: declared_mip_count,
                levels: Vec::new(),
                data_bytes: bytes.len().saturating_sub(128) as u64,
                file_bytes: bytes.len(),
                expected_max_mips,
                warband_compatible: false,
                can_preview: false,
                warnings,
            })
        }
    }
}

// --- Legacy DXT1 block encoder (kept for byte-compatible DXT1 output) ---------

pub(crate) fn quantize_565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16 >> 3) & 0x1F) << 11) | (((g as u16 >> 2) & 0x3F) << 5) | ((b as u16 >> 3) & 0x1F)
}

pub(crate) fn expand_565(c: u16) -> [i32; 3] {
    let r5 = ((c >> 11) & 0x1F) as i32;
    let g6 = ((c >> 5) & 0x3F) as i32;
    let b5 = (c & 0x1F) as i32;
    [r5 * 255 / 31, g6 * 255 / 63, b5 * 255 / 31]
}

pub(crate) fn pixel_luma(p: &[u8; 4]) -> i32 {
    (p[0] as i32 * 54 + p[1] as i32 * 183 + p[2] as i32 * 19) >> 8
}

/// Encode one 4x4 block. Endpoints are the min/max-luma colors quantized to
/// RGB565; each pixel takes the nearest interpolated palette color. When
/// every pixel is transparent (alpha < 128) the block uses BC1's 1-bit-alpha
/// mode (c0 <= c1) with index 3 = transparent.
pub(crate) fn encode_bc1_block(px: &[[u8; 4]; 16]) -> [u8; 8] {
    // Karışık blok (opak + saydam piksel): 1-bit alfa modu seçilir; renk
    // uçları yalnız opak piksellerden alınır (saydamlar ucu bozmasın ya da
    // alfa kenarları silinmesin). Tamamen saydam blok eskisi gibi.
    let transparent = px.iter().any(|p| p[3] < 128);
    let mut min_i = 0usize;
    let mut max_i = 0usize;
    let (mut min_l, mut max_l) = (i32::MAX, i32::MIN);
    for (i, p) in px.iter().enumerate() {
        if transparent && p[3] < 128 {
            continue;
        }
        let l = pixel_luma(p);
        if l < min_l {
            min_l = l;
            min_i = i;
        }
        if l > max_l {
            max_l = l;
            max_i = i;
        }
    }
    let mut c0 = quantize_565(px[max_i][0], px[max_i][1], px[max_i][2]);
    let mut c1 = quantize_565(px[min_i][0], px[min_i][1], px[min_i][2]);
    if transparent {
        if c0 > c1 {
            std::mem::swap(&mut c0, &mut c1);
        }
    } else if c0 < c1 {
        std::mem::swap(&mut c0, &mut c1);
    }

    let a = expand_565(c0);
    let b = expand_565(c1);
    // Palette entries 0..=2 are reachable in both modes; entry 3 is the
    // opaque-mode quarter interpolation, or the transparent slot.
    let mut palette = [[0i32; 3]; 4];
    palette[0] = a;
    palette[1] = b;
    palette[2] = if transparent {
        [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]
    } else {
        [
            (2 * a[0] + b[0]) / 3,
            (2 * a[1] + b[1]) / 3,
            (2 * a[2] + b[2]) / 3,
        ]
    };
    palette[3] = [
        (a[0] + 2 * b[0]) / 3,
        (a[1] + 2 * b[1]) / 3,
        (a[2] + 2 * b[2]) / 3,
    ];
    let reachable = if transparent { 3 } else { 4 };

    let mut indices: u32 = 0;
    for (i, p) in px.iter().enumerate() {
        let idx = if transparent && p[3] < 128 {
            3u32
        } else {
            let mut best = 0u32;
            let mut best_d = i32::MAX;
            for (c, pal) in palette.iter().take(reachable).enumerate() {
                let d = (p[0] as i32 - pal[0]).pow(2)
                    + (p[1] as i32 - pal[1]).pow(2)
                    + (p[2] as i32 - pal[2]).pow(2);
                if d < best_d {
                    best_d = d;
                    best = c as u32;
                }
            }
            best
        };
        indices |= idx << (2 * i);
    }

    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..8].copy_from_slice(&indices.to_le_bytes());
    out
}

pub(crate) fn encode_bc1_level(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = (img.width(), img.height());
    let mut out = Vec::with_capacity(
        (w.div_ceil(4) as usize) * (h.div_ceil(4) as usize) * 8,
    );
    for by in 0..h.div_ceil(4) {
        for bx in 0..w.div_ceil(4) {
            let mut px = [[0u8; 4]; 16];
            for y in 0..4u32 {
                for x in 0..4u32 {
                    // Edge pixels replicate into partial edge blocks.
                    let sx = (bx * 4 + x).min(w - 1);
                    let sy = (by * 4 + y).min(h - 1);
                    px[(y * 4 + x) as usize] = img.get_pixel(sx, sy).0;
                }
            }
            out.extend_from_slice(&encode_bc1_block(&px));
        }
    }
    out
}

/// Encode an RGBA image as a classic (D3D9-style) DXT1 DDS file with a full
/// mip chain down to 1x1 (or a single level for a 1x1 input).
pub(crate) fn encode_dds_bc1(img: &RgbaImage) -> Vec<u8> {
    // Mip chain by successive 2x downscaling (floor-halving per axis —
    // DDS readers derive level sizes by halving, ceiling would shift blocks).
    let mut levels: Vec<RgbaImage> = vec![img.clone()];
    loop {
        let cur = levels.last().expect("level 0 exists");
        let (w, h) = (cur.width(), cur.height());
        if w == 1 && h == 1 {
            break;
        }
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        levels.push(image::imageops::resize(
            cur,
            nw,
            nh,
            image::imageops::FilterType::Triangle,
        ));
    }
    let encoded: Vec<Vec<u8>> = levels.iter().map(encode_bc1_level).collect();
    let has_mips = encoded.len() > 1;

    let mut out = Vec::with_capacity(128 + encoded.iter().map(Vec::len).sum::<usize>());
    out.extend_from_slice(b"DDS ");
    let push32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    push32(&mut out, 124); // dwSize
    push32(&mut out, if has_mips { 0x000A_1007 } else { 0x0008_1007 }); // dwFlags
    push32(&mut out, img.height());
    push32(&mut out, img.width());
    push32(&mut out, encoded[0].len() as u32); // dwPitchOrLinearSize (top level)
    push32(&mut out, 0); // dwDepth
    push32(&mut out, if has_mips { encoded.len() as u32 } else { 0 }); // dwMipMapCount
    out.extend_from_slice(&[0u8; 44]); // dwReserved1
    push32(&mut out, 32); // pixel format dwSize
    push32(&mut out, 0x4); // pixel format flags: DDPF_FOURCC
    out.extend_from_slice(b"DXT1");
    push32(&mut out, 0); // dwRGBBitCount
    out.extend_from_slice(&[0u8; 16]); // R/G/B/A masks
    push32(&mut out, if has_mips { 0x0040_1008 } else { 0x0000_1000 }); // dwCaps
    out.extend_from_slice(&[0u8; 16]); // dwCaps2, dwCaps3, dwCaps4, dwReserved2
    debug_assert_eq!(out.len(), 128);
    for level in &encoded {
        out.extend_from_slice(level);
    }
    out
}

// --- Uncompressed DDS decoding (fallback; the `image` crate is DXT-only) ----

#[cfg(test)]
pub(crate) fn dds_channel(px: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 255;
    }
    let shift = mask.trailing_zeros();
    let bits = mask.count_ones();
    if bits >= 32 {
        // A corrupt/clamped mask with all bits set would overflow the
        // (1 << bits) computation below; the channel is the raw byte.
        return (px & mask) as u8;
    }
    let max = (1u32 << bits) - 1;
    if max == 0 {
        return 255;
    }
    (((px & mask) >> shift) * 255 / max) as u8
}

/// Minimal mask-based decoder for uncompressed DDS (16/24/32 bpp). Kept as a
/// test-only reference for the legacy header unit test in `lib.rs`.
#[cfg(test)]
pub(crate) fn decode_uncompressed_dds(bytes: &[u8]) -> Result<DynamicImage, String> {
    if bytes.len() < 128 || !bytes.starts_with(b"DDS ") {
        return Err("geçersiz DDS başlığı".to_string());
    }
    let u32le = |off: usize| -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    };
    let (width, height) = (u32le(16) as usize, u32le(12) as usize);
    let pitch_field = u32le(20) as usize;
    if u32le(80) & 0x4 != 0 {
        return Err("sıkıştırılmış (DXT) DDS bu çözücüde desteklenmiyor".to_string());
    }
    let bit_count = u32le(88) as usize;
    let masks = [u32le(92), u32le(96), u32le(100), u32le(104)];
    let bpp = bit_count / 8;
    if !(2..=4).contains(&bpp) || bit_count % 8 != 0 {
        return Err(format!("desteklenmeyen DDS bpp: {bit_count}"));
    }
    if width == 0 || height == 0 {
        return Err("geçersiz DDS boyutları".to_string());
    }
    let pitch = if pitch_field >= width * bpp {
        pitch_field
    } else {
        width * bpp
    };
    let data = &bytes[128..];
    let needed = pitch
        .checked_mul(height.saturating_sub(1))
        .and_then(|v| v.checked_add(width * bpp))
        .ok_or_else(|| "DDS boyutları çok büyük".to_string())?;
    if data.len() < needed {
        return Err("DDS verisi eksik/kesik".to_string());
    }
    let luminance_only = masks[0] != 0 && masks[1] == 0 && masks[2] == 0;
    let mut img = RgbaImage::new(width as u32, height as u32);
    for y in 0..height {
        let row = &data[y * pitch..y * pitch + width * bpp];
        for x in 0..width {
            let mut px: u32 = 0;
            for i in 0..bpp {
                px |= (row[x * bpp + i] as u32) << (8 * i);
            }
            let r = dds_channel(px, masks[0]);
            let (g, b) = if luminance_only {
                (r, r)
            } else {
                (dds_channel(px, masks[1]), dds_channel(px, masks[2]))
            };
            let a = dds_channel(px, masks[3]);
            img.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, a]));
        }
    }
    Ok(DynamicImage::ImageRgba8(img))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_dds_dir(tag: &str) -> std::path::PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_dds_{}_{}_{}",
            tag,
            std::process::id(),
            seq
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn solid(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(w, h, image::Rgba(rgba))
    }

    fn gradient_8x8() -> RgbaImage {
        let mut img = RgbaImage::new(8, 8);
        for y in 0..8u32 {
            for x in 0..8u32 {
                img.put_pixel(
                    x,
                    y,
                    image::Rgba([
                        (x * 31 + 7) as u8,
                        (y * 29 + 11) as u8,
                        ((x + y) * 13 + 3) as u8,
                        (200 - x * 6 - y * 4) as u8,
                    ]),
                );
            }
        }
        img
    }

    fn png_data_url(img: &RgbaImage) -> String {
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img.clone())
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("encode PNG");
        format!(
            "data:image/png;base64,{}",
            base64_encode(cursor.get_ref())
        )
    }

    fn decode_png_data_url(url: &str) -> RgbaImage {
        let bytes = png_bytes_from_data_url(url).expect("base64 PNG");
        image::load_from_memory(&bytes)
            .expect("decode PNG")
            .to_rgba8()
    }

    fn has_warning(info: &DdsInfo, code: &str) -> bool {
        info.warnings.iter().any(|w| w.code == code)
    }

    #[test]
    fn parse_output_format_accepts_codecs_and_rejects_junk() {
        assert_eq!(parse_output_format("png").unwrap(), OutputFormat::Png);
        assert_eq!(parse_output_format(" DDS ").unwrap(), OutputFormat::LegacyDds);
        assert_eq!(
            parse_output_format("dds:dxt5").unwrap(),
            OutputFormat::Dds { codec: DdsCodec::Dxt5, mips: true }
        );
        assert_eq!(
            parse_output_format("dds:BC5:nomip").unwrap(),
            OutputFormat::Dds { codec: DdsCodec::Bc5, mips: false }
        );
        assert_eq!(
            parse_output_format("dds:rgba8:nomip").unwrap(),
            OutputFormat::Dds { codec: DdsCodec::Rgba8, mips: false }
        );
        assert!(parse_output_format("jpg").is_err());
        assert!(parse_output_format("dds:bogus").is_err());
        assert!(parse_output_format("dds:dxt5:mipmap").is_err());
    }

    #[test]
    fn classic_headers_and_exact_sizes_for_every_codec() {
        let img = gradient_8x8();
        let cases: [(DdsCodec, &[u8; 4], bool, u32, usize); 9] = [
            (DdsCodec::Dxt1, b"DXT1", true, 0x000A_1007, 128 + 32 + 8 + 8 + 8),
            (DdsCodec::Dxt1, b"DXT1", false, 0x0008_1007, 128 + 32),
            (DdsCodec::Dxt5, b"DXT5", true, 0x000A_1007, 128 + 64 + 16 + 16 + 16),
            (DdsCodec::Dxt5, b"DXT5", false, 0x0008_1007, 128 + 64),
            (DdsCodec::Dxt3, b"DXT3", true, 0x000A_1007, 128 + 64 + 16 + 16 + 16),
            (DdsCodec::Dxt3, b"DXT3", false, 0x0008_1007, 128 + 64),
            (DdsCodec::Bc5, b"ATI2", true, 0x000A_1007, 128 + 64 + 16 + 16 + 16),
            (DdsCodec::Rgba8, &[0, 0, 0, 0], true, 0x0002_100F, 128 + 256 + 64 + 16 + 4),
            (DdsCodec::Rgba8, &[0, 0, 0, 0], false, 0x0000_100F, 128 + 256),
        ];
        for (codec, fourcc, mips, expected_flags, expected_len) in cases {
            let bytes = encode_dds_codec(&img, codec, mips).expect("encode");
            assert_eq!(bytes.len(), expected_len, "length for {codec:?} mips={mips}");
            assert_eq!(&bytes[0..4], b"DDS ");
            assert_eq!(le_u32(&bytes, 4), 124);
            assert_eq!(le_u32(&bytes, 8), expected_flags, "flags for {codec:?}");
            assert_eq!(le_u32(&bytes, 12), 8, "height");
            assert_eq!(le_u32(&bytes, 16), 8, "width");
            assert_eq!(le_u32(&bytes, 24), 0, "depth");
            assert_eq!(le_u32(&bytes, 76), 32, "pf size");
            assert!(bytes[32..76].iter().all(|&b| b == 0), "reserved1 zero");
            if codec == DdsCodec::Rgba8 {
                assert_eq!(le_u32(&bytes, 20), 32, "pitch = width * 4");
                assert_eq!(le_u32(&bytes, 28), if mips { 4 } else { 0 });
                assert_eq!(le_u32(&bytes, 80), 0x41, "RGB | ALPHAPIXELS");
                assert_eq!(&bytes[84..88], &[0, 0, 0, 0], "no FOURCC");
                assert_eq!(le_u32(&bytes, 88), 32, "bit count");
                assert_eq!(le_u32(&bytes, 92), 0x0000_00FF);
                assert_eq!(le_u32(&bytes, 96), 0x0000_FF00);
                assert_eq!(le_u32(&bytes, 100), 0x00FF_0000);
                assert_eq!(le_u32(&bytes, 104), 0xFF00_0000);
            } else {
                assert_eq!(le_u32(&bytes, 20), if codec == DdsCodec::Dxt1 { 32 } else { 64 });
                assert_eq!(le_u32(&bytes, 28), if mips { 4 } else { 0 });
                assert_eq!(le_u32(&bytes, 80), 0x4, "FOURCC");
                assert_eq!(&bytes[84..88], fourcc);
                assert_eq!(le_u32(&bytes, 88), 0);
                assert!(bytes[92..108].iter().all(|&b| b == 0), "masks zero");
            }
            assert_eq!(
                le_u32(&bytes, 108),
                if mips { 0x0040_1008 } else { 0x0000_1000 },
                "caps for {codec:?}"
            );
            assert!(bytes[112..128].iter().all(|&b| b == 0), "caps2.. zero");
        }
    }

    #[test]
    fn dxt1_general_path_matches_legacy_bytes_exactly() {
        let img = gradient_8x8();
        let legacy = encode_dds_bc1(&img);
        let general = encode_dds_codec(&img, DdsCodec::Dxt1, true).expect("encode");
        assert_eq!(general, legacy, "dds:dxt1 must stay byte-identical to legacy dds");
    }

    #[test]
    fn roundtrip_solid_colors_alpha_and_lossless_rgba8() {
        let red_opaque = solid(4, 4, [255, 0, 0, 255]);
        for codec in [DdsCodec::Dxt1, DdsCodec::Dxt3, DdsCodec::Dxt5] {
            let bytes = encode_dds_codec(&red_opaque, codec, false).expect("encode");
            let decoded = decode_dds_bytes(&bytes, 0).expect("decode");
            for p in decoded.pixels() {
                assert!(
                    p[0] > 240 && p[1] < 16 && p[2] < 16 && p[3] == 255,
                    "{codec:?} got {p:?}"
                );
            }
        }
        // DXT3/DXT5 keep a real 8-bit alpha channel (unlike DXT1's 1-bit alpha).
        let half = solid(4, 4, [10, 200, 30, 128]);
        for codec in [DdsCodec::Dxt3, DdsCodec::Dxt5] {
            let bytes = encode_dds_codec(&half, codec, false).expect("encode");
            let decoded = decode_dds_bytes(&bytes, 0).expect("decode");
            let p = decoded.get_pixel(1, 2);
            assert!(p[1] > 185 && p[2] < 45, "{codec:?} color {p:?}");
            assert!((p[3] as i32 - 128).abs() <= 8, "{codec:?} alpha {p:?}");
        }
        // RGBA8 is exact for level 0.
        let img = gradient_8x8();
        let bytes = encode_dds_codec(&img, DdsCodec::Rgba8, true).expect("encode");
        let decoded = decode_dds_bytes(&bytes, 0).expect("decode");
        assert_eq!(decoded, img, "RGBA8 level 0 must be lossless");
    }

    #[test]
    fn bc5_roundtrips_two_channel_normal_data() {
        let mut img = RgbaImage::new(8, 8);
        for y in 0..8u32 {
            for x in 0..8u32 {
                img.put_pixel(x, y, image::Rgba([(x * 32 + 16) as u8, (y * 32 + 20) as u8, 0, 255]));
            }
        }
        let bytes = encode_dds_codec(&img, DdsCodec::Bc5, true).expect("encode");
        assert_eq!(&bytes[84..88], b"ATI2");
        let info = inspect_dds(&bytes).expect("inspect");
        assert!(info.format.contains("BC5"), "format {}", info.format);
        assert!(info.warband_compatible);
        let decoded = decode_dds_bytes(&bytes, 0).expect("decode");
        assert_eq!(decoded.dimensions(), (8, 8));
        for y in 0..8u32 {
            for x in 0..8u32 {
                let src = img.get_pixel(x, y);
                let got = decoded.get_pixel(x, y);
                assert!((got[0] as i32 - src[0] as i32).abs() <= 16, "R at {x},{y}: {got:?}");
                assert!((got[1] as i32 - src[1] as i32).abs() <= 16, "G at {x},{y}: {got:?}");
            }
        }
    }

    #[test]
    fn uncompressed_png_to_dds_to_png_is_byte_identical() {
        let img = gradient_8x8();
        let png_url = png_data_url(&img);
        let png_bytes = png_bytes_from_data_url(&png_url).expect("png bytes");
        let decoded_png = decode_image_bytes(&png_bytes).expect("decode PNG").to_rgba8();
        assert_eq!(decoded_png, img, "PNG roundtrip is lossless");

        let dds = encode_dds_codec(&decoded_png, DdsCodec::Rgba8, true).expect("encode DDS");
        let decoded = decode_image_bytes(&dds).expect("decode DDS").to_rgba8();
        assert_eq!(decoded, img, "DDS RGBA8 mip 0 equals source pixels");

        let reencoded = encode_dds_codec(&decoded, DdsCodec::Rgba8, true).expect("re-encode");
        assert_eq!(reencoded, dds, "PNG->DDS->PNG->DDS must be byte-identical for RGBA8");
    }

    #[test]
    fn mip_selection_returns_requested_level_dimensions() {
        for codec in [DdsCodec::Dxt5, DdsCodec::Rgba8] {
            let mut img = RgbaImage::new(16, 8);
            for y in 0..8u32 {
                for x in 0..16u32 {
                    img.put_pixel(x, y, image::Rgba([(x * 16) as u8, (y * 32) as u8, 64, 255]));
                }
            }
            let bytes = encode_dds_codec(&img, codec, true).expect("encode");
            let expected = [(16, 8), (8, 4), (4, 2), (2, 1), (1, 1)];
            for (level, (w, h)) in expected.iter().enumerate() {
                let decoded = decode_dds_bytes(&bytes, level as u32).expect("decode mip");
                assert_eq!(decoded.dimensions(), (*w, *h), "{codec:?} mip {level}");
            }
            let err = decode_dds_bytes(&bytes, expected.len() as u32).unwrap_err();
            assert!(err.contains("out of range"), "unexpected error: {err}");
        }
    }

    #[test]
    fn inspect_reports_headers_levels_and_warnings() {
        let img = gradient_8x8();
        let dxt5 = encode_dds_codec(&img, DdsCodec::Dxt5, true).expect("encode");
        let info = inspect_dds(&dxt5).expect("inspect");
        assert_eq!((info.width, info.height), (8, 8));
        assert!(info.format.contains("DXT5"), "format {}", info.format);
        assert_eq!(info.fourcc.as_deref(), Some("DXT5"));
        assert!(!info.dx10);
        assert_eq!(info.mip_count, 4);
        assert_eq!(info.declared_mip_count, 4);
        assert_eq!(info.expected_max_mips, 4);
        assert_eq!(
            info.levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>(),
            vec![(8, 8), (4, 4), (2, 2), (1, 1)]
        );
        assert_eq!(info.data_bytes, 64 + 16 + 16 + 16);
        assert!(info.warband_compatible);
        assert!(info.can_preview);
        assert!(info.warnings.is_empty(), "unexpected warnings: {:?}", info.warnings.iter().map(|w| &w.code).collect::<Vec<_>>());

        // Single-level non-power-of-two file gets both warnings.
        let mut npot = RgbaImage::new(6, 4);
        for y in 0..4u32 {
            for x in 0..6u32 {
                npot.put_pixel(x, y, image::Rgba([(x * 40) as u8, (y * 60) as u8, 20, 255]));
            }
        }
        let single = encode_dds_codec(&npot, DdsCodec::Dxt1, false).expect("encode");
        let single_info = inspect_dds(&single).expect("inspect");
        assert_eq!(single_info.mip_count, 1);
        assert_eq!(single_info.declared_mip_count, 1);
        assert!(has_warning(&single_info, "single_mip_level"));
        assert!(has_warning(&single_info, "non_power_of_two"));

        // Trailing bytes are reported, not silently swallowed.
        let mut padded = dxt5.clone();
        padded.extend_from_slice(&[1, 2, 3]);
        let padded_info = inspect_dds(&padded).expect("inspect padded");
        assert!(has_warning(&padded_info, "trailing_data"));
    }

    #[test]
    fn dx10_header_is_previewable_but_flagged_not_warband_classic() {
        let header = dds::header::Header::new_image(4, 4, dds::Format::BC1_UNORM);
        let mut buf = Vec::new();
        {
            let mut enc = dds::Encoder::new(&mut buf, dds::Format::BC1_UNORM, &header)
                .expect("dx10 encoder");
            let rgba = [255u8, 0, 0, 255].repeat(16);
            let view = dds::ImageView::new(&rgba, dds::Size::new(4, 4), dds::ColorFormat::RGBA_U8)
                .expect("view");
            enc.write_surface(view).expect("write surface");
            enc.finish().expect("finish");
        }
        let info = inspect_dds(&buf).expect("inspect DX10");
        assert!(info.dx10);
        assert!(info.can_preview);
        assert!(!info.warband_compatible);
        assert!(has_warning(&info, "dx10_header"));
        assert_eq!(info.file_bytes, buf.len());
        let decoded = decode_dds_bytes(&buf, 0).expect("decode DX10");
        assert_eq!(decoded.dimensions(), (4, 4));
    }

    #[test]
    fn corrupt_truncated_and_unknown_dds_are_rejected_or_flagged() {
        let img = gradient_8x8();
        let valid = encode_dds_codec(&img, DdsCodec::Dxt5, true).expect("encode");

        assert!(decode_dds_bytes(b"not a dds file", 0).is_err());
        assert!(inspect_dds(&valid[..64]).is_err());

        let truncated = &valid[..valid.len() - 4];
        assert!(inspect_dds(truncated).is_err(), "truncated payload must fail inspection");
        assert!(decode_dds_bytes(truncated, 3).is_err(), "truncated last mip must fail");

        let mut huge = valid.clone();
        huge[16..20].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        assert!(inspect_dds(&huge).is_err());
        assert!(decode_dds_bytes(&huge, 0).is_err());

        // Absurd declared mip count is clamped (never echoed as a huge level list).
        let mut bad_mips = valid.clone();
        bad_mips[28..32].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        match inspect_dds(&bad_mips) {
            Ok(info) => {
                assert!(info.declared_mip_count <= info.expected_max_mips);
                assert!(info.mip_count <= 64);
            }
            Err(_) => {} // rejecting it outright is also acceptable
        }

        // Unknown FOURCC is still inspectable (for diagnostics) but not previewable.
        let mut unknown = encode_dds_codec(&img, DdsCodec::Dxt1, true).expect("encode");
        unknown[84..88].copy_from_slice(b"ABCD");
        let info = inspect_dds(&unknown).expect("inspect unknown fourcc");
        assert!(!info.can_preview);
        assert!(!info.warband_compatible);
        assert!(has_warning(&info, "unsupported_format"));
        assert!(decode_dds_bytes(&unknown, 0).is_err());
    }

    #[test]
    fn png_dds_conversion_helpers_and_info_json() {
        let dir = temp_dds_dir("conv");
        let img = gradient_8x8();
        let dds_path = dir.join("sample.dds");
        write_image_file_inner(
            dds_path.to_string_lossy().into_owned(),
            png_data_url(&img),
            "dds:dxt5".to_string(),
        )
        .expect("write dxt5 dds");
        assert_eq!(&std::fs::read(&dds_path).unwrap()[84..88], b"DXT5");

        // DDS -> PNG data URL at mip 0 and mip 1.
        let png0 = convert_image_to_png_data_url_impl(
            dds_path.to_string_lossy().into_owned(),
            None,
            None,
        )
        .expect("dds to png");
        assert!(png0.starts_with("data:image/png;base64,"));
        assert_eq!(decode_png_data_url(&png0).dimensions(), (8, 8));
        let png1 = convert_image_to_png_data_url_impl(
            dds_path.to_string_lossy().into_owned(),
            Some(1),
            None,
        )
        .expect("dds mip1 to png");
        assert_eq!(decode_png_data_url(&png1).dimensions(), (4, 4));

        // Info JSON for the Assets inspector.
        let json = convert_image_to_png_data_url_impl(
            dds_path.to_string_lossy().into_owned(),
            None,
            Some(true),
        )
        .expect("dds info");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("info json");
        assert_eq!(parsed["width"], 8);
        assert_eq!(parsed["mipCount"], 4);
        assert_eq!(parsed["fourcc"], "DXT5");
        assert_eq!(parsed["warbandCompatible"], true);
        assert_eq!(parsed["levels"].as_array().map(|l| l.len()), Some(4));

        // Plain PNG still converts through the existing path.
        let png_path = dir.join("plain.png");
        std::fs::write(&png_path, png_bytes_from_data_url(&png_data_url(&solid(2, 2, [1, 2, 3, 255]))).unwrap()).unwrap();
        let converted = convert_image_to_png_data_url_inner(png_path.to_string_lossy().into_owned())
            .expect("png passthrough");
        assert_eq!(decode_png_data_url(&converted).get_pixel(0, 0).0, [1, 2, 3, 255]);

        // Non-DDS bytes are not accepted as DDS info.
        assert!(convert_image_to_png_data_url_impl(
            png_path.to_string_lossy().into_owned(),
            None,
            Some(true)
        )
        .is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_keeps_existing_file_on_errors_and_leaves_no_temp() {
        let dir = temp_dds_dir("atomic");
        let target = dir.join("texture.dds");
        let target_str = target.to_string_lossy().into_owned();
        std::fs::write(&target, b"old-bytes").unwrap();

        // Bad base64: rejected before any write.
        assert!(write_image_file_inner(target_str.clone(), "!!!notbase64".into(), "dds".into()).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old-bytes");

        // Valid PNG data URL, bad format: rejected before any write.
        let img = gradient_8x8();
        let url = png_data_url(&img);
        assert!(write_image_file_inner(target_str.clone(), url.clone(), "dds:bogus".into()).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old-bytes");

        // Valid base64 but not decodable image: encoding fails, old file stays.
        let garbage_url = format!("data:image/png;base64,{}", base64_encode(b"not a png"));
        assert!(write_image_file_inner(target_str.clone(), garbage_url, "dds:dxt5".into()).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old-bytes");

        let entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["texture.dds".to_string()], "no temp file left behind");

        // Successful save replaces the target and still leaves no temp file.
        write_image_file_inner(target_str.clone(), url.clone(), "dds:dxt5".into()).expect("save dxt5");
        let written = std::fs::read(&target).unwrap();
        assert!(written.starts_with(b"DDS "));
        assert_eq!(&written[84..88], b"DXT5");
        assert!(decode_dds_bytes(&written, 0).is_ok());
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["texture.dds".to_string()], "atomic rename cleaned temp");

        // Legacy "dds" format still writes exactly the old BC1 encoder bytes.
        write_image_file_inner(target_str.clone(), url.clone(), "dds".into()).expect("save legacy");
        assert_eq!(std::fs::read(&target).unwrap(), encode_dds_bc1(&img));

        // BC5 + nomip writes a single-level ATI2 file.
        let bc5_path = dir.join("normal.dds");
        write_image_file_inner(
            bc5_path.to_string_lossy().into_owned(),
            url.clone(),
            "dds:bc5:nomip".into(),
        )
        .expect("save bc5");
        let bc5 = std::fs::read(&bc5_path).unwrap();
        assert_eq!(&bc5[84..88], b"ATI2");
        assert_eq!(le_u32(&bc5, 28), 0, "no mip count for single level");
        let bc5_info = inspect_dds(&bc5).unwrap();
        assert_eq!(bc5_info.mip_count, 1);
        assert!(has_warning(&bc5_info, "single_mip_level"));

        // RGBA8 uncompressed save and PNG save.
        let raw_path = dir.join("raw.dds");
        write_image_file_inner(
            raw_path.to_string_lossy().into_owned(),
            url.clone(),
            "dds:rgba8".into(),
        )
        .expect("save rgba8");
        let raw_dds = std::fs::read(&raw_path).unwrap();
        assert_eq!(decode_dds_bytes(&raw_dds, 0).unwrap(), img);
        let png_path = dir.join("out.png");
        write_image_file_inner(png_path.to_string_lossy().into_owned(), url, "png".into())
            .expect("save png");
        assert_eq!(
            decode_png_data_url(&format!(
                "data:image/png;base64,{}",
                base64_encode(&std::fs::read(&png_path).unwrap())
            )),
            img
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}

