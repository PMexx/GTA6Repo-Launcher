use std::path::{Path, PathBuf};
use gta6repo_loader::ActiveLaunchModsManifest;
use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ModKind {
    VisePlugin,
    AsiPlugin,
    StagedOverlay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModInstallMeta {
    pub mod_id: Option<u64>,
    pub slug: String,
    pub title: String,
    pub version_id: Option<u64>,
    pub version: String,
    pub author: String,
    pub thumbnail_url: Option<String>,
    pub sha256: Option<String>,
    pub vt_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledMod {
    pub mod_id: Option<u64>,
    pub slug: String,
    pub title: String,
    pub version_id: Option<u64>,
    pub version: String,
    pub author: String,
    pub thumbnail_url: Option<String>,
    pub sha256: Option<String>,
    pub vt_status: Option<String>,
    pub enabled: bool,
    pub load_order: usize,
    pub kind: ModKind,
    pub install_root: PathBuf,
    pub entry_dlls: Vec<PathBuf>,
    pub overlay_files: Vec<String>,
    pub config_files: Vec<PathBuf>,
    pub installed_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModsStateFile {
    pub mods: Vec<InstalledMod>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StageConflict {
    pub relative_path: String,
    pub first_mod_slug: String,
    pub second_mod_slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedFileRecord {
    pub relative_path: String,
    pub sha256: String,
    pub owner_slug: String,
    pub had_backup: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StagedManifest {
    pub files: Vec<StagedFileRecord>,
}

pub fn load_installed_mods(paths: &AppPaths) -> Vec<InstalledMod> {
    let mut state: ModsStateFile = crate::paths::read_json_or_default(&paths.mods_state_file);
    state.mods.sort_by_key(|m| m.load_order);
    state.mods
}

const SYSTEM_PROXY_DLLS: &[&str] = &[
    "xinput1_4.dll",
    "xinput1_3.dll",
    "xinput9_1_0.dll",
    "d3d12.dll",
    "d3dcompiler_47.dll",
    "winmm.dll",
    "version.dll",
    "dinput8.dll",
    "dxgi.dll",
    "dsound.dll",
    "wintrust.dll",
];

const STAGED_MANIFEST_NAME: &str = ".gta6repo-staged.json";
const LOADER_OWNER_SLUG: &str = "__gta6repo_loader__";

fn sanitize_rel_zip_path(raw: &str) -> Result<PathBuf, String> {
    use std::path::Component;
    if raw.contains('\0') {
        return Err("Archive entry contains NUL byte".to_string());
    }
    let normalized = raw.replace('\\', "/");
    let p = Path::new(&normalized);
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Rejected unsafe zip entry path: {raw}"));
            }
        }
    }
    Ok(clean)
}

fn is_7z_magic(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut hdr = [0u8; 6];
    f.read_exact(&mut hdr).is_ok() && hdr == [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]
}

fn extract_7z_safely(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dest_dir.display()))?;

    let dest_root = dest_dir.to_path_buf();
    sevenz_rust::decompress_file_with_extract_fn(archive_path, dest_dir, |entry, reader, _dest| {
        let rel = sanitize_rel_zip_path(entry.name())
            .map_err(|e| sevenz_rust::Error::other(e))?;
        if rel.as_os_str().is_empty() {
            return Ok(true);
        }
        let out_path = dest_root.join(&rel);
        if entry.is_directory() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out_file = std::fs::File::create(&out_path)?;
            std::io::copy(reader, &mut out_file)?;
        }
        Ok(true)
    })
    .map_err(|e| format!("Invalid 7z archive {}: {e}", archive_path.display()))
}

fn is_rar_magic(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut hdr = [0u8; 6];
    f.read_exact(&mut hdr).is_ok() && hdr == [0x52, 0x61, 0x72, 0x21, 0x1A, 0x07]
}

fn extract_rar_safely(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dest_dir.display()))?;

    let mut archive = unrar::Archive::new(archive_path)
        .open_for_processing()
        .map_err(|e| format!("Invalid RAR archive {}: {e}", archive_path.display()))?;

    while let Some(header) = archive
        .read_header()
        .map_err(|e| format!("Corrupt RAR header in {}: {e}", archive_path.display()))?
    {
        let raw_name = header.entry().filename.to_string_lossy().to_string();
        let rel = sanitize_rel_zip_path(&raw_name)?;
        let is_dir = header.entry().is_directory();
        if rel.as_os_str().is_empty() || is_dir {
            if !rel.as_os_str().is_empty() && is_dir {
                let dir_path = dest_dir.join(&rel);
                std::fs::create_dir_all(&dir_path)
                    .map_err(|e| format!("Failed creating {}: {e}", dir_path.display()))?;
            }
            archive = header
                .skip()
                .map_err(|e| format!("RAR skip error in {raw_name}: {e}"))?;
        } else {
            let out_path = dest_dir.join(&rel);
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
            }
            let (bytes, next_archive) = header
                .read()
                .map_err(|e| format!("RAR decompress error in {raw_name}: {e}"))?;
            std::fs::write(&out_path, &bytes)
                .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;
            archive = next_archive;
        }
    }
    Ok(())
}

pub fn extract_zip_safely(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let ext_lc = zip_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext_lc.as_str(), "asi" | "dll" | "luau" | "lua") {
        let fname = zip_path
            .file_name()
            .ok_or_else(|| format!("Invalid mod file path: {}", zip_path.display()))?;
        let target_dir = if matches!(ext_lc.as_str(), "luau" | "lua") {
            dest_dir.join("scripts")
        } else {
            dest_dir.to_path_buf()
        };
        std::fs::create_dir_all(&target_dir)
            .map_err(|e| format!("Failed creating {}: {e}", target_dir.display()))?;
        std::fs::copy(zip_path, target_dir.join(fname))
            .map_err(|e| format!("Failed copying {}: {e}", zip_path.display()))?;
        return Ok(());
    }
    if is_7z_magic(zip_path) {
        return extract_7z_safely(zip_path, dest_dir);
    }
    if is_rar_magic(zip_path) {
        return extract_rar_safely(zip_path, dest_dir);
    }
    use std::io::Read;
    let file = std::fs::File::open(zip_path)
        .map_err(|e| format!("Failed opening archive {}: {e}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Invalid zip archive {}: {e}", zip_path.display()))?;

    // First pass: validate ALL entry paths before writing a single byte to disk
    let mut validated: Vec<(usize, PathBuf, bool)> = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Corrupt zip entry #{i}: {e}"))?;
        let rel = sanitize_rel_zip_path(entry.name())?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        validated.push((i, rel, entry.is_dir()));
    }

    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dest_dir.display()))?;

    for (idx, rel, is_dir) in validated {
        let out_path = dest_dir.join(&rel);
        if is_dir {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed creating {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
            }
            let mut entry = archive
                .by_index(idx)
                .map_err(|e| format!("Failed reading zip entry #{idx}: {e}"))?;
            let mut out_file = std::fs::File::create(&out_path)
                .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;
            let mut buf = [0u8; 65536];
            loop {
                let n = entry
                    .read(&mut buf)
                    .map_err(|e| format!("Decompress error in {}: {e}", rel.display()))?;
                if n == 0 {
                    break;
                }
                use std::io::Write;
                out_file
                    .write_all(&buf[..n])
                    .map_err(|e| format!("Write error in {}: {e}", out_path.display()))?;
            }
        }
    }
    Ok(())
}

fn resolve_effective_install_root(mut root: PathBuf) -> PathBuf {
    // 1. Unwrap single-folder wrappers (unless that folder is an in-game subfolder)
    loop {
        let Ok(rd) = std::fs::read_dir(&root) else { break };
        let entries: Vec<std::fs::DirEntry> = rd.filter_map(Result::ok).collect();
        if entries.len() == 1 && entries[0].path().is_dir() {
            let name_lc = entries[0].file_name().to_string_lossy().to_ascii_lowercase();
            if matches!(
                name_lc.as_str(),
                "menyoostuff" | "shader-replace" | "plugins" | "mods" | "scripts" | "shvi"
            ) {
                break;
            }
            root = entries[0].path();
        } else {
            break;
        }
    }

    // 1b. Unwrap explicit wrapper directories like "game/" or "files/" when alongside docs/setup scripts
    if let Ok(rd) = std::fs::read_dir(&root) {
        let entries: Vec<PathBuf> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
        let has_direct_binaries = entries.iter().any(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| matches!(e.to_ascii_lowercase().as_str(), "dll" | "asi"))
                    .unwrap_or(false)
        });
        if !has_direct_binaries {
            if let Some(wrapper) = entries.iter().find(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| matches!(n.to_ascii_lowercase().as_str(), "game" | "files"))
                        .unwrap_or(false)
            }) {
                root = wrapper.clone();
            }
        }
    }

    // 2. Multi-variant detection (e.g. "Standalone...", "Menyoo...", "VISE ASI Plugin")
    if let Ok(rd) = std::fs::read_dir(&root) {
        let subdirs: Vec<PathBuf> = rd
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if subdirs.len() >= 2 {
            let has_variant_siblings = subdirs.iter().any(|d| {
                let n = d
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                n.contains("standalone") || n.contains("menyoo")
            });
            if has_variant_siblings {
                if let Some(vise_dir) = subdirs.iter().find(|d| {
                    let n = d
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    n.contains("vise") || n.contains("asi")
                }) {
                    return vise_dir.clone();
                }
            }
        }
    }
    root
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        if p.is_dir() {
            collect_files_recursive(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn entry_dlls_contains(list: &[PathBuf], target: &Path) -> bool {
    list.iter().any(|p| p == target)
}

fn is_doc_only_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    (name.ends_with(".md") || name.ends_with(".txt"))
        && (name.starts_with("readme")
            || name.contains("readme")
            || name.starts_with("kurulum")
            || name.starts_with("license")
            || name.starts_with("install")
            || name.starts_with("notice")
            || name.starts_with("changelog"))
}

fn is_non_runtime_artifact(rel_lc: &str, path: &Path) -> bool {
    if is_doc_only_file(path) {
        return true;
    }
    let first_seg = rel_lc.split('/').next().unwrap_or("");
    if matches!(
        first_seg,
        "source" | "src" | "sdk" | "docs" | ".github" | "extras" | "tools" | "downloads"
    ) {
        return true;
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        name.as_str(),
        "cmakelists.txt" | ".gitattributes" | ".gitignore" | "license" | "notice" | "downloads.json"
    ) {
        return true;
    }
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("pdb" | "lib" | "h" | "hpp" | "c" | "cpp" | "inl" | "ps1" | "bat" | "cmd" | "whl")
    )
}

fn normalize_staged_rel_path(rel_str: &str) -> String {
    let clean = rel_str.trim_start_matches('/');
    if let Some(rest) = clean.strip_prefix("bin/").or_else(|| clean.strip_prefix("BIN/")) {
        if !rest.is_empty() {
            return rest.to_string();
        }
    }
    clean.to_string()
}

fn save_mods_state(paths: &AppPaths, mut mods: Vec<InstalledMod>) -> Result<Vec<InstalledMod>, String> {
    mods.sort_by_key(|m| m.load_order);
    for (idx, m) in mods.iter_mut().enumerate() {
        m.load_order = idx;
    }
    crate::paths::write_json_atomic(&paths.mods_state_file, &ModsStateFile { mods: mods.clone() })?;
    Ok(mods)
}

pub fn install_mod_from_zip(
    paths: &AppPaths,
    zip_path: &Path,
    meta: ModInstallMeta,
) -> Result<InstalledMod, String> {
    let safe_slug: String = meta
        .slug
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    if safe_slug.is_empty() {
        return Err("Invalid empty mod slug".to_string());
    }
    let safe_ver: String = meta
        .version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let extract_dir = paths
        .mods_vault_dir
        .join(&safe_slug)
        .join(if safe_ver.is_empty() { "1.0.0" } else { &safe_ver });
    let staging_extract = paths
        .mods_vault_dir
        .join(&safe_slug)
        .join(format!(".extracting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging_extract);

    extract_zip_safely(zip_path, &staging_extract)?;

    if extract_dir.exists() {
        let _ = std::fs::remove_dir_all(&extract_dir);
    }
    if let Some(p) = extract_dir.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&staging_extract, &extract_dir)
        .map_err(|e| format!("Failed finalizing mod directory {}: {e}", extract_dir.display()))?;

    let install_root = resolve_effective_install_root(extract_dir);
    let mut all_files = Vec::new();
    collect_files_recursive(&install_root, &mut all_files);
    all_files.sort();

    let mut config_files = Vec::new();
    let mut vise_dlls = Vec::new();
    let mut asi_dlls = Vec::new();

    for f in &all_files {
        let fname = f
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if fname.ends_with(".ini") || fname.ends_with(".toml") {
            config_files.push(f.clone());
        }
        if fname.ends_with(".g6mod.dll") {
            continue;
        }
        let in_menyoo_plugins = f
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
            .contains("menyoostuff/");
        if !in_menyoo_plugins && (fname.ends_with(".dll") || fname.ends_with(".asi")) {
            if let Ok(bytes) = std::fs::read(f) {
                if crate::pe_inspect::pe_exports_symbol(&bytes, "vise_plugin_init") {
                    if SYSTEM_PROXY_DLLS.iter().any(|&p| p == fname) {
                        let alias = f.with_file_name(format!("{safe_slug}.g6mod.dll"));
                        std::fs::copy(f, &alias)
                            .map_err(|e| format!("Failed creating VISE alias {}: {e}", alias.display()))?;
                        vise_dlls.push(alias);
                    } else {
                        vise_dlls.push(f.clone());
                    }
                    continue;
                }
            }
            if fname.ends_with(".asi") {
                asi_dlls.push(f.clone());
            }
        }
    }

    let (kind, entry_dlls, overlay_files) = if !vise_dlls.is_empty() {
        (ModKind::VisePlugin, vise_dlls, Vec::new())
    } else if !asi_dlls.is_empty() {
        (ModKind::AsiPlugin, asi_dlls, Vec::new())
    } else {
        let mut overlays = Vec::new();
        for f in &all_files {
            if let Ok(rel) = f.strip_prefix(&install_root) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                let rel_lc = rel_str.to_ascii_lowercase();
                if rel_str.is_empty() || is_non_runtime_artifact(&rel_lc, f) {
                    continue;
                }
                let staged_rel = normalize_staged_rel_path(&rel_str);
                if !staged_rel.is_empty()
                    && !overlays.iter().any(|x: &String| x.eq_ignore_ascii_case(&staged_rel))
                {
                    overlays.push(staged_rel);
                }
            }
        }
        (ModKind::StagedOverlay, Vec::new(), overlays)
    };

    let mut mods = load_installed_mods(paths);
    let existing_order = mods
        .iter()
        .find(|m| m.slug == safe_slug)
        .map(|m| (m.load_order, m.enabled));
    mods.retain(|m| m.slug != safe_slug);

    let (load_order, enabled) = existing_order.unwrap_or((mods.len(), true));
    let record = InstalledMod {
        mod_id: meta.mod_id,
        slug: safe_slug,
        title: meta.title,
        version_id: meta.version_id,
        version: meta.version,
        author: meta.author,
        thumbnail_url: meta.thumbnail_url,
        sha256: meta.sha256,
        vt_status: meta.vt_status,
        enabled,
        load_order,
        kind,
        install_root,
        entry_dlls,
        overlay_files,
        config_files,
        installed_at: format!("{:?}", std::time::SystemTime::now()),
    };
    mods.push(record.clone());
    save_mods_state(paths, mods)?;
    Ok(record)
}

pub fn set_mod_enabled(
    paths: &AppPaths,
    slug: &str,
    enabled: bool,
    active_fork_bins: &[PathBuf],
) -> Result<Vec<InstalledMod>, String> {
    let mut mods = load_installed_mods(paths);
    let Some(m) = mods.iter_mut().find(|m| m.slug == slug) else {
        return Err(format!("Mod not found: {slug}"));
    };
    m.enabled = enabled;
    let saved = save_mods_state(paths, mods)?;
    if !enabled {
        for bin_dir in active_fork_bins {
            if bin_dir.is_dir() {
                let _ = unstage_owner_files(bin_dir, slug);
            }
        }
    }
    Ok(saved)
}

pub fn reorder_mod(
    paths: &AppPaths,
    slug: &str,
    new_index: usize,
) -> Result<Vec<InstalledMod>, String> {
    let mut mods = load_installed_mods(paths);
    let Some(pos) = mods.iter().position(|m| m.slug == slug) else {
        return Err(format!("Mod not found: {slug}"));
    };
    let item = mods.remove(pos);
    let target = new_index.min(mods.len());
    mods.insert(target, item);
    save_mods_state(paths, mods)
}

pub fn apply_profile_loadout(
    paths: &AppPaths,
    enabled_slugs: &[String],
    ordered_slugs: &[String],
    active_fork_bins: &[PathBuf],
) -> Result<Vec<InstalledMod>, String> {
    use std::collections::HashSet;
    let enabled_set: HashSet<&str> = enabled_slugs.iter().map(|s| s.as_str()).collect();
    let current = load_installed_mods(paths);

    let mut reordered: Vec<InstalledMod> = Vec::with_capacity(current.len());
    let mut placed: HashSet<String> = HashSet::new();

    for ord_slug in ordered_slugs {
        if let Some(found) = current.iter().find(|m| &m.slug == ord_slug) {
            if placed.insert(found.slug.clone()) {
                reordered.push(found.clone());
            }
        }
    }
    for m in current {
        if placed.insert(m.slug.clone()) {
            reordered.push(m);
        }
    }

    let mut disabled_now: Vec<String> = Vec::new();
    for m in &mut reordered {
        let next_enabled = enabled_set.contains(m.slug.as_str());
        if m.enabled && !next_enabled {
            disabled_now.push(m.slug.clone());
        }
        m.enabled = next_enabled;
    }

    let saved = save_mods_state(paths, reordered)?;
    for slug in disabled_now {
        for bin_dir in active_fork_bins {
            if bin_dir.is_dir() {
                let _ = unstage_owner_files(bin_dir, &slug);
            }
        }
    }
    Ok(saved)
}

pub fn uninstall_mod(
    paths: &AppPaths,
    slug: &str,
    active_fork_bins: &[PathBuf],
) -> Result<Vec<InstalledMod>, String> {
    let mut mods = load_installed_mods(paths);
    mods.retain(|m| m.slug != slug);
    let updated = save_mods_state(paths, mods)?;
    let mod_dir = paths.mods_vault_dir.join(slug);
    if mod_dir.exists() {
        let _ = std::fs::remove_dir_all(&mod_dir);
    }
    for bin_dir in active_fork_bins {
        if bin_dir.is_dir() {
            let _ = unstage_owner_files(bin_dir, slug);
        }
    }
    Ok(updated)
}

pub fn detect_overlay_conflicts(mods: &[InstalledMod]) -> Vec<StageConflict> {
    let mut seen: std::collections::BTreeMap<String, (String, String)> =
        std::collections::BTreeMap::new();
    let mut conflicts = Vec::new();

    for m in mods.iter().filter(|m| m.enabled && m.kind == ModKind::StagedOverlay) {
        for rel in &m.overlay_files {
            let key = rel.to_ascii_lowercase();
            if let Some((first_slug, orig_rel)) = seen.get(&key) {
                conflicts.push(StageConflict {
                    relative_path: orig_rel.clone(),
                    first_mod_slug: first_slug.clone(),
                    second_mod_slug: m.slug.clone(),
                });
            } else {
                seen.insert(key, (m.slug.clone(), rel.clone()));
            }
        }
    }
    conflicts
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModSettingConflictAlert {
    pub mod_slug: String,
    pub mod_title: String,
    pub conflict_type: String,
    pub detail: String,
}

pub fn has_enabled_winmm_or_xemfg_overlay(mods: &[InstalledMod]) -> bool {
    mods.iter().any(|m| {
        m.enabled
            && m.kind == ModKind::StagedOverlay
            && m.overlay_files.iter().any(|f| {
                let lc = f.to_ascii_lowercase();
                lc == "winmm.dll" || lc == "optiscaler.ini" || lc.contains("xemfg")
            })
    })
}

pub fn detect_mod_setting_conflicts(
    mods: &[InstalledMod],
    config: &crate::paths::LauncherConfig,
) -> Vec<ModSettingConflictAlert> {
    let mut alerts = Vec::new();
    for m in mods.iter().filter(|m| m.enabled && m.kind == ModKind::StagedOverlay) {
        let has_winmm = m
            .overlay_files
            .iter()
            .any(|f| f.eq_ignore_ascii_case("winmm.dll"));
        let has_optiscaler = m.overlay_files.iter().any(|f| {
            let lc = f.to_ascii_lowercase();
            lc == "dxgi.dll" || lc == "optiscaler.ini" || lc.contains("xemfg")
        });
        if (has_winmm || has_optiscaler)
            && (config.settings.mfg_unlocker || config.settings.frame_gen > 0)
        {
            alerts.push(ModSettingConflictAlert {
                mod_slug: m.slug.clone(),
                mod_title: m.title.clone(),
                conflict_type: "xemfg_mfg_clash".to_string(),
                detail: format!(
                    "{} bundles its own OptiScaler/winmm FrameGen hook. Built-in Launcher MFG Unlocker & FrameGen should be OFF to prevent multi-second stutters.",
                    m.title
                ),
            });
        }
    }
    alerts
}

fn backup_path_for(target: &Path) -> PathBuf {
    let fname = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    target.with_file_name(format!("{fname}.g6backup"))
}

fn prune_empty_parents(mut dir: PathBuf, stop_at: &Path) {
    while dir != stop_at && dir.starts_with(stop_at) {
        let is_empty = std::fs::read_dir(&dir)
            .map(|mut rd| rd.next().is_none())
            .unwrap_or(false);
        if is_empty {
            let _ = std::fs::remove_dir(&dir);
            if let Some(p) = dir.parent() {
                dir = p.to_path_buf();
            } else {
                break;
            }
        } else {
            break;
        }
    }
}

fn unstage_record(fork_bin_dir: &Path, rec: &StagedFileRecord) {
    let target = fork_bin_dir.join(rec.relative_path.replace('/', "\\"));
    let backup = backup_path_for(&target);
    if target.is_file() {
        if let Ok(bytes) = std::fs::read(&target) {
            if crate::api::sha256_hex(&bytes).eq_ignore_ascii_case(&rec.sha256) {
                let _ = std::fs::remove_file(&target);
            }
        }
    }
    if rec.had_backup && backup.is_file() && !target.exists() {
        let _ = std::fs::rename(&backup, &target);
    }
    if let Some(parent) = target.parent() {
        prune_empty_parents(parent.to_path_buf(), fork_bin_dir);
    }
}

fn unstage_owner_files(fork_bin_dir: &Path, owner_slug: &str) -> Result<(), String> {
    let manifest_path = fork_bin_dir.join(STAGED_MANIFEST_NAME);
    let mut staged: StagedManifest = crate::paths::read_json_or_default(&manifest_path);
    let mut keep = Vec::new();
    for rec in staged.files.drain(..) {
        if rec.owner_slug == owner_slug {
            unstage_record(fork_bin_dir, &rec);
        } else {
            keep.push(rec);
        }
    }
    staged.files = keep;
    if staged.files.is_empty() {
        let _ = std::fs::remove_file(&manifest_path);
    } else {
        crate::paths::write_json_atomic(&manifest_path, &staged)?;
    }
    Ok(())
}

fn stage_bytes_with_backup(
    fork_bin_dir: &Path,
    rel_path: &str,
    bytes: &[u8],
    owner_slug: &str,
    prev_records: &[StagedFileRecord],
) -> Result<StagedFileRecord, String> {
    let target = fork_bin_dir.join(rel_path.replace('/', "\\"));
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    let new_hash = crate::api::sha256_hex(bytes);
    let prev = prev_records
        .iter()
        .find(|r| r.relative_path.eq_ignore_ascii_case(rel_path));

    let mut had_backup = prev.map(|r| r.had_backup).unwrap_or(false);
    let backup = backup_path_for(&target);

    if target.is_file() {
        let existing_bytes = std::fs::read(&target).unwrap_or_default();
        let existing_hash = crate::api::sha256_hex(&existing_bytes);
        if existing_hash.eq_ignore_ascii_case(&new_hash) && prev.is_some() {
            return Ok(StagedFileRecord {
                relative_path: rel_path.to_string(),
                sha256: new_hash,
                owner_slug: owner_slug.to_string(),
                had_backup,
            });
        }
        let was_ours = prev
            .map(|r| r.sha256.eq_ignore_ascii_case(&existing_hash))
            .unwrap_or(false);
        if !was_ours && !backup.exists() {
            std::fs::rename(&target, &backup)
                .map_err(|e| format!("Failed backing up user file {}: {e}", target.display()))?;
            had_backup = true;
        }
    }

    std::fs::write(&target, bytes)
        .map_err(|e| format!("Failed staging file {}: {e}", target.display()))?;

    Ok(StagedFileRecord {
        relative_path: rel_path.to_string(),
        sha256: new_hash,
        owner_slug: owner_slug.to_string(),
        had_backup,
    })
}

pub fn prepare_mods_for_launch(
    paths: &AppPaths,
    fork_bin_dir: &Path,
    loader_dll_bytes: &[u8],
) -> Result<ActiveLaunchModsManifest, String> {
    let mods = load_installed_mods(paths);
    let conflicts = detect_overlay_conflicts(&mods);
    if let Some(c) = conflicts.first() {
        return Err(format!(
            "Mod file conflict on '{}': both '{}' and '{}' stage this file. Disable one before launching.",
            c.relative_path, c.first_mod_slug, c.second_mod_slug
        ));
    }

    std::fs::create_dir_all(fork_bin_dir)
        .map_err(|e| format!("Failed accessing fork bin {}: {e}", fork_bin_dir.display()))?;

    let manifest_path = fork_bin_dir.join(STAGED_MANIFEST_NAME);
    let prev_staged: StagedManifest = crate::paths::read_json_or_default(&manifest_path);

    // Build desired staged file map: rel_path_lc -> (rel_path, owner_slug, bytes)
    let mut desired: Vec<(String, String, Vec<u8>)> = Vec::new();
    let overlay_claims_winmm = mods
        .iter()
        .filter(|m| m.enabled && m.kind == ModKind::StagedOverlay)
        .any(|m| m.overlay_files.iter().any(|r| r.eq_ignore_ascii_case("winmm.dll")));

    let mut active_plugins = Vec::new();
    let has_dedicated_vise = mods
        .iter()
        .any(|m| m.enabled && m.slug == "vise-script-engine-luau-mod-runtime");

    for m in mods.iter().filter(|m| m.enabled) {
        match m.kind {
            ModKind::VisePlugin | ModKind::AsiPlugin => {
                let call_vise = m.kind == ModKind::VisePlugin;
                for dll in &m.entry_dlls {
                    active_plugins.push(gta6repo_loader::ActiveModEntry {
                        slug: m.slug.clone(),
                        title: m.title.clone(),
                        dll_path: dll.clone(),
                        call_vise_init: call_vise,
                    });
                }
                // Stage companion runtime files (ViceHook.dll, scripts/*.luau, *.ini, asset folders)
                let mut all_mod_files = Vec::new();
                collect_files_recursive(&m.install_root, &mut all_mod_files);
                for f in all_mod_files {
                    if entry_dlls_contains(&m.entry_dlls, &f) {
                        continue;
                    }
                    let fname_lc = f
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if fname_lc.ends_with(".g6mod.dll")
                        || SYSTEM_PROXY_DLLS.iter().any(|&p| p == fname_lc)
                        || (has_dedicated_vise
                            && m.slug != "vise-script-engine-luau-mod-runtime"
                            && (fname_lc == "vise_core.dll" || fname_lc == "vise-luau.asi"))
                    {
                        continue;
                    }
                    if let Ok(rel) = f.strip_prefix(&m.install_root) {
                        let rel_str = rel.to_string_lossy().replace('\\', "/");
                        let rel_lc = rel_str.to_ascii_lowercase();
                        if rel_str.is_empty() || is_non_runtime_artifact(&rel_lc, &f) {
                            continue;
                        }
                        let staged_rel = normalize_staged_rel_path(&rel_str);
                        if !staged_rel.is_empty()
                            && !desired.iter().any(|(d, _, _)| d.eq_ignore_ascii_case(&staged_rel))
                        {
                            if let Ok(bytes) = std::fs::read(&f) {
                                desired.push((staged_rel, m.slug.clone(), bytes));
                            }
                        }
                    }
                }
            }
            ModKind::StagedOverlay => {
                for rel in &m.overlay_files {
                    let direct = m.install_root.join(rel.replace('/', "\\"));
                    let src = if direct.is_file() {
                        direct
                    } else {
                        m.install_root.join("bin").join(rel.replace('/', "\\"))
                    };
                    let bytes = std::fs::read(&src)
                        .map_err(|e| format!("Missing overlay file {}: {e}", src.display()))?;
                    desired.push((rel.clone(), m.slug.clone(), bytes));
                }
            }
        }
    }

    if overlay_claims_winmm && !active_plugins.is_empty() {
        return Err(
            "An enabled overlay mod overwrites winmm.dll directly, conflicting with GTA6Repo's VISE/ASI loader."
                .to_string(),
        );
    }

    if !overlay_claims_winmm && !loader_dll_bytes.is_empty() {
        desired.push((
            "winmm.dll".to_string(),
            LOADER_OWNER_SLUG.to_string(),
            loader_dll_bytes.to_vec(),
        ));
    }

    // Unstage any previously staged files no longer in desired
    for old_rec in &prev_staged.files {
        let still_wanted = desired
            .iter()
            .any(|(rel, _, _)| rel.eq_ignore_ascii_case(&old_rec.relative_path));
        if !still_wanted {
            unstage_record(fork_bin_dir, old_rec);
        }
    }

    let mut new_records = Vec::with_capacity(desired.len());
    for (rel, owner, bytes) in &desired {
        let rec = stage_bytes_with_backup(fork_bin_dir, rel, bytes, owner, &prev_staged.files)?;
        new_records.push(rec);
    }

    crate::paths::write_json_atomic(&manifest_path, &StagedManifest { files: new_records })?;

    let launch_manifest = ActiveLaunchModsManifest {
        mods: active_plugins,
    };
    crate::paths::write_json_atomic(&paths.active_mods_file, &launch_manifest)?;
    Ok(launch_manifest)
}

pub fn clean_all_staged_files(fork_bin_dir: &Path) -> Result<(), String> {
    let manifest_path = fork_bin_dir.join(STAGED_MANIFEST_NAME);
    if !manifest_path.is_file() {
        return Ok(());
    }
    let staged: StagedManifest = crate::paths::read_json_or_default(&manifest_path);
    for rec in &staged.files {
        unstage_record(fork_bin_dir, rec);
    }
    let _ = std::fs::remove_file(&manifest_path);
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivePreviewEntry {
    pub path: String,
    pub size_bytes: u64,
    pub will_overwrite: bool,
    pub is_executable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivePreviewResult {
    pub file_name: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub entries: Vec<ArchivePreviewEntry>,
    pub overwrite_targets: Vec<String>,
    pub has_executables: Vec<String>,
}

pub fn preview_local_mod_archive(
    paths: &AppPaths,
    archive_path: &Path,
    active_bin_dir: Option<&Path>,
) -> Result<ArchivePreviewResult, String> {
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    let file_name = archive_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("archive.zip")
        .to_string();
    let lower_name = file_name.to_ascii_lowercase();

    let mut raw_entries: Vec<(String, u64)> = Vec::new();
    let head = std::fs::read(archive_path)
        .ok()
        .map(|b| b.into_iter().take(8).collect::<Vec<u8>>())
        .unwrap_or_default();

    let is_single_mod_file = lower_name.ends_with(".asi")
        || lower_name.ends_with(".dll")
        || lower_name.ends_with(".luau")
        || lower_name.ends_with(".lua");
    let is_7z = lower_name.ends_with(".7z") || head.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]);
    let is_rar = lower_name.ends_with(".rar") || head.starts_with(b"Rar!");

    if is_single_mod_file {
        let size = std::fs::metadata(archive_path).map(|m| m.len()).unwrap_or(0);
        let rel = if lower_name.ends_with(".luau") || lower_name.ends_with(".lua") {
            format!("scripts/{file_name}")
        } else {
            file_name.clone()
        };
        raw_entries.push((rel, size));
    } else if is_7z {
        let mut temp_read: Vec<(String, u64)> = Vec::new();
        let _ = sevenz_rust::decompress_file_with_extract_fn(
            archive_path,
            &paths.roaming_dir,
            |entry, _reader, _dest| {
                if !entry.is_directory() {
                    temp_read.push((entry.name().replace('\\', "/"), entry.size()));
                }
                Ok(false)
            },
        );
        raw_entries = temp_read;
    } else if is_rar {
        let archive = unrar::Archive::new(archive_path)
            .open_for_listing()
            .map_err(|e| format!("Failed opening RAR archive: {e:?}"))?;
        for hdr in archive {
            let h = hdr.map_err(|e| format!("Failed reading RAR header: {e:?}"))?;
            if h.is_file() {
                raw_entries.push((
                    h.filename.to_string_lossy().replace('\\', "/"),
                    h.unpacked_size as u64,
                ));
            }
        }
    } else {
        let file = std::fs::File::open(archive_path)
            .map_err(|e| format!("Failed opening archive {}: {e}", archive_path.display()))?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| format!("Invalid ZIP archive {}: {e}", archive_path.display()))?;
        for i in 0..zip.len() {
            let entry = zip
                .by_index(i)
                .map_err(|e| format!("Failed reading ZIP entry #{i}: {e}"))?;
            if !entry.is_dir() {
                raw_entries.push((entry.name().replace('\\', "/"), entry.size()));
            }
        }
    }

    let existing_mods = load_installed_mods(paths);
    let mut existing_staged_lower = std::collections::HashSet::new();
    for m in &existing_mods {
        for sf in &m.overlay_files {
            existing_staged_lower.insert(sf.replace('\\', "/").to_ascii_lowercase());
        }
    }

    let total_files = raw_entries.len();
    let mut total_bytes: u64 = 0;
    let mut overwrite_targets: Vec<String> = Vec::new();
    let mut has_executables: Vec<String> = Vec::new();
    let mut entries: Vec<ArchivePreviewEntry> = Vec::with_capacity(total_files.min(200));

    for (rel, sz) in raw_entries {
        total_bytes = total_bytes.saturating_add(sz);
        let rel_norm = rel.trim_start_matches('/').to_string();
        let rel_lc = rel_norm.to_ascii_lowercase();
        let is_exe = rel_lc.ends_with(".exe")
            || rel_lc.ends_with(".bat")
            || rel_lc.ends_with(".cmd")
            || rel_lc.ends_with(".ps1")
            || rel_lc.ends_with(".vbs");
        let exists_in_bin = active_bin_dir
            .map(|b| b.join(&rel_norm).is_file())
            .unwrap_or(false);
        let will_overwrite = exists_in_bin || existing_staged_lower.contains(&rel_lc);

        if will_overwrite && overwrite_targets.len() < 40 {
            overwrite_targets.push(rel_norm.clone());
        }
        if is_exe && has_executables.len() < 20 {
            has_executables.push(rel_norm.clone());
        }
        if entries.len() < 200 {
            entries.push(ArchivePreviewEntry {
                path: rel_norm,
                size_bytes: sz,
                will_overwrite,
                is_executable: is_exe,
            });
        }
    }

    Ok(ArchivePreviewResult {
        file_name,
        total_files,
        total_bytes,
        entries,
        overwrite_targets,
        has_executables,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_test_paths(tag: &str) -> (PathBuf, AppPaths) {
        let base = std::env::temp_dir().join(format!("g6r_mods_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let p = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();
        (base, p)
    }

    fn write_zip(zip_path: &Path, entries: &[(&str, &[u8])]) {
        let f = std::fs::File::create(zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }

    fn default_meta(slug: &str, title: &str) -> ModInstallMeta {
        ModInstallMeta {
            mod_id: Some(1),
            slug: slug.to_string(),
            title: title.to_string(),
            version_id: Some(10),
            version: "1.0.0".to_string(),
            author: "PMex".to_string(),
            thumbnail_url: None,
            sha256: None,
            vt_status: Some("CLEAN".to_string()),
        }
    }

    #[test]
    fn zip_slip_is_rejected_and_single_folder_wrapper_is_unwrapped() {
        let (base, paths) = make_test_paths("zipslip");
        let bad_zip = base.join("evil.zip");
        write_zip(&bad_zip, &[("../escaped.dll", b"MZ_BAD")]);

        let res = install_mod_from_zip(&paths, &bad_zip, default_meta("evil-mod", "Evil"));
        assert!(res.is_err());
        assert!(!base.join("local").join("escaped.dll").exists());

        // Single-folder wrapper containing an .asi plugin and .ini config
        let wrapped_zip = base.join("wrapped.zip");
        write_zip(
            &wrapped_zip,
            &[
                ("CoolMod-v1.0/cool_mod.asi", b"MZ_ASI_STUB"),
                ("CoolMod-v1.0/cool_mod.ini", b"[Settings]\nenabled=1\n"),
            ],
        );
        let installed =
            install_mod_from_zip(&paths, &wrapped_zip, default_meta("cool-mod", "Cool Mod"))
                .expect("install wrapped asi");
        assert_eq!(installed.kind, ModKind::AsiPlugin);
        assert_eq!(installed.entry_dlls.len(), 1);
        assert!(installed.entry_dlls[0].ends_with("cool_mod.asi"));
        assert_eq!(installed.config_files.len(), 1);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn multi_variant_and_real_vise_proxy_mods_classify_cleanly_without_bin_clutter() {
        let (base, paths) = make_test_paths("variants");

        // Multi-variant VCPDFR-style zip
        let mv_zip = base.join("vcpdfr_mock.zip");
        write_zip(
            &mv_zip,
            &[
                ("Standalone (No Menyoo Required)/winmm.dll", b"MZ_WINMM"),
                ("Standalone (No Menyoo Required)/vcpdfr.ini", b"duty=F9"),
                ("Menyoo DX12 Plugin/menyooStuff/plugins/vcpdfr.dll", b"MZ_MENYOO"),
                ("VISE ASI Plugin/vcpdfr.asi", b"MZ_VISE_ASI"),
                ("VISE ASI Plugin/vcpdfr.ini", b"duty=F9"),
            ],
        );
        let mv = install_mod_from_zip(&paths, &mv_zip, default_meta("vcpdfr", "VCPDFR"))
            .expect("install multi-variant");
        assert_eq!(mv.kind, ModKind::AsiPlugin);
        assert!(mv.install_root.to_string_lossy().contains("VISE ASI Plugin"));
        assert!(mv.overlay_files.is_empty());

        // Real True KBM release zip if available on this dev workstation
        let real_kbm = Path::new(r"C:\Emulatör\Gimzzy-Larp\release\GTA6-True-1-1-Mouse-KBM-v1.0.0.zip");
        if real_kbm.is_file() {
            let kbm = install_mod_from_zip(&paths, real_kbm, default_meta("true-kbm", "True KBM"))
                .expect("install real True KBM");
            assert_eq!(kbm.kind, ModKind::VisePlugin);
            assert!(kbm.entry_dlls[0].ends_with("true-kbm.g6mod.dll"));
            assert!(kbm.entry_dlls[0].is_file());
            assert!(kbm.install_root.join("true_kbm.ini").is_file());
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn staged_overlay_detects_collisions_and_preserves_preexisting_user_files_via_g6backup() {
        let (base, paths) = make_test_paths("staging");
        let fork_bin = base.join("fork_bin");
        std::fs::create_dir_all(&fork_bin).unwrap();

        // Pre-existing user dxgi.dll in fork_bin
        std::fs::write(fork_bin.join("dxgi.dll"), b"USER_ORIGINAL_DXGI").unwrap();

        let menyoo_zip = base.join("menyoo.zip");
        write_zip(
            &menyoo_zip,
            &[
                ("dxgi.dll", b"MENYOO_DXGI_BYTES"),
                ("menyooStuff/menyooConfig.ini", b"theme=dark"),
            ],
        );
        let reshade_zip = base.join("reshade.zip");
        write_zip(&reshade_zip, &[("dxgi.dll", b"RESHADE_DXGI_BYTES")]);

        install_mod_from_zip(&paths, &menyoo_zip, default_meta("menyoo-dx12", "Menyoo"))
            .expect("install menyoo");
        install_mod_from_zip(&paths, &reshade_zip, default_meta("reshade-dx12", "ReShade"))
            .expect("install reshade");

        let conflicts = detect_overlay_conflicts(&load_installed_mods(&paths));
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].relative_path, "dxgi.dll");
        assert!(prepare_mods_for_launch(&paths, &fork_bin, b"LOADER_WINMM").is_err());

        // Disable reshade -> conflict resolved, staging backs up user's dxgi.dll
        set_mod_enabled(&paths, "reshade-dx12", false, std::slice::from_ref(&fork_bin)).expect("disable reshade");
        prepare_mods_for_launch(&paths, &fork_bin, b"LOADER_WINMM").expect("stage menyoo");
        assert_eq!(std::fs::read(fork_bin.join("dxgi.dll")).unwrap(), b"MENYOO_DXGI_BYTES");
        assert!(fork_bin.join("dxgi.dll.g6backup").is_file());
        assert!(fork_bin.join("menyooStuff").join("menyooConfig.ini").is_file());
        assert_eq!(std::fs::read(fork_bin.join("winmm.dll")).unwrap(), b"LOADER_WINMM");

        // Disable menyoo and re-prepare -> user's original dxgi.dll is restored!
        set_mod_enabled(&paths, "menyoo-dx12", false, std::slice::from_ref(&fork_bin)).expect("disable menyoo");
        prepare_mods_for_launch(&paths, &fork_bin, b"LOADER_WINMM").expect("unstage menyoo");
        assert_eq!(std::fs::read(fork_bin.join("dxgi.dll")).unwrap(), b"USER_ORIGINAL_DXGI");
        assert!(!fork_bin.join("dxgi.dll.g6backup").exists());
        assert!(!fork_bin.join("menyooStuff").join("menyooConfig.ini").exists());

        // Clean all staged files removes loader winmm.dll and .gta6repo-staged.json too
        clean_all_staged_files(&fork_bin).expect("clean all staged");
        assert!(!fork_bin.join("winmm.dll").exists());
        assert!(!fork_bin.join(".gta6repo-staged.json").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn toggling_staged_overlay_off_immediately_unstages_from_fork_bins() {
        let (base, paths) = make_test_paths("toggle_unstage");
        let fork_bin = base.join("fork_bin");
        std::fs::create_dir_all(&fork_bin).unwrap();
        std::fs::write(fork_bin.join("dxgi.dll"), b"USER_DXGI").unwrap();

        let menyoo_zip = base.join("menyoo.zip");
        write_zip(&menyoo_zip, &[("dxgi.dll", b"MENYOO_DXGI")]);
        install_mod_from_zip(&paths, &menyoo_zip, default_meta("menyoo-dx12", "Menyoo")).unwrap();

        prepare_mods_for_launch(&paths, &fork_bin, b"LOADER_WINMM").unwrap();
        assert_eq!(std::fs::read(fork_bin.join("dxgi.dll")).unwrap(), b"MENYOO_DXGI");

        // Toggling OFF must immediately unstage dxgi.dll and restore USER_DXGI even before next launch!
        set_mod_enabled(&paths, "menyoo-dx12", false, std::slice::from_ref(&fork_bin)).unwrap();
        assert_eq!(std::fs::read(fork_bin.join("dxgi.dll")).unwrap(), b"USER_DXGI");
        assert!(!fork_bin.join("dxgi.dll.g6backup").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn extracts_7z_archives_with_single_folder_unwrap_regardless_of_extension() {
        let (base, paths) = make_test_paths("sevenz_mod");
        let src_dir = base.join("src_pkg").join("bin");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::write(src_dir.join("dxgi.dll"), b"OPTISCALER_7Z_BYTES").unwrap();
        std::fs::write(src_dir.join("OptiScaler.ini"), b"FgType=XeFG").unwrap();

        // Compress using sevenz_rust, then test BOTH .7z and .zip-named 7z payloads (as install_repo_mod saves)
        let sevenz_path = base.join("xemfg-pack.7z");
        sevenz_rust::compress_to_path(base.join("src_pkg"), &sevenz_path).expect("compress 7z");
        let downloaded_as_zip = base.join("xemfg-pack-123.zip");
        std::fs::copy(&sevenz_path, &downloaded_as_zip).unwrap();

        let rec = install_mod_from_zip(
            &paths,
            &downloaded_as_zip,
            default_meta("xemfg-on-larp", "XeMFG on LARP"),
        )
        .expect("install 7z mod");

        assert_eq!(rec.kind, ModKind::StagedOverlay);
        assert!(
            rec.overlay_files.iter().any(|f| f == "dxgi.dll"),
            "overlay_files was: {:?}, install_root: {}",
            rec.overlay_files,
            rec.install_root.display()
        );
        assert!(rec.overlay_files.iter().any(|f| f == "OptiScaler.ini"));
        assert!(rec.install_root.join("dxgi.dll").is_file());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn companion_files_and_game_bin_wrappers_are_staged_with_asi_mods() {
        let (base, paths) = make_test_paths("companion_asi");
        let zip_path = base.join("riptide-like.zip");
        let fork_bin = base.join("fork_bin");
        std::fs::create_dir_all(&fork_bin).unwrap();

        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            zw.start_file("LICENSE.txt", opts).unwrap();
            zw.write_all(b"MIT").unwrap();
            zw.start_file("game/bin/ViceHook.dll", opts).unwrap();
            zw.write_all(b"MZ-VICEHOOK").unwrap();
            zw.start_file("game/mods/Riptide.asi", opts).unwrap();
            zw.write_all(b"MZ-RIPTIDE").unwrap();
            zw.start_file("game/mods/Riptide/themes/midnight.ini", opts).unwrap();
            zw.write_all(b"[Theme]\naccent=pink\n").unwrap();
            zw.finish().unwrap();
        }

        let rec = install_mod_from_zip(
            &paths,
            &zip_path,
            default_meta("riptide-test", "Riptide Test"),
        )
        .expect("install mod with companion files");

        assert_eq!(rec.kind, ModKind::AsiPlugin);
        assert_eq!(rec.entry_dlls.len(), 1);
        assert!(rec.overlay_files.is_empty());

        let _manifest = prepare_mods_for_launch(&paths, &fork_bin, b"DUMMY_LOADER")
            .expect("prepare mods for launch");

        assert!(fork_bin.join("ViceHook.dll").is_file());
        assert!(fork_bin.join("mods/Riptide/themes/midnight.ini").is_file());

        let _ = std::fs::remove_dir_all(&base);
    }
}
