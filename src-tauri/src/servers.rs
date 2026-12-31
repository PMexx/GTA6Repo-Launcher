//! Public servers of AmericasM (<https://americasm.tech>), a separate GTA VI multiplayer program.
//! Reads the server list while the Servers tab is open and hands a chosen server to the AmericasM
//! already installed on this PC. The launcher neither ships nor downloads that program.
//!
//! Names, descriptions and tags are written by whoever runs a server, so they are cleaned and
//! shortened here and shown as plain text.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tauri_plugin_opener::OpenerExt;

const LIST_URL: &str = "https://americasm.tech/v1/directory";
const MAX_LIST_BYTES: usize = 4 * 1024 * 1024;
const MAX_SERVERS: usize = 500;
/// Coming back to the tab within this time shows the list from before.
const LIST_MAX_AGE: Duration = Duration::from_secs(60);

static LAST_LIST: Mutex<Option<(Instant, Vec<GameServer>)>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameServer {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub players: u32,
    pub max_players: u32,
    pub whitelisted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerListResponse {
    pub servers: Vec<GameServer>,
    /// Whether AmericasM is installed on this PC.
    pub installed: bool,
}

/// `cta:` followed by 32 lowercase hexadecimal digits.
fn is_server_id(id: &str) -> bool {
    id.strip_prefix("cta:").is_some_and(|hex| {
        hex.len() == 32 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// One line of at most `max` characters, without control or text-direction characters.
fn clean_text(text: &str, max: usize) -> String {
    let plain: String = text
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .filter(|c| {
            !matches!(
                c,
                '\u{061c}'
                    | '\u{200b}'
                    | '\u{200e}'
                    | '\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{206f}'
                    | '\u{feff}'
            )
        })
        .collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

fn parse_server(raw: &Value) -> Option<GameServer> {
    let id = raw["server_id"].as_str().filter(|id| is_server_id(id))?;
    let name = clean_text(raw["name"].as_str()?, 80);
    if name.is_empty() {
        return None;
    }
    let count = |key: &str| raw[key].as_u64().filter(|n| *n <= 100_000).unwrap_or(0) as u32;
    let tags = raw["tags"].as_array().into_iter().flatten();
    Some(GameServer {
        id: id.to_string(),
        name,
        description: clean_text(raw["description"].as_str().unwrap_or_default(), 200),
        tags: tags
            .filter_map(Value::as_str)
            .map(|t| clean_text(t, 24))
            .filter(|t| !t.is_empty())
            .take(5)
            .collect(),
        players: count("players"),
        max_players: count("max_players"),
        whitelisted: raw["whitelisted"].as_bool().unwrap_or(false),
    })
}

/// Servers of the answer, fullest first. Malformed entries are skipped.
fn parse_server_list(body: &[u8]) -> Result<Vec<GameServer>, String> {
    let raw: Vec<Value> = serde_json::from_slice(body).map_err(|_| "bad-answer".to_string())?;
    let mut seen = HashSet::new();
    let mut servers: Vec<GameServer> = raw
        .iter()
        .filter_map(parse_server)
        .filter(|s| seen.insert(s.id.clone()))
        .collect();
    servers.sort_by_key(|s| std::cmp::Reverse(s.players));
    servers.truncate(MAX_SERVERS);
    Ok(servers)
}

fn join_link(id: &str) -> Result<String, String> {
    if !is_server_id(id) {
        return Err("bad-server-id".to_string());
    }
    Ok(format!("americasm://connect/{id}"))
}

/// Program in a registered URL command such as `"C:\...\AmericasM.exe" --connect-uri "%1"`.
fn program_of_command(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split_once('"')?.0,
        None => command.split_whitespace().next()?,
    };
    (!program.is_empty()).then(|| PathBuf::from(program))
}

#[cfg(windows)]
fn americasm_installed() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CLASSES_ROOT;

    RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(r"americasm\shell\open\command")
        .and_then(|key| key.get_value::<String, _>(""))
        .ok()
        .and_then(|command| program_of_command(&command))
        .as_deref()
        .is_some_and(Path::is_file)
}

#[cfg(not(windows))]
fn americasm_installed() -> bool {
    false
}

/// Asks for the list. Sends nothing about the user, the account or this PC.
async fn download_server_list() -> Result<Vec<GameServer>, String> {
    let offline = |_: reqwest::Error| "offline".to_string();
    let client = reqwest::Client::builder()
        .user_agent(concat!("GTA6RepoLauncher/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(offline)?;
    let mut answer = client.get(LIST_URL).send().await.map_err(offline)?;
    if !answer.status().is_success() {
        return Err("bad-answer".to_string());
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(offline)? {
        if body.len() + chunk.len() > MAX_LIST_BYTES {
            return Err("bad-answer".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    parse_server_list(&body)
}

/// Called only while the Servers tab is open. Errors are `offline` or `bad-answer`.
#[tauri::command]
pub async fn list_game_servers(refresh: bool) -> Result<ServerListResponse, String> {
    let recent = LAST_LIST
        .lock()
        .ok()
        .and_then(|last| last.clone())
        .filter(|(at, _)| !refresh && at.elapsed() < LIST_MAX_AGE);
    let servers = match recent {
        Some((_, servers)) => servers,
        None => {
            let servers = download_server_list().await?;
            if let Ok(mut last) = LAST_LIST.lock() {
                *last = Some((Instant::now(), servers.clone()));
            }
            servers
        }
    };
    Ok(ServerListResponse {
        servers,
        installed: americasm_installed(),
    })
}

/// Opens the server in AmericasM, which connects and starts the game on its own.
#[tauri::command]
pub async fn join_game_server(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let link = join_link(&id)?;
    if !americasm_installed() {
        return Err("not-installed".to_string());
    }
    app.opener()
        .open_url(link, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn id(n: u32) -> String {
        format!("cta:{n:032x}")
    }

    #[test]
    fn lists_the_fullest_server_first() {
        let body = json!([
            { "server_id": id(1), "name": "Empty", "players": 0, "max_players": 64 },
            { "server_id": id(2), "name": "Busy", "description": "Serious RP", "players": 6,
              "max_players": 128, "tags": ["rp", 7, "", "eu"], "whitelisted": true },
        ]);
        let servers = parse_server_list(body.to_string().as_bytes()).unwrap();
        assert_eq!(
            servers[0],
            GameServer {
                id: id(2),
                name: "Busy".into(),
                description: "Serious RP".into(),
                tags: vec!["rp".into(), "eu".into()],
                players: 6,
                max_players: 128,
                whitelisted: true,
            }
        );
        assert_eq!(servers[1].name, "Empty");
    }

    #[test]
    fn skips_malformed_and_repeated_servers() {
        let body = json!([
            null, "text", {}, { "server_id": "cta:../../x", "name": "Path" }, { "server_id": id(1) },
            { "server_id": id(2), "name": " \u{202e}\n" },
            { "server_id": id(3), "name": "Kept", "players": -4, "max_players": "64", "tags": "rp" },
            { "server_id": id(3), "name": "Again" },
        ]);
        let servers = parse_server_list(body.to_string().as_bytes()).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "Kept");
        assert_eq!((servers[0].players, servers[0].max_players), (0, 0));
    }

    #[test]
    fn rejects_an_answer_that_is_not_a_list() {
        for body in ["", "{\"error\":1}", "<html>"] {
            assert_eq!(parse_server_list(body.as_bytes()).unwrap_err(), "bad-answer");
        }
    }

    #[test]
    fn cleans_and_shortens_server_texts() {
        assert_eq!(clean_text("a\u{0}b\r\n\t c\u{202e}d\u{200b}", 80), "a b cd");
        assert_eq!(clean_text("🌴🌴🌴🌴", 3), "🌴🌴🌴…");
        assert_eq!(clean_text("ab cd", 3), "ab…");
    }

    #[test]
    fn builds_links_for_exact_server_ids_only() {
        assert_eq!(join_link(&id(10)).unwrap(), format!("americasm://connect/{}", id(10)));
        for bad in [
            String::new(),
            "cta:1".into(),
            id(10).to_uppercase(),
            format!("{} ", id(1)),
            format!("{}&x=1", id(1)),
            format!("{}\" --x", id(1)),
        ] {
            assert!(join_link(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn finds_the_program_in_a_registered_command() {
        assert_eq!(
            program_of_command(r#""C:\A b\AmericasM.exe" --connect-uri "%1""#),
            Some(PathBuf::from(r"C:\A b\AmericasM.exe"))
        );
        assert_eq!(
            program_of_command(r"C:\AmericasM.exe %1"),
            Some(PathBuf::from(r"C:\AmericasM.exe"))
        );
        for bad in ["", "  ", "\"", "\"\" %1"] {
            assert_eq!(program_of_command(bad), None, "{bad}");
        }
    }
}
