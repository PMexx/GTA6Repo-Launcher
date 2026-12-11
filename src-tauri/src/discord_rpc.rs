use std::io::{Read, Write};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::commands::AppState;
use crate::forks::{GameRunPhase, load_installed_forks};
use crate::mods::load_installed_mods;

pub const DISCORD_CLIENT_ID: &str = "1580567368931741840";

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;
pub const OP_PING: u32 = 3;
pub const OP_PONG: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub details: String,
    pub state_line: String,
    pub start_unix: u64,
    pub large_text: String,
    pub btn_launcher_label: String,
    pub btn_mods_label: String,
}

pub struct DiscordWakeSignal {
    mu: Mutex<u64>,
    cv: Condvar,
}

impl Default for DiscordWakeSignal {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordWakeSignal {
    pub fn new() -> Self {
        Self {
            mu: Mutex::new(0),
            cv: Condvar::new(),
        }
    }

    pub fn notify(&self) {
        if let Ok(mut seq) = self.mu.lock() {
            *seq = seq.wrapping_add(1);
            self.cv.notify_all();
        }
    }

    pub fn wait_timeout(&self, last_seen: u64, timeout: Duration) -> u64 {
        let Ok(guard) = self.mu.lock() else {
            std::thread::sleep(timeout);
            return last_seen;
        };
        if *guard != last_seen {
            return *guard;
        }
        match self.cv.wait_timeout(guard, timeout) {
            Ok((g, _)) => *g,
            Err(poisoned) => *poisoned.into_inner().0,
        }
    }
}

pub fn encode_ipc_frame(opcode: u32, payload_json: &str) -> Vec<u8> {
    let bytes = payload_json.as_bytes();
    let mut out = Vec::with_capacity(8 + bytes.len());
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out
}

pub fn read_ipc_frame<R: Read>(reader: &mut R) -> Result<(u32, String), String> {
    let mut hdr = [0u8; 8];
    reader
        .read_exact(&mut hdr)
        .map_err(|e| format!("Discord IPC header read failed: {e}"))?;
    let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if len > 256 * 1024 {
        return Err(format!("Discord IPC frame too large: {len} bytes"));
    }
    let mut body = vec![0u8; len];
    if len > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|e| format!("Discord IPC body read failed: {e}"))?;
    }
    let text = String::from_utf8_lossy(&body).into_owned();
    Ok((op, text))
}

pub fn build_set_activity_json(
    pid: u32,
    snap: Option<&PresenceSnapshot>,
    nonce: u64,
) -> String {
    let activity_val = match snap {
        None => serde_json::Value::Null,
        Some(s) => serde_json::json!({
            "details": s.details,
            "state": s.state_line,
            "timestamps": {
                "start": s.start_unix
            },
            "assets": {
                "large_image": "https://gta6repo.com/brand-logo.png",
                "large_text": s.large_text
            },
            "buttons": [
                {
                    "label": s.btn_launcher_label,
                    "url": "https://gta6repo.com/launcher"
                },
                {
                    "label": s.btn_mods_label,
                    "url": "https://gta6repo.com"
                }
            ]
        }),
    };

    serde_json::json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": activity_val
        },
        "nonce": format!("g6r-{nonce}")
    })
    .to_string()
}

pub fn format_fork_display_name(fork_id: &str, installed_name: Option<&str>) -> String {
    if let Some(n) = installed_name.map(str::trim).filter(|s| !s.is_empty()) {
        return n.to_string();
    }
    match fork_id {
        "gimzzy-larp" => "GimzzyLarp".to_string(),
        "darner" => "Darner".to_string(),
        "mandy" => "Mandy".to_string(),
        "larp" => "Larp (CNF)".to_string(),
        "revictory" => "ReVIctory (AMD)".to_string(),
        other if !other.trim().is_empty() => other.to_string(),
        _ => "GTA VI Emulator".to_string(),
    }
}

pub fn compute_presence_snapshot(
    lang: &str,
    phase: &GameRunPhase,
    fork_label: &str,
    enabled_mods: usize,
    launcher_started_unix: u64,
    session_started_unix: Option<u64>,
) -> PresenceSnapshot {
    let is_tr = lang != "en";
    let is_active = matches!(
        phase,
        GameRunPhase::Starting | GameRunPhase::CompilingPipelines | GameRunPhase::Running
    );

    let details = match (is_tr, phase) {
        (true, GameRunPhase::CompilingPipelines) => {
            "Grand Theft Auto VI — Shader Derleniyor".to_string()
        }
        (false, GameRunPhase::CompilingPipelines) => {
            "Grand Theft Auto VI — Compiling Shaders".to_string()
        }
        (true, GameRunPhase::Starting | GameRunPhase::Running) => {
            "Grand Theft Auto VI Oynuyor".to_string()
        }
        (false, GameRunPhase::Starting | GameRunPhase::Running) => {
            "Playing Grand Theft Auto VI".to_string()
        }
        (true, _) => "Doğrulanmış GTA VI Modlarını Yönetiyor".to_string(),
        (false, _) => "Managing Verified GTA VI Mods".to_string(),
    };

    let state_line = if is_active {
        if enabled_mods == 0 {
            if is_tr {
                format!("{fork_label} • Temiz (Vanilla)")
            } else {
                format!("{fork_label} • Vanilla Profile")
            }
        } else if is_tr {
            format!("{fork_label} • {enabled_mods} Aktif Mod")
        } else {
            format!("{fork_label} • {enabled_mods} Active Mods")
        }
    } else if is_tr {
        format!("{fork_label} • {enabled_mods} Mod Hazır")
    } else {
        format!("{fork_label} • {enabled_mods} Mods Ready")
    };

    let start_unix = if is_active {
        session_started_unix.unwrap_or(launcher_started_unix)
    } else {
        launcher_started_unix
    };

    PresenceSnapshot {
        details,
        state_line,
        start_unix,
        large_text: if is_tr {
            "GTA6Repo Launcher — Tek Tık GTA VI Mod & Emülatör Yöneticisi".to_string()
        } else {
            "GTA6Repo Launcher — 1-Click GTA VI Mod & Emulator Hub".to_string()
        },
        btn_launcher_label: if is_tr {
            "Launcher'ı İndir".to_string()
        } else {
            "Download Launcher".to_string()
        },
        btn_mods_label: if is_tr {
            "GTA VI Modlarını Keşfet".to_string()
        } else {
            "Browse GTA VI Mods".to_string()
        },
    }
}

struct DiscordPipeConn {
    pipe: std::fs::File,
}

impl DiscordPipeConn {
    #[cfg(windows)]
    fn try_connect(client_id: &str) -> Option<Self> {
        for i in 0..10 {
            let pipe_path = format!(r"\\.\pipe\discord-ipc-{i}");
            let Ok(mut file) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&pipe_path)
            else {
                continue;
            };
            let hs = serde_json::json!({
                "v": 1,
                "client_id": client_id
            })
            .to_string();
            if file.write_all(&encode_ipc_frame(OP_HANDSHAKE, &hs)).is_err() {
                continue;
            }
            let _ = file.flush();
            match read_ipc_frame(&mut file) {
                Ok((OP_FRAME, body)) if body.contains("READY") && !body.contains("\"ERROR\"") => {
                    return Some(Self { pipe: file });
                }
                _ => continue,
            }
        }
        None
    }

    #[cfg(not(windows))]
    fn try_connect(_client_id: &str) -> Option<Self> {
        None
    }

    fn send_activity(
        &mut self,
        pid: u32,
        snap: Option<&PresenceSnapshot>,
        nonce: u64,
    ) -> Result<(), String> {
        let payload = build_set_activity_json(pid, snap, nonce);
        self.pipe
            .write_all(&encode_ipc_frame(OP_FRAME, &payload))
            .map_err(|e| format!("Write error: {e}"))?;
        let _ = self.pipe.flush();

        // Drain acknowledgment / handle PING so buffer stays clean
        let (op, body) = read_ipc_frame(&mut self.pipe)?;
        if op == OP_CLOSE {
            return Err("Discord closed IPC pipe".to_string());
        }
        if op == OP_PING {
            let _ = self.pipe.write_all(&encode_ipc_frame(OP_PONG, &body));
            let _ = self.pipe.flush();
        }
        Ok(())
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn spawn_discord_rpc_worker(state: Arc<AppState>) {
    std::thread::spawn(move || {
        let launcher_started_unix = unix_now();
        let launcher_pid = std::process::id();
        let mut conn: Option<DiscordPipeConn> = None;
        let mut last_sent: Option<PresenceSnapshot> = None;
        let mut nonce_seq: u64 = 1;
        let mut seen_signal: u64 = 0;

        loop {
            let cfg_opt = state.config.lock().ok().map(|c| c.clone());
            let rpc_enabled = cfg_opt
                .as_ref()
                .map(|c| c.discord_rpc_enabled)
                .unwrap_or(true);

            if !rpc_enabled {
                if let Some(mut c) = conn.take() {
                    let _ = c.send_activity(launcher_pid, None, nonce_seq);
                    nonce_seq = nonce_seq.wrapping_add(1);
                }
                last_sent = None;
                state.discord_connected.store(false, Ordering::SeqCst);
                seen_signal = state
                    .discord_wake
                    .wait_timeout(seen_signal, Duration::from_secs(20));
                continue;
            }

            if conn.is_none() {
                conn = DiscordPipeConn::try_connect(DISCORD_CLIENT_ID);
                last_sent = None;
                state
                    .discord_connected
                    .store(conn.is_some(), Ordering::SeqCst);
            }

            if let (Some(cfg), Some(active_conn)) = (cfg_opt.as_ref(), conn.as_mut()) {
                let gs = state
                    .game_status
                    .lock()
                    .ok()
                    .map(|g| g.clone());
                let phase = gs
                    .as_ref()
                    .map(|g| g.phase.clone())
                    .unwrap_or(GameRunPhase::Idle);
                let active_fork_id = gs
                    .as_ref()
                    .filter(|g| {
                        matches!(
                            g.phase,
                            GameRunPhase::Starting
                                | GameRunPhase::CompilingPipelines
                                | GameRunPhase::Running
                        ) && !g.fork_id.is_empty()
                    })
                    .map(|g| g.fork_id.clone())
                    .unwrap_or_else(|| cfg.selected_fork_id.clone());

                let forks = load_installed_forks(&state.paths);
                let installed_fork_name = forks
                    .iter()
                    .find(|f| f.id == active_fork_id)
                    .map(|f| f.name.as_str());
                let fork_label = format_fork_display_name(&active_fork_id, installed_fork_name);

                let enabled_mods = load_installed_mods(&state.paths)
                    .iter()
                    .filter(|m| m.enabled)
                    .count();
                let sess_start = state
                    .session_started_unix
                    .lock()
                    .ok()
                    .and_then(|s| *s);
                let target_pid = state
                    .game_pid
                    .lock()
                    .ok()
                    .and_then(|p| *p)
                    .unwrap_or(launcher_pid);

                let snap = compute_presence_snapshot(
                    &cfg.language,
                    &phase,
                    &fork_label,
                    enabled_mods,
                    launcher_started_unix,
                    sess_start,
                );

                if last_sent.as_ref() != Some(&snap) {
                    if active_conn
                        .send_activity(target_pid, Some(&snap), nonce_seq)
                        .is_ok()
                    {
                        nonce_seq = nonce_seq.wrapping_add(1);
                        last_sent = Some(snap);
                        state.discord_connected.store(true, Ordering::SeqCst);
                    } else {
                        conn = None;
                        last_sent = None;
                        state.discord_connected.store(false, Ordering::SeqCst);
                    }
                }
            }

            let wait_dur = if conn.is_some() {
                Duration::from_secs(15)
            } else {
                Duration::from_secs(12)
            };
            seen_signal = state.discord_wake.wait_timeout(seen_signal, wait_dur);
            // Small coalesce window so rapid mod toggles send one clean Discord update
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn discord_ipc_framing_and_presence_payloads_match_protocol_spec() {
        let json_in = r#"{"v":1,"client_id":"1580567368931741840"}"#;
        let encoded = encode_ipc_frame(OP_HANDSHAKE, json_in);
        assert_eq!(&encoded[0..4], &0u32.to_le_bytes());
        assert_eq!(&encoded[4..8], &(json_in.len() as u32).to_le_bytes());

        let mut cursor = Cursor::new(encoded);
        let (op, decoded) = read_ipc_frame(&mut cursor).expect("decode ipc frame");
        assert_eq!(op, OP_HANDSHAKE);
        assert_eq!(decoded, json_in);

        let snap_tr = compute_presence_snapshot(
            "tr",
            &GameRunPhase::Running,
            "GimzzyLarp",
            6,
            1000,
            Some(2000),
        );
        assert_eq!(snap_tr.details, "Grand Theft Auto VI Oynuyor");
        assert_eq!(snap_tr.state_line, "GimzzyLarp • 6 Aktif Mod");
        assert_eq!(snap_tr.start_unix, 2000);

        let payload = build_set_activity_json(4242, Some(&snap_tr), 7);
        assert!(payload.contains("\"cmd\":\"SET_ACTIVITY\""));
        assert!(payload.contains("https://gta6repo.com/launcher"));
        assert!(payload.contains("https://gta6repo.com/brand-logo.png"));
        assert!(payload.contains("\"pid\":4242"));

        let clear_payload = build_set_activity_json(4242, None, 8);
        assert!(clear_payload.contains("\"activity\":null"));
    }
}

