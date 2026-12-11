use std::path::{Path, PathBuf};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const DEFAULT_API_BASE: &str = "https://gta6repo.com/api/v1";
pub const DEFAULT_PUBLIC_LAUNCHER_KEY: &str = match option_env!("GTA6REPO_API_KEY") {
    Some(k) => k,
    None => "g6r_live_c67a62c01c96f6d76de09d5efede4187ced19da047702b7d",
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiStats {
    pub mods: u64,
    pub downloads: u64,
    pub categories: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiHealthResponse {
    pub ok: bool,
    pub service: String,
    pub version: String,
    pub server_time: Option<String>,
    pub stats: Option<ApiStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModCategory {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub mod_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoriesResponse {
    pub ok: bool,
    pub categories: Vec<ModCategory>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModCategoryRef {
    pub id: Option<u64>,
    pub slug: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModAuthor {
    pub username: String,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub founder: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModStats {
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub views: u64,
    #[serde(default)]
    pub likes: u64,
    #[serde(default)]
    pub rating_avg: f64,
    #[serde(default)]
    pub rating_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModVersionSummary {
    pub id: u64,
    pub version: String,
    #[serde(default)]
    pub is_latest: bool,
    pub file_category: Option<String>,
    pub file_name: String,
    #[serde(default)]
    pub file_size_bytes: u64,
    pub sha256: Option<String>,
    pub changelog_markdown: Option<String>,
    pub vt_status: Option<String>,
    #[serde(default)]
    pub vt_positives: u32,
    #[serde(default)]
    pub vt_total: u32,
    pub vt_permalink: Option<String>,
    pub download_url: Option<String>,
    pub direct_download_url: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModSummary {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub summary: Option<String>,
    pub url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub category: ModCategoryRef,
    pub author: ModAuthor,
    pub game_version: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub stats: ModStats,
    pub latest_version: Option<ModVersionSummary>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModListResponse {
    pub ok: bool,
    pub page: u32,
    pub limit: u32,
    pub total: u64,
    pub total_pages: u32,
    pub mods: Vec<ModSummary>,
    #[serde(default)]
    pub from_offline_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModRelationEntry {
    pub id: u64,
    pub mod_id: Option<u64>,
    pub slug: Option<String>,
    pub title: String,
    pub url: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModDetail {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub summary: Option<String>,
    pub description_markdown: Option<String>,
    pub url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub youtube_video_id: Option<String>,
    pub game_version: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    pub category: ModCategoryRef,
    pub author: ModAuthor,
    #[serde(default)]
    pub stats: ModStats,
    #[serde(default)]
    pub requirements: Vec<ModRelationEntry>,
    #[serde(default)]
    pub conflicts: Vec<ModRelationEntry>,
    #[serde(default)]
    pub versions: Vec<ModVersionSummary>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionSummary {
    pub id: u64,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub cover_image_url: Option<String>,
    pub url: Option<String>,
    #[serde(default)]
    pub likes_count: u64,
    #[serde(default)]
    pub items_count: u64,
    pub author: ModAuthor,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionsListEnvelope {
    pub ok: bool,
    #[serde(default)]
    pub collections: Vec<CollectionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionDetailResponse {
    pub ok: bool,
    pub collection: CollectionSummary,
    #[serde(default)]
    pub mods: Vec<ModSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModDetailEnvelope {
    pub ok: bool,
    #[serde(rename = "mod")]
    pub mod_data: ModDetail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModDownloadTicket {
    pub ok: bool,
    pub mod_id: u64,
    pub slug: String,
    pub version_id: u64,
    pub version: String,
    pub file_name: String,
    #[serde(default)]
    pub file_size_bytes: u64,
    pub sha256: Option<String>,
    pub vt_status: Option<String>,
    #[serde(default)]
    pub vt_positives: u32,
    #[serde(default)]
    pub vt_total: u32,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModListQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub page: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub key: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub phase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountUser {
    pub id: u64,
    pub username: String,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub founder: bool,
    #[serde(default)]
    pub supporter: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSyncState {
    pub user: AccountUser,
    #[serde(default)]
    pub liked_mod_ids: Vec<u64>,
    #[serde(default)]
    pub watched_mod_ids: Vec<u64>,
    #[serde(default)]
    pub favorites_count: u64,
    #[serde(default)]
    pub unread_notifications_count: u64,
    #[serde(default)]
    pub ratings: std::collections::BTreeMap<String, u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountExchangeResponse {
    pub ok: bool,
    pub token: String,
    pub user: AccountUser,
    #[serde(default)]
    pub liked_mod_ids: Vec<u64>,
    #[serde(default)]
    pub watched_mod_ids: Vec<u64>,
    #[serde(default)]
    pub favorites_count: u64,
    #[serde(default)]
    pub unread_notifications_count: u64,
    #[serde(default)]
    pub ratings: std::collections::BTreeMap<String, u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLikeToggleResponse {
    pub ok: bool,
    pub mod_id: u64,
    pub slug: String,
    pub liked: bool,
    pub likes_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModWatchToggleResponse {
    pub ok: bool,
    pub mod_id: u64,
    pub slug: String,
    pub watched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModRateResponse {
    pub ok: bool,
    pub mod_id: u64,
    pub slug: String,
    pub user_rating: u8,
    pub rating_avg: f64,
    pub rating_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountNotification {
    pub id: u64,
    #[serde(rename = "type")]
    pub notif_type: String,
    pub title: String,
    pub body: Option<String>,
    pub link_url: String,
    pub full_url: String,
    pub mod_slug: Option<String>,
    #[serde(default)]
    pub is_read: bool,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationsListResponse {
    pub ok: bool,
    #[serde(default)]
    pub unread_count: u64,
    #[serde(default)]
    pub notifications: Vec<AccountNotification>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationsReadResponse {
    pub ok: bool,
    #[serde(default)]
    pub unread_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BugReportSubmitResponse {
    pub ok: bool,
    pub bug_id: u64,
    pub mod_id: u64,
    pub slug: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ApiErrorEnvelope {
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Gta6RepoClient {
    client: reqwest::Client,
    pub(crate) base_url: String,
    api_key: String,
    cancel_flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Gta6RepoClient {
    pub fn with_cancel_flag(
        mut self,
        cancel_flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        self.cancel_flag = cancel_flag;
        self
    }

    pub fn new(base_url: &str, api_key_override: Option<&str>) -> Result<Self, String> {
        let mut builder = reqwest::Client::builder()
            .user_agent("GTA6RepoLauncher/1.0.0 (Windows x64)")
            .connect_timeout(std::time::Duration::from_secs(10));
        if base_url.starts_with("http://127.0.0.1") || base_url.starts_with("http://localhost") {
            builder = builder.no_proxy();
        }
        let client = builder
            .build()
            .map_err(|e| format!("Failed creating HTTP client: {e}"))?;
        let trimmed_base = base_url.trim().trim_end_matches('/');
        let base = if trimmed_base.is_empty() {
            DEFAULT_API_BASE.to_string()
        } else {
            trimmed_base.to_string()
        };
        let key = api_key_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_PUBLIC_LAUNCHER_KEY)
            .to_string();
        Ok(Self {
            client,
            base_url: base,
            api_key: key,
            cancel_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        })
    }

    pub(crate) fn auth_get(&self, url: &str) -> reqwest::RequestBuilder {
        self.client.get(url).header("X-API-Key", &self.api_key)
    }

    pub(crate) fn auth_post(&self, url: &str) -> reqwest::RequestBuilder {
        self.client.post(url).header("X-API-Key", &self.api_key)
    }

    pub fn should_attach_api_key(&self, url: &str) -> bool {
        url.starts_with(&self.base_url)
    }

    pub async fn health(&self) -> Result<ApiHealthResponse, String> {
        let url = format!("{}/health", self.base_url);
        let resp = self
            .auth_get(&url)
            .send()
            .await
            .map_err(|e| format!("Health request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Health endpoint returned HTTP {}", resp.status()));
        }
        resp.json::<ApiHealthResponse>()
            .await
            .map_err(|e| format!("Invalid health JSON: {e}"))
    }

    pub async fn categories(&self) -> Result<Vec<ModCategory>, String> {
        let url = format!("{}/categories", self.base_url);
        let resp = self
            .auth_get(&url)
            .send()
            .await
            .map_err(|e| format!("Categories request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Categories endpoint returned HTTP {}", resp.status()));
        }
        let env = resp
            .json::<CategoriesResponse>()
            .await
            .map_err(|e| format!("Invalid categories JSON: {e}"))?;
        Ok(env.categories)
    }

    pub async fn list_mods(
        &self,
        query: &ModListQuery,
        cache_file: Option<&Path>,
    ) -> Result<ModListResponse, String> {
        let url = format!("{}/mods", self.base_url);
        let mut pairs: Vec<(&str, String)> = Vec::new();
        if let Some(ref q) = query.q {
            if !q.trim().is_empty() {
                pairs.push(("q", q.trim().to_string()));
            }
        }
        if let Some(ref c) = query.category {
            if !c.trim().is_empty() && c.trim() != "all" {
                pairs.push(("category", c.trim().to_string()));
            }
        }
        pairs.push((
            "sort",
            query.sort.clone().unwrap_or_else(|| "latest".to_string()),
        ));
        pairs.push(("page", query.page.unwrap_or(1).to_string()));
        pairs.push(("limit", query.limit.unwrap_or(20).to_string()));

        let is_default_first_page = query.q.as_deref().unwrap_or("").trim().is_empty()
            && query
                .category
                .as_deref()
                .map(|c| c.is_empty() || c == "all")
                .unwrap_or(true)
            && query.page.unwrap_or(1) == 1;

        match self.auth_get(&url).query(&pairs).send().await {
            Ok(resp) if resp.status().is_success() => {
                let mut parsed = resp
                    .json::<ModListResponse>()
                    .await
                    .map_err(|e| format!("Invalid mod list JSON: {e}"))?;
                parsed.from_offline_cache = false;
                if is_default_first_page {
                    if let Some(cf) = cache_file {
                        let _ = crate::paths::write_json_atomic(cf, &parsed);
                    }
                }
                Ok(parsed)
            }
            Ok(resp) => Err(format!("Mods catalog returned HTTP {}", resp.status())),
            Err(net_err) => {
                if let Some(cf) = cache_file {
                    if let Ok(raw) = std::fs::read_to_string(cf) {
                        if let Ok(mut cached) = serde_json::from_str::<ModListResponse>(&raw) {
                            cached.from_offline_cache = true;
                            return Ok(cached);
                        }
                    }
                }
                Err(format!("Failed connecting to GTA6Repo API: {net_err}"))
            }
        }
    }

    pub async fn get_mod(&self, id_or_slug: &str) -> Result<ModDetail, String> {
        let url = format!("{}/mods/{}", self.base_url, id_or_slug.trim());
        let resp = self
            .auth_get(&url)
            .send()
            .await
            .map_err(|e| format!("Mod detail request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Mod detail returned HTTP {}", resp.status()));
        }
        let env = resp
            .json::<ModDetailEnvelope>()
            .await
            .map_err(|e| format!("Invalid mod detail JSON: {e}"))?;
        Ok(env.mod_data)
    }

    pub async fn list_collections(&self) -> Result<Vec<CollectionSummary>, String> {
        let url = format!("{}/collections", self.base_url);
        let resp = self
            .auth_get(&url)
            .send()
            .await
            .map_err(|e| format!("Collections request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Collections returned HTTP {}", resp.status()));
        }
        let env = resp
            .json::<CollectionsListEnvelope>()
            .await
            .map_err(|e| format!("Invalid collections JSON: {e}"))?;
        Ok(env.collections)
    }

    pub async fn get_collection(&self, slug: &str) -> Result<CollectionDetailResponse, String> {
        let url = format!("{}/collections/{}", self.base_url, slug.trim());
        let resp = self
            .auth_get(&url)
            .send()
            .await
            .map_err(|e| format!("Collection detail request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Collection detail returned HTTP {}", resp.status()));
        }
        resp.json::<CollectionDetailResponse>()
            .await
            .map_err(|e| format!("Invalid collection detail JSON: {e}"))
    }

    pub async fn resolve_download(
        &self,
        id_or_slug: &str,
        version_id: Option<u64>,
    ) -> Result<ModDownloadTicket, String> {
        let url = format!("{}/mods/{}/download", self.base_url, id_or_slug.trim());
        let mut req = self.auth_get(&url).query(&[("format", "json")]);
        if let Some(v) = version_id {
            req = req.query(&[("version", v.to_string())]);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Download ticket request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Download ticket returned HTTP {}", resp.status()));
        }
        resp.json::<ModDownloadTicket>()
            .await
            .map_err(|e| format!("Invalid download ticket JSON: {e}"))
    }

    pub async fn fetch_optional_json<T: DeserializeOwned>(
        &self,
        url: &str,
    ) -> Result<Option<T>, String> {
        let req = (if self.should_attach_api_key(url) {
            self.auth_get(url)
        } else {
            self.client.get(url)
        })
        .header("Cache-Control", "no-cache");
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => return Err(format!("Optional fetch failed ({url}): {e}")),
        };
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(format!("Optional fetch HTTP {} ({url})", resp.status()));
        }
        let parsed = resp
            .json::<T>()
            .await
            .map_err(|e| format!("Invalid optional JSON ({url}): {e}"))?;
        Ok(Some(parsed))
    }

    pub async fn exchange_auth_code(&self, code: &str) -> Result<AccountExchangeResponse, String> {
        let url = format!("{}/account/exchange", self.base_url);
        let resp = self
            .auth_post(&url)
            .json(&serde_json::json!({
                "code": code.trim(),
                "device_label": "GTA6Repo Desktop Launcher"
            }))
            .send()
            .await
            .map_err(|e| format!("Account exchange request failed: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let msg = resp
                .json::<ApiErrorEnvelope>()
                .await
                .ok()
                .and_then(|e| e.error)
                .unwrap_or_else(|| format!("Account exchange failed with HTTP {status}"));
            return Err(msg);
        }
        resp.json::<AccountExchangeResponse>()
            .await
            .map_err(|e| format!("Invalid account exchange JSON: {e}"))
    }

    pub async fn fetch_account_me(&self, user_token: &str) -> Result<AccountSyncState, String> {
        let url = format!("{}/account/me", self.base_url);
        let resp = self
            .auth_get(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .send()
            .await
            .map_err(|e| format!("Account status request failed: {e}"))?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("ACCOUNT_UNAUTHORIZED".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("Account status returned HTTP {}", resp.status()));
        }
        resp.json::<AccountSyncState>()
            .await
            .map_err(|e| format!("Invalid account status JSON: {e}"))
    }

    pub async fn logout_account(&self, user_token: &str) -> Result<(), String> {
        let url = format!("{}/account/logout", self.base_url);
        let _ = self
            .auth_post(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .json(&serde_json::json!({}))
            .send()
            .await;
        Ok(())
    }

    pub async fn fetch_account_favorites(&self, user_token: &str) -> Result<ModListResponse, String> {
        let url = format!("{}/account/favorites", self.base_url);
        let resp = self
            .auth_get(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .send()
            .await
            .map_err(|e| format!("Favorites request failed: {e}"))?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("ACCOUNT_UNAUTHORIZED".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("Favorites returned HTTP {}", resp.status()));
        }
        resp.json::<ModListResponse>()
            .await
            .map_err(|e| format!("Invalid favorites JSON: {e}"))
    }

    pub async fn toggle_mod_like(
        &self,
        user_token: &str,
        id_or_slug: &str,
    ) -> Result<ModLikeToggleResponse, String> {
        let url = format!("{}/account/mods/{}/like", self.base_url, id_or_slug.trim());
        let resp = self
            .auth_post(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .json(&serde_json::json!({}))
            .send()
            .await
            .map_err(|e| format!("Like toggle failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Like toggle returned HTTP {}", resp.status()));
        }
        resp.json::<ModLikeToggleResponse>()
            .await
            .map_err(|e| format!("Invalid like toggle JSON: {e}"))
    }

    pub async fn toggle_mod_watch(
        &self,
        user_token: &str,
        id_or_slug: &str,
    ) -> Result<ModWatchToggleResponse, String> {
        let url = format!("{}/account/mods/{}/watch", self.base_url, id_or_slug.trim());
        let resp = self
            .auth_post(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .json(&serde_json::json!({}))
            .send()
            .await
            .map_err(|e| format!("Bookmark toggle failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Bookmark toggle returned HTTP {}", resp.status()));
        }
        resp.json::<ModWatchToggleResponse>()
            .await
            .map_err(|e| format!("Invalid bookmark toggle JSON: {e}"))
    }

    pub async fn rate_mod(
        &self,
        user_token: &str,
        id_or_slug: &str,
        rating: u8,
    ) -> Result<ModRateResponse, String> {
        let url = format!("{}/account/mods/{}/rate", self.base_url, id_or_slug.trim());
        let resp = self
            .auth_post(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .json(&serde_json::json!({ "rating": rating }))
            .send()
            .await
            .map_err(|e| format!("Rating request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Rating returned HTTP {}", resp.status()));
        }
        resp.json::<ModRateResponse>()
            .await
            .map_err(|e| format!("Invalid rating JSON: {e}"))
    }

    pub async fn fetch_notifications(
        &self,
        user_token: &str,
    ) -> Result<NotificationsListResponse, String> {
        let url = format!("{}/account/notifications", self.base_url);
        let resp = self
            .auth_get(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .send()
            .await
            .map_err(|e| format!("Notifications request failed: {e}"))?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("ACCOUNT_UNAUTHORIZED".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("Notifications returned HTTP {}", resp.status()));
        }
        resp.json::<NotificationsListResponse>()
            .await
            .map_err(|e| format!("Invalid notifications JSON: {e}"))
    }

    pub async fn mark_notifications_read(
        &self,
        user_token: &str,
        notification_id: Option<u64>,
    ) -> Result<NotificationsReadResponse, String> {
        let url = format!("{}/account/notifications/read", self.base_url);
        let body = match notification_id {
            Some(id) => serde_json::json!({ "id": id }),
            None => serde_json::json!({}),
        };
        let resp = self
            .auth_post(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Mark notifications read failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Mark read returned HTTP {}", resp.status()));
        }
        resp.json::<NotificationsReadResponse>()
            .await
            .map_err(|e| format!("Invalid mark read JSON: {e}"))
    }

    pub async fn submit_mod_bug(
        &self,
        user_token: &str,
        id_or_slug: &str,
        title: &str,
        description: &str,
        version_str: Option<&str>,
    ) -> Result<BugReportSubmitResponse, String> {
        let url = format!("{}/account/mods/{}/bug", self.base_url, id_or_slug.trim());
        let resp = self
            .auth_post(&url)
            .header("X-Launcher-User-Token", user_token.trim())
            .json(&serde_json::json!({
                "title": title.trim(),
                "description": description.trim(),
                "version_str": version_str.unwrap_or("").trim()
            }))
            .send()
            .await
            .map_err(|e| format!("Bug report request failed: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let msg = resp
                .json::<ApiErrorEnvelope>()
                .await
                .ok()
                .and_then(|e| e.error)
                .unwrap_or_else(|| format!("Bug report failed with HTTP {status}"));
            return Err(msg);
        }
        resp.json::<BugReportSubmitResponse>()
            .await
            .map_err(|e| format!("Invalid bug report JSON: {e}"))
    }

    pub async fn download_verified_file<F>(
        &self,
        url: &str,
        dest_path: &Path,
        expected_sha256: Option<&str>,
        key: &str,
        on_progress: F,
    ) -> Result<PathBuf, String>
    where
        F: Fn(DownloadProgress) + Send + Sync,
    {
        use sha2::{Digest, Sha256};
        use tokio::io::AsyncWriteExt;

        if let Some(parent) = dest_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed creating download folder {}: {e}", parent.display()))?;
        }

        let part_name = format!(
            "{}.part",
            dest_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download.bin")
        );
        let part_path = dest_path.with_file_name(part_name);
        let _ = tokio::fs::remove_file(&part_path).await;

        let req = if self.should_attach_api_key(url) {
            self.auth_get(url)
        } else {
            self.client.get(url)
        };

        let mut resp = req
            .send()
            .await
            .map_err(|e| format!("Download connection failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Download returned HTTP {} ({url})", resp.status()));
        }

        let total_bytes = resp.content_length();
        on_progress(DownloadProgress {
            key: key.to_string(),
            downloaded_bytes: 0,
            total_bytes,
            phase: "downloading".to_string(),
        });

        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Failed creating {}: {e}", part_path.display()))?;
        let mut hasher = Sha256::new();
        let mut downloaded_bytes: u64 = 0;

        let stream_res: Result<(), String> = async {
            while let Some(chunk) = resp
                .chunk()
                .await
                .map_err(|e| format!("Network stream interrupted: {e}"))?
            {
                if self.cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Download cancelled by user.".to_string());
                }
                file.write_all(&chunk)
                    .await
                    .map_err(|e| format!("Disk write error: {e}"))?;
                hasher.update(&chunk);
                downloaded_bytes += chunk.len() as u64;
                on_progress(DownloadProgress {
                    key: key.to_string(),
                    downloaded_bytes,
                    total_bytes,
                    phase: "downloading".to_string(),
                });
            }
            file.flush()
                .await
                .map_err(|e| format!("Disk flush error: {e}"))?;
            Ok(())
        }
        .await;

        drop(file);

        if let Err(e) = stream_res {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(e);
        }

        if let Some(exp) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
            on_progress(DownloadProgress {
                key: key.to_string(),
                downloaded_bytes,
                total_bytes,
                phase: "verifying".to_string(),
            });
            let digest = hasher.finalize();
            let mut actual = String::with_capacity(64);
            for b in digest {
                use std::fmt::Write;
                let _ = write!(actual, "{b:02x}");
            }
            if !actual.eq_ignore_ascii_case(exp) {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!(
                    "SHA-256 verification failed for {key}: expected {exp}, got {actual}"
                ));
            }
        }

        if dest_path.exists() {
            let backup_old = dest_path.with_file_name(format!(
                "{}.old",
                dest_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("download.bin")
            ));
            let _ = tokio::fs::remove_file(&backup_old).await;
            tokio::fs::rename(dest_path, &backup_old)
                .await
                .map_err(|e| format!("Failed rotating existing file {}: {e}", dest_path.display()))?;
            if let Err(e) = tokio::fs::rename(&part_path, dest_path).await {
                let _ = tokio::fs::rename(&backup_old, dest_path).await;
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!("Failed finalizing download {}: {e}", dest_path.display()));
            }
            let _ = tokio::fs::remove_file(&backup_old).await;
        } else if let Err(e) = tokio::fs::rename(&part_path, dest_path).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Failed finalizing download {}: {e}", dest_path.display()));
        }

        on_progress(DownloadProgress {
            key: key.to_string(),
            downloaded_bytes,
            total_bytes,
            phase: "done".to_string(),
        });

        Ok(dest_path.to_path_buf())
    }
}

pub fn validate_ticket_vt_gate(
    ticket: &ModDownloadTicket,
    allow_unverified_vt: bool,
) -> Result<(), String> {
    let status = ticket.vt_status.as_deref().unwrap_or("UNKNOWN");
    let is_clean = status.eq_ignore_ascii_case("CLEAN") && ticket.vt_positives == 0;
    if !is_clean && !allow_unverified_vt {
        return Err(format!(
            "VT_CONFIRM_REQUIRED:{}:{}/{}",
            status, ticket.vt_positives, ticket.vt_total
        ));
    }
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_api() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock");
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { break };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let has_key = req
                        .lines()
                        .any(|l| l.to_ascii_lowercase().starts_with("x-api-key: test_key_123"));

                    let (status, content_type, body): (&str, &str, Vec<u8>) =
                        if first_line.starts_with("GET /api/v1/mods?") || first_line.starts_with("GET /api/v1/mods ") {
                            if !has_key {
                                ("401 Unauthorized", "application/json", br#"{"ok":false}"#.to_vec())
                            } else {
                                (
                                    "200 OK",
                                    "application/json",
                                    br#"{"ok":true,"page":1,"limit":20,"total":1,"total_pages":1,"mods":[{"id":173,"slug":"true-kbm","title":"True KBM","category":{"slug":"scripts-plugins","name":"Scripts"},"author":{"username":"PMex","verified":true}}]}"#.to_vec(),
                                )
                            }
                        } else if first_line.starts_with("GET /api/v1/mods/true-kbm ") {
                            (
                                "200 OK",
                                "application/json",
                                br###"{"ok":true,"mod":{"id":173,"slug":"true-kbm","title":"True KBM","description_markdown":"## Hello","category":{"slug":"scripts-plugins","name":"Scripts"},"author":{"username":"PMex","verified":true},"versions":[]}}"###.to_vec(),
                            )
                        } else if first_line.starts_with("GET /launcher/forks.json") {
                            ("404 Not Found", "application/json", br#"{"error":"not found"}"#.to_vec())
                        } else if first_line.starts_with("GET /files/mod.zip") {
                            ("200 OK", "application/octet-stream", b"GTA6REPO_PAYLOAD_BYTES".to_vec())
                        } else {
                            ("404 Not Found", "text/plain", b"not found".to_vec())
                        };

                    let header = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(header.as_bytes()).await;
                    let _ = sock.write_all(&body).await;
                });
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn api_attaches_key_caches_catalog_and_falls_back_offline() {
        let server = spawn_mock_api().await;
        let tmp = std::env::temp_dir().join(format!("g6r_api_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let cache_file = tmp.join("catalog-cache.json");

        let client = Gta6RepoClient::new(&format!("{server}/api/v1"), Some("test_key_123")).unwrap();
        let list = client
            .list_mods(&ModListQuery::default(), Some(&cache_file))
            .await
            .expect("list mods");
        assert_eq!(list.total, 1);
        assert_eq!(list.mods[0].slug, "true-kbm");
        assert!(!list.from_offline_cache);
        assert!(cache_file.is_file());

        let detail = client.get_mod("true-kbm").await.expect("get mod detail");
        assert_eq!(detail.description_markdown.as_deref(), Some("## Hello"));

        // Optional endpoint returning 404 yields Ok(None)
        let opt: Option<serde_json::Value> = client
            .fetch_optional_json(&format!("{server}/launcher/forks.json"))
            .await
            .expect("optional 404");
        assert!(opt.is_none());

        // Offline fallback when port is unreachable
        let offline_client =
            Gta6RepoClient::new("http://127.0.0.1:1/api/v1", Some("test_key_123")).unwrap();
        let cached = offline_client
            .list_mods(&ModListQuery::default(), Some(&cache_file))
            .await
            .expect("offline cache fallback");
        assert_eq!(cached.mods[0].slug, "true-kbm");
        assert!(cached.from_offline_cache);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn verified_downloader_preserves_existing_file_and_deletes_part_on_sha256_mismatch() {
        let server = spawn_mock_api().await;
        let tmp = std::env::temp_dir().join(format!("g6r_dl_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let dest = tmp.join("mod.zip");
        std::fs::write(&dest, b"EXISTING_GOOD_VERSION").unwrap();

        let client = Gta6RepoClient::new(&format!("{server}/api/v1"), Some("test_key_123")).unwrap();

        // Wrong SHA-256 must fail, delete .part, and preserve EXISTING_GOOD_VERSION
        let bad = client
            .download_verified_file(
                &format!("{server}/files/mod.zip"),
                &dest,
                Some("0000000000000000000000000000000000000000000000000000000000000000"),
                "true-kbm",
                |_| {},
            )
            .await;
        assert!(bad.is_err());
        assert!(!dest.with_extension("zip.part").exists());
        assert_eq!(std::fs::read(&dest).unwrap(), b"EXISTING_GOOD_VERSION");

        // Matching uppercase SHA-256 must atomically replace dest
        let expected_upper = sha256_hex(b"GTA6REPO_PAYLOAD_BYTES").to_ascii_uppercase();
        let ok = client
            .download_verified_file(
                &format!("{server}/files/mod.zip"),
                &dest,
                Some(&expected_upper),
                "true-kbm",
                |_| {},
            )
            .await
            .expect("verified download");
        assert_eq!(ok, dest);
        assert!(!dest.with_extension("zip.part").exists());
        assert_eq!(std::fs::read(&dest).unwrap(), b"GTA6REPO_PAYLOAD_BYTES");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vt_gate_and_api_key_origin_scope_are_strictly_enforced() {
        let client = Gta6RepoClient::new("https://gta6repo.com/api/v1", Some("secret_key")).unwrap();
        assert!(client.should_attach_api_key("https://gta6repo.com/api/v1/mods/173/download"));
        assert!(!client.should_attach_api_key("https://evil.example.com/?next=https://gta6repo.com/api/v1"));
        assert!(!client.should_attach_api_key("https://codeberg.org/klkk/klk-launcher/releases"));

        let clean_ticket = ModDownloadTicket {
            ok: true,
            mod_id: 1,
            slug: "clean-mod".to_string(),
            version_id: 1,
            version: "1.0.0".to_string(),
            file_name: "clean.zip".to_string(),
            file_size_bytes: 100,
            sha256: None,
            vt_status: Some("CLEAN".to_string()),
            vt_positives: 0,
            vt_total: 67,
            url: "https://gta6repo.com/download/1".to_string(),
        };
        assert!(validate_ticket_vt_gate(&clean_ticket, false).is_ok());

        let pending_ticket = ModDownloadTicket {
            vt_status: Some("PENDING".to_string()),
            ..clean_ticket.clone()
        };
        let err = validate_ticket_vt_gate(&pending_ticket, false).unwrap_err();
        assert!(err.starts_with("VT_CONFIRM_REQUIRED:"));
        assert!(validate_ticket_vt_gate(&pending_ticket, true).is_ok());

        let flagged_ticket = ModDownloadTicket {
            vt_positives: 2,
            ..clean_ticket
        };
        assert!(validate_ticket_vt_gate(&flagged_ticket, false).is_err());
    }
}
