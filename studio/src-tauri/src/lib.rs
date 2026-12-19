//! UW Studio Tauri backend.
//!
//! Implements exactly the command contract in `studio/src/api.ts` on top of
//! the headless `uw_studio` core library (model/loaders). Long `uw` jobs
//! stream their output lines as `uw-log` events (payload: one line, string).

mod asset_write;
mod brf;
mod character_preview;
mod commands;
mod dto;
mod game_art;
mod tool_hub;
mod image_dds;
mod lsp_bridge;
mod map_terrain;
mod map_zones;
mod sim;
mod platform;
mod project_scan;
mod sco;
mod screen;
mod state;
mod story;
mod table_records;
mod table_schemas;
mod tweak;
mod workspace_tools;

use asset_write::*;
use brf::*;
use character_preview::*;
use commands::*;
#[allow(unused_imports)]
use dto::*;
use game_art::*;
use tool_hub::*;
use image_dds::*;
use lsp_bridge::*;
use map_terrain::*;
use map_zones::*;
use sco::*;
use screen::*;
use workspace_tools::*;
#[allow(unused_imports)]
use sim::{sim_project, sim_run};
use story::*;
use tweak::*;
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
            read_image_data_url,
            convert_image_to_png_data_url,
            write_image_file,
            launch_exe,
            read_log_tail,
            run_capture_prog,
            atlas_words_json,
            atlas_table_entries,
            explain_word_json,
            workspace_symbols,
            view_native_record,
            scaffold_native_override,
            coverage_json,
            references_search,
            watch_snapshot,
            package_zip,
            table_project_records,
            table_save_record_fields,
            table_base_record,
            table_atlas_records,
            table_apply_changes,
            table_backups,
            graph_flow_json,
            story_project_index,
            story_native_dialogs,
            story_native_menus,
            story_apply,
            story_backups,
            story_restore_backup,
            project_records,
            save_record_text,
            talk_line_save,
            sim_project,
            sim_run,
            native_parties,
            read_map_terrain,
            read_map_terrain_mesh,
            map_zones_load,
            map_zones_save,
            map_zones_export_uw,
            map_sync_main_imports,
            map_upsert_party_uw,
            map_delete_party_uw,
            map_scaffold_location_asset,
            photocraft_path,
            photocraft_ensure,
            parse_brf_summary,
            parse_brf_mesh,
            parse_brf_mesh_view,
            parse_brf_animation,
            parse_brf_bodies,
            character_preview_scan,
            character_preview_skeleton,
            parse_brf_shaders,
            asset_brf_open,
            asset_brf_validate,
            asset_brf_save,
            asset_brf_create,
            asset_brf_copy_file,
            asset_texture_save,
            asset_file_fingerprint,
            asset_backups_list,
            asset_backups_restore,
            scene_index,
            scene_open,
            scene_preview,
            scene_close,
            scene_edit_mode_probe,
            scene_apply,
            scene_undo,
            scene_redo,
            scene_validate,
            scene_save,
            scene_backup_list,
            scene_restore_backup,
            scene_import,
            scene_edit_mode_adopt,
            terrain_code_decode,
            terrain_code_encode,
            scene_ai_obj_export,
            scene_ai_obj_import,
            scene_heightmap_export,
            scene_heightmap_import,
            scene_prefab_export,
            scene_prefab_apply,
            map_backups_list,
            map_backups_restore,
            map_doc_open,
            map_doc_close,
            map_doc_brush_begin,
            map_doc_brush_step,
            map_doc_brush_end,
            map_doc_paint,
            map_doc_fill,
            map_doc_undo,
            map_doc_redo,
            map_doc_clear_redo,
            map_doc_preflight,
            map_doc_save,
            map_doc_reload,
            map_doc_copy_borrowed,
            map_doc_reopen,
            map_gen_preview,
            map_gen_commit,
            map_gen_cancel,
            map_gen_recipe_load,
            screen_project_screens,
            screen_apply_position,
            screen_backups,
            screen_restore_backup,
            tweak_load,
            tweak_preview,
            tweak_apply,
            tweak_backups,
            tweak_restore_backup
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

        let tables = project_records_inner(root.to_string_lossy().into_owned())
            .expect("project records parse")
            .tables;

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
        assert!(project_records_inner(
            std::env::temp_dir()
                .join("uw_studio_no_such_folder_xyz")
                .to_string_lossy()
                .into_owned()
        )
        .is_err());
    }

    #[test]
    fn project_records_reports_unreadable_files_instead_of_swallowing_them() {
        let root = fresh_project_dir("skipped");
        write_file(
            &root.join("main.uw"),
            "troop knight_1 {\n  name \"Ser\"\n}\n",
        );
        // Invalid UTF-8: read_to_string fails — must surface as a warning +
        // skipped count, not vanish silently.
        let bad = root.join("broken.uw");
        std::fs::write(&bad, [0xFFu8, 0xFE, 0x41, 0x42]).expect("write bad utf8");
        let out = project_records_inner(root.to_string_lossy().into_owned())
            .expect("project records parse");
        assert_eq!(out.tables["troops"].len(), 1);
        assert_eq!(out.skipped_files, 1, "warnings: {:?}", out.warnings);
        assert!(
            out.warnings.iter().any(|w| w.contains("broken.uw")),
            "warning must name the skipped file: {:?}",
            out.warnings
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn brf_texture_resolution_order() {
        let root = std::env::temp_dir().join(format!(
            "uw_studio_brf_texres_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let resource_dir = root.join("Resource");
        let sibling_textures = root.join("Textures");
        let inner_textures = resource_dir.join("Textures");
        for d in [&sibling_textures, &inner_textures] {
            std::fs::create_dir_all(d).expect("create textures dir");
        }
        let brf_path = resource_dir.join("fixture.brf");
        let first = sibling_textures.join("uw_test_diffuse.dds");
        let second = inner_textures.join("uw_test_diffuse.dds");
        let third = resource_dir.join("uw_test_diffuse.dds");
        for p in [&first, &second, &third] {
            std::fs::write(p, b"DDS ").expect("write tex");
        }
        // 1) <dir>/../Textures wins over the other two.
        let got = resolve_brf_texture_path(&brf_path, "uw_test_diffuse").expect("resolves");
        assert!(got.to_string_lossy().contains(".."), "got {got:?}");
        assert!(got.ends_with("uw_test_diffuse.dds"), "got {got:?}");
        std::fs::remove_file(&first).unwrap();
        // 2) <dir>/Textures next.
        let got = resolve_brf_texture_path(&brf_path, "uw_test_diffuse").expect("resolves");
        assert_eq!(got, second);
        std::fs::remove_file(&second).unwrap();
        // 3) <dir> itself; a name already carrying .dds works too.
        let got = resolve_brf_texture_path(&brf_path, "uw_test_diffuse.dds").expect("resolves");
        assert_eq!(got, third);
        std::fs::remove_file(&third).unwrap();
        assert!(resolve_brf_texture_path(&brf_path, "uw_test_diffuse").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn brf_commands_end_to_end_on_own_fixture() {
        use base64::Engine as _;
        // Smallest own-written Warband BRF: rfver + texture + material +
        // one-triangle mesh + end. Layout per docs/bilgi/brf-formati.md.
        let mut b: Vec<u8> = Vec::new();
        let tag = |b: &mut Vec<u8>, s: &str| {
            b.extend_from_slice(&(s.len() as u32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        };
        let u32w = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
        let f32w = |b: &mut Vec<u8>, v: f32| b.extend_from_slice(&v.to_le_bytes());
        tag(&mut b, "rfver");
        u32w(&mut b, 1);
        tag(&mut b, "texture");
        u32w(&mut b, 1);
        tag(&mut b, "uw_test_diffuse");
        u32w(&mut b, 0);
        tag(&mut b, "material");
        u32w(&mut b, 1);
        tag(&mut b, "uw_test_mat");
        u32w(&mut b, 0);
        tag(&mut b, "uw_test_shader");
        tag(&mut b, "uw_test_diffuse");
        tag(&mut b, "");
        tag(&mut b, "");
        tag(&mut b, "");
        tag(&mut b, "");
        f32w(&mut b, 1.0);
        f32w(&mut b, 0.0);
        f32w(&mut b, 0.0);
        f32w(&mut b, 0.0);
        tag(&mut b, "mesh");
        u32w(&mut b, 1);
        tag(&mut b, "uw_test_tri");
        u32w(&mut b, 0x2_0000); // standard base 0 + Warband layout bit
        tag(&mut b, "uw_test_mat");
        u32w(&mut b, 3);
        for p in [[0.0f32, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 3.0, 0.0]] {
            for c in p {
                f32w(&mut b, c);
            }
        }
        u32w(&mut b, 0); // bone groups
        u32w(&mut b, 0); // extra frames
        u32w(&mut b, 3); // vertices
        let u32s = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
        for (i, uv) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)].iter().enumerate() {
            u32s(&mut b, i as u32); // pos_idx
            u32s(
                &mut b,
                if i == 0 {
                    0xFFFF_80FF
                } else {
                    0xFFFF_FFFF
                },
            ); // color (v0 non-white)
            for c in [0.0f32, 0.0, 1.0] {
                f32w(&mut b, c);
            }
            f32w(&mut b, uv.0);
            f32w(&mut b, uv.1);
        }
        b.extend_from_slice(&1i32.to_le_bytes());
        for i in [0i32, 1, 2] {
            b.extend_from_slice(&i.to_le_bytes());
        }
        tag(&mut b, "end");

        let root = std::env::temp_dir().join(format!(
            "uw_studio_brf_cmd_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let resource_dir = root.join("Resource");
        let textures_dir = root.join("Textures");
        std::fs::create_dir_all(&resource_dir).unwrap();
        std::fs::create_dir_all(&textures_dir).unwrap();
        std::fs::write(textures_dir.join("uw_test_diffuse.dds"), b"DDS ").unwrap();
        let brf_path = resource_dir.join("fixture.brf");
        std::fs::write(&brf_path, &b).unwrap();
        let path = brf_path.to_string_lossy().into_owned();

        let summary = parse_brf_summary_inner(path.clone(), None).expect("summary");
        assert!(summary.warband);
        assert_eq!(summary.rfver, Some(1));
        assert_eq!(summary.textures, ["uw_test_diffuse"]);
        assert_eq!(summary.meshes.len(), 1);
        assert_eq!(summary.meshes[0].name, "uw_test_tri");
        assert_eq!(summary.meshes[0].vertex_count, 3);
        assert_eq!(summary.meshes[0].triangle_count, 1);
        assert_eq!(
            summary.meshes[0].bbox.as_ref().map(|x| x.max),
            Some([2.0, 3.0, 0.0])
        );
        assert_eq!(summary.materials[0].diffuse_a, "uw_test_diffuse");
        assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);

        let decode_f32s = |s: &str| -> Vec<f32> {
            let raw = base64::engine::general_purpose::STANDARD
                .decode(s)
                .expect("base64");
            raw.chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        };
        let detail =
            parse_brf_mesh_inner(path.clone(), "uw_test_tri".to_string(), None).expect("detail");
        assert_eq!(
            decode_f32s(&detail.positions),
            [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0, 0.0]
        );
        assert_eq!(decode_f32s(&detail.uvs), [0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
        let idx_raw = base64::engine::general_purpose::STANDARD
            .decode(&detail.indices)
            .unwrap();
        let indices: Vec<u32> = idx_raw
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(indices, [0, 1, 2]);
        assert!(detail.colors.is_some(), "v0 is non-white");
        assert!(detail.tangents.is_none() && detail.tangent_handedness.is_none());
        assert_eq!(detail.texture_name.as_deref(), Some("uw_test_diffuse"));
        let tex_path = detail.texture_path.expect("texture resolves");
        assert!(
            tex_path.replace('\\', "/").ends_with("Textures/uw_test_diffuse.dds"),
            "got {tex_path}"
        );
        assert!(detail.warnings.is_empty(), "{:?}", detail.warnings);

        let err = match parse_brf_mesh_inner(path.clone(), "yok".to_string(), None) {
            Ok(_) => panic!("unknown mesh must fail"),
            Err(e) => e,
        };
        assert!(err.contains("uw_test_tri"), "error lists meshes: {err}");

        let _ = std::fs::remove_dir_all(&root);
    }
}
