# GTA6Repo Launcher — Architecture & Design Specification

**Date:** 2026-12-08  
**Project Root:** `C:\Emulatör\GTA6Repo-Launcher`  
**Target OS:** Windows 10 (22H2+) & Windows 11 (`x86_64-pc-windows-msvc`)  
**Connected Platform:** `https://gta6repo.com` (`GTA6Repo Public Launcher API v1.0`)

---

## 1. Intent & Why

`gta6repo.com` is an active GTA VI PC community mod repository featuring moderated uploads, SHA-256 integrity hashes, VirusTotal v3 scan verification, 8 mod categories, and a live `GTA6Repo Public Launcher API v1.0` (`/api/v1/*`).

Today, GTA VI players on Xbox-to-Windows compatibility forks (`GimzzyLarp`, `Darner`, `Mandy`, `ReVIctory`, `Larp`, `CNF-Larp`, `Vesper`, `Foxhound`) face three major pain points:
1. **Fragmented forks & clunky launchers:** Vanilla builds like `GimzzyLarp v3.0.0` use console scripts (`play.cmd` / `menu.ps1` / `options.ini`), while third-party launchers (`KLK / VIctoryLauncher`) require installing the `.NET 8 Desktop Runtime` and have **zero mod store or mod management**.
2. **DLL proxy collisions & hostile scripts:** Most standalone GTA VI mods hijack `xinput1_4.dll`, `winmm.dll`, `version.dll`, or `dxgi.dll`. Installing two mods that both ship `xinput1_4.dll` overwrites one of them, `GimzzyLarpv3\bin\menu.ps1` unconditionally deletes `bin\dxgi.dll` on startup, and switching forks forces players to manually re-copy mods and save files.
3. **Manual download-extract friction:** Players browsing `gta6repo.com` must manually download `.zip` archives, read installation instructions for standalone vs. Menyoo vs. VISE layouts, and drag files around.

**GTA6Repo Launcher** solves all three by combining a **Multi-Fork Emulator Auto-Downloader & Runner**, a **Live `gta6repo.com` 1-Click Mod Hub** (including `gta6repo://` browser deep-links), a **Conflict-Free Universal Rust Mod Chain-Loader (`wintrust.dll`)**, and **Unified Save / Keybind / Log Tools** in a single lightweight native Windows app.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
1. **Single Game Dump Configuration:** User selects `game_scarlett_master.exe` once; validated and shared across all installed forks.
2. **Multi-Fork Auto-Downloader, Importer & Runner:**
   - Users can pick from supported emulator forks (`GimzzyLarp`, `Darner`, `Mandy`, `Larp / CNF-Larp`, `ReVIctory` [AMD], plus local custom builds).
   - If a selected fork is not installed locally, the launcher downloads it automatically with progress & hash/size verification, extracts it under `%LOCALAPPDATA%\GTA6RepoLauncher\forks\<fork-id>\<version>\`, and runs GTA VI through that fork.
   - Users can also link an already-extracted local fork folder (e.g., `C:\Emulatör\GimzzyLarpv3`) or import a downloaded fork `.zip` archive offline (e.g., `GimzzyLarpV3.0.0.zip`).
3. **Integrated `gta6repo.com` Mod Store & 1-Click Lifecycle:**
   - Browse, search, filter by the 8 live `gta6repo.com` categories, sort, and view rich mod details (cover art, Markdown descriptions, version changelogs, download/rating stats, SHA-256 hash, VirusTotal `CLEAN 0/67` badge).
   - 1-click **Install**, **Update** (comparing installed `version_id` against `latest_version.id`), **Enable / Disable** toggle, **Open Mod Config (`.ini`)**, and **Uninstall**.
4. **Browser-to-Launcher Deep Links (`gta6repo://`):**
   - Registers the `gta6repo://` URL protocol under `HKCU\Software\Classes\gta6repo` (no Admin UAC prompt required).
   - Single-instance lock forwards `gta6repo://install/<slug>` (and `gta6repo://mod/<slug>`) from Chrome/Edge to the running launcher window (or boots it cold) and triggers installation.
5. **Conflict-Free Universal Mod Loading Across All Forks:**
   - Multiple standalone DLL/ASI mods (even if three separate `.zip` packages all originally shipped an `xinput1_4.dll` or `winmm.dll`!) run simultaneously without overwriting each other and remain active when switching forks.
   - Spawns `larp.exe` / `victory.exe` / `darner.exe` directly, bypassing `menu.ps1` so `dxgi.dll` mods (such as Menyoo DX12) are never deleted.
6. **Player QoL Suite:**
   - Unified Graphics/Performance/Console settings mapped cleanly to each fork family (`LARP_*` + CLI flags vs. `VICTORY_*` + `victory-settings.txt`).
   - High-performance discrete GPU preference helper (`HKCU\Software\Microsoft\DirectX\UserGpuPreferences`) & NVIDIA profile status check.
   - Cross-Fork Save Manager (view save slots, 1-click backup, restore, `.zip` export/import, and 1-click sync/copy saves between `GimzzyLarp` and `VIctory`/`Darner` data folders).
   - Keybindings Editor for `bindings.ini` (including 1-click GTA V PC default preset).
   - Live Game Console & Crash Diagnostics (real-time `stdout`/`stderr` streaming + exit-code explanation).

### Non-Goals (v1)
- **Never touch game dump files:** `game_scarlett_master.exe` and all `.rpf` files in the game directory are strictly read-only.
- **No server-side edits in this workspace:** `gta6repo.com` runs on a separate remote server. This repo builds the Windows desktop client + mod chain-loader DLL (and outputs a small integration snippet documenting the `gta6repo://install/<slug>` HTML button and API key scoping recommendations for `gta6repo.com`).
- **No in-launcher mod uploading or user account auth in v1:** Mod submission and VirusTotal scanning already live at `https://gta6repo.com/upload`.
- **No macOS/Linux targets:** Strictly Windows x64 DirectX 12.

### Anti-Goals (Failure Conditions Even If Functional)
- Requiring end users to install `.NET 8 Desktop Runtime`, Python, Node.js, or Visual Studio build tools.
- High background RAM/CPU consumption while GTA VI is running (must idle near 0% CPU while game runs; minimize/hide option on launch).
- Leaving orphaned or conflicting DLLs inside a fork's `bin\` directory after a user toggles a mod off.
- Breaking mods that locate their `.ini` or data files via `GetModuleFileNameW(hModule)` (such as `True KBM` reading `true_kbm.ini` or `Türkçe Yama` reading its string table next to its own DLL).

---

## 3. Constraints & Verified Environment Facts

1. **Verified `GTA6Repo Public Launcher API v1.0` (`https://gta6repo.com/api/v1`):**
   - Authentication header: `X-API-Key: <key>` (or `Authorization: Bearer <key>`).
   - **Provisioning & Key Configuration:** Wired in `src-tauri/src/api.rs` via compile-time `option_env!("GTA6REPO_API_KEY")` falling back to the provisioned live `GTA6Repo Public Launcher API` key (`g6r_live_c67a62c01c96f6d76de09d5efede4187ced19da047702b7d`), with an optional `api_key_override` field in `%APPDATA%\GTA6RepoLauncher\config.json` for key rotation or staging servers.
   - *Security constraint:* Because any key shipped inside a client binary can be read by end users, the server-side `g6r_live_...` launcher key MUST remain strictly scoped to the 5 read-only `GET /api/v1/*` endpoints with IP rate limiting (zero admin write permissions). All API calls happen from the Rust backend (`reqwest`), never from frontend JS.
   - Verified endpoints & schemas:
     - `GET /api/v1/health` -> `{ ok, service, version, server_time, stats: { mods, downloads, categories } }`
     - `GET /api/v1/categories` -> `{ ok, categories: [{ id, slug, name, description, mod_count }] }`
     - `GET /api/v1/mods?q=&category=&sort=latest&page=1&limit=20` -> `{ ok, page, limit, total, total_pages, mods: [...] }`
     - `GET /api/v1/mods/:idOrSlug` -> `{ ok, mod: { id, slug, title, summary, description_markdown, thumbnail_url, game_version, tags, category, author, stats, gallery, requirements, conflicts, versions: [...] } }`
     - `GET /api/v1/mods/:idOrSlug/download?version=&format=json` -> `{ ok, mod_id, slug, version_id, version, file_name, file_size_bytes, sha256, vt_status, vt_positives, vt_total, url }` (triggers server download counter and returns direct `.zip` URL + expected SHA-256).
2. **Verified Emulator Binary Families & PE Imports:**
   - Both **`larp`-family** (`GimzzyLarpv3\bin\larp.exe`, `Larp`, `CNF-Larp`) and **`victory`-family** (`victory.exe`, `darner.exe`, `mandy.exe`, `revictory.exe`) are `x86_64` Rust executables that statically import **`wintrust.dll` (`WinVerifyTrust`)**.
   - Verified `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs`: **`wintrust.dll` is NOT in `KnownDLLs`**, and zero existing GTA VI community mods use `wintrust.dll` (unlike `dxgi.dll`, `xinput1_4.dll`, `winmm.dll`, and `version.dll`).
   - Both families support `run "<path\to\game_scarlett_master.exe>" --execute [--console series-s] [--stream-budget <MB>] -- [-skipToIIS]`.
3. **Local Build Toolchains Available:**
   - `rustc 1.98.1` / `cargo 1.98.1` (`x86_64-pc-windows-msvc`), `node v24.19.0`, `npm 11.17.0`.
   - Windows 10/11 built-in `WebView2` runtime.
4. **Workspace Boundary:**
   - All project source, specs, plans, and build artifacts reside under `C:\Emulatör\GTA6Repo-Launcher`.
   - Existing directories (`C:\Emulatör\game`, `C:\Emulatör\GimzzyLarpv3`, `C:\Emulatör\Gimzzy-Larp`, `C:\Emulatör\VIctoryLauncher*`) remain untouched.

---

## 4. Approaches Considered & Decision

### Approach 1: Tauri v2 (Rust Native Core + React/TypeScript WebView2 UI) + Rust `wintrust.dll` Mod Chain-Loader *(Selected)*
- **How it works:** A Cargo workspace with two crates:
  1. `crates/gta6repo-loader` (`cdylib` compiled to `wintrust.dll`): forwards all `C:\Windows\System32\wintrust.dll` exports and loads enabled native mods from isolated mod directories on process startup via `LoadLibraryExW(..., LOAD_WITH_ALTERED_SEARCH_PATH)`.
  2. `src-tauri` (`gta6repo-launcher.exe`): Tauri v2 Rust backend handling HTTP API calls, streaming downloads with SHA-256 verification, ZIP extraction, fork registry & process spawning, save/keybind/settings management, single-instance lock, and `gta6repo://` deep links, paired with a React + TypeScript + Tailwind custom-titlebar storefront UI inside Windows WebView2.
- **Trade-offs:** ~8–12 MB standalone binary with zero `.NET` dependency, low memory footprint while GTA VI runs, native Rust speed/safety for Win32 & DLL loading, and full modern storefront UI fidelity. Initial Cargo build takes ~1–2 minutes once.

### Approach 2: Electron + Node.js + External Rust Mod Loader DLL *(Rejected)*
- **Trade-offs:** Fast JS prototyping, but ships ~180 MB of Chromium/Node and consumes ~250–350 MB idle RAM behind an already memory-hungry Xbox Series emulator, while still requiring Rust to build the native mod loader DLL.

### Approach 3: Pure Native Rust GUI (`egui` / `iced`, No WebView) *(Rejected)*
- **Trade-offs:** Smallest binary (~5 MB), but rendering a rich online mod storefront (async cover galleries, formatted Markdown mod pages, VirusTotal badges, smooth transitions, interactive visual keyboard) requires significantly more boilerplate and lacks web-storefront visual polish.

**Decision:** User selected **Approach 1 (Tauri v2 + React/TS + Built-in Rust Mod Chain-Loader)**.

---

## 5. Detailed System Architecture

### 5.1 On-Disk Storage Layout (`%LOCALAPPDATA%\GTA6RepoLauncher` & `%APPDATA%\GTA6RepoLauncher`)

Keeping large binaries/caches in `LocalAppData` and small user configs/mod metadata in `Roaming` (`AppData`):

- **Config & Metadata (`%APPDATA%\GTA6RepoLauncher\`):**
  - `config.json` — `game_exe_path`, `selected_fork_id`, `shared_shader_cache_dir`, unified game/graphics settings, launcher preferences (minimize on launch, auto-check updates, custom remote `forks_manifest_url`).
  - `forks-state.json` — installed forks, versions, executable paths, custom linked local fork folders (e.g., auto-detected `C:\Emulatör\GimzzyLarpv3` if present on first run, or user-linked paths), and currently staged files per fork (`staged-files.json`).
  - `mods-state.json` — installed mods (`mod_id`, `slug`, `title`, `installed_version_id`, `installed_version`, `enabled`, `mod_kind`, `config_files`, `entry_dlls`).
  - `bindings.ini` — unified mouse & keyboard bindings file passed to forks.
  - `save-backups\<timestamp>-<label>\` — snapshot backups of save slots.
- **Heavy Binaries & Vault (`%LOCALAPPDATA%\GTA6RepoLauncher\`):**
  - `forks\<fork-id>\<version>\` — auto-downloaded and extracted emulator builds.
  - `mods\<slug>\<version>\` — isolated extracted files for each installed mod.
  - `downloads\` — temporary `.part` streaming download files verified by SHA-256 (when provided) before atomic extraction.
  - `logs\launcher.log` & `logs\runs\<timestamp>-<fork>.log` — per-session game output logs.

> **Builder Call — Portable Single-File Distribution & Update Scope:**
> - **Portable Single `.exe` Primary Artifact:** `crates/gta6repo-loader`'s compiled `wintrust.dll` (~150–250 KB) is embedded directly into `gta6repo-launcher.exe` at build time (`include_bytes!`), so `gta6repo-launcher.exe` runs as a **100% single-file portable executable** with zero external sidecar files required (Tauri's optional NSIS installer bundle can also be produced from the same build). A **"Clean Up Staging & Protocol"** action in Settings removes `.gta6repo-staged.json` entries and `HKCU\Software\Classes\gta6repo` if a user wants to uninstall cleanly.
> - **Update Checks (`auto-check updates`):** Checks (1) installed mod updates against `/api/v1/mods/:slug`, (2) fork release updates via `forks.json` + Codeberg Releases API, and (3) a lightweight optional `https://gta6repo.com/launcher/version.json` endpoint (`{ "latest_version": "1.0.0", "download_url": "..." }`, graceful silent no-op on `404`/offline) to display an update banner when a newer launcher version is published.

---

### 5.2 Multi-Fork Catalog, Auto-Downloader & Runner Engine

#### Fork Catalog Resolution (`ForkRegistry`)
The launcher merges three fork sources into one unified dropdown/selector:
1. **Remote Manifest (`forks.json`) + Verified Live Codeberg Releases API Fallback *(Builder Call)*:**
   - First checks `https://gta6repo.com/launcher/forks.json` (configurable in `config.json`; graceful fallback on `404`/timeout, and we generate a ready-to-host `forks.json` template in `dist/` so `GimzzyLarp v3.0.0+` or custom hosted mirrors on `gta6repo.com`/R2 can be published anytime without rebuilding the launcher).
   - Automatically merges/falls back to the verified live Codeberg Gitea Releases API (`https://codeberg.org/api/v1/repos/klkk/klk-launcher/releases?limit=50`), where all 5 major fork lines are confirmed live and downloadable on a clean PC today:
     - **`gimzzy-larp` (GimzzyLarp — Default Recommended for NVIDIA):** Auto-detects existing local `GimzzyLarpv3` (e.g., `C:\Emulatör\GimzzyLarpv3`) if present, supports 1-click `.zip` import (`GimzzyLarpV3.0.0.zip`), uses `forks.json` URL when hosted, and falls back on clean PCs to Codeberg tag `gimzzy-2.0.0` (`gimzzy-2.0.0.zip`, 163.8 MB full bundle with `bin\SDL3.dll`, `D3D12\`, `dlss\`, `fsr\`).
     - **`darner` (Darner — NVIDIA):** Auto-downloaded from Codeberg `trustno1-v*` releases (e.g., `trustno1-v2026.12.02.02/darner.exe`, 19.7 MB). Verified via PE import dump: `VictoryFamily` binaries (`darner.exe`, `victory.exe`) do **not** link `SDL3.dll` (they use raw Win32/HID) and include built-in CLI subcommands (`get-d3d12`, `get-dlss`, `get-fsr`, `get-mfg`) to fetch Microsoft D3D12Core (NuGet), NVIDIA DLSS, AMD FSR, and MFG-Unlocker on demand into `%LOCALAPPDATA%\victory\` (exposed in UI as automatic first-launch setup / 1-click Upscaler Runtime buttons).
     - **`mandy` (Mandy — NVIDIA):** Auto-downloaded from Codeberg `mandy-*` `.zip` releases (e.g., `mandy-2026.12.04.zip`, 7.7 MB).
     - **`larp` (Larp / CNF-Larp — NVIDIA):** Auto-downloaded from Codeberg `larp-*` `.zip` releases (e.g., `larp-2026.12.05.zip`, 127.1 MB full bundle).
     - **`revictory` (ReVIctory — AMD Radeon):** Auto-downloaded from Codeberg `revictory-*` `.zip` releases (e.g., `revictory-2026.12.01.zip`, 116.3 MB full bundle).
2. **Local Folder Link / `.zip` Import:**
   - Users can click **"Add Local Fork / Import .zip"** to point at any fork folder (`GimzzyLarpv3`, `Foxhound`, `Vesper`, custom Cargo build) or `.zip` archive; the launcher inspects the PE binary (`larp*.exe`, `victory*.exe`, `darner*.exe`, `mandy*.exe`, `vesper*.exe`, `revictory*.exe`) to detect whether it belongs to the **`LarpFamily`** or **`VictoryFamily`** (by scanning binary strings for `LARP_CACHE_DIR` vs. `VICTORY_HOME` / `DARNER_`).

#### Fork Adapter Profiles (`ForkFamily`)
- **`LarpFamily` (`GimzzyLarp`, `Larp`, `CNF-Larp`):**
  - Executable: `bin\larp.exe` (or root `<exe>`).
  - CLI: `run "<game_scarlett_master.exe>" --execute [--console series-s] [--stream-budget <MB>] -- [-skipToIIS]`
  - Env vars:
    - `LARP_CACHE_DIR` = configured shader cache folder
    - `LARP_DATA_DIR` = `%APPDATA%\GimzzyLarp\data` (unified save/settings location across Larp builds)
    - `LARP_FRAME_RATE` = `30` | `40` | `60`
    - `LARP_RESOLUTION` = e.g. `2560x1440`, `1920x1080`, `3440x1440`, `3840x2160`
    - `LARP_RAY_TRACING` = `reduced` | `off` (omitted when `full`)
    - `LARP_GRAPHICS` = `ultra` (omitted when `default`)
    - `LARP_PIPELINE_WAIT` = `0` when `shader_wait == skip`
    - `LARP_SUBRENDER_WORKERS` = `5..8` (auto-defaults to `5` on Intel Core Ultra CPUs)
    - `LARP_MNK_BINDINGS` = `%APPDATA%\GTA6RepoLauncher\bindings.ini` (when MnK enabled)
    - `LARP_DLSS_PATH`, `LARP_FSR_PATH`, `LARP_MFG_UNLOCKER_DLL` (pointing to fork's `bin\*` or `shared-runtime\*`)
- **`VictoryFamily` (`Darner`, `Mandy`, `ReVIctory`, `VIctory`, `Vesper`):**
  - Executable: `darner.exe` / `mandy.exe` / `victory.exe` / `revictory.exe`.
  - CLI: `run "<game_scarlett_master.exe>" --execute [--console series-s] -- [-skipToIIS]` (plus dedicated **"Preload Shaders"** action invoking `preload`).
  - Env vars & Settings sync:
    - Writes `%LOCALAPPDATA%\victory\victory-settings.txt` (and `darner-settings.txt` where applicable) + `%LOCALAPPDATA%\victory\bindings.ini` so the in-game `F1` menu and Launcher UI stay 100% synchronized (`VICTORY_MENU_CONSOLE`, `VICTORY_MENU_RES`, `VICTORY_MENU_DLSS`, `VICTORY_DLSS_PRESET`, `VICTORY_MENU_FPS`, `VICTORY_MENU_FRAMEGEN`, `VICTORY_MENU_FG_TYPE`, `VICTORY_MFG_UNLOCKER`, `VICTORY_FULLSCREEN`, `VICTORY_MNK`).
    - Sets `VICTORY_CACHE_DIR` / `LARP_CACHE_DIR` as supported by the binary.

---

### 5.3 Conflict-Free Universal Mod Loader (`crates/gta6repo-loader` + Built-in VISE C ABI 1.0 Host)

#### Verified Ecosystem Fact (Why Pure Renaming Without VISE Host Is Insufficient)
Inspection of real `gta6repo.com` mod binaries and archives (`True 1:1 Raw Mouse & KBM` `xinput1_4.dll`, `GTA 6 Türkçe Yama` `d3dcompiler_47.dll` + `turkce_yama/`, `Crystal Clear Visuals` `d3d12.dll`, and multi-variant `VCPDFR` `.zip`) confirmed two critical behaviors:
1. Standalone proxy DLLs check their own filename in `DllMain` (e.g., `ends_with("\\xinput1_4.dll")` or `ends_with("\\d3dcompiler_47.dll")`) so they do **not** self-start in `DllMain` if renamed to `.g6mod.dll` alone — **instead, they export the VISE Public C ABI 1.0 entry point `vise_plugin_init(host: *const ViseHostApiV1, info: *mut VisePluginInfoV1) -> i32`** (and `vise_plugin_shutdown`)!
2. Furthermore, all of them locate their own `.ini` and data directories (`true_kbm.ini`, `turkce_yama/turkce_yama.bin`, `visual_enhancer.ini`, `vcpdfr.ini`) relative to `GetModuleFileNameW(hModule)`!

Therefore, **`crates/gta6repo-loader` (`wintrust.dll`) implements a complete built-in VISE Public C ABI 1.0 Host Runtime (`ViseHostApiV1`, `abi_major = 1, abi_minor = 0`)** alongside standard `.asi` `DllMain` loading!

#### Smart Mod Classification Rules (On `.zip` Extraction into `mods\<slug>\<version>\`)

1. **Multi-Variant Archive Unwrapping *(Builder Call)*:**
   - Some archives (like `GTA6-VCPDFR-Police-Patrol-Mod-v1.0.0.zip`) contain separate variant subfolders (`Standalone (No Menyoo Required)/`, `VISE ASI Plugin/`, `Menyoo DX12 Plugin/`).
   - When multiple variant folders are detected, the classifier automatically selects the **`VISE` / `.asi` variant folder** as the active module root (preserving its sibling `.ini` / asset files in that folder), so zero files ever need to touch `<active_fork_bin>\`!
2. **VISE-Compatible Native Mods (`ModKind::VisePlugin` — Zero `bin\` Clutter, Zero Proxy Collisions):**
   - Any `.asi` or `.dll` (including proxy-named `xinput1_4.dll`, `d3d12.dll`, `d3dcompiler_47.dll`, `winmm.dll`, `version.dll`) whose PE export table exports **`vise_plugin_init`**.
   - If the file is named after a Windows system/proxy DLL (`xinput1_4.dll`, `d3d12.dll`, `d3dcompiler_47.dll`, `winmm.dll`, `version.dll`, `dinput8.dll`, `dxgi.dll`), the Launcher creates `<slug>.g6mod.dll` **in that exact same directory** (next to `true_kbm.ini`, `turkce_yama\`, etc.).
   - At game launch, `wintrust.dll` loads `<slug>.g6mod.dll` (or `<name>.asi`) via `LoadLibraryExW(full_path, 0, LOAD_WITH_ALTERED_SEARCH_PATH)`:
     - Aliasing prevents `DllMain`'s proxy-filename check from double-starting AND prevents Windows module-name collisions with `System32\xinput1_4.dll` or other mods!
     - `wintrust.dll` immediately invokes `vise_plugin_init(&VISE_HOST_API_V1, &mut plugin_info)`, providing `log`, `register_tick` (backed by a 60 Hz worker tick loop for plugins that register host ticks), and `unregister_tick`.
     - `GetModuleFileNameW(hModule)` inside the mod resolves directly to `mods\<slug>\<version>\...`, so every `.ini` and subfolder (`turkce_yama\turkce_yama.bin`, `pc_input_icons.gfx`) loads in place across **every fork** without copying!
3. **Standard `DllMain` ASI Plugins (`ModKind::AsiPlugin`):**
   - Archives containing `*.asi` (or `plugins\*.asi`) that do **not** export `vise_plugin_init`.
   - Loaded in place from `mods\<slug>\<version>\` by `wintrust.dll` via `LoadLibraryExW(..., LOAD_WITH_ALTERED_SEARCH_PATH)` (`DllMain(DLL_PROCESS_ATTACH)` runs automatically).
4. **Non-VISE Proxy / Menyoo DXGI / File-Overlay Mods (`ModKind::StagedOverlay` *(Builder Call)*):**
   - Archives containing non-VISE proxy DLLs (such as Menyoo `dxgi.dll` + `menyooStuff\`, or third-party `xinput1_4.dll` wrappers without `vise_plugin_init`), Menyoo-only plugins (`menyooStuff\plugins\*.dll` without a VISE/standalone export), `shader-replace\*.dxil`, or unrecognized root overlay files.
   - Staged into `<active_fork_bin>\` before launch and tracked with SHA-256 hashes in `<active_fork_bin>\.gta6repo-staged.json`.
   - **Collision Guard:** If two enabled `StagedOverlay` mods attempt to stage the same relative target path (e.g., two different non-VISE `dxgi.dll` files), the Launcher detects the conflict before launch, alerts the user with both mod names, and lets them disable one cleanly. Disabling a `StagedOverlay` mod removes strictly its tracked files from `<active_fork_bin>\`.

#### How `gta6repo-loader` (`wintrust.dll`) Executes at Runtime
1. Right before spawning the fork executable (`larp.exe`, `darner.exe`, `victory.exe`, etc.), the Launcher:
   - Extracts its embedded `wintrust.dll` into `<active_fork_bin>\wintrust.dll` (tracked in `.gta6repo-staged.json`).
   - Reconciles `.gta6repo-staged.json` for any enabled `StagedOverlay` mods (removing stale files from disabled mods).
   - Writes `%APPDATA%\GTA6RepoLauncher\active-launch-mods.json` listing all enabled `VisePlugin` and `AsiPlugin` entries (`slug`, `dll_path`, `call_vise_init: bool`), and sets `GTA6REPO_ACTIVE_MODS=<path>` + `GTA6REPO_LOADER_LOG=<log_path>` in the child process environment.
2. When `larp.exe` / `victory.exe` starts, Windows loads `<active_fork_bin>\wintrust.dll`:
   - Resolves the genuine `C:\Windows\System32\wintrust.dll` via `GetSystemDirectoryW` + `LoadLibraryW` so `WinVerifyTrust` and all standard `wintrust.dll` exports forward transparently with 100% ABI compatibility.
   - `DllMain(DLL_PROCESS_ATTACH)` calls `DisableThreadLibraryCalls` and spawns the loader/VISE-host worker thread (avoiding Windows loader-lock deadlocks).
   - Loads each enabled plugin via `LoadLibraryExW(dll_path, 0, LOAD_WITH_ALTERED_SEARCH_PATH)`, invokes `vise_plugin_init` when `call_vise_init == true`, runs the 60 Hz `register_tick` loop for any registered VISE callbacks, and logs per-mod status (`LOADED [VISE v1.0]` / `LOADED [ASI]` / `ERROR <code/msg>`) to `gta6repo-loader.log` for live display in the Launcher UI.

---

### 5.4 `gta6repo://` Protocol & Single-Instance Flow

1. On startup, the Launcher registers `HKCU\Software\Classes\gta6repo` pointing to `"<current_exe_path>" "%1"`.
2. Uses `tauri-plugin-single-instance` + `tauri-plugin-deep-link`:
   - If the user clicks `<a href="gta6repo://install/true-11-raw-mouse-pc-keyboard-controls-standalone">Install with Launcher</a>` on `gta6repo.com`:
     - If Launcher is already open: existing window comes to foreground, navigates to that mod's drawer/modal, and begins downloading/installing (or shows a 1-click confirm toast if VirusTotal status is anything other than `CLEAN`).
     - If Launcher is closed: Windows launches `gta6repo-launcher.exe "gta6repo://install/<slug>"`, boots straight to the mod, and installs it.

---

### 5.5 User Interface Screens & Visual Design

Frameless custom-titlebar dark glass aesthetic aligned with `gta6repo.com` (Vice City Sunset Magenta/Cyan accents on deep slate `#0B0E14`, crisp typography, bilingual **TR / EN** language switcher matching `gta6repo.com`'s language toggle):

1. **Home / Play Dashboard:**
   - Hero status card showing selected Game Dump status, **Fork Selector Dropdown** (`GimzzyLarp v3.0.0`, `Darner`, `Mandy`, `Larp`, `ReVIctory`, `+ Import Fork`) with inline **Download / Ready** badge, quick Console (`Series X` / `Series S`) + Resolution + FPS pills, active mod count badge (`3 Mods Active`), and primary **PLAY GTA VI** (or **DOWNLOAD FORK & PLAY** / **STOP GAME**) CTA button.
   - Live status bar when downloading a fork/mod or running the game (`Starting` -> `Compiling Pipelines` -> `Running` + elapsed time + quick button to open Live Log).
2. **Mod Hub (`gta6repo.com` Storefront):**
   - Search bar (`Ctrl+K`), 8 category chips from `/api/v1/categories`, sort selector (`Latest`, `Most Downloaded`, `Top Rated`), mod grid cards with `thumbnail_url`, author + verified badge, download/like counts, `VT CLEAN 0/67` shield, and instant **Install** / **Installed** / **Update** button.
   - Slide-over Mod Detail Drawer rendering `description_markdown`, version history, SHA-256 hash, VirusTotal permalink, and external link to `gta6repo.com/mods/<slug>`.
3. **Installed Mods (My Mods Manager):**
   - Toggle switches (Enable / Disable per mod), load-order arrows, `Edit Config (.ini)` quick button (opens detected `.ini` in built-in editor or default editor), update-all button, and manual **"Install Mod from .zip"** button (for testing local unpublished mods like `GTA6-VCPDFR-Police-Patrol-Mod-v1.0.0.zip`!).
4. **Emulator & Graphics Settings:**
   - Clean grouped controls (Display & Upscaling, Ray Tracing & Quality, Performance & Streaming Budget, Shader Cache folder picker, GPU / NVIDIA Fix assistant, Fork Manager table showing installed forks & disk usage).
5. **Saves & Keybindings:**
   - **Saves tab:** Lists detected saves across `GimzzyLarp` and `VIctory/Darner`, 1-click **Backup Now**, **Restore**, **Sync Save to Active Fork**, **Export / Import `.zip`**.
   - **Keys tab:** Interactive keybinding table for `bindings.ini` with key-capture click and **"Reset to GTA V PC Defaults"**.
6. **Logs & Diagnostics:**
   - Live streaming game output (`play.log`) + `gta6repo-loader.log` mod injection status + one-click **"Copy Log"** and automatic troubleshooting hints for known exit codes (`0x887A0004`, missing `game_scarlett_master.exe`, etc.).

---

## 6. What Is Left to the Builder

The following implementation details are delegated to the engineering plan & builder:
- Exact crate versions within the Tauri v2 ecosystem (`tauri = "2"`, `reqwest`, `tokio`, `sha2`, `zip`, `serde`, `winreg` / Windows API bindings).
- React component decomposition, Tailwind theme tokens, and Markdown renderer choice (`react-markdown` + `rehype-sanitize` to prevent XSS from untrusted Markdown descriptions).
- Exact export-forwarding table generation in `crates/gta6repo-loader/build.rs` (inspecting `C:\Windows\System32\wintrust.dll` exports at build time or runtime `GetProcAddress` thunks so every `wintrust.dll` export forwards cleanly on both Win10 and Win11).
- Specific HTTP retry/timeout values and local JSON cache TTL for offline startup (caching the last fetched `/api/v1/mods` catalog on disk so the Launcher still opens cleanly if the user is offline).
