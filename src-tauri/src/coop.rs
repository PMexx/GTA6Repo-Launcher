use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::commands::{download_fork, install_repo_mod, save_launcher_config, AppState};
use crate::forks::{auto_detect_local_forks, load_installed_forks};
use crate::mods::{load_installed_mods, set_mod_enabled};
use crate::paths::{AppPaths, LauncherConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopModItem {
    pub slug: String,
    pub title: String,
    pub version: String,
    pub version_id: Option<u64>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopLocalManifest {
    pub fork_id: String,
    pub fork_version: String,
    pub mods: Vec<CoopModItem>,
    pub has_menyoo: bool,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopRelayInfo {
    pub host: String,
    pub port: u16,
    pub stun_port: u16,
    pub upstream_running: Option<bool>,
    pub gate_running: Option<bool>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopLobby {
    pub id: u64,
    pub room_code: String,
    pub title: String,
    pub host_user_id: u64,
    pub host_username: String,
    pub fork_id: String,
    pub fork_version: String,
    pub mods_manifest: Vec<CoopModItem>,
    pub mods_fingerprint: String,
    pub max_players: u8,
    pub current_players: u8,
    pub is_public: bool,
    #[serde(default = "default_true")]
    pub require_fork_match: bool,
    #[serde(default)]
    pub in_game_code: String,
    pub status: String,
    pub relay: CoopRelayInfo,
    pub last_heartbeat_at: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopVersionMismatch {
    pub slug: String,
    pub title: String,
    pub required_version: String,
    pub required_version_id: Option<u64>,
    pub required_sha256: Option<String>,
    pub current_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopForkMismatch {
    pub required_fork_id: String,
    pub required_fork_version: String,
    pub current_fork_id: String,
    pub current_fork_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopEnvDiff {
    pub compatible: bool,
    pub fork_mismatch: Option<CoopForkMismatch>,
    pub missing_mods: Vec<CoopModItem>,
    pub version_mismatches: Vec<CoopVersionMismatch>,
    pub extra_mods: Vec<CoopModItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopStatusResponse {
    pub ok: bool,
    pub relay: CoopRelayInfo,
    pub open_lobbies_count: u32,
    pub required_coop_mod_slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopLobbiesResponse {
    pub ok: bool,
    pub relay: CoopRelayInfo,
    pub lobbies: Vec<CoopLobby>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopJoinResult {
    pub ok: bool,
    pub code: Option<String>,
    pub error: Option<String>,
    pub lobby: Option<CoopLobby>,
    pub relay: Option<CoopRelayInfo>,
    pub diff: Option<CoopEnvDiff>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoopPingResult {
    pub ok: bool,
    pub rtt_ms: Option<u64>,
    pub error: Option<String>,
}

pub fn build_local_coop_manifest(paths: &AppPaths, cfg: &LauncherConfig) -> CoopLocalManifest {
    let forks = auto_detect_local_forks(paths);
    let fork_version = forks
        .into_iter()
        .find(|f| f.id == cfg.selected_fork_id)
        .map(|f| f.version)
        .unwrap_or_default();

    let installed = load_installed_mods(paths);
    let mut mods: Vec<CoopModItem> = installed
        .into_iter()
        .filter(|m| m.enabled)
        .map(|m| CoopModItem {
            slug: m.slug.trim().to_ascii_lowercase(),
            title: m.title,
            version: m.version.trim().to_string(),
            version_id: m.version_id,
            sha256: m.sha256.map(|s| s.trim().to_ascii_lowercase()),
        })
        .collect();
    mods.sort_by(|a, b| a.slug.cmp(&b.slug));

    let has_menyoo = mods.iter().any(|m| m.slug.contains("menyoo"));

    let fp_payload = serde_json::json!({
        "fork_id": cfg.selected_fork_id.trim().to_ascii_lowercase(),
        "fork_version": fork_version.trim(),
        "mods": mods.iter().map(|m| serde_json::json!({
            "slug": m.slug,
            "version": m.version,
            "sha256": m.sha256,
        })).collect::<Vec<_>>()
    });
    let mut hasher = Sha256::new();
    hasher.update(fp_payload.to_string().as_bytes());
    let fingerprint = format!("{:x}", hasher.finalize());

    CoopLocalManifest {
        fork_id: cfg.selected_fork_id.clone(),
        fork_version,
        mods,
        has_menyoo,
        fingerprint,
    }
}

fn upsert_ini_coop_keys(content: &str, updates: &[(&str, &str)]) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_coop = false;
    let mut seen_coop = false;
    let mut written_keys: HashSet<String> = HashSet::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_coop {
                for (k, v) in updates {
                    if !written_keys.contains(&k.to_ascii_lowercase()) {
                        out_lines.push(format!("{k} = {v}"));
                        written_keys.insert(k.to_ascii_lowercase());
                    }
                }
            }
            in_coop = trimmed.eq_ignore_ascii_case("[coop]");
            if in_coop {
                seen_coop = true;
            }
            out_lines.push(line.to_string());
            continue;
        }
        if in_coop {
            if let Some(eq_idx) = trimmed.find('=') {
                let key = trimmed[..eq_idx].trim().to_ascii_lowercase();
                if let Some((k, v)) = updates.iter().find(|(uk, _)| uk.eq_ignore_ascii_case(&key)) {
                    out_lines.push(format!("{k} = {v}"));
                    written_keys.insert(key);
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }

    if in_coop {
        for (k, v) in updates {
            if !written_keys.contains(&k.to_ascii_lowercase()) {
                out_lines.push(format!("{k} = {v}"));
                written_keys.insert(k.to_ascii_lowercase());
            }
        }
    } else if !seen_coop {
        if !out_lines.is_empty() && !out_lines.last().map(|l| l.is_empty()).unwrap_or(true) {
            out_lines.push(String::new());
        }
        out_lines.push("[coop]".to_string());
        for (k, v) in updates {
            out_lines.push(format!("{k} = {v}"));
        }
    }

    out_lines.join("\r\n")
}

fn write_menyoo_relay_files_to_dir(
    menyoo_stuff_dir: &Path,
    relay_host: &str,
    relay_port: u16,
    stun_port: u16,
    player_name: Option<&str>,
) -> Result<(), String> {
    std::fs::create_dir_all(menyoo_stuff_dir)
        .map_err(|e| format!("Failed creating {}: {e}", menyoo_stuff_dir.display()))?;

    let relays_json = serde_json::json!({
        "custom": {
            "name": "GTA6Repo Exclusive",
            "host": relay_host,
            "port": relay_port,
            "stun_port": stun_port
        },
        "relays": [
            {
                "region": "custom",
                "label": "GTA6Repo Exclusive",
                "host": relay_host,
                "port": relay_port,
                "stun_port": stun_port
            }
        ]
    });
    let relays_path = menyoo_stuff_dir.join("relays.json");
    std::fs::write(&relays_path, serde_json::to_string_pretty(&relays_json).unwrap_or_default())
        .map_err(|e| format!("Failed writing {}: {e}", relays_path.display()))?;

    let relay_endpoint = format!("{relay_host}:{relay_port}");
    let ini_path = menyoo_stuff_dir.join("menyooConfig.ini");
    let existing = std::fs::read_to_string(&ini_path).unwrap_or_default();
    let mut updates: Vec<(&str, &str)> = vec![
        ("relay_addr", &relay_endpoint),
        ("coop_relay_region", "custom"),
        ("recent_relays", &relay_endpoint),
    ];
    if let Some(name) = player_name.filter(|s| !s.trim().is_empty()) {
        updates.push(("player_name", name));
    }
    let updated_ini = upsert_ini_coop_keys(&existing, &updates);
    std::fs::write(&ini_path, updated_ini)
        .map_err(|e| format!("Failed writing {}: {e}", ini_path.display()))?;
    Ok(())
}

pub fn apply_coop_relay_to_installed_mods(
    paths: &AppPaths,
    cfg: &LauncherConfig,
    relay_host: &str,
    relay_port: u16,
    stun_port: u16,
    player_name: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut written_paths: Vec<String> = Vec::new();
    let mods = load_installed_mods(paths);
    for m in mods.iter().filter(|m| m.slug.to_ascii_lowercase().contains("menyoo")) {
        let target = m.install_root.join("menyooStuff");
        write_menyoo_relay_files_to_dir(&target, relay_host, relay_port, stun_port, player_name)?;
        written_paths.push(target.display().to_string());
    }

    // Also write directly into selected fork bin_dir/menyooStuff if fork exists
    let forks = auto_detect_local_forks(paths);
    if let Some(fork) = forks.into_iter().find(|f| f.id == cfg.selected_fork_id) {
        let fork_ms = fork.bin_dir.join("menyooStuff");
        write_menyoo_relay_files_to_dir(&fork_ms, relay_host, relay_port, stun_port, player_name)?;
        written_paths.push(fork_ms.display().to_string());
    }

    Ok(written_paths)
}

#[tauri::command]
pub fn get_coop_local_manifest(state: State<'_, Arc<AppState>>) -> Result<CoopLocalManifest, String> {
    let cfg = state.config.lock().map_err(|_| "Config lock error".to_string())?.clone();
    Ok(build_local_coop_manifest(&state.paths, &cfg))
}

#[tauri::command]
pub async fn coop_get_status(state: State<'_, Arc<AppState>>) -> Result<CoopStatusResponse, String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let url = format!("{}/coop/status", client.base_url);
    let resp = client
        .auth_get(&url)
        .header("X-Launcher-User-Token", token.trim())
        .send()
        .await
        .map_err(|e| format!("Co-Op status request failed: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("Co-Op status read error: {e}"))?;
    if !status.is_success() {
        return Err(format!("Co-Op status error ({status}): {text}"));
    }
    serde_json::from_str(&text).map_err(|e| format!("Invalid Co-Op status JSON: {e}"))
}

#[tauri::command]
pub async fn coop_list_lobbies(state: State<'_, Arc<AppState>>) -> Result<CoopLobbiesResponse, String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let url = format!("{}/coop/lobbies", client.base_url);
    let resp = client
        .auth_get(&url)
        .header("X-Launcher-User-Token", token.trim())
        .send()
        .await
        .map_err(|e| format!("Co-Op lobbies request failed: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("Co-Op lobbies read error: {e}"))?;
    if !status.is_success() {
        return Err(format!("Co-Op lobbies error ({status}): {text}"));
    }
    serde_json::from_str(&text).map_err(|e| format!("Invalid Co-Op lobbies JSON: {e}"))
}

#[tauri::command]
pub async fn coop_create_lobby(
    state: State<'_, Arc<AppState>>,
    title: String,
    max_players: Option<u8>,
    is_public: Option<bool>,
    require_fork_match: Option<bool>,
    room_code: Option<String>,
) -> Result<CoopJoinResult, String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let cfg = state.config.lock().map_err(|_| "Config lock error".to_string())?.clone();
    let local = build_local_coop_manifest(&state.paths, &cfg);

    if !local.has_menyoo {
        return Err("Co-Op oda açabilmek için Menyoo DX12 modunun kurulu ve aktif olması gerekir.".to_string());
    }

    let url = format!("{}/coop/lobbies", client.base_url);
    let payload = serde_json::json!({
        "title": title,
        "max_players": max_players.unwrap_or(8),
        "is_public": is_public.unwrap_or(true),
        "require_fork_match": require_fork_match.unwrap_or(true),
        "room_code": room_code,
        "fork_id": local.fork_id,
        "fork_version": local.fork_version,
        "mods": local.mods,
    });

    let resp = client
        .auth_post(&url)
        .header("X-Launcher-User-Token", token.trim())
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Co-Op create lobby failed: {e}"))?;
    let text = resp.text().await.map_err(|e| format!("Co-Op create lobby read error: {e}"))?;
    let parsed: CoopJoinResult = serde_json::from_str(&text)
        .map_err(|e| format!("Invalid Co-Op create response: {e} ({text})"))?;

    if parsed.ok {
        if let Some(ref relay) = parsed.relay {
            let pname = parsed.lobby.as_ref().map(|l| l.host_username.as_str());
            let _ = apply_coop_relay_to_installed_mods(&state.paths, &cfg, &relay.host, relay.port, relay.stun_port, pname);
        }
    }
    Ok(parsed)
}

#[tauri::command]
pub async fn coop_join_lobby(
    state: State<'_, Arc<AppState>>,
    room_code: String,
) -> Result<CoopJoinResult, String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let cfg = state.config.lock().map_err(|_| "Config lock error".to_string())?.clone();
    let local = build_local_coop_manifest(&state.paths, &cfg);

    let code = room_code.trim().to_ascii_uppercase();
    let url = format!("{}/coop/lobbies/{}/join", client.base_url, code);
    let payload = serde_json::json!({
        "fork_id": local.fork_id,
        "fork_version": local.fork_version,
        "mods": local.mods,
    });

    let resp = client
        .auth_post(&url)
        .header("X-Launcher-User-Token", token.trim())
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Co-Op join failed: {e}"))?;
    let text = resp.text().await.map_err(|e| format!("Co-Op join read error: {e}"))?;
    let parsed: CoopJoinResult = serde_json::from_str(&text)
        .map_err(|e| format!("Invalid Co-Op join response: {e} ({text})"))?;

    if parsed.ok {
        if let Some(ref relay) = parsed.relay {
            let _ = apply_coop_relay_to_installed_mods(&state.paths, &cfg, &relay.host, relay.port, relay.stun_port, None);
        }
    }
    Ok(parsed)
}

#[tauri::command]
pub async fn coop_heartbeat_lobby(
    state: State<'_, Arc<AppState>>,
    room_code: String,
) -> Result<(), String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let code = room_code.trim().to_ascii_uppercase();
    let url = format!("{}/coop/lobbies/{}/heartbeat", client.base_url, code);
    let _ = client
        .auth_post(&url)
        .header("X-Launcher-User-Token", token.trim())
        .json(&serde_json::json!({}))
        .send()
        .await
        .map_err(|e| format!("Co-Op heartbeat failed: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn coop_leave_lobby(
    state: State<'_, Arc<AppState>>,
    room_code: String,
) -> Result<(), String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let code = room_code.trim().to_ascii_uppercase();
    let url = format!("{}/coop/lobbies/{}/leave", client.base_url, code);
    let _ = client
        .auth_post(&url)
        .header("X-Launcher-User-Token", token.trim())
        .json(&serde_json::json!({}))
        .send()
        .await
        .map_err(|e| format!("Co-Op leave failed: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn coop_set_in_game_code(
    state: State<'_, Arc<AppState>>,
    room_code: String,
    in_game_code: String,
) -> Result<CoopJoinResult, String> {
    let token = state.read_account_token()?;
    let client = state.make_client()?;
    let code = room_code.trim().to_ascii_uppercase();
    let url = format!("{}/coop/lobbies/{}/game-code", client.base_url, code);
    let resp = client
        .auth_post(&url)
        .header("X-Launcher-User-Token", token.trim())
        .json(&serde_json::json!({ "in_game_code": in_game_code.trim() }))
        .send()
        .await
        .map_err(|e| format!("Co-Op set game code failed: {e}"))?;
    let text = resp.text().await.map_err(|e| format!("Co-Op set game code read error: {e}"))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("Invalid Co-Op set game code response: {e} ({text})"))
}

#[tauri::command]
pub async fn coop_sync_to_lobby(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    lobby: CoopLobby,
) -> Result<CoopLocalManifest, String> {
    // 1. Fork eşitleme (yalnızca lobi require_fork_match = true ise)
    let mut cfg = state.config.lock().map_err(|_| "Config lock error".to_string())?.clone();
    if lobby.require_fork_match {
        let local_forks = auto_detect_local_forks(&state.paths);
        let has_target_fork = local_forks.iter().any(|f| f.id == lobby.fork_id);
        if !has_target_fork {
            download_fork(app.clone(), state.clone(), lobby.fork_id.clone()).await?;
        }
        if cfg.selected_fork_id != lobby.fork_id {
            cfg.selected_fork_id = lobby.fork_id.clone();
            cfg = save_launcher_config(state.clone(), cfg)?;
        }
    }

    // 2. Fazla / çakışabilecek modları devre dışı bırak
    let fork_bins: Vec<PathBuf> = load_installed_forks(&state.paths)
        .into_iter()
        .map(|f| f.bin_dir)
        .collect();
    let required_slugs: HashSet<String> = lobby
        .mods_manifest
        .iter()
        .map(|m| m.slug.trim().to_ascii_lowercase())
        .collect();

    let current_mods = load_installed_mods(&state.paths);
    for m in &current_mods {
        let slug_lc = m.slug.trim().to_ascii_lowercase();
        if m.enabled && !required_slugs.contains(&slug_lc) {
            set_mod_enabled(&state.paths, &m.slug, false, &fork_bins)?;
        }
    }

    // 3. Eksik veya farklı sürümdeki modları kur / aktifleştir
    for req in &lobby.mods_manifest {
        let req_slug_lc = req.slug.trim().to_ascii_lowercase();
        let existing = current_mods
            .iter()
            .find(|m| m.slug.trim().to_ascii_lowercase() == req_slug_lc);

        let exact_match = existing.map_or(false, |m| {
            let ver_ok = req.version.is_empty() || m.version.trim() == req.version.trim();
            let hash_ok = match (&req.sha256, &m.sha256) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                _ => true,
            };
            ver_ok && hash_ok
        });

        if exact_match {
            if let Some(m) = existing {
                if !m.enabled {
                    set_mod_enabled(&state.paths, &m.slug, true, &fork_bins)?;
                }
            }
        } else {
            let installed = install_repo_mod(
                app.clone(),
                state.clone(),
                req.slug.clone(),
                req.version_id,
                Some(false),
            )
            .await?;
            if !installed.enabled {
                set_mod_enabled(&state.paths, &installed.slug, true, &fork_bins)?;
            }
        }
    }

    // 4. Özel GTA6Repo Relay yapılandırmasını yaz
    apply_coop_relay_to_installed_mods(
        &state.paths,
        &cfg,
        &lobby.relay.host,
        lobby.relay.port,
        lobby.relay.stun_port,
        None,
    )?;

    Ok(build_local_coop_manifest(&state.paths, &cfg))
}

#[tauri::command]
pub async fn coop_ping_relay(host: String, port: u16) -> Result<CoopPingResult, String> {
    let target = format!("{}:{}", host.trim(), port);
    let sock = match tokio::net::UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(e) => {
            return Ok(CoopPingResult {
                ok: false,
                rtt_ms: None,
                error: Some(format!("UDP bind error: {e}")),
            })
        }
    };
    if let Err(e) = sock.connect(&target).await {
        return Ok(CoopPingResult {
            ok: false,
            rtt_ms: None,
            error: Some(format!("UDP connect error: {e}")),
        });
    }

    // 24-byte MYRL_MSG_STUN_PROBE (kind = 17)
    let mut pkt = [0u8; 24];
    pkt[0..4].copy_from_slice(b"MYRL");
    pkt[4] = 1;
    pkt[5] = 17;
    pkt[6..8].copy_from_slice(&16u16.to_le_bytes());
    pkt[8..12].copy_from_slice(&0x6736_7270u32.to_le_bytes());
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    pkt[12..20].copy_from_slice(&now_ms.to_le_bytes());

    let t0 = std::time::Instant::now();
    if let Err(e) = sock.send(&pkt).await {
        return Ok(CoopPingResult {
            ok: false,
            rtt_ms: None,
            error: Some(format!("UDP send error: {e}")),
        });
    }

    let mut buf = [0u8; 128];
    match tokio::time::timeout(std::time::Duration::from_millis(1500), sock.recv(&mut buf)).await {
        Ok(Ok(n)) if n >= 8 && &buf[0..4] == b"MYRL" && buf[5] == 18 => Ok(CoopPingResult {
            ok: true,
            rtt_ms: Some(t0.elapsed().as_millis().max(1) as u64),
            error: None,
        }),
        Ok(Ok(_)) => Ok(CoopPingResult {
            ok: false,
            rtt_ms: None,
            error: Some("Unexpected UDP reply".to_string()),
        }),
        Ok(Err(e)) => Ok(CoopPingResult {
            ok: false,
            rtt_ms: None,
            error: Some(format!("UDP recv error: {e}")),
        }),
        Err(_) => Ok(CoopPingResult {
            ok: false,
            rtt_ms: None,
            error: Some("Timeout (UDP 27019)".to_string()),
        }),
    }
}

