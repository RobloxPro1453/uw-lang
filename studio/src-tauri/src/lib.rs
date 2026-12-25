//! UW Studio Tauri backend.
//!
//! Implements the IPC contract in `studio/src/api.ts` on top of the `uw` CLI,
//! `uw_studio` core library, managed background job runner, external Warband
//! tool hub/bridge, and safe `.txt`/`.brf`/`.sco` back-sync engine.

mod commands;
mod crash_bundle;
mod dto;
mod game_art;
mod image_dds;
mod job_manager;
mod lsp_bridge;
mod platform;
mod project_scan;
mod release_pack;
mod state;
mod tool_bridge;
mod tool_hub;
mod tool_sync;
mod uw_cli_bridge;
mod workspace_tools;

use std::sync::Arc;

use commands::*;
use crash_bundle::*;
use game_art::*;
use job_manager::*;
use lsp_bridge::*;
use release_pack::*;
use state::*;
use tool_bridge::*;
use tool_hub::*;
use tool_sync::*;
use uw_cli_bridge::*;
use workspace_tools::*;

// ---------------------------------------------------------------------------
// App entry point
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .manage(Arc::new(JobRegistry::default()))
        .manage(Arc::new(ToolSessionRegistry::default()))
        .manage(lsp_bridge::LspState::default())
        .invoke_handler(tauri::generate_handler![
            game_art_status,
            tools_list,
            tool_install,
            tool_install_from_download,
            tool_install_archive,
            tool_attach_exe,
            tool_uninstall,
            tool_launch,
            tool_launch_session,
            tool_sessions_list,
            tool_session_dismiss,
            edit_mode_status,
            launch_edit_mode,
            wse2_backup_status,
            wse2_backup_game,
            wse2_restore_game,
            diff_tool_changes,
            apply_tool_changes,
            sync_brf_assets,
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
            start_job,
            cancel_job,
            list_jobs,
            clear_finished_jobs,
            initial_folder,
            launch_exe,
            read_log_tail,
            explain_word_json,
            watch_snapshot,
            create_pascal_mod,
            list_pieces,
            add_piece,
            run_preview,
            run_cli_capture,
            run_play_script,
            detect_project_meta,
            list_changed_files,
            format_uw_text,
            fix_project_imports,
            find_in_project,
            rename_record,
            analyze_rgl_log,
            export_diagnostic_bundle,
            release_preflight,
            export_release_zip
        ])
        .run(tauri::generate_context!())
        .expect("error while running UW Studio");
}
