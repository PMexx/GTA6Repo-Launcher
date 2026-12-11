# GTA6Repo Launcher Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build **GTA6Repo Launcher**, a single-file portable Windows desktop application (`Tauri v2` + Rust + React/TypeScript) with an embedded `wintrust.dll` VISE v1.0 / ASI Universal Mod Chain-Loader that connects to `gta6repo.com/api/v1` for 1-click conflict-free mod installation and auto-downloads/launches GTA VI emulator forks (`GimzzyLarp`, `Darner`, `Mandy`, `Larp`, `ReVIctory`, and custom local builds).

**Architecture:** A two-crate Rust Cargo workspace (`crates/gta6repo-loader` compiling to an embedded `wintrust.dll` proxy + VISE Public C ABI 1.0 host runtime, and `src-tauri` compiling `gta6repo-launcher.exe`) paired with a Vite + React + TypeScript + Tailwind dark-glass storefront frontend running on Windows 10/11 built-in WebView2. Mods live in isolated `%LOCALAPPDATA%\GTA6RepoLauncher\mods\<slug>\<version>\` directories and load across all forks without `bin\` proxy collisions, while non-VISE overlays stage atomically via `.gta6repo-staged.json`.

**Tech Stack:** Rust (`rustc 1.98+`, `x86_64-pc-windows-msvc`), Tauri v2 (`tauri = "2"`, `tauri-plugin-single-instance`, `tauri-plugin-deep-link`, `tauri-plugin-dialog`, `tauri-plugin-opener`), `reqwest` (streaming + JSON), `tokio`, `sha2`, `zip`, `winreg`, `windows-sys`, React 19, TypeScript, Tailwind CSS v4, `react-markdown` + `rehype-sanitize`, Vitest.

**Spec:** `C:\Emulatör\GTA6Repo-Launcher\docs\superpowers\specs\2026-12-08-gta6repo-launcher-design.md`

## Global Constraints

- Target platform: Windows 10 (22H2+) & Windows 11 (`x86_64-pc-windows-msvc`), DirectX 12, zero `.NET` or Python runtime requirement for end users.
- All project files live strictly inside `C:\Emulatör\GTA6Repo-Launcher`; never modify `C:\Emulatör\game`, `C:\Emulatör\GimzzyLarpv3`, `C:\Emulatör\Gimzzy-Larp`, or `C:\Emulatör\VIctoryLauncher*`, and never write files to OneDrive.
- `game_scarlett_master.exe` and all `.rpf` files in the user's game folder are strictly read-only.
- Live `GTA6Repo Public Launcher API v1.0` base URL is `https://gta6repo.com/api/v1` authenticated via `X-API-Key` (`option_env!("GTA6REPO_API_KEY")` with provisioned fallback `g6r_live_c67a62c01c96f6d76de09d5efede4187ced19da047702b7d` and `config.json` `api_key_override`), invoked strictly from Rust (`src-tauri`), never exposed in frontend JS.
- Compiled `gta6repo_loader.dll` (`wintrust.dll` proxy) MUST forward all 165 named exports of `C:\Windows\System32\wintrust.dll` on x64 via pure jump thunks and MUST be embedded into `gta6repo-launcher.exe` via `include_bytes!` for single-file `.exe` portability.
- Bilingual UI (`TR` / `EN`) with XSS-sanitized Markdown rendering for remote mod descriptions.

## Review Focus

1. **Zip-Slip traversal & single-folder wrapper `.zip` archives:** Community mod zips often wrap files inside a top-level folder (`MyMod-v1.0/xinput1_4.dll`) or could contain malicious `..\` paths — extractor must reject traversal before writing any byte and unwrap single-directory wrappers before classification (tested in Task 4).
2. **Non-ASCII Windows paths (`C:\Emulatör\...` & Turkish usernames):** Every Win32 path (`LoadLibraryExW`, `GetSystemDirectoryW`, `larp.exe run "..."`, JSON manifests) must handle UTF-16 / Unicode characters like `ö`, `ü`, `ş`, `ı` without corruption (tested in Tasks 1 and 5).
3. **Interrupted download or SHA-256 mismatch during install/update:** Must delete temporary `.part` file, leave any existing installed mod version untouched, and return an explicit hash-mismatch error (tested in Task 3).
4. **Pre-existing user DLLs in `<fork_bin>\` during `StagedOverlay` / `wintrust.dll` staging:** Staging over an untracked pre-existing file (e.g., user's manual `dxgi.dll`) must back it up as `<name>.g6backup` and restore it when unstaged rather than deleting the user's file (tested in Task 4).
5. **Malformed or adversarial `gta6repo://` deep-link URLs:** Must normalize scheme/host casing, strip query strings/trailing slashes, and reject slugs outside `^[a-z0-9][a-z0-9\-_]{0,120}$` (tested in Task 6).

---

### Task 1: Workspace Init & Universal `wintrust.dll` VISE v1.0 / ASI Mod Chain-Loader

**Files:**
- Create: `C:\Emulatör\GTA6Repo-Launcher\.gitignore`
- Create: `C:\Emulatör\GTA6Repo-Launcher\Cargo.toml`
- Create: `C:\Emulatör\GTA6Repo-Launcher\crates\gta6repo-loader\Cargo.toml`
- Create: `C:\Emulatör\GTA6Repo-Launcher\crates\gta6repo-loader\build.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\crates\gta6repo-loader\src\lib.rs`
- Test: `C:\Emulatör\GTA6Repo-Launcher\crates\gta6repo-loader\tests\loader_integration.rs`

**Interfaces:**
- Consumes: Environment variables `GTA6REPO_ACTIVE_MODS` (UTF-8 JSON file path) and `GTA6REPO_LOADER_LOG` (log file path) set by the Launcher at game spawn.
- Produces:
  - Compiled `target\release\gta6repo_loader.dll` (165 forwarded `wintrust.dll` exports + `DllMain`).
  - Shared schema structs exported by `gta6repo_loader` (`rlib`):
    ```rust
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
    pub fn load_manifest_plugins(manifest: &ActiveLaunchModsManifest, log_path: &Path) -> Vec<PluginLoadOutcome>;
    ```
  - Exact VISE Public C ABI 1.0 host layout (`#[repr(C)]` matching `true_kbm.rs` / `turkce_yama.rs` / `vcpdfr.rs`):
    `ViseStrView { data: *const c_char, len: usize }`, `ViseHandle { id: u32, generation: u32 }`, `VisePluginInfoV1 { size: u32, abi_major: u16, abi_minor: u16, name: ViseStrView, version: ViseStrView, author: ViseStrView }`, `ViseHostApiV1 { size: u32, abi_major: u16, abi_minor: u16, ctx: *mut c_void, log: extern "C" fn(*mut c_void, i32, ViseStrView), register_tick: extern "C" fn(*mut c_void, extern "C" fn(*mut c_void, f64), *mut c_void, *mut ViseHandle) -> i32, unregister_tick: extern "C" fn(*mut c_void, ViseHandle) -> i32 }`.

- [ ] **Step 1: Initialize Git repo, workspace `Cargo.toml`, and failing loader unit & Unicode-path integration tests**

Initialize `git init` in `C:\Emulatör\GTA6Repo-Launcher`, create workspace `Cargo.toml` (`members = ["crates/gta6repo-loader"]`, `resolver = "2"`), and write `crates/gta6repo-loader/tests/loader_integration.rs` asserting:
1. `ActiveLaunchModsManifest` round-trips JSON containing a Unicode directory (`Emulatör_Türkçe_Test\test_mod.g6mod.dll`).
2. `ViseHostApiV1` tick registry registers two callbacks, runs one tick step (`dt = 0.016`), invokes both, unregisters handle 1, and invokes only handle 2 on the next step.
3. Loading a missing DLL path records `PluginLoadStatus::Error` in `gta6repo-loader.log` without panicking or aborting subsequent mods in the manifest.

- [ ] **Step 2: Run `cargo test -p gta6repo-loader` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-loader`
Expected: FAIL (unimplemented symbols / compilation failure).

- [ ] **Step 3: Implement `build.rs` (165 `wintrust.dll` x64 jump-thunk forwarders + `.def`) and `src/lib.rs`**

In `build.rs`, parse `C:\Windows\System32\wintrust.dll`'s PE export directory directly in Rust to emit `OUT_DIR/wintrust_thunks.rs` (`global_asm!` `jmp qword ptr [rip + WINTRUST_FN_TABLE + i*8]`) and `OUT_DIR/wintrust.def` (`EXPORTS Name=gta6repo_wintrust_thunk_i` passed via `cargo:rustc-cdylib-link-arg=/DEF:...`).
In `src/lib.rs`, populate `WINTRUST_FN_TABLE` from `GetSystemDirectoryW` + `\wintrust.dll` before spawning the loader thread in `DllMain(DLL_PROCESS_ATTACH)` (only when loaded as `wintrust.dll` or when `GTA6REPO_ACTIVE_MODS` is set), load each `ActiveModEntry.dll_path` via `LoadLibraryExW(wide_ptr, 0, LOAD_WITH_ALTERED_SEARCH_PATH)`, invoke `vise_plugin_init` when `call_vise_init` is true, and run the 60 Hz tick thread while any VISE tick callbacks remain registered.

- [ ] **Step 4: Verify tests pass and all 165 `wintrust.dll` exports exist on the release DLL**

Run:
```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
cargo test -p gta6repo-loader
cargo build --release -p gta6repo-loader
python -c "import pefile; sys_pe=pefile.PE(r'C:\Windows\System32\wintrust.dll'); out_pe=pefile.PE(r'C:\Emulatör\GTA6Repo-Launcher\target\release\gta6repo_loader.dll'); s={e.name for e in sys_pe.DIRECTORY_ENTRY_EXPORT.symbols}; o={e.name for e in out_pe.DIRECTORY_ENTRY_EXPORT.symbols}; assert s.issubset(o), f'Missing: {s-o}'; print('Verified exports:', len(s))"
```
Expected: All tests PASS and `Verified exports: 165`.

- [ ] **Step 5: Commit Task 1**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add .gitignore Cargo.toml Cargo.lock crates/gta6repo-loader docs/
git commit -m "feat(loader): add wintrust.dll proxy with VISE v1.0 host and ASI chain-loader"
```

---

### Task 2: App Paths, Config Persistence & Pure-Rust PE64 Binary Inspector

**Files:**
- Modify: `C:\Emulatör\GTA6Repo-Launcher\Cargo.toml` (add `"src-tauri"` member once created)
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\Cargo.toml`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\paths.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\pe_inspect.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\lib.rs`

**Interfaces:**
- Produces:
  ```rust
  // paths.rs
  pub struct AppPaths {
      pub roaming_dir: PathBuf,     // %APPDATA%\GTA6RepoLauncher
      pub local_dir: PathBuf,       // %LOCALAPPDATA%\GTA6RepoLauncher
      pub config_file: PathBuf,
      pub forks_state_file: PathBuf,
      pub mods_state_file: PathBuf,
      pub active_mods_file: PathBuf,
      pub bindings_file: PathBuf,
      pub save_backups_dir: PathBuf,
      pub forks_dir: PathBuf,
      pub mods_vault_dir: PathBuf,
      pub downloads_dir: PathBuf,
      pub logs_dir: PathBuf,
      pub catalog_cache_file: PathBuf,
  }
  impl AppPaths {
      pub fn resolve_default() -> Result<Self, String>;
      pub fn from_roots(roaming: PathBuf, local: PathBuf) -> Result<Self, String>;
  }
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct GameSettings {
      pub console: ConsoleMode,       // SeriesX | SeriesS
      pub resolution: String,         // e.g. "2560x1440"
      pub frame_rate: u32,            // 30 | 40 | 60 | 120 | 1000
      pub upscaler: UpscalerMode,     // DlssQuality | DlssBalanced | DlssPerformance | DlssUltraPerf | Dlaa | Fsr | Off
      pub dlss_preset: String,        // "" | "m" | "l" | "k" | "j"
      pub frame_gen: u8,              // 0 | 2 | 3 | 4
      pub mfg_unlocker: bool,
      pub ray_tracing: RayTracingMode,// Full | Reduced | Off
      pub graphics: GraphicsQuality,  // Default | Ultra
      pub stream_budget_mb: Option<u32>,
      pub recording_threads: Option<u8>,
      pub keyboard_enabled: bool,
      pub shader_wait_full: bool,
      pub skip_intro: bool,
      pub fullscreen_borderless: bool,
  }
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct LauncherConfig {
      pub language: String,           // "tr" | "en"
      pub game_exe_path: Option<PathBuf>,
      pub selected_fork_id: String,
      pub shader_cache_dir: Option<PathBuf>,
      pub minimize_on_launch: bool,
      pub auto_check_updates: bool,
      pub api_key_override: Option<String>,
      pub forks_manifest_url: String, // default "https://gta6repo.com/launcher/forks.json"
      pub settings: GameSettings,
  }
  pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String>;
  pub fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T;

  // pe_inspect.rs
  #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
  pub enum ForkFamily { Larp, Victory }
  pub fn pe_exports_symbol(pe_bytes: &[u8], symbol: &str) -> bool;
  pub fn detect_fork_family_from_exe(exe_path: &Path) -> Result<ForkFamily, String>;
  ```

- [ ] **Step 1: Write failing unit tests in `paths.rs` and `pe_inspect.rs`**

Test assertions:
1. `AppPaths::from_roots` creates all required directories under a temp path containing Turkish characters (`Emulatör_Geçici`), and `write_json_atomic` + `read_json_or_default` preserves `LauncherConfig`.
2. `pe_exports_symbol` returns `true` for `"WinVerifyTrust"` on `C:\Windows\System32\wintrust.dll` and `true` for `"vise_plugin_init"` on `target\release\gta6repo_loader.dll` / real mod DLLs, and `false` for `"nonexistent_sym"`.
3. `detect_fork_family_from_exe` detects `ForkFamily::Larp` on `C:\Emulatör\GimzzyLarpv3\bin\larp.exe` and `ForkFamily::Victory` on `C:\Emulatör\VIctoryLauncher-1.3.10\victory.exe` (skipping gracefully if those paths are absent on another dev machine, plus testing synthetic byte buffers containing `LARP_CACHE_DIR` vs `VICTORY_HOME`).

- [ ] **Step 2: Run `cargo test -p gta6repo-launcher` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher`
Expected: FAIL.

- [ ] **Step 3: Implement `paths.rs` and `pe_inspect.rs`**

Implement `AppPaths`, `LauncherConfig` defaults (`language = "tr"`, `selected_fork_id = "gimzzy-larp"`, `resolution = "2560x1440"`, `frame_rate = 60`, `skip_intro = true`), atomic temp-file-rename JSON persistence, PE64 export directory RVA->file-offset lookup in `pe_exports_symbol`, and binary marker scan in `detect_fork_family_from_exe`.

- [ ] **Step 4: Run `cargo test -p gta6repo-launcher` to verify pass**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher`
Expected: PASS.

- [ ] **Step 5: Commit Task 2**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add Cargo.toml Cargo.lock src-tauri/
git commit -m "feat(core): add AppPaths config persistence and PE64 export/fork inspector"
```

---

### Task 3: `GTA6Repo Public Launcher API v1.0` Client, Offline Cache & Verified Downloader

**Files:**
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\api.rs`
- Modify: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\lib.rs`

**Interfaces:**
- Consumes: `AppPaths`, `LauncherConfig`.
- Produces:
  ```rust
  pub struct Gta6RepoClient { /* reqwest::Client, base_url, api_key */ }
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct DownloadProgress {
      pub key: String,
      pub downloaded_bytes: u64,
      pub total_bytes: Option<u64>,
      pub phase: String, // "downloading" | "verifying" | "extracting" | "done"
  }
  impl Gta6RepoClient {
      pub fn new(base_url: &str, api_key_override: Option<&str>) -> Result<Self, String>;
      pub async fn health(&self) -> Result<ApiHealthResponse, String>;
      pub async fn categories(&self) -> Result<Vec<ModCategory>, String>;
      pub async fn list_mods(&self, query: &ModListQuery, cache_file: Option<&Path>) -> Result<ModListResponse, String>;
      pub async fn get_mod(&self, id_or_slug: &str) -> Result<ModDetail, String>;
      pub async fn resolve_download(&self, id_or_slug: &str, version_id: Option<u64>) -> Result<ModDownloadTicket, String>;
      pub async fn fetch_optional_json<T: DeserializeOwned>(&self, url: &str) -> Result<Option<T>, String>; // returns Ok(None) on HTTP 404 for forks.json / version.json
      pub async fn download_verified_file<F>(&self, url: &str, dest_path: &Path, expected_sha256: Option<&str>, key: &str, on_progress: F) -> Result<PathBuf, String>
      where F: Fn(DownloadProgress) + Send + Sync;
  }
  ```

- [ ] **Step 1: Write failing unit/mock-HTTP tests in `api.rs`**

Use a local async `tokio::net::TcpListener` test HTTP server inside `#[cfg(test)]` to test:
1. `X-API-Key` header attachment and exact JSON deserialization matching real `gta6repo.com/api/v1` payloads (`ModCategory`, `ModSummary`, `ModDetail` with `description_markdown` & `versions`, `ModDownloadTicket` with `sha256` & `vt_status`).
2. `list_mods` writes `catalog_cache_file` on HTTP 200 and falls back cleanly to cached JSON when the server is unreachable.
3. **Review Focus #3:** `download_verified_file` streams to `<dest>.part`, verifies SHA-256 case-insensitively, atomically renames on match, and **deletes `<dest>.part` while leaving any pre-existing `<dest>` file intact** when SHA-256 mismatches or connection drops early.

- [ ] **Step 2: Run `cargo test -p gta6repo-launcher api::` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher api::`
Expected: FAIL.

- [ ] **Step 3: Implement `Gta6RepoClient` and streaming SHA-256 downloader in `api.rs`**

Wire `DEFAULT_API_BASE = "https://gta6repo.com/api/v1"` and `option_env!("GTA6REPO_API_KEY").unwrap_or("g6r_live_c67a62c01c96f6d76de09d5efede4187ced19da047702b7d")`, streaming chunk reader (`response.chunk().await`) updating `sha2::Sha256` and calling `on_progress`, plus `.part` cleanup on error.

- [ ] **Step 4: Run unit tests + live smoke check against `https://gta6repo.com/api/v1/health`**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher api::`
Expected: PASS.

- [ ] **Step 5: Commit Task 3**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add src-tauri/src/api.rs src-tauri/src/lib.rs src-tauri/Cargo.toml Cargo.lock
git commit -m "feat(api): add GTA6Repo API v1 client, offline cache, and SHA-256 streaming downloader"
```

---

### Task 4: Smart Mod Classifier, Multi-Variant Extractor & Conflict-Free Staging Engine

**Files:**
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\mods.rs`
- Modify: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\lib.rs`

**Interfaces:**
- Consumes: `AppPaths`, `pe_exports_symbol`, `ActiveModEntry`, `ActiveLaunchModsManifest`.
- Produces:
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
  pub enum ModKind { VisePlugin, AsiPlugin, StagedOverlay }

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
      pub install_root: PathBuf,       // effective active variant directory inside mods\<slug>\<version>\
      pub entry_dlls: Vec<PathBuf>,    // absolute paths to <slug>.g6mod.dll or *.asi
      pub overlay_files: Vec<String>,  // relative paths to stage into <fork_bin> for StagedOverlay
      pub config_files: Vec<PathBuf>,  // detected *.ini / *.toml files editable in UI
      pub installed_at: String,
  }

  #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
  pub struct StageConflict {
      pub relative_path: String,
      pub first_mod_slug: String,
      pub second_mod_slug: String,
  }

  pub fn install_mod_from_zip(paths: &AppPaths, zip_path: &Path, meta: ModInstallMeta) -> Result<InstalledMod, String>;
  pub fn set_mod_enabled(paths: &AppPaths, slug: &str, enabled: bool) -> Result<Vec<InstalledMod>, String>;
  pub fn reorder_mod(paths: &AppPaths, slug: &str, new_index: usize) -> Result<Vec<InstalledMod>, String>;
  pub fn uninstall_mod(paths: &AppPaths, slug: &str, active_fork_bins: &[PathBuf]) -> Result<Vec<InstalledMod>, String>;
  pub fn detect_overlay_conflicts(mods: &[InstalledMod]) -> Vec<StageConflict>;
  pub fn prepare_mods_for_launch(paths: &AppPaths, fork_bin_dir: &Path, loader_dll_bytes: &[u8]) -> Result<ActiveLaunchModsManifest, String>;
  pub fn clean_all_staged_files(fork_bin_dir: &Path) -> Result<(), String>;
  ```

- [ ] **Step 1: Write failing unit tests in `mods.rs` covering all 4 real GTA6Repo mod layouts + Review Focus #1 & #4**

Test assertions:
1. **Review Focus #1 (Zip-Slip & Single-Root Unwrapping):** Extracting a zip with `../evil.dll` fails immediately with zero files written; extracting a zip wrapped in `TrueKBM-1.0/xinput1_4.dll` unwraps `TrueKBM-1.0/` automatically.
2. **VISE Proxy Aliasing:** A zip containing a PE DLL named `xinput1_4.dll` exporting `vise_plugin_init` + `true_kbm.ini` classifies as `ModKind::VisePlugin`, creates `<slug>.g6mod.dll` beside `true_kbm.ini`, and leaves `overlay_files` empty.
3. **Multi-Variant Unwrapping (`VCPDFR` layout):** A zip with `Standalone (No Menyoo Required)/winmm.dll`, `Menyoo DX12 Plugin/menyooStuff/plugins/vcpdfr.dll`, and `VISE ASI Plugin/vcpdfr.asi` selects `VISE ASI Plugin/` as `install_root` and classifies as `ModKind::VisePlugin` (or `AsiPlugin` if no `vise_plugin_init` export).
4. **Collision Guard & Review Focus #4 (Pre-existing File Backup/Restore):** Two enabled `StagedOverlay` mods both claiming `dxgi.dll` return a `StageConflict` and refuse launch staging; when one `StagedOverlay` mod stages `dxgi.dll` into a `fork_bin_dir` that already had a user's `dxgi.dll`, the user's file is backed up to `dxgi.dll.g6backup` and restored byte-for-byte when the mod is disabled or `clean_all_staged_files` runs!

- [ ] **Step 2: Run `cargo test -p gta6repo-launcher mods::` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher mods::`
Expected: FAIL.

- [ ] **Step 3: Implement `mods.rs` (`install_mod_from_zip`, classifier, `.gta6repo-staged.json` backup/reconciler, `active-launch-mods.json` writer)**

Recognize system/proxy names (`xinput1_4.dll`, `d3d12.dll`, `d3dcompiler_47.dll`, `winmm.dll`, `version.dll`, `dinput8.dll`, `dxgi.dll`), alias VISE-exporting proxy DLLs to `<slug>.g6mod.dll` in place, write `.gta6repo-staged.json` tracking `{ relative_path, sha256, had_backup }` in `fork_bin_dir`, and deploy `loader_dll_bytes` to `<fork_bin_dir>\wintrust.dll` using the exact same backup-preserving staging mechanism.

- [ ] **Step 4: Run tests (including against real `.zip` files in `C:\Emulatör\Gimzzy-Larp\release\` if present)**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher mods::`
Expected: PASS.

- [ ] **Step 5: Commit Task 4**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add src-tauri/src/mods.rs src-tauri/src/lib.rs
git commit -m "feat(mods): add smart VISE/ASI/overlay mod classifier and backup-safe staging engine"
```

---

### Task 5: Multi-Fork Registry, Settings Adapter & Direct Game Process Runner

**Files:**
- Modify: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\build.rs` (ensure `gta6repo_loader.dll` path/embedding hook is wired)
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\forks.rs`
- Modify: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\lib.rs`

**Interfaces:**
- Consumes: `AppPaths`, `LauncherConfig`, `GameSettings`, `ForkFamily`, `detect_fork_family_from_exe`, `Gta6RepoClient`, `prepare_mods_for_launch`.
- Produces:
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct ForkCatalogEntry {
      pub id: String,                 // "gimzzy-larp" | "darner" | "mandy" | "larp" | "revictory" | custom
      pub name: String,
      pub gpu_vendor: String,         // "nvidia" | "amd" | "any"
      pub family: ForkFamily,
      pub latest_version: String,
      pub download_url: Option<String>,
      pub download_size_bytes: Option<u64>,
      pub sha256: Option<String>,
      pub installed_version: Option<String>,
      pub exe_path: Option<PathBuf>,
      pub is_local_linked: bool,
      pub update_available: bool,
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

  pub fn parse_codeberg_releases_into_catalog(releases_json: &str) -> Vec<ForkCatalogEntry>;
  pub fn auto_detect_local_forks(paths: &AppPaths) -> Vec<InstalledForkRecord>;
  pub fn link_local_fork_folder(paths: &AppPaths, folder: &Path, custom_name: Option<String>) -> Result<InstalledForkRecord, String>;
  pub fn import_fork_zip(paths: &AppPaths, zip_path: &Path, fork_id: &str, version: &str) -> Result<InstalledForkRecord, String>;
  pub fn build_launch_plan(paths: &AppPaths, config: &LauncherConfig, fork: &InstalledForkRecord) -> Result<LaunchPlan, String>;
  pub fn apply_high_perf_gpu_preference(exe_path: &Path) -> Result<(), String>;
  pub fn decode_exit_code(code: i32) -> Option<String>;
  ```

- [ ] **Step 1: Write failing unit tests in `forks.rs` (including Review Focus #2 Unicode path handling)**

Test assertions:
1. `parse_codeberg_releases_into_catalog` parses a sample Codeberg `klkk/klk-launcher` JSON array (`gimzzy-2.0.0`, `trustno1-v2026.12.02.02`, `mandy-2026.12.04`, `larp-2026.12.05`, `revictory-2026.12.01`), skips `launcher-v*` tags, picks the newest release per fork line, and marks `.exe` vs `.zip` assets accurately.
2. **Review Focus #2:** `build_launch_plan` for `ForkFamily::Larp` with `game_exe_path = C:\Emulatör\game\game_scarlett_master.exe`, `SeriesS`, `3440x1440`, `60` FPS, `RayTracingMode::Reduced`, `GraphicsQuality::Ultra`, `stream_budget_mb = Some(4096)`, and `skip_intro = true` produces args `["run", "C:\\Emulatör\\game\\game_scarlett_master.exe", "--execute", "--console", "series-s", "--stream-budget", "4096", "--", "-skipToIIS"]` and exact `LARP_*` env vars (`LARP_RESOLUTION=3440x1440`, `LARP_FRAME_RATE=60`, `LARP_RAY_TRACING=reduced`, `LARP_GRAPHICS=ultra`, `LARP_DATA_DIR=%APPDATA%\GimzzyLarp\data`).
3. `build_launch_plan` for `ForkFamily::Victory` produces valid `victory-settings.txt` key-value lines (`VICTORY_MENU_CONSOLE`, `VICTORY_MENU_DLSS`, `VICTORY_MENU_FRAMEGEN`, `VICTORY_MNK`) and CLI `run` args.
4. `decode_exit_code(-2005270524)` (`0x887A0004` as `i32`) returns the DXGI GPU hang / wrong iGPU diagnostic message; `decode_exit_code(-2147483645)` returns the conflicting DXGI hook diagnostic.

- [ ] **Step 2: Run `cargo test -p gta6repo-launcher forks::` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher forks::`
Expected: FAIL.

- [ ] **Step 3: Implement `forks.rs` (ForkRegistry, auto-detect of `C:\Emulatör\GimzzyLarpv3`, download/import, `LaunchPlan`, async process runner & `VictoryFamily` runtime helper commands)**

Embed `include_bytes!("../../target/release/gta6repo_loader.dll")` (with a build-time fallback stub during `cargo test` if release loader isn't built yet, verified in release builds), auto-detect `C:\Emulatör\GimzzyLarpv3` on first startup without modifying it until launch staging, support running `darner.exe get-d3d12` / `get-dlss` / `get-fsr` helper commands, stream child `stdout`+`stderr` lines via callback/Tauri event `game-log-line` and `game-state-changed` (`Starting` -> `CompilingPipelines` -> `Running` -> `Exited`), and write `HKCU\Software\Microsoft\DirectX\UserGpuPreferences` (`GpuPreference=2;`) in `apply_high_perf_gpu_preference`.

- [ ] **Step 4: Run `cargo test -p gta6repo-launcher forks::` to verify pass**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher forks::`
Expected: PASS.

- [ ] **Step 5: Commit Task 5**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add src-tauri/
git commit -m "feat(forks): add multi-fork Codeberg/manifest registry, settings mapper, and game runner"
```

---

### Task 6: Cross-Fork Save Manager, `bindings.ini` Editor, `gta6repo://` Deep Links & Tauri Commands

**Files:**
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\saves_keys.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\deeplink.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\commands.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\main.rs`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\tauri.conf.json`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\capabilities\default.json`
- Modify: `C:\Emulatör\GTA6Repo-Launcher\src-tauri\src\lib.rs`

**Interfaces:**
- Consumes: `AppPaths`, `LauncherConfig`, `Gta6RepoClient`, `mods::*`, `forks::*`.
- Produces:
  ```rust
  // saves_keys.rs
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct SaveLocationInfo {
      pub source_id: String,        // "gimzzy-larp" | "victory" | "legacy-gimzzy"
      pub label: String,
      pub path: PathBuf,
      pub exists: bool,
      pub file_count: usize,
      pub last_modified: Option<String>,
  }
  pub fn discover_save_locations() -> Vec<SaveLocationInfo>;
  pub fn backup_saves(paths: &AppPaths, source_path: &Path, label: &str) -> Result<SaveBackupEntry, String>;
  pub fn restore_save_backup(backup_zip_or_dir: &Path, target_save_dir: &Path) -> Result<(), String>;
  pub fn sync_saves_between(source_save_dir: &Path, target_save_dir: &Path) -> Result<usize, String>;
  pub fn export_saves_zip(source_save_dir: &Path, dest_zip: &Path) -> Result<(), String>;
  pub fn parse_bindings_ini(content: &str) -> Vec<KeyBindingRow>;
  pub fn serialize_bindings_ini(rows: &[KeyBindingRow]) -> String;
  pub fn default_gtav_pc_bindings_ini() -> String;

  // deeplink.rs
  #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
  pub enum DeepLinkAction {
      InstallMod { slug: String, version_id: Option<u64> },
      OpenMod { slug: String },
  }
  pub fn parse_gta6repo_uri(raw: &str) -> Result<DeepLinkAction, String>;
  pub fn register_url_protocol_hkcu(exe_path: &Path) -> Result<(), String>;
  pub fn unregister_url_protocol_hkcu() -> Result<(), String>;
  ```

- [ ] **Step 1: Write failing unit tests in `saves_keys.rs` and `deeplink.rs` (including Review Focus #5)**

Test assertions:
1. **Review Focus #5:** `parse_gta6repo_uri` accepts `"gta6repo://install/true-11-raw-mouse-pc-keyboard-controls-standalone/"`, `"GTA6REPO://INSTALL/my-mod?version=146"`, and `"gta6repo://mod/vcpdfr"`, returning normalized lowercase `slug` and `version_id = Some(146)`, while rejecting `"gta6repo://install/../../cmd"`, `"http://evil.com/install/x"`, and `"gta6repo://install/bad slug;rm"`.
2. `backup_saves`, `sync_saves_between`, `export_saves_zip`, and `restore_save_backup` preserve nested `0009000000000001\00000000-...\SARC*` files and automatically create a safety backup of `target_save_dir` before overwriting.
3. `parse_bindings_ini` + `serialize_bindings_ini` round-trips `C:\Emulatör\GimzzyLarpv3\bin\bindings.ini` format preserving comments/keys.

- [ ] **Step 2: Run `cargo test -p gta6repo-launcher` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test -p gta6repo-launcher`
Expected: FAIL.

- [ ] **Step 3: Implement `saves_keys.rs`, `deeplink.rs`, `commands.rs`, and Tauri v2 app entry (`lib.rs`, `main.rs`, `tauri.conf.json`)**

Wire `tauri_plugin_single_instance::init` (forwarding CLI argv `gta6repo://...` to the primary window via Tauri event `deep-link-action`), `register_url_protocol_hkcu` on startup, and expose complete `#[tauri::command]` handlers for config, fork catalog/download/import/gpu-fix/launch/stop, mod store browse/detail/install/toggle/reorder/config-edit/uninstall, saves backup/restore/sync/zip, keybindings read/write/reset, and log history.

- [ ] **Step 4: Run all Rust workspace tests**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; cargo test --workspace`
Expected: All tests in `gta6repo-loader` and `gta6repo-launcher` PASS.

- [ ] **Step 5: Commit Task 6**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add src-tauri/ Cargo.lock
git commit -m "feat(tauri): add save manager, bindings editor, gta6repo:// deep links, and IPC commands"
```

---

### Task 7: React + TypeScript Storefront UI, End-to-End Portable `.exe` Build & Web Integration Kit

**Files:**
- Create: `C:\Emulatör\GTA6Repo-Launcher\package.json`
- Create: `C:\Emulatör\GTA6Repo-Launcher\tsconfig.json`
- Create: `C:\Emulatör\GTA6Repo-Launcher\vite.config.ts`
- Create: `C:\Emulatör\GTA6Repo-Launcher\index.html`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\main.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\styles.css`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\types.ts`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\i18n.ts`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\api\tauri.ts`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\App.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\views\HomeView.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\views\ModHubView.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\views\MyModsView.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\views\SettingsView.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\views\SavesKeysView.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\views\LogsView.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\src\__tests__\ui_logic.test.tsx`
- Create: `C:\Emulatör\GTA6Repo-Launcher\build.ps1`
- Create: `C:\Emulatör\GTA6Repo-Launcher\dist\launcher-integration\forks.json`
- Create: `C:\Emulatör\GTA6Repo-Launcher\dist\launcher-integration\version.json`
- Create: `C:\Emulatör\GTA6Repo-Launcher\dist\launcher-integration\GTA6REPO_WEB_BUTTON_SNIPPET.md`

**Interfaces:**
- Consumes: All Tauri IPC commands from `src-tauri/src/commands.rs` and Tauri events (`download-progress`, `game-log-line`, `game-state-changed`, `deep-link-action`).
- Produces:
  - Production single-file portable executable `C:\Emulatör\GTA6Repo-Launcher\dist\GTA6Repo-Launcher.exe` (with embedded `wintrust.dll` universal mod loader and custom app icon).
  - Ready-to-upload `forks.json`, `version.json`, and `gta6repo://install/<slug>` button snippet for `gta6repo.com`.

- [ ] **Step 1: Scaffold Vite + React + TypeScript + Vitest and write failing frontend tests in `src/__tests__/ui_logic.test.tsx`**

Install npm dependencies (`react`, `react-dom`, `@tauri-apps/api`, `lucide-react`, `react-markdown`, `rehype-sanitize`, `tailwindcss`, `@tailwindcss/vite`, `vitest`, `@testing-library/react`, `jsdom`).
Write tests in `src/__tests__/ui_logic.test.tsx` asserting:
1. `ModDetail` Markdown renderer strips `<script>alert(1)</script>` and `javascript:` links via `rehype-sanitize` while rendering headings/lists cleanly.
2. Bilingual `TR` / `EN` dictionary switches UI labels without missing keys.
3. Update badge computation marks an installed mod as `Update Available` when `remote.latest_version.id !== local.version_id`.

- [ ] **Step 2: Run `npm test` to verify failure**

Run: `Set-Location 'C:\Emulatör\GTA6Repo-Launcher'; npm test -- --run`
Expected: FAIL.

- [ ] **Step 3: Implement the 6 views (`Home`, `ModHub`, `MyMods`, `Settings`, `SavesKeys`, `Logs`), custom Vice City dark-glass window chrome, `build.ps1`, and `dist/launcher-integration/` templates**

Build frameless titlebar (`appWindow.minimize()`, `toggleMaximize()`, `close()`), `HomeView` (Game EXE picker, Fork selector + 1-click download/import, quick Series X/S + Resolution + FPS pills, active mod pill, **PLAY GTA VI / STOP** CTA, live download/pipeline bar), `ModHubView` (`Ctrl+K` search, 8 category filters, VirusTotal `CLEAN` badge, sanitized Markdown detail drawer, 1-click Install/Update), `MyModsView` (enable toggles, load-order controls, built-in `.ini` modal editor, `.zip` sideload, conflict alert banner), `SettingsView` (Display/Upscaling/FrameGen/RT/StreamBudget/ShaderCache, GPU Fix button, Clean Staging/Protocol button), `SavesKeysView` (Save Backup/Restore/Sync/Zip + interactive `bindings.ini` key capture & GTA V PC reset), and `LogsView` (streaming `play.log` + `gta6repo-loader.log` + crash decoder).
Write `build.ps1` to build `gta6repo-loader` (`--release`) first, build `npm run build`, build `gta6repo-launcher` (`--release`), and copy the portable binary to `dist\GTA6Repo-Launcher.exe`.

- [ ] **Step 4: Run all frontend + Rust tests and execute full production build (`.\build.ps1`)**

Run:
```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
npm test -- --run
cargo test --workspace
.\build.ps1
Get-Item 'C:\Emulatör\GTA6Repo-Launcher\dist\GTA6Repo-Launcher.exe' | Select-Object FullName, Length
```
Expected: All Vitest + Cargo tests PASS, and `dist\GTA6Repo-Launcher.exe` exists (~8–15 MB standalone portable `.exe`).

- [ ] **Step 5: Commit Task 7**

```powershell
Set-Location 'C:\Emulatör\GTA6Repo-Launcher'
git add package.json package-lock.json tsconfig.json vite.config.ts index.html src/ src-tauri/ build.ps1 dist/launcher-integration/
git commit -m "feat(ui): build GTA6Repo Launcher storefront UI and portable release pipeline"
```
