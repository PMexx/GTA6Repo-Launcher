use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use gta6repo_loader::{
    load_manifest_plugins, ActiveLaunchModsManifest, ActiveModEntry, PluginLoadStatus,
    ViseHandle, ViseHostRegistry,
};

#[test]
fn manifest_roundtrips_turkish_unicode_paths() {
    let manifest = ActiveLaunchModsManifest {
        mods: vec![ActiveModEntry {
            slug: "turkce-yama-pc-ikonlar".to_string(),
            title: "GTA 6 Türkçe Yama + İkonlar".to_string(),
            dll_path: PathBuf::from(r"C:\Emulatör\Özel_Kullanıcı_Şğüı\mods\turkce-yama\turkce-yama.g6mod.dll"),
            call_vise_init: true,
        }],
    };

    let json = serde_json::to_string_pretty(&manifest).expect("serialize manifest");
    let decoded: ActiveLaunchModsManifest = serde_json::from_str(&json).expect("deserialize manifest");
    assert_eq!(decoded, manifest);
}

static CB1_HITS: AtomicUsize = AtomicUsize::new(0);
static CB2_HITS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn tick_cb1(_user: *mut c_void, dt: f64) {
    assert!((dt - 0.016).abs() < 1e-6);
    CB1_HITS.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn tick_cb2(_user: *mut c_void, dt: f64) {
    assert!((dt - 0.016).abs() < 1e-6);
    CB2_HITS.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn vise_host_tick_registry_registers_runs_and_unregisters_callbacks() {
    CB1_HITS.store(0, Ordering::SeqCst);
    CB2_HITS.store(0, Ordering::SeqCst);

    let registry = ViseHostRegistry::new();
    let api = registry.as_host_api_v1();
    assert_eq!(api.abi_major, 1);
    assert_eq!(api.abi_minor, 0);

    let mut h1 = ViseHandle::default();
    let mut h2 = ViseHandle::default();
    assert_eq!((api.register_tick)(api.ctx, tick_cb1, std::ptr::null_mut(), &mut h1), 0);
    assert_eq!((api.register_tick)(api.ctx, tick_cb2, std::ptr::null_mut(), &mut h2), 0);

    registry.step_ticks(0.016);
    assert_eq!(CB1_HITS.load(Ordering::SeqCst), 1);
    assert_eq!(CB2_HITS.load(Ordering::SeqCst), 1);

    assert_eq!((api.unregister_tick)(api.ctx, h1), 0);
    // Double unregister of stale handle must fail cleanly without panic
    assert_ne!((api.unregister_tick)(api.ctx, h1), 0);

    registry.step_ticks(0.016);
    assert_eq!(CB1_HITS.load(Ordering::SeqCst), 1);
    assert_eq!(CB2_HITS.load(Ordering::SeqCst), 2);
}

#[test]
fn missing_dll_logs_error_and_continues_processing_manifest() {
    let temp_dir = std::env::temp_dir().join(format!(
        "gta6repo_loader_test_Emulatör_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).expect("create temp dir");
    let log_path = temp_dir.join("gta6repo-loader.log");

    // Load a non-existent DLL first, followed by a known system DLL (version.dll) without VISE init
    let sys_version = PathBuf::from(r"C:\Windows\System32\version.dll");
    let manifest = ActiveLaunchModsManifest {
        mods: vec![
            ActiveModEntry {
                slug: "missing-mod".to_string(),
                title: "Missing Mod".to_string(),
                dll_path: temp_dir.join("olmayan_mod_şğü.g6mod.dll"),
                call_vise_init: true,
            },
            ActiveModEntry {
                slug: "valid-asi-probe".to_string(),
                title: "Valid ASI Probe".to_string(),
                dll_path: sys_version,
                call_vise_init: false,
            },
        ],
    };

    let outcomes = load_manifest_plugins(&manifest, &log_path);
    assert_eq!(outcomes.len(), 2);
    assert!(matches!(outcomes[0].status, PluginLoadStatus::Error(_)));
    assert_eq!(outcomes[1].status, PluginLoadStatus::LoadedAsi);

    let log_text = std::fs::read_to_string(&log_path).expect("read loader log");
    assert!(log_text.contains("missing-mod"));
    assert!(log_text.contains("ERROR"));
    assert!(log_text.contains("valid-asi-probe"));
    assert!(log_text.contains("LOADED [ASI]"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

static LATE_TICK_HITS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn late_tick_cb(_user: *mut c_void, _dt: f64) {
    LATE_TICK_HITS.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn async_late_and_reregistered_vise_ticks_fire_on_background_worker() {
    LATE_TICK_HITS.store(0, Ordering::SeqCst);
    let registry = ViseHostRegistry::new();
    // Start background worker BEFORE any ticks are registered (simulating async plugin init)
    registry.ensure_background_tick_worker();
    std::thread::sleep(std::time::Duration::from_millis(25));
    assert_eq!(LATE_TICK_HITS.load(Ordering::SeqCst), 0);

    let api = registry.as_host_api_v1();
    let mut h = ViseHandle::default();
    assert_eq!((api.register_tick)(api.ctx, late_tick_cb, std::ptr::null_mut(), &mut h), 0);
    std::thread::sleep(std::time::Duration::from_millis(55));
    let first_count = LATE_TICK_HITS.load(Ordering::SeqCst);
    assert!(first_count >= 1, "expected background tick worker to fire late tick");

    // Unregister down to 0 active ticks, wait, then re-register and ensure worker still fires
    assert_eq!((api.unregister_tick)(api.ctx, h), 0);
    std::thread::sleep(std::time::Duration::from_millis(30));
    let before_re = LATE_TICK_HITS.load(Ordering::SeqCst);
    let mut h2 = ViseHandle::default();
    assert_eq!((api.register_tick)(api.ctx, late_tick_cb, std::ptr::null_mut(), &mut h2), 0);
    std::thread::sleep(std::time::Duration::from_millis(55));
    assert!(LATE_TICK_HITS.load(Ordering::SeqCst) > before_re);
    let _ = (api.unregister_tick)(api.ctx, h2);
}
