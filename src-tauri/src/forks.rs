use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::api::{DownloadProgress, Gta6RepoClient};
use crate::paths::{
    AppPaths, ConsoleMode, GraphicsQuality, LauncherConfig, RayTracingMode, UpscalerMode,
};
use crate::pe_inspect::ForkFamily;

pub const CODEBERG_RELEASES_API: &str =
    "https://codeberg.org/api/v1/repos/klkk/klk-launcher/releases?limit=50";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledForkRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub family: ForkFamily,
    pub gpu_vendor: String,
    pub root_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub exe_path: PathBuf,
    pub is_local_linked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForksStateFile {
    pub forks: Vec<InstalledForkRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForkCatalogEntry {
    pub id: String,
    #[serde(default)]
    pub category: Option<String>,
    pub name: String,
    pub description: String,
    pub gpu_vendor: String,
    pub family: ForkFamily,
    pub latest_version: String,
    pub download_url: Option<String>,
    pub asset_is_zip: bool,
    pub download_size_bytes: Option<u64>,
    pub sha256: Option<String>,
    pub installed_version: Option<String>,
    pub exe_path: Option<PathBuf>,
    pub is_local_linked: bool,
    pub is_installed: bool,
    pub update_available: bool,
    #[serde(default)]
    pub disk_usage_bytes: Option<u64>,
    #[serde(default)]
    pub last_used_epoch_secs: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ForkRecommendation {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub fork_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteForksManifest {
    pub forks: Vec<RemoteForkDescriptor>,
    #[serde(default)]
    pub recommendation: Option<ForkRecommendation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteForkDescriptor {
    pub id: String,
    #[serde(default)]
    pub category: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub gpu_vendor: String,
    pub family: ForkFamily,
    pub version: String,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default = "default_true")]
    pub asset_is_zip: bool,
    pub download_size_bytes: Option<u64>,
    pub sha256: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub exe_path: PathBuf,
    pub working_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub victory_settings_file: Option<(PathBuf, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum GameRunPhase {
    Idle,
    Starting,
    CompilingPipelines,
    Running,
    Exited,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStatusEvent {
    pub phase: GameRunPhase,
    pub fork_id: String,
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
    pub diagnostic: Option<String>,
}

pub fn load_installed_forks(paths: &AppPaths) -> Vec<InstalledForkRecord> {
    let state: ForksStateFile = crate::paths::read_json_or_default(&paths.forks_state_file);
    state
        .forks
        .into_iter()
        .filter(|f| f.exe_path.is_file())
        .collect()
}

pub const EMBEDDED_LOADER_WINMM_DLL: &[u8] =
    include_bytes!("../../target/embedded_winmm_loader.dll");

#[derive(Debug, Deserialize)]
struct GiteaAsset {
    name: String,
    #[serde(default)]
    size: u64,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GiteaRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    assets: Vec<GiteaAsset>,
}

fn classify_codeberg_tag(tag: &str) -> Option<(&'static str, &'static str, &'static str, &'static str, ForkFamily)> {
    let t = tag.to_ascii_lowercase();
    if t.starts_with("launcher-") {
        return None;
    }
    if t.starts_with("gimzzy-") {
        Some((
            "gimzzy-larp",
            "GimzzyLarp",
            "NVIDIA recommended Larp fork with built-in Ultrawide, DLSS/FSR FrameGen & MnK.",
            "nvidia",
            ForkFamily::Larp,
        ))
    } else if t.starts_with("trustno1-") || t.starts_with("darner-") {
        Some((
            "darner",
            "Darner",
            "Fast NVIDIA VIctory fork with Streamline DLSS 4 / FrameGen & raw MnK.",
            "nvidia",
            ForkFamily::Victory,
        ))
    } else if t.starts_with("mandy-") {
        Some((
            "mandy",
            "Mandy",
            "NVIDIA performance fork with Series X 1440p HUD scaling & pipeline book.",
            "nvidia",
            ForkFamily::Victory,
        ))
    } else if t.starts_with("larp-") || t.starts_with("cnf-") {
        Some((
            "larp",
            "Larp (CNF)",
            "Clean upstream Larp / CNF compatibility layer for NVIDIA GPUs.",
            "nvidia",
            ForkFamily::Larp,
        ))
    } else if t.starts_with("revictory-") {
        Some((
            "revictory",
            "ReVIctory (AMD)",
            "AMD Radeon RDNA compatibility fork with FSR 3 upscaling & frame generation.",
            "amd",
            ForkFamily::Victory,
        ))
    } else if t.starts_with("vesper-") {
        Some((
            "vesper",
            "Vesper (AMD)",
            "AMD Radeon compatibility fork built on VIctory.",
            "amd",
            ForkFamily::Victory,
        ))
    } else if t.starts_with("foxhound-") {
        Some((
            "foxhound",
            "Foxhound",
            "Experimental NVIDIA compatibility fork.",
            "nvidia",
            ForkFamily::Victory,
        ))
    } else {
        None
    }
}

fn strip_tag_version(tag: &str) -> String {
    for prefix in [
        "gimzzy-",
        "trustno1-v",
        "trustno1-",
        "darner-v",
        "darner-",
        "mandy-",
        "larp-",
        "revictory-",
        "vesper-",
        "foxhound-v",
        "foxhound-",
    ] {
        if let Some(rest) = tag.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    tag.to_string()
}

pub fn parse_codeberg_releases_into_catalog(releases_json: &str) -> Vec<ForkCatalogEntry> {
    let Ok(releases) = serde_json::from_str::<Vec<GiteaRelease>>(releases_json) else {
        return Vec::new();
    };
    let mut seen_ids = std::collections::BTreeSet::new();
    let mut out = Vec::new();

    for rel in releases {
        let Some((id, name, desc, vendor, family)) = classify_codeberg_tag(&rel.tag_name) else {
            continue;
        };
        if seen_ids.contains(id) {
            continue;
        }
        let binary_asset = rel.assets.iter().find(|a| {
            let n = a.name.to_ascii_lowercase();
            !n.contains("source")
                && !n.contains("-src")
                && (n.ends_with(".zip") || n.ends_with(".exe"))
        });
        let Some(asset) = binary_asset else {
            continue;
        };
        seen_ids.insert(id);
        let ver = strip_tag_version(&rel.tag_name);
        let _ = &rel.name;
        out.push(ForkCatalogEntry {
            id: id.to_string(),
            category: Some(name.to_string()),
            name: name.to_string(),
            description: desc.to_string(),
            gpu_vendor: vendor.to_string(),
            family,
            latest_version: ver,
            download_url: Some(asset.browser_download_url.clone()),
            asset_is_zip: asset.name.to_ascii_lowercase().ends_with(".zip"),
            download_size_bytes: if asset.size > 0 { Some(asset.size) } else { None },
            sha256: None,
            installed_version: None,
            exe_path: None,
            is_local_linked: false,
            is_installed: false,
            update_available: false,
            disk_usage_bytes: None,
            last_used_epoch_secs: None,
        });
    }
    out
}

fn compute_dir_size_bytes(dir: &Path, depth: usize) -> u64 {
    if depth > 8 || !dir.is_dir() {
        return 0;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut total: u64 = 0;
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                total = total.saturating_add(compute_dir_size_bytes(&p, depth + 1));
            }
        }
    }
    total
}

fn modified_epoch_secs(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

fn collect_candidate_exes_recursive(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    out: &mut Vec<(PathBuf, usize)>,
) {
    if depth > max_depth || !dir.is_dir() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if p.is_dir() {
            if name == ".git" || name == ".cargo" || name == "__macosx" || name == "src" {
                continue;
            }
            collect_candidate_exes_recursive(&p, depth + 1, max_depth, out);
        } else if p.is_file() && name.ends_with(".exe") {
            let excluded = [
                "launcher",
                "unins",
                "setup",
                "install",
                "vc_redist",
                "vcredist",
                "dxsetup",
                "crashpad",
                "updater",
                "nerr",
            ];
            if !excluded.iter().any(|bad| name.contains(bad)) {
                out.push((p, depth));
            }
        }
    }
}

fn resolve_effective_root_dir(base_root: &Path, bin_dir: &Path) -> PathBuf {
    let dir_name = bin_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if dir_name == "bin" {
        return bin_dir.parent().unwrap_or(base_root).to_path_buf();
    }
    if dir_name == "release" || dir_name == "diag" {
        if let Some(parent) = bin_dir.parent() {
            let parent_name = parent
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if parent_name == "target" {
                return parent.parent().unwrap_or(base_root).to_path_buf();
            }
        }
    }
    bin_dir.to_path_buf()
}

pub fn find_emulator_exe_in_folder(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut candidates = Vec::new();
    collect_candidate_exes_recursive(folder, 0, 4, &mut candidates);
    if candidates.is_empty() {
        return None;
    }

    let primary_stems = [
        "larp",
        "victory",
        "victory-amd",
        "darner",
        "mandy",
        "leonida",
        "vesper",
        "revictory",
        "jaxe",
        "vodka",
    ];

    let mut best: Option<((i64, u64), PathBuf)> = None;
    for (path, depth) in candidates {
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let parent_name = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let mut score: i64 = 0;
        if size >= 1024 {
            if let Ok(caps) = crate::pe_inspect::inspect_emulator_binary(&path) {
                if caps.has_emulator_markers {
                    score += 200;
                }
            } else {
                // Skip non-PE files masquerading as .exe when size >= 1KB
                continue;
            }
        }
        if primary_stems.iter().any(|&s| s == stem) {
            score += 45;
        }
        if parent_name == "bin" || parent_name == "release" || parent_name == "diag" {
            score += 20;
        }
        score -= (depth as i64) * 5;

        let rank = (score, size);
        if best.as_ref().map(|(b, _)| rank > *b).unwrap_or(true) {
            best = Some((rank, path));
        }
    }

    best.map(|(_, exe_path)| {
        let bin_dir = exe_path.parent().unwrap_or(folder).to_path_buf();
        (exe_path, bin_dir)
    })
}

fn save_installed_fork(paths: &AppPaths, record: InstalledForkRecord) -> Result<InstalledForkRecord, String> {
    let mut forks = load_installed_forks(paths);
    forks.retain(|f| f.id != record.id);
    forks.push(record.clone());
    crate::paths::write_json_atomic(&paths.forks_state_file, &ForksStateFile { forks })?;
    Ok(record)
}

fn gimzzy_autodetect_marker(paths: &AppPaths) -> PathBuf {
    paths.roaming_dir.join("autodetect-gimzzy-disabled")
}

/// Removes an installed fork.
/// - Downloaded forks (inside the launcher's forks folder): the folder is deleted from disk.
/// - Locally linked forks (user's own folder): only the link is removed; any mod/loader files the
///   launcher staged into that folder are cleaned up and the user's own files are left untouched.
/// Returns `true` when files were deleted from disk, `false` when only a link was removed.
pub fn remove_installed_fork(paths: &AppPaths, fork_id: &str) -> Result<bool, String> {
    let state: ForksStateFile = crate::paths::read_json_or_default(&paths.forks_state_file);
    let record = state
        .forks
        .iter()
        .find(|f| f.id == fork_id)
        .cloned()
        .ok_or_else(|| format!("Fork '{fork_id}' is not installed"))?;

    let mut deleted_files = false;
    if record.is_local_linked {
        if record.bin_dir.is_dir() {
            let _ = crate::mods::clean_all_staged_files(&record.bin_dir);
        }
        if record.id == "gimzzy-larp" {
            let _ = std::fs::write(gimzzy_autodetect_marker(paths), b"1");
        }
    } else if record.root_dir.exists() {
        let forks_root = std::fs::canonicalize(&paths.forks_dir)
            .map_err(|e| format!("Failed resolving forks folder: {e}"))?;
        let target = std::fs::canonicalize(&record.root_dir)
            .map_err(|e| format!("Failed resolving fork folder: {e}"))?;
        if target == forks_root || !target.starts_with(&forks_root) {
            return Err(format!(
                "Refusing to delete {} because it is outside the launcher forks folder",
                record.root_dir.display()
            ));
        }
        std::fs::remove_dir_all(&target).map_err(|e| {
            format!(
                "Failed deleting {} (close the emulator if it is running): {e}",
                target.display()
            )
        })?;
        deleted_files = true;
        // Remove the now-empty forks/<id>/ parent folder if nothing else is left
        if let Some(parent) = target.parent() {
            if parent != forks_root.as_path() {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }

    let remaining: Vec<InstalledForkRecord> =
        state.forks.into_iter().filter(|f| f.id != fork_id).collect();
    crate::paths::write_json_atomic(&paths.forks_state_file, &ForksStateFile { forks: remaining })?;
    Ok(deleted_files)
}

pub fn auto_detect_local_forks(paths: &AppPaths) -> Vec<InstalledForkRecord> {
    let mut current = load_installed_forks(paths);
    if !current.iter().any(|f| f.id == "gimzzy-larp") && !gimzzy_autodetect_marker(paths).exists() {
        let candidates = [
            PathBuf::from(r"C:\Emulatör\GimzzyLarpv3"),
            PathBuf::from("GimzzyLarpv3"),
            PathBuf::from(r"..\GimzzyLarpv3"),
        ];
        for cand in candidates {
            if let Some((exe_path, bin_dir)) = find_emulator_exe_in_folder(&cand) {
                let rec = InstalledForkRecord {
                    id: "gimzzy-larp".to_string(),
                    name: "GimzzyLarp".to_string(),
                    version: "3.0.0".to_string(),
                    family: ForkFamily::Larp,
                    gpu_vendor: "nvidia".to_string(),
                    root_dir: cand,
                    bin_dir,
                    exe_path,
                    is_local_linked: true,
                };
                if save_installed_fork(paths, rec).is_ok() {
                    current = load_installed_forks(paths);
                }
                break;
            }
        }
    }
    current
}

pub fn link_local_fork_folder(
    paths: &AppPaths,
    folder: &Path,
    custom_name: Option<String>,
) -> Result<InstalledForkRecord, String> {
    let root = if folder.is_file() {
        folder
            .parent()
            .ok_or_else(|| "Invalid executable path".to_string())?
            .to_path_buf()
    } else {
        folder.to_path_buf()
    };
    let (exe_path, bin_dir) = if folder.is_file() {
        (folder.to_path_buf(), root.clone())
    } else {
        find_emulator_exe_in_folder(&root)
            .ok_or_else(|| format!("No emulator executable found inside {}", root.display()))?
    };
    let family = crate::pe_inspect::detect_fork_family_from_exe(&exe_path)?;
    let folder_name = root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-fork");
    let display_name = custom_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| folder_name.to_string());
    let slug: String = display_name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    let id = if slug.contains("gimzzy") {
        "gimzzy-larp".to_string()
    } else if slug.is_empty() {
        "custom-fork".to_string()
    } else {
        format!("local-{slug}")
    };
    let gpu_vendor = if slug.contains("revictory") || slug.contains("vesper") {
        "amd"
    } else {
        "nvidia"
    };

    let actual_root = resolve_effective_root_dir(&root, &bin_dir);

    save_installed_fork(
        paths,
        InstalledForkRecord {
            id,
            name: display_name,
            version: "local".to_string(),
            family,
            gpu_vendor: gpu_vendor.to_string(),
            root_dir: actual_root,
            bin_dir,
            exe_path,
            is_local_linked: true,
        },
    )
}

pub fn infer_fork_meta_from_zip_path(zip_path: &Path) -> (String, String, String, String) {
    let stem = zip_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-fork");
    let lc = stem.to_ascii_lowercase();

    let extract_ver = |s: &str| -> String {
        if let Some(pos) = s.find(|c: char| c.is_ascii_digit()) {
            let candidate: String = s[pos..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let trimmed = candidate.trim_matches('.');
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        "imported".to_string()
    };

    if lc.contains("gimzzy") {
        ("gimzzy-larp".to_string(), "GimzzyLarp".to_string(), extract_ver(&lc), "nvidia".to_string())
    } else if lc.contains("revictory") {
        ("revictory".to_string(), "ReVIctory (AMD)".to_string(), extract_ver(&lc), "amd".to_string())
    } else if lc.contains("vesper") {
        ("vesper".to_string(), "Vesper (AMD)".to_string(), extract_ver(&lc), "amd".to_string())
    } else if lc.contains("darner") || lc.contains("trustno1") {
        ("darner".to_string(), "Darner".to_string(), extract_ver(&lc), "nvidia".to_string())
    } else if lc.contains("mandy") {
        ("mandy".to_string(), "Mandy".to_string(), extract_ver(&lc), "nvidia".to_string())
    } else if lc.contains("foxhound") {
        ("foxhound".to_string(), "Foxhound".to_string(), extract_ver(&lc), "nvidia".to_string())
    } else if lc.contains("larp") || lc.contains("cnf") {
        ("larp".to_string(), "Larp (CNF)".to_string(), extract_ver(&lc), "nvidia".to_string())
    } else {
        let safe_id: String = lc
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        (
            if safe_id.is_empty() { "imported-fork".to_string() } else { format!("zip-{safe_id}") },
            stem.to_string(),
            extract_ver(&lc),
            "nvidia".to_string(),
        )
    }
}

pub fn import_fork_zip(
    paths: &AppPaths,
    zip_path: &Path,
    fork_id: &str,
    fork_name: &str,
    version: &str,
    gpu_vendor: &str,
) -> Result<InstalledForkRecord, String> {
    let safe_fork_id = crate::paths::sanitize_single_segment(fork_id)?;
    let safe_version = crate::paths::sanitize_single_segment(version)?;
    let dest = paths.forks_dir.join(&safe_fork_id).join(&safe_version);
    if dest.exists() {
        let _ = std::fs::remove_dir_all(&dest);
    }
    crate::mods::extract_zip_safely(zip_path, &dest)?;

    // Unwrap single top-level folder if archive had one (e.g. `d/` in GimzzyLarpV3.0.0.zip)
    let mut root_dir = dest.clone();
    if let Ok(rd) = std::fs::read_dir(&root_dir) {
        let items: Vec<std::fs::DirEntry> = rd.filter_map(Result::ok).collect();
        if items.len() == 1 && items[0].path().is_dir() {
            let sub_name = items[0].file_name().to_string_lossy().to_ascii_lowercase();
            if sub_name != "bin" {
                root_dir = items[0].path();
            }
        }
    }

    let (exe_path, bin_dir) = find_emulator_exe_in_folder(&root_dir).ok_or_else(|| {
        format!(
            "Extracted fork archive {} did not contain a valid emulator .exe",
            zip_path.display()
        )
    })?;
    let effective_root = resolve_effective_root_dir(&root_dir, &bin_dir);
    let family = crate::pe_inspect::detect_fork_family_from_exe(&exe_path)?;

    save_installed_fork(
        paths,
        InstalledForkRecord {
            id: safe_fork_id,
            name: fork_name.to_string(),
            version: safe_version,
            family,
            gpu_vendor: gpu_vendor.to_string(),
            root_dir: effective_root,
            bin_dir,
            exe_path,
            is_local_linked: false,
        },
    )
}

pub async fn resolve_fork_catalog(
    paths: &AppPaths,
    client: &Gta6RepoClient,
    manifest_url: &str,
) -> Vec<ForkCatalogEntry> {
    let installed = auto_detect_local_forks(paths);
    let mut result: Vec<ForkCatalogEntry> = Vec::new();
    let mut used_remote_authoritative = false;

    // 1. Primary remote manifest (/launcher/forks.json) is authoritative when reachable & non-empty
    //    so deletions, edits, and ordering from the Admin panel take effect immediately.
    if !manifest_url.trim().is_empty() {
        if let Ok(Some(remote)) = client
            .fetch_optional_json::<RemoteForksManifest>(manifest_url.trim())
            .await
        {
            let rec_to_save = remote.recommendation.unwrap_or_default();
            let _ = crate::paths::write_json_atomic(
                &paths.local_dir.join("fork-recommendation.json"),
                &rec_to_save,
            );
            if !remote.forks.is_empty() {
                used_remote_authoritative = true;
                for rf in remote.forks {
                    result.push(ForkCatalogEntry {
                        id: rf.id,
                        category: rf.category.filter(|s| !s.trim().is_empty()),
                        name: rf.name,
                        description: rf.description,
                        gpu_vendor: rf.gpu_vendor,
                        family: rf.family,
                        latest_version: rf.version,
                        download_url: rf.download_url.filter(|s| !s.trim().is_empty()),
                        asset_is_zip: rf.asset_is_zip,
                        download_size_bytes: rf.download_size_bytes,
                        sha256: rf.sha256,
                        installed_version: None,
                        exe_path: None,
                        is_local_linked: false,
                        is_installed: false,
                        update_available: false,
                        disk_usage_bytes: None,
                        last_used_epoch_secs: None,
                    });
                }
            }
        }
    }

    // 2. Offline / fallback catalog if remote manifest is empty or unreachable
    if !used_remote_authoritative {
        let mut map: BTreeMap<String, ForkCatalogEntry> = BTreeMap::new();
        let defaults = [
            ("gimzzy-larp", "GimzzyLarp", "NVIDIA recommended Larp fork with Ultrawide, FrameGen & MnK.", "nvidia", ForkFamily::Larp, "3.0.0"),
            ("darner", "Darner", "Fast NVIDIA VIctory fork with Streamline DLSS 4 & FrameGen.", "nvidia", ForkFamily::Victory, "2026.12.02.02"),
            ("mandy", "Mandy", "NVIDIA performance fork with 1440p HUD scaling & pipeline book.", "nvidia", ForkFamily::Victory, "2026.12.04"),
            ("larp", "Larp (CNF)", "Clean upstream Larp / CNF compatibility layer for NVIDIA GPUs.", "nvidia", ForkFamily::Larp, "2026.12.05"),
            ("revictory", "ReVIctory (AMD)", "AMD Radeon RDNA compatibility fork with FSR 3.", "amd", ForkFamily::Victory, "2026.12.01"),
        ];
        for (id, name, desc, vendor, fam, ver) in defaults {
            map.insert(
                id.to_string(),
                ForkCatalogEntry {
                    id: id.to_string(),
                    category: Some(name.to_string()),
                    name: name.to_string(),
                    description: desc.to_string(),
                    gpu_vendor: vendor.to_string(),
                    family: fam,
                    latest_version: ver.to_string(),
                    download_url: None,
                    asset_is_zip: true,
                    download_size_bytes: None,
                    sha256: None,
                    installed_version: None,
                    exe_path: None,
                    is_local_linked: false,
                    is_installed: false,
                    update_available: false,
                    disk_usage_bytes: None,
                    last_used_epoch_secs: None,
                },
            );
        }

        if let Ok(Some(raw_val)) = client
            .fetch_optional_json::<serde_json::Value>(CODEBERG_RELEASES_API)
            .await
        {
            if let Ok(raw_str) = serde_json::to_string(&raw_val) {
                for entry in parse_codeberg_releases_into_catalog(&raw_str) {
                    map.insert(entry.id.clone(), entry);
                }
            }
        }

        let order = ["gimzzy-larp", "darner", "mandy", "larp", "revictory"];
        result = map.into_values().collect();
        result.sort_by_key(|e| {
            order
                .iter()
                .position(|&id| id == e.id)
                .unwrap_or(100)
        });
    }

    // 3. Overlay local installed state without resurrecting remote-removed forks
    for inst in installed {
        let dir_bytes = compute_dir_size_bytes(&inst.root_dir, 0);
        let used_secs = modified_epoch_secs(&inst.exe_path).or_else(|| modified_epoch_secs(&inst.root_dir));
        if let Some(entry) = result.iter_mut().find(|e| e.id == inst.id) {
            entry.update_available = !inst.is_local_linked
                && entry.download_url.is_some()
                && entry.latest_version != inst.version;
            entry.installed_version = Some(inst.version);
            entry.exe_path = Some(inst.exe_path);
            entry.is_local_linked = inst.is_local_linked;
            entry.is_installed = true;
            entry.disk_usage_bytes = Some(dir_bytes);
            entry.last_used_epoch_secs = used_secs;
        } else if inst.is_local_linked {
            result.push(ForkCatalogEntry {
                id: inst.id,
                category: None,
                name: inst.name,
                description: "Custom linked local emulator build.".to_string(),
                gpu_vendor: inst.gpu_vendor,
                family: inst.family,
                latest_version: inst.version.clone(),
                download_url: None,
                asset_is_zip: false,
                download_size_bytes: None,
                sha256: None,
                installed_version: Some(inst.version),
                exe_path: Some(inst.exe_path),
                is_local_linked: true,
                is_installed: true,
                update_available: false,
                disk_usage_bytes: Some(dir_bytes),
                last_used_epoch_secs: used_secs,
            });
        }
    }

    result
}

pub fn load_fork_recommendation(paths: &AppPaths) -> Option<ForkRecommendation> {
    let rec: ForkRecommendation =
        crate::paths::read_json_or_default(&paths.local_dir.join("fork-recommendation.json"));
    if rec.text.trim().is_empty() {
        None
    } else {
        Some(rec)
    }
}

pub async fn download_and_install_fork<F>(
    paths: &AppPaths,
    client: &Gta6RepoClient,
    entry: &ForkCatalogEntry,
    on_progress: F,
) -> Result<InstalledForkRecord, String>
where
    F: Fn(DownloadProgress) + Send + Sync,
{
    let url = entry
        .download_url
        .as_deref()
        .ok_or_else(|| format!("No remote download URL available for fork '{}'", entry.name))?;

    let safe_id = crate::paths::sanitize_single_segment(&entry.id)?;
    let safe_ver = crate::paths::sanitize_single_segment(&entry.latest_version)?;
    let ext = if entry.asset_is_zip { "zip" } else { "exe" };
    let dl_file = paths
        .downloads_dir
        .join(format!("{safe_id}-{safe_ver}.{ext}"));

    client
        .download_verified_file(
            url,
            &dl_file,
            entry.sha256.as_deref(),
            &format!("fork:{}", entry.id),
            &on_progress,
        )
        .await?;

    on_progress(DownloadProgress {
        key: format!("fork:{}", entry.id),
        downloaded_bytes: entry.download_size_bytes.unwrap_or(0),
        total_bytes: entry.download_size_bytes,
        phase: "extracting".to_string(),
    });

    let record = if entry.asset_is_zip {
        let r = import_fork_zip(
            paths,
            &dl_file,
            &safe_id,
            &entry.name,
            &safe_ver,
            &entry.gpu_vendor,
        );
        let _ = tokio::fs::remove_file(&dl_file).await;
        r?
    } else {
        let dest_dir = paths.forks_dir.join(&safe_id).join(&safe_ver);
        tokio::fs::create_dir_all(&dest_dir)
            .await
            .map_err(|e| format!("Failed creating fork folder {}: {e}", dest_dir.display()))?;
        let exe_name = format!("{safe_id}.exe");
        let exe_dest = dest_dir.join(&exe_name);
        if exe_dest.exists() {
            let _ = tokio::fs::remove_file(&exe_dest).await;
        }
        tokio::fs::rename(&dl_file, &exe_dest)
            .await
            .map_err(|e| format!("Failed moving fork binary {}: {e}", exe_dest.display()))?;
        let detected_family =
            crate::pe_inspect::detect_fork_family_from_exe(&exe_dest).unwrap_or(entry.family);
        save_installed_fork(
            paths,
            InstalledForkRecord {
                id: safe_id,
                name: entry.name.clone(),
                version: safe_ver,
                family: detected_family,
                gpu_vendor: entry.gpu_vendor.clone(),
                root_dir: dest_dir.clone(),
                bin_dir: dest_dir,
                exe_path: exe_dest,
                is_local_linked: false,
            },
        )?
    };

    if fork_needs_runtime_provisioning(paths, &record) {
        on_progress(DownloadProgress {
            key: format!("runtimes:{}", entry.id),
            downloaded_bytes: 0,
            total_bytes: None,
            phase: "downloading-runtimes".to_string(),
        });
        // Best-effort during install; launch_game also verifies & retries before boot
        let _ = provision_fork_runtimes_if_needed(paths, &record, |_| {}).await;
    }

    on_progress(DownloadProgress {
        key: format!("fork:{}", entry.id),
        downloaded_bytes: entry.download_size_bytes.unwrap_or(0),
        total_bytes: entry.download_size_bytes,
        phase: "done".to_string(),
    });

    Ok(record)
}

pub fn find_fork_script(fork: &InstalledForkRecord, script_name: &str) -> Option<PathBuf> {
    let mut candidates = vec![
        fork.bin_dir.join("scripts").join(script_name),
        fork.root_dir.join("scripts").join(script_name),
    ];
    if let Some(parent) = fork.bin_dir.parent() {
        candidates.push(parent.join("scripts").join(script_name));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn fork_has_d3d12_core(paths: &AppPaths, fork: &InstalledForkRecord) -> bool {
    if fork.bin_dir.join("D3D12").join("D3D12Core.dll").is_file()
        || fork.root_dir.join("D3D12").join("D3D12Core.dll").is_file()
        || fork.bin_dir.join("d3d12_original.dll").is_file()
    {
        return true;
    }
    if fork.family == ForkFamily::Victory {
        let victory_home = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| paths.local_dir.clone())
            .join("victory");
        if victory_home.join("D3D12").join("D3D12Core.dll").is_file()
            || victory_home
                .join("bin")
                .join("D3D12")
                .join("D3D12Core.dll")
                .is_file()
        {
            return true;
        }
    }
    false
}

pub fn fork_needs_runtime_provisioning(paths: &AppPaths, fork: &InstalledForkRecord) -> bool {
    let caps = crate::pe_inspect::inspect_emulator_binary(&fork.exe_path).ok();
    let needs_sdl3 = caps.as_ref().map(|c| c.needs_sdl3_dll).unwrap_or(false);
    let supports_get_d3d12 = caps.as_ref().map(|c| c.supports_get_d3d12).unwrap_or(false);

    if find_fork_script(fork, "get-runtimes.ps1").is_some() {
        let has_all = fork.bin_dir.join("D3D12").join("D3D12Core.dll").is_file()
            && (!needs_sdl3 || fork.bin_dir.join("SDL3.dll").is_file())
            && fork.bin_dir.join("dlss").join("nvngx_dlss.dll").is_file()
            && fork
                .bin_dir
                .join("streamline")
                .join("sl.interposer.dll")
                .is_file()
            && fork
                .bin_dir
                .join("fsr")
                .join("amd_fidelityfx_loader_dx12.dll")
                .is_file();
        return !has_all;
    }

    if find_fork_script(fork, "get-d3d12.ps1").is_some() || supports_get_d3d12 {
        if !fork_has_d3d12_core(paths, fork) {
            return true;
        }
    }

    if needs_sdl3
        && !fork.bin_dir.join("SDL3.dll").is_file()
        && !fork.root_dir.join("SDL3.dll").is_file()
    {
        return true;
    }

    false
}

async fn run_hidden_powershell_script<F>(
    script_path: &Path,
    extra_args: &[(&str, String)],
    working_dir: &Path,
    timeout_secs: u64,
    label: &str,
    on_log: &mut F,
) -> Result<(), String>
where
    F: FnMut(String) + Send,
{
    let mut cmd = tokio::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ]);
    cmd.arg(script_path);
    for (flag, val) in extra_args {
        cmd.arg(flag);
        cmd.arg(val);
    }
    cmd.current_dir(working_dir);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let out = tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), cmd.output())
        .await
        .map_err(|_| format!("{label} timed out after {timeout_secs}s"))?
        .map_err(|e| format!("Failed starting PowerShell for {label}: {e}"))?;

    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    for line in combined.lines().filter(|l| !l.trim().is_empty()) {
        on_log(format!("[{label}] {line}"));
    }
    if !out.status.success() {
        return Err(format!(
            "{label} exited with code {:?}",
            out.status.code()
        ));
    }
    Ok(())
}

fn try_copy_runtime_from_sibling_forks(
    paths: &AppPaths,
    target_fork: &InstalledForkRecord,
    rel_path: &Path,
) -> bool {
    let dest = target_fork.bin_dir.join(rel_path);
    if dest.is_file() {
        return true;
    }
    for other in load_installed_forks(paths) {
        if other.id == target_fork.id {
            continue;
        }
        for base in [&other.bin_dir, &other.root_dir] {
            let candidate = base.join(rel_path);
            if candidate.is_file() {
                if let Some(parent) = dest.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::copy(&candidate, &dest).is_ok() {
                    return true;
                }
            }
        }
    }
    false
}

/// Automatically provisions external GPL-omitted runtime DLLs (D3D12Core.dll, SDL3.dll,
/// DLSS, Streamline, MFG-Unlocker, FSR, XeSS) for clean-room forks like Vodka, Mandy, and Darner.
pub async fn provision_fork_runtimes_if_needed<F>(
    paths: &AppPaths,
    fork: &InstalledForkRecord,
    mut on_log: F,
) -> Result<bool, String>
where
    F: FnMut(String) + Send,
{
    if !fork_needs_runtime_provisioning(paths, fork) {
        return Ok(false);
    }

    // Fast-path: sync verified DLLs from shared multi-fork cache in <15ms (0 internet traffic)
    let synced = crate::runtimes::sync_cached_runtimes_to_fork(paths, fork);
    if synced > 0 && !fork_needs_runtime_provisioning(paths, fork) {
        on_log(format!(
            "[Auto-Setup] Synced {synced} SHA-256 verified runtime package(s) from shared Launcher cache into {}.",
            fork.name
        ));
        return Ok(true);
    }

    let caps = crate::pe_inspect::inspect_emulator_binary(&fork.exe_path).ok();
    let needs_sdl3 = caps.as_ref().map(|c| c.needs_sdl3_dll).unwrap_or(false);
    let supports_get_d3d12 = caps.as_ref().map(|c| c.supports_get_d3d12).unwrap_or(false);

    if let Some(get_runtimes_ps1) = find_fork_script(fork, "get-runtimes.ps1") {
        let script_root = get_runtimes_ps1
            .parent()
            .and_then(|p| p.parent())
            .unwrap_or(&fork.root_dir);
        on_log(format!(
            "[Auto-Setup] Downloading verified runtimes (D3D12 Agility SDK, SDL3, DLSS, Streamline, MFG, FSR, XeSS) for {}...",
            fork.name
        ));
        let dest_str = fork.bin_dir.to_string_lossy().to_string();
        if let Err(e) = run_hidden_powershell_script(
            &get_runtimes_ps1,
            &[("-Destination", dest_str)],
            script_root,
            180,
            "get-runtimes",
            &mut on_log,
        )
        .await
        {
            on_log(format!("[Auto-Setup] Warning from get-runtimes.ps1: {e}"));
        }
    } else if let Some(get_d3d12_ps1) = find_fork_script(fork, "get-d3d12.ps1") {
        let script_root = get_d3d12_ps1
            .parent()
            .and_then(|p| p.parent())
            .unwrap_or(&fork.root_dir);
        on_log(format!(
            "[Auto-Setup] Downloading Microsoft D3D12 Agility SDK for {}...",
            fork.name
        ));
        let d3d12_dest = fork.bin_dir.join("D3D12").to_string_lossy().to_string();
        if let Err(e) = run_hidden_powershell_script(
            &get_d3d12_ps1,
            &[("-To", d3d12_dest)],
            script_root,
            90,
            "get-d3d12",
            &mut on_log,
        )
        .await
        {
            on_log(format!("[Auto-Setup] Warning from get-d3d12.ps1: {e}"));
        }
        if fork.gpu_vendor != "amd" {
            if let Some(nv_ps1) = find_fork_script(fork, "get-nvidia-sdks.ps1") {
                if !script_root.join("nvidia-sdk").is_dir() {
                    let _ = run_hidden_powershell_script(
                        &nv_ps1,
                        &[],
                        script_root,
                        180,
                        "get-nvidia-sdks",
                        &mut on_log,
                    )
                    .await;
                }
            }
        } else if let Some(amd_ps1) = find_fork_script(fork, "get-amd-fidelityfx.ps1") {
            if !script_root.join("amd-sdk").is_dir() {
                let _ = run_hidden_powershell_script(
                    &amd_ps1,
                    &[],
                    script_root,
                    120,
                    "get-amd-fidelityfx",
                    &mut on_log,
                )
                .await;
            }
        }
    } else if supports_get_d3d12 && !fork_has_d3d12_core(paths, fork) {
        on_log(format!(
            "[Auto-Setup] Provisioning D3D12 Agility SDK via '{} get-d3d12'...",
            fork.exe_path.display()
        ));
        let mut cmd = tokio::process::Command::new(&fork.exe_path);
        cmd.arg("get-d3d12").current_dir(&fork.root_dir);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x0800_0000);
        }
        if let Ok(Ok(out)) =
            tokio::time::timeout(std::time::Duration::from_secs(35), cmd.output()).await
        {
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            for line in combined.lines().filter(|l| !l.trim().is_empty()) {
                on_log(format!("[get-d3d12] {line}"));
            }
        }
    }

    // Offline / mirror fallback: rescue D3D12Core.dll & SDL3.dll from another installed fork if still missing
    if !fork_has_d3d12_core(paths, fork) {
        if try_copy_runtime_from_sibling_forks(
            paths,
            fork,
            Path::new("D3D12").join("D3D12Core.dll").as_path(),
        ) {
            on_log("[Auto-Setup] Reused verified D3D12Core.dll from local sibling fork.".to_string());
        }
    }
    if needs_sdl3
        && !fork.bin_dir.join("SDL3.dll").is_file()
        && !fork.root_dir.join("SDL3.dll").is_file()
    {
        if try_copy_runtime_from_sibling_forks(paths, fork, Path::new("SDL3.dll")) {
            on_log("[Auto-Setup] Reused SDL3.dll from local sibling fork.".to_string());
        }
    }

    if needs_sdl3
        && !fork.bin_dir.join("SDL3.dll").is_file()
        && !fork.root_dir.join("SDL3.dll").is_file()
    {
        return Err(format!(
            "{} requires SDL3.dll & D3D12 Agility SDK runtimes, and automatic download could not complete. Check your internet connection and click Play again.",
            fork.name
        ));
    }
    if (find_fork_script(fork, "get-runtimes.ps1").is_some()
        || find_fork_script(fork, "get-d3d12.ps1").is_some())
        && !fork_has_d3d12_core(paths, fork)
    {
        return Err(format!(
            "{} requires Microsoft D3D12 Agility SDK (D3D12Core.dll), and automatic download could not complete. Check your internet connection and click Play again.",
            fork.name
        ));
    }

    // Harvest newly downloaded verified DLLs into shared multi-fork cache for instant future reuse
    let _ = crate::runtimes::sync_cached_runtimes_to_fork(paths, fork);

    Ok(true)
}

pub fn build_launch_plan(
    paths: &AppPaths,
    config: &LauncherConfig,
    fork: &InstalledForkRecord,
) -> Result<LaunchPlan, String> {
    let game_exe = config
        .game_exe_path
        .as_ref()
        .ok_or_else(|| "Select game_scarlett_master.exe first.".to_string())?;
    if !game_exe.is_file() {
        return Err(format!(
            "Game executable not found at {}",
            game_exe.display()
        ));
    }

    let s = &config.settings;
    let cache_dir = config
        .shader_cache_dir
        .clone()
        .unwrap_or_else(|| paths.local_dir.join("shader-cache").join(&fork.id));

    let real_caps = if fork.exe_path.is_file()
        && std::fs::metadata(&fork.exe_path)
            .map(|m| m.len() >= 1024)
            .unwrap_or(false)
    {
        crate::pe_inspect::inspect_emulator_binary(&fork.exe_path).ok()
    } else {
        None
    };

    let effective_family = real_caps
        .as_ref()
        .map(|c| c.family)
        .unwrap_or(fork.family);
    let allow_console_flag = real_caps
        .as_ref()
        .map(|c| c.supports_console_flag)
        .unwrap_or(true);
    let allow_stream_budget_flag = real_caps
        .as_ref()
        .map(|c| c.supports_stream_budget_flag)
        .unwrap_or(effective_family == ForkFamily::Larp);
    let custom_prefixes = real_caps
        .as_ref()
        .map(|c| c.custom_env_prefixes.clone())
        .unwrap_or_default();

    let mut args = vec![
        "run".to_string(),
        game_exe.to_string_lossy().to_string(),
        "--execute".to_string(),
    ];
    if s.console == ConsoleMode::SeriesS && allow_console_flag {
        args.push("--console".to_string());
        args.push("series-s".to_string());
    }
    if allow_stream_budget_flag {
        if let Some(mb) = s.stream_budget_mb {
            if mb > 0 {
                args.push("--stream-budget".to_string());
                args.push(mb.to_string());
            }
        }
    }
    if s.skip_intro {
        args.push("--".to_string());
        args.push("-skipToIIS".to_string());
    }

    let mut env = BTreeMap::new();
    let loader_log = paths.logs_dir.join("gta6repo-loader.log");
    env.insert(
        "GTA6REPO_ACTIVE_MODS".to_string(),
        paths.active_mods_file.to_string_lossy().to_string(),
    );
    env.insert(
        "GTA6REPO_LOADER_LOG".to_string(),
        loader_log.to_string_lossy().to_string(),
    );

    let installed_mods = crate::mods::load_installed_mods(paths);
    let overlay_owns_mfg = crate::mods::has_enabled_winmm_or_xemfg_overlay(&installed_mods);

    let mut victory_settings_file = None;

    match effective_family {
        ForkFamily::Larp => {
            let appdata = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| paths.roaming_dir.clone());
            let larp_data = appdata.join("GimzzyLarp").join("data");
            env.insert(
                "LARP_CACHE_DIR".to_string(),
                cache_dir.to_string_lossy().to_string(),
            );
            env.insert(
                "LARP_DATA_DIR".to_string(),
                larp_data.to_string_lossy().to_string(),
            );
            let larp_fps = match s.frame_rate {
                0..=34 => "30",
                35..=49 => "40",
                _ => "60",
            };
            env.insert("LARP_FRAME_RATE".to_string(), larp_fps.to_string());
            if !s.resolution.trim().is_empty() {
                env.insert("LARP_RESOLUTION".to_string(), s.resolution.trim().to_string());
            }
            match s.ray_tracing {
                RayTracingMode::Full => {}
                RayTracingMode::Reduced => {
                    env.insert("LARP_RAY_TRACING".to_string(), "reduced".to_string());
                }
                RayTracingMode::Off => {
                    env.insert("LARP_RAY_TRACING".to_string(), "off".to_string());
                }
            }
            if s.graphics == GraphicsQuality::Ultra {
                env.insert("LARP_GRAPHICS".to_string(), "ultra".to_string());
            }
            if !s.shader_wait_full {
                env.insert("LARP_PIPELINE_WAIT".to_string(), "0".to_string());
            }
            if let Some(threads) = s.recording_threads {
                if (5..=8).contains(&threads) {
                    env.insert("LARP_SUBRENDER_WORKERS".to_string(), threads.to_string());
                }
            }
            if s.keyboard_enabled && paths.bindings_file.is_file() {
                env.insert(
                    "LARP_MNK_BINDINGS".to_string(),
                    paths.bindings_file.to_string_lossy().to_string(),
                );
            }
            let dlss_dir = fork.bin_dir.join("dlss");
            if dlss_dir.is_dir() {
                env.insert(
                    "LARP_DLSS_PATH".to_string(),
                    dlss_dir.to_string_lossy().to_string(),
                );
            }
            let streamline_dir = fork.bin_dir.join("streamline");
            if streamline_dir.is_dir() {
                env.insert(
                    "LARP_STREAMLINE_DIR".to_string(),
                    streamline_dir.to_string_lossy().to_string(),
                );
            }
            let fsr_dir = fork.bin_dir.join("fsr");
            if fsr_dir.is_dir() {
                env.insert(
                    "LARP_FSR_PATH".to_string(),
                    fsr_dir.to_string_lossy().to_string(),
                );
            }
            let xess_dir = fork.bin_dir.join("xess");
            if xess_dir.is_dir() {
                env.insert(
                    "LARP_XESS_PATH".to_string(),
                    xess_dir.to_string_lossy().to_string(),
                );
            }
            let mfg_dll = fork.bin_dir.join("mfg").join("MFGUnlocker.dll");
            if !overlay_owns_mfg && (s.mfg_unlocker || s.frame_gen >= 2) && mfg_dll.is_file() {
                let mfg_path = mfg_dll.to_string_lossy().to_string();
                env.insert("LARP_MFG_UNLOCKER_DLL".to_string(), mfg_path.clone());
                env.insert("LARP_MFG_UNLOCKER".to_string(), mfg_path);
            }
            if !s.depth_of_field {
                env.insert("LARP_DEPTH_OF_FIELD".to_string(), "0".to_string());
            }
            if !s.vignette {
                env.insert("LARP_VIGNETTE".to_string(), "0".to_string());
            }
            if !s.aim_vignette {
                env.insert("LARP_AIM_VIGNETTE".to_string(), "0".to_string());
            }
            if !s.dark_edges {
                env.insert("LARP_DARK_EDGES".to_string(), "0".to_string());
            }
            if !s.heat_haze {
                env.insert("LARP_HEAT_HAZE".to_string(), "0".to_string());
            }
            if real_caps
                .as_ref()
                .map(|c| c.supports_larp_upscaler_env)
                .unwrap_or(false)
            {
                let dlaa_scale = if s.console == ConsoleMode::SeriesS {
                    "quality"
                } else {
                    "native"
                };
                let (upscaler_name, upscaler_scale) = match s.upscaler {
                    UpscalerMode::DlssQuality => ("dlss", Some("quality")),
                    UpscalerMode::DlssBalanced => ("dlss", Some("balanced")),
                    UpscalerMode::DlssPerformance => ("dlss", Some("performance")),
                    UpscalerMode::DlssUltraPerf => ("dlss", Some("ultra performance")),
                    UpscalerMode::Dlaa => ("dlss", Some(dlaa_scale)),
                    UpscalerMode::Fsr => ("fsr", Some("quality")),
                    UpscalerMode::Off => ("off", None),
                };
                env.insert("LARP_UPSCALER".to_string(), upscaler_name.to_string());
                if let Some(scale) = upscaler_scale {
                    env.insert("LARP_UPSCALER_SCALE".to_string(), scale.to_string());
                }
                let fg_mode = match s.frame_gen {
                    0 | 1 => "off",
                    2 => "2x",
                    3 => "3x",
                    _ => "4x",
                };
                env.insert("LARP_FRAME_GENERATION".to_string(), fg_mode.to_string());
                let fg_backend = if s.upscaler == UpscalerMode::Fsr {
                    "fsr"
                } else {
                    "dlss"
                };
                env.insert("LARP_FRAME_GENERATOR".to_string(), fg_backend.to_string());
                env.insert(
                    "LARP_DISPLAY_MODE".to_string(),
                    if s.fullscreen_borderless {
                        "borderless".to_string()
                    } else {
                        "windowed".to_string()
                    },
                );
            }
        }
        ForkFamily::Victory => {
            let localappdata = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| paths.local_dir.clone());
            let victory_home = localappdata.join("victory");
            env.insert(
                "VICTORY_HOME".to_string(),
                victory_home.to_string_lossy().to_string(),
            );
            env.insert(
                "VICTORY_CACHE_DIR".to_string(),
                cache_dir.to_string_lossy().to_string(),
            );

            let console_val = match s.console {
                ConsoleMode::SeriesX => "series-x",
                ConsoleMode::SeriesS => "series-s",
            };
            let res_val = if s.resolution.starts_with("3840") {
                "4k"
            } else if s.resolution.starts_with("1920") {
                "1080to1440"
            } else {
                "1440"
            };
            let dlss_val = match s.upscaler {
                UpscalerMode::DlssQuality => "quality",
                UpscalerMode::DlssBalanced => "balanced",
                UpscalerMode::DlssPerformance => "performance",
                UpscalerMode::DlssUltraPerf => "ultraperformance",
                UpscalerMode::Dlaa => "dlaa",
                UpscalerMode::Fsr | UpscalerMode::Off => "off",
            };
            let fg_type = if s.upscaler == UpscalerMode::Fsr { "fsr" } else { "auto" };

            let mut lines = vec![
                format!("VICTORY_MENU_CONSOLE={console_val}"),
                format!("VICTORY_MENU_RES={res_val}"),
                format!("VICTORY_MENU_DLSS={dlss_val}"),
                format!("VICTORY_DLSS_PRESET={}", s.dlss_preset),
                format!("VICTORY_MENU_FPS={}", s.frame_rate),
                format!("VICTORY_MENU_FRAMEGEN={}", s.frame_gen),
                format!("VICTORY_MENU_FG_TYPE={fg_type}"),
                format!(
                    "VICTORY_MFG_UNLOCKER={}",
                    if !overlay_owns_mfg && s.mfg_unlocker {
                        "1"
                    } else {
                        ""
                    }
                ),
                format!(
                    "VICTORY_FULLSCREEN={}",
                    if s.fullscreen_borderless { "1" } else { "" }
                ),
                format!("VICTORY_MNK={}", if s.keyboard_enabled { "1" } else { "" }),
                format!(
                    "VICTORY_BVH_BUILDER={}",
                    if s.ray_tracing == RayTracingMode::Off { "" } else { "1" }
                ),
            ];
            if !s.depth_of_field {
                env.insert("VICTORY_DEPTH_OF_FIELD".to_string(), "0".to_string());
            }
            if !s.vignette {
                env.insert("VICTORY_VIGNETTE".to_string(), "0".to_string());
            }
            if !s.aim_vignette {
                env.insert("VICTORY_AIM_VIGNETTE".to_string(), "0".to_string());
            }
            if !s.dark_edges {
                env.insert("VICTORY_DARK_EDGES".to_string(), "0".to_string());
            }
            if !s.heat_haze {
                env.insert("VICTORY_HEAT_HAZE".to_string(), "0".to_string());
            }
            lines.push(String::new());
            victory_settings_file = Some((
                victory_home.join("victory-settings.txt"),
                lines.join("\n"),
            ));
        }
    }

    // Mirror LARP_* / VICTORY_* environment variables to any custom fork prefix (e.g. JAXE_*, VESPER_*, LEONIDA_*)
    if !custom_prefixes.is_empty() {
        let base_pairs: Vec<(String, String)> = env
            .iter()
            .filter_map(|(k, v)| {
                k.strip_prefix("LARP_")
                    .or_else(|| k.strip_prefix("VICTORY_"))
                    .map(|suffix| (suffix.to_string(), v.clone()))
            })
            .collect();
        for prefix in &custom_prefixes {
            for (suffix, val) in &base_pairs {
                env.entry(format!("{prefix}_{suffix}"))
                    .or_insert_with(|| val.clone());
            }
        }
    }

    // Advanced custom CLI args & env vars from Settings
    if !s.custom_launch_args.trim().is_empty() {
        for tok in s.custom_launch_args.split_whitespace() {
            let clean = tok.trim_matches('"').trim();
            if !clean.is_empty() {
                args.push(clean.to_string());
            }
        }
    }
    if !s.custom_env_vars.trim().is_empty() {
        for line in s.custom_env_vars.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                if !key.is_empty() {
                    env.insert(key.to_string(), v.trim().to_string());
                }
            }
        }
    }

    Ok(LaunchPlan {
        exe_path: fork.exe_path.clone(),
        working_dir: fork.root_dir.clone(),
        bin_dir: fork.bin_dir.clone(),
        args,
        env,
        victory_settings_file,
    })
}

pub fn apply_high_perf_gpu_preference(exe_path: &Path) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences")
        .map_err(|e| format!("Failed opening DirectX GPU preferences registry: {e}"))?;
    let exe_str = exe_path.to_string_lossy().to_string();
    key.set_value(&exe_str, &"GpuPreference=2;")
        .map_err(|e| format!("Failed setting High Performance GPU preference: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShaderCacheForkStat {
    pub fork_id: String,
    pub bytes: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShaderCacheInfo {
    pub root_path: PathBuf,
    pub is_custom: bool,
    pub total_bytes: u64,
    pub file_count: usize,
    pub per_fork: Vec<ShaderCacheForkStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShaderCacheCleanResult {
    pub freed_bytes: u64,
    pub removed_files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CrashDiagnosis {
    pub exit_code: i32,
    pub exit_code_hex: String,
    pub fork_id: String,
    pub summary: String,
    pub suspected_mod_slug: Option<String>,
    pub suspected_mod_title: Option<String>,
    pub suspect_reason: Option<String>,
    pub suggest_fix_gpu: bool,
    pub suggest_clear_shader_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CrashHistoryEntry {
    pub timestamp_unix: u64,
    pub fork_id: String,
    pub exit_code: i32,
    pub exit_code_hex: String,
    pub summary: String,
    pub suspected_mod_title: Option<String>,
}

pub fn load_crash_history(paths: &AppPaths) -> Vec<CrashHistoryEntry> {
    crate::paths::read_json_or_default(&paths.crash_history_file)
}

pub fn append_crash_history(paths: &AppPaths, diag: &CrashDiagnosis) {
    let mut list = load_crash_history(paths);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    list.insert(
        0,
        CrashHistoryEntry {
            timestamp_unix: ts,
            fork_id: diag.fork_id.clone(),
            exit_code: diag.exit_code,
            exit_code_hex: diag.exit_code_hex.clone(),
            summary: diag.summary.clone(),
            suspected_mod_title: diag
                .suspected_mod_title
                .clone()
                .or_else(|| diag.suspected_mod_slug.clone()),
        },
    );
    list.truncate(25);
    let _ = crate::paths::write_json_atomic(&paths.crash_history_file, &list);
}

pub fn clear_crash_history(paths: &AppPaths) -> Result<(), String> {
    crate::paths::write_json_atomic(&paths.crash_history_file, &Vec::<CrashHistoryEntry>::new())
}

fn measure_dir_recursive(dir: &Path) -> (u64, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let mut total_bytes = 0u64;
    let mut files = 0usize;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        if p.is_dir() {
            let (b, c) = measure_dir_recursive(&p);
            total_bytes = total_bytes.saturating_add(b);
            files += c;
        } else if let Ok(meta) = entry.metadata() {
            total_bytes = total_bytes.saturating_add(meta.len());
            files += 1;
        }
    }
    (total_bytes, files)
}

fn validate_safe_custom_cache_dir(dir: &Path, game_exe: Option<&Path>) -> Result<(), String> {
    let comp_count = dir.components().count();
    if comp_count < 4 {
        return Err(format!(
            "Refusing to clear unsafe top-level directory: {}",
            dir.display()
        ));
    }
    let lower = dir.to_string_lossy().to_ascii_lowercase();
    if lower.contains("\\windows") || lower.contains("\\program files") || lower.contains("\\system32") {
        return Err("Refusing to clear protected Windows directory.".to_string());
    }
    if let Some(exe) = game_exe {
        if let Some(game_dir) = exe.parent() {
            if dir == game_dir || game_dir.starts_with(dir) {
                return Err("Refusing to clear directory overlapping with GTA VI game folder.".to_string());
            }
        }
    }
    Ok(())
}

pub fn inspect_shader_cache(paths: &AppPaths, config: &LauncherConfig) -> ShaderCacheInfo {
    if let Some(ref custom) = config.shader_cache_dir {
        let (total_bytes, file_count) = measure_dir_recursive(custom);
        return ShaderCacheInfo {
            root_path: custom.clone(),
            is_custom: true,
            total_bytes,
            file_count,
            per_fork: Vec::new(),
        };
    }
    let root = paths.local_dir.join("shader-cache");
    let mut per_fork = Vec::new();
    let mut total_bytes = 0u64;
    let mut file_count = 0usize;
    if let Ok(rd) = std::fs::read_dir(&root) {
        for entry in rd.filter_map(Result::ok) {
            let p = entry.path();
            if p.is_dir() {
                let fid = entry.file_name().to_string_lossy().to_string();
                let (b, c) = measure_dir_recursive(&p);
                total_bytes = total_bytes.saturating_add(b);
                file_count += c;
                if c > 0 {
                    per_fork.push(ShaderCacheForkStat {
                        fork_id: fid,
                        bytes: b,
                        file_count: c,
                    });
                }
            } else if let Ok(meta) = entry.metadata() {
                total_bytes = total_bytes.saturating_add(meta.len());
                file_count += 1;
            }
        }
    }
    per_fork.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    ShaderCacheInfo {
        root_path: root,
        is_custom: false,
        total_bytes,
        file_count,
        per_fork,
    }
}

pub fn clean_shader_cache(
    paths: &AppPaths,
    config: &LauncherConfig,
    fork_id: Option<&str>,
) -> Result<ShaderCacheCleanResult, String> {
    if let Some(ref custom) = config.shader_cache_dir {
        validate_safe_custom_cache_dir(custom, config.game_exe_path.as_deref())?;
        if !custom.is_dir() {
            return Ok(ShaderCacheCleanResult {
                freed_bytes: 0,
                removed_files: 0,
            });
        }
        let (freed_bytes, removed_files) = measure_dir_recursive(custom);
        if let Ok(rd) = std::fs::read_dir(custom) {
            for entry in rd.filter_map(Result::ok) {
                let p = entry.path();
                if p.is_dir() {
                    let _ = std::fs::remove_dir_all(&p);
                } else {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        return Ok(ShaderCacheCleanResult {
            freed_bytes,
            removed_files,
        });
    }

    let root = paths.local_dir.join("shader-cache");
    if let Some(fid) = fork_id.map(str::trim).filter(|s| !s.is_empty()) {
        let safe_fid = crate::paths::sanitize_single_segment(fid)?;
        let target = root.join(&safe_fid);
        let (freed_bytes, removed_files) = measure_dir_recursive(&target);
        if target.is_dir() {
            std::fs::remove_dir_all(&target)
                .map_err(|e| format!("Failed clearing shader cache {}: {e}", target.display()))?;
        }
        let _ = std::fs::create_dir_all(&target);
        Ok(ShaderCacheCleanResult {
            freed_bytes,
            removed_files,
        })
    } else {
        let (freed_bytes, removed_files) = measure_dir_recursive(&root);
        if root.is_dir() {
            std::fs::remove_dir_all(&root)
                .map_err(|e| format!("Failed clearing shader cache {}: {e}", root.display()))?;
        }
        let _ = std::fs::create_dir_all(&root);
        Ok(ShaderCacheCleanResult {
            freed_bytes,
            removed_files,
        })
    }
}

pub fn analyze_crash_logs(
    exit_code: i32,
    fork_id: &str,
    was_compiling_shaders: bool,
    active_manifest: &gta6repo_loader::ActiveLaunchModsManifest,
    installed_mods: &[crate::mods::InstalledMod],
    loader_log: &str,
    game_lines: &[String],
) -> Option<CrashDiagnosis> {
    if exit_code == 0 {
        return None;
    }
    let u = exit_code as u32;
    let exit_code_hex = format!("0x{u:08X}");
    let summary = decode_exit_code(exit_code)
        .unwrap_or_else(|| format!("Abnormal process exit ({exit_code} / {exit_code_hex})"));

    let mut loaded_slugs: Vec<String> = Vec::new();
    let mut errored_slugs: Vec<(String, String)> = Vec::new();
    let loader_started = loader_log.contains("Universal Mod Chain-Loader: loading");

    for line in loader_log.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('[') {
            if let Some((slug_part, tail)) = rest.split_once(']') {
                let slug = slug_part.trim();
                let tail_trim = tail.trim();
                if tail_trim.starts_with("LOADED [") {
                    loaded_slugs.push(slug.to_string());
                } else if let Some(err_detail) = tail_trim.strip_prefix("ERROR") {
                    errored_slugs.push((
                        slug.to_string(),
                        err_detail.trim_start_matches(['—', '-', ' ']).to_string(),
                    ));
                }
            }
        }
    }

    let lookup_title = |slug: &str| -> String {
        installed_mods
            .iter()
            .find(|m| m.slug == slug)
            .map(|m| m.title.clone())
            .or_else(|| {
                active_manifest
                    .mods
                    .iter()
                    .find(|m| m.slug == slug)
                    .map(|m| m.title.clone())
            })
            .unwrap_or_else(|| slug.to_string())
    };

    let mut suspected_mod_slug: Option<String> = None;
    let mut suspect_reason: Option<String> = None;

    // 1. Check if a mod crashed synchronously inside DllMain / vise_plugin_init before writing LOADED/ERROR
    if loader_started && !active_manifest.mods.is_empty() {
        for entry in &active_manifest.mods {
            let did_finish = loaded_slugs.iter().any(|s| s == &entry.slug)
                || errored_slugs.iter().any(|(s, _)| s == &entry.slug);
            if !did_finish {
                suspected_mod_slug = Some(entry.slug.clone());
                suspect_reason = Some("dll-init-crash".to_string());
                break;
            }
        }
    }

    // 2. Explicit loader error
    if suspected_mod_slug.is_none() {
        if let Some((err_slug, _)) = errored_slugs.last() {
            suspected_mod_slug = Some(err_slug.clone());
            suspect_reason = Some("loader-error".to_string());
        }
    }

    // 3. DXGI / proxy overlay clash (-2147483645 / 0x80000003)
    if suspected_mod_slug.is_none() && (exit_code == -2147483645 || u == 0x80000003) {
        if let Some(ov_mod) = installed_mods.iter().find(|m| {
            m.enabled
                && m.overlay_files.iter().any(|f| {
                    let fl = f.to_ascii_lowercase();
                    fl.ends_with("dxgi.dll") || fl.ends_with("d3d12.dll") || fl.contains("xinput")
                })
        }) {
            suspected_mod_slug = Some(ov_mod.slug.clone());
            suspect_reason = Some("dxgi-overlay-clash".to_string());
        }
    }

    // 4. Memory fault / access violation -> last loaded native plugin is prime suspect
    if suspected_mod_slug.is_none() && (u == 0xC0000005 || !loaded_slugs.is_empty()) {
        if let Some(last_slug) = loaded_slugs.last() {
            // Only accuse last loaded plugin if it's not a pure GPU adapter error without mod fault
            if u != 0x887A0004 && u != 0x887A0006 {
                suspected_mod_slug = Some(last_slug.clone());
                suspect_reason = Some("last-loaded-plugin".to_string());
            }
        }
    }

    let suspected_mod_title = suspected_mod_slug.as_deref().map(lookup_title);
    let suggest_fix_gpu = u == 0x887A0004 || u == 0x887A0006 || exit_code == -1073740791;

    let recent_shader_activity = game_lines
        .iter()
        .rev()
        .take(15)
        .any(|l| {
            let lc = l.to_ascii_lowercase();
            lc.contains("shader") || lc.contains("pipeline") || lc.contains("dxil")
        });
    let suggest_clear_shader_cache =
        was_compiling_shaders || recent_shader_activity || suggest_fix_gpu;

    Some(CrashDiagnosis {
        exit_code,
        exit_code_hex,
        fork_id: fork_id.to_string(),
        summary,
        suspected_mod_slug,
        suspected_mod_title,
        suspect_reason,
        suggest_fix_gpu,
        suggest_clear_shader_cache,
    })
}

pub fn decode_exit_code(code: i32) -> Option<String> {
    if code == 0 {
        return None;
    }
    let u = code as u32;
    match (code, u) {
        (_, 0x887A0004) | (-1073740791, _) | (_, 0x887A0006) => Some(
            "DXGI GPU Error / Wrong Graphics Adapter (0x887A0004): Use 'Fix High-Performance GPU' in Settings, update your GPU driver, or lower Stream Budget if VRAM filled up.".to_string(),
        ),
        (-2147483645, _) | (_, 0x80000003) => Some(
            "Breakpoint / Conflicting DXGI Hook (-2147483645): An incompatible dxgi.dll (such as old VI-Ultrawide) clashed with built-in Ultrawide or Streamline.".to_string(),
        ),
        (_, 0xC0000005) => Some(
            "Access Violation (0xC0000005): Memory fault in emulator or native mod. Check Logs tab to see the last active mod or shader step.".to_string(),
        ),
        (_, 0xC0000135) => Some(
            "Missing System/Runtime DLL (0xC0000135): Required runtime file (SDL3.dll, D3D12Core.dll, or VC++ 2022 Redistributable) is missing.".to_string(),
        ),
        _ => Some(format!(
            "Process exited abnormally with code {code} (0x{u:08X}). Inspect the output log below for details."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_fork_deletes_downloaded_folder_but_only_unlinks_local_and_refuses_outside_paths() {
        let base = std::env::temp_dir().join(format!("g6r_fork_remove_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let mk = |id: &str, root: PathBuf, local: bool| InstalledForkRecord {
            id: id.to_string(),
            name: id.to_string(),
            version: "1.0".to_string(),
            family: ForkFamily::Larp,
            gpu_vendor: "nvidia".to_string(),
            bin_dir: root.clone(),
            exe_path: root.join("larp.exe"),
            root_dir: root,
            is_local_linked: local,
        };

        let downloaded_root = paths.forks_dir.join("darner").join("1.0");
        std::fs::create_dir_all(&downloaded_root).unwrap();
        std::fs::write(downloaded_root.join("larp.exe"), b"MZ").unwrap();

        let user_root = base.join("UserEmulatör");
        std::fs::create_dir_all(&user_root).unwrap();
        std::fs::write(user_root.join("larp.exe"), b"MZ").unwrap();

        let outside_root = base.join("NotOurs");
        std::fs::create_dir_all(&outside_root).unwrap();
        std::fs::write(outside_root.join("larp.exe"), b"MZ").unwrap();

        crate::paths::write_json_atomic(
            &paths.forks_state_file,
            &ForksStateFile {
                forks: vec![
                    mk("darner", downloaded_root.clone(), false),
                    mk("gimzzy-larp", user_root.clone(), true),
                    mk("evil", outside_root.clone(), false),
                ],
            },
        )
        .unwrap();

        assert!(remove_installed_fork(&paths, "darner").unwrap());
        assert!(!downloaded_root.exists());
        assert!(!paths.forks_dir.join("darner").exists());

        assert!(!remove_installed_fork(&paths, "gimzzy-larp").unwrap());
        assert!(user_root.join("larp.exe").is_file(), "user's own fork folder must never be deleted");
        assert!(gimzzy_autodetect_marker(&paths).exists());

        assert!(remove_installed_fork(&paths, "evil").is_err());
        assert!(outside_root.join("larp.exe").is_file());

        assert!(remove_installed_fork(&paths, "missing").is_err());
        let left: ForksStateFile = crate::paths::read_json_or_default(&paths.forks_state_file);
        assert_eq!(left.forks.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["evil"]);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn codeberg_releases_parser_extracts_all_major_forks_and_skips_source_zips() {
        let sample = r#"[
          {
            "tag_name": "launcher-v1.4.1",
            "name": "KLK Launcher 1.4.1",
            "assets": [{"name": "VIctoryLauncher-1.4.1.zip", "size": 5928767, "browser_download_url": "https://codeberg.org/x/VIctoryLauncher.zip"}]
          },
          {
            "tag_name": "gimzzy-2.0.0",
            "name": "GIMZZY 2.0.0",
            "assets": [
              {"name": "gimzzy-2.0.0-source.zip", "size": 9615967, "browser_download_url": "https://codeberg.org/x/gimzzy-src.zip"},
              {"name": "gimzzy-2.0.0.zip", "size": 163801818, "browser_download_url": "https://codeberg.org/x/gimzzy-2.0.0.zip"}
            ]
          },
          {
            "tag_name": "trustno1-v2026.12.02.02",
            "name": "Darner v2026.12.02.02",
            "assets": [
              {"name": "darner-v2026.12.02.02-source.zip", "size": 6492737, "browser_download_url": "https://codeberg.org/x/darner-src.zip"},
              {"name": "darner.exe", "size": 19731968, "browser_download_url": "https://codeberg.org/x/darner.exe"}
            ]
          },
          {
            "tag_name": "mandy-2026.12.04",
            "name": "Mandy 2026.12.04",
            "assets": [{"name": "mandy-2026.12.04.zip", "size": 7716492, "browser_download_url": "https://codeberg.org/x/mandy.zip"}]
          },
          {
            "tag_name": "larp-2026.12.05",
            "name": "Larp 2026.12.05",
            "assets": [{"name": "larp-2026.12.05.zip", "size": 127114543, "browser_download_url": "https://codeberg.org/x/larp.zip"}]
          },
          {
            "tag_name": "revictory-2026.12.01",
            "name": "ReVIctory 2026.12.01",
            "assets": [{"name": "revictory-2026.12.01.zip", "size": 116324433, "browser_download_url": "https://codeberg.org/x/revictory.zip"}]
          }
        ]"#;

        let catalog = parse_codeberg_releases_into_catalog(sample);
        assert_eq!(catalog.len(), 5);

        let gimzzy = catalog.iter().find(|c| c.id == "gimzzy-larp").expect("gimzzy");
        assert_eq!(gimzzy.download_url.as_deref(), Some("https://codeberg.org/x/gimzzy-2.0.0.zip"));
        assert!(gimzzy.asset_is_zip);
        assert_eq!(gimzzy.family, ForkFamily::Larp);

        let darner = catalog.iter().find(|c| c.id == "darner").expect("darner");
        assert_eq!(darner.download_url.as_deref(), Some("https://codeberg.org/x/darner.exe"));
        assert!(!darner.asset_is_zip);
        assert_eq!(darner.family, ForkFamily::Victory);

        let rev = catalog.iter().find(|c| c.id == "revictory").expect("revictory");
        assert_eq!(rev.gpu_vendor, "amd");
    }

    #[test]
    fn build_launch_plan_maps_unicode_paths_and_settings_for_larp_and_victory_families() {
        let base = std::env::temp_dir().join(format!("g6r_forks_Emulatör_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let fake_game = base.join("Emulatör_Oyun").join("game_scarlett_master.exe");
        std::fs::create_dir_all(fake_game.parent().unwrap()).unwrap();
        std::fs::write(&fake_game, b"MZ_GAME").unwrap();

        let mut cfg = LauncherConfig::default();
        cfg.game_exe_path = Some(fake_game.clone());
        cfg.settings.console = ConsoleMode::SeriesS;
        cfg.settings.resolution = "3440x1440".to_string();
        cfg.settings.frame_rate = 60;
        cfg.settings.ray_tracing = RayTracingMode::Reduced;
        cfg.settings.graphics = GraphicsQuality::Ultra;
        cfg.settings.stream_budget_mb = Some(4096);
        cfg.settings.skip_intro = true;
        cfg.settings.upscaler = UpscalerMode::DlssQuality;
        cfg.settings.frame_gen = 2;

        // 1. LarpFamily plan
        let larp_fork = InstalledForkRecord {
            id: "gimzzy-larp".to_string(),
            name: "GimzzyLarp".to_string(),
            version: "3.0.0".to_string(),
            family: ForkFamily::Larp,
            gpu_vendor: "nvidia".to_string(),
            root_dir: base.join("GimzzyLarpv3"),
            bin_dir: base.join("GimzzyLarpv3").join("bin"),
            exe_path: base.join("GimzzyLarpv3").join("bin").join("larp.exe"),
            is_local_linked: true,
        };
        let larp_plan = build_launch_plan(&paths, &cfg, &larp_fork).expect("larp plan");
        assert_eq!(
            larp_plan.args,
            vec![
                "run".to_string(),
                fake_game.to_string_lossy().to_string(),
                "--execute".to_string(),
                "--console".to_string(),
                "series-s".to_string(),
                "--stream-budget".to_string(),
                "4096".to_string(),
                "--".to_string(),
                "-skipToIIS".to_string(),
            ]
        );
        assert_eq!(larp_plan.env.get("LARP_RESOLUTION").map(String::as_str), Some("3440x1440"));
        assert_eq!(larp_plan.env.get("LARP_FRAME_RATE").map(String::as_str), Some("60"));
        assert_eq!(larp_plan.env.get("LARP_RAY_TRACING").map(String::as_str), Some("reduced"));
        assert_eq!(larp_plan.env.get("LARP_GRAPHICS").map(String::as_str), Some("ultra"));

        // 2. VictoryFamily plan
        let vic_fork = InstalledForkRecord {
            id: "darner".to_string(),
            name: "Darner".to_string(),
            version: "2026.12.02.02".to_string(),
            family: ForkFamily::Victory,
            gpu_vendor: "nvidia".to_string(),
            root_dir: base.join("darner"),
            bin_dir: base.join("darner"),
            exe_path: base.join("darner").join("darner.exe"),
            is_local_linked: false,
        };
        let vic_plan = build_launch_plan(&paths, &cfg, &vic_fork).expect("victory plan");
        let (_, settings_txt) = vic_plan.victory_settings_file.expect("victory settings txt");
        assert!(settings_txt.contains("VICTORY_MENU_CONSOLE=series-s"));
        assert!(settings_txt.contains("VICTORY_MENU_DLSS=quality"));
        assert!(settings_txt.contains("VICTORY_MENU_FRAMEGEN=2"));
        assert!(settings_txt.contains("VICTORY_MNK=1"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn exit_code_decoder_explains_gpu_hang_and_dxgi_clash() {
        let gpu_msg = decode_exit_code(0x887A0004u32 as i32).expect("0x887A0004");
        assert!(gpu_msg.to_ascii_lowercase().contains("gpu"));

        let dxgi_msg = decode_exit_code(-2147483645).expect("-2147483645");
        assert!(dxgi_msg.to_ascii_lowercase().contains("dxgi"));

        assert!(decode_exit_code(0).is_none());
        assert!(crate::pe_inspect::pe_exports_symbol(
            EMBEDDED_LOADER_WINMM_DLL,
            "timeBeginPeriod"
        ));
        assert!(crate::pe_inspect::pe_exports_symbol(
            EMBEDDED_LOADER_WINMM_DLL,
            "PlaySoundW"
        ));
    }

    #[test]
    fn victory_omits_stream_budget_and_fork_paths_reject_traversal_and_infer_zip_meta() {
        let base = std::env::temp_dir().join(format!("g6r_fork_fixes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let fake_game = base.join("game_scarlett_master.exe");
        std::fs::write(&fake_game, b"MZ_GAME").unwrap();

        let mut cfg = LauncherConfig::default();
        cfg.game_exe_path = Some(fake_game);
        cfg.settings.stream_budget_mb = Some(4096);
        cfg.settings.skip_intro = false;

        let vic_fork = InstalledForkRecord {
            id: "darner".to_string(),
            name: "Darner".to_string(),
            version: "2026.12.02.02".to_string(),
            family: ForkFamily::Victory,
            gpu_vendor: "nvidia".to_string(),
            root_dir: base.join("darner"),
            bin_dir: base.join("darner"),
            exe_path: base.join("darner").join("darner.exe"),
            is_local_linked: false,
        };
        let vic_plan = build_launch_plan(&paths, &cfg, &vic_fork).unwrap();
        assert!(!vic_plan.args.iter().any(|a| a == "--stream-budget"));
        assert!(!vic_plan.args.iter().any(|a| a == "--"));

        // Path traversal in fork_id or version must be rejected before touching disk
        let dummy_zip = base.join("dummy.zip");
        std::fs::write(&dummy_zip, b"not a zip").unwrap();
        assert!(import_fork_zip(&paths, &dummy_zip, "../evil", "Evil", "1.0", "nvidia").is_err());
        assert!(import_fork_zip(&paths, &dummy_zip, "darner", "../../evil", "1.0", "nvidia").is_err());

        // Zip filename inference detects ReVIctory AMD vs GimzzyLarp NVIDIA
        let (id1, name1, ver1, gpu1) = infer_fork_meta_from_zip_path(Path::new(r"C:\Downloads\revictory-2026.12.01.zip"));
        assert_eq!(id1, "revictory");
        assert_eq!(gpu1, "amd");
        assert_eq!(ver1, "2026.12.01");
        assert!(name1.contains("ReVIctory"));

        let (id2, _, ver2, gpu2) = infer_fork_meta_from_zip_path(Path::new(r"C:\Downloads\GimzzyLarpV3.0.0.zip"));
        assert_eq!(id2, "gimzzy-larp");
        assert_eq!(gpu2, "nvidia");
        assert_eq!(ver2, "3.0.0");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn shader_cache_cleaner_and_crash_doctor_pinpoint_culprit_mod_and_protect_unsafe_dirs() {
        let base = std::env::temp_dir().join(format!("g6r_crash_shader_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let larp_cache = paths.local_dir.join("shader-cache").join("gimzzy-larp");
        let darner_cache = paths.local_dir.join("shader-cache").join("darner");
        std::fs::create_dir_all(&larp_cache).unwrap();
        std::fs::create_dir_all(&darner_cache).unwrap();
        std::fs::write(larp_cache.join("pso_01.bin"), vec![1u8; 2048]).unwrap();
        std::fs::write(darner_cache.join("pso_02.bin"), vec![2u8; 1024]).unwrap();

        let cfg = LauncherConfig::default();
        let info = inspect_shader_cache(&paths, &cfg);
        assert_eq!(info.total_bytes, 3072);
        assert_eq!(info.file_count, 2);
        assert_eq!(info.per_fork.len(), 2);

        // Scoped clean removes only gimzzy-larp cache
        let cleaned_one = clean_shader_cache(&paths, &cfg, Some("gimzzy-larp")).unwrap();
        assert_eq!(cleaned_one.freed_bytes, 2048);
        assert_eq!(inspect_shader_cache(&paths, &cfg).total_bytes, 1024);

        //Unsafe top-level custom cache dir is rejected
        let mut unsafe_cfg = LauncherConfig::default();
        unsafe_cfg.shader_cache_dir = Some(PathBuf::from(r"C:\Windows"));
        assert!(clean_shader_cache(&paths, &unsafe_cfg, None).is_err());

        // Crash Doctor pinpoints mod-b crashing mid-DllMain initialization
        let manifest = gta6repo_loader::ActiveLaunchModsManifest {
            mods: vec![
                gta6repo_loader::ActiveModEntry {
                    slug: "true-kbm".to_string(),
                    title: "True KBM".to_string(),
                    dll_path: PathBuf::from("true_kbm.dll"),
                    call_vise_init: true,
                },
                gta6repo_loader::ActiveModEntry {
                    slug: "broken-trainer".to_string(),
                    title: "Broken Trainer".to_string(),
                    dll_path: PathBuf::from("broken.asi"),
                    call_vise_init: false,
                },
            ],
        };
        let loader_log = [
            "=== GTA6Repo Universal Mod Chain-Loader: loading 2 active mod(s) ===",
            "[true-kbm] LOADED [VISE v1.0] — True KBM v1.0 (true_kbm.dll)",
        ]
        .join("\n");
        let diag = analyze_crash_logs(
            0xC0000005u32 as i32,
            "gimzzy-larp",
            false,
            &manifest,
            &[],
            &loader_log,
            &["Translating pipeline #412...".to_string()],
        )
        .expect("crash diagnosis");
        assert_eq!(diag.suspected_mod_slug.as_deref(), Some("broken-trainer"));
        assert_eq!(diag.suspect_reason.as_deref(), Some("dll-init-crash"));
        assert!(diag.suggest_clear_shader_cache);
        assert!(!diag.suggest_fix_gpu);

        let gpu_diag = analyze_crash_logs(
            0x887A0004u32 as i32,
            "darner",
            false,
            &gta6repo_loader::ActiveLaunchModsManifest::default(),
            &[],
            "",
            &[],
        )
        .expect("gpu crash diagnosis");
        assert!(gpu_diag.suggest_fix_gpu);
        assert!(gpu_diag.suspected_mod_slug.is_none());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn universal_deep_exe_finder_and_binary_capability_probe_support_nested_and_custom_future_forks() {
        let base = std::env::temp_dir().join(format!("g6r_unifork_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let fake_game = base.join("game_scarlett_master.exe");
        std::fs::write(&fake_game, b"MZ_GAME").unwrap();

        // 1. Deep target/diag/leonida.exe (Mandy layout)
        let mandy_root = base.join("mandy_pkg");
        std::fs::create_dir_all(mandy_root.join("target").join("diag")).unwrap();
        let mut leonida_bytes = vec![b'M', b'Z'];
        leonida_bytes.extend_from_slice(&[0u8; 1200]);
        leonida_bytes.extend_from_slice(b"LEONIDA_CACHE_DIR VICTORY_ --execute");
        let leonida_exe = mandy_root.join("target").join("diag").join("leonida.exe");
        std::fs::write(&leonida_exe, &leonida_bytes).unwrap();

        let (found_mandy, mandy_bin) = find_emulator_exe_in_folder(&mandy_root).expect("find leonida");
        assert_eq!(found_mandy, leonida_exe);
        assert_eq!(resolve_effective_root_dir(&mandy_root, &mandy_bin), mandy_root);

        // 2. GUI wrapper (OceanDrive.exe) vs real emulator (victory.exe) in same folder
        let od_root = base.join("oceandrive_pkg");
        std::fs::create_dir_all(&od_root).unwrap();
        let mut gui_bytes = vec![b'M', b'Z'];
        gui_bytes.extend_from_slice(&[0u8; 2000]);
        std::fs::write(od_root.join("OceanDrive.exe"), &gui_bytes).unwrap();

        let mut vic_bytes = vec![b'M', b'Z'];
        vic_bytes.extend_from_slice(&[0u8; 2000]);
        vic_bytes.extend_from_slice(b"VICTORY_MENU_CONSOLE --execute get-d3d12");
        let od_vic_exe = od_root.join("victory.exe");
        std::fs::write(&od_vic_exe, &vic_bytes).unwrap();

        let (found_od, _) = find_emulator_exe_in_folder(&od_root).expect("find oceandrive victory.exe");
        assert_eq!(found_od, od_vic_exe, "must pick real emulator over GUI wrapper");

        // 3. Brand-new unknown future fork (`bin/futurex.exe`) with custom `FUTUREX_CACHE_DIR`
        //    and NO `--console` flag: must succeed without "Unrecognized family", omit `--console`,
        //    include `--stream-budget`, and mirror `LARP_*` env vars to `FUTUREX_*`!
        let fx_root = base.join("futurex_pkg");
        std::fs::create_dir_all(fx_root.join("bin")).unwrap();
        let mut fx_bytes = vec![b'M', b'Z'];
        fx_bytes.extend_from_slice(&[0u8; 1500]);
        fx_bytes.extend_from_slice(b"FUTUREX_CACHE_DIR FUTUREX_FRAME_RATE --execute --stream-budget");
        let fx_exe = fx_root.join("bin").join("futurex.exe");
        std::fs::write(&fx_exe, &fx_bytes).unwrap();

        let caps = crate::pe_inspect::inspect_emulator_binary(&fx_exe).expect("inspect futurex");
        assert_eq!(caps.family, ForkFamily::Larp);
        assert!(!caps.supports_console_flag);
        assert!(caps.supports_stream_budget_flag);
        assert_eq!(caps.custom_env_prefixes, vec!["FUTUREX".to_string()]);

        let mut cfg = LauncherConfig::default();
        cfg.game_exe_path = Some(fake_game);
        cfg.settings.console = ConsoleMode::SeriesS;
        cfg.settings.stream_budget_mb = Some(6144);
        cfg.settings.resolution = "2560x1440".to_string();

        let fx_rec = InstalledForkRecord {
            id: "futurex".to_string(),
            name: "FutureX".to_string(),
            version: "1.0.0".to_string(),
            family: caps.family,
            gpu_vendor: "amd".to_string(),
            root_dir: fx_root.clone(),
            bin_dir: fx_root.join("bin"),
            exe_path: fx_exe,
            is_local_linked: false,
        };
        let plan = build_launch_plan(&paths, &cfg, &fx_rec).expect("futurex launch plan");
        assert!(
            !plan.args.iter().any(|a| a == "--console"),
            "must omit --console when binary does not support it"
        );
        assert!(plan.args.iter().any(|a| a == "--stream-budget"));
        assert_eq!(
            plan.env.get("FUTUREX_RESOLUTION").map(String::as_str),
            Some("2560x1440")
        );
        assert!(plan.env.contains_key("FUTUREX_CACHE_DIR"));

        // 4. Vodka-style clean-GPL fork (`vodka.exe` + `scripts/get-runtimes.ps1` + clap `series-s` + `SDL3.dll` + `LARP_UPSCALER`)
        let vodka_root = base.join("vodka_pkg");
        std::fs::create_dir_all(vodka_root.join("scripts")).unwrap();
        std::fs::write(
            vodka_root.join("scripts").join("get-runtimes.ps1"),
            b"param([string]$Destination)",
        )
        .unwrap();
        let mut vodka_bytes = vec![b'M', b'Z'];
        vodka_bytes.extend_from_slice(&[0u8; 2000]);
        vodka_bytes.extend_from_slice(
            b"LARP_CACHE_DIR LARP_FRAME_RATE LARP_UPSCALER LARP_FRAME_GENERATION SDL3.dll series-s stream-budget --execute",
        );
        let vodka_exe = vodka_root.join("vodka.exe");
        std::fs::write(&vodka_exe, &vodka_bytes).unwrap();
        std::fs::write(vodka_root.join("vodka-launcher.exe"), &gui_bytes).unwrap();

        let (found_vodka, vodka_bin) =
            find_emulator_exe_in_folder(&vodka_root).expect("find vodka.exe over vodka-launcher.exe");
        assert_eq!(found_vodka, vodka_exe);
        assert_eq!(vodka_bin, vodka_root);

        let v_caps = crate::pe_inspect::inspect_emulator_binary(&vodka_exe).expect("inspect vodka");
        assert_eq!(v_caps.family, ForkFamily::Larp);
        assert!(v_caps.supports_console_flag, "clap series-s must enable --console");
        assert!(v_caps.supports_stream_budget_flag);
        assert!(v_caps.needs_sdl3_dll);
        assert!(v_caps.supports_larp_upscaler_env);

        let vodka_rec = InstalledForkRecord {
            id: "vodka3".to_string(),
            name: "Vodka".to_string(),
            version: "0.5.1".to_string(),
            family: v_caps.family,
            gpu_vendor: "nvidia".to_string(),
            root_dir: vodka_root.clone(),
            bin_dir: vodka_root.clone(),
            exe_path: vodka_exe,
            is_local_linked: false,
        };
        assert!(
            fork_needs_runtime_provisioning(&paths, &vodka_rec),
            "must detect missing SDL3.dll / D3D12Core.dll / DLSS / Streamline / FSR before get-runtimes.ps1 runs"
        );

        // Simulate post-get-runtimes.ps1 directory state
        for sub in ["D3D12", "dlss", "streamline", "mfg", "fsr", "xess"] {
            std::fs::create_dir_all(vodka_root.join(sub)).unwrap();
        }
        std::fs::write(vodka_root.join("SDL3.dll"), b"SDL3").unwrap();
        std::fs::write(vodka_root.join("D3D12").join("D3D12Core.dll"), b"D3D12").unwrap();
        std::fs::write(vodka_root.join("dlss").join("nvngx_dlss.dll"), b"DLSS").unwrap();
        std::fs::write(vodka_root.join("streamline").join("sl.interposer.dll"), b"SL").unwrap();
        std::fs::write(vodka_root.join("mfg").join("MFGUnlocker.dll"), b"MFG").unwrap();
        std::fs::write(
            vodka_root.join("fsr").join("amd_fidelityfx_loader_dx12.dll"),
            b"FSR",
        )
        .unwrap();
        assert!(
            !fork_needs_runtime_provisioning(&paths, &vodka_rec),
            "fast-path must skip get-runtimes.ps1 once all runtime DLLs are present"
        );

        cfg.settings.upscaler = UpscalerMode::DlssQuality;
        cfg.settings.frame_gen = 2;
        let v_plan = build_launch_plan(&paths, &cfg, &vodka_rec).expect("vodka launch plan");
        assert!(v_plan.args.windows(2).any(|w| w == ["--console", "series-s"]));
        assert!(v_plan.env.contains_key("LARP_DLSS_PATH"));
        assert!(v_plan.env.contains_key("LARP_STREAMLINE_DIR"));
        assert!(v_plan.env.contains_key("LARP_MFG_UNLOCKER"));
        assert!(v_plan.env.contains_key("LARP_FSR_PATH"));
        assert!(v_plan.env.contains_key("LARP_XESS_PATH"));
        assert_eq!(v_plan.env.get("LARP_UPSCALER").map(String::as_str), Some("dlss"));
        assert_eq!(
            v_plan.env.get("LARP_UPSCALER_SCALE").map(String::as_str),
            Some("quality")
        );
        assert_eq!(
            v_plan.env.get("LARP_FRAME_GENERATION").map(String::as_str),
            Some("2x")
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
