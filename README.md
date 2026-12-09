# GTA6Repo Launcher

Portable single-file Windows desktop launcher (`.exe`, no installer) for running **GTA VI** across PC emulator forks and managing verified mods from [gta6repo.com](https://gta6repo.com/launcher).

---

## Features

- **2-Step Emulator & Build Picker:** Groups emulator builds by category (e.g. `GimzzyLarp`, `Darner`, `Mandy`, `Larp (CNF)`, `ReVIctory`, `Vesper`) and lets you switch versions cleanly.
- **Auto GPU Detection & Vendor Filter:** Detects your discrete NVIDIA GeForce / AMD Radeon GPU automatically and filters compatible builds (`NVIDIA` / `AMD` / `All`).
- **Universal Mod Chain-Loader (`winmm.dll`):** Embedded Rust chain-loader loads `.asi` and VISE v1.0 plugins across forks without overwriting original fork DLLs or causing proxy collisions.
- **1-Click Web Install (`gta6repo://`):** Click *"1-Click Install via Launcher"* on any mod page on [gta6repo.com](https://gta6repo.com) to download, verify VirusTotal & SHA-256 integrity, and stage mods automatically.
- **Conflict Detection & Mod Profiles:** Detects overlapping overlay files before launch, supports per-mod enable/disable, load-order sorting, a quick **Modded / Vanilla** toggle, and an integrated `.ini` config editor.
- **Fork Lifecycle Management:** Download, update, link a local emulator folder, import a fork `.zip`, or safely delete/unlink installed forks.
- **Saves, Keybindings & Diagnostics:** Cross-fork save backup & sync, visual `bindings.ini` keybinding editor, live game/loader logs, and a 1-click GPU preference fix for `0x887A0004` crashes.
- **In-App Self-Updater & Themes:** Automatically notifies and updates in-place, with **TR / EN** languages and **Light (Vice Pastel) / Dark (Vice Night)** themes.

---

## Download & Quick Start

1. Download the latest portable `GTA6Repo-Launcher.exe` from **[Releases](../../releases/latest)** or **[gta6repo.com/launcher](https://gta6repo.com/launcher)**.
2. Run `GTA6Repo-Launcher.exe` (no installation wizard needed; `gta6repo://` protocol is registered automatically).
3. Select your `game_scarlett_master.exe` path, pick your GPU-matched emulator fork, and launch.

---

## Build from Source

### Prerequisites
- Windows 10 / 11 (64-bit)
- **Visual Studio C++ Build Tools** (MSVC + Windows SDK)
- **Rust** (`stable-x86_64-pc-windows-msvc`)
- **Node.js** 18+

### Steps
```powershell
npm install
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```
Output executable: `dist\GTA6Repo-Launcher.exe`

---

## Community & Links
- **Website & Mod Hub:** https://gta6repo.com
- **Official Launcher Page:** https://gta6repo.com/launcher
- **Fluxer Community:** https://fluxer.gg/gujfbbHs

## License
Licensed under **GPL-3.0-or-later**.

