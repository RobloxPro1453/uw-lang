//! UW Studio Tauri backend.
//!
//! Implements exactly the command contract in `studio/src/api.ts` on top of
//! the headless `uw_studio` core library (model/loaders). Long `uw` jobs
//! stream their output lines as `uw-log` events (payload: one line, string).

mod commands;
mod dto;
mod platform;
mod state;

use commands::*;
#[allow(unused_imports)]
use dto::*;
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
        .invoke_handler(tauri::generate_handler![
            load_mod,
            get_block_text,
            get_record_text,
            xrefs_for,
            list_records,
            flow_from_mod,
            flow_demo,
            list_files,
            read_text_file,
            write_text_file,
            create_dir,
            run_check,
            run_job,
            locate_uw,
            initial_folder,
            read_image_data_url,
            convert_image_to_png_data_url,
            write_image_file,
            launch_exe,
            read_log_tail,
            run_capture,
            run_capture_prog,
            atlas_words_json,
            project_records,
            save_record_text,
            photocraft_path,
            photocraft_ensure,
            photocraft_embed,
            photocraft_place,
            photocraft_close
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

    #[test]
    fn record_body_tokens_quotes_braces_and_comments() {
        let chunk = r#"troop sample {
  a "hello {world} // not a comment"
  // full comment "ignored" { here
  b 1,2 // trailing comment { ignored
  q "she said \"hi {there}\""
  nested {
    c x
  }
}
"#;
        assert_eq!(
            record_body_tokens(chunk),
            [
                "a",
                "\"hello {world} // not a comment\"",
                "b",
                "1,2",
                "q",
                "\"she said \\\"hi {there}\\\"\"",
                "nested",
                "c",
                "x",
            ]
        );
        // An unterminated string / comment never panics and never loops.
        let _ = record_body_tokens("troop x {\n  s \"open {\n");
        assert!(record_body_tokens("troop x {\n}\n").is_empty());
    }

    #[test]
    fn kind_to_table_mapping_and_naive_plural() {
        assert_eq!(kind_to_table("troop"), "troops");
        assert_eq!(kind_to_table("item"), "items");
        assert_eq!(kind_to_table("faction"), "factions");
        assert_eq!(kind_to_table("string"), "strings");
        assert_eq!(kind_to_table("party"), "parties");
        assert_eq!(kind_to_table("party_template"), "party_templates");
        assert_eq!(kind_to_table("quest"), "quests");
        assert_eq!(kind_to_table("skill"), "skills");
        assert_eq!(kind_to_table("mesh"), "meshes");
        assert_eq!(kind_to_table("music"), "music");
        assert_eq!(kind_to_table("sound"), "sounds");
        assert_eq!(kind_to_table("scene"), "scenes");
        assert_eq!(kind_to_table("action"), "actions");
        assert_eq!(kind_to_table("tableau"), "tableau_materials");
        assert_eq!(kind_to_table("postfx"), "postfx_params");
        // Unknown kinds: lowercased, naive plural.
        assert_eq!(kind_to_table("Town"), "towns");
        assert_eq!(kind_to_table("widget"), "widgets");
        assert_eq!(kind_to_table("glass"), "glass");
    }

    #[test]
    fn normalize_record_headers_only_rewrites_record_shapes() {
        assert_eq!(
            normalize_record_header_line("override faction kingdom_1 {"),
            "faction kingdom_1 {"
        );
        assert_eq!(
            normalize_record_header_line("  troop elite like swadian {"),
            "  troop elite {"
        );
        assert_eq!(
            normalize_record_header_line("item my_sword like iron_shield {"),
            "item my_sword {"
        );
        assert_eq!(
            normalize_record_header_line("new troop recruit {"),
            "troop recruit {"
        );
        // Code shapes and plain headers pass through verbatim.
        assert_eq!(
            normalize_record_header_line("on game.start {"),
            "on game.start {"
        );
        assert_eq!(
            normalize_record_header_line("fn route(step: number) -> item {"),
            "fn route(step: number) -> item {"
        );
        assert_eq!(
            normalize_record_header_line("troop player {"),
            "troop player {"
        );
        // Non-header lines (no trailing brace) are never touched.
        assert_eq!(
            normalize_record_header_line("  name \"x {\""),
            "  name \"x {\""
        );
    }

    #[test]
    fn kit_and_size_guards() {
        assert!(path_is_in_kit(
            r"C:\sahibindenemesi\Module_system 1.171\module_scripts.py"
        ));
        assert!(path_is_in_kit(
            "C:/tools/module_system 1.171/module_troops.py"
        ));
        assert!(path_is_in_kit(r"D:\Module_system 1.171"));
        assert!(!path_is_in_kit(r"C:\proj\module_scripts.py"));
        assert!(!path_is_in_kit(r"C:\proj\Module_system 1.171_notes.txt"));
        assert!(ensure_write_allowed(r"C:\proj\main.uw").is_ok());
        assert!(ensure_write_allowed(r"C:\x\Module_system 1.171\y.uw").is_err());

        assert!(ensure_text_readable("f.uw", MAX_TEXT_BYTES).is_ok());
        let err = ensure_text_readable("f.uw", MAX_TEXT_BYTES + 1).unwrap_err();
        assert!(err.contains("32"), "unexpected error: {err}");
    }

    #[test]
    fn photocraft_candidates_cover_common_installs() {
        let local = PathBuf::from(r"C:\Users\me\AppData\Local");
        let bases = vec![local.join("Programs").join("PhotoCraft")];
        let candidates = photocraft_candidates_from_bases(&bases);
        assert!(candidates.contains(
            &local
                .join("Programs")
                .join("PhotoCraft")
                .join("photocraft.exe")
        ));
        assert!(candidates.contains(
            &local
                .join("Programs")
                .join("PhotoCraft")
                .join("PhotoCraft.exe")
        ));
    }

    fn fresh_project_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_studio_project_records_{}_{}",
            std::process::id(),
            tag
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp project dir");
        dir
    }

    fn write_file(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("temp file has a parent"))
            .expect("create temp parent");
        std::fs::write(path, text).expect("write temp file");
    }

    fn token_strings(row: &RecordRow) -> Vec<String> {
        row.value
            .as_array()
            .expect("record value is a token array")
            .iter()
            .map(|v| v.as_str().expect("token is a string").to_string())
            .collect()
    }

    #[test]
    fn project_records_reads_uw_sources_and_skips_target() {
        let root = fresh_project_dir("ok");
        write_file(
            &root.join("main.uw"),
            "troop knight_1 {\n  name \"Ser {s10} Knight\"\n  level 25 // comment { x\n}\n\noverride faction kingdom_1 {\n  name \"Rebel Kingdom\"\n}\n",
        );
        write_file(
            &root.join("features").join("extra.uw"),
            "item my_sword like iron_shield {\n  price 600\n  name \"Sword\"\n}\n",
        );
        write_file(
            &root.join("target").join("skip.uw"),
            "troop ghost {\n  name \"Nope\"\n}\n",
        );

        let tables = project_records(root.to_string_lossy().into_owned())
            .expect("project records parse");

        let troops = &tables["troops"];
        assert_eq!(troops.len(), 1, "target/ troop must be skipped");
        assert_eq!(troops[0].id, "knight_1");
        assert_eq!(
            token_strings(&troops[0]),
            ["name", "\"Ser {s10} Knight\"", "level", "25"]
        );
        assert_eq!(tables["factions"][0].id, "kingdom_1");
        assert_eq!(
            token_strings(&tables["factions"][0]),
            ["name", "\"Rebel Kingdom\""]
        );
        assert_eq!(tables["items"][0].id, "my_sword");
        assert_eq!(
            token_strings(&tables["items"][0]),
            ["price", "600", "name", "\"Sword\""]
        );
        assert!(!tables.contains_key("target"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_records_rejects_non_folder() {
        assert!(project_records(
            std::env::temp_dir()
                .join("uw_studio_no_such_folder_xyz")
                .to_string_lossy()
                .into_owned()
        )
        .is_err());
    }
}
