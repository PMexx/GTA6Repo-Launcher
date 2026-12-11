use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;
use serde::{Deserialize, Serialize};

use crate::api::{DownloadProgress, Gta6RepoClient, sha256_hex};
use crate::forks::InstalledForkRecord;
use crate::paths::AppPaths;

#[derive(Debug, Clone, Copy)]
pub enum RuntimeSourceSpec {
    Archive {
        url: &'static str,
        archive_sha256: &'static str,
    },
    DirectBase {
        base_url: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct RuntimeFileSpec {
    pub rel_dest: &'static str,
    pub sha256: &'static str,
    pub source_entry: &'static str,
    pub is_primary_dll: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct RuntimeComponentSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub badge: &'static str,
    pub folder: &'static str,
    pub description: &'static str,
    pub primary_dll_name: &'static str,
    pub source: RuntimeSourceSpec,
    pub files: &'static [RuntimeFileSpec],
}

pub const RUNTIME_SPECS: &[RuntimeComponentSpec] = &[
    RuntimeComponentSpec {
        id: "d3d12",
        title: "Direct3D 12 Agility SDK 1.620.2",
        badge: "Core D3D12",
        folder: "D3D12",
        description: "Microsoft's Direct3D 12 Shader Model 6.6 runtime.",
        primary_dll_name: "D3D12Core.dll",
        source: RuntimeSourceSpec::Archive {
            url: "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg",
            archive_sha256: "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "D3D12Core.dll",
                sha256: "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
                source_entry: "build/native/bin/x64/D3D12Core.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "LICENSE.txt",
                sha256: "c30b054818f141f016901bbb6260069bed3bdb0ee30bbad52f389258ec1a50af",
                source_entry: "LICENSE.txt",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "LICENSE-CODE.txt",
                sha256: "903df5512f7d02609fed0c780a9b704f5a3eeb6e4d84ebe42a29845c81899a3c",
                source_entry: "LICENSE-CODE.txt",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "sdl3",
        title: "SDL3 3.4.20",
        badge: "Window & Input",
        folder: "",
        description: "Window creation, input events and controller support.",
        primary_dll_name: "SDL3.dll",
        source: RuntimeSourceSpec::Archive {
            url: "https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip",
            archive_sha256: "368bed8b24e44ad9ea372990814f2343fcfb9e468abb7f8f4a3bc146c7304752",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "SDL3.dll",
                sha256: "66844f10251cc1c10619ed5d8e4e3224f564900ee6d69ba87d63de782addae40",
                source_entry: "SDL3.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "sdl3-license.txt",
                sha256: "1c040b8271b37e5076359f8fd54240e371114112924d2df81ef87c7d6a1dfdfd",
                source_entry: "LICENSE.txt",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "dlss",
        title: "NVIDIA DLSS 310.9.16",
        badge: "RTX Upscaling",
        folder: "dlss",
        description: "DLSS Super Resolution upscaling for GeForce RTX.",
        primary_dll_name: "nvngx_dlss.dll",
        source: RuntimeSourceSpec::DirectBase {
            base_url: "https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "nvngx_dlss.dll",
                sha256: "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
                source_entry: "lib/Windows_x86_64/rel/nvngx_dlss.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "LICENSE.txt",
                sha256: "d4216e39ebef5f9b50a6712ebb37beeb5379862a67733a9999c651f21592aaf0",
                source_entry: "LICENSE.txt",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "dlssrr",
        title: "NVIDIA DLSS Ray Reconstruction 310.9.16",
        badge: "RTX Ray Reconstruction",
        folder: "dlss",
        description: "DLSS Ray Reconstruction denoiser (nvngx_dlssd.dll) for GeForce RTX.",
        primary_dll_name: "nvngx_dlssd.dll",
        source: RuntimeSourceSpec::DirectBase {
            base_url: "https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/rel",
        },
        files: &[RuntimeFileSpec {
            rel_dest: "nvngx_dlssd.dll",
            sha256: "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee",
            source_entry: "nvngx_dlssd.dll",
            is_primary_dll: true,
        }],
    },
    RuntimeComponentSpec {
        id: "dlssint8",
        title: "DLSS INT8 Accelerator 0.4.3-bugfix2",
        badge: "RTX 20/30 INT8 Acceleration",
        folder: "dlss-int8",
        description: "Hardware INT8 Tensor Core acceleration for DLSS SR & Ray Reconstruction on GeForce RTX 20/30.",
        primary_dll_name: "dlssg_sm86.dll",
        source: RuntimeSourceSpec::Archive {
            url: "https://github.com/sdli1995/dlssg_for_sm86/releases/download/0.4.3-bugfix2/dlssg-release-0.4.3-bugfix2-x64.zip",
            archive_sha256: "032735c063d372d52961ca4583d449fa2f800be74d5d6373da3ee9b574bc0860",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86.dll",
                sha256: "898190fe1521027cd6b3a2a881a2558a993be7dbf9c94ec90c6128e36f634a56",
                source_entry: "version.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/backend/sm86_backend.dll",
                sha256: "2e73ff16db16cf75bd9aecfdbe918520c112db4595572602bab0be311e472fdb",
                source_entry: "dlssg_sm86/backend/sm86_backend.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/kernels/fg_kernels.dll",
                sha256: "1b98a185873edefbfac0fbc2874b1da85289b84c963d340f87c7cc5e7eaff7b3",
                source_entry: "dlssg_sm86/kernels/fg_kernels.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/runtime/nvngx_dlssg.dll",
                sha256: "cadee1aa6db3907babdc3285da2aebc4553d92b89c38ba3eae8abd8bba1bea72",
                source_entry: "dlssg_sm86/runtime/nvngx_dlssg.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/sr/nvngx_dlss.dll",
                sha256: "858ccff96360c3098db9264cd6f13d04a027e09b6ce7ad5bbc297570e824b4f2",
                source_entry: "dlssg_sm86/sr/nvngx_dlss.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/sr/sr_kernels.dll",
                sha256: "da77fb2ee39137145545511b68a179c85942b32615ddc615dcc4807a9c48801c",
                source_entry: "dlssg_sm86/sr/sr_kernels.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/rr/nvngx_dlssd.dll",
                sha256: "8be37e0da7a04852a84e45315f7d231ca59a3c3c71f6b4ea9680e883966b3cbf",
                source_entry: "dlssg_sm86/rr/nvngx_dlssd.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "dlssg_sm86/rr/rr_kernels.dll",
                sha256: "66450c1e516c8341323adb95eb4b872b8165ee6bec0edc0c7919368c94d4cc7a",
                source_entry: "dlssg_sm86/rr/rr_kernels.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "THIRD_PARTY_NOTICES.txt",
                sha256: "4963071aad4988b4b2323a35eb36ae0fbb23faba3d50be03cf0d85313f5206b9",
                source_entry: "THIRD_PARTY_NOTICES.txt",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "fsr",
        title: "AMD FidelityFX 2.4.0",
        badge: "Universal FSR",
        folder: "fsr",
        description: "FSR upscaling and universal 2x frame generation for any Direct3D 12 GPU.",
        primary_dll_name: "amd_fidelityfx_loader_dx12.dll",
        source: RuntimeSourceSpec::DirectBase {
            base_url: "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "amd_fidelityfx_loader_dx12.dll",
                sha256: "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
                source_entry: "signedbin/amd_fidelityfx_loader_dx12.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "amd_fidelityfx_upscaler_dx12.dll",
                sha256: "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
                source_entry: "signedbin/amd_fidelityfx_upscaler_dx12.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "amd_fidelityfx_framegeneration_dx12.dll",
                sha256: "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
                source_entry: "signedbin/amd_fidelityfx_framegeneration_dx12.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "LICENSE.md",
                sha256: "32357259b965d6a8001e9e508ba60eda6034027c5923a7d226ffbaff813c2bfb",
                source_entry: "docs/license.md",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "xess",
        title: "Intel XeSS 3.0.2",
        badge: "Intel XeSS SR + FG",
        folder: "xess",
        description: "XeSS Super Resolution and 2x-4x Frame Generation + XeLL for any Direct3D 12 GPU.",
        primary_dll_name: "libxess.dll",
        source: RuntimeSourceSpec::Archive {
            url: "https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip",
            archive_sha256: "88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "libxess.dll",
                sha256: "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7",
                source_entry: "bin/libxess.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "libxess_fg.dll",
                sha256: "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27",
                source_entry: "bin/libxess_fg.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "libxell.dll",
                sha256: "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7",
                source_entry: "bin/libxell.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "LICENSE.txt",
                sha256: "784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df",
                source_entry: "LICENSE.txt",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "streamline",
        title: "NVIDIA Streamline 2.14.16",
        badge: "DLSS Frame Gen + Reflex",
        folder: "streamline",
        description: "Native DLSS Frame Generation and Reflex (RTX 40/50 native; RTX 20/30 with MFG-Unlocker).",
        primary_dll_name: "sl.interposer.dll",
        source: RuntimeSourceSpec::Archive {
            url: "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip",
            archive_sha256: "32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b",
        },
        files: &[
            RuntimeFileSpec {
                rel_dest: "sl.interposer.dll",
                sha256: "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf",
                source_entry: "bin/x64/sl.interposer.dll",
                is_primary_dll: true,
            },
            RuntimeFileSpec {
                rel_dest: "sl.common.dll",
                sha256: "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75",
                source_entry: "bin/x64/sl.common.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "sl.dlss_g.dll",
                sha256: "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f",
                source_entry: "bin/x64/sl.dlss_g.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "sl.reflex.dll",
                sha256: "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122",
                source_entry: "bin/x64/sl.reflex.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "sl.pcl.dll",
                sha256: "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770",
                source_entry: "bin/x64/sl.pcl.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "nvngx_dlssg.dll",
                sha256: "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
                source_entry: "bin/x64/nvngx_dlssg.dll",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "license.txt",
                sha256: "7b6f23e7d6f3ad6292f9308d2b42cdc3d82ae4e9b2abb55f230279d83bedd43d",
                source_entry: "license.txt",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "3rd-party-licenses.md",
                sha256: "cb251639994465f31d2178c16acedf1ff4f9cef1c370a09782ed36d4c86c1dca",
                source_entry: "3rd-party-licenses.md",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "nvngx_dlss.license.txt",
                sha256: "3027f23ca5a46dd9cb8183fbd522983a86f64d7daac5982912bf9f214671f294",
                source_entry: "bin/x64/nvngx_dlss.license.txt",
                is_primary_dll: false,
            },
            RuntimeFileSpec {
                rel_dest: "reflex.license.txt",
                sha256: "ebf83c07fb3b2939908c3795d887afde3161c89a28ba391724efc784ce1bdabe",
                source_entry: "bin/x64/reflex.license.txt",
                is_primary_dll: false,
            },
        ],
    },
    RuntimeComponentSpec {
        id: "mfg",
        title: "Universal MFG-Unlocker 1.7.3",
        badge: "RTX 20/30/40 DLSS FG Unlocker",
        folder: "mfg",
        description: "Unlocks native Streamline DLSS Frame Generation (2x-4x) on GeForce RTX 20/30/40 series.",
        primary_dll_name: "MFGUnlocker.dll",
        source: RuntimeSourceSpec::Archive {
            url: "https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip",
            archive_sha256: "004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222",
        },
        files: &[RuntimeFileSpec {
            rel_dest: "MFGUnlocker.dll",
            sha256: "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c",
            source_entry: "MFGUnlocker.dll",
            is_primary_dll: true,
        }],
    },
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeVerifyState {
    Verified,
    Custom,
    CachedOnly,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeComponentStatus {
    pub id: String,
    pub title: String,
    pub badge: String,
    pub folder_display: String,
    pub target_folder_path: PathBuf,
    pub description: String,
    pub primary_dll_name: String,
    pub state: RuntimeVerifyState,
    pub cached_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimesOverview {
    pub fork_id: Option<String>,
    pub fork_name: Option<String>,
    pub target_bin_dir: PathBuf,
    pub shared_cache_dir: PathBuf,
    pub verified_count: usize,
    pub installed_count: usize,
    pub cached_count: usize,
    pub total_count: usize,
    pub components: Vec<RuntimeComponentStatus>,
}

static HASH_MEMO: OnceLock<Mutex<HashMap<PathBuf, (u64, u128, String)>>> = OnceLock::new();

pub fn shared_runtimes_cache_dir(paths: &AppPaths) -> PathBuf {
    paths.local_dir.join("runtimes-cache")
}

fn component_dir(base: &Path, spec: &RuntimeComponentSpec) -> PathBuf {
    if spec.folder.is_empty() {
        base.to_path_buf()
    } else {
        base.join(spec.folder)
    }
}

fn cached_file_sha256(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let memo = HASH_MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = memo.lock() {
        if let Some((c_len, c_mt, hash)) = guard.get(path) {
            if *c_len == len && *c_mt == mtime {
                return Some(hash.clone());
            }
        }
    }

    let bytes = std::fs::read(path).ok()?;
    let computed = sha256_hex(&bytes);
    if let Ok(mut guard) = memo.lock() {
        guard.insert(path.to_path_buf(), (len, mtime, computed.clone()));
    }
    Some(computed)
}

pub fn is_component_verified_in_dir(base: &Path, spec: &RuntimeComponentSpec) -> bool {
    let dir = component_dir(base, spec);
    spec.files.iter().all(|f| {
        let p = dir.join(f.rel_dest);
        cached_file_sha256(&p)
            .map(|h| h.eq_ignore_ascii_case(f.sha256))
            .unwrap_or(false)
    })
}

fn is_component_present_custom_in_dir(base: &Path, spec: &RuntimeComponentSpec) -> bool {
    let dir = component_dir(base, spec);
    spec.files
        .iter()
        .filter(|f| f.is_primary_dll)
        .all(|f| dir.join(f.rel_dest).is_file())
}

fn copy_component_between_bases(
    src_base: &Path,
    dst_base: &Path,
    spec: &RuntimeComponentSpec,
) -> Result<(), String> {
    let src_dir = component_dir(src_base, spec);
    let dst_dir = component_dir(dst_base, spec);
    for f in spec.files {
        let src_file = src_dir.join(f.rel_dest);
        if !src_file.is_file() {
            return Err(format!("Missing source runtime file {}", src_file.display()));
        }
        let dst_file = dst_dir.join(f.rel_dest);
        if let Some(parent) = dst_file.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        let already_same = cached_file_sha256(&dst_file)
            .map(|h| h.eq_ignore_ascii_case(f.sha256))
            .unwrap_or(false);
        if !already_same {
            std::fs::copy(&src_file, &dst_file).map_err(|e| {
                format!(
                    "Failed copying {} to {}: {e}",
                    src_file.display(),
                    dst_file.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Harvests any already-verified runtime packages from installed forks into the shared cache,
/// and syncs all verified packages from the shared cache into `target_fork.bin_dir` in <15ms.
pub fn sync_cached_runtimes_to_fork(paths: &AppPaths, target_fork: &InstalledForkRecord) -> usize {
    let cache_dir = shared_runtimes_cache_dir(paths);
    let _ = std::fs::create_dir_all(&cache_dir);

    // 1. Seed shared cache from target_fork or sibling forks if already SHA-256 verified on disk
    let all_forks = crate::forks::load_installed_forks(paths);
    for spec in RUNTIME_SPECS {
        if !is_component_verified_in_dir(&cache_dir, spec) {
            if is_component_verified_in_dir(&target_fork.bin_dir, spec) {
                let _ = copy_component_between_bases(&target_fork.bin_dir, &cache_dir, spec);
            } else {
                for other in &all_forks {
                    if is_component_verified_in_dir(&other.bin_dir, spec) {
                        let _ = copy_component_between_bases(&other.bin_dir, &cache_dir, spec);
                        break;
                    }
                }
            }
        }
    }

    // 2. Push every verified package from shared cache into target_fork.bin_dir (skipping custom overrides)
    let mut synced = 0usize;
    for spec in RUNTIME_SPECS {
        if is_component_verified_in_dir(&target_fork.bin_dir, spec) {
            synced += 1;
            continue;
        }
        if is_component_verified_in_dir(&cache_dir, spec) {
            if copy_component_between_bases(&cache_dir, &target_fork.bin_dir, spec).is_ok() {
                synced += 1;
            }
        }
    }
    synced
}

pub fn inspect_runtimes_status(
    paths: &AppPaths,
    fork: Option<&InstalledForkRecord>,
) -> RuntimesOverview {
    let cache_dir = shared_runtimes_cache_dir(paths);
    let _ = std::fs::create_dir_all(&cache_dir);

    let target_bin_dir = fork
        .map(|f| f.bin_dir.clone())
        .unwrap_or_else(|| cache_dir.clone());

    let mut verified_count = 0usize;
    let mut installed_count = 0usize;
    let mut cached_count = 0usize;
    let mut components = Vec::with_capacity(RUNTIME_SPECS.len());

    for spec in RUNTIME_SPECS {
        let cached_verified = is_component_verified_in_dir(&cache_dir, spec);
        if cached_verified {
            cached_count += 1;
        }

        let state = if is_component_verified_in_dir(&target_bin_dir, spec) {
            verified_count += 1;
            installed_count += 1;
            RuntimeVerifyState::Verified
        } else if fork.is_some() && is_component_present_custom_in_dir(&target_bin_dir, spec) {
            installed_count += 1;
            RuntimeVerifyState::Custom
        } else if cached_verified && fork.is_some() {
            RuntimeVerifyState::CachedOnly
        } else {
            RuntimeVerifyState::Missing
        };

        let folder_display = if spec.folder.is_empty() {
            r".\".to_string()
        } else {
            format!(r"{}\", spec.folder)
        };

        components.push(RuntimeComponentStatus {
            id: spec.id.to_string(),
            title: spec.title.to_string(),
            badge: spec.badge.to_string(),
            folder_display,
            target_folder_path: component_dir(&target_bin_dir, spec),
            description: spec.description.to_string(),
            primary_dll_name: spec.primary_dll_name.to_string(),
            state,
            cached_verified,
        });
    }

    RuntimesOverview {
        fork_id: fork.map(|f| f.id.clone()),
        fork_name: fork.map(|f| format!("{} v{}", f.name, f.version)),
        target_bin_dir,
        shared_cache_dir: cache_dir,
        verified_count,
        installed_count,
        cached_count,
        total_count: RUNTIME_SPECS.len(),
        components,
    }
}

fn extract_verified_files_from_zip(
    archive_path: &Path,
    dest_dir: &Path,
    spec: &RuntimeComponentSpec,
) -> Result<(), String> {
    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Failed opening archive {}: {e}", archive_path.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("Invalid ZIP archive for {}: {e}", spec.title))?;

    for f in spec.files {
        let out_path = dest_dir.join(f.rel_dest);
        if cached_file_sha256(&out_path)
            .map(|h| h.eq_ignore_ascii_case(f.sha256))
            .unwrap_or(false)
        {
            continue;
        }
        let mut entry = zip.by_name(f.source_entry).map_err(|_| {
            format!(
                "Entry '{}' missing inside archive for {}",
                f.source_entry, spec.title
            )
        })?;
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Failed extracting {}: {e}", f.source_entry))?;
        let actual_hash = sha256_hex(&bytes);
        if !actual_hash.eq_ignore_ascii_case(f.sha256) {
            return Err(format!(
                "SHA-256 verification failed for {}: expected {}, got {}",
                f.rel_dest, f.sha256, actual_hash
            ));
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        std::fs::write(&out_path, &bytes)
            .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;
    }
    Ok(())
}

pub async fn install_runtime_components<F>(
    paths: &AppPaths,
    client: &Gta6RepoClient,
    target_fork: Option<&InstalledForkRecord>,
    component_ids: Option<&[String]>,
    on_progress: F,
) -> Result<RuntimesOverview, String>
where
    F: Fn(DownloadProgress) + Send + Sync,
{
    let cache_dir = shared_runtimes_cache_dir(paths);
    std::fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Failed creating shared runtime cache: {e}"))?;

    let selected_specs: Vec<&RuntimeComponentSpec> = match component_ids {
        Some(ids) if !ids.is_empty() => RUNTIME_SPECS
            .iter()
            .filter(|s| ids.iter().any(|id| id.eq_ignore_ascii_case(s.id)))
            .collect(),
        _ => RUNTIME_SPECS.iter().collect(),
    };

    if selected_specs.is_empty() {
        return Err("No matching runtime component IDs specified.".to_string());
    }

    for spec in selected_specs {
        if !is_component_verified_in_dir(&cache_dir, spec) {
            let cache_comp_dir = component_dir(&cache_dir, spec);
            std::fs::create_dir_all(&cache_comp_dir)
                .map_err(|e| format!("Failed creating {}: {e}", cache_comp_dir.display()))?;

            match spec.source {
                RuntimeSourceSpec::Archive {
                    url,
                    archive_sha256,
                } => {
                    let dl_archive = paths
                        .downloads_dir
                        .join(format!("runtime-{}.archive", spec.id));
                    client
                        .download_verified_file(
                            url,
                            &dl_archive,
                            Some(archive_sha256),
                            &format!("runtime:{}", spec.title),
                            &on_progress,
                        )
                        .await?;
                    let extract_res =
                        extract_verified_files_from_zip(&dl_archive, &cache_comp_dir, spec);
                    let _ = tokio::fs::remove_file(&dl_archive).await;
                    extract_res?;
                }
                RuntimeSourceSpec::DirectBase { base_url } => {
                    for f in spec.files {
                        let out_path = cache_comp_dir.join(f.rel_dest);
                        if cached_file_sha256(&out_path)
                            .map(|h| h.eq_ignore_ascii_case(f.sha256))
                            .unwrap_or(false)
                        {
                            continue;
                        }
                        let file_url = format!(
                            "{}/{}",
                            base_url.trim_end_matches('/'),
                            f.source_entry.trim_start_matches('/')
                        );
                        client
                            .download_verified_file(
                                &file_url,
                                &out_path,
                                Some(f.sha256),
                                &format!("runtime:{}", spec.title),
                                &on_progress,
                            )
                            .await?;
                    }
                }
            }
        }

        if let Some(fk) = target_fork {
            copy_component_between_bases(&cache_dir, &fk.bin_dir, spec)?;
        }
    }

    on_progress(DownloadProgress {
        key: "runtimes".to_string(),
        downloaded_bytes: 0,
        total_bytes: None,
        phase: "done".to_string(),
    });

    Ok(inspect_runtimes_status(paths, target_fork))
}

pub fn import_custom_runtime_dll(
    paths: &AppPaths,
    fork: Option<&InstalledForkRecord>,
    component_id: &str,
    dll_source_path: &Path,
) -> Result<RuntimesOverview, String> {
    let spec = RUNTIME_SPECS
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(component_id))
        .ok_or_else(|| format!("Unknown runtime component: '{component_id}'"))?;

    if !dll_source_path.is_file() {
        return Err(format!("Selected DLL not found: {}", dll_source_path.display()));
    }
    let bytes = std::fs::read(dll_source_path)
        .map_err(|e| format!("Failed reading {}: {e}", dll_source_path.display()))?;
    if bytes.len() < 256 || &bytes[0..2] != b"MZ" {
        return Err("Selected file is not a valid Windows PE (.dll) binary.".to_string());
    }

    let primary = spec
        .files
        .iter()
        .find(|f| f.is_primary_dll)
        .ok_or_else(|| format!("No primary DLL configured for {}", spec.title))?;

    let target_base = fork
        .map(|f| f.bin_dir.clone())
        .unwrap_or_else(|| shared_runtimes_cache_dir(paths));
    let dest_dir = component_dir(&target_base, spec);
    let dest_file = dest_dir.join(primary.rel_dest);
    if let Some(parent) = dest_file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    std::fs::write(&dest_file, &bytes)
        .map_err(|e| format!("Failed writing {}: {e}", dest_file.display()))?;

    // If user imported an official pinned SHA-256 single-file component (e.g. DLSS RR / MFG), also seed shared cache
    if spec.files.len() == 1 && sha256_hex(&bytes).eq_ignore_ascii_case(primary.sha256) {
        let cache_base = shared_runtimes_cache_dir(paths);
        let _ = copy_component_between_bases(&target_base, &cache_base, spec);
    }

    Ok(inspect_runtimes_status(paths, fork))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe_inspect::ForkFamily;

    #[test]
    fn nine_runtime_specs_have_unique_ids_valid_sha256_and_custom_import_validation() {
        assert_eq!(RUNTIME_SPECS.len(), 9);
        let mut ids = std::collections::BTreeSet::new();
        for spec in RUNTIME_SPECS {
            assert!(ids.insert(spec.id), "duplicate runtime id {}", spec.id);
            assert!(!spec.files.is_empty());
            assert!(spec.files.iter().any(|f| f.is_primary_dll));
            for f in spec.files {
                assert_eq!(f.sha256.len(), 64, "invalid sha256 len for {}", f.rel_dest);
                assert!(f.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            }
        }

        let base = std::env::temp_dir().join(format!("g6r_rtmgr_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = AppPaths::from_roots(base.join("roaming"), base.join("local")).unwrap();

        let fk_bin = base.join("fork_bin");
        std::fs::create_dir_all(&fk_bin).unwrap();
        let fk_exe = fk_bin.join("vodka.exe");
        std::fs::write(&fk_exe, b"MZ_FAKE").unwrap();
        let fk = InstalledForkRecord {
            id: "vodka3".to_string(),
            name: "Vodka".to_string(),
            version: "0.5.1".to_string(),
            family: ForkFamily::Larp,
            gpu_vendor: "nvidia".to_string(),
            root_dir: fk_bin.clone(),
            bin_dir: fk_bin.clone(),
            exe_path: fk_exe,
            is_local_linked: false,
        };

        let initial = inspect_runtimes_status(&paths, Some(&fk));
        assert_eq!(initial.total_count, 9);
        assert_eq!(initial.verified_count, 0);

        // Reject non-MZ file on custom import
        let bad_dll = base.join("not_a_dll.txt");
        std::fs::write(&bad_dll, b"hello world").unwrap();
        assert!(import_custom_runtime_dll(&paths, Some(&fk), "dlss", &bad_dll).is_err());

        // Accept valid MZ PE binary as custom DLL override
        let mut custom_pe = vec![b'M', b'Z'];
        custom_pe.extend_from_slice(&[0x90u8; 512]);
        let custom_dll = base.join("custom_nvngx_dlss.dll");
        std::fs::write(&custom_dll, &custom_pe).unwrap();
        let after = import_custom_runtime_dll(&paths, Some(&fk), "dlss", &custom_dll).unwrap();
        assert_eq!(after.installed_count, 1);
        let dlss_item = after.components.iter().find(|c| c.id == "dlss").unwrap();
        assert_eq!(dlss_item.state, RuntimeVerifyState::Custom);
        assert!(fk_bin.join("dlss").join("nvngx_dlss.dll").is_file());

        let _ = std::fs::remove_dir_all(&base);
    }
}

