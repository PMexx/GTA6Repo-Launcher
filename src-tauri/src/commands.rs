use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::api::{
    AccountSyncState, BugReportSubmitResponse, CollectionDetailResponse, CollectionSummary,
    DEFAULT_API_BASE, Gta6RepoClient, ModCategory, ModDetail, ModLikeToggleResponse, ModListQuery,
    ModListResponse, ModRateResponse, ModWatchToggleResponse, NotificationsListResponse,
    NotificationsReadResponse, validate_ticket_vt_gate,
};
use crate::deeplink::{DeepLinkAction, is_valid_auth_code, parse_gta6repo_uri};
use crate::discord_rpc::DiscordWakeSignal;
use crate::diagnostics_gallery::{
    PreflightReport, ScreenshotEntry, build_preflight_report, capture_screen_to_png,
    delete_screenshot_file, is_f12_pressed_for_pid, list_screenshots_in_dir,
    open_path_in_explorer, read_screenshot_as_data_url,
};
use crate::forks::{
    CrashDiagnosis, CrashHistoryEntry, EMBEDDED_LOADER_WINMM_DLL, ForkCatalogEntry,
    ForkRecommendation, GameRunPhase, GameStatusEvent, InstalledForkRecord, ShaderCacheCleanResult,
    ShaderCacheInfo, analyze_crash_logs, append_crash_history, apply_high_perf_gpu_preference,
    auto_detect_local_forks, build_launch_plan, clean_shader_cache, clear_crash_history,
    decode_exit_code, download_and_install_fork, import_fork_zip, infer_fork_meta_from_zip_path,
    inspect_shader_cache, link_local_fork_folder, load_crash_history, load_fork_recommendation,
    load_installed_forks, remove_installed_fork, resolve_fork_catalog,
};
use crate::runtimes::{
    RuntimesOverview, import_custom_runtime_dll, inspect_runtimes_status,
    install_runtime_components,
};
use crate::mods::{
    InstalledMod, ModInstallMeta, ModSettingConflictAlert, StageConflict, apply_profile_loadout,
    clean_all_staged_files, detect_mod_setting_conflicts, detect_overlay_conflicts,
    install_mod_from_zip, load_installed_mods, prepare_mods_for_launch, reorder_mod,
    set_mod_enabled, uninstall_mod,
};
use crate::paths::{
    AppPaths, LauncherConfig, ModProfile, ModProfilesState, PlaytimeState, StoredAccountAuth,
    read_json_or_default, write_json_atomic,
};
use crate::saves_keys::{
    KeyBindingRow, SaveBackupEntry, SaveLocationInfo, SetupBackupManifest, SetupRestoreSummary,
    apply_pending_mod_configs_for_slug, auto_backup_saves_for_fork_exit, backup_saves,
    default_gtav_pc_bindings_ini, discover_save_locations, export_full_setup_zip, export_saves_zip,
    import_full_setup_zip, list_save_backups, load_playtime_state, parse_bindings_ini,
    record_playtime_delta, restore_save_backup, serialize_bindings_ini, sync_saves_between,
};

const MAX_LOG_RING: usize = 1500;

pub struct AppState {
    pub paths: AppPaths,
    pub config: Mutex<LauncherConfig>,
    pub is_launching: AtomicBool,
    pub user_stopped: AtomicBool,
    pub download_cancel: Arc<AtomicBool>,
    pub prewarm_pid: Mutex<Option<u32>>,
    pub prewarm_cancelled: AtomicBool,
    pub discord_connected: AtomicBool,
    pub discord_wake: DiscordWakeSignal,
    pub game_pid: Mutex<Option<u32>>,
    pub session_started_unix: Mutex<Option<u64>>,
    pub last_crash: Mutex<Option<CrashDiagnosis>>,
    pub game_status: Mutex<GameStatusEvent>,
    pub log_lines: Mutex<VecDeque<String>>,
    pub pending_deep_link: Mutex<Option<DeepLinkAction>>,
}

impl AppState {
    pub fn new(paths: AppPaths, initial_deep_link: Option<DeepLinkAction>) -> Self {
        let mut cfg: LauncherConfig = read_json_or_default(&paths.config_file);
        // Auto-detect C:\Emulatör\game\game_scarlett_master.exe on first run if unset
        if cfg.game_exe_path.is_none() {
            let default_game = PathBuf::from(r"C:\Emulatör\game\game_scarlett_master.exe");
            if default_game.is_file() {
                cfg.game_exe_path = Some(default_game);
                let _ = write_json_atomic(&paths.config_file, &cfg);
            }
        }
        if !paths.bindings_file.is_file() {
            let _ = std::fs::write(&paths.bindings_file, default_gtav_pc_bindings_ini());
        }
        let _ = auto_detect_local_forks(&paths);
        let fork_id = cfg.selected_fork_id.clone();

        Self {
            paths,
            config: Mutex::new(cfg),
            is_launching: AtomicBool::new(false),
            user_stopped: AtomicBool::new(false),
            download_cancel: Arc::new(AtomicBool::new(false)),
            prewarm_pid: Mutex::new(None),
            prewarm_cancelled: AtomicBool::new(false),
            discord_connected: AtomicBool::new(false),
            discord_wake: DiscordWakeSignal::new(),
            game_pid: Mutex::new(None),
            session_started_unix: Mutex::new(None),
            last_crash: Mutex::new(None),
            game_status: Mutex::new(GameStatusEvent {
                phase: GameRunPhase::Idle,
                fork_id,
                pid: None,
                exit_code: None,
                diagnostic: None,
            }),
            log_lines: Mutex::new(VecDeque::with_capacity(MAX_LOG_RING)),
            pending_deep_link: Mutex::new(initial_deep_link),
        }
    }

    pub fn make_client(&self) -> Result<Gta6RepoClient, String> {
        let override_key = self
            .config
            .lock()
            .ok()
            .and_then(|c| c.api_key_override.clone());
        Ok(
            Gta6RepoClient::new(DEFAULT_API_BASE, override_key.as_deref())?
                .with_cancel_flag(self.download_cancel.clone()),
        )
    }

    pub fn read_account_token(&self) -> Result<String, String> {
        let auth: StoredAccountAuth = read_json_or_default(&self.paths.account_auth_file);
        auth.token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| "ACCOUNT_NOT_LINKED".to_string())
    }

    pub fn push_log(&self, app: &AppHandle, line: String) {
        if let Ok(mut q) = self.log_lines.lock() {
            if q.len() >= MAX_LOG_RING {
                q.pop_front();
            }
            q.push_back(line.clone());
        }
        let _ = app.emit("game-log-line", line);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedGpuInfo {
    pub vendor: String,
    pub name: String,
    #[serde(default)]
    pub driver_version: Option<String>,
    #[serde(default)]
    pub vram_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapResponse {
    pub launcher_version: String,
    pub config: LauncherConfig,
    pub installed_mods: Vec<InstalledMod>,
    pub conflicts: Vec<StageConflict>,
    pub game_status: GameStatusEvent,
    pub detected_gpu: Option<DetectedGpuInfo>,
    pub playtime: PlaytimeState,
    pub session_started_unix: Option<u64>,
    pub mod_profiles: ModProfilesState,
    pub discord_connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModsOverview {
    pub mods: Vec<InstalledMod>,
    pub conflicts: Vec<StageConflict>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherUpdateInfo {
    pub latest_version: String,
    pub download_url: String,
    pub sha256: Option<String>,
    pub notes: Option<String>,
    pub update_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavesOverview {
    pub locations: Vec<SaveLocationInfo>,
    pub backups: Vec<SaveBackupEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogsSnapshot {
    pub game_lines: Vec<String>,
    pub loader_log: String,
    pub status: GameStatusEvent,
}

pub fn classify_gpu_adapter(desc: &str, provider: &str) -> Option<(&'static str, u8)> {
    let d = desc.trim().to_ascii_lowercase();
    let p = provider.trim().to_ascii_lowercase();
    if d.is_empty()
        || d.contains("microsoft basic")
        || d.contains("remote display")
        || d.contains("hyper-v")
        || d.contains("vmware")
        || d.contains("virtualbox")
        || d.contains("parsec")
    {
        return None;
    }

    if d.contains("nvidia") || d.contains("geforce") || d.contains("quadro") || p.contains("nvidia") {
        let score = if d.contains("rtx") || d.contains("gtx") { 4 } else { 3 };
        return Some(("nvidia", score));
    }

    if d.contains("amd")
        || d.contains("radeon")
        || p.contains("advanced micro devices")
        || p.contains("ati technologies")
    {
        let is_discrete = d.contains(" rx ")
            || d.ends_with(" rx")
            || d.contains("radeon pro")
            || d.contains("vega ");
        let score = if is_discrete { 4 } else { 2 };
        return Some(("amd", score));
    }

    if d.contains("intel") || d.contains("arc ") || d.contains("iris") || d.contains("uhd") || p.contains("intel") {
        return Some(("intel", 1));
    }

    None
}

pub fn format_display_driver_version(vendor: &str, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if vendor == "nvidia" {
        let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 5 {
            let tail = &digits[digits.len() - 5..];
            return Some(format!("{}.{}", &tail[..3], &tail[3..]));
        }
    }
    Some(trimmed.to_string())
}

#[cfg(windows)]
pub fn detect_primary_gpu() -> Option<DetectedGpuInfo> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let class_key = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}")
        .ok()?;

    let mut best: Option<(u8, DetectedGpuInfo)> = None;
    for sub_name in class_key.enum_keys().flatten() {
        if sub_name.len() != 4 || !sub_name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(sub) = class_key.open_subkey(&sub_name) else {
            continue;
        };
        let desc: String = sub.get_value("DriverDesc").unwrap_or_default();
        let provider: String = sub.get_value("ProviderName").unwrap_or_default();
        if let Some((vendor, score)) = classify_gpu_adapter(&desc, &provider) {
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                let raw_drv: String = sub.get_value("DriverVersion").unwrap_or_default();
                let driver_version = format_display_driver_version(vendor, &raw_drv);
                let vram_bytes = sub
                    .get_value::<u64, _>("HardwareInformation.qwMemorySize")
                    .ok()
                    .or_else(|| {
                        sub.get_raw_value("HardwareInformation.qwMemorySize")
                            .ok()
                            .and_then(|rv| {
                                if rv.bytes.len() >= 8 {
                                    let mut arr = [0u8; 8];
                                    arr.copy_from_slice(&rv.bytes[..8]);
                                    Some(u64::from_le_bytes(arr))
                                } else if rv.bytes.len() == 4 {
                                    let mut arr = [0u8; 4];
                                    arr.copy_from_slice(&rv.bytes[..4]);
                                    Some(u32::from_le_bytes(arr) as u64)
                                } else {
                                    None
                                }
                            })
                    });
                best = Some((
                    score,
                    DetectedGpuInfo {
                        vendor: vendor.to_string(),
                        name: desc.trim().to_string(),
                        driver_version,
                        vram_bytes,
                    },
                ));
            }
        }
    }
    best.map(|(_, info)| info)
}

#[cfg(not(windows))]
pub fn detect_primary_gpu() -> Option<DetectedGpuInfo> {
    None
}

#[tauri::command]
pub fn get_bootstrap_state(state: State<'_, Arc<AppState>>) -> Result<BootstrapResponse, String> {
    let config = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned".to_string())?
        .clone();
    let installed_mods = load_installed_mods(&state.paths);
    let conflicts = detect_overlay_conflicts(&installed_mods);
    let game_status = state
        .game_status
        .lock()
        .map_err(|_| "Status lock poisoned".to_string())?
        .clone();
    let detected_gpu = detect_primary_gpu();
    let playtime = load_playtime_state(&state.paths);
    let session_started_unix = state
        .session_started_unix
        .lock()
        .ok()
        .and_then(|g| *g);
    let mod_profiles: ModProfilesState = read_json_or_default(&state.paths.mod_profiles_file);

    Ok(BootstrapResponse {
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        config,
        installed_mods,
        conflicts,
        game_status,
        detected_gpu,
        playtime,
        session_started_unix,
        mod_profiles,
        discord_connected: state.discord_connected.load(Ordering::SeqCst),
    })
}

#[tauri::command]
pub fn consume_pending_deep_link(state: State<'_, Arc<AppState>>) -> Option<DeepLinkAction> {
    state.pending_deep_link.lock().ok().and_then(|mut g| g.take())
}

#[tauri::command]
pub fn save_launcher_config(
    state: State<'_, Arc<AppState>>,
    new_config: LauncherConfig,
) -> Result<LauncherConfig, String> {
    if let Some(ref exe) = new_config.game_exe_path {
        if !exe.as_os_str().is_empty() && !exe.is_file() {
            return Err(format!(
                "Selected game_scarlett_master.exe was not found at {}",
                exe.display()
            ));
        }
    }
    write_json_atomic(&state.paths.config_file, &new_config)?;
    if let Ok(mut g) = state.config.lock() {
        *g = new_config.clone();
    }
    state.discord_wake.notify();
    Ok(new_config)
}

fn parse_version_segments(v: &str) -> Vec<u64> {
    let core = v
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    core.split('.')
        .map(|seg| seg.trim().parse::<u64>().unwrap_or(0))
        .collect()
}

pub fn is_remote_version_newer(remote: &str, current: &str) -> bool {
    let r = parse_version_segments(remote);
    let c = parse_version_segments(current);
    let max_len = r.len().max(c.len());
    for i in 0..max_len {
        let rv = *r.get(i).unwrap_or(&0);
        let cv = *c.get(i).unwrap_or(&0);
        if rv > cv {
            return true;
        }
        if rv < cv {
            return false;
        }
    }
    false
}

fn compute_file_sha256_hex(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn sibling_old_exe_path(exe: &Path) -> PathBuf {
    let mut os = exe.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

#[tauri::command]
pub async fn check_launcher_update(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<LauncherUpdateInfo>, String> {
    #[derive(Deserialize)]
    struct RemoteVersion {
        latest_version: String,
        download_url: String,
        sha256: Option<String>,
        notes: Option<String>,
    }
    let client = state.make_client()?;
    let Some(rv) = client
        .fetch_optional_json::<RemoteVersion>("https://gta6repo.com/launcher/version.json")
        .await?
    else {
        return Ok(None);
    };
    let cur = env!("CARGO_PKG_VERSION");
    let mut update_available = is_remote_version_newer(&rv.latest_version, cur);
    if update_available {
        if let Some(ref remote_sha) = rv.sha256 {
            let trimmed_sha = remote_sha.trim();
            if trimmed_sha.len() == 64 {
                if let Some(local_sha) = std::env::current_exe()
                    .ok()
                    .and_then(|p| compute_file_sha256_hex(&p))
                {
                    if local_sha.eq_ignore_ascii_case(trimmed_sha) {
                        update_available = false;
                    }
                }
            }
        }
    }
    Ok(Some(LauncherUpdateInfo {
        latest_version: rv.latest_version,
        download_url: rv.download_url,
        sha256: rv.sha256,
        notes: rv.notes,
        update_available,
    }))
}

fn is_allowed_launcher_update_url(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    host == "gta6repo.com"
        || host.ends_with(".gta6repo.com")
        || host == "github.com"
        || host == "objects.githubusercontent.com"
        || host == "codeberg.org"
}

#[tauri::command]
pub async fn apply_launcher_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    download_url: String,
    expected_sha256: Option<String>,
) -> Result<(), String> {
    if !is_allowed_launcher_update_url(&download_url) {
        return Err(
            "Launcher self-update URL must use HTTPS on gta6repo.com, GitHub, or Codeberg."
                .to_string(),
        );
    }

    state.download_cancel.store(false, Ordering::SeqCst);
    let client = state.make_client()?;
    let staged_exe = state.paths.downloads_dir.join("GTA6Repo-Launcher.new.exe");
    let app_clone = app.clone();

    client
        .download_verified_file(
            download_url.trim(),
            &staged_exe,
            expected_sha256.as_deref(),
            "GTA6Repo-Launcher",
            move |prog| {
                let _ = app_clone.emit("download-progress", prog);
            },
        )
        .await?;

    let head = std::fs::read(&staged_exe)
        .map_err(|e| format!("Failed reading downloaded launcher binary: {e}"))?;
    if head.len() < 64 || head[0] != 0x4D || head[1] != 0x5A {
        let _ = std::fs::remove_file(&staged_exe);
        return Err("Downloaded launcher update is not a valid Windows .exe binary.".to_string());
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed resolving current executable path: {e}"))?;
    let old_exe = sibling_old_exe_path(&current_exe);
    let _ = std::fs::remove_file(&old_exe);

    // Native Win32 UTF-16 in-place swap: rename running .exe -> .exe.old, then copy new .exe in place
    // (works across C:\ <-> D:\ drives and with Turkish/Unicode folder names like C:\Emulatör).
    std::fs::rename(&current_exe, &old_exe).map_err(|e| {
        format!(
            "Could not rename running executable ({}) for self-update: {e}",
            current_exe.display()
        )
    })?;

    if let Err(copy_err) = std::fs::copy(&staged_exe, &current_exe) {
        let _ = std::fs::rename(&old_exe, &current_exe);
        return Err(format!(
            "Failed writing updated launcher binary to {}: {copy_err}",
            current_exe.display()
        ));
    }
    let _ = std::fs::remove_file(&staged_exe);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps_cmd = "Wait-Process -Id ([int]$env:G6R_OLD_PID) -Timeout 15 -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300; if ($env:G6R_OLD_EXE) { Remove-Item -LiteralPath $env:G6R_OLD_EXE -Force -ErrorAction SilentlyContinue }; Start-Process -FilePath $env:G6R_NEW_EXE";
        std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                ps_cmd,
            ])
            .env("G6R_OLD_PID", std::process::id().to_string())
            .env("G6R_OLD_EXE", &old_exe)
            .env("G6R_NEW_EXE", &current_exe)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed scheduling launcher restart: {e}"))?;
    }

    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn list_fork_catalog(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ForkCatalogEntry>, String> {
    let client = state.make_client()?;
    let manifest_url = state
        .config
        .lock()
        .map(|c| c.forks_manifest_url.clone())
        .unwrap_or_default();
    Ok(resolve_fork_catalog(&state.paths, &client, &manifest_url).await)
}

#[tauri::command]
pub async fn download_fork(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    fork_id: String,
) -> Result<InstalledForkRecord, String> {
    state.download_cancel.store(false, Ordering::SeqCst);
    let client = state.make_client()?;
    let manifest_url = state
        .config
        .lock()
        .map(|c| c.forks_manifest_url.clone())
        .unwrap_or_default();
    let catalog = resolve_fork_catalog(&state.paths, &client, &manifest_url).await;
    let entry = catalog
        .into_iter()
        .find(|e| e.id == fork_id)
        .ok_or_else(|| format!("Fork '{fork_id}' not found in catalog"))?;

    let app_clone = app.clone();
    download_and_install_fork(&state.paths, &client, &entry, move |prog| {
        let _ = app_clone.emit("download-progress", prog);
    })
    .await
}

#[tauri::command]
pub async fn remove_fork(state: State<'_, Arc<AppState>>, fork_id: String) -> Result<bool, String> {
    let game_running = state.is_launching.load(Ordering::SeqCst)
        || state.game_pid.lock().ok().and_then(|g| *g).is_some();
    if game_running {
        return Err("Close the game before removing an emulator fork.".to_string());
    }
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || remove_installed_fork(&paths, &fork_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn link_local_fork(
    state: State<'_, Arc<AppState>>,
    folder_path: String,
    custom_name: Option<String>,
) -> Result<InstalledForkRecord, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        link_local_fork_folder(&paths, Path::new(&folder_path), custom_name)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn import_fork_archive(
    state: State<'_, Arc<AppState>>,
    zip_path: String,
    fork_id: String,
    fork_name: String,
    version: String,
    gpu_vendor: String,
) -> Result<InstalledForkRecord, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let p = Path::new(&zip_path);
        let (resolved_id, resolved_name, resolved_ver, resolved_gpu) =
            if fork_id.trim().is_empty() || fork_id == "auto" {
                infer_fork_meta_from_zip_path(p)
            } else {
                (fork_id, fork_name, version, gpu_vendor)
            };
        import_fork_zip(
            &paths,
            p,
            &resolved_id,
            &resolved_name,
            &resolved_ver,
            &resolved_gpu,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn run_victory_runtime_helper(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    fork_id: String,
    subcommand: String,
) -> Result<String, String> {
    let allowed = [
        "get-runtimes",
        "get-d3d12",
        "get-dlss",
        "get-fsr",
        "get-mfg",
        "preload",
    ];
    if !allowed.contains(&subcommand.as_str()) {
        return Err(format!("Unsupported helper command: {subcommand}"));
    }
    let forks = load_installed_forks(&state.paths);
    let fork = forks
        .into_iter()
        .find(|f| f.id == fork_id)
        .ok_or_else(|| format!("Fork '{fork_id}' is not installed yet."))?;

    let uses_ps_runtime_scripts = crate::forks::find_fork_script(&fork, "get-runtimes.ps1").is_some()
        || crate::forks::find_fork_script(&fork, "get-d3d12.ps1").is_some()
        || subcommand == "get-runtimes";

    if uses_ps_runtime_scripts && subcommand != "preload" {
        let _ = app.emit(
            "download-progress",
            crate::api::DownloadProgress {
                key: format!("runtimes:{}", fork.id),
                downloaded_bytes: 0,
                total_bytes: None,
                phase: "downloading-runtimes".to_string(),
            },
        );
        let app_for_log = app.clone();
        let state_for_log = state.inner().clone();
        let res = crate::forks::provision_fork_runtimes_if_needed(&state.paths, &fork, move |line| {
            state_for_log.push_log(&app_for_log, line);
        })
        .await;
        let _ = app.emit(
            "download-progress",
            crate::api::DownloadProgress {
                key: format!("runtimes:{}", fork.id),
                downloaded_bytes: 0,
                total_bytes: None,
                phase: "done".to_string(),
            },
        );
        res?;
        return Ok("Verified runtime DLLs installed.".to_string());
    }

    state.push_log(
        &app,
        format!("[Helper] Running {} {subcommand} ...", fork.exe_path.display()),
    );
    let mut cmd = tokio::process::Command::new(&fork.exe_path);
    cmd.arg(&subcommand).current_dir(&fork.root_dir);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed starting {}: {e}", fork.exe_path.display()))?;

    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        state.push_log(&app, format!("[{subcommand}] {line}"));
    }
    if !output.status.success() {
        return Err(format!(
            "Command '{subcommand}' exited with {:?}",
            output.status.code()
        ));
    }
    Ok(text.trim().to_string())
}

#[tauri::command]
pub fn fix_gpu_preference(
    state: State<'_, Arc<AppState>>,
    fork_id: Option<String>,
) -> Result<Vec<String>, String> {
    let forks = load_installed_forks(&state.paths);
    let mut updated = Vec::new();
    for f in forks {
        if fork_id.as_deref().map(|id| id == f.id).unwrap_or(true) {
            apply_high_perf_gpu_preference(&f.exe_path)?;
            updated.push(f.exe_path.to_string_lossy().to_string());
        }
    }
    if updated.is_empty() {
        return Err("No installed emulator fork found to configure GPU preference.".to_string());
    }
    Ok(updated)
}

#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<GameStatusEvent, String> {
    if state.is_launching.swap(true, Ordering::SeqCst) {
        return Err("Game launch is already in progress.".to_string());
    }
    struct LaunchGuard<'a>(&'a AtomicBool);
    impl Drop for LaunchGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let _launch_guard = LaunchGuard(&state.is_launching);

    if state.game_pid.lock().ok().and_then(|g| *g).is_some() {
        return Err("GTA VI is already running.".to_string());
    }

    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let forks = auto_detect_local_forks(&state.paths);
    let fork = forks
        .into_iter()
        .find(|f| f.id == cfg.selected_fork_id)
        .ok_or_else(|| {
            format!(
                "Selected fork '{}' is not installed yet. Click Download Fork first.",
                cfg.selected_fork_id
            )
        })?;

    // Auto-provision GPL-omitted runtime DLLs (Vodka get-runtimes.ps1, Mandy get-d3d12.ps1, Darner get-d3d12)
    // BEFORE building LaunchPlan so newly created dlss/streamline/mfg/fsr/xess folders are wired into LARP_* env vars!
    if crate::forks::fork_needs_runtime_provisioning(&state.paths, &fork) {
        let _ = app.emit(
            "download-progress",
            crate::api::DownloadProgress {
                key: format!("runtimes:{}", fork.id),
                downloaded_bytes: 0,
                total_bytes: None,
                phase: "downloading-runtimes".to_string(),
            },
        );
        let app_for_log = app.clone();
        let state_for_log = state.inner().clone();
        let prov_res =
            crate::forks::provision_fork_runtimes_if_needed(&state.paths, &fork, move |line| {
                state_for_log.push_log(&app_for_log, line);
            })
            .await;
        let _ = app.emit(
            "download-progress",
            crate::api::DownloadProgress {
                key: format!("runtimes:{}", fork.id),
                downloaded_bytes: 0,
                total_bytes: None,
                phase: "done".to_string(),
            },
        );
        prov_res?;
    }

    let plan = build_launch_plan(&state.paths, &cfg, &fork)?;

    // Reset loader log before staging & launching
    let loader_log_path = state.paths.logs_dir.join("gta6repo-loader.log");
    let _ = std::fs::write(&loader_log_path, "");

    let manifest = prepare_mods_for_launch(&state.paths, &plan.bin_dir, EMBEDDED_LOADER_WINMM_DLL)?;

    if let Some((ref vic_settings_path, ref content)) = plan.victory_settings_file {
        if let Some(p) = vic_settings_path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(vic_settings_path, content.as_bytes())
            .map_err(|e| format!("Failed writing {}: {e}", vic_settings_path.display()))?;
        if cfg.settings.keyboard_enabled && state.paths.bindings_file.is_file() {
            if let Some(p) = vic_settings_path.parent() {
                let _ = std::fs::copy(&state.paths.bindings_file, p.join("bindings.ini"));
            }
        }
    }

    let _ = apply_high_perf_gpu_preference(&plan.exe_path);

    if let Ok(mut q) = state.log_lines.lock() {
        q.clear();
    }
    state.push_log(
        &app,
        format!(
            "=== Starting {} ({}) with {} VISE/ASI plugin(s) ===",
            fork.name,
            plan.exe_path.display(),
            manifest.mods.len()
        ),
    );

    state.user_stopped.store(false, Ordering::SeqCst);
    if let Ok(mut lc) = state.last_crash.lock() {
        *lc = None;
    }

    let mut cmd = tokio::process::Command::new(&plan.exe_path);
    cmd.args(&plan.args)
        .current_dir(&plan.working_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &plan.env {
        cmd.env(k, v);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed launching {}: {e}", plan.exe_path.display()))?;
    let pid = child.id();

    let initial_status = GameStatusEvent {
        phase: GameRunPhase::Starting,
        fork_id: fork.id.clone(),
        pid,
        exit_code: None,
        diagnostic: None,
    };
    let started_instant = std::time::Instant::now();
    let started_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut su) = state.session_started_unix.lock() {
        *su = Some(started_unix);
    }
    if cfg.settings.high_cpu_priority {
        if let Some(target_pid) = pid {
            #[cfg(windows)]
            {
                #[link(name = "kernel32")]
                unsafe extern "system" {
                    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> isize;
                    fn SetPriorityClass(hProcess: isize, dwPriorityClass: u32) -> i32;
                    fn CloseHandle(hObject: isize) -> i32;
                }
                const PROCESS_SET_INFORMATION: u32 = 0x0200;
                const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;
                let h = unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, target_pid) };
                if h != 0 {
                    let ok = unsafe { SetPriorityClass(h, HIGH_PRIORITY_CLASS) };
                    unsafe {
                        let _ = CloseHandle(h);
                    }
                    if ok != 0 {
                        state.push_log(
                            &app,
                            format!("[Launcher] High CPU Priority applied to PID {target_pid}."),
                        );
                    }
                }
            }
        }
    }
    if let Ok(mut gp) = state.game_pid.lock() {
        *gp = pid;
    }
    if let Ok(mut gs) = state.game_status.lock() {
        *gs = initial_status.clone();
    }
    let _ = app.emit("game-state-changed", initial_status.clone());
    state.discord_wake.notify();

    if cfg.minimize_on_launch {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.minimize();
        }
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let state_arc = state.inner().clone();
    let app_watch = app.clone();
    let fork_id_watch = fork.id.clone();
    let fork_family_watch = fork.family;
    let active_manifest_watch = manifest.clone();

    if let Some(out) = stdout {
        let st = state_arc.clone();
        let ah = app_watch.clone();
        let fid = fork_id_watch.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let lc = line.to_ascii_lowercase();
                let next_phase = if lc.contains("pipeline") || lc.contains("shader") || lc.contains("translat") {
                    Some(GameRunPhase::CompilingPipelines)
                } else if lc.contains("swapchain") || lc.contains("present") || lc.contains("frame ") {
                    Some(GameRunPhase::Running)
                } else {
                    None
                };
                if let Some(ph) = next_phase {
                    if let Ok(mut gs) = st.game_status.lock() {
                        if gs.phase != ph && gs.phase != GameRunPhase::Running {
                            gs.phase = ph;
                            let _ = ah.emit("game-state-changed", gs.clone());
                            st.discord_wake.notify();
                        }
                    }
                }
                let _ = &fid;
                st.push_log(&ah, line);
            }
        });
    }

    if let Some(err) = stderr {
        let st = state_arc.clone();
        let ah = app_watch.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                st.push_log(&ah, format!("[stderr] {line}"));
            }
        });
    }

    tokio::spawn(async move {
        let flushed_secs = Arc::new(std::sync::atomic::AtomicU64::new(0));

        // After 6s if still Starting, mark Running unless exited
        let st_timer = state_arc.clone();
        let ah_timer = app_watch.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(6)).await;
            if st_timer.game_pid.lock().ok().and_then(|g| *g) == pid && pid.is_some() {
                if let Ok(mut gs) = st_timer.game_status.lock() {
                    if gs.phase == GameRunPhase::Starting {
                        gs.phase = GameRunPhase::Running;
                        let _ = ah_timer.emit("game-state-changed", gs.clone());
                        st_timer.discord_wake.notify();
                    }
                }
            }
        });

        // Periodic 30s crash-safe playtime flush while game process is active
        let st_pt = state_arc.clone();
        let ah_pt = app_watch.clone();
        let fid_pt = fork_id_watch.clone();
        let flushed_pt = flushed_secs.clone();
        let pt_ticker = tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                if st_pt.game_pid.lock().ok().and_then(|g| *g) != pid || pid.is_none() {
                    break;
                }
                let elapsed = started_instant.elapsed().as_secs();
                let prev = flushed_pt.swap(elapsed, Ordering::SeqCst);
                let delta = elapsed.saturating_sub(prev);
                if delta > 0 {
                    if let Ok(pt) = record_playtime_delta(&st_pt.paths, &fid_pt, delta, None) {
                        let _ = ah_pt.emit("playtime-updated", pt);
                    }
                }
            }
        });

        // Global F12 in-game screenshot watcher (active ONLY when GTA VI window is focused)
        let st_ss = state_arc.clone();
        let ah_ss = app_watch.clone();
        let fid_ss = fork_id_watch.clone();
        let f12_watcher = tokio::spawn(async move {
            let Some(raw_pid) = pid else {
                return;
            };
            let mut was_down = false;
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(55)).await;
                if st_ss.game_pid.lock().ok().and_then(|g| *g) != pid {
                    break;
                }
                let enabled = st_ss
                    .config
                    .lock()
                    .map(|c| c.f12_screenshot_enabled)
                    .unwrap_or(true);
                if !enabled {
                    was_down = false;
                    continue;
                }
                let is_down = is_f12_pressed_for_pid(raw_pid);
                if is_down && !was_down {
                    let dir = st_ss.paths.screenshots_dir.clone();
                    let hint = fid_ss.clone();
                    if let Ok(Ok(entry)) = tokio::task::spawn_blocking(move || {
                        capture_screen_to_png(&dir, Some(raw_pid), &hint)
                    })
                    .await
                    {
                        st_ss.push_log(
                            &ah_ss,
                            format!(
                                "[Screenshot] Saved {} ({}x{})",
                                entry.file_name, entry.width, entry.height
                            ),
                        );
                        let _ = ah_ss.emit("screenshot-captured", entry);
                    }
                }
                was_down = is_down;
            }
        });

        let wait_res = child.wait().await;
        pt_ticker.abort();
        f12_watcher.abort();
        let code = wait_res.ok().and_then(|s| s.code()).unwrap_or(-1);
        let was_user_stopped = state_arc.user_stopped.swap(false, Ordering::SeqCst);
        let was_compiling = state_arc
            .game_status
            .lock()
            .ok()
            .map(|gs| gs.phase == GameRunPhase::CompilingPipelines)
            .unwrap_or(false);
        let diag = if was_user_stopped {
            None
        } else {
            decode_exit_code(code)
        };
        if let Ok(mut gp) = state_arc.game_pid.lock() {
            *gp = None;
        }
        if let Ok(mut su) = state_arc.session_started_unix.lock() {
            *su = None;
        }

        let total_elapsed = started_instant.elapsed().as_secs();
        let prev_flushed = flushed_secs.swap(total_elapsed, Ordering::SeqCst);
        let final_delta = total_elapsed.saturating_sub(prev_flushed);
        if let Ok(pt) = record_playtime_delta(
            &state_arc.paths,
            &fork_id_watch,
            final_delta,
            Some(total_elapsed),
        ) {
            let _ = app_watch.emit("playtime-updated", pt);
        }

        let auto_backup_enabled = state_arc
            .config
            .lock()
            .map(|c| c.auto_backup_saves_on_exit)
            .unwrap_or(true);
        if auto_backup_enabled {
            match auto_backup_saves_for_fork_exit(&state_arc.paths, fork_family_watch, 5) {
                Ok(Some(entry)) => {
                    state_arc.push_log(
                        &app_watch,
                        format!(
                            "[Auto-Backup] Snapshot saved: {} ({} files, rolling 5 kept)",
                            entry.id, entry.file_count
                        ),
                    );
                    let _ = app_watch.emit("saves-auto-backed-up", entry);
                }
                Ok(None) => {}
                Err(err) => {
                    state_arc.push_log(&app_watch, format!("[Auto-Backup] Skipped: {err}"));
                }
            }
        }

        let end_status = GameStatusEvent {
            phase: GameRunPhase::Exited,
            fork_id: fork_id_watch.clone(),
            pid: None,
            exit_code: Some(code),
            diagnostic: diag.clone(),
        };
        if let Ok(mut gs) = state_arc.game_status.lock() {
            *gs = end_status.clone();
        }
        state_arc.push_log(&app_watch, format!("=== Game exited with code {code} ==="));
        if let Some(d) = diag {
            state_arc.push_log(&app_watch, format!("[Diagnostic] {d}"));
        }
        let _ = app_watch.emit("game-state-changed", end_status);
        state_arc.discord_wake.notify();

        if !was_user_stopped && code != 0 {
            let loader_log_raw =
                std::fs::read_to_string(state_arc.paths.logs_dir.join("gta6repo-loader.log"))
                    .unwrap_or_default();
            let recent_lines: Vec<String> = state_arc
                .log_lines
                .lock()
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default();
            let cur_mods = load_installed_mods(&state_arc.paths);
            if let Some(crash_diag) = analyze_crash_logs(
                code,
                &fork_id_watch,
                was_compiling,
                &active_manifest_watch,
                &cur_mods,
                &loader_log_raw,
                &recent_lines,
            ) {
                append_crash_history(&state_arc.paths, &crash_diag);
                if let Ok(mut lc) = state_arc.last_crash.lock() {
                    *lc = Some(crash_diag.clone());
                }
                let _ = app_watch.emit("crash-diagnosed", crash_diag);
            }
        }
    });

    Ok(initial_status)
}

#[tauri::command]
pub async fn stop_game(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let Some(pid) = state.game_pid.lock().ok().and_then(|g| *g) else {
        return Ok(());
    };
    state.user_stopped.store(true, Ordering::SeqCst);
    let _ = tokio::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .output()
        .await;
    Ok(())
}

#[tauri::command]
pub async fn fetch_mod_categories(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ModCategory>, String> {
    state.make_client()?.categories().await
}

#[tauri::command]
pub async fn fetch_mods_catalog(
    state: State<'_, Arc<AppState>>,
    query: ModListQuery,
) -> Result<ModListResponse, String> {
    state
        .make_client()?
        .list_mods(&query, Some(&state.paths.catalog_cache_file))
        .await
}

#[tauri::command]
pub async fn fetch_mod_detail(
    state: State<'_, Arc<AppState>>,
    id_or_slug: String,
) -> Result<ModDetail, String> {
    state.make_client()?.get_mod(&id_or_slug).await
}

#[tauri::command]
pub async fn install_repo_mod(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    slug: String,
    version_id: Option<u64>,
    allow_unverified_vt: Option<bool>,
) -> Result<InstalledMod, String> {
    state.download_cancel.store(false, Ordering::SeqCst);
    let client = state.make_client()?;
    let detail = client.get_mod(&slug).await?;
    let ticket = client.resolve_download(&slug, version_id).await?;
    validate_ticket_vt_gate(&ticket, allow_unverified_vt.unwrap_or(false))?;

    let safe_slug = crate::paths::sanitize_single_segment(&detail.slug)?;
    let zip_dest = state
        .paths
        .downloads_dir
        .join(format!("{safe_slug}-{}.zip", ticket.version_id));
    let app_clone = app.clone();
    let dl_key = format!("mod:{}", detail.slug);

    client
        .download_verified_file(
            &ticket.url,
            &zip_dest,
            ticket.sha256.as_deref(),
            &dl_key,
            move |prog| {
                let _ = app_clone.emit("download-progress", prog);
            },
        )
        .await?;

    let paths = state.paths.clone();
    let zip_dest_for_install = zip_dest.clone();
    let meta = ModInstallMeta {
        mod_id: Some(detail.id),
        slug: detail.slug,
        title: detail.title,
        version_id: Some(ticket.version_id),
        version: ticket.version,
        author: detail.author.username,
        thumbnail_url: detail.thumbnail_url,
        sha256: ticket.sha256,
        vt_status: ticket.vt_status,
    };
    let install_res =
        tokio::task::spawn_blocking(move || install_mod_from_zip(&paths, &zip_dest_for_install, meta))
            .await
            .map_err(|e| e.to_string())?;
    let _ = tokio::fs::remove_file(&zip_dest).await;
    if let Ok(ref rec) = install_res {
        let _ = apply_pending_mod_configs_for_slug(&state.paths, &rec.slug, &rec.install_root);
    }
    state.discord_wake.notify();
    install_res
}

#[tauri::command]
pub async fn preview_local_mod_archive(
    state: State<'_, Arc<AppState>>,
    zip_path: String,
) -> Result<crate::mods::ArchivePreviewResult, String> {
    let paths = state.paths.clone();
    let selected_fork_id = state
        .config
        .lock()
        .ok()
        .map(|c| c.selected_fork_id.clone());
    tokio::task::spawn_blocking(move || {
        let active_bin = selected_fork_id.as_deref().and_then(|fid| {
            crate::forks::load_installed_forks(&paths)
                .into_iter()
                .find(|f| f.id == fid)
                .map(|f| f.bin_dir)
        });
        crate::mods::preview_local_mod_archive(&paths, Path::new(&zip_path), active_bin.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn install_local_mod_zip(
    state: State<'_, Arc<AppState>>,
    zip_path: String,
) -> Result<InstalledMod, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let p = Path::new(&zip_path);
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("local-mod");
        let slug: String = stem
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();

        install_mod_from_zip(
            &paths,
            p,
            ModInstallMeta {
                mod_id: None,
                slug: if slug.is_empty() {
                    "local-mod".to_string()
                } else {
                    slug
                },
                title: stem.to_string(),
                version_id: None,
                version: "local".to_string(),
                author: "Local ZIP".to_string(),
                thumbnail_url: None,
                sha256: None,
                vt_status: Some("LOCAL".to_string()),
            },
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_installed_mods_and_conflicts(state: State<'_, Arc<AppState>>) -> ModsOverview {
    let mods = load_installed_mods(&state.paths);
    let conflicts = detect_overlay_conflicts(&mods);
    ModsOverview { mods, conflicts }
}

#[tauri::command]
pub fn toggle_installed_mod(
    state: State<'_, Arc<AppState>>,
    slug: String,
    enabled: bool,
) -> Result<ModsOverview, String> {
    let fork_bins: Vec<PathBuf> = load_installed_forks(&state.paths)
        .into_iter()
        .map(|f| f.bin_dir)
        .collect();
    let mods = set_mod_enabled(&state.paths, &slug, enabled, &fork_bins)?;
    let conflicts = detect_overlay_conflicts(&mods);
    state.discord_wake.notify();
    Ok(ModsOverview { mods, conflicts })
}

#[tauri::command]
pub fn reorder_installed_mod(
    state: State<'_, Arc<AppState>>,
    slug: String,
    new_index: usize,
) -> Result<ModsOverview, String> {
    let mods = reorder_mod(&state.paths, &slug, new_index)?;
    let conflicts = detect_overlay_conflicts(&mods);
    Ok(ModsOverview { mods, conflicts })
}

#[tauri::command]
pub fn remove_installed_mod(
    state: State<'_, Arc<AppState>>,
    slug: String,
) -> Result<ModsOverview, String> {
    let fork_bins: Vec<PathBuf> = load_installed_forks(&state.paths)
        .into_iter()
        .map(|f| f.bin_dir)
        .collect();
    let mods = uninstall_mod(&state.paths, &slug, &fork_bins)?;
    let conflicts = detect_overlay_conflicts(&mods);
    state.discord_wake.notify();
    Ok(ModsOverview { mods, conflicts })
}

fn verify_owned_mod_config_path(state: &AppState, raw_path: &str) -> Result<PathBuf, String> {
    let target = std::fs::canonicalize(raw_path)
        .map_err(|e| format!("Config file not accessible: {e}"))?;
    let vault = std::fs::canonicalize(&state.paths.mods_vault_dir)
        .map_err(|e| format!("Mod vault error: {e}"))?;
    if !target.starts_with(&vault) {
        return Err("Access denied: file is outside GTA6Repo Launcher mod vault.".to_string());
    }
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "ini" && ext != "toml" && ext != "cfg" && ext != "txt" {
        return Err("Only .ini/.toml/.cfg/.txt mod config files can be edited.".to_string());
    }
    Ok(target)
}

#[tauri::command]
pub fn read_mod_config_file(
    state: State<'_, Arc<AppState>>,
    config_path: String,
) -> Result<String, String> {
    let verified = verify_owned_mod_config_path(&state, &config_path)?;
    std::fs::read_to_string(&verified).map_err(|e| format!("Failed reading config: {e}"))
}

#[tauri::command]
pub fn save_mod_config_file(
    state: State<'_, Arc<AppState>>,
    config_path: String,
    content: String,
) -> Result<(), String> {
    let verified = verify_owned_mod_config_path(&state, &config_path)?;
    std::fs::write(&verified, content.as_bytes()).map_err(|e| format!("Failed saving config: {e}"))
}

#[tauri::command]
pub fn clean_uninstall_staging_and_protocol(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    for fork in load_installed_forks(&state.paths) {
        let _ = clean_all_staged_files(&fork.bin_dir);
    }
    crate::deeplink::unregister_url_protocol_hkcu()
}

#[tauri::command]
pub fn list_saves_and_backups(state: State<'_, Arc<AppState>>) -> SavesOverview {
    SavesOverview {
        locations: discover_save_locations(),
        backups: list_save_backups(&state.paths),
    }
}

#[tauri::command]
pub async fn create_save_backup(
    state: State<'_, Arc<AppState>>,
    source_path: String,
    label: String,
) -> Result<SaveBackupEntry, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || backup_saves(&paths, Path::new(&source_path), &label))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn restore_saves(
    state: State<'_, Arc<AppState>>,
    backup_path: String,
    target_path: String,
) -> Result<(), String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        restore_save_backup(&paths, Path::new(&backup_path), Path::new(&target_path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sync_saves(
    state: State<'_, Arc<AppState>>,
    source_path: String,
    target_path: String,
) -> Result<usize, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        sync_saves_between(&paths, Path::new(&source_path), Path::new(&target_path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn export_saves_archive(source_path: String, dest_zip_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        export_saves_zip(Path::new(&source_path), Path::new(&dest_zip_path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_keybindings(state: State<'_, Arc<AppState>>) -> Result<Vec<KeyBindingRow>, String> {
    let raw = if state.paths.bindings_file.is_file() {
        std::fs::read_to_string(&state.paths.bindings_file).map_err(|e| e.to_string())?
    } else {
        default_gtav_pc_bindings_ini()
    };
    Ok(parse_bindings_ini(&raw))
}

#[tauri::command]
pub fn save_keybindings(
    state: State<'_, Arc<AppState>>,
    rows: Vec<KeyBindingRow>,
) -> Result<(), String> {
    let text = serialize_bindings_ini(&rows);
    std::fs::write(&state.paths.bindings_file, text.as_bytes()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reset_keybindings_gtav(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<KeyBindingRow>, String> {
    let text = default_gtav_pc_bindings_ini();
    std::fs::write(&state.paths.bindings_file, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(parse_bindings_ini(&text))
}

#[tauri::command]
pub fn get_recent_logs(state: State<'_, Arc<AppState>>) -> LogsSnapshot {
    let game_lines = state
        .log_lines
        .lock()
        .map(|q| q.iter().cloned().collect())
        .unwrap_or_default();
    let loader_log = std::fs::read_to_string(state.paths.logs_dir.join("gta6repo-loader.log"))
        .unwrap_or_default();
    let status = state
        .game_status
        .lock()
        .map(|s| s.clone())
        .unwrap_or(GameStatusEvent {
            phase: GameRunPhase::Idle,
            fork_id: String::new(),
            pid: None,
            exit_code: None,
            diagnostic: None,
        });
    LogsSnapshot {
        game_lines,
        loader_log,
        status,
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ModRuntimeLogFile {
    pub name: String,
    pub relative_path: String,
    pub size_bytes: u64,
    pub tail_lines: Vec<String>,
}

#[tauri::command]
pub fn get_mod_runtime_logs(state: State<'_, Arc<AppState>>) -> Vec<ModRuntimeLogFile> {
    let selected_fork_id = state
        .config
        .lock()
        .ok()
        .map(|c| c.selected_fork_id.clone())
        .unwrap_or_default();
    let Some(fork) = load_installed_forks(&state.paths)
        .into_iter()
        .find(|f| f.id == selected_fork_id)
    else {
        return Vec::new();
    };
    let bin_dir = &fork.bin_dir;
    if !bin_dir.is_dir() {
        return Vec::new();
    }

    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    let known = [
        "vise.log",
        "vicehook.log",
        "scripthookvi.log",
        "ScriptHookVI.log",
        "plugins/gta6-custom-radio/radio.log",
        "scripts/vise.log",
    ];
    for rel in known {
        let p = bin_dir.join(rel.replace('/', "\\"));
        if p.is_file() {
            candidates.push((rel.to_string(), p));
        }
    }
    if let Ok(rd) = std::fs::read_dir(bin_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let lc = name.to_ascii_lowercase();
                if lc.ends_with(".log")
                    && lc != "gta6repo-loader.log"
                    && !candidates.iter().any(|(r, _)| r.eq_ignore_ascii_case(name))
                {
                    candidates.push((name.to_string(), p));
                }
            }
        }
    }

    let mut out = Vec::new();
    for (rel, path) in candidates.into_iter().take(8) {
        let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let raw = std::fs::read(&path).unwrap_or_default();
        let text = String::from_utf8_lossy(&raw);
        let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        if lines.len() > 200 {
            lines = lines.split_off(lines.len() - 200);
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&rel)
            .to_string();
        out.push(ModRuntimeLogFile {
            name,
            relative_path: rel,
            size_bytes,
            tail_lines: lines,
        });
    }
    out
}

#[tauri::command]
pub fn get_playtime_stats(state: State<'_, Arc<AppState>>) -> PlaytimeState {
    load_playtime_state(&state.paths)
}

fn normalize_pasted_auth_code(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.to_ascii_lowercase().starts_with("gta6repo://") {
        if let Ok(DeepLinkAction::AuthCallback { code }) = parse_gta6repo_uri(trimmed) {
            return Ok(code);
        }
    }
    let lower = trimmed.to_ascii_lowercase();
    if !is_valid_auth_code(&lower) {
        return Err("Invalid one-time authorization code (expected g6ra_...).".to_string());
    }
    Ok(lower)
}

#[tauri::command]
pub async fn get_account_status(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<AccountSyncState>, String> {
    let Ok(token) = state.read_account_token() else {
        return Ok(None);
    };
    let client = state.make_client()?;
    match client.fetch_account_me(&token).await {
        Ok(sync) => Ok(Some(sync)),
        Err(e) if e == "ACCOUNT_UNAUTHORIZED" => {
            let _ = write_json_atomic(
                &state.paths.account_auth_file,
                &StoredAccountAuth::default(),
            );
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn exchange_account_code(
    state: State<'_, Arc<AppState>>,
    code: String,
) -> Result<AccountSyncState, String> {
    let clean_code = normalize_pasted_auth_code(&code)?;
    let client = state.make_client()?;
    let exchanged = client.exchange_auth_code(&clean_code).await?;
    write_json_atomic(
        &state.paths.account_auth_file,
        &StoredAccountAuth {
            token: Some(exchanged.token),
            username: Some(exchanged.user.username.clone()),
        },
    )?;
    Ok(AccountSyncState {
        user: exchanged.user,
        liked_mod_ids: exchanged.liked_mod_ids,
        watched_mod_ids: exchanged.watched_mod_ids,
        favorites_count: exchanged.favorites_count,
        unread_notifications_count: exchanged.unread_notifications_count,
        ratings: exchanged.ratings,
    })
}

#[tauri::command]
pub async fn disconnect_account(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let Ok(token) = state.read_account_token() {
        if let Ok(client) = state.make_client() {
            let _ = client.logout_account(&token).await;
        }
    }
    write_json_atomic(
        &state.paths.account_auth_file,
        &StoredAccountAuth::default(),
    )
}

#[tauri::command]
pub async fn fetch_favorite_mods(
    state: State<'_, Arc<AppState>>,
) -> Result<ModListResponse, String> {
    let token = state.read_account_token()?;
    state.make_client()?.fetch_account_favorites(&token).await
}

#[tauri::command]
pub async fn toggle_repo_mod_like(
    state: State<'_, Arc<AppState>>,
    id_or_slug: String,
) -> Result<ModLikeToggleResponse, String> {
    let token = state.read_account_token()?;
    state
        .make_client()?
        .toggle_mod_like(&token, &id_or_slug)
        .await
}

#[tauri::command]
pub async fn toggle_repo_mod_watch(
    state: State<'_, Arc<AppState>>,
    id_or_slug: String,
) -> Result<ModWatchToggleResponse, String> {
    let token = state.read_account_token()?;
    state
        .make_client()?
        .toggle_mod_watch(&token, &id_or_slug)
        .await
}

#[tauri::command]
pub async fn rate_repo_mod(
    state: State<'_, Arc<AppState>>,
    id_or_slug: String,
    rating: u8,
) -> Result<ModRateResponse, String> {
    if !(1..=5).contains(&rating) {
        return Err("Rating must be between 1 and 5.".to_string());
    }
    let token = state.read_account_token()?;
    state
        .make_client()?
        .rate_mod(&token, &id_or_slug, rating)
        .await
}

#[tauri::command]
pub async fn fetch_collections_catalog(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<CollectionSummary>, String> {
    state.make_client()?.list_collections().await
}

#[tauri::command]
pub async fn fetch_collection_detail(
    state: State<'_, Arc<AppState>>,
    slug: String,
) -> Result<CollectionDetailResponse, String> {
    state.make_client()?.get_collection(&slug).await
}

#[tauri::command]
pub fn get_mod_profiles(state: State<'_, Arc<AppState>>) -> ModProfilesState {
    read_json_or_default(&state.paths.mod_profiles_file)
}

#[tauri::command]
pub fn save_mod_profile(
    state: State<'_, Arc<AppState>>,
    name: String,
    enabled_slugs: Vec<String>,
    ordered_slugs: Vec<String>,
    profile_id: Option<String>,
) -> Result<ModProfilesState, String> {
    let clean_name = name.trim();
    if clean_name.is_empty() || clean_name.len() > 80 {
        return Err("Profile name must be 1–80 characters.".to_string());
    }
    let mut st: ModProfilesState = read_json_or_default(&state.paths.mod_profiles_file);
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let id = profile_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let slug_part: String = clean_name
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
                .to_string();
            format!(
                "prof-{}-{}",
                if slug_part.is_empty() { "pack" } else { &slug_part },
                now_unix
            )
        });

    if let Some(existing) = st.profiles.iter_mut().find(|p| p.id == id) {
        existing.name = clean_name.to_string();
        existing.enabled_slugs = enabled_slugs;
        existing.ordered_slugs = ordered_slugs;
    } else {
        st.profiles.push(ModProfile {
            id: id.clone(),
            name: clean_name.to_string(),
            enabled_slugs,
            ordered_slugs,
            created_unix: now_unix,
        });
    }
    st.active_profile_id = Some(id);
    write_json_atomic(&state.paths.mod_profiles_file, &st)?;
    Ok(st)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyProfileResult {
    pub profiles: ModProfilesState,
    pub overview: ModsOverview,
}

#[tauri::command]
pub fn apply_mod_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<ApplyProfileResult, String> {
    let mut st: ModProfilesState = read_json_or_default(&state.paths.mod_profiles_file);
    let prof = st
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .cloned()
        .ok_or_else(|| format!("Profile '{profile_id}' not found."))?;
    let fork_bins: Vec<PathBuf> = load_installed_forks(&state.paths)
        .into_iter()
        .map(|f| f.bin_dir)
        .collect();
    let mods = apply_profile_loadout(
        &state.paths,
        &prof.enabled_slugs,
        &prof.ordered_slugs,
        &fork_bins,
    )?;
    let conflicts = detect_overlay_conflicts(&mods);
    st.active_profile_id = Some(prof.id);
    write_json_atomic(&state.paths.mod_profiles_file, &st)?;
    state.discord_wake.notify();
    Ok(ApplyProfileResult {
        profiles: st,
        overview: ModsOverview { mods, conflicts },
    })
}

#[tauri::command]
pub fn delete_mod_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<ModProfilesState, String> {
    let mut st: ModProfilesState = read_json_or_default(&state.paths.mod_profiles_file);
    st.profiles.retain(|p| p.id != profile_id);
    if st.active_profile_id.as_deref() == Some(profile_id.as_str()) {
        st.active_profile_id = None;
    }
    write_json_atomic(&state.paths.mod_profiles_file, &st)?;
    Ok(st)
}

#[tauri::command]
pub async fn get_shader_cache_info(
    state: State<'_, Arc<AppState>>,
) -> Result<ShaderCacheInfo, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || inspect_shader_cache(&paths, &cfg))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn clear_shader_cache(
    state: State<'_, Arc<AppState>>,
    fork_id: Option<String>,
) -> Result<ShaderCacheCleanResult, String> {
    let game_running = state.is_launching.load(Ordering::SeqCst)
        || state.game_pid.lock().ok().and_then(|g| *g).is_some();
    if game_running {
        return Err("Close GTA VI before clearing the shader cache.".to_string());
    }
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || clean_shader_cache(&paths, &cfg, fork_id.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_last_crash_diagnosis(state: State<'_, Arc<AppState>>) -> Option<CrashDiagnosis> {
    state.last_crash.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
pub fn dismiss_crash_diagnosis(state: State<'_, Arc<AppState>>) {
    if let Ok(mut lc) = state.last_crash.lock() {
        *lc = None;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherDirectories {
    pub mods_vault_dir: PathBuf,
    pub forks_dir: PathBuf,
    pub screenshots_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub save_backups_dir: PathBuf,
    pub roaming_dir: PathBuf,
}

#[tauri::command]
pub fn get_launcher_directories(state: State<'_, Arc<AppState>>) -> LauncherDirectories {
    LauncherDirectories {
        mods_vault_dir: state.paths.mods_vault_dir.clone(),
        forks_dir: state.paths.forks_dir.clone(),
        screenshots_dir: state.paths.screenshots_dir.clone(),
        logs_dir: state.paths.logs_dir.clone(),
        save_backups_dir: state.paths.save_backups_dir.clone(),
        roaming_dir: state.paths.roaming_dir.clone(),
    }
}

#[tauri::command]
pub async fn run_preflight_check(
    state: State<'_, Arc<AppState>>,
) -> Result<PreflightReport, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let forks = load_installed_forks(&paths);
        let gpu = detect_primary_gpu();
        build_preflight_report(&paths, &cfg, &forks, gpu.as_ref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_folder_in_explorer(
    target_path: String,
    select_file: Option<bool>,
) -> Result<(), String> {
    open_path_in_explorer(&target_path, select_file.unwrap_or(false))
}

#[tauri::command]
pub fn list_screenshots(state: State<'_, Arc<AppState>>) -> Vec<ScreenshotEntry> {
    list_screenshots_in_dir(&state.paths.screenshots_dir)
}

#[tauri::command]
pub async fn capture_screenshot_now(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<ScreenshotEntry, String> {
    let pid = state.game_pid.lock().ok().and_then(|g| *g);
    let fork_id = state
        .config
        .lock()
        .map(|c| c.selected_fork_id.clone())
        .unwrap_or_else(|_| "gta6".to_string());
    let dir = state.paths.screenshots_dir.clone();
    let entry = tokio::task::spawn_blocking(move || capture_screen_to_png(&dir, pid, &fork_id))
        .await
        .map_err(|e| format!("Capture worker failed: {e}"))??;
    let _ = app.emit("screenshot-captured", entry.clone());
    Ok(entry)
}

#[tauri::command]
pub fn read_screenshot_data_url(
    state: State<'_, Arc<AppState>>,
    file_name: String,
) -> Result<String, String> {
    read_screenshot_as_data_url(&state.paths.screenshots_dir, &file_name)
}

#[tauri::command]
pub fn delete_screenshot(
    state: State<'_, Arc<AppState>>,
    file_name: String,
) -> Result<(), String> {
    delete_screenshot_file(&state.paths.screenshots_dir, &file_name)
}

#[tauri::command]
pub fn get_discord_rpc_status(state: State<'_, Arc<AppState>>) -> bool {
    state.discord_connected.load(Ordering::SeqCst)
}

#[tauri::command]
pub async fn fetch_account_notifications(
    state: State<'_, Arc<AppState>>,
) -> Result<NotificationsListResponse, String> {
    let token = state.read_account_token()?;
    state.make_client()?.fetch_notifications(&token).await
}

#[tauri::command]
pub async fn mark_account_notifications_read(
    state: State<'_, Arc<AppState>>,
    notification_id: Option<u64>,
) -> Result<NotificationsReadResponse, String> {
    let token = state.read_account_token()?;
    state
        .make_client()?
        .mark_notifications_read(&token, notification_id)
        .await
}

#[tauri::command]
pub async fn submit_mod_bug_report(
    state: State<'_, Arc<AppState>>,
    id_or_slug: String,
    title: String,
    description: String,
    version_str: Option<String>,
) -> Result<BugReportSubmitResponse, String> {
    let token = state.read_account_token()?;
    state
        .make_client()?
        .submit_mod_bug(
            &token,
            &id_or_slug,
            &title,
            &description,
            version_str.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn export_full_setup_backup(
    state: State<'_, Arc<AppState>>,
    dest_zip_path: String,
) -> Result<SetupBackupManifest, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || export_full_setup_zip(&paths, Path::new(&dest_zip_path)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn import_full_setup_backup(
    state: State<'_, Arc<AppState>>,
    zip_path: String,
) -> Result<SetupRestoreSummary, String> {
    let game_running = state.is_launching.load(Ordering::SeqCst)
        || state.game_pid.lock().ok().and_then(|g| *g).is_some();
    if game_running {
        return Err("Close GTA VI before importing a full setup backup.".to_string());
    }
    let paths = state.paths.clone();
    let summary =
        tokio::task::spawn_blocking(move || import_full_setup_zip(&paths, Path::new(&zip_path)))
            .await
            .map_err(|e| e.to_string())??;
    let reloaded_cfg: LauncherConfig = read_json_or_default(&state.paths.config_file);
    if let Ok(mut g) = state.config.lock() {
        *g = reloaded_cfg;
    }
    state.discord_wake.notify();
    Ok(summary)
}

#[tauri::command]
pub fn get_fork_recommendation(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<ForkRecommendation>, String> {
    Ok(load_fork_recommendation(&state.paths))
}

#[tauri::command]
pub async fn get_runtimes_status(
    state: State<'_, Arc<AppState>>,
    fork_id: Option<String>,
) -> Result<RuntimesOverview, String> {
    let resolved_id = fork_id.or_else(|| {
        state
            .config
            .lock()
            .ok()
            .map(|c| c.selected_fork_id.clone())
    });
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let forks = load_installed_forks(&paths);
        let target = resolved_id
            .as_deref()
            .and_then(|id| forks.iter().find(|f| f.id == id));
        inspect_runtimes_status(&paths, target)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_verified_runtimes(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    fork_id: Option<String>,
    component_ids: Option<Vec<String>>,
) -> Result<RuntimesOverview, String> {
    state.download_cancel.store(false, Ordering::SeqCst);
    let client = state.make_client()?;
    let resolved_id = fork_id.or_else(|| {
        state
            .config
            .lock()
            .ok()
            .map(|c| c.selected_fork_id.clone())
    });
    let forks = load_installed_forks(&state.paths);
    let target = resolved_id
        .as_deref()
        .and_then(|id| forks.into_iter().find(|f| f.id == id));

    let app_clone = app.clone();
    let res = install_runtime_components(
        &state.paths,
        &client,
        target.as_ref(),
        component_ids.as_deref(),
        move |prog| {
            let _ = app_clone.emit("download-progress", prog);
        },
    )
    .await;
    let _ = app.emit(
        "download-progress",
        crate::api::DownloadProgress {
            key: "runtimes".to_string(),
            downloaded_bytes: 0,
            total_bytes: None,
            phase: "done".to_string(),
        },
    );
    res
}

#[tauri::command]
pub async fn import_runtime_dll(
    state: State<'_, Arc<AppState>>,
    fork_id: Option<String>,
    component_id: String,
    dll_path: String,
) -> Result<RuntimesOverview, String> {
    let resolved_id = fork_id.or_else(|| {
        state
            .config
            .lock()
            .ok()
            .map(|c| c.selected_fork_id.clone())
    });
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let forks = load_installed_forks(&paths);
        let target = resolved_id
            .as_deref()
            .and_then(|id| forks.iter().find(|f| f.id == id));
        import_custom_runtime_dll(&paths, target, &component_id, Path::new(&dll_path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn run_elevated_registry_fixes(enable_hags: bool, enable_pagefile: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut stmts = Vec::new();
    if enable_hags {
        stmts.push(
            "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers' -Name HwSchMode -Type DWord -Value 2 -ErrorAction Stop",
        );
    }
    if enable_pagefile {
        stmts.push(
            "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management' -Name PagingFiles -Type MultiString -Value \"$env:SystemDrive\\pagefile.sys 0 0\" -ErrorAction Stop",
        );
    }
    if stmts.is_empty() {
        return Ok(());
    }
    let inner = stmts.join("; ");
    let outer = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList @('-NoProfile','-NonInteractive','-Command', '{}'); exit $p.ExitCode",
        inner.replace('\'', "''")
    );
    let status = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &outer,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Failed launching UAC administrator prompt: {e}"))?;
    if !status.success() {
        return Err("Administrator approval was canceled or declined.".to_string());
    }
    Ok(())
}

#[cfg(not(windows))]
fn run_elevated_registry_fixes(_enable_hags: bool, _enable_pagefile: bool) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub async fn apply_pc_setup_fix(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    action: String,
) -> Result<String, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let forks = load_installed_forks(&state.paths);
    let active_fork = forks.iter().find(|f| f.id == cfg.selected_fork_id).cloned();

    match action.as_str() {
        "fix-shader-cache" => {
            let cache_root = cfg
                .shader_cache_dir
                .clone()
                .unwrap_or_else(|| state.paths.local_dir.join("shader-cache"));
            std::fs::create_dir_all(&cache_root)
                .map_err(|e| format!("Failed creating shader cache dir: {e}"))?;
            if let Some(la) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
                let _ = std::fs::create_dir_all(la.join("NVIDIA").join("DXCache"));
            }
            Ok("Shader cache & NVIDIA DXCache directories initialized.".to_string())
        }
        "fix-hags" => {
            tokio::task::spawn_blocking(|| run_elevated_registry_fixes(true, false))
                .await
                .map_err(|e| e.to_string())??;
            Ok("Hardware-Accelerated GPU Scheduling enabled. Restart Windows to apply.".to_string())
        }
        "fix-pagefile" => {
            tokio::task::spawn_blocking(|| run_elevated_registry_fixes(false, true))
                .await
                .map_err(|e| e.to_string())??;
            Ok("Windows Pagefile set to System Managed. Restart Windows to apply.".to_string())
        }
        "fix-all" => {
            let mut applied = Vec::new();
            let cache_root = cfg
                .shader_cache_dir
                .clone()
                .unwrap_or_else(|| state.paths.local_dir.join("shader-cache"));
            let _ = std::fs::create_dir_all(&cache_root);
            if let Some(la) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
                let _ = std::fs::create_dir_all(la.join("NVIDIA").join("DXCache"));
            }

            for fk in &forks {
                if apply_high_perf_gpu_preference(&fk.exe_path).is_ok() {
                    applied.push("High-Perf GPU");
                }
            }

            if let Some(ref fk) = active_fork {
                if crate::forks::fork_needs_runtime_provisioning(&state.paths, fk) {
                    let client = state.make_client()?;
                    let app_clone = app.clone();
                    let _ = install_runtime_components(
                        &state.paths,
                        &client,
                        Some(fk),
                        None,
                        move |prog| {
                            let _ = app_clone.emit("download-progress", prog);
                        },
                    )
                    .await?;
                    applied.push("9/9 Runtimes");
                }
            }

            let need_hags = !crate::diagnostics_gallery::is_hags_enabled();
            let (pf_ok, _) = crate::diagnostics_gallery::inspect_windows_pagefile();
            let need_pf = !pf_ok;
            if need_hags || need_pf {
                tokio::task::spawn_blocking(move || run_elevated_registry_fixes(need_hags, need_pf))
                    .await
                    .map_err(|e| e.to_string())??;
                applied.push("HAGS/Pagefile (restart Windows)");
            }

            if applied.is_empty() {
                Ok("All PC Setup items are already configured.".to_string())
            } else {
                Ok(format!("Applied: {}", applied.join(", ")))
            }
        }
        other => Err(format!("Unknown PC Setup fix action: {other}")),
    }
}

#[tauri::command]
pub async fn get_mod_setting_conflicts(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ModSettingConflictAlert>, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let mods = load_installed_mods(&paths);
        detect_mod_setting_conflicts(&mods, &cfg)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resolve_mod_setting_conflicts(
    state: State<'_, Arc<AppState>>,
) -> Result<LauncherConfig, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    cfg.settings.mfg_unlocker = false;
    cfg.settings.frame_gen = 0;
    if cfg.settings.stream_budget_mb.is_none() {
        cfg.settings.stream_budget_mb = Some(2500);
    }
    write_json_atomic(&state.paths.config_file, &cfg)?;
    if let Ok(mut g) = state.config.lock() {
        *g = cfg.clone();
    }
    state.discord_wake.notify();
    Ok(cfg)
}

#[tauri::command]
pub async fn prewarm_fork_shaders(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let game_running = state.is_launching.load(Ordering::SeqCst)
        || state.game_pid.lock().ok().and_then(|g| *g).is_some();
    if game_running {
        return Err("Close GTA VI before prewarming shader cache.".to_string());
    }
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock error".to_string())?
        .clone();
    let game_exe = cfg
        .game_exe_path
        .as_ref()
        .ok_or_else(|| "Select game_scarlett_master.exe first.".to_string())?;
    let game_dir = game_exe
        .parent()
        .ok_or_else(|| "Could not determine GTA VI game directory.".to_string())?
        .to_path_buf();

    let forks = load_installed_forks(&state.paths);
    let fork = forks
        .into_iter()
        .find(|f| f.id == cfg.selected_fork_id)
        .ok_or_else(|| format!("Selected fork '{}' is not installed yet.", cfg.selected_fork_id))?;

    let caps = crate::pe_inspect::inspect_emulator_binary(&fork.exe_path)?;
    if !caps.supports_prepare_shaders {
        return Err(format!(
            "{} does not support offline 'prepare-shaders' prewarming.",
            fork.name
        ));
    }

    if crate::forks::fork_needs_runtime_provisioning(&state.paths, &fork) {
        let app_log = app.clone();
        let st_log = state.inner().clone();
        crate::forks::provision_fork_runtimes_if_needed(&state.paths, &fork, move |line| {
            st_log.push_log(&app_log, line);
        })
        .await?;
    }

    let plan = build_launch_plan(&state.paths, &cfg, &fork)?;
    let _ = app.emit(
        "download-progress",
        crate::api::DownloadProgress {
            key: "prewarm:shaders".to_string(),
            downloaded_bytes: 0,
            total_bytes: None,
            phase: "prewarming-shaders".to_string(),
        },
    );
    state.push_log(
        &app,
        format!(
            "[Shader Prewarm] Starting offline pipeline compile for {} ({})...",
            fork.name,
            game_dir.display()
        ),
    );

    let mut cmd = tokio::process::Command::new(&plan.exe_path);
    cmd.arg("prepare-shaders")
        .arg(&game_dir)
        .arg("--pipelines")
        .current_dir(&plan.working_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &plan.env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }

    state.prewarm_cancelled.store(false, Ordering::SeqCst);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed starting shader prewarm: {e}"))?;
    if let Ok(mut pp) = state.prewarm_pid.lock() {
        *pp = child.id();
    }

    if let Some(stdout) = child.stdout.take() {
        let app_out = app.clone();
        let st_out = state.inner().clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if !line.trim().is_empty() {
                    st_out.push_log(&app_out, format!("[prewarm] {line}"));
                }
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app_err = app.clone();
        let st_err = state.inner().clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if !line.trim().is_empty() {
                    st_err.push_log(&app_err, format!("[prewarm:err] {line}"));
                }
            }
        });
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Shader prewarm wait failed: {e}"))?;
    if let Ok(mut pp) = state.prewarm_pid.lock() {
        *pp = None;
    }
    let was_cancelled = state.prewarm_cancelled.swap(false, Ordering::SeqCst);
    let _ = app.emit(
        "download-progress",
        crate::api::DownloadProgress {
            key: "prewarm:shaders".to_string(),
            downloaded_bytes: 0,
            total_bytes: None,
            phase: "done".to_string(),
        },
    );

    if was_cancelled {
        state.push_log(&app, "[Shader Prewarm] Cancelled by user.".to_string());
        return Err("Shader prewarm cancelled.".to_string());
    }
    if !status.success() {
        return Err(format!(
            "Shader prewarm exited with code {:?}",
            status.code()
        ));
    }

    state.push_log(
        &app,
        format!("[Shader Prewarm] Completed cleanly for {} ✓", fork.name),
    );
    Ok(format!("{} shader cache prewarmed successfully ✓", fork.name))
}

#[tauri::command]
pub fn cancel_active_download(state: State<'_, Arc<AppState>>) {
    state.download_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn cancel_prewarm_shaders(state: State<'_, Arc<AppState>>) -> Result<bool, String> {
    state.prewarm_cancelled.store(true, Ordering::SeqCst);
    let pid = state.prewarm_pid.lock().ok().and_then(|g| *g);
    if let Some(p) = pid {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = tokio::process::Command::new("taskkill")
                .args(["/PID", &p.to_string(), "/T", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .await;
        }
        if let Ok(mut g) = state.prewarm_pid.lock() {
            *g = None;
        }
        return Ok(true);
    }
    Ok(false)
}

#[tauri::command]
pub fn get_crash_history(state: State<'_, Arc<AppState>>) -> Vec<CrashHistoryEntry> {
    load_crash_history(&state.paths)
}

#[tauri::command]
pub fn clear_crash_history_entries(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    clear_crash_history(&state.paths)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadsCacheInfo {
    pub path: PathBuf,
    pub total_bytes: u64,
    pub file_count: usize,
}

#[tauri::command]
pub async fn get_downloads_cache_info(
    state: State<'_, Arc<AppState>>,
) -> Result<DownloadsCacheInfo, String> {
    let dl_dir = state.paths.downloads_dir.clone();
    tokio::task::spawn_blocking(move || {
        let mut total_bytes = 0u64;
        let mut file_count = 0usize;
        if let Ok(rd) = std::fs::read_dir(&dl_dir) {
            for entry in rd.filter_map(Result::ok) {
                if let Ok(m) = entry.metadata() {
                    if m.is_file() {
                        total_bytes = total_bytes.saturating_add(m.len());
                        file_count += 1;
                    }
                }
            }
        }
        DownloadsCacheInfo {
            path: dl_dir,
            total_bytes,
            file_count,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn clear_downloads_cache(
    state: State<'_, Arc<AppState>>,
) -> Result<ShaderCacheCleanResult, String> {
    let dl_dir = state.paths.downloads_dir.clone();
    tokio::task::spawn_blocking(move || {
        let mut freed_bytes = 0u64;
        let mut removed_files = 0usize;
        if let Ok(rd) = std::fs::read_dir(&dl_dir) {
            for entry in rd.filter_map(Result::ok) {
                let p = entry.path();
                if p.is_file() {
                    let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(&p).is_ok() {
                        freed_bytes = freed_bytes.saturating_add(len);
                        removed_files += 1;
                    }
                }
            }
        }
        ShaderCacheCleanResult {
            freed_bytes,
            removed_files,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForkConfigFileEntry {
    pub label: String,
    pub path: PathBuf,
}

#[tauri::command]
pub async fn list_fork_config_files(
    state: State<'_, Arc<AppState>>,
    fork_id: Option<String>,
) -> Result<Vec<ForkConfigFileEntry>, String> {
    let fid = fork_id.unwrap_or_else(|| {
        state
            .config
            .lock()
            .map(|c| c.selected_fork_id.clone())
            .unwrap_or_default()
    });
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let forks = load_installed_forks(&paths);
        let Some(fk) = forks.into_iter().find(|f| f.id == fid) else {
            return Vec::new();
        };
        let names = [
            "options.ini",
            "settings.ini",
            "victory-settings.txt",
            "darner-settings.txt",
            "leonida-settings.txt",
            "larp-settings.txt",
        ];
        let mut roots = vec![fk.root_dir.clone(), fk.bin_dir.clone()];
        if let Some(la) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            roots.push(la.join("victory"));
            roots.push(la.join("larp").join("data"));
        }
        if let Some(ad) = std::env::var_os("APPDATA").map(PathBuf::from) {
            roots.push(ad.join("GimzzyLarp").join("data"));
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for dir in roots {
            for fname in names {
                let p = dir.join(fname);
                if p.is_file() {
                    if let Ok(canon) = std::fs::canonicalize(&p) {
                        if seen.insert(canon.clone()) {
                            out.push(ForkConfigFileEntry {
                                label: format!("{fname} ({})", dir.file_name().and_then(|s| s.to_str()).unwrap_or("root")),
                                path: canon,
                            });
                        }
                    }
                }
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())
}

fn verify_owned_fork_config_path(state: &AppState, raw_path: &str) -> Result<PathBuf, String> {
    let target = std::fs::canonicalize(raw_path)
        .map_err(|e| format!("Fork config file not found: {e}"))?;
    let ext = target
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "ini" && ext != "txt" && ext != "toml" && ext != "cfg" {
        return Err("Only .ini/.txt/.toml/.cfg fork config files are editable.".to_string());
    }
    let mut allowed_roots = vec![state.paths.forks_dir.clone()];
    for fk in load_installed_forks(&state.paths) {
        allowed_roots.push(fk.root_dir);
        allowed_roots.push(fk.bin_dir);
    }
    if let Some(la) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        allowed_roots.push(la.join("victory"));
        allowed_roots.push(la.join("larp"));
    }
    if let Some(ad) = std::env::var_os("APPDATA").map(PathBuf::from) {
        allowed_roots.push(ad.join("GimzzyLarp"));
    }
    let is_allowed = allowed_roots.iter().any(|r| {
        std::fs::canonicalize(r)
            .map(|cr| target.starts_with(&cr))
            .unwrap_or(false)
    });
    if !is_allowed {
        return Err("Access denied: file is outside known emulator directories.".to_string());
    }
    Ok(target)
}

#[tauri::command]
pub fn read_fork_config_file(
    state: State<'_, Arc<AppState>>,
    config_path: String,
) -> Result<String, String> {
    let verified = verify_owned_fork_config_path(&state, &config_path)?;
    std::fs::read_to_string(&verified).map_err(|e| format!("Failed reading fork config: {e}"))
}

#[tauri::command]
pub fn save_fork_config_file(
    state: State<'_, Arc<AppState>>,
    config_path: String,
    content: String,
) -> Result<(), String> {
    let verified = verify_owned_fork_config_path(&state, &config_path)?;
    std::fs::write(&verified, content.as_bytes())
        .map_err(|e| format!("Failed saving fork config: {e}"))
}

#[tauri::command]
pub async fn add_defender_exclusions(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let paths_to_add = [
        state.paths.forks_dir.clone(),
        state.paths.mods_vault_dir.clone(),
        state.paths.local_dir.join("runtimes-cache"),
    ];
    tokio::task::spawn_blocking(move || {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let list_expr = paths_to_add
                .iter()
                .map(|p| format!("'{}'", p.to_string_lossy().replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(", ");
            let inner = format!("Add-MpPreference -ExclusionPath @({list_expr}) -ErrorAction Stop");
            let outer = format!(
                "$p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList @('-NoProfile','-NonInteractive','-Command', '{}'); exit $p.ExitCode",
                inner.replace('\'', "''")
            );
            let status = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &outer,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("Failed requesting UAC elevation: {e}"))?;
            if !status.success() {
                return Err("Administrator approval was canceled or Defender exclusion failed.".to_string());
            }
        }
        Ok("Windows Defender exclusions added for Forks, Mods Vault & Runtimes Cache ✓".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_and_unicode_old_exe_path_work() {
        assert!(is_remote_version_newer("1.0.1", "1.0.0"));
        assert!(is_remote_version_newer("v1.0.10", "1.0.2"));
        assert!(is_remote_version_newer("1.1.0", "1.0.9"));
        assert!(!is_remote_version_newer("1.0.1", "1.0.1"));
        assert!(!is_remote_version_newer("1.0.0", "1.0.1"));

        let tr_path = Path::new(r"C:\Emulatör\GTA6Repo-Launcher.exe");
        assert_eq!(
            sibling_old_exe_path(tr_path),
            PathBuf::from(r"C:\Emulatör\GTA6Repo-Launcher.exe.old")
        );
    }

    #[test]
    fn gpu_classifier_prefers_discrete_rtx_or_rx_over_igpu_and_skips_virtual_adapters() {
        let rtx = classify_gpu_adapter("NVIDIA GeForce RTX 4070 Laptop GPU", "NVIDIA");
        let ryzen_igpu = classify_gpu_adapter("AMD Radeon(TM) Graphics", "Advanced Micro Devices, Inc.");
        let radeon_rx = classify_gpu_adapter("AMD Radeon RX 7800 XT", "Advanced Micro Devices, Inc.");
        let intel_igpu = classify_gpu_adapter("Intel(R) Iris(R) Xe Graphics", "Intel Corporation");

        assert_eq!(rtx, Some(("nvidia", 4)));
        assert_eq!(radeon_rx, Some(("amd", 4)));
        assert_eq!(ryzen_igpu, Some(("amd", 2)));
        assert_eq!(intel_igpu, Some(("intel", 1)));
        assert!(rtx.unwrap().1 > ryzen_igpu.unwrap().1);
        assert!(radeon_rx.unwrap().1 > ryzen_igpu.unwrap().1);
        assert_eq!(classify_gpu_adapter("VMware SVGA 3D", "VMware, Inc."), None);
        assert_eq!(classify_gpu_adapter("Microsoft Remote Display Adapter", "Microsoft"), None);
        assert_eq!(
            format_display_driver_version("nvidia", "32.0.15.7242"),
            Some("572.42".to_string())
        );
        assert_eq!(
            format_display_driver_version("nvidia", "32.0.16.2140"),
            Some("621.40".to_string())
        );
    }
}
