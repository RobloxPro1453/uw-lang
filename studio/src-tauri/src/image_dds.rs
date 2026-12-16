//! Image reading, PNG conversion, and DDS (BC1/uncompressed) encoding/decoding
//! for UW Studio's texture preview and PhotoCraft bridge.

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

/// Decode image bytes (PNG/JPG/BMP/TGA/DDS-DXT1/DXT3/DXT5) via the `image`
/// crate. The crate's DDS decoder has no uncompressed-DDS support, so those
/// fall back to `decode_uncompressed_dds` below.
pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    match image::load_from_memory(bytes) {
        Ok(img) => Ok(img),
        Err(e) => {
            if bytes.starts_with(b"DDS ") {
                decode_uncompressed_dds(bytes).map_err(|fe| format!("{e} ({fe})"))
            } else if let Ok(img) =
                image::load_from_memory_with_format(bytes, image::ImageFormat::Tga)
            {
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
#[tauri::command]
pub(crate) async fn convert_image_to_png_data_url(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || convert_image_to_png_data_url_inner(path))
        .await
        .map_err(|e| format!("image task panicked: {e}"))?
}

pub(crate) fn convert_image_to_png_data_url_inner(path: String) -> Result<String, String> {
    let meta =
        std::fs::metadata(&path).map_err(|e| format!("dosya okunamadı ({path}): {e}"))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("görsel 25 MB üzerinde — önizleme için çok büyük".to_string());
    }
    let bytes = read_file_bounded(&path, MAX_IMAGE_BYTES)?;
    let img = decode_image_bytes(&bytes)?;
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


/// Write an edited PNG data URL to disk: as PNG, or encoded to DDS (BC1/DXT1
/// with a full mip chain, classic D3D header like the game's own textures).
#[tauri::command]
pub(crate) async fn write_image_file(path: String, png_data_url: String, format: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || write_image_file_inner(path, png_data_url, format))
        .await
        .map_err(|e| format!("image task panicked: {e}"))?
}

pub(crate) fn write_image_file_inner(path: String, png_data_url: String, format: String) -> Result<(), String> {
    let bytes = png_bytes_from_data_url(&png_data_url)?;
    let out: Vec<u8> = match format.trim().to_ascii_lowercase().as_str() {
        "png" => bytes,
        "dds" => {
            let img = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
                .or_else(|_| image::load_from_memory(&bytes))
                .map_err(|e| format!("PNG çözülemedi: {e}"))?;
            encode_dds_bc1(&img.to_rgba8())
        }
        other => {
            return Err(format!(
                "desteklenmeyen çıktı biçimi: .{other} (\"png\" | \"dds\")"
            ))
        }
    };
    write_bytes_with_parents(&path, &out)
}

// --- DDS (BC1/DXT1) encoding -------------------------------------------------
//
// Hand-rolled on purpose: the `image_dds` crate's encoder pulls
// `intel_tex_2`, whose build links a native static lib that does not exist
// for the x86_64-pc-windows-gnullvm target (`cargo build` fails there even
// though `cargo check` passes). The header layout below mirrors the game's
// own textures exactly (verified against Steam Warband sample .dds files):
// flags 0x81007 (no mips) / 0xA1007 (mip chain), caps 0x1000 / 0x401008,
// dwMipMapCount 0 or the full level count down to 1x1.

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

/// Minimal mask-based decoder for uncompressed DDS (16/24/32 bpp). Only used
/// when the `image` crate rejects the file but it still has DDS magic.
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

