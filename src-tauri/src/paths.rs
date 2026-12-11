use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ConsoleMode {
    SeriesX,
    SeriesS,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UpscalerMode {
    DlssQuality,
    DlssBalanced,
    DlssPerformance,
    DlssUltraPerf,
    Dlaa,
    Fsr,
    Off,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RayTracingMode {
    Full,
    Reduced,
    Off,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum GraphicsQuality {
    Default,
    Ultra,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameSettings {
    pub console: ConsoleMode,
    pub resolution: String,
    pub frame_rate: u32,
    pub upscaler: UpscalerMode,
    pub dlss_preset: String,
    pub frame_gen: u8,
    pub mfg_unlocker: bool,
    pub ray_tracing: RayTracingMode,
    pub graphics: GraphicsQuality,
    pub stream_budget_mb: Option<u32>,
    pub recording_threads: Option<u8>,
    pub keyboard_enabled: bool,
    pub shader_wait_full: bool,
    pub skip_intro: bool,
    pub fullscreen_borderless: bool,
    #[serde(default = "default_true")]
    pub depth_of_field: bool,
    #[serde(default = "default_true")]
    pub vignette: bool,
    #[serde(default = "default_true")]
    pub aim_vignette: bool,
    #[serde(default = "default_true")]
    pub dark_edges: bool,
    #[serde(default = "default_true")]
    pub heat_haze: bool,
    #[serde(default = "default_true")]
    pub high_cpu_priority: bool,
    #[serde(default)]
    pub custom_launch_args: String,
    #[serde(default)]
    pub custom_env_vars: String,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            console: ConsoleMode::SeriesX,
            resolution: "2560x1440".to_string(),
            frame_rate: 60,
            upscaler: UpscalerMode::DlssQuality,
            dlss_preset: String::new(),
            frame_gen: 0,
            mfg_unlocker: false,
            ray_tracing: RayTracingMode::Full,
            graphics: GraphicsQuality::Default,
            stream_budget_mb: None,
            recording_threads: None,
            keyboard_enabled: true,
            shader_wait_full: true,
            skip_intro: true,
            fullscreen_borderless: true,
            depth_of_field: true,
            vignette: true,
            aim_vignette: true,
            dark_edges: true,
            heat_haze: true,
            high_cpu_priority: true,
            custom_launch_args: String::new(),
            custom_env_vars: String::new(),
        }
    }
}

fn default_theme_light() -> String {
    "light".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LauncherConfig {
    pub language: String,
    #[serde(default = "default_theme_light")]
    pub theme: String,
    pub game_exe_path: Option<PathBuf>,
    pub selected_fork_id: String,
    pub shader_cache_dir: Option<PathBuf>,
    pub minimize_on_launch: bool,
    pub auto_check_updates: bool,
    pub api_key_override: Option<String>,
    pub forks_manifest_url: String,
    pub settings: GameSettings,
    /// Anonymous live-usage heartbeat (random install ID + version only).
    #[serde(default = "default_true")]
    pub telemetry_enabled: bool,
    /// Automatically snapshot active fork saves when game exits (rolling 5 kept).
    #[serde(default = "default_true")]
    pub auto_backup_saves_on_exit: bool,
    /// Capture in-game screenshots to Gallery when pressing F12 while GTA VI is focused.
    #[serde(default = "default_true")]
    pub f12_screenshot_enabled: bool,
    /// Broadcast live fork, active mod count, and gta6repo.com buttons to Discord Rich Presence.
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            language: "tr".to_string(),
            theme: "light".to_string(),
            game_exe_path: None,
            selected_fork_id: "gimzzy-larp".to_string(),
            shader_cache_dir: None,
            minimize_on_launch: false,
            auto_check_updates: true,
            api_key_override: None,
            forks_manifest_url: "https://gta6repo.com/launcher/forks.json".to_string(),
            settings: GameSettings::default(),
            telemetry_enabled: true,
            auto_backup_saves_on_exit: true,
            f12_screenshot_enabled: true,
            discord_rpc_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaytimeState {
    #[serde(default)]
    pub total_seconds: u64,
    #[serde(default)]
    pub per_fork_seconds: BTreeMap<String, u64>,
    #[serde(default)]
    pub sessions_count: u64,
    #[serde(default)]
    pub last_played_at: Option<u64>,
    #[serde(default)]
    pub last_session_seconds: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredAccountAuth {
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub enabled_slugs: Vec<String>,
    #[serde(default)]
    pub ordered_slugs: Vec<String>,
    #[serde(default)]
    pub created_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModProfilesState {
    #[serde(default)]
    pub active_profile_id: Option<String>,
    #[serde(default)]
    pub profiles: Vec<ModProfile>,
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub roaming_dir: PathBuf,
    pub local_dir: PathBuf,
    pub config_file: PathBuf,
    pub playtime_file: PathBuf,
    pub crash_history_file: PathBuf,
    pub account_auth_file: PathBuf,
    pub mod_profiles_file: PathBuf,
    pub forks_state_file: PathBuf,
    pub mods_state_file: PathBuf,
    pub active_mods_file: PathBuf,
    pub bindings_file: PathBuf,
    pub save_backups_dir: PathBuf,
    pub forks_dir: PathBuf,
    pub mods_vault_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub screenshots_dir: PathBuf,
    pub catalog_cache_file: PathBuf,
}

impl AppPaths {
    pub fn resolve_default() -> Result<Self, String> {
        let appdata = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "APPDATA environment variable not found".to_string())?;
        let localappdata = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| appdata.clone());
        Self::from_roots(
            appdata.join("GTA6RepoLauncher"),
            localappdata.join("GTA6RepoLauncher"),
        )
    }

    pub fn from_roots(roaming_dir: PathBuf, local_dir: PathBuf) -> Result<Self, String> {
        let save_backups_dir = roaming_dir.join("save-backups");
        let forks_dir = local_dir.join("forks");
        let mods_vault_dir = local_dir.join("mods");
        let downloads_dir = local_dir.join("downloads");
        let logs_dir = local_dir.join("logs");
        let screenshots_dir = local_dir.join("screenshots");

        for dir in [
            &roaming_dir,
            &local_dir,
            &save_backups_dir,
            &forks_dir,
            &mods_vault_dir,
            &downloads_dir,
            &logs_dir,
            &screenshots_dir,
        ] {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Failed creating directory {}: {e}", dir.display()))?;
        }

        Ok(Self {
            config_file: roaming_dir.join("config.json"),
            playtime_file: roaming_dir.join("playtime.json"),
            crash_history_file: roaming_dir.join("crash-history.json"),
            account_auth_file: roaming_dir.join("account-auth.json"),
            mod_profiles_file: roaming_dir.join("mod-profiles.json"),
            forks_state_file: roaming_dir.join("forks-state.json"),
            mods_state_file: roaming_dir.join("mods-state.json"),
            active_mods_file: roaming_dir.join("active-launch-mods.json"),
            bindings_file: roaming_dir.join("bindings.ini"),
            catalog_cache_file: local_dir.join("catalog-cache.json"),
            roaming_dir,
            local_dir,
            save_backups_dir,
            forks_dir,
            mods_vault_dir,
            downloads_dir,
            logs_dir,
            screenshots_dir,
        })
    }
}

static ATOMIC_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub fn sanitize_single_segment(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 128 || s == "." || s == ".." {
        return Err(format!("Invalid path segment: '{raw}'"));
    }
    if s.contains("..")
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        return Err(format!("Unsafe characters in path segment: '{raw}'"));
    }
    Ok(s.to_string())
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating parent {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| format!("JSON serialize error for {}: {e}", path.display()))?;
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state.json");
    let tmp_path = path.with_file_name(format!(".{fname}.{pid}.{seq}.tmp"));
    std::fs::write(&tmp_path, json.as_bytes())
        .map_err(|e| format!("Failed writing temp file {}: {e}", tmp_path.display()))?;
    std::fs::rename(&tmp_path, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("Failed renaming {} to {}: {e}", tmp_path.display(), path.display())
    })
}

pub fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<T>(&s).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_paths_creates_unicode_directories_and_persists_config_atomically() {
        let base = std::env::temp_dir().join(format!(
            "g6r_paths_Emulatör_Geçici_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("Roaming_Şğü"), base.join("Local_İöç"))
            .expect("create AppPaths");

        assert!(paths.roaming_dir.is_dir());
        assert!(paths.local_dir.is_dir());
        assert!(paths.forks_dir.is_dir());
        assert!(paths.mods_vault_dir.is_dir());
        assert!(paths.downloads_dir.is_dir());
        assert!(paths.logs_dir.is_dir());
        assert!(paths.save_backups_dir.is_dir());

        let mut cfg = LauncherConfig::default();
        cfg.game_exe_path = Some(PathBuf::from(r"C:\Emulatör\game\game_scarlett_master.exe"));
        cfg.settings.resolution = "3440x1440".to_string();

        write_json_atomic(&paths.config_file, &cfg).expect("write config atomically");
        let loaded: LauncherConfig = read_json_or_default(&paths.config_file);
        assert_eq!(loaded, cfg);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn sanitize_single_segment_and_concurrent_atomic_writes_succeed() {
        assert_eq!(sanitize_single_segment("gimzzy-larp_3.0").unwrap(), "gimzzy-larp_3.0");
        assert!(sanitize_single_segment("../evil").is_err());
        assert!(sanitize_single_segment("..").is_err());
        assert!(sanitize_single_segment("a/b").is_err());
        assert!(sanitize_single_segment(r"C:\Windows").is_err());

        let base = std::env::temp_dir().join(format!("g6r_conc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let target = base.join("shared.json");
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let p = target.clone();
                std::thread::spawn(move || {
                    let mut c = LauncherConfig::default();
                    c.selected_fork_id = format!("fork-{i}");
                    write_json_atomic(&p, &c).expect("concurrent atomic write");
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert!(target.is_file());
        let _ = std::fs::remove_dir_all(&base);
    }
}
