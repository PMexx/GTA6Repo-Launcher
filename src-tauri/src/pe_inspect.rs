use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ForkFamily {
    Larp,
    Victory,
}

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let b = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let b = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn rva_to_offset(pe: &[u8], sections_off: usize, num_sections: usize, rva: u32) -> Option<usize> {
    for i in 0..num_sections {
        let sec = sections_off.checked_add(i * 40)?;
        let virt_size = read_u32_le(pe, sec + 8)?;
        let virt_addr = read_u32_le(pe, sec + 12)?;
        let raw_size = read_u32_le(pe, sec + 16)?;
        let raw_ptr = read_u32_le(pe, sec + 20)?;
        let span = virt_size.max(raw_size);
        if rva >= virt_addr && rva < virt_addr.saturating_add(span) {
            let delta = (rva - virt_addr) as usize;
            let file_off = (raw_ptr as usize).checked_add(delta)?;
            if file_off < pe.len() {
                return Some(file_off);
            }
        }
    }
    None
}

pub fn pe_exports_symbol(pe: &[u8], symbol: &str) -> bool {
    if symbol.is_empty() || pe.len() < 0x100 || read_u16_le(pe, 0) != Some(0x5A4D) {
        return false;
    }
    let Some(pe_off) = read_u32_le(pe, 0x3C).map(|v| v as usize) else {
        return false;
    };
    if pe.get(pe_off..pe_off + 4) != Some(b"PE\0\0") {
        return false;
    }
    let Some(num_sections) = read_u16_le(pe, pe_off + 6).map(|v| v as usize) else {
        return false;
    };
    let Some(opt_size) = read_u16_le(pe, pe_off + 20).map(|v| v as usize) else {
        return false;
    };
    let opt_off = pe_off + 24;
    let sections_off = opt_off + opt_size;
    let magic = read_u16_le(pe, opt_off).unwrap_or(0);
    let data_dir_off = match magic {
        0x20B => opt_off + 112, // PE32+
        0x10B => opt_off + 96,  // PE32
        _ => return false,
    };
    let exp_rva = read_u32_le(pe, data_dir_off).unwrap_or(0);
    let exp_size = read_u32_le(pe, data_dir_off + 4).unwrap_or(0);
    if exp_rva == 0 || exp_size == 0 {
        return false;
    }
    let Some(exp_off) = rva_to_offset(pe, sections_off, num_sections, exp_rva) else {
        return false;
    };
    let num_names = read_u32_le(pe, exp_off + 24).unwrap_or(0) as usize;
    let names_rva = read_u32_le(pe, exp_off + 32).unwrap_or(0);
    if num_names == 0 || names_rva == 0 {
        return false;
    }
    let Some(names_off) = rva_to_offset(pe, sections_off, num_sections, names_rva) else {
        return false;
    };
    let target = symbol.as_bytes();
    for i in 0..num_names.min(65536) {
        let Some(name_rva) = read_u32_le(pe, names_off + i * 4) else {
            break;
        };
        let Some(str_off) = rva_to_offset(pe, sections_off, num_sections, name_rva) else {
            continue;
        };
        let Some(tail) = pe.get(str_off..) else {
            continue;
        };
        let nul = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        if &tail[..nul] == target {
            return true;
        }
    }
    false
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForkBinaryCapabilities {
    pub family: ForkFamily,
    pub has_emulator_markers: bool,
    pub supports_console_flag: bool,
    pub supports_stream_budget_flag: bool,
    pub supports_get_d3d12: bool,
    pub needs_sdl3_dll: bool,
    pub supports_larp_upscaler_env: bool,
    pub supports_prepare_shaders: bool,
    pub custom_env_prefixes: Vec<String>,
}

/// Scans binary bytes for `<PREFIX>_CACHE_DIR` or `<PREFIX>_FRAME_RATE` (e.g. `JAXE`, `VESPER`, `LEONIDA`)
/// so future forks that rename `LARP_*` / `VICTORY_*` environment variables work automatically.
pub fn extract_custom_env_prefixes(bytes: &[u8]) -> Vec<String> {
    let mut found = std::collections::BTreeSet::new();
    for suffix in [&b"_CACHE_DIR"[..], &b"_FRAME_RATE"[..], &b"_DATA_DIR"[..]] {
        if bytes.len() <= suffix.len() + 3 {
            continue;
        }
        let mut i = 0usize;
        while i + suffix.len() <= bytes.len() {
            if &bytes[i..i + suffix.len()] == suffix {
                let mut start = i;
                while start > 0 {
                    let c = bytes[start - 1];
                    if c.is_ascii_uppercase() || c.is_ascii_digit() {
                        start -= 1;
                    } else {
                        break;
                    }
                }
                let len = i - start;
                if (3..=16).contains(&len) && bytes[start].is_ascii_uppercase() {
                    if let Ok(prefix) = std::str::from_utf8(&bytes[start..i]) {
                        if prefix != "LARP" && prefix != "VICTORY" && prefix != "SHADER" {
                            found.insert(prefix.to_string());
                        }
                    }
                }
                i += suffix.len();
            } else {
                i += 1;
            }
        }
    }
    found.into_iter().collect()
}

pub fn detect_fork_family_from_bytes(bytes: &[u8]) -> Option<ForkFamily> {
    let has_victory_cfg = contains_subslice(bytes, b"VICTORY_HOME")
        || contains_subslice(bytes, b"VICTORY_MENU_")
        || contains_subslice(bytes, b"victory-settings.txt")
        || contains_subslice(bytes, b"darner-settings.txt")
        || contains_subslice(bytes, b"get-d3d12");
    let has_larp_cfg = contains_subslice(bytes, b"LARP_CACHE_DIR")
        || contains_subslice(bytes, b"LARP_DATA_DIR")
        || contains_subslice(bytes, b"LARP_FRAME_RATE");

    if has_larp_cfg && !has_victory_cfg {
        return Some(ForkFamily::Larp);
    }
    if has_victory_cfg {
        return Some(ForkFamily::Victory);
    }
    if contains_subslice(bytes, b"LEONIDA_") || contains_subslice(bytes, b"VESPER_") {
        return Some(ForkFamily::Victory);
    }
    if contains_subslice(bytes, b"JAXE_") {
        return Some(ForkFamily::Larp);
    }
    None
}

pub fn inspect_emulator_bytes(bytes: &[u8], stem_hint: &str) -> ForkBinaryCapabilities {
    let by_bytes = detect_fork_family_from_bytes(bytes);
    let stem = stem_hint.trim().to_ascii_lowercase();
    let family = by_bytes.unwrap_or_else(|| {
        if stem.contains("victory")
            || stem.contains("darner")
            || stem.contains("mandy")
            || stem.contains("leonida")
            || stem.contains("vesper")
            || stem.contains("foxhound")
            || stem.contains("oceandrive")
        {
            ForkFamily::Victory
        } else {
            // Safe universal default for any new/unknown future fork binary
            ForkFamily::Larp
        }
    });

    // Rust clap stores `#[arg(long)] console` as `"console"` + `"series-s"` (without leading `--`)
    let supports_console_flag =
        contains_subslice(bytes, b"--console") || contains_subslice(bytes, b"series-s");
    let supports_stream_budget_flag =
        contains_subslice(bytes, b"--stream-budget") || contains_subslice(bytes, b"stream-budget");
    let supports_get_d3d12 = contains_subslice(bytes, b"get-d3d12");
    let needs_sdl3_dll = contains_subslice(bytes, b"SDL3.dll");
    let supports_larp_upscaler_env =
        contains_subslice(bytes, b"LARP_UPSCALER") && contains_subslice(bytes, b"LARP_FRAME_GENERATION");
    let supports_prepare_shaders = contains_subslice(bytes, b"prepare-shaders");
    let has_emulator_markers = by_bytes.is_some()
        || contains_subslice(bytes, b"--execute")
        || supports_stream_budget_flag
        || supports_get_d3d12
        || contains_subslice(bytes, b"game_scarlett");

    ForkBinaryCapabilities {
        family,
        has_emulator_markers,
        supports_console_flag,
        supports_stream_budget_flag,
        supports_get_d3d12,
        needs_sdl3_dll,
        supports_larp_upscaler_env,
        supports_prepare_shaders,
        custom_env_prefixes: extract_custom_env_prefixes(bytes),
    }
}

static PE_CAPS_MEMO: OnceLock<Mutex<HashMap<PathBuf, (u64, u128, ForkBinaryCapabilities)>>> =
    OnceLock::new();

pub fn inspect_emulator_binary(exe_path: &Path) -> Result<ForkBinaryCapabilities, String> {
    let meta = std::fs::metadata(exe_path)
        .map_err(|e| format!("Failed reading executable metadata {}: {e}", exe_path.display()))?;
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let memo = PE_CAPS_MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = memo.lock() {
        if let Some((c_len, c_mt, caps)) = guard.get(exe_path) {
            if *c_len == len && *c_mt == mtime {
                return Ok(caps.clone());
            }
        }
    }

    let bytes = std::fs::read(exe_path)
        .map_err(|e| format!("Failed reading executable {}: {e}", exe_path.display()))?;
    if bytes.len() < 2 || &bytes[0..2] != b"MZ" {
        return Err(format!(
            "File is not a valid Windows PE executable: {}",
            exe_path.display()
        ));
    }
    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let caps = inspect_emulator_bytes(&bytes, stem);
    if let Ok(mut guard) = memo.lock() {
        guard.insert(exe_path.to_path_buf(), (len, mtime, caps.clone()));
    }
    Ok(caps)
}

pub fn detect_fork_family_from_exe(exe_path: &Path) -> Result<ForkFamily, String> {
    Ok(inspect_emulator_binary(exe_path)?.family)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pe_exports_symbol_detects_win32_and_vise_exports_accurately() {
        let winmm_bytes = std::fs::read(r"C:\Windows\System32\winmm.dll").expect("read winmm.dll");
        assert!(pe_exports_symbol(&winmm_bytes, "timeBeginPeriod"));
        assert!(pe_exports_symbol(&winmm_bytes, "PlaySoundW"));
        assert!(!pe_exports_symbol(&winmm_bytes, "vise_plugin_init"));

        let true_kbm_dll = Path::new(r"C:\Emulatör\Gimzzy-Larp\bin\xinput1_4.dll");
        if true_kbm_dll.is_file() {
            let bytes = std::fs::read(true_kbm_dll).expect("read true_kbm");
            assert!(pe_exports_symbol(&bytes, "vise_plugin_init"));
        }
    }

    #[test]
    fn detect_fork_family_identifies_larp_and_victory_binaries() {
        assert_eq!(
            detect_fork_family_from_bytes(b"header...LARP_CACHE_DIR...LARP_FRAME_RATE..."),
            Some(ForkFamily::Larp)
        );
        assert_eq!(
            detect_fork_family_from_bytes(b"header...VICTORY_HOME...VICTORY_MENU_CONSOLE..."),
            Some(ForkFamily::Victory)
        );

        let larp_exe = Path::new(r"C:\Emulatör\GimzzyLarpv3\bin\larp.exe");
        if larp_exe.is_file() {
            assert_eq!(
                detect_fork_family_from_exe(larp_exe).expect("detect larp.exe"),
                ForkFamily::Larp
            );
        }

        let victory_exe = Path::new(r"C:\Emulatör\VIctoryLauncher-1.3.10\victory.exe");
        if victory_exe.is_file() {
            assert_eq!(
                detect_fork_family_from_exe(victory_exe).expect("detect victory.exe"),
                ForkFamily::Victory
            );
        }
    }
}
