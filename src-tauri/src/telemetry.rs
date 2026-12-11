//! Anonymous live-usage heartbeat.
//! Sends only a random install ID, the launcher version and whether a game is running.
//! Can be disabled from Settings (`telemetry_enabled`).

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::commands::AppState;
use crate::forks::GameRunPhase;
use crate::paths::AppPaths;

const HEARTBEAT_URL: &str = "https://gta6repo.com/api/launcher/heartbeat";
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(60);

pub fn is_valid_install_id(s: &str) -> bool {
    (32..=64).contains(&s.len()) && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn generate_install_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut sha = Sha256::new();
    for salt in 0u8..4 {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(nanos);
        h.write_u32(std::process::id());
        h.write_u8(salt);
        sha.update(h.finish().to_le_bytes());
    }
    sha.update(nanos.to_le_bytes());
    sha.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

pub fn load_or_create_install_id(paths: &AppPaths) -> String {
    let file = paths.roaming_dir.join("install_id");
    if let Ok(raw) = std::fs::read_to_string(&file) {
        let id = raw.trim().to_ascii_lowercase();
        if is_valid_install_id(&id) {
            return id;
        }
    }
    let id = generate_install_id();
    let _ = std::fs::write(&file, &id);
    id
}

pub fn spawn_heartbeat_loop(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let install_id = load_or_create_install_id(&state.paths);
        let client = match reqwest::Client::builder()
            .user_agent(concat!("GTA6RepoLauncher/", env!("CARGO_PKG_VERSION"), " (Windows x64)"))
            .timeout(Duration::from_secs(10))
            .build()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        let version = env!("CARGO_PKG_VERSION");
        let mut was_enabled = false;
        loop {
            let enabled = state
                .config
                .lock()
                .map(|c| c.telemetry_enabled)
                .unwrap_or(false);
            if enabled {
                let playing = state
                    .game_status
                    .lock()
                    .map(|g| {
                        matches!(
                            g.phase,
                            GameRunPhase::Starting
                                | GameRunPhase::CompilingPipelines
                                | GameRunPhase::Running
                        )
                    })
                    .unwrap_or(false);
                let body = serde_json::json!({
                    "install_id": install_id,
                    "version": version,
                    "playing": playing,
                });
                let _ = client.post(HEARTBEAT_URL).json(&body).send().await;
            } else if was_enabled {
                let body = serde_json::json!({
                    "install_id": install_id,
                    "version": version,
                    "offline": true,
                });
                let _ = client.post(HEARTBEAT_URL).json(&body).send().await;
            }
            was_enabled = enabled;
            tokio::time::sleep(HEARTBEAT_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_install_id_is_valid_and_unique() {
        let a = generate_install_id();
        let b = generate_install_id();
        assert_eq!(a.len(), 32);
        assert!(is_valid_install_id(&a));
        assert_ne!(a, b);
        assert!(!is_valid_install_id("not-hex"));
    }
}

