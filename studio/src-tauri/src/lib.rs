//! UW Studio Tauri backend.
//!
//! Implements exactly the command contract in `studio/src/api.ts` on top of
//! the headless `uw_studio` core library (model/loaders). Long `uw` jobs
//! stream their output lines as `uw-log` events (payload: one line, string).

mod commands;
mod dto;
mod game_art;
mod tool_hub;
mod image_dds;
mod lsp_bridge;
mod platform;
mod project_scan;
mod state;
mod workspace_tools;

use commands::*;
#[allow(unused_imports)]
use dto::*;
use game_art::*;
use tool_hub::*;
use image_dds::*;
use lsp_bridge::*;
use workspace_tools::*;
#[allow(unused_imports)]
use platform::*;
use state::*;

// Bare re-exports for the test module at the bottom (it `use super::*`s and
// was written against the old single-file import block).
#[allow(unused_imports)]
use image::{ImageFormat, RgbaImage};
#[allow(unused_imports)]
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// App entry point
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .manage(lsp_bridge::LspState::default())
        .invoke_handler(tauri::generate_handler![
            game_art_status,
            tools_list,
            tool_install,
            tool_install_from_download,
            tool_launch,
            game_art,
            lsp_start,
            lsp_send,
            lsp_stop,
            load_mod,
            list_files,
            read_text_file,
            write_text_file,
            create_dir,
            delete_entry,
            rename_entry,
            ensure_file_import,
            remove_file_import,
            reveal_in_explorer,
            ecosystem_status,
            install_ecosystem_to_path,
            check_ecosystem_update,
            apply_ecosystem_update,
            run_check,
            run_job,
            initial_folder,
            launch_exe,
            read_log_tail,
            explain_word_json,
            watch_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running UW Studio");
}


#[cfg(test)]
mod tests {
    use super::*;

    fn u32le(bytes: &[u8], off: usize) -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    }

    #[test]
    fn dds_bc1_header_8x8() {
        let mut img = RgbaImage::new(8, 8);
        for y in 0..8u32 {
            for x in 0..8u32 {
                img.put_pixel(x, y, image::Rgba([(x * 36) as u8, (y * 36) as u8, 128, 255]));
            }
        }
        let dds = encode_dds_bc1(&img);
        // 128-byte header + levels 8x8 (32) + 4x4 (8) + 2x2 (8) + 1x1 (8)
        assert_eq!(dds.len(), 128 + 32 + 8 + 8 + 8);
        assert_eq!(&dds[0..4], b"DDS ");
        assert_eq!(u32le(&dds, 4), 124, "dwSize");
        assert_eq!(u32le(&dds, 8), 0x000A_1007, "dwFlags (mips)");
        assert_eq!(u32le(&dds, 12), 8, "dwHeight");
        assert_eq!(u32le(&dds, 16), 8, "dwWidth");
        assert_eq!(u32le(&dds, 20), 32, "dwPitchOrLinearSize (top level)");
        assert_eq!(u32le(&dds, 24), 0, "dwDepth");
        assert_eq!(u32le(&dds, 28), 4, "dwMipMapCount");
        assert!(dds[32..76].iter().all(|&b| b == 0), "reserved1 zero");
        assert_eq!(u32le(&dds, 76), 32, "pf dwSize");
        assert_eq!(u32le(&dds, 80), 0x4, "pf flags FOURCC");
        assert_eq!(&dds[84..88], b"DXT1");
        assert_eq!(u32le(&dds, 88), 0, "pf bitcount");
        assert!(dds[92..108].iter().all(|&b| b == 0), "pf masks zero");
        assert_eq!(u32le(&dds, 108), 0x0040_1008, "dwCaps TEXTURE|COMPLEX|MIPMAP");
        assert!(dds[112..128].iter().all(|&b| b == 0), "caps2..reserved zero");
    }

    #[test]
    fn dds_bc1_1x1_single_level() {
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([200, 40, 90, 255]));
        let dds = encode_dds_bc1(&img);
        assert_eq!(dds.len(), 128 + 8);
        assert_eq!(u32le(&dds, 8), 0x0008_1007, "dwFlags (no mips)");
        assert_eq!(u32le(&dds, 28), 0, "dwMipMapCount 0 without chain");
        assert_eq!(u32le(&dds, 108), 0x0000_1000, "dwCaps TEXTURE only");
    }

    #[test]
    fn dds_bc1_roundtrip_solid_color() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        let dds = encode_dds_bc1(&img);
        let decoded = image::load_from_memory_with_format(&dds, ImageFormat::Dds)
            .expect("image crate must decode our classic DXT1")
            .to_rgba8();
        for p in decoded.pixels() {
            assert!(p[0] > 240 && p[1] < 16 && p[2] < 16 && p[3] == 255, "got {p:?}");
        }
    }

    #[test]
    fn dds_bc1_transparent_block_uses_1bit_alpha() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 0]));
        let dds = encode_dds_bc1(&img);
        let c0 = u16::from_le_bytes([dds[128], dds[129]]);
        let c1 = u16::from_le_bytes([dds[130], dds[131]]);
        assert!(c0 <= c1, "1-bit alpha mode needs c0 <= c1 (c0={c0:#06x} c1={c1:#06x})");
        let indices = u32le(&dds, 132);
        assert_eq!(indices, u32::MAX, "every pixel index 3 (transparent)");
    }

    #[test]
    fn dds_uncompressed_32bpp_decode() {
        // Build a tiny 2x2 uncompressed DDS (standard BGRA byte order in
        // memory: masks R=0x00FF0000 G=0x0000FF00 B=0x000000FF A=0xFF000000).
        let mut dds = Vec::new();
        dds.extend_from_slice(b"DDS ");
        let w32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
        w32(&mut dds, 124);
        w32(&mut dds, 0x100F); // CAPS|HEIGHT|WIDTH|PITCH|PIXELFORMAT
        w32(&mut dds, 2); // height
        w32(&mut dds, 2); // width
        w32(&mut dds, 8); // pitch
        w32(&mut dds, 0); // depth
        w32(&mut dds, 0); // mipmaps
        dds.extend_from_slice(&[0u8; 44]);
        w32(&mut dds, 32);
        w32(&mut dds, 0x41); // RGB | ALPHAPIXELS
        dds.extend_from_slice(b"\0\0\0\0"); // no FOURCC
        w32(&mut dds, 32);
        w32(&mut dds, 0x00FF_0000);
        w32(&mut dds, 0x0000_FF00);
        w32(&mut dds, 0x0000_00FF);
        w32(&mut dds, 0xFF00_0000);
        w32(&mut dds, 0x1000); // caps
        dds.extend_from_slice(&[0u8; 16]);
        assert_eq!(dds.len(), 128);
        // pixels (BGRA bytes): red, green / blue, semi-transparent white
        dds.extend_from_slice(&[0, 0, 255, 255]);
        dds.extend_from_slice(&[0, 255, 0, 255]);
        dds.extend_from_slice(&[255, 0, 0, 255]);
        dds.extend_from_slice(&[255, 255, 255, 128]);

        let img = decode_uncompressed_dds(&dds)
            .expect("uncompressed decode")
            .to_rgba8();
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(img.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(1, 1).0, [255, 255, 255, 128]);
    }

    #[test]
    fn data_url_prefix_and_raw_base64() {
        // "hello" in base64, with prefix, raw, and unpadded.
        assert_eq!(png_bytes_from_data_url("data:image/png;base64,aGVsbG8=").unwrap(), b"hello");
        assert_eq!(png_bytes_from_data_url("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(png_bytes_from_data_url("aGVsbG8").unwrap(), b"hello");
        assert!(png_bytes_from_data_url("!!!").is_err());
    }
}
