import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AccountSyncState,
  ArchivePreviewResult,
  BootstrapResponse,
  BugReportSubmitResponse,
  CollectionDetailResponse,
  CollectionSummary,
  CrashDiagnosis,
  CrashHistoryEntry,
  DeepLinkAction,
  DownloadsCacheInfo,
  ForkCatalogEntry,
  ForkConfigFileEntry,
  ForkRecommendation,
  GameStatusEvent,
  InstalledForkRecord,
  InstalledMod,
  KeyBindingRow,
  LauncherConfig,
  LauncherDirectories,
  ModCategory,
  ModDetail,
  ModLikeToggleResponse,
  ModListResponse,
  ModProfilesState,
  ModRateResponse,
  ModSettingConflictAlert,
  ModWatchToggleResponse,
  NotificationsListResponse,
  NotificationsReadResponse,
  PlaytimeState,
  PreflightReport,
  RuntimesOverview,
  SaveBackupEntry,
  SaveLocationInfo,
  ScreenshotEntry,
  SetupBackupManifest,
  SetupRestoreSummary,
  ShaderCacheCleanResult,
  ShaderCacheInfo,
  StageConflict,
} from "../types";

export interface ApplyProfileResult {
  profiles: ModProfilesState;
  overview: ModsOverview;
}

export interface ModsOverview {
  mods: InstalledMod[];
  conflicts: StageConflict[];
}

export interface SavesOverview {
  locations: SaveLocationInfo[];
  backups: SaveBackupEntry[];
}

export interface LogsSnapshot {
  game_lines: string[];
  loader_log: string;
  status: GameStatusEvent;
}

export interface ModRuntimeLogFile {
  name: string;
  relative_path: string;
  size_bytes: number;
  tail_lines: string[];
}

export interface LauncherUpdateInfo {
  latest_version: string;
  download_url: string;
  sha256?: string | null;
  notes: string | null;
  update_available: boolean;
}

export const api = {
  getBootstrap: () => invoke<BootstrapResponse>("get_bootstrap_state"),
  consumePendingDeepLink: () => invoke<DeepLinkAction | null>("consume_pending_deep_link"),
  saveConfig: (newConfig: LauncherConfig) =>
    invoke<LauncherConfig>("save_launcher_config", { newConfig }),
  checkLauncherUpdate: () => invoke<LauncherUpdateInfo | null>("check_launcher_update"),
  applyLauncherUpdate: (downloadUrl: string, expectedSha256?: string | null) =>
    invoke<void>("apply_launcher_update", {
      downloadUrl,
      expectedSha256: expectedSha256 ?? null,
    }),

  listForks: () => invoke<ForkCatalogEntry[]>("list_fork_catalog"),
  downloadFork: (forkId: string) =>
    invoke<InstalledForkRecord>("download_fork", { forkId }),
  removeFork: (forkId: string) => invoke<boolean>("remove_fork", { forkId }),
  linkLocalFork: (folderPath: string, customName?: string) =>
    invoke<InstalledForkRecord>("link_local_fork", { folderPath, customName: customName ?? null }),
  importForkZip: (
    zipPath: string,
    forkId: string,
    forkName: string,
    version: string,
    gpuVendor: string
  ) =>
    invoke<InstalledForkRecord>("import_fork_archive", {
      zipPath,
      forkId,
      forkName,
      version,
      gpuVendor,
    }),
  runVictoryHelper: (forkId: string, subcommand: string) =>
    invoke<string>("run_victory_runtime_helper", { forkId, subcommand }),
  fixGpuPreference: (forkId?: string) =>
    invoke<string[]>("fix_gpu_preference", { forkId: forkId ?? null }),
  launchGame: () => invoke<GameStatusEvent>("launch_game"),
  stopGame: () => invoke<void>("stop_game"),

  fetchCategories: () => invoke<ModCategory[]>("fetch_mod_categories"),
  fetchMods: (query: {
    q?: string;
    category?: string;
    sort?: string;
    page?: number;
    limit?: number;
  }) => invoke<ModListResponse>("fetch_mods_catalog", { query }),
  fetchModDetail: (idOrSlug: string) =>
    invoke<ModDetail>("fetch_mod_detail", { idOrSlug }),
  installRepoMod: (
    slug: string,
    versionId?: number | null,
    allowUnverifiedVt?: boolean
  ) =>
    invoke<InstalledMod>("install_repo_mod", {
      slug,
      versionId: versionId ?? null,
      allowUnverifiedVt: allowUnverifiedVt ?? false,
    }),
  previewLocalModArchive: (zipPath: string) =>
    invoke<ArchivePreviewResult>("preview_local_mod_archive", { zipPath }),
  installLocalModZip: (zipPath: string) =>
    invoke<InstalledMod>("install_local_mod_zip", { zipPath }),
  getInstalledMods: () => invoke<ModsOverview>("get_installed_mods_and_conflicts"),
  toggleMod: (slug: string, enabled: boolean) =>
    invoke<ModsOverview>("toggle_installed_mod", { slug, enabled }),
  reorderMod: (slug: string, newIndex: number) =>
    invoke<ModsOverview>("reorder_installed_mod", { slug, newIndex }),
  removeMod: (slug: string) =>
    invoke<ModsOverview>("remove_installed_mod", { slug }),
  readModConfig: (configPath: string) =>
    invoke<string>("read_mod_config_file", { configPath }),
  saveModConfig: (configPath: string, content: string) =>
    invoke<void>("save_mod_config_file", { configPath, content }),
  cleanStagingAndProtocol: () =>
    invoke<void>("clean_uninstall_staging_and_protocol"),

  listSaves: () => invoke<SavesOverview>("list_saves_and_backups"),
  backupSaves: (sourcePath: string, label: string) =>
    invoke<SaveBackupEntry>("create_save_backup", { sourcePath, label }),
  restoreSaves: (backupPath: string, targetPath: string) =>
    invoke<void>("restore_saves", { backupPath, targetPath }),
  syncSaves: (sourcePath: string, targetPath: string) =>
    invoke<number>("sync_saves", { sourcePath, targetPath }),
  exportSavesZip: (sourcePath: string, destZipPath: string) =>
    invoke<void>("export_saves_archive", { sourcePath, destZipPath }),

  getKeybindings: () => invoke<KeyBindingRow[]>("get_keybindings"),
  saveKeybindings: (rows: KeyBindingRow[]) =>
    invoke<void>("save_keybindings", { rows }),
  resetKeybindingsGtav: () =>
    invoke<KeyBindingRow[]>("reset_keybindings_gtav"),

  getRecentLogs: () => invoke<LogsSnapshot>("get_recent_logs"),
  getModRuntimeLogs: () => invoke<ModRuntimeLogFile[]>("get_mod_runtime_logs"),
  getPlaytime: () => invoke<PlaytimeState>("get_playtime_stats"),

  getAccountStatus: () => invoke<AccountSyncState | null>("get_account_status"),
  exchangeAccountCode: (code: string) =>
    invoke<AccountSyncState>("exchange_account_code", { code }),
  disconnectAccount: () => invoke<void>("disconnect_account"),
  fetchFavoriteMods: () => invoke<ModListResponse>("fetch_favorite_mods"),
  toggleModLike: (idOrSlug: string) =>
    invoke<ModLikeToggleResponse>("toggle_repo_mod_like", { idOrSlug }),
  toggleModWatch: (idOrSlug: string) =>
    invoke<ModWatchToggleResponse>("toggle_repo_mod_watch", { idOrSlug }),
  rateMod: (idOrSlug: string, rating: number) =>
    invoke<ModRateResponse>("rate_repo_mod", { idOrSlug, rating }),

  fetchCollections: () =>
    invoke<CollectionSummary[]>("fetch_collections_catalog"),
  fetchCollectionDetail: (slug: string) =>
    invoke<CollectionDetailResponse>("fetch_collection_detail", { slug }),

  getModProfiles: () => invoke<ModProfilesState>("get_mod_profiles"),
  saveModProfile: (
    name: string,
    enabledSlugs: string[],
    orderedSlugs: string[],
    profileId?: string | null
  ) =>
    invoke<ModProfilesState>("save_mod_profile", {
      name,
      enabledSlugs,
      orderedSlugs,
      profileId: profileId ?? null,
    }),
  applyModProfile: (profileId: string) =>
    invoke<ApplyProfileResult>("apply_mod_profile", { profileId }),
  deleteModProfile: (profileId: string) =>
    invoke<ModProfilesState>("delete_mod_profile", { profileId }),

  getShaderCacheInfo: () => invoke<ShaderCacheInfo>("get_shader_cache_info"),
  clearShaderCache: (forkId?: string | null) =>
    invoke<ShaderCacheCleanResult>("clear_shader_cache", {
      forkId: forkId ?? null,
    }),

  getLastCrashDiagnosis: () =>
    invoke<CrashDiagnosis | null>("get_last_crash_diagnosis"),
  dismissCrashDiagnosis: () => invoke<void>("dismiss_crash_diagnosis"),

  getLauncherDirectories: () =>
    invoke<LauncherDirectories>("get_launcher_directories"),
  runPreflightCheck: () => invoke<PreflightReport>("run_preflight_check"),
  openInExplorer: (targetPath: string, selectFile?: boolean) =>
    invoke<void>("open_folder_in_explorer", {
      targetPath,
      selectFile: selectFile ?? false,
    }),

  listScreenshots: () => invoke<ScreenshotEntry[]>("list_screenshots"),
  captureScreenshotNow: () =>
    invoke<ScreenshotEntry>("capture_screenshot_now"),
  readScreenshotDataUrl: (fileName: string) =>
    invoke<string>("read_screenshot_data_url", { fileName }),
  deleteScreenshot: (fileName: string) =>
    invoke<void>("delete_screenshot", { fileName }),
  getDiscordRpcStatus: () => invoke<boolean>("get_discord_rpc_status"),

  fetchNotifications: () =>
    invoke<NotificationsListResponse>("fetch_account_notifications"),
  markNotificationsRead: (notificationId?: number | null) =>
    invoke<NotificationsReadResponse>("mark_account_notifications_read", {
      notificationId: notificationId ?? null,
    }),
  submitModBug: (
    idOrSlug: string,
    title: string,
    description: string,
    versionStr?: string | null
  ) =>
    invoke<BugReportSubmitResponse>("submit_mod_bug_report", {
      idOrSlug,
      title,
      description,
      versionStr: versionStr ?? null,
    }),

  exportFullSetupBackup: (destZipPath: string) =>
    invoke<SetupBackupManifest>("export_full_setup_backup", { destZipPath }),
  importFullSetupBackup: (zipPath: string) =>
    invoke<SetupRestoreSummary>("import_full_setup_backup", { zipPath }),

  getForkRecommendation: () =>
    invoke<ForkRecommendation | null>("get_fork_recommendation"),
  getRuntimesStatus: (forkId?: string | null) =>
    invoke<RuntimesOverview>("get_runtimes_status", {
      forkId: forkId ?? null,
    }),
  installVerifiedRuntimes: (
    forkId?: string | null,
    componentIds?: string[] | null
  ) =>
    invoke<RuntimesOverview>("install_verified_runtimes", {
      forkId: forkId ?? null,
      componentIds: componentIds ?? null,
    }),
  importRuntimeDll: (
    componentId: string,
    dllPath: string,
    forkId?: string | null
  ) =>
    invoke<RuntimesOverview>("import_runtime_dll", {
      forkId: forkId ?? null,
      componentId,
      dllPath,
    }),
  applyPcSetupFix: (action: string) =>
    invoke<string>("apply_pc_setup_fix", { action }),
  getModSettingConflicts: () =>
    invoke<ModSettingConflictAlert[]>("get_mod_setting_conflicts"),
  resolveModSettingConflicts: () =>
    invoke<LauncherConfig>("resolve_mod_setting_conflicts"),
  prewarmForkShaders: () => invoke<string>("prewarm_fork_shaders"),
  cancelPrewarmShaders: () => invoke<boolean>("cancel_prewarm_shaders"),
  cancelActiveDownload: () => invoke<void>("cancel_active_download"),
  getCrashHistory: () => invoke<CrashHistoryEntry[]>("get_crash_history"),
  clearCrashHistory: () => invoke<void>("clear_crash_history_entries"),
  getDownloadsCacheInfo: () =>
    invoke<DownloadsCacheInfo>("get_downloads_cache_info"),
  clearDownloadsCache: () =>
    invoke<ShaderCacheCleanResult>("clear_downloads_cache"),
  listForkConfigFiles: (forkId?: string | null) =>
    invoke<ForkConfigFileEntry[]>("list_fork_config_files", {
      forkId: forkId ?? null,
    }),
  readForkConfigFile: (configPath: string) =>
    invoke<string>("read_fork_config_file", { configPath }),
  saveForkConfigFile: (configPath: string, content: string) =>
    invoke<void>("save_fork_config_file", { configPath, content }),
  addDefenderExclusions: () => invoke<string>("add_defender_exclusions"),

  getCoopLocalManifest: () =>
    invoke<import("../types").CoopLocalManifest>("get_coop_local_manifest"),
  coopGetStatus: () =>
    invoke<import("../types").CoopStatusResponse>("coop_get_status"),
  coopListLobbies: () =>
    invoke<import("../types").CoopLobbiesResponse>("coop_list_lobbies"),
  coopCreateLobby: (params: {
    title: string;
    max_players?: number;
    is_public?: boolean;
    require_fork_match?: boolean;
    room_code?: string | null;
  }) =>
    invoke<import("../types").CoopJoinResult>("coop_create_lobby", {
      title: params.title,
      maxPlayers: params.max_players ?? 8,
      isPublic: params.is_public ?? true,
      requireForkMatch: params.require_fork_match ?? true,
      roomCode: params.room_code ?? null,
    }),
  coopJoinLobby: (roomCode: string) =>
    invoke<import("../types").CoopJoinResult>("coop_join_lobby", { roomCode }),
  coopHeartbeatLobby: (roomCode: string) =>
    invoke<void>("coop_heartbeat_lobby", { roomCode }),
  coopLeaveLobby: (roomCode: string) =>
    invoke<void>("coop_leave_lobby", { roomCode }),
  coopSetInGameCode: (roomCode: string, inGameCode: string) =>
    invoke<import("../types").CoopJoinResult>("coop_set_in_game_code", {
      roomCode,
      inGameCode,
    }),
  coopSyncToLobby: (lobby: import("../types").CoopLobby) =>
    invoke<import("../types").CoopLocalManifest>("coop_sync_to_lobby", { lobby }),
  coopPingRelay: (host: string, port: number) =>
    invoke<import("../types").CoopPingResult>("coop_ping_relay", { host, port }),
  listGameServers: (refresh: boolean) =>
    invoke<import("../types").ServerListResponse>("list_game_servers", { refresh }),
  joinGameServer: (id: string) => invoke<void>("join_game_server", { id }),

  pickDllFile: async (dllHintName?: string) => {
    const picked = await open({
      multiple: false,
      directory: false,
      filters: [
        {
          name: dllHintName ? `Runtime DLL (${dllHintName})` : "Windows DLL",
          extensions: ["dll"],
        },
      ],
    });
    return typeof picked === "string" ? picked : null;
  },

  pickGameExe: async () => {
    const picked = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "GTA VI Executable", extensions: ["exe"] }],
    });
    return typeof picked === "string" ? picked : null;
  },
  pickDirectory: async () => {
    const picked = await open({ multiple: false, directory: true });
    return typeof picked === "string" ? picked : null;
  },
  pickZipFile: async () => {
    const picked = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "Mod Archive / File (.zip, .7z, .rar, .asi, .dll, .luau)", extensions: ["zip", "7z", "rar", "asi", "dll", "luau", "lua"] }],
    });
    return typeof picked === "string" ? picked : null;
  },
  pickSaveZipDest: async (defaultName: string) => {
    const picked = await save({
      defaultPath: defaultName,
      filters: [{ name: "ZIP Archive", extensions: ["zip"] }],
    });
    return typeof picked === "string" ? picked : null;
  },
  openExternal: (url: string) => openUrl(url),
};
