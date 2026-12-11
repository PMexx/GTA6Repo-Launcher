use std::path::Path;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum DeepLinkAction {
    InstallMod {
        slug: String,
        version_id: Option<u64>,
    },
    OpenMod {
        slug: String,
    },
    AuthCallback {
        code: String,
    },
    InstallCollection {
        slug: String,
    },
}

pub fn is_valid_auth_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    if bytes.len() < 37 || bytes.len() > 101 {
        return false;
    }
    if !code[..5].eq_ignore_ascii_case("g6ra_") {
        return false;
    }
    bytes[5..].iter().all(|b| b.is_ascii_hexdigit())
}

fn is_valid_slug(slug: &str) -> bool {
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > 120 {
        return false;
    }
    if !bytes[0].is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

pub fn parse_gta6repo_uri(raw: &str) -> Result<DeepLinkAction, String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.len() < "gta6repo://a/b".len() {
        return Err("URI too short".to_string());
    }
    let (scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| "Missing URI scheme".to_string())?;
    if !scheme.eq_ignore_ascii_case("gta6repo") {
        return Err(format!("Unsupported URI scheme: {scheme}"));
    }

    let (path_part, query_part) = match rest.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (rest, None),
    };

    if path_part.contains("..") || path_part.contains('\\') {
        return Err("Rejected path traversal in deep link".to_string());
    }

    let clean_path = path_part.trim_matches('/');
    let mut segs = clean_path.split('/');
    let action = segs
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if action == "auth" {
        let path_code = segs.next().unwrap_or("").trim();
        if segs.next().is_some() {
            return Err("Unexpected extra path segments in auth deep link".to_string());
        }
        let mut resolved_code: Option<String> = if !path_code.is_empty() {
            Some(path_code.to_ascii_lowercase())
        } else {
            None
        };
        if let Some(q) = query_part {
            for pair in q.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k.eq_ignore_ascii_case("code") {
                        resolved_code = Some(v.trim().to_ascii_lowercase());
                    }
                }
            }
        }
        let code = resolved_code.ok_or_else(|| "Missing auth code in deep link".to_string())?;
        if !is_valid_auth_code(&code) {
            return Err("Invalid auth code format in deep link".to_string());
        }
        return Ok(DeepLinkAction::AuthCallback { code });
    }

    let slug = segs
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if segs.next().is_some() {
        return Err("Unexpected extra path segments in deep link".to_string());
    }
    if !is_valid_slug(&slug) {
        return Err(format!("Invalid mod slug in deep link: {slug}"));
    }

    let mut version_id = None;
    if let Some(q) = query_part {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k.eq_ignore_ascii_case("version") {
                    if let Ok(parsed) = v.trim().parse::<u64>() {
                        version_id = Some(parsed);
                    }
                }
            }
        }
    }

    match action.as_str() {
        "install" => Ok(DeepLinkAction::InstallMod { slug, version_id }),
        "mod" | "mods" | "open" => Ok(DeepLinkAction::OpenMod { slug }),
        "collection" | "collections" => Ok(DeepLinkAction::InstallCollection { slug }),
        _ => Err(format!("Unsupported deep link action: {action}")),
    }
}

pub fn register_url_protocol_hkcu(exe_path: &Path) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (proto_key, _) = hkcu
        .create_subkey(r"Software\Classes\gta6repo")
        .map_err(|e| format!("Failed creating HKCU gta6repo protocol key: {e}"))?;
    proto_key
        .set_value("", &"URL:GTA6Repo Launcher Protocol")
        .map_err(|e| e.to_string())?;
    proto_key
        .set_value("URL Protocol", &"")
        .map_err(|e| e.to_string())?;

    let (icon_key, _) = proto_key
        .create_subkey("DefaultIcon")
        .map_err(|e| e.to_string())?;
    let exe_str = exe_path.to_string_lossy();
    icon_key
        .set_value("", &format!("\"{exe_str}\",0"))
        .map_err(|e| e.to_string())?;

    let (cmd_key, _) = proto_key
        .create_subkey(r"shell\open\command")
        .map_err(|e| e.to_string())?;
    cmd_key
        .set_value("", &format!("\"{exe_str}\" \"%1\""))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn unregister_url_protocol_hkcu() -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(r"Software\Classes\gta6repo");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_gta6repo_uri_normalizes_valid_links_and_rejects_traversal_or_injection() {
        assert_eq!(
            parse_gta6repo_uri("gta6repo://install/true-11-raw-mouse-pc-keyboard-controls-standalone/")
                .unwrap(),
            DeepLinkAction::InstallMod {
                slug: "true-11-raw-mouse-pc-keyboard-controls-standalone".to_string(),
                version_id: None,
            }
        );
        assert_eq!(
            parse_gta6repo_uri("GTA6REPO://INSTALL/My-Mod_1?version=146&ref=web").unwrap(),
            DeepLinkAction::InstallMod {
                slug: "my-mod_1".to_string(),
                version_id: Some(146),
            }
        );
        assert_eq!(
            parse_gta6repo_uri("gta6repo://mod/vcpdfr").unwrap(),
            DeepLinkAction::OpenMod {
                slug: "vcpdfr".to_string()
            }
        );
        assert_eq!(
            parse_gta6repo_uri(
                "gta6repo://auth?code=g6ra_0123456789abcdef0123456789abcdef0123456789abcdef"
            )
            .unwrap(),
            DeepLinkAction::AuthCallback {
                code: "g6ra_0123456789abcdef0123456789abcdef0123456789abcdef".to_string()
            }
        );
        assert_eq!(
            parse_gta6repo_uri("gta6repo://collection/vice-city-essential-pack").unwrap(),
            DeepLinkAction::InstallCollection {
                slug: "vice-city-essential-pack".to_string()
            }
        );

        assert!(parse_gta6repo_uri("gta6repo://auth?code=evil;calc").is_err());
        assert!(parse_gta6repo_uri("gta6repo://auth").is_err());

        assert!(parse_gta6repo_uri("gta6repo://install/../../evil").is_err());
        assert!(parse_gta6repo_uri("http://gta6repo.com/install/vcpdfr").is_err());
        assert!(parse_gta6repo_uri("gta6repo://install/bad slug;calc").is_err());
        assert!(parse_gta6repo_uri("gta6repo://install/").is_err());
    }
}
