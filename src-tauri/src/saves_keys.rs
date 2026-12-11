use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::mods::{InstalledMod, load_installed_mods};
use crate::paths::{
    AppPaths, LauncherConfig, ModProfilesState, PlaytimeState, read_json_or_default,
    sanitize_single_segment, write_json_atomic,
};
use crate::pe_inspect::ForkFamily;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveLocationInfo {
    pub source_id: String,
    pub label: String,
    pub path: PathBuf,
    pub exists: bool,
    pub file_count: usize,
    pub last_modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveBackupEntry {
    pub id: String,
    pub label: String,
    pub created_at: String,
    pub path: PathBuf,
    pub file_count: usize,
    #[serde(default)]
    pub is_auto: bool,
    #[serde(default)]
    pub created_unix: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyBindingRow {
    pub output: String,
    pub keys: String,
    pub is_setting: bool,
}

const SETTING_KEYS: &[&str] = &[
    "sensitivity",
    "nativeaim",
    "inverty",
    "menumouse",
    "sprintmode",
];

fn count_files_recursive(dir: &Path) -> (usize, Option<std::time::SystemTime>) {
    if !dir.is_dir() {
        return (0, None);
    }
    let mut files = Vec::new();
    collect_files(dir, &mut files);
    let newest = files
        .iter()
        .filter_map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .max();
    (files.len(), newest)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            collect_files(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    if !src.is_dir() {
        return Err(format!("Source save folder does not exist: {}", src.display()));
    }
    std::fs::create_dir_all(dst)
        .map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;
    let mut files = Vec::new();
    collect_files(src, &mut files);
    let mut copied = 0usize;
    for f in files {
        let rel = f
            .strip_prefix(src)
            .map_err(|e| format!("Path strip error: {e}"))?;
        let target = dst.join(rel);
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p)
                .map_err(|e| format!("Failed creating {}: {e}", p.display()))?;
        }
        std::fs::copy(&f, &target)
            .map_err(|e| format!("Failed copying {} -> {}: {e}", f.display(), target.display()))?;
        copied += 1;
    }
    Ok(copied)
}

fn unix_secs_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn discover_save_locations() -> Vec<SaveLocationInfo> {
    let mut list = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        let gimzzy = appdata
            .join("GimzzyLarp")
            .join("data")
            .join("7952987A")
            .join("saves");
        let (cnt, mtime) = count_files_recursive(&gimzzy);
        list.push(SaveLocationInfo {
            source_id: "gimzzy-larp".to_string(),
            label: "GimzzyLarp / Larp v3 Saves (%APPDATA%)".to_string(),
            exists: gimzzy.is_dir(),
            path: gimzzy,
            file_count: cnt,
            last_modified: mtime.map(|t| format!("{t:?}")),
        });
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let vic = local
            .join("victory")
            .join("data")
            .join("7952987A")
            .join("saves");
        let (cnt, mtime) = count_files_recursive(&vic);
        list.push(SaveLocationInfo {
            source_id: "victory".to_string(),
            label: "Darner / Mandy / VIctory Saves (%LOCALAPPDATA%)".to_string(),
            exists: vic.is_dir(),
            path: vic,
            file_count: cnt,
            last_modified: mtime.map(|t| format!("{t:?}")),
        });
    }
    let legacy = PathBuf::from(r"C:\Emulatör\Gimzzy-Larp\data\7952987A\saves");
    if legacy.is_dir() {
        let (cnt, mtime) = count_files_recursive(&legacy);
        list.push(SaveLocationInfo {
            source_id: "legacy-gimzzy".to_string(),
            label: "Legacy Gimzzy-Larp Saves (C:\\Emulatör\\Gimzzy-Larp)".to_string(),
            exists: true,
            path: legacy,
            file_count: cnt,
            last_modified: mtime.map(|t| format!("{t:?}")),
        });
    }
    list
}

fn parse_leading_unix_secs(folder_id: &str) -> Option<u64> {
    folder_id
        .split_once('-')
        .and_then(|(prefix, _)| prefix.parse::<u64>().ok())
}

pub fn list_save_backups(paths: &AppPaths) -> Vec<SaveBackupEntry> {
    let Ok(rd) = std::fs::read_dir(&paths.save_backups_dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            let id = e.file_name().to_string_lossy().to_string();
            let (cnt, mtime) = count_files_recursive(&p);
            let is_auto = id.contains("-auto-exit-") || id.contains("-auto-before-");
            let created_unix = parse_leading_unix_secs(&id).or_else(|| {
                mtime.and_then(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .map(|d| d.as_secs())
                })
            });
            entries.push(SaveBackupEntry {
                label: id.clone(),
                id,
                created_at: created_unix
                    .map(|u| u.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                path: p,
                file_count: cnt,
                is_auto,
                created_unix,
            });
        }
    }
    entries.sort_by(|a, b| b.id.cmp(&a.id));
    entries
}

pub fn backup_saves(
    paths: &AppPaths,
    source_path: &Path,
    label: &str,
) -> Result<SaveBackupEntry, String> {
    if !source_path.is_dir() {
        return Err(format!("Save folder not found: {}", source_path.display()));
    }
    let clean_label: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let suffix = if clean_label.is_empty() {
        "backup"
    } else {
        &clean_label
    };
    let mut ts = unix_secs_now();
    let mut id = format!("{ts}-{suffix}");
    while paths.save_backups_dir.join(&id).exists() {
        ts += 1;
        id = format!("{ts}-{suffix}");
    }
    let dest = paths.save_backups_dir.join(&id);
    let file_count = copy_dir_recursive(source_path, &dest)?;
    let is_auto = id.contains("-auto-exit-") || id.contains("-auto-before-");
    Ok(SaveBackupEntry {
        id: id.clone(),
        label: if label.trim().is_empty() { id } else { label.trim().to_string() },
        created_at: ts.to_string(),
        path: dest,
        file_count,
        is_auto,
        created_unix: Some(ts),
    })
}

pub fn prune_auto_exit_backups(paths: &AppPaths, max_keep: usize) -> usize {
    let Ok(rd) = std::fs::read_dir(&paths.save_backups_dir) else {
        return 0;
    };
    let mut auto_dirs: Vec<(String, PathBuf)> = rd
        .filter_map(Result::ok)
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() {
                return None;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.contains("-auto-exit-") {
                Some((name, p))
            } else {
                None
            }
        })
        .collect();

    auto_dirs.sort_by(|a, b| b.0.cmp(&a.0));
    let mut removed = 0usize;
    for (_, old_dir) in auto_dirs.into_iter().skip(max_keep) {
        if std::fs::remove_dir_all(&old_dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn auto_backup_saves_from_locations(
    paths: &AppPaths,
    locations: &[SaveLocationInfo],
    family: ForkFamily,
    max_keep: usize,
) -> Result<Option<SaveBackupEntry>, String> {
    let preferred_ids: &[&str] = match family {
        ForkFamily::Larp => &["gimzzy-larp", "legacy-gimzzy", "victory"],
        ForkFamily::Victory => &["victory", "gimzzy-larp", "legacy-gimzzy"],
    };
    let mut chosen: Option<&SaveLocationInfo> = None;
    for pref in preferred_ids {
        if let Some(loc) = locations
            .iter()
            .find(|l| l.source_id == *pref && l.exists && l.file_count > 0)
        {
            chosen = Some(loc);
            break;
        }
    }
    if chosen.is_none() {
        chosen = locations.iter().find(|l| l.exists && l.file_count > 0);
    }
    let Some(loc) = chosen else {
        return Ok(None);
    };
    let label = format!("auto-exit-{}", loc.source_id);
    let entry = backup_saves(paths, &loc.path, &label)?;
    prune_auto_exit_backups(paths, max_keep);
    Ok(Some(entry))
}

pub fn auto_backup_saves_for_fork_exit(
    paths: &AppPaths,
    family: ForkFamily,
    max_keep: usize,
) -> Result<Option<SaveBackupEntry>, String> {
    let locations = discover_save_locations();
    auto_backup_saves_from_locations(paths, &locations, family, max_keep)
}

static PLAYTIME_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn load_playtime_state(paths: &AppPaths) -> PlaytimeState {
    read_json_or_default(&paths.playtime_file)
}

pub fn record_playtime_delta(
    paths: &AppPaths,
    fork_id: &str,
    delta_seconds: u64,
    final_session_total: Option<u64>,
) -> Result<PlaytimeState, String> {
    let _guard = PLAYTIME_LOCK
        .lock()
        .map_err(|_| "Playtime state lock poisoned".to_string())?;
    let mut st: PlaytimeState = read_json_or_default(&paths.playtime_file);
    if delta_seconds > 0 {
        st.total_seconds = st.total_seconds.saturating_add(delta_seconds);
        if !fork_id.trim().is_empty() {
            let entry = st.per_fork_seconds.entry(fork_id.trim().to_string()).or_insert(0);
            *entry = entry.saturating_add(delta_seconds);
        }
        st.last_played_at = Some(unix_secs_now());
    }
    if let Some(sess_secs) = final_session_total {
        st.sessions_count = st.sessions_count.saturating_add(1);
        st.last_session_seconds = sess_secs;
        st.last_played_at = Some(unix_secs_now());
    }
    write_json_atomic(&paths.playtime_file, &st)?;
    Ok(st)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SetupModRef {
    pub slug: String,
    pub title: String,
    pub version: String,
    pub version_id: Option<u64>,
    pub enabled: bool,
    pub load_order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SetupBackupManifest {
    pub format_version: u32,
    pub exported_unix: u64,
    pub launcher_version: String,
    pub repo_mods: Vec<SetupModRef>,
    pub save_sources: Vec<String>,
    pub total_save_files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SetupRestoreSummary {
    pub restored_save_files: usize,
    pub restored_profiles: usize,
    pub restored_mod_configs: usize,
    pub missing_repo_mods: Vec<SetupModRef>,
}

pub fn export_full_setup_zip_from_locations(
    paths: &AppPaths,
    locations: &[SaveLocationInfo],
    installed_mods: &[InstalledMod],
    dest_zip: &Path,
) -> Result<SetupBackupManifest, String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    if let Some(parent) = dest_zip.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    let out = std::fs::File::create(dest_zip)
        .map_err(|e| format!("Failed creating {}: {e}", dest_zip.display()))?;
    let mut zw = zip::ZipWriter::new(out);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    // 1. Pack core roaming files (NEVER pack account-auth.json!)
    for (arc_name, disk_path) in [
        ("config.json", &paths.config_file),
        ("mod-profiles.json", &paths.mod_profiles_file),
        ("playtime.json", &paths.playtime_file),
        ("bindings.ini", &paths.bindings_file),
    ] {
        if disk_path.is_file() {
            let bytes = std::fs::read(disk_path)
                .map_err(|e| format!("Failed reading {}: {e}", disk_path.display()))?;
            zw.start_file(arc_name, opts)
                .map_err(|e| format!("Zip write error ({arc_name}): {e}"))?;
            zw.write_all(&bytes)
                .map_err(|e| format!("Zip payload error ({arc_name}): {e}"))?;
        }
    }

    // 2. Pack customized mod .ini / .toml / .cfg files
    let mut repo_mods = Vec::new();
    for m in installed_mods {
        if !m.slug.starts_with("local-") {
            repo_mods.push(SetupModRef {
                slug: m.slug.clone(),
                title: m.title.clone(),
                version: m.version.clone(),
                version_id: m.version_id,
                enabled: m.enabled,
                load_order: m.load_order,
            });
        }
        for cfg_path in &m.config_files {
            if !cfg_path.is_file() {
                continue;
            }
            if let Ok(rel) = cfg_path.strip_prefix(&m.install_root) {
                let rel_slash = rel.to_string_lossy().replace('\\', "/");
                if rel_slash.is_empty() || rel_slash.contains("..") {
                    continue;
                }
                if let Ok(bytes) = std::fs::read(cfg_path) {
                    let entry_name = format!("mod-configs/{}/{rel_slash}", m.slug);
                    zw.start_file(&entry_name, opts)
                        .map_err(|e| format!("Zip write error: {e}"))?;
                    zw.write_all(&bytes)
                        .map_err(|e| format!("Zip payload error: {e}"))?;
                }
            }
        }
    }

    // 3. Pack all existing save folders across forks
    let mut save_sources = Vec::new();
    let mut total_save_files = 0usize;
    for loc in locations {
        if !loc.exists || !loc.path.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_files(&loc.path, &mut files);
        if files.is_empty() {
            continue;
        }
        save_sources.push(loc.source_id.clone());
        for f in files {
            if let Ok(rel) = f.strip_prefix(&loc.path) {
                let rel_slash = rel.to_string_lossy().replace('\\', "/");
                let bytes = std::fs::read(&f)
                    .map_err(|e| format!("Failed reading save {}: {e}", f.display()))?;
                let entry_name = format!("saves/{}/{rel_slash}", loc.source_id);
                zw.start_file(&entry_name, opts)
                    .map_err(|e| format!("Zip write error: {e}"))?;
                zw.write_all(&bytes)
                    .map_err(|e| format!("Zip payload error: {e}"))?;
                total_save_files += 1;
            }
        }
    }

    let manifest = SetupBackupManifest {
        format_version: 1,
        exported_unix: unix_secs_now(),
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        repo_mods,
        save_sources,
        total_save_files,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("Manifest serialize error: {e}"))?;
    zw.start_file("setup-manifest.json", opts)
        .map_err(|e| format!("Zip manifest write error: {e}"))?;
    zw.write_all(&manifest_bytes)
        .map_err(|e| format!("Zip manifest payload error: {e}"))?;

    zw.finish()
        .map_err(|e| format!("Failed finalizing setup backup zip: {e}"))?;
    Ok(manifest)
}

pub fn export_full_setup_zip(paths: &AppPaths, dest_zip: &Path) -> Result<SetupBackupManifest, String> {
    let locations = discover_save_locations();
    let mods = load_installed_mods(paths);
    export_full_setup_zip_from_locations(paths, &locations, &mods, dest_zip)
}

pub fn apply_pending_mod_configs_for_slug(paths: &AppPaths, slug: &str, install_root: &Path) -> usize {
    let Ok(safe_slug) = sanitize_single_segment(slug) else {
        return 0;
    };
    let pending_dir = paths
        .roaming_dir
        .join("pending-mod-configs")
        .join(&safe_slug);
    if !pending_dir.is_dir() || !install_root.is_dir() {
        return 0;
    }
    let copied = copy_dir_recursive(&pending_dir, install_root).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&pending_dir);
    copied
}

pub fn import_full_setup_zip_to_locations(
    paths: &AppPaths,
    locations: &[SaveLocationInfo],
    zip_path: &Path,
) -> Result<SetupRestoreSummary, String> {
    if !zip_path.is_file() {
        return Err(format!("Backup ZIP not found: {}", zip_path.display()));
    }
    let stage_dir = paths
        .downloads_dir
        .join(format!(".setup-import-{}-{}", std::process::id(), unix_secs_now()));
    struct StageGuard(PathBuf);
    impl Drop for StageGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _guard = StageGuard(stage_dir.clone());
    crate::mods::extract_zip_safely(zip_path, &stage_dir)?;

    let manifest_path = stage_dir.join("setup-manifest.json");
    if !manifest_path.is_file() {
        return Err("Invalid setup archive: missing setup-manifest.json.".to_string());
    }
    let manifest_raw = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Failed reading setup-manifest.json: {e}"))?;
    let manifest: SetupBackupManifest = serde_json::from_str(&manifest_raw)
        .map_err(|e| format!("Corrupt setup-manifest.json: {e}"))?;
    if manifest.format_version != 1 {
        return Err(format!(
            "Unsupported setup backup format v{} (update GTA6Repo Launcher first).",
            manifest.format_version
        ));
    }

    // 1. Restore config.json safely (keep local game_exe_path if imported path does not exist on this PC)
    let staged_cfg = stage_dir.join("config.json");
    if staged_cfg.is_file() {
        let cur_cfg: LauncherConfig = read_json_or_default(&paths.config_file);
        if let Ok(raw) = std::fs::read_to_string(&staged_cfg) {
            if let Ok(mut imported_cfg) = serde_json::from_str::<LauncherConfig>(&raw) {
                let imported_exe_ok = imported_cfg
                    .game_exe_path
                    .as_ref()
                    .map(|p| p.is_file())
                    .unwrap_or(false);
                if !imported_exe_ok {
                    imported_cfg.game_exe_path = cur_cfg.game_exe_path.filter(|p| p.is_file());
                }
                write_json_atomic(&paths.config_file, &imported_cfg)?;
            }
        }
    }

    // 2. Restore mod-profiles.json
    let mut restored_profiles = 0usize;
    let staged_profiles = stage_dir.join("mod-profiles.json");
    if staged_profiles.is_file() {
        if let Ok(raw) = std::fs::read_to_string(&staged_profiles) {
            if let Ok(prof_state) = serde_json::from_str::<ModProfilesState>(&raw) {
                restored_profiles = prof_state.profiles.len();
                write_json_atomic(&paths.mod_profiles_file, &prof_state)?;
            }
        }
    }

    // 3. Restore / merge playtime.json
    let staged_pt = stage_dir.join("playtime.json");
    if staged_pt.is_file() {
        if let Ok(raw) = std::fs::read_to_string(&staged_pt) {
            if let Ok(imported_pt) = serde_json::from_str::<PlaytimeState>(&raw) {
                let mut cur_pt: PlaytimeState = read_json_or_default(&paths.playtime_file);
                cur_pt.total_seconds = cur_pt.total_seconds.max(imported_pt.total_seconds);
                cur_pt.sessions_count = cur_pt.sessions_count.max(imported_pt.sessions_count);
                if cur_pt.last_played_at.unwrap_or(0) < imported_pt.last_played_at.unwrap_or(0) {
                    cur_pt.last_played_at = imported_pt.last_played_at;
                    cur_pt.last_session_seconds = imported_pt.last_session_seconds;
                }
                for (fk, secs) in imported_pt.per_fork_seconds {
                    let e = cur_pt.per_fork_seconds.entry(fk).or_insert(0);
                    *e = (*e).max(secs);
                }
                write_json_atomic(&paths.playtime_file, &cur_pt)?;
            }
        }
    }

    // 4. Restore bindings.ini
    let staged_bindings = stage_dir.join("bindings.ini");
    if staged_bindings.is_file() {
        let _ = std::fs::copy(&staged_bindings, &paths.bindings_file);
    }

    // 5. Restore saves/<source_id> with automatic pre-migration safety backup
    let mut restored_save_files = 0usize;
    let staged_saves_root = stage_dir.join("saves");
    if staged_saves_root.is_dir() {
        for loc in locations {
            let src_dir = staged_saves_root.join(&loc.source_id);
            if !src_dir.is_dir() {
                continue;
            }
            if loc.path.is_dir() && count_files_recursive(&loc.path).0 > 0 {
                let _ = backup_saves(
                    paths,
                    &loc.path,
                    &format!("auto-before-migration-{}", loc.source_id),
                );
            }
            restored_save_files += copy_dir_recursive(&src_dir, &loc.path)?;
        }
    }

    // 6. Restore mod-configs/<slug> for installed mods or stage for pending mods
    let installed_mods = load_installed_mods(paths);
    let mut restored_mod_configs = 0usize;
    let staged_mod_cfgs = stage_dir.join("mod-configs");
    if staged_mod_cfgs.is_dir() {
        if let Ok(rd) = std::fs::read_dir(&staged_mod_cfgs) {
            for entry in rd.filter_map(Result::ok) {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let raw_slug = entry.file_name().to_string_lossy().to_string();
                let Ok(safe_slug) = sanitize_single_segment(&raw_slug) else {
                    continue;
                };
                if let Some(inst) = installed_mods.iter().find(|m| m.slug == safe_slug) {
                    restored_mod_configs += copy_dir_recursive(&p, &inst.install_root).unwrap_or(0);
                } else {
                    let pending_dest = paths
                        .roaming_dir
                        .join("pending-mod-configs")
                        .join(&safe_slug);
                    restored_mod_configs += copy_dir_recursive(&p, &pending_dest).unwrap_or(0);
                }
            }
        }
    }

    let mut sorted_refs = manifest.repo_mods.clone();
    sorted_refs.sort_by_key(|r| r.load_order);
    let missing_repo_mods: Vec<SetupModRef> = sorted_refs
        .into_iter()
        .filter(|r| !installed_mods.iter().any(|im| im.slug == r.slug))
        .collect();

    Ok(SetupRestoreSummary {
        restored_save_files,
        restored_profiles,
        restored_mod_configs,
        missing_repo_mods,
    })
}

pub fn import_full_setup_zip(paths: &AppPaths, zip_path: &Path) -> Result<SetupRestoreSummary, String> {
    let locations = discover_save_locations();
    import_full_setup_zip_to_locations(paths, &locations, zip_path)
}

pub fn restore_save_backup(
    paths: &AppPaths,
    backup_zip_or_dir: &Path,
    target_save_dir: &Path,
) -> Result<(), String> {
    if target_save_dir.is_dir() && count_files_recursive(target_save_dir).0 > 0 {
        let _ = backup_saves(paths, target_save_dir, "auto-before-restore");
    }
    if backup_zip_or_dir.is_dir() {
        copy_dir_recursive(backup_zip_or_dir, target_save_dir)?;
        Ok(())
    } else if backup_zip_or_dir.is_file() {
        crate::mods::extract_zip_safely(backup_zip_or_dir, target_save_dir)
    } else {
        Err(format!(
            "Backup source does not exist: {}",
            backup_zip_or_dir.display()
        ))
    }
}

pub fn sync_saves_between(
    paths: &AppPaths,
    source_save_dir: &Path,
    target_save_dir: &Path,
) -> Result<usize, String> {
    if source_save_dir == target_save_dir {
        return Err("Source and target save directories are identical.".to_string());
    }
    if target_save_dir.is_dir() && count_files_recursive(target_save_dir).0 > 0 {
        let _ = backup_saves(paths, target_save_dir, "auto-before-sync");
    }
    copy_dir_recursive(source_save_dir, target_save_dir)
}

pub fn export_saves_zip(source_save_dir: &Path, dest_zip: &Path) -> Result<(), String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    if !source_save_dir.is_dir() {
        return Err(format!("Save directory not found: {}", source_save_dir.display()));
    }
    let mut files = Vec::new();
    collect_files(source_save_dir, &mut files);
    if files.is_empty() {
        return Err("No save files found to export.".to_string());
    }
    if let Some(parent) = dest_zip.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    let out = std::fs::File::create(dest_zip)
        .map_err(|e| format!("Failed creating {}: {e}", dest_zip.display()))?;
    let mut zw = zip::ZipWriter::new(out);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for f in files {
        let rel = f
            .strip_prefix(source_save_dir)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(&f)
            .map_err(|e| format!("Failed reading save file {}: {e}", f.display()))?;
        zw.start_file(&rel, opts)
            .map_err(|e| format!("Zip write error: {e}"))?;
        zw.write_all(&bytes)
            .map_err(|e| format!("Zip payload error: {e}"))?;
    }
    zw.finish()
        .map_err(|e| format!("Failed finalizing zip {}: {e}", dest_zip.display()))?;
    Ok(())
}

pub fn parse_bindings_ini(content: &str) -> Vec<KeyBindingRow> {
    let mut rows = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((left, right)) = trimmed.split_once('=') else {
            continue;
        };
        let output = left.trim().to_string();
        let keys = right.trim().to_string();
        if output.is_empty() {
            continue;
        }
        let is_setting = SETTING_KEYS
            .iter()
            .any(|k| k.eq_ignore_ascii_case(&output));
        rows.push(KeyBindingRow {
            output,
            keys,
            is_setting,
        });
    }
    rows
}

pub fn serialize_bindings_ini(rows: &[KeyBindingRow]) -> String {
    let mut out = String::from(
        "# GTA6Repo Launcher — Mouse & Keyboard Bindings (Larp / Darner compatible)\n",
    );
    for r in rows {
        out.push_str(&format!("{} = {}\n", r.output.trim(), r.keys.trim()));
    }
    out
}

pub fn default_gtav_pc_bindings_ini() -> String {
    [
        "# GTA V PC Default Layout for GTA VI (Larp / Darner)",
        "MoveUp = W",
        "MoveLeft = A",
        "MoveDown = S",
        "MoveRight = D",
        "RT = Mouse1",
        "LT = Mouse2",
        "Sprint = Shift",
        "SprintMode = tap",
        "X = Space",
        "Y = F",
        "B = R",
        "RB = Q",
        "LB = Tab, WheelUp, WheelDown",
        "LS = Ctrl, C",
        "RS = Mouse3",
        "DpadRight = E",
        "DpadLeft = G, Left",
        "DpadUp = Up",
        "DpadDown = Down",
        "View = V",
        "Menu = Esc",
        "A = Enter",
        "B = Backspace",
        "Sensitivity = 0.045",
        "NativeAim = 1",
        "InvertY = 0",
        "MenuMouse = 0",
        "",
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_backup_sync_zip_and_restore_preserve_nested_slots_with_safety_snapshot() {
        let base = std::env::temp_dir().join(format!("g6r_saves_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let src_saves = base
            .join("GimzzyLarp")
            .join("saves")
            .join("0009000000000001")
            .join("00000000-7952987a");
        std::fs::create_dir_all(&src_saves).unwrap();
        std::fs::write(src_saves.join("SARC0001"), b"SAVE_SLOT_ONE_DATA").unwrap();
        std::fs::write(src_saves.join("Player00"), b"PLAYER_PROFILE_DATA").unwrap();
        let src_root = base.join("GimzzyLarp").join("saves");

        let dst_root = base.join("Victory").join("saves");
        std::fs::create_dir_all(&dst_root).unwrap();
        std::fs::write(dst_root.join("OLD_SAVE"), b"OLD_DATA").unwrap();

        // Sync creates automatic safety backup of dst_root and copies 2 files
        let copied = sync_saves_between(&paths, &src_root, &dst_root).expect("sync saves");
        assert_eq!(copied, 2);
        assert_eq!(
            std::fs::read(
                dst_root
                    .join("0009000000000001")
                    .join("00000000-7952987a")
                    .join("SARC0001")
            )
            .unwrap(),
            b"SAVE_SLOT_ONE_DATA"
        );
        assert!(!list_save_backups(&paths).is_empty());

        // Export zip and restore into a clean folder
        let zip_out = base.join("exported_saves.zip");
        export_saves_zip(&src_root, &zip_out).expect("export zip");
        assert!(zip_out.is_file());

        let restored_root = base.join("RestoredSaves");
        restore_save_backup(&paths, &zip_out, &restored_root).expect("restore zip");
        assert_eq!(
            std::fs::read(
                restored_root
                    .join("0009000000000001")
                    .join("00000000-7952987a")
                    .join("Player00")
            )
            .unwrap(),
            b"PLAYER_PROFILE_DATA"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn bindings_ini_preserves_duplicate_output_rows_and_settings() {
        let preset = default_gtav_pc_bindings_ini();
        let rows = parse_bindings_ini(&preset);
        assert!(rows.iter().any(|r| r.output == "MoveUp" && r.keys == "W"));
        // Verify both `B = R` and `B = Backspace` rows survive round-tripping
        let b_rows: Vec<&KeyBindingRow> = rows.iter().filter(|r| r.output == "B").collect();
        assert_eq!(b_rows.len(), 2);

        let serialized = serialize_bindings_ini(&rows);
        let reparsed = parse_bindings_ini(&serialized);
        assert_eq!(reparsed, rows);
    }

    #[test]
    fn auto_exit_backup_rotates_to_last_5_without_touching_manual_backups_and_tracks_playtime() {
        let base = std::env::temp_dir().join(format!("g6r_autox_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let larp_saves = base.join("larp_saves");
        std::fs::create_dir_all(&larp_saves).unwrap();
        std::fs::write(larp_saves.join("Slot01.sav"), b"PROGRESS_1").unwrap();

        let manual = backup_saves(&paths, &larp_saves, "manual-gimzzy-larp").unwrap();
        assert!(!manual.is_auto);

        let fake_locs = vec![SaveLocationInfo {
            source_id: "gimzzy-larp".to_string(),
            label: "GimzzyLarp".to_string(),
            path: larp_saves.clone(),
            exists: true,
            file_count: 1,
            last_modified: None,
        }];

        for i in 0..7 {
            std::fs::write(larp_saves.join("Slot01.sav"), format!("PROGRESS_{i}")).unwrap();
            let res = auto_backup_saves_from_locations(&paths, &fake_locs, ForkFamily::Larp, 5)
                .expect("auto backup");
            assert!(res.is_some());
        }

        let all = list_save_backups(&paths);
        let auto_cnt = all.iter().filter(|b| b.id.contains("-auto-exit-")).count();
        let manual_cnt = all.iter().filter(|b| b.id == manual.id).count();
        assert_eq!(auto_cnt, 5);
        assert_eq!(manual_cnt, 1);

        let pt1 = record_playtime_delta(&paths, "gimzzy-larp", 60, None).unwrap();
        assert_eq!(pt1.total_seconds, 60);
        assert_eq!(pt1.sessions_count, 0);

        let pt2 = record_playtime_delta(&paths, "gimzzy-larp", 45, Some(105)).unwrap();
        assert_eq!(pt2.total_seconds, 105);
        assert_eq!(pt2.per_fork_seconds.get("gimzzy-larp"), Some(&105));
        assert_eq!(pt2.sessions_count, 1);
        assert_eq!(pt2.last_session_seconds, 105);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn full_setup_backup_exports_and_restores_saves_profiles_bindings_configs_without_leaking_auth() {
        use crate::mods::ModKind;
        use crate::paths::{ModProfile, StoredAccountAuth};

        let base = std::env::temp_dir().join(format!("g6r_fullsetup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        // Machine A (Source PC)
        let paths_a = AppPaths::from_roots(base.join("pc_a_roaming"), base.join("pc_a_local")).unwrap();
        let mut cfg_a = LauncherConfig::default();
        cfg_a.theme = "dark".to_string();
        cfg_a.selected_fork_id = "darner".to_string();
        write_json_atomic(&paths_a.config_file, &cfg_a).unwrap();

        // Write a sensitive token in account-auth.json and verify it is NEVER included in the backup zip
        write_json_atomic(
            &paths_a.account_auth_file,
            &StoredAccountAuth {
                token: Some("g6ru_super_secret_token_do_not_leak".to_string()),
                username: Some("admin".to_string()),
            },
        )
        .unwrap();

        write_json_atomic(
            &paths_a.mod_profiles_file,
            &ModProfilesState {
                active_profile_id: Some("prof-rp".to_string()),
                profiles: vec![ModProfile {
                    id: "prof-rp".to_string(),
                    name: "VCPDFR Roleplay".to_string(),
                    enabled_slugs: vec!["true-kbm".to_string()],
                    ordered_slugs: vec!["true-kbm".to_string()],
                    created_unix: 100,
                }],
            },
        )
        .unwrap();
        record_playtime_delta(&paths_a, "darner", 7200, Some(7200)).unwrap();
        std::fs::write(&paths_a.bindings_file, "MoveUp = ArrowUp\n").unwrap();

        let saves_a = base.join("pc_a_victory_saves");
        std::fs::create_dir_all(&saves_a).unwrap();
        std::fs::write(saves_a.join("SaveSlot99.bin"), b"STORY_PROGRESS_99").unwrap();

        let mod_root_a = paths_a.mods_vault_dir.join("true-kbm");
        std::fs::create_dir_all(&mod_root_a).unwrap();
        let mod_ini_a = mod_root_a.join("true_kbm.ini");
        std::fs::write(&mod_ini_a, "RawSensitivity = 0.09\n").unwrap();

        let mods_a = vec![InstalledMod {
            mod_id: Some(173),
            slug: "true-kbm".to_string(),
            title: "True KBM".to_string(),
            version_id: Some(200),
            version: "1.2.0".to_string(),
            author: "PMex".to_string(),
            thumbnail_url: None,
            sha256: None,
            vt_status: Some("CLEAN".to_string()),
            enabled: true,
            load_order: 0,
            kind: ModKind::VisePlugin,
            install_root: mod_root_a,
            entry_dlls: vec![],
            overlay_files: vec![],
            config_files: vec![mod_ini_a],
            installed_at: String::new(),
        }];

        let locs_a = vec![SaveLocationInfo {
            source_id: "victory".to_string(),
            label: "Victory".to_string(),
            path: saves_a,
            exists: true,
            file_count: 1,
            last_modified: None,
        }];

        let backup_zip = base.join("GTA6Repo-FullSetup.zip");
        let manifest =
            export_full_setup_zip_from_locations(&paths_a, &locs_a, &mods_a, &backup_zip).unwrap();
        assert_eq!(manifest.total_save_files, 1);
        assert_eq!(manifest.repo_mods.len(), 1);

        // Verify account-auth.json is NOT inside the zip
        {
            let zf = std::fs::File::open(&backup_zip).unwrap();
            let mut za = zip::ZipArchive::new(zf).unwrap();
            assert!(za.by_name("account-auth.json").is_err());
        }

        // Machine B (Clean PC)
        let paths_b = AppPaths::from_roots(base.join("pc_b_roaming"), base.join("pc_b_local")).unwrap();
        let saves_b = base.join("pc_b_victory_saves");
        let locs_b = vec![SaveLocationInfo {
            source_id: "victory".to_string(),
            label: "Victory".to_string(),
            path: saves_b.clone(),
            exists: false,
            file_count: 0,
            last_modified: None,
        }];

        let summary =
            import_full_setup_zip_to_locations(&paths_b, &locs_b, &backup_zip).expect("import setup");
        assert_eq!(summary.restored_save_files, 1);
        assert_eq!(summary.restored_profiles, 1);
        assert_eq!(summary.restored_mod_configs, 1);
        assert_eq!(summary.missing_repo_mods.len(), 1);
        assert_eq!(summary.missing_repo_mods[0].slug, "true-kbm");
        assert_eq!(
            std::fs::read(saves_b.join("SaveSlot99.bin")).unwrap(),
            b"STORY_PROGRESS_99"
        );

        let cfg_b: LauncherConfig = read_json_or_default(&paths_b.config_file);
        assert_eq!(cfg_b.theme, "dark");
        assert_eq!(cfg_b.selected_fork_id, "darner");
        assert_eq!(load_playtime_state(&paths_b).total_seconds, 7200);
        assert!(
            std::fs::read_to_string(&paths_b.bindings_file)
                .unwrap()
                .contains("ArrowUp")
        );

        // When missing mod true-kbm is installed on Machine B, pending .ini config applies automatically
        let mod_root_b = paths_b.mods_vault_dir.join("true-kbm");
        std::fs::create_dir_all(&mod_root_b).unwrap();
        assert_eq!(
            apply_pending_mod_configs_for_slug(&paths_b, "true-kbm", &mod_root_b),
            1
        );
        assert_eq!(
            std::fs::read_to_string(mod_root_b.join("true_kbm.ini")).unwrap(),
            "RawSensitivity = 0.09\n"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
