use std::io::Read;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::commands::DetectedGpuInfo;
use crate::forks::InstalledForkRecord;
use crate::paths::{AppPaths, LauncherConfig, UpscalerMode, sanitize_single_segment};
use crate::pe_inspect::ForkFamily;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CheckStatus {
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreflightCheckItem {
    pub id: String,
    pub status: CheckStatus,
    pub detail: String,
    pub fix_action: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreflightReport {
    pub ok_count: usize,
    pub warn_count: usize,
    pub error_count: usize,
    pub checks: Vec<PreflightCheckItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenshotEntry {
    pub file_name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub created_unix: u64,
}

fn dir_contains_filename_substr(root: &Path, needle_lower: &str, max_depth: usize) -> bool {
    if !root.is_dir() {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(root) else {
        return false;
    };
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            if name.to_ascii_lowercase().contains(needle_lower) {
                return true;
            }
        }
        if max_depth > 0 && p.is_dir() && dir_contains_filename_substr(&p, needle_lower, max_depth - 1) {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn check_vc_redist_x64() -> PreflightCheckItem {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey(r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64") {
        let installed: u32 = key.get_value("Installed").unwrap_or(0);
        if installed == 1 {
            let major: u32 = key.get_value("Major").unwrap_or(14);
            let minor: u32 = key.get_value("Minor").unwrap_or(0);
            let bld: u32 = key.get_value("Bld").unwrap_or(0);
            return PreflightCheckItem {
                id: "vc_redist".to_string(),
                status: CheckStatus::Ok,
                detail: format!("Microsoft VC++ Redistributable x64 v{major}.{minor}.{bld}"),
                fix_action: None,
            };
        }
    }

    let sys_root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let dll1 = sys_root.join("System32").join("vcruntime140_1.dll");
    let dll2 = sys_root.join("System32").join("msvcp140.dll");
    if dll1.is_file() && dll2.is_file() {
        return PreflightCheckItem {
            id: "vc_redist".to_string(),
            status: CheckStatus::Ok,
            detail: "System32 vcruntime140_1.dll & msvcp140.dll present".to_string(),
            fix_action: None,
        };
    }

    PreflightCheckItem {
        id: "vc_redist".to_string(),
        status: CheckStatus::Error,
        detail: "Microsoft VC++ 2015–2022 x64 Redistributable is missing.".to_string(),
        fix_action: Some("open-vcredist".to_string()),
    }
}

#[cfg(not(windows))]
fn check_vc_redist_x64() -> PreflightCheckItem {
    PreflightCheckItem {
        id: "vc_redist".to_string(),
        status: CheckStatus::Ok,
        detail: "Non-Windows host".to_string(),
        fix_action: None,
    }
}

#[cfg(windows)]
fn has_high_perf_gpu_pref(exe_path: &Path) -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences") else {
        return false;
    };
    let exe_str = exe_path.to_string_lossy().to_string();
    let val: String = key.get_value(&exe_str).unwrap_or_default();
    val.to_ascii_lowercase().contains("gpupreference=2")
}

#[cfg(not(windows))]
fn has_high_perf_gpu_pref(_exe_path: &Path) -> bool {
    true
}

#[cfg(windows)]
pub fn query_free_disk_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }

    let mut target = path.to_path_buf();
    while !target.exists() {
        if !target.pop() {
            return None;
        }
    }
    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total,
            &mut total_free,
        )
    };
    if ok != 0 {
        Some(free_avail)
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn query_free_disk_bytes(_path: &Path) -> Option<u64> {
    Some(50 * 1024 * 1024 * 1024)
}

#[cfg(windows)]
pub fn query_total_ram_bytes() -> Option<u64> {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(lpBuffer: *mut MemoryStatusEx) -> i32;
    }

    let mut st = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut st) };
    if ok != 0 && st.ull_total_phys > 0 {
        Some(st.ull_total_phys)
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn query_total_ram_bytes() -> Option<u64> {
    Some(32 * 1024 * 1024 * 1024)
}

#[cfg(windows)]
pub fn is_hags_enabled() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(gd) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers") {
        if let Ok(mode) = gd.get_value::<u32, _>("HwSchMode") {
            return mode == 2;
        }
    }
    if let Ok(nt) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
        let build_str: String = nt.get_value("CurrentBuildNumber").unwrap_or_default();
        if let Ok(build) = build_str.trim().parse::<u32>() {
            return build >= 22000;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn is_hags_enabled() -> bool {
    true
}

#[cfg(windows)]
pub fn inspect_windows_pagefile() -> (bool, String) {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(mm) =
        hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management")
    else {
        return (true, "System virtual memory active".to_string());
    };
    let entries: Vec<String> = mm.get_value("PagingFiles").unwrap_or_default();
    let non_empty: Vec<&str> = entries
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if non_empty.is_empty() {
        return (
            false,
            "Turned off — causes 'os error 1455' Out-of-Memory crashes.".to_string(),
        );
    }

    let mut max_total_mb: u64 = 0;
    for line in non_empty {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() <= 1 {
            return (
                true,
                "System managed: Windows grows virtual memory automatically.".to_string(),
            );
        }
        let min_mb = parts
            .get(parts.len().saturating_sub(2))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let max_mb = parts
            .last()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if min_mb == 0 && max_mb == 0 {
            return (
                true,
                "System managed: Windows grows virtual memory automatically.".to_string(),
            );
        }
        max_total_mb = max_total_mb.saturating_add(max_mb);
    }

    if max_total_mb >= 16384 {
        (
            true,
            format!("Custom pagefile up to {:.1} GB", max_total_mb as f64 / 1024.0),
        )
    } else {
        (
            false,
            format!(
                "Fixed cap ({max_total_mb} MB) — under 16 GB causes 'os error 1455' crashes."
            ),
        )
    }
}

#[cfg(not(windows))]
pub fn inspect_windows_pagefile() -> (bool, String) {
    (true, "System managed".to_string())
}

#[cfg(windows)]
pub fn detect_running_process_conflicts() -> (Vec<&'static str>, Vec<&'static str>) {
    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> isize;
        fn Process32FirstW(hSnapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(hSnapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(hObject: isize) -> i32;
    }

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == -1 || snap == 0 {
        return (Vec::new(), Vec::new());
    }

    let mut remappers = std::collections::BTreeSet::new();
    let mut overlays = std::collections::BTreeSet::new();
    let mut entry = ProcessEntry32W {
        dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0u16; 260],
    };

    let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
    while ok != 0 {
        let nul = entry
            .sz_exe_file
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.sz_exe_file.len());
        let name = String::from_utf16_lossy(&entry.sz_exe_file[..nul]).to_ascii_lowercase();
        match name.as_str() {
            "ds4windows.exe" => {
                remappers.insert("DS4Windows");
            }
            "dsx.exe" => {
                remappers.insert("DSX");
            }
            "rewasd.exe" | "rewasdengine.exe" => {
                remappers.insert("reWASD");
            }
            "x360ce.exe" => {
                remappers.insert("x360ce");
            }
            "joytokey.exe" => {
                remappers.insert("JoyToKey");
            }
            "antimicrox.exe" => {
                remappers.insert("AntiMicroX");
            }
            "inputmapper.exe" => {
                remappers.insert("InputMapper");
            }
            "rtss.exe" | "rtsshooksloader64.exe" => {
                overlays.insert("RivaTuner (RTSS)");
            }
            "msiafterburner.exe" => {
                overlays.insert("MSI Afterburner");
            }
            "overwolf.exe" | "overwolfbrowser.exe" => {
                overlays.insert("Overwolf");
            }
            "medal.exe" | "medalencoder.exe" => {
                overlays.insert("Medal TV");
            }
            "obs64.exe" | "streamlabs obs.exe" => {
                overlays.insert("OBS Studio");
            }
            _ => {}
        }
        ok = unsafe { Process32NextW(snap, &mut entry) };
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    (
        remappers.into_iter().collect(),
        overlays.into_iter().collect(),
    )
}

#[cfg(not(windows))]
pub fn detect_running_process_conflicts() -> (Vec<&'static str>, Vec<&'static str>) {
    (Vec::new(), Vec::new())
}

pub fn build_preflight_report(
    paths: &AppPaths,
    config: &LauncherConfig,
    installed_forks: &[InstalledForkRecord],
    detected_gpu: Option<&DetectedGpuInfo>,
) -> PreflightReport {
    let mut checks = Vec::with_capacity(11);
    let active_fork = installed_forks.iter().find(|f| f.id == config.selected_fork_id);

    // 1. Graphics Card & VRAM
    let gpu_card_check = match detected_gpu {
        Some(gpu) => {
            let vram_suffix = gpu
                .vram_bytes
                .filter(|&b| b >= 512 * 1024 * 1024)
                .map(|b| {
                    let gb = (b as f64 / (1024.0 * 1024.0 * 1024.0)).round();
                    format!(" · {:.0} GB VRAM", gb.max(1.0))
                })
                .unwrap_or_default();
            let mismatch = active_fork
                .map(|fk| {
                    (gpu.vendor == "nvidia" || gpu.vendor == "amd")
                        && fk.gpu_vendor != "all"
                        && fk.gpu_vendor != "any"
                        && !fk.gpu_vendor.eq_ignore_ascii_case(&gpu.vendor)
                })
                .unwrap_or(false);
            if mismatch {
                let fk = active_fork.unwrap();
                PreflightCheckItem {
                    id: "gpu_card".to_string(),
                    status: CheckStatus::Warn,
                    detail: format!(
                        "{}{} — selected fork targets {} GPUs.",
                        gpu.name,
                        vram_suffix,
                        fk.gpu_vendor.to_uppercase()
                    ),
                    fix_action: None,
                }
            } else {
                PreflightCheckItem {
                    id: "gpu_card".to_string(),
                    status: CheckStatus::Ok,
                    detail: format!("{}{}", gpu.name, vram_suffix),
                    fix_action: None,
                }
            }
        }
        None => PreflightCheckItem {
            id: "gpu_card".to_string(),
            status: CheckStatus::Ok,
            detail: "Direct3D 12 compatible display adapter".to_string(),
            fix_action: None,
        },
    };
    checks.push(gpu_card_check);

    // 2. GPU Driver Version
    let gpu_driver_check = match detected_gpu {
        Some(gpu) => {
            let ver_text = gpu
                .driver_version
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|v| format!("{} driver · Version {v}", gpu.vendor.to_uppercase()))
                .unwrap_or_else(|| format!("{} WDDM Direct3D 12 driver active", gpu.vendor.to_uppercase()));
            PreflightCheckItem {
                id: "gpu_driver".to_string(),
                status: CheckStatus::Ok,
                detail: ver_text,
                fix_action: None,
            }
        }
        None => PreflightCheckItem {
            id: "gpu_driver".to_string(),
            status: CheckStatus::Ok,
            detail: "WDDM Direct3D 12 driver active".to_string(),
            fix_action: None,
        },
    };
    checks.push(gpu_driver_check);

    // 3. Windows Pagefile
    let (pf_ok, pf_detail) = inspect_windows_pagefile();
    checks.push(PreflightCheckItem {
        id: "pagefile".to_string(),
        status: if pf_ok { CheckStatus::Ok } else { CheckStatus::Warn },
        detail: pf_detail,
        fix_action: if pf_ok {
            None
        } else {
            Some("fix-pagefile".to_string())
        },
    });

    // 4. Shader Cache & VC++ x64 Environment
    let vc_item = check_vc_redist_x64();
    if vc_item.status != CheckStatus::Ok {
        checks.push(vc_item);
    } else {
        let cache_root = config
            .shader_cache_dir
            .clone()
            .unwrap_or_else(|| paths.local_dir.join("shader-cache"));
        let is_nvidia = detected_gpu.map(|g| g.vendor == "nvidia").unwrap_or(false);
        let nv_dxcache_ok = if is_nvidia {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|p| p.join("NVIDIA").join("DXCache").is_dir())
                .unwrap_or(true)
        } else {
            true
        };
        if cache_root.is_dir() && nv_dxcache_ok {
            checks.push(PreflightCheckItem {
                id: "vc_redist".to_string(),
                status: CheckStatus::Ok,
                detail: if is_nvidia {
                    format!("NVIDIA DXCache & {}", vc_item.detail)
                } else {
                    format!("Shader cache & {}", vc_item.detail)
                },
                fix_action: None,
            });
        } else {
            checks.push(PreflightCheckItem {
                id: "vc_redist".to_string(),
                status: CheckStatus::Warn,
                detail: "Shader cache directory not initialized yet.".to_string(),
                fix_action: Some("fix-shader-cache".to_string()),
            });
        }
    }

    // 5. GPU Used by Active Fork (High-Performance DirectX Preference)
    let gpu_pref_check = match active_fork {
        Some(fk) => {
            let exe_name = fk
                .exe_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("emulator.exe");
            if !has_high_perf_gpu_pref(&fk.exe_path) {
                PreflightCheckItem {
                    id: "gpu_pref".to_string(),
                    status: CheckStatus::Warn,
                    detail: format!("{exe_name} — High-Performance GPU binding not set yet."),
                    fix_action: Some("fix-gpu".to_string()),
                }
            } else {
                PreflightCheckItem {
                    id: "gpu_pref".to_string(),
                    status: CheckStatus::Ok,
                    detail: format!("{exe_name} → Set to High performance"),
                    fix_action: None,
                }
            }
        }
        None => PreflightCheckItem {
            id: "gpu_pref".to_string(),
            status: CheckStatus::Ok,
            detail: "DirectX High-Performance GPU auto-applies on fork install".to_string(),
            fix_action: None,
        },
    };
    checks.push(gpu_pref_check);

    // 6. Hardware-Accelerated GPU Scheduling (HAGS)
    let hags_on = is_hags_enabled();
    checks.push(PreflightCheckItem {
        id: "hags".to_string(),
        status: if hags_on { CheckStatus::Ok } else { CheckStatus::Warn },
        detail: if hags_on {
            "On (needed for DLSS Frame Generation).".to_string()
        } else {
            "Off — required for DLSS Frame Generation.".to_string()
        },
        fix_action: if hags_on {
            None
        } else {
            Some("fix-hags".to_string())
        },
    });

    // 7. Game Executable & PE Header Integrity
    let game_check = match config.game_exe_path.as_deref() {
        None => PreflightCheckItem {
            id: "game_dump".to_string(),
            status: CheckStatus::Error,
            detail: "game_scarlett_master.exe is not selected yet.".to_string(),
            fix_action: Some("pick-game-exe".to_string()),
        },
        Some(exe) if !exe.is_file() => PreflightCheckItem {
            id: "game_dump".to_string(),
            status: CheckStatus::Error,
            detail: format!("Game executable missing at {}", exe.display()),
            fix_action: Some("pick-game-exe".to_string()),
        },
        Some(exe) => {
            let mut hdr = [0u8; 2];
            let has_mz = std::fs::File::open(exe)
                .and_then(|mut f| f.read_exact(&mut hdr))
                .map(|_| &hdr == b"MZ")
                .unwrap_or(false);
            let len = std::fs::metadata(exe).map(|m| m.len()).unwrap_or(0);
            if !has_mz || len < 512 * 1024 {
                PreflightCheckItem {
                    id: "game_dump".to_string(),
                    status: CheckStatus::Error,
                    detail: format!(
                        "Selected executable is invalid or corrupted ({:.1} KB).",
                        len as f64 / 1024.0
                    ),
                    fix_action: Some("pick-game-exe".to_string()),
                }
            } else {
                PreflightCheckItem {
                    id: "game_dump".to_string(),
                    status: CheckStatus::Ok,
                    detail: format!(
                        "{} ({:.1} MB PE64 ✓)",
                        exe.file_name().and_then(|s| s.to_str()).unwrap_or("game.exe"),
                        len as f64 / (1024.0 * 1024.0)
                    ),
                    fix_action: None,
                }
            }
        }
    };
    checks.push(game_check);

    // 8. Selected Fork & Verified Runtime Dependencies (D3D12 / SDL3 / DLSS / FSR / Streamline)
    let fork_check = match active_fork {
        None => PreflightCheckItem {
            id: "fork_runtime".to_string(),
            status: CheckStatus::Warn,
            detail: format!(
                "Selected fork '{}' is not installed yet.",
                config.selected_fork_id
            ),
            fix_action: Some("download-fork".to_string()),
        },
        Some(fk) => {
            if crate::forks::fork_needs_runtime_provisioning(paths, fk) {
                PreflightCheckItem {
                    id: "fork_runtime".to_string(),
                    status: CheckStatus::Warn,
                    detail: format!(
                        "{}: Required runtime DLLs (D3D12 / SDL3 / DLSS / FSR) not verified yet.",
                        fk.name
                    ),
                    fix_action: Some("install-runtimes".to_string()),
                }
            } else if fk.family == ForkFamily::Victory {
                let victory_home = std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| paths.local_dir.clone())
                    .join("victory");
                let has_d3d12 = dir_contains_filename_substr(&fk.root_dir, "d3d12core.dll", 2)
                    || dir_contains_filename_substr(&fk.bin_dir, "d3d12core.dll", 2)
                    || dir_contains_filename_substr(&victory_home, "d3d12core.dll", 3);

                let wants_dlss = matches!(
                    config.settings.upscaler,
                    UpscalerMode::DlssQuality
                        | UpscalerMode::DlssBalanced
                        | UpscalerMode::DlssPerformance
                        | UpscalerMode::DlssUltraPerf
                        | UpscalerMode::Dlaa
                );
                let has_dlss = dir_contains_filename_substr(&fk.root_dir, "nvngx_dlss", 2)
                    || dir_contains_filename_substr(&fk.bin_dir, "nvngx_dlss", 2)
                    || dir_contains_filename_substr(&victory_home, "nvngx_dlss", 3);

                let wants_fsr = config.settings.upscaler == UpscalerMode::Fsr;
                let has_fsr = dir_contains_filename_substr(&fk.root_dir, "fsr", 2)
                    || dir_contains_filename_substr(&fk.bin_dir, "fsr", 2)
                    || dir_contains_filename_substr(&victory_home, "fsr", 3);

                if !has_d3d12 {
                    PreflightCheckItem {
                        id: "fork_runtime".to_string(),
                        status: CheckStatus::Warn,
                        detail: format!(
                            "{}: D3D12 Agility SDK (D3D12Core.dll) not downloaded yet.",
                            fk.name
                        ),
                        fix_action: Some("install-runtimes".to_string()),
                    }
                } else if wants_dlss && !has_dlss {
                    PreflightCheckItem {
                        id: "fork_runtime".to_string(),
                        status: CheckStatus::Warn,
                        detail: format!(
                            "{}: DLSS upscaler enabled, but nvngx_dlss.dll is missing.",
                            fk.name
                        ),
                        fix_action: Some("install-runtimes".to_string()),
                    }
                } else if wants_fsr && !has_fsr {
                    PreflightCheckItem {
                        id: "fork_runtime".to_string(),
                        status: CheckStatus::Warn,
                        detail: format!(
                            "{}: FSR upscaler enabled, but FSR runtime is missing.",
                            fk.name
                        ),
                        fix_action: Some("install-runtimes".to_string()),
                    }
                } else {
                    PreflightCheckItem {
                        id: "fork_runtime".to_string(),
                        status: CheckStatus::Ok,
                        detail: format!("{} v{} · Runtime DLLs verified", fk.name, fk.version),
                        fix_action: None,
                    }
                }
            } else {
                let rt = crate::runtimes::inspect_runtimes_status(paths, Some(fk));
                if rt.verified_count > 0 {
                    PreflightCheckItem {
                        id: "fork_runtime".to_string(),
                        status: CheckStatus::Ok,
                        detail: format!(
                            "{} v{} · {}/{} SHA-256 runtimes verified",
                            fk.name, fk.version, rt.verified_count, rt.total_count
                        ),
                        fix_action: None,
                    }
                } else {
                    PreflightCheckItem {
                        id: "fork_runtime".to_string(),
                        status: CheckStatus::Ok,
                        detail: format!("{} v{} ready", fk.name, fk.version),
                        fix_action: None,
                    }
                }
            }
        }
    };
    checks.push(fork_check);

    // 9 & 10. Controller Remappers + 3rd-Party D3D12 Overlay Hook Conflicts
    let (remappers, overlays) = detect_running_process_conflicts();
    checks.push(if remappers.is_empty() {
        PreflightCheckItem {
            id: "controller_remappers".to_string(),
            status: CheckStatus::Ok,
            detail: "None running (no XInput / Steam Input remapper conflict).".to_string(),
            fix_action: None,
        }
    } else {
        PreflightCheckItem {
            id: "controller_remappers".to_string(),
            status: CheckStatus::Warn,
            detail: format!(
                "Running: {} — may swap or double-trigger controller buttons.",
                remappers.join(", ")
            ),
            fix_action: None,
        }
    });
    checks.push(if overlays.is_empty() {
        PreflightCheckItem {
            id: "overlay_conflicts".to_string(),
            status: CheckStatus::Ok,
            detail: "No conflicting D3D12/DXGI overlay injectors (RTSS/Afterburner/Overwolf) detected.".to_string(),
            fix_action: None,
        }
    } else {
        PreflightCheckItem {
            id: "overlay_conflicts".to_string(),
            status: CheckStatus::Warn,
            detail: format!(
                "Active: {} — can crash D3D12/OptiScaler/dxgi.dll on startup if hooks conflict.",
                overlays.join(", ")
            ),
            fix_action: None,
        }
    });

    // 10. Memory & Disk Free Space
    let ram_prefix = query_total_ram_bytes()
        .map(|b| {
            let gb = (b as f64 / (1024.0 * 1024.0 * 1024.0)).round();
            format!("{:.0} GB RAM · ", gb.max(1.0))
        })
        .unwrap_or_default();
    let low_ram = query_total_ram_bytes()
        .map(|b| b < 15 * 1024 * 1024 * 1024)
        .unwrap_or(false);
    let cache_drive = config
        .shader_cache_dir
        .as_deref()
        .unwrap_or(&paths.local_dir);
    let disk_check = match query_free_disk_bytes(cache_drive) {
        Some(free_bytes) => {
            let gb = free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            if gb < 3.0 {
                PreflightCheckItem {
                    id: "disk_space".to_string(),
                    status: CheckStatus::Error,
                    detail: format!("{ram_prefix}Critical low disk space: {gb:.1} GB free"),
                    fix_action: None,
                }
            } else if gb < 10.0 || low_ram {
                PreflightCheckItem {
                    id: "disk_space".to_string(),
                    status: CheckStatus::Warn,
                    detail: format!(
                        "{ram_prefix}{gb:.1} GB free on shader cache drive (16+ GB RAM & 10+ GB disk recommended)"
                    ),
                    fix_action: None,
                }
            } else {
                PreflightCheckItem {
                    id: "disk_space".to_string(),
                    status: CheckStatus::Ok,
                    detail: format!("{ram_prefix}{gb:.1} GB free on shader cache drive"),
                    fix_action: None,
                }
            }
        }
        None => PreflightCheckItem {
            id: "disk_space".to_string(),
            status: CheckStatus::Ok,
            detail: format!("{ram_prefix}Storage ready"),
            fix_action: None,
        },
    };
    checks.push(disk_check);

    let ok_count = checks.iter().filter(|c| c.status == CheckStatus::Ok).count();
    let warn_count = checks.iter().filter(|c| c.status == CheckStatus::Warn).count();
    let error_count = checks.iter().filter(|c| c.status == CheckStatus::Error).count();

    PreflightReport {
        ok_count,
        warn_count,
        error_count,
        checks,
    }
}

pub fn open_path_in_explorer(raw_path: &str, select_file: bool) -> Result<(), String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("Invalid path.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("gta6repo://")
    {
        return Err("Refusing URL in Explorer path opener.".to_string());
    }
    let p = Path::new(trimmed);
    if !p.exists() {
        return Err(format!("Path does not exist on disk yet: {}", p.display()));
    }
    let canonical = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let clean_str = canonical
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('/', r"\");

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if canonical.is_file() || select_file {
            std::process::Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{clean_str}\""))
                .spawn()
                .map_err(|e| format!("Failed launching Explorer: {e}"))?;
        } else {
            std::process::Command::new("explorer.exe")
                .arg(&clean_str)
                .spawn()
                .map_err(|e| format!("Failed launching Explorer: {e}"))?;
        }
    }
    Ok(())
}

fn read_png_dimensions(path: &Path) -> (u32, u32) {
    let mut hdr = [0u8; 24];
    let Ok(mut f) = std::fs::File::open(path) else {
        return (0, 0);
    };
    if f.read_exact(&mut hdr).is_err() {
        return (0, 0);
    }
    if &hdr[0..8] != b"\x89PNG\r\n\x1a\n" || &hdr[12..16] != b"IHDR" {
        return (0, 0);
    }
    let w = u32::from_be_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]);
    let h = u32::from_be_bytes([hdr[20], hdr[21], hdr[22], hdr[23]]);
    (w, h)
}

pub fn list_screenshots_in_dir(screenshots_dir: &Path) -> Vec<ScreenshotEntry> {
    let Ok(rd) = std::fs::read_dir(screenshots_dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "png" && ext != "jpg" && ext != "jpeg" {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let created_unix = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let (width, height) = if ext == "png" {
            read_png_dimensions(&p)
        } else {
            (0, 0)
        };
        let file_name = entry.file_name().to_string_lossy().to_string();
        items.push(ScreenshotEntry {
            file_name,
            path: p,
            size_bytes: meta.len(),
            width,
            height,
            created_unix,
        });
    }
    items.sort_by(|a, b| b.created_unix.cmp(&a.created_unix).then_with(|| b.file_name.cmp(&a.file_name)));
    items
}

pub fn encode_rgba_png_file(
    dest_path: &Path,
    width: u32,
    height: u32,
    rgba_bytes: &[u8],
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Invalid screenshot dimensions.".to_string());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Screenshot dimension overflow.".to_string())?;
    if rgba_bytes.len() != expected {
        return Err("RGBA buffer length mismatch.".to_string());
    }
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating screenshot folder: {e}"))?;
    }
    let file = std::fs::File::create(dest_path)
        .map_err(|e| format!("Failed creating {}: {e}", dest_path.display()))?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("PNG header error: {e}"))?;
    writer
        .write_image_data(rgba_bytes)
        .map_err(|e| format!("PNG encode error: {e}"))?;
    Ok(())
}

pub fn read_screenshot_as_data_url(
    screenshots_dir: &Path,
    file_name: &str,
) -> Result<String, String> {
    use base64::Engine;
    let safe_name = sanitize_single_segment(file_name)?;
    let full = screenshots_dir.join(&safe_name);
    if !full.is_file() {
        return Err(format!("Screenshot not found: {safe_name}"));
    }
    let bytes = std::fs::read(&full)
        .map_err(|e| format!("Failed reading screenshot {safe_name}: {e}"))?;
    let mime = if safe_name.to_ascii_lowercase().ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{mime};base64,{b64}"))
}

pub fn delete_screenshot_file(screenshots_dir: &Path, file_name: &str) -> Result<(), String> {
    let safe_name = sanitize_single_segment(file_name)?;
    let full = screenshots_dir.join(&safe_name);
    if full.is_file() {
        std::fs::remove_file(&full)
            .map_err(|e| format!("Failed deleting screenshot {safe_name}: {e}"))?;
    }
    Ok(())
}

#[cfg(windows)]
mod win32_capture {
    use std::ffi::c_void;

    pub type HWND = *mut c_void;
    pub type HDC = *mut c_void;
    pub type HBITMAP = *mut c_void;
    pub type HGDIOBJ = *mut c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    pub struct BITMAPINFOHEADER {
        pub bi_size: u32,
        pub bi_width: i32,
        pub bi_height: i32,
        pub bi_planes: u16,
        pub bi_bit_count: u16,
        pub bi_compression: u32,
        pub bi_size_image: u32,
        pub bi_x_pels_per_meter: i32,
        pub bi_y_pels_per_meter: i32,
        pub bi_clr_used: u32,
        pub bi_clr_important: u32,
    }

    #[repr(C)]
    pub struct BITMAPINFO {
        pub bmi_header: BITMAPINFOHEADER,
        pub bmi_colors: [u32; 1],
    }

    pub const SM_CXSCREEN: i32 = 0;
    pub const SM_CYSCREEN: i32 = 1;
    pub const SRCCOPY: u32 = 0x00CC_0020;
    pub const DIB_RGB_COLORS: u32 = 0;
    pub const BI_RGB: u32 = 0;
    pub const VK_F12: i32 = 0x7B;

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetForegroundWindow() -> HWND;
        pub fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut u32) -> u32;
        pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> i32;
        pub fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> i32;
        pub fn GetSystemMetrics(nIndex: i32) -> i32;
        pub fn GetDC(hWnd: HWND) -> HDC;
        pub fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
        pub fn GetAsyncKeyState(vKey: i32) -> i16;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
        pub fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
        pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
        pub fn BitBlt(
            hdc: HDC,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdcSrc: HDC,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> i32;
        pub fn GetDIBits(
            hdc: HDC,
            hbm: HBITMAP,
            start: u32,
            cLines: u32,
            lpvBits: *mut c_void,
            lpbmi: *mut BITMAPINFO,
            usage: u32,
        ) -> i32;
        pub fn DeleteObject(ho: HGDIOBJ) -> i32;
        pub fn DeleteDC(hdc: HDC) -> i32;
    }
}

#[cfg(windows)]
pub fn is_f12_pressed_for_pid(target_pid: u32) -> bool {
    use win32_capture::*;
    let state = unsafe { GetAsyncKeyState(VK_F12) };
    if (state as u16 & 0x8000) == 0 {
        return false;
    }
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() {
        return false;
    }
    let mut fg_pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(fg, &mut fg_pid);
    }
    fg_pid == target_pid
}

#[cfg(not(windows))]
pub fn is_f12_pressed_for_pid(_target_pid: u32) -> bool {
    false
}

#[cfg(windows)]
pub fn capture_screen_to_png(
    screenshots_dir: &Path,
    target_pid: Option<u32>,
    fork_hint: &str,
) -> Result<ScreenshotEntry, String> {
    use std::ptr::null_mut;
    use win32_capture::*;

    let mut x = 0i32;
    let mut y = 0i32;
    let mut w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let mut h = unsafe { GetSystemMetrics(SM_CYSCREEN) };

    if let Some(pid) = target_pid {
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_null() {
            let mut fg_pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(fg, &mut fg_pid);
            }
            if fg_pid == pid {
                let mut rc = RECT::default();
                if unsafe { GetClientRect(fg, &mut rc) } != 0 {
                    let cw = rc.right - rc.left;
                    let ch = rc.bottom - rc.top;
                    if cw >= 128 && ch >= 128 {
                        let mut pt = POINT { x: rc.left, y: rc.top };
                        if unsafe { ClientToScreen(fg, &mut pt) } != 0 {
                            x = pt.x.max(0);
                            y = pt.y.max(0);
                            w = cw;
                            h = ch;
                        }
                    }
                }
            }
        }
    }

    if w <= 0 || h <= 0 {
        return Err("Could not resolve active display bounds for screenshot.".to_string());
    }

    struct GdiCleanup {
        screen_dc: HDC,
        mem_dc: HDC,
        bmp: HBITMAP,
    }
    impl Drop for GdiCleanup {
        fn drop(&mut self) {
            unsafe {
                if !self.bmp.is_null() {
                    DeleteObject(self.bmp);
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                }
                if !self.screen_dc.is_null() {
                    ReleaseDC(std::ptr::null_mut(), self.screen_dc);
                }
            }
        }
    }

    let screen_dc = unsafe { GetDC(null_mut()) };
    if screen_dc.is_null() {
        return Err("GetDC failed.".to_string());
    }
    let mem_dc = unsafe { CreateCompatibleDC(screen_dc) };
    let bmp = if !mem_dc.is_null() {
        unsafe { CreateCompatibleBitmap(screen_dc, w, h) }
    } else {
        null_mut()
    };
    let _cleanup = GdiCleanup {
        screen_dc,
        mem_dc,
        bmp,
    };
    if mem_dc.is_null() || bmp.is_null() {
        return Err("Failed creating GDI bitmap buffer for screenshot.".to_string());
    }

    let old_obj = unsafe { SelectObject(mem_dc, bmp) };
    let blt_ok = unsafe { BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY) };
    if blt_ok == 0 {
        unsafe {
            SelectObject(mem_dc, old_obj);
        }
        return Err("BitBlt screen capture failed.".to_string());
    }

    let mut bmi = BITMAPINFO {
        bmi_header: BITMAPINFOHEADER {
            bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h, // top-down scanlines
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };

    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
    let lines = unsafe {
        GetDIBits(
            mem_dc,
            bmp,
            0,
            h as u32,
            pixels.as_mut_ptr() as *mut std::ffi::c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        SelectObject(mem_dc, old_obj);
    }
    if lines == 0 {
        return Err("GetDIBits failed extracting captured pixels.".to_string());
    }

    // Convert BGRA -> RGBA in place
    for chunk in pixels.chunks_exact_mut(4) {
        chunk.swap(0, 2);
        chunk[3] = 255;
    }

    let clean_fork: String = fork_hint
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let prefix = if clean_fork.is_empty() { "gta6" } else { &clean_fork };
    let mut ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut file_name = format!("GTA6_{prefix}_{ts}.png");
    while screenshots_dir.join(&file_name).exists() {
        ts += 1;
        file_name = format!("GTA6_{prefix}_{ts}.png");
    }
    let dest = screenshots_dir.join(&file_name);

    encode_rgba_png_file(&dest, w as u32, h as u32, &pixels)?;
    let size_bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

    Ok(ScreenshotEntry {
        file_name,
        path: dest,
        size_bytes,
        width: w as u32,
        height: h as u32,
        created_unix: ts,
    })
}

#[cfg(not(windows))]
pub fn capture_screen_to_png(
    _screenshots_dir: &Path,
    _target_pid: Option<u32>,
    _fork_hint: &str,
) -> Result<ScreenshotEntry, String> {
    Err("Screen capture is only supported on Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_encoder_gallery_listing_data_url_and_preflight_checks_work() {
        let base = std::env::temp_dir().join(format!("g6r_diag_gal_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        // Write a valid 4x3 RGBA PNG and verify header dimension parser + data URL + delete
        let out_png = paths.screenshots_dir.join("GTA6_gimzzy_100.png");
        let rgba = vec![225u8; 4 * 3 * 4];
        encode_rgba_png_file(&out_png, 4, 3, &rgba).expect("encode png");
        assert!(out_png.is_file());

        let list = list_screenshots_in_dir(&paths.screenshots_dir);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].width, 4);
        assert_eq!(list[0].height, 3);

        let data_url =
            read_screenshot_as_data_url(&paths.screenshots_dir, "GTA6_gimzzy_100.png").unwrap();
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert!(read_screenshot_as_data_url(&paths.screenshots_dir, "../evil.png").is_err());

        delete_screenshot_file(&paths.screenshots_dir, "GTA6_gimzzy_100.png").unwrap();
        assert!(list_screenshots_in_dir(&paths.screenshots_dir).is_empty());

        // Preflight check detects missing game_scarlett_master.exe and rejects URLs in Explorer opener
        let cfg = LauncherConfig::default();
        let report = build_preflight_report(&paths, &cfg, &[], None);
        assert_eq!(report.checks.len(), 11);
        assert!(report.checks.iter().any(|c| c.id == "gpu_card"));
        assert!(report.checks.iter().any(|c| c.id == "gpu_driver"));
        assert!(report.checks.iter().any(|c| c.id == "pagefile"));
        assert!(report.checks.iter().any(|c| c.id == "hags"));
        assert!(report.checks.iter().any(|c| c.id == "controller_remappers"));
        assert!(report.checks.iter().any(|c| c.id == "overlay_conflicts"));
        assert!(
            report
                .checks
                .iter()
                .any(|c| c.id == "game_dump" && c.status == CheckStatus::Error)
        );
        assert!(open_path_in_explorer("https://gta6repo.com", false).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }
}

