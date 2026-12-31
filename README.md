# GTA6Repo Launcher

Portable single-file Windows desktop launcher (`.exe`, no installer) for running emulator forks and managing verified mods from [gta6repo.com](https://gta6repo.com/launcher).

---

## Features

- **2-Step Emulator & Build Picker:** Groups emulator builds by category (e.g. `GimzzyLarp`, `Darner`, `Mandy`, `Larp (CNF)`, `ReVIctory`, `Vesper`) and lets you switch versions cleanly.
- **Auto GPU Detection & Vendor Filter:** Detects your discrete NVIDIA GeForce / AMD Radeon GPU automatically and filters compatible builds (`NVIDIA` / `AMD` / `All`).
- **Universal Mod Chain-Loader (`winmm.dll`):** Embedded Rust chain-loader loads `.asi` and VISE v1.0 plugins across forks without overwriting original fork DLLs or causing proxy collisions.
- **1-Click Web Install & Mod Packs (`gta6repo://`):** Click *"1-Click Install via Launcher"* on any mod or collection pack on [gta6repo.com](https://gta6repo.com) to verify VirusTotal & SHA-256 integrity, auto-install required dependencies, and stage entire mod packs automatically.
- **Multi-Profiles, Share Codes & Conflict Shield:** Save multiple named mod profiles, share/import `g6rpack:...` pack codes, detect overlapping files or incompatible mods before launch, toggle **Modded / Vanilla**, and edit `.ini` configs in-app.
- **Fork Lifecycle Management:** Download, update, link a local emulator folder, import a fork `.zip`, or safely delete/unlink installed forks.
- **Playtime Tracker & Auto-Backup on Exit:** Tracks total and per-fork playtime with a live session clock, and automatically snapshots your save slots whenever the game closes (keeping a rolling history of the last 5 auto-backups).
- **GTA6Repo Account, Notifications Bell & Bug Reporter (`gta6repo://auth`):** Link your [gta6repo.com](https://gta6repo.com/launcher/connect) account in one click to sync Liked & Watched mods, view live unread notifications (`🔔`) in the titlebar, rate mods (1–5 stars), and submit pre-filled crash/bug reports straight to mod authors.
- **Full Setup & PC Migration Backup (`.ZIP`):** Export or restore all Launcher settings, named mod profiles, `bindings.ini` keybindings, playtime, custom mod `.ini` files, and all fork save slots in a single `.ZIP`—with 1-click auto-reinstall of missing mods on a new PC.
- **Smart Crash Doctor, Pre-Flight Doctor & Shader Cleaner:** Runs a 5-point pre-flight check (VC++ x64, PE64 game executable, D3D12/DLSS/FSR runtime DLLs, High-Performance GPU binding, free disk space) with 1-click fixes, pinpoints culprit `.asi`/VISE plugins after crashes, and clears per-fork shader caches safely.
- **In-Game `F12` Screenshot Gallery & Explorer Shortcuts:** Captures lossless `.png` screenshots when pressing `F12` in-game, previews them in a built-in Lightbox Gallery with 1-click Copy Image to Clipboard, and opens game/fork/mod/save/cache/log folders directly in Windows Explorer.
- **AmericasM Server List:** Lists the public servers of [AmericasM](https://americasm.tech), a separate multiplayer program, with search and player counts; Join opens the server in AmericasM if it is installed.
- **Discord Rich Presence:** Broadcasts live GTA VI play status, active emulator fork, mod count, elapsed session timer, and clickable [gta6repo.com](https://gta6repo.com/launcher) download buttons on Discord via native Windows IPC (toggleable in Settings).
- **In-App Self-Updater & Themes:** Automatically notifies and updates in-place, with **TR / EN** languages and **Light / Dark** themes.

---

## Download & Quick Start

1. Download the latest portable `GTA6Repo-Launcher.exe` from **[Releases](../../releases/latest)** or **[gta6repo.com/launcher](https://gta6repo.com/launcher)**.
2. Run `GTA6Repo-Launcher.exe` (no installation wizard needed; the `gta6repo://` protocol is registered automatically).
3. Select your game executable (`game_scarlett_master.exe`), pick your GPU-matched emulator fork, and launch.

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
- **Discord Community:** https://discord.gg/4QGAsj7Nj9

## License
Licensed under **GPL-3.0-or-later**.
