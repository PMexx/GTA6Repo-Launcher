#[cfg(feature = "proxy-dll")]
pub mod winmm_exports;

use std::ffi::{c_char, c_void};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::AtomicBool;
#[cfg(feature = "proxy-dll")]
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

type HMODULE = *mut c_void;
#[cfg(feature = "proxy-dll")]
type HINSTANCE = *mut c_void;
type DWORD = u32;
#[cfg(feature = "proxy-dll")]
type BOOL = i32;

#[cfg(feature = "proxy-dll")]
const DLL_PROCESS_ATTACH: DWORD = 1;
const LOAD_WITH_ALTERED_SEARCH_PATH: DWORD = 0x0000_0008;

#[link(name = "kernel32")]
unsafe extern "system" {
    #[cfg(feature = "proxy-dll")]
    fn DisableThreadLibraryCalls(hLibModule: HMODULE) -> BOOL;
    #[cfg(feature = "proxy-dll")]
    fn GetModuleFileNameW(hModule: HMODULE, lpFilename: *mut u16, nSize: DWORD) -> DWORD;
    fn LoadLibraryExW(lpLibFileName: *const u16, hFile: *mut c_void, dwFlags: DWORD) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *mut c_void;
    fn GetLastError() -> DWORD;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveModEntry {
    pub slug: String,
    pub title: String,
    pub dll_path: PathBuf,
    pub call_vise_init: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ActiveLaunchModsManifest {
    pub mods: Vec<ActiveModEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginLoadStatus {
    LoadedVise { plugin_name: String, plugin_version: String },
    LoadedAsi,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginLoadOutcome {
    pub slug: String,
    pub status: PluginLoadStatus,
}

// ---------------------------------------------------------------------------
// VISE Public C ABI 1.0 Host Implementation
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViseStrView {
    pub data: *const c_char,
    pub len: usize,
}

impl ViseStrView {
    pub unsafe fn as_lossy_string(&self) -> String {
        if self.data.is_null() || self.len == 0 {
            return String::new();
        }
        let bytes = unsafe { std::slice::from_raw_parts(self.data as *const u8, self.len) };
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ViseHandle {
    pub id: u32,
    pub generation: u32,
}

#[repr(C)]
pub struct VisePluginInfoV1 {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub name: ViseStrView,
    pub version: ViseStrView,
    pub author: ViseStrView,
}

impl Default for VisePluginInfoV1 {
    fn default() -> Self {
        Self {
            size: size_of::<Self>() as u32,
            abi_major: 1,
            abi_minor: 0,
            name: ViseStrView { data: std::ptr::null(), len: 0 },
            version: ViseStrView { data: std::ptr::null(), len: 0 },
            author: ViseStrView { data: std::ptr::null(), len: 0 },
        }
    }
}

pub type ViseTickFn = extern "C" fn(*mut c_void, f64);

#[repr(C)]
pub struct ViseHostApiV1 {
    pub size: u32,
    pub abi_major: u16,
    pub abi_minor: u16,
    pub ctx: *mut c_void,
    pub log: extern "C" fn(*mut c_void, i32, ViseStrView),
    pub register_tick: extern "C" fn(*mut c_void, ViseTickFn, *mut c_void, *mut ViseHandle) -> i32,
    pub unregister_tick: extern "C" fn(*mut c_void, ViseHandle) -> i32,
}

#[derive(Clone, Copy)]
struct TickSlot {
    generation: u32,
    cb: Option<(ViseTickFn, usize)>,
}

struct RegistryInner {
    slots: Vec<TickSlot>,
    log_path: Option<PathBuf>,
}

pub struct ViseHostRegistry {
    inner: Mutex<RegistryInner>,
    wake_cv: Condvar,
    worker_started: AtomicBool,
}

impl ViseHostRegistry {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(RegistryInner {
                slots: Vec::new(),
                log_path: None,
            }),
            wake_cv: Condvar::new(),
            worker_started: AtomicBool::new(false),
        })
    }

    pub fn with_log_path(log_path: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(RegistryInner {
                slots: Vec::new(),
                log_path: Some(log_path),
            }),
            wake_cv: Condvar::new(),
            worker_started: AtomicBool::new(false),
        })
    }

    pub fn ensure_background_tick_worker(self: &Arc<Self>) {
        use std::sync::atomic::Ordering as AtomicOrd;
        if self.worker_started.swap(true, AtomicOrd::SeqCst) {
            return;
        }
        let reg = Arc::clone(self);
        std::thread::spawn(move || {
            let mut last = Instant::now();
            loop {
                {
                    let guard = match reg.inner.lock() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                    if guard.slots.iter().all(|s| s.cb.is_none()) {
                        drop(reg.wake_cv.wait(guard));
                        last = Instant::now();
                        continue;
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
                let now = Instant::now();
                let dt = now.duration_since(last).as_secs_f64();
                last = now;
                reg.step_ticks(dt);
            }
        });
    }

    pub fn as_host_api_v1(self: &Arc<Self>) -> ViseHostApiV1 {
        ViseHostApiV1 {
            size: size_of::<ViseHostApiV1>() as u32,
            abi_major: 1,
            abi_minor: 0,
            ctx: Arc::as_ptr(self) as *mut c_void,
            log: host_log_trampoline,
            register_tick: host_register_tick_trampoline,
            unregister_tick: host_unregister_tick_trampoline,
        }
    }

    pub fn active_tick_count(&self) -> usize {
        self.inner
            .lock()
            .map(|g| g.slots.iter().filter(|s| s.cb.is_some()).count())
            .unwrap_or(0)
    }

    pub fn step_ticks(&self, dt: f64) {
        let active: Vec<(ViseTickFn, usize)> = match self.inner.lock() {
            Ok(g) => g.slots.iter().filter_map(|s| s.cb).collect(),
            Err(_) => return,
        };
        for (cb, user_addr) in active {
            cb(user_addr as *mut c_void, dt);
        }
    }
}

extern "C" fn host_log_trampoline(ctx: *mut c_void, level: i32, msg: ViseStrView) {
    if ctx.is_null() {
        return;
    }
    let reg = unsafe { &*(ctx as *const ViseHostRegistry) };
    let text = unsafe { msg.as_lossy_string() };
    if let Ok(g) = reg.inner.lock() {
        if let Some(ref p) = g.log_path {
            append_log_line(p, &format!("[VISE-PLUGIN lvl={level}] {text}"));
        }
    }
}

extern "C" fn host_register_tick_trampoline(
    ctx: *mut c_void,
    cb: ViseTickFn,
    user_data: *mut c_void,
    out_handle: *mut ViseHandle,
) -> i32 {
    if ctx.is_null() || out_handle.is_null() {
        return 1;
    }
    let reg = unsafe { &*(ctx as *const ViseHostRegistry) };
    let mut guard = match reg.inner.lock() {
        Ok(g) => g,
        Err(_) => return 2,
    };
    for (idx, slot) in guard.slots.iter_mut().enumerate() {
        if slot.cb.is_none() {
            slot.generation = slot.generation.wrapping_add(1).max(1);
            slot.cb = Some((cb, user_data as usize));
            unsafe {
                *out_handle = ViseHandle {
                    id: idx as u32,
                    generation: slot.generation,
                };
            }
            drop(guard);
            reg.wake_cv.notify_all();
            return 0;
        }
    }
    let id = guard.slots.len() as u32;
    let generation = 1;
    guard.slots.push(TickSlot {
        generation,
        cb: Some((cb, user_data as usize)),
    });
    unsafe {
        *out_handle = ViseHandle { id, generation };
    }
    drop(guard);
    reg.wake_cv.notify_all();
    0
}

extern "C" fn host_unregister_tick_trampoline(ctx: *mut c_void, handle: ViseHandle) -> i32 {
    if ctx.is_null() {
        return 1;
    }
    let reg = unsafe { &*(ctx as *const ViseHostRegistry) };
    let mut guard = match reg.inner.lock() {
        Ok(g) => g,
        Err(_) => return 2,
    };
    let Some(slot) = guard.slots.get_mut(handle.id as usize) else {
        return 3;
    };
    if slot.cb.is_none() || slot.generation != handle.generation {
        return 4;
    }
    slot.cb = None;
    slot.generation = slot.generation.wrapping_add(1).max(1);
    0
}

// ---------------------------------------------------------------------------
// Manifest Plugin Loader
// ---------------------------------------------------------------------------

type VisePluginInitFn = unsafe extern "C" fn(*const ViseHostApiV1, *mut VisePluginInfoV1) -> i32;

static GLOBAL_HOST_REGISTRY: OnceLock<Arc<ViseHostRegistry>> = OnceLock::new();
#[cfg(feature = "proxy-dll")]
static LOADER_STARTED: AtomicBool = AtomicBool::new(false);
#[cfg(not(feature = "proxy-dll"))]
const _: fn() = || { let _ = AtomicBool::new(false); };

fn append_log_line(path: &Path, line: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

fn to_wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn load_manifest_plugins(
    manifest: &ActiveLaunchModsManifest,
    log_path: &Path,
) -> Vec<PluginLoadOutcome> {
    let registry = GLOBAL_HOST_REGISTRY
        .get_or_init(|| ViseHostRegistry::with_log_path(log_path.to_path_buf()))
        .clone();
    if manifest.mods.iter().any(|m| m.call_vise_init) {
        registry.ensure_background_tick_worker();
    }
    let host_api = Box::leak(Box::new(registry.as_host_api_v1()));

    append_log_line(
        log_path,
        &format!(
            "=== GTA6Repo Universal Mod Chain-Loader: loading {} active mod(s) ===",
            manifest.mods.len()
        ),
    );

    let mut outcomes = Vec::with_capacity(manifest.mods.len());

    for entry in &manifest.mods {
        if !entry.dll_path.is_file() {
            let msg = format!("file not found: {}", entry.dll_path.display());
            append_log_line(log_path, &format!("[{}] ERROR — {msg}", entry.slug));
            outcomes.push(PluginLoadOutcome {
                slug: entry.slug.clone(),
                status: PluginLoadStatus::Error(msg),
            });
            continue;
        }

        let wide = to_wide_null(&entry.dll_path);
        let hmod = unsafe { LoadLibraryExW(wide.as_ptr(), null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
        if hmod.is_null() {
            let err = unsafe { GetLastError() };
            let msg = format!(
                "LoadLibraryExW failed (Win32 error {err}) for {}",
                entry.dll_path.display()
            );
            append_log_line(log_path, &format!("[{}] ERROR — {msg}", entry.slug));
            outcomes.push(PluginLoadOutcome {
                slug: entry.slug.clone(),
                status: PluginLoadStatus::Error(msg),
            });
            continue;
        }

        if entry.call_vise_init {
            let init_ptr = unsafe { GetProcAddress(hmod, b"vise_plugin_init\0".as_ptr()) };
            if init_ptr.is_null() {
                let msg = "expected vise_plugin_init export was not found".to_string();
                append_log_line(log_path, &format!("[{}] ERROR — {msg}", entry.slug));
                outcomes.push(PluginLoadOutcome {
                    slug: entry.slug.clone(),
                    status: PluginLoadStatus::Error(msg),
                });
                continue;
            }
            let init_fn: VisePluginInitFn = unsafe { std::mem::transmute(init_ptr) };
            let mut info = VisePluginInfoV1::default();
            let rc = unsafe { init_fn(host_api as *const ViseHostApiV1, &mut info) };
            if rc != 0 {
                let msg = format!("vise_plugin_init returned non-zero status {rc}");
                append_log_line(log_path, &format!("[{}] ERROR — {msg}", entry.slug));
                outcomes.push(PluginLoadOutcome {
                    slug: entry.slug.clone(),
                    status: PluginLoadStatus::Error(msg),
                });
                continue;
            }
            let pname = unsafe { info.name.as_lossy_string() };
            let pver = unsafe { info.version.as_lossy_string() };
            append_log_line(
                log_path,
                &format!(
                    "[{}] LOADED [VISE v1.0] — {} v{} ({})",
                    entry.slug,
                    if pname.is_empty() { &entry.title } else { &pname },
                    if pver.is_empty() { "1.0" } else { &pver },
                    entry.dll_path.display()
                ),
            );
            outcomes.push(PluginLoadOutcome {
                slug: entry.slug.clone(),
                status: PluginLoadStatus::LoadedVise {
                    plugin_name: pname,
                    plugin_version: pver,
                },
            });
        } else {
            append_log_line(
                log_path,
                &format!(
                    "[{}] LOADED [ASI] — {} ({})",
                    entry.slug,
                    entry.title,
                    entry.dll_path.display()
                ),
            );
            outcomes.push(PluginLoadOutcome {
                slug: entry.slug.clone(),
                status: PluginLoadStatus::LoadedAsi,
            });
        }
    }

    outcomes
}

#[cfg(feature = "proxy-dll")]
fn spawn_runtime_worker() {
    let Ok(manifest_path_str) = std::env::var("GTA6REPO_ACTIVE_MODS") else {
        return;
    };
    let manifest_path = PathBuf::from(&manifest_path_str);
    let log_path = std::env::var("GTA6REPO_LOADER_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest_path.with_file_name("gta6repo-loader.log"));

    std::thread::spawn(move || {
        // Brief 50ms yield so Windows PE loader finishes static DLL initialization cleanly.
        std::thread::sleep(Duration::from_millis(50));
        let raw = match fs::read_to_string(&manifest_path) {
            Ok(s) => s,
            Err(e) => {
                append_log_line(
                    &log_path,
                    &format!("ERROR reading GTA6REPO_ACTIVE_MODS ({}): {e}", manifest_path.display()),
                );
                return;
            }
        };
        let manifest: ActiveLaunchModsManifest = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(e) => {
                append_log_line(&log_path, &format!("ERROR parsing active mods JSON: {e}"));
                return;
            }
        };

        load_manifest_plugins(&manifest, &log_path);
    });
}

#[cfg(feature = "proxy-dll")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(
    hinst: HINSTANCE,
    reason: DWORD,
    _reserved: *mut c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        unsafe {
            let _ = DisableThreadLibraryCalls(hinst);
        }
        let mut buf = [0u16; 520];
        let len = unsafe { GetModuleFileNameW(hinst, buf.as_mut_ptr(), buf.len() as DWORD) } as usize;
        let loaded_as_winmm = if len > 0 && len < buf.len() {
            String::from_utf16_lossy(&buf[..len])
                .to_ascii_lowercase()
                .ends_with("winmm.dll")
        } else {
            false
        };
        if (loaded_as_winmm || std::env::var_os("GTA6REPO_ACTIVE_MODS").is_some())
            && !LOADER_STARTED.swap(true, Ordering::SeqCst)
        {
            spawn_runtime_worker();
        }
    }
    1
}
