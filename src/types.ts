export type ConsoleMode = "series-x" | "series-s";
export type UpscalerMode =
  | "dlss-quality"
  | "dlss-balanced"
  | "dlss-performance"
  | "dlss-ultra-perf"
  | "dlaa"
  | "fsr"
  | "off";
export type RayTracingMode = "full" | "reduced" | "off";
export type GraphicsQuality = "default" | "ultra";
export type ForkFamily = "larp" | "victory";
export type ModKind = "vise-plugin" | "asi-plugin" | "staged-overlay";
export type GameRunPhase = "idle" | "starting" | "compiling-pipelines" | "running" | "exited";

export interface GameSettings {
  console: ConsoleMode;
  resolution: string;
  frame_rate: number;
  upscaler: UpscalerMode;
  dlss_preset: string;
  frame_gen: number;
  mfg_unlocker: boolean;
  ray_tracing: RayTracingMode;
  graphics: GraphicsQuality;
  stream_budget_mb: number | null;
  recording_threads: number | null;
  keyboard_enabled: boolean;
  shader_wait_full: boolean;
  skip_intro: boolean;
  fullscreen_borderless: boolean;
  depth_of_field?: boolean;
  vignette?: boolean;
  aim_vignette?: boolean;
  dark_edges?: boolean;
  heat_haze?: boolean;
  high_cpu_priority?: boolean;
  custom_launch_args?: string;
  custom_env_vars?: string;
}

export interface LauncherConfig {
  language: "tr" | "en";
  theme?: "light" | "dark";
  game_exe_path: string | null;
  selected_fork_id: string;
  shader_cache_dir: string | null;
  minimize_on_launch: boolean;
  auto_check_updates: boolean;
  api_key_override: string | null;
  forks_manifest_url: string;
  settings: GameSettings;
  telemetry_enabled?: boolean;
  auto_backup_saves_on_exit?: boolean;
  f12_screenshot_enabled?: boolean;
  discord_rpc_enabled?: boolean;
}

export interface ModCategory {
  id: number;
  slug: string;
  name: string;
  description?: string | null;
  mod_count: number;
}

export interface ModVersionSummary {
  id: number;
  version: string;
  is_latest?: boolean;
  file_name: string;
  file_size_bytes: number;
  sha256?: string | null;
  changelog_markdown?: string | null;
  vt_status?: string | null;
  vt_positives: number;
  vt_total: number;
  vt_permalink?: string | null;
  published_at?: string | null;
}

export interface ModSummary {
  id: number;
  slug: string;
  title: string;
  summary?: string | null;
  url?: string | null;
  thumbnail_url?: string | null;
  category: { id?: number; slug: string; name: string };
  author: { username: string; avatar_url?: string | null; verified: boolean; founder?: boolean };
  game_version?: string | null;
  tags: string[];
  featured: boolean;
  stats: { downloads: number; views: number; likes: number; rating_avg: number; rating_count: number };
  latest_version?: ModVersionSummary | null;
}

export interface ModRelationEntry {
  id: number;
  mod_id: number | null;
  slug: string | null;
  title: string;
  url: string | null;
  note: string | null;
}

export interface ModDetail extends ModSummary {
  description_markdown?: string | null;
  requirements?: ModRelationEntry[];
  conflicts?: ModRelationEntry[];
  versions: ModVersionSummary[];
}

export interface CollectionSummary {
  id: number;
  slug: string;
  title: string;
  description: string;
  cover_image_url: string | null;
  url?: string | null;
  likes_count: number;
  items_count: number;
  author: { username: string; avatar_url?: string | null; verified: boolean; founder?: boolean };
}

export interface CollectionDetailResponse {
  ok: boolean;
  collection: CollectionSummary;
  mods: ModSummary[];
}

export interface ArchivePreviewEntry {
  path: string;
  size_bytes: number;
  will_overwrite: boolean;
  is_executable: boolean;
}

export interface ArchivePreviewResult {
  file_name: string;
  total_files: number;
  total_bytes: number;
  entries: ArchivePreviewEntry[];
  overwrite_targets: string[];
  has_executables: string[];
}

export interface ModListResponse {
  ok: boolean;
  page: number;
  limit: number;
  total: number;
  total_pages: number;
  mods: ModSummary[];
  from_offline_cache: boolean;
}

export interface InstalledMod {
  mod_id: number | null;
  slug: string;
  title: string;
  version_id: number | null;
  version: string;
  author: string;
  thumbnail_url: string | null;
  sha256: string | null;
  vt_status: string | null;
  enabled: boolean;
  load_order: number;
  kind: ModKind;
  install_root: string;
  entry_dlls: string[];
  overlay_files: string[];
  config_files: string[];
  installed_at: string;
}

export interface StageConflict {
  relative_path: string;
  first_mod_slug: string;
  second_mod_slug: string;
}

export interface CrashHistoryEntry {
  timestamp_unix: number;
  fork_id: string;
  exit_code: number;
  exit_code_hex: string;
  summary: string;
  suspected_mod_title: string | null;
}

export interface DownloadsCacheInfo {
  path: string;
  total_bytes: number;
  file_count: number;
}

export interface ForkConfigFileEntry {
  label: string;
  path: string;
}

export interface ModSettingConflictAlert {
  mod_slug: string;
  mod_title: string;
  conflict_type: string;
  detail: string;
}

export interface ForkCatalogEntry {
  id: string;
  category?: string | null;
  name: string;
  description: string;
  gpu_vendor: string;
  family: ForkFamily;
  latest_version: string;
  download_url: string | null;
  asset_is_zip: boolean;
  download_size_bytes: number | null;
  sha256: string | null;
  installed_version: string | null;
  exe_path: string | null;
  is_local_linked: boolean;
  is_installed: boolean;
  update_available: boolean;
  disk_usage_bytes?: number | null;
  last_used_epoch_secs?: number | null;
}

export interface InstalledForkRecord {
  id: string;
  name: string;
  version: string;
  family: ForkFamily;
  gpu_vendor: string;
  root_dir: string;
  bin_dir: string;
  exe_path: string;
  is_local_linked: boolean;
}

export interface GameStatusEvent {
  phase: GameRunPhase;
  fork_id: string;
  pid: number | null;
  exit_code: number | null;
  diagnostic: string | null;
}

export interface DownloadProgress {
  key: string;
  downloaded_bytes: number;
  total_bytes: number | null;
  phase: string;
}

export interface SaveLocationInfo {
  source_id: string;
  label: string;
  path: string;
  exists: boolean;
  file_count: number;
  last_modified: string | null;
}

export interface SaveBackupEntry {
  id: string;
  label: string;
  created_at: string;
  path: string;
  file_count: number;
  is_auto?: boolean;
  created_unix?: number | null;
}

export interface PlaytimeState {
  total_seconds: number;
  per_fork_seconds: Record<string, number>;
  sessions_count: number;
  last_played_at: number | null;
  last_session_seconds: number;
}

export interface AccountUser {
  id: number;
  username: string;
  avatar_url: string | null;
  role: string;
  verified: boolean;
  founder: boolean;
  supporter: boolean;
}

export interface AccountSyncState {
  user: AccountUser;
  liked_mod_ids: number[];
  watched_mod_ids: number[];
  favorites_count: number;
  unread_notifications_count?: number;
  ratings: Record<string, number>;
}

export interface AccountNotification {
  id: number;
  type: string;
  title: string;
  body: string | null;
  link_url: string;
  full_url: string;
  mod_slug: string | null;
  is_read: boolean;
  created_at: string | null;
}

export interface NotificationsListResponse {
  ok: boolean;
  unread_count: number;
  notifications: AccountNotification[];
}

export interface NotificationsReadResponse {
  ok: boolean;
  unread_count: number;
}

export interface BugReportSubmitResponse {
  ok: boolean;
  bug_id: number;
  mod_id: number;
  slug: string;
  url: string;
}

export interface SetupModRef {
  slug: string;
  title: string;
  version: string;
  version_id: number | null;
  enabled: boolean;
  load_order: number;
}

export interface SetupBackupManifest {
  format_version: number;
  exported_unix: number;
  launcher_version: string;
  repo_mods: SetupModRef[];
  save_sources: string[];
  total_save_files: number;
}

export interface SetupRestoreSummary {
  restored_save_files: number;
  restored_profiles: number;
  restored_mod_configs: number;
  missing_repo_mods: SetupModRef[];
}

export interface ModLikeToggleResponse {
  ok: boolean;
  mod_id: number;
  slug: string;
  liked: boolean;
  likes_count: number;
}

export interface ModWatchToggleResponse {
  ok: boolean;
  mod_id: number;
  slug: string;
  watched: boolean;
}

export interface ModRateResponse {
  ok: boolean;
  mod_id: number;
  slug: string;
  user_rating: number;
  rating_avg: number;
  rating_count: number;
}

export interface ModProfile {
  id: string;
  name: string;
  enabled_slugs: string[];
  ordered_slugs: string[];
  created_unix: number;
}

export interface ModProfilesState {
  active_profile_id: string | null;
  profiles: ModProfile[];
}

export interface ShaderCacheForkStat {
  fork_id: string;
  bytes: number;
  file_count: number;
}

export interface ShaderCacheInfo {
  root_path: string;
  is_custom: boolean;
  total_bytes: number;
  file_count: number;
  per_fork: ShaderCacheForkStat[];
}

export interface ShaderCacheCleanResult {
  freed_bytes: number;
  removed_files: number;
}

export interface CrashDiagnosis {
  exit_code: number;
  exit_code_hex: string;
  fork_id: string;
  summary: string;
  suspected_mod_slug: string | null;
  suspected_mod_title: string | null;
  suspect_reason: string | null;
  suggest_fix_gpu: boolean;
  suggest_clear_shader_cache: boolean;
}

export type CheckStatus = "ok" | "warn" | "error";

export interface PreflightCheckItem {
  id: string;
  status: CheckStatus;
  detail: string;
  fix_action: string | null;
}

export interface PreflightReport {
  ok_count: number;
  warn_count: number;
  error_count: number;
  checks: PreflightCheckItem[];
}

export interface LauncherDirectories {
  mods_vault_dir: string;
  forks_dir: string;
  screenshots_dir: string;
  logs_dir: string;
  save_backups_dir: string;
  roaming_dir: string;
}

export interface ScreenshotEntry {
  file_name: string;
  path: string;
  size_bytes: number;
  width: number;
  height: number;
  created_unix: number;
}

export interface KeyBindingRow {
  output: string;
  keys: string;
  is_setting: boolean;
}

export type GpuFilter = "all" | "nvidia" | "amd";

export interface DetectedGpuInfo {
  vendor: string;
  name: string;
  driver_version?: string | null;
  vram_bytes?: number | null;
}

export interface ForkRecommendation {
  text: string;
  fork_id?: string | null;
}

export type RuntimeVerifyState =
  | "verified"
  | "custom"
  | "cached-only"
  | "missing";

export interface RuntimeComponentStatus {
  id: string;
  title: string;
  badge: string;
  folder_display: string;
  target_folder_path: string;
  description: string;
  primary_dll_name: string;
  state: RuntimeVerifyState;
  cached_verified: boolean;
}

export interface RuntimesOverview {
  fork_id: string | null;
  fork_name: string | null;
  target_bin_dir: string;
  shared_cache_dir: string;
  verified_count: number;
  installed_count: number;
  cached_count: number;
  total_count: number;
  components: RuntimeComponentStatus[];
}

export interface BootstrapResponse {
  launcher_version: string;
  config: LauncherConfig;
  installed_mods: InstalledMod[];
  conflicts: StageConflict[];
  game_status: GameStatusEvent;
  detected_gpu?: DetectedGpuInfo | null;
  playtime?: PlaytimeState;
  session_started_unix?: number | null;
  mod_profiles?: ModProfilesState;
  discord_connected?: boolean;
}

export type DeepLinkAction =
  | { kind: "install-mod"; slug: string; version_id: number | null }
  | { kind: "open-mod"; slug: string }
  | { kind: "auth-callback"; code: string }
  | { kind: "install-collection"; slug: string };

export interface CoopModItem {
  slug: string;
  title: string;
  version: string;
  version_id?: number | null;
  sha256?: string | null;
}

export interface CoopLocalManifest {
  fork_id: string;
  fork_version: string;
  mods: CoopModItem[];
  has_menyoo: boolean;
  fingerprint: string;
}

export interface CoopRelayInfo {
  host: string;
  port: number;
  stun_port: number;
  upstream_running?: boolean | null;
  gate_running?: boolean | null;
}

export interface CoopLobby {
  id: number;
  room_code: string;
  title: string;
  host_user_id: number;
  host_username: string;
  fork_id: string;
  fork_version: string;
  mods_manifest: CoopModItem[];
  mods_fingerprint: string;
  max_players: number;
  current_players: number;
  is_public: boolean;
  require_fork_match?: boolean;
  in_game_code?: string;
  status: string;
  relay: CoopRelayInfo;
  last_heartbeat_at?: string | null;
  created_at?: string | null;
}

export interface CoopVersionMismatch {
  slug: string;
  title: string;
  required_version: string;
  required_version_id?: number | null;
  required_sha256?: string | null;
  current_version: string;
}

export interface CoopForkMismatch {
  required_fork_id: string;
  required_fork_version: string;
  current_fork_id: string;
  current_fork_version: string;
}

export interface CoopEnvDiff {
  compatible: boolean;
  fork_mismatch?: CoopForkMismatch | null;
  missing_mods: CoopModItem[];
  version_mismatches: CoopVersionMismatch[];
  extra_mods: CoopModItem[];
}

export interface GameServer {
  id: string;
  name: string;
  description: string;
  tags: string[];
  players: number;
  max_players: number;
  whitelisted: boolean;
}

export interface ServerListResponse {
  servers: GameServer[];
  installed: boolean;
}

export interface CoopStatusResponse {
  ok: boolean;
  relay: CoopRelayInfo;
  open_lobbies_count: number;
  required_coop_mod_slug: string;
}

export interface CoopLobbiesResponse {
  ok: boolean;
  relay: CoopRelayInfo;
  lobbies: CoopLobby[];
}

export interface CoopJoinResult {
  ok: boolean;
  code?: string | null;
  error?: string | null;
  lobby?: CoopLobby | null;
  relay?: CoopRelayInfo | null;
  diff?: CoopEnvDiff | null;
}

export interface CoopPingResult {
  ok: boolean;
  rtt_ms?: number | null;
  error?: string | null;
}
