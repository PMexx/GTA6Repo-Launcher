pub mod api;
pub mod commands;
pub mod coop;
pub mod deeplink;
pub mod diagnostics_gallery;
pub mod discord_rpc;
pub mod forks;
pub mod mods;
pub mod paths;
pub mod pe_inspect;
pub mod runtimes;
pub mod saves_keys;
pub mod servers;
pub mod telemetry;

use std::sync::Arc;
use tauri::{Emitter, Manager};

use commands::AppState;
use deeplink::{parse_gta6repo_uri, register_url_protocol_hkcu};
use paths::AppPaths;

pub fn run() {
    let paths = AppPaths::resolve_default().expect("Failed resolving GTA6RepoLauncher AppData paths");

    if let Ok(exe) = std::env::current_exe() {
        let mut old_os = exe.as_os_str().to_os_string();
        old_os.push(".old");
        let _ = std::fs::remove_file(std::path::PathBuf::from(old_os));
        let _ = register_url_protocol_hkcu(&exe);
    }

    let initial_deep_link = std::env::args()
        .skip(1)
        .find_map(|arg| parse_gta6repo_uri(&arg).ok());

    let app_state = Arc::new(AppState::new(paths, initial_deep_link));
    let heartbeat_state = app_state.clone();
    let discord_state = app_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
            for arg in argv.iter().skip(1) {
                if let Ok(action) = parse_gta6repo_uri(arg) {
                    let _ = app.emit("deep-link-action", action);
                    break;
                }
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .setup(move |_app| {
            telemetry::spawn_heartbeat_loop(heartbeat_state.clone());
            discord_rpc::spawn_discord_rpc_worker(discord_state.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::consume_pending_deep_link,
            commands::save_launcher_config,
            commands::check_launcher_update,
            commands::apply_launcher_update,
            commands::list_fork_catalog,
            commands::download_fork,
            commands::link_local_fork,
            commands::remove_fork,
            commands::import_fork_archive,
            commands::run_victory_runtime_helper,
            commands::fix_gpu_preference,
            commands::launch_game,
            commands::stop_game,
            commands::fetch_mod_categories,
            commands::fetch_mods_catalog,
            commands::fetch_mod_detail,
            commands::install_repo_mod,
            commands::preview_local_mod_archive,
            commands::install_local_mod_zip,
            commands::get_installed_mods_and_conflicts,
            commands::toggle_installed_mod,
            commands::reorder_installed_mod,
            commands::remove_installed_mod,
            commands::read_mod_config_file,
            commands::save_mod_config_file,
            commands::clean_uninstall_staging_and_protocol,
            commands::list_saves_and_backups,
            commands::create_save_backup,
            commands::restore_saves,
            commands::sync_saves,
            commands::export_saves_archive,
            commands::get_keybindings,
            commands::save_keybindings,
            commands::reset_keybindings_gtav,
            commands::get_recent_logs,
            commands::get_mod_runtime_logs,
            commands::get_playtime_stats,
            commands::get_account_status,
            commands::exchange_account_code,
            commands::disconnect_account,
            commands::fetch_favorite_mods,
            commands::toggle_repo_mod_like,
            commands::toggle_repo_mod_watch,
            commands::rate_repo_mod,
            commands::fetch_collections_catalog,
            commands::fetch_collection_detail,
            commands::get_mod_profiles,
            commands::save_mod_profile,
            commands::apply_mod_profile,
            commands::delete_mod_profile,
            commands::get_shader_cache_info,
            commands::clear_shader_cache,
            commands::get_last_crash_diagnosis,
            commands::dismiss_crash_diagnosis,
            commands::get_launcher_directories,
            commands::run_preflight_check,
            commands::open_folder_in_explorer,
            commands::list_screenshots,
            commands::capture_screenshot_now,
            commands::read_screenshot_data_url,
            commands::delete_screenshot,
            commands::get_discord_rpc_status,
            commands::fetch_account_notifications,
            commands::mark_account_notifications_read,
            commands::submit_mod_bug_report,
            commands::export_full_setup_backup,
            commands::import_full_setup_backup,
            commands::get_fork_recommendation,
            commands::get_runtimes_status,
            commands::install_verified_runtimes,
            commands::import_runtime_dll,
            commands::apply_pc_setup_fix,
            commands::get_mod_setting_conflicts,
            commands::resolve_mod_setting_conflicts,
            commands::prewarm_fork_shaders,
            commands::cancel_active_download,
            commands::cancel_prewarm_shaders,
            commands::get_crash_history,
            commands::clear_crash_history_entries,
            commands::get_downloads_cache_info,
            commands::clear_downloads_cache,
            commands::list_fork_config_files,
            commands::read_fork_config_file,
            commands::save_fork_config_file,
            commands::add_defender_exclusions,
            coop::get_coop_local_manifest,
            coop::coop_get_status,
            coop::coop_list_lobbies,
            coop::coop_create_lobby,
            coop::coop_join_lobby,
            coop::coop_heartbeat_lobby,
            coop::coop_leave_lobby,
            coop::coop_set_in_game_code,
            coop::coop_sync_to_lobby,
            coop::coop_ping_relay,
            servers::list_game_servers,
            servers::join_game_server,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GTA6Repo Launcher");
}
