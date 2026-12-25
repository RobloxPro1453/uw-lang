//! Minimal DDS texture decoder used by `game_art.rs` to decode Warband's
//! genuine Steam textures in memory at runtime.

use std::io::Cursor;

use image::RgbaImage;

const MAX_DDS_DIM: u32 = 8192;
const MAX_DDS_RGBA_BYTES: u64 = 128 * 1024 * 1024;

fn le_u32(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn validate_dds_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("DDS image has zero width or height".to_string());
    }
    if width > MAX_DDS_DIM || height > MAX_DDS_DIM {
        return Err(format!(
            "DDS image {width}x{height} exceeds the {MAX_DDS_DIM}px dimension limit"
        ));
    }
    let pixels = (width as u64).saturating_mul(height as u64);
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

#[cfg(test)]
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
            let mut padded = payload.to_string();
            while padded.len() % 4 != 0 {
                padded.push('=');
            }
            base64::engine::general_purpose::STANDARD.decode(&padded)
        })
        .map_err(|e| format!("base64 çözülemedi: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_or_oversized_dds() {
        assert!(decode_dds_bytes(b"not a dds", 0).is_err());
        let mut huge = vec![0u8; 128];
        huge[0..4].copy_from_slice(b"DDS ");
        huge[4..8].copy_from_slice(&124u32.to_le_bytes());
        huge[12..16].copy_from_slice(&20_000u32.to_le_bytes());
        huge[16..20].copy_from_slice(&20_000u32.to_le_bytes());
        assert!(decode_dds_bytes(&huge, 0).is_err());
    }

    #[test]
    fn decodes_minimal_uncompressed_rgba_dds() {
        let mut dds = Vec::new();
        dds.extend_from_slice(b"DDS ");
        let w32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
        w32(&mut dds, 124);
        w32(&mut dds, 0x100F); // CAPS|HEIGHT|WIDTH|PITCH|PIXELFORMAT
        w32(&mut dds, 2); // height
        w32(&mut dds, 2); // width
        w32(&mut dds, 8); // pitch
        w32(&mut dds, 0);
        w32(&mut dds, 0);
        dds.extend_from_slice(&[0u8; 44]);
        w32(&mut dds, 32);
        w32(&mut dds, 0x41); // RGB | ALPHAPIXELS
        dds.extend_from_slice(b"\0\0\0\0");
        w32(&mut dds, 32);
        w32(&mut dds, 0x00FF_0000);
        w32(&mut dds, 0x0000_FF00);
        w32(&mut dds, 0x0000_00FF);
        w32(&mut dds, 0xFF00_0000);
        w32(&mut dds, 0x1000);
        dds.extend_from_slice(&[0u8; 16]);
        // BGRA pixels: red, green, blue, semi-white
        dds.extend_from_slice(&[0, 0, 255, 255]);
        dds.extend_from_slice(&[0, 255, 0, 255]);
        dds.extend_from_slice(&[255, 0, 0, 255]);
        dds.extend_from_slice(&[255, 255, 255, 128]);

        let img = decode_dds_bytes(&dds, 0).expect("decode uncompressed DDS");
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(img.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(1, 1).0, [255, 255, 255, 128]);
    }

    #[test]
    fn data_url_prefix_and_raw_base64() {
        assert_eq!(
            png_bytes_from_data_url("data:image/png;base64,aGVsbG8=").unwrap(),
            b"hello"
        );
        assert_eq!(png_bytes_from_data_url("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(png_bytes_from_data_url("aGVsbG8").unwrap(), b"hello");
        assert!(png_bytes_from_data_url("!!!").is_err());
    }
}
