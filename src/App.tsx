import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  Bell,
  Boxes,
  Bug,
  Camera,
  CheckCheck,
  CheckCircle2,
  ChevronDown,
  Download,
  ExternalLink,
  Gamepad2,
  Globe,
  Heart,
  KeyRound,
  Link2,
  LogOut,
  Minus,
  Moon,
  PackageCheck,
  Settings,
  Square,
  Sun,
  Terminal,
  User,
  Users,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { type LauncherUpdateInfo, api } from "./api/tauri";
import { BrandMark } from "./components/BrandMark";
import { type Lang, t } from "./i18n";
import type {
  AccountNotification,
  AccountSyncState,
  CrashDiagnosis,
  DeepLinkAction,
  DetectedGpuInfo,
  DownloadProgress,
  ForkRecommendation,
  ForkCatalogEntry,
  GameStatusEvent,
  GpuFilter,
  InstalledMod,
  LauncherConfig,
  LauncherDirectories,
  ModDetail,
  ModProfilesState,
  ModRelationEntry,
  ModSettingConflictAlert,
  PlaytimeState,
  SaveBackupEntry,
  ScreenshotEntry,
  SetupModRef,
  StageConflict,
} from "./types";
import {
  filterForksByGpu,
  formatBytes,
  groupForksByCategory,
  pickPreferredForkInGroup,
  resolveInitialGpuFilter,
} from "./utils/modHelpers";
import { GalleryView } from "./views/GalleryView";
import { CoopView } from "./views/CoopView";
import { ServersView } from "./views/ServersView";
import { HomeView } from "./views/HomeView";
import { LogsView } from "./views/LogsView";
import { ModHubView } from "./views/ModHubView";
import { MyModsView } from "./views/MyModsView";
import { SavesKeysView } from "./views/SavesKeysView";
import { SettingsView } from "./views/SettingsView";

type TabId = "home" | "modhub" | "mymods" | "coop" | "servers" | "settings" | "saves" | "gallery" | "logs";
export interface ModUpdateEntry {
  latestVersion: string;
  latestVersionId: number;
}

try {
  if (typeof document !== "undefined" && typeof localStorage !== "undefined") {
    const savedTheme = localStorage.getItem("gta6repo_theme");
    if (savedTheme === "dark" || savedTheme === "light") {
      document.documentElement.dataset.theme = savedTheme;
    }
  }
} catch {
  // ignore
}

export function App() {
  const [tab, setTab] = useState<TabId>("home");
  const [version, setVersion] = useState("1.0.4");
  const [config, setConfig] = useState<LauncherConfig | null>(null);
  const [forks, setForks] = useState<ForkCatalogEntry[]>([]);
  const [detectedGpu, setDetectedGpu] = useState<DetectedGpuInfo | null>(null);
  const [gpuFilter, setGpuFilter] = useState<GpuFilter>("all");
  const [installedMods, setInstalledMods] = useState<InstalledMod[]>([]);
  const [conflicts, setConflicts] = useState<StageConflict[]>([]);
  const [gameStatus, setGameStatus] = useState<GameStatusEvent>({
    phase: "idle",
    fork_id: "gimzzy-larp",
    pid: null,
    exit_code: null,
    diagnostic: null,
  });
  const [activeDownload, setActiveDownload] = useState<DownloadProgress | null>(
    null
  );
  const [liveLines, setLiveLines] = useState<string[]>([]);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [installingSlug, setInstallingSlug] = useState<string | null>(null);
  const [deepLinkOpenSlug, setDeepLinkOpenSlug] = useState<string | null>(null);
  const [updateBanner, setUpdateBanner] = useState<LauncherUpdateInfo | null>(
    null
  );
  const [toasts, setToasts] = useState<
    { id: number; msg: string; isError: boolean }[]
  >([]);
  const toastSeqRef = useRef(1);
  const [showAccountPopover, setShowAccountPopover] = useState(false);
  const [vtConfirmPrompt, setVtConfirmPrompt] = useState<{
    slug: string;
    versionId?: number | null;
    vtDetail: string;
  } | null>(null);
  const [modUpdates, setModUpdates] = useState<Record<string, ModUpdateEntry>>({});
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [updatingLauncher, setUpdatingLauncher] = useState(false);
  const [playtime, setPlaytime] = useState<PlaytimeState>({
    total_seconds: 0,
    per_fork_seconds: {},
    sessions_count: 0,
    last_played_at: null,
    last_session_seconds: 0,
  });
  const [sessionStartUnix, setSessionStartUnix] = useState<number | null>(null);
  const [liveSessionSeconds, setLiveSessionSeconds] = useState<number>(0);
  const [account, setAccount] = useState<AccountSyncState | null>(null);
  const [pastedCode, setPastedCode] = useState("");
  const [linkingAccount, setLinkingAccount] = useState(false);
  const [openFavoritesRequested, setOpenFavoritesRequested] = useState(false);
  const [modProfiles, setModProfiles] = useState<ModProfilesState>({
    active_profile_id: null,
    profiles: [],
  });
  const [crashDiagnosis, setCrashDiagnosis] = useState<CrashDiagnosis | null>(
    null
  );
  const [deepLinkCollectionSlug, setDeepLinkCollectionSlug] = useState<
    string | null
  >(null);
  const [installingPack, setInstallingPack] = useState(false);
  const [launcherDirs, setLauncherDirs] = useState<LauncherDirectories | null>(
    null
  );
  const [screenshotsCount, setScreenshotsCount] = useState<number>(0);
  const [discordConnected, setDiscordConnected] = useState<boolean>(false);
  const [forkRecommendation, setForkRecommendation] =
    useState<ForkRecommendation | null>(null);
  const [settingConflicts, setSettingConflicts] = useState<
    ModSettingConflictAlert[]
  >([]);
  const [showNotifsPopover, setShowNotifsPopover] = useState(false);
  const [notifications, setNotifications] = useState<AccountNotification[]>([]);
  const [unreadNotifs, setUnreadNotifs] = useState<number>(0);
  const [isOffline, setIsOffline] = useState<boolean>(() =>
    typeof navigator !== "undefined" ? !navigator.onLine : false
  );

  useEffect(() => {
    const goOffline = () => setIsOffline(true);
    const goOnline = () => {
      setIsOffline(false);
      refreshForks().catch(() => {});
    };
    window.addEventListener("offline", goOffline);
    window.addEventListener("online", goOnline);
    return () => {
      window.removeEventListener("offline", goOffline);
      window.removeEventListener("online", goOnline);
    };
  }, []);
  const [bugModal, setBugModal] = useState<{
    slug: string;
    modTitle: string;
    versionStr: string;
    title: string;
    description: string;
  } | null>(null);
  const [submittingBug, setSubmittingBug] = useState(false);
  const [missingSetupMods, setMissingSetupMods] = useState<SetupModRef[] | null>(
    null
  );
  const [depPrompt, setDepPrompt] = useState<{
    targetMod: ModDetail;
    versionId?: number | null;
    missingReqs: ModRelationEntry[];
    activeConflicts: ModRelationEntry[];
    installDeps: boolean;
    disableConflicts: boolean;
  } | null>(null);

  const dismissToast = (id: number) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  };

  const showToast = (msg: string, isError = false) => {
    const id = toastSeqRef.current++;
    setToasts((prev) => [...prev.slice(-2), { id, msg, isError }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 4600);
  };

  const refreshForks = async (gpuHint?: DetectedGpuInfo | null) => {
    try {
      const list = await api.listForks();
      setForks(list);
      if (typeof navigator === "undefined" || navigator.onLine) {
        api
          .getForkRecommendation()
          .then((rec) => setForkRecommendation(rec))
          .catch(() => {});
      }
      let savedOverride: string | null = null;
      try {
        savedOverride = localStorage.getItem("gta6repo_gpu_filter");
      } catch {
        // ignore
      }
      const effectiveGpu = gpuHint !== undefined ? gpuHint : detectedGpu;
      setGpuFilter(resolveInitialGpuFilter(effectiveGpu?.vendor, list, savedOverride));
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleChangeGpuFilter = async (next: GpuFilter) => {
    setGpuFilter(next);
    try {
      localStorage.setItem("gta6repo_gpu_filter", next);
    } catch {
      // ignore
    }
    if (!config || next === "all") return;
    const matching = filterForksByGpu(forks, next);
    if (matching.length > 0 && !matching.some((f) => f.id === config.selected_fork_id)) {
      const firstGrp = groupForksByCategory(matching)[0];
      const preferred = firstGrp ? pickPreferredForkInGroup(firstGrp.forks) : matching[0];
      if (preferred) {
        const saved = await api.saveConfig({ ...config, selected_fork_id: preferred.id });
        setConfig(saved);
      }
    }
  };

  const refreshMods = async () => {
    try {
      const ov = await api.getInstalledMods();
      setInstalledMods(ov.mods);
      setConflicts(ov.conflicts);
      api
        .getModSettingConflicts()
        .then((sc) => setSettingConflicts(sc))
        .catch(() => {});
    } catch {
      // ignore
    }
  };

  const handleResolveSettingConflicts = async () => {
    try {
      const saved = await api.resolveModSettingConflicts();
      setConfig(saved);
      const sc = await api.getModSettingConflicts();
      setSettingConflicts(sc);
      showToast(
        config?.language === "en"
          ? "Settings optimized for active FrameGen overlay ✓"
          : "Ayarlar aktif mod ile uyumlu hale getirildi ✓"
      );
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleCheckModUpdates = async (
    modsList: InstalledMod[] = installedMods,
    silent = false
  ) => {
    const repoMods = modsList.filter((m) => m.slug && !m.slug.startsWith("local-"));
    if (repoMods.length === 0) {
      setModUpdates({});
      if (!silent) showToast(t(config?.language === "en" ? "en" : "tr", "upToDateMsg"));
      return;
    }
    setCheckingUpdates(true);
    try {
      const results = await Promise.allSettled(
        repoMods.map(async (m) => ({
          mod: m,
          detail: await api.fetchModDetail(m.slug),
        }))
      );
      const nextUpdates: Record<string, ModUpdateEntry> = {};
      for (const r of results) {
        if (r.status === "fulfilled") {
          const latest = r.value.detail.versions?.[0];
          const cur = r.value.mod;
          if (
            latest &&
            (latest.version !== cur.version ||
              (cur.version_id != null && latest.id !== cur.version_id))
          ) {
            nextUpdates[cur.slug] = {
              latestVersion: latest.version,
              latestVersionId: latest.id,
            };
          }
        }
      }
      setModUpdates(nextUpdates);
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      const cnt = Object.keys(nextUpdates).length;
      if (!silent) {
        showToast(
          cnt > 0
            ? `${cnt} ${t(curLang, "updatesFoundMsg")}`
            : t(curLang, "upToDateMsg")
        );
      }
    } catch (e) {
      if (!silent) showToast(String(e), true);
    } finally {
      setCheckingUpdates(false);
    }
  };

  const installSingleModDirect = async (
    slug: string,
    versionId?: number | null,
    allowUnverifiedVt = false
  ): Promise<boolean> => {
    setInstallingSlug(slug);
    setBusyAction(`mod:${slug}`);
    try {
      const installed = await api.installRepoMod(
        slug,
        versionId,
        allowUnverifiedVt
      );
      await refreshMods();
      setModUpdates((prev) => {
        if (!prev[slug]) return prev;
        const copy = { ...prev };
        delete copy[slug];
        return copy;
      });
      showToast(`${installed.title} v${installed.version} ✓`);
      return true;
    } catch (e) {
      const msg = String(e);
      if (msg.includes("VT_CONFIRM_REQUIRED:")) {
        const vtDetail = msg.split("VT_CONFIRM_REQUIRED:")[1] ?? "UNVERIFIED";
        setVtConfirmPrompt({ slug, versionId, vtDetail });
      } else {
        showToast(msg, true);
      }
      return false;
    } finally {
      setInstallingSlug(null);
      setBusyAction(null);
      setActiveDownload(null);
    }
  };

  const handleInstallMod = async (
    slug: string,
    versionId?: number | null,
    allowUnverifiedVt = false
  ) => {
    if (!allowUnverifiedVt) {
      try {
        const detail = await api.fetchModDetail(slug);
        const curMods = (await api.getInstalledMods()).mods;
        const missingReqs = (detail.requirements ?? []).filter(
          (r) =>
            r.slug &&
            r.slug !== slug &&
            !curMods.some((im) => im.slug === r.slug && im.enabled)
        );
        const activeConflicts = (detail.conflicts ?? []).filter(
          (c) =>
            c.slug && curMods.some((im) => im.slug === c.slug && im.enabled)
        );
        if (missingReqs.length > 0 || activeConflicts.length > 0) {
          setDepPrompt({
            targetMod: detail,
            versionId,
            missingReqs,
            activeConflicts,
            installDeps: true,
            disableConflicts: true,
          });
          return;
        }
      } catch {
        // Proceed with direct install if preflight lookup fails
      }
    }
    await installSingleModDirect(slug, versionId, allowUnverifiedVt);
  };

  const handleConfirmDepInstall = async () => {
    if (!depPrompt) return;
    const plan = depPrompt;
    setDepPrompt(null);

    if (plan.disableConflicts && plan.activeConflicts.length > 0) {
      for (const conf of plan.activeConflicts) {
        if (conf.slug) {
          try {
            const ov = await api.toggleMod(conf.slug, false);
            setInstalledMods(ov.mods);
            setConflicts(ov.conflicts);
          } catch {
            // ignore
          }
        }
      }
    }

    if (plan.installDeps && plan.missingReqs.length > 0) {
      const curMods = (await api.getInstalledMods()).mods;
      for (const req of plan.missingReqs) {
        if (!req.slug) continue;
        const existingDisabled = curMods.find(
          (im) => im.slug === req.slug && !im.enabled
        );
        if (existingDisabled) {
          const ov = await api.toggleMod(req.slug, true);
          setInstalledMods(ov.mods);
          setConflicts(ov.conflicts);
        } else {
          await installSingleModDirect(req.slug, null, false);
        }
      }
    }

    await installSingleModDirect(plan.targetMod.slug, plan.versionId, false);
  };

  const handleInstallCollectionPack = async (
    packTitle: string,
    slugs: string[]
  ) => {
    const cleanSlugs = Array.from(
      new Set(slugs.map((s) => s.trim().toLowerCase()).filter(Boolean))
    );
    if (cleanSlugs.length === 0) return;
    setInstallingPack(true);
    try {
      const curMods = (await api.getInstalledMods()).mods;
      const existingSlugs = new Set(curMods.map((m) => m.slug));
      for (const s of cleanSlugs) {
        if (!existingSlugs.has(s)) {
          await installSingleModDirect(s, null, false);
        }
      }
      const savedProfiles = await api.saveModProfile(
        packTitle,
        cleanSlugs,
        cleanSlugs
      );
      if (savedProfiles.active_profile_id) {
        const applied = await api.applyModProfile(savedProfiles.active_profile_id);
        setModProfiles(applied.profiles);
        setInstalledMods(applied.overview.mods);
        setConflicts(applied.overview.conflicts);
      } else {
        setModProfiles(savedProfiles);
      }
      setTab("mymods");
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      showToast(`${t(curLang, "packInstalledMsg")} ${packTitle} ✓`);
    } catch (e) {
      showToast(String(e), true);
    } finally {
      setInstallingPack(false);
    }
  };

  const handleDisableCrashSuspect = async (relaunch: boolean) => {
    if (!crashDiagnosis?.suspected_mod_slug) return;
    const slug = crashDiagnosis.suspected_mod_slug;
    try {
      const ov = await api.toggleMod(slug, false);
      setInstalledMods(ov.mods);
      setConflicts(ov.conflicts);
      await api.dismissCrashDiagnosis();
      setCrashDiagnosis(null);
      if (relaunch) {
        await handlePlayOrDownload();
      } else {
        showToast(`${slug} disabled ✓`);
      }
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleCrashClearCache = async () => {
    try {
      const fid = crashDiagnosis?.fork_id || config?.selected_fork_id || null;
      const res = await api.clearShaderCache(fid);
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      showToast(
        `${t(curLang, "cacheClearedMsg")} ${formatBytes(res.freed_bytes)}`
      );
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleCrashFixGpu = async () => {
    try {
      const updated = await api.fixGpuPreference();
      showToast(`GPU High-Performance set (${updated.length}) ✓`);
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleCopyCrashReport = async () => {
    if (!crashDiagnosis) return;
    const snap = await api.getRecentLogs().catch(() => null);
    const report = [
      `=== GTA6Repo Launcher v${version} Crash Report ===`,
      `Fork: ${crashDiagnosis.fork_id}`,
      `GPU: ${detectedGpu ? `${detectedGpu.name} (${detectedGpu.vendor})` : "unknown"}`,
      `Exit Code: ${crashDiagnosis.exit_code} (${crashDiagnosis.exit_code_hex})`,
      `Summary: ${crashDiagnosis.summary}`,
      `Suspected Mod: ${crashDiagnosis.suspected_mod_title || crashDiagnosis.suspected_mod_slug || "none"} (${crashDiagnosis.suspect_reason || "-"})`,
      "",
      "--- Loader Log ---",
      snap?.loader_log || "(empty)",
      "",
      "--- Last 25 Game Lines ---",
      ...(snap?.game_lines.slice(-25) ?? liveLines.slice(-25)),
    ].join("\n");
    await navigator.clipboard.writeText(report);
    showToast(
      config?.language === "en"
        ? "Crash report copied to clipboard."
        : "Hata raporu panoya kopyalandı."
    );
  };

  const refreshNotifications = async () => {
    try {
      const res = await api.fetchNotifications();
      setNotifications(res.notifications);
      setUnreadNotifs(res.unread_count);
    } catch {
      // ignore
    }
  };

  const handleMarkAllNotifsRead = async () => {
    try {
      const res = await api.markNotificationsRead(null);
      setUnreadNotifs(res.unread_count);
      setNotifications((prev) => prev.map((n) => ({ ...n, is_read: true })));
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleClickNotification = async (n: AccountNotification) => {
    if (!n.is_read) {
      api
        .markNotificationsRead(n.id)
        .then((res) => setUnreadNotifs(res.unread_count))
        .catch(() => {});
      setNotifications((prev) =>
        prev.map((item) =>
          item.id === n.id ? { ...item, is_read: true } : item
        )
      );
    }
    setShowNotifsPopover(false);
    if (n.mod_slug && !n.link_url.includes("tab=bugs") && !n.link_url.includes("#")) {
      setTab("modhub");
      setDeepLinkOpenSlug(n.mod_slug);
    } else {
      api.openExternal(n.full_url);
    }
  };

  const handleOpenBugReport = (
    slug: string,
    modTitle: string,
    versionStr: string,
    prefillTitle = "",
    prefillDesc = ""
  ) => {
    const curLang: Lang = config?.language === "en" ? "en" : "tr";
    if (!account) {
      showToast(t(curLang, "connectForActionMsg"), true);
      return;
    }
    setBugModal({
      slug,
      modTitle,
      versionStr,
      title: prefillTitle,
      description: prefillDesc,
    });
  };

  const handleOpenCrashBugReport = async () => {
    if (!crashDiagnosis?.suspected_mod_slug) return;
    const slug = crashDiagnosis.suspected_mod_slug;
    if (slug.startsWith("local-")) {
      showToast(
        config?.language === "en"
          ? "Local ZIP mods do not have a GTA6Repo author page."
          : "Yerel ZIP modlarının GTA6Repo üzerinde yapımcı sayfası yoktur.",
        true
      );
      return;
    }
    const inst = installedMods.find((m) => m.slug === slug);
    const snap = await api.getRecentLogs().catch(() => null);
    const prefillTitle = `Crash ${crashDiagnosis.exit_code_hex} on ${crashDiagnosis.fork_id}`;
    const prefillDesc = [
      `Launcher: v${version}`,
      `Emulator Fork: ${crashDiagnosis.fork_id}`,
      `GPU: ${detectedGpu ? `${detectedGpu.name} (${detectedGpu.vendor})` : "unknown"}`,
      `Exit Code: ${crashDiagnosis.exit_code} (${crashDiagnosis.exit_code_hex})`,
      `Diagnostic: ${crashDiagnosis.summary}`,
      "",
      "Loader Log:",
      (snap?.loader_log || "(empty)").slice(0, 1200),
    ].join("\n");
    handleOpenBugReport(
      slug,
      crashDiagnosis.suspected_mod_title || inst?.title || slug,
      inst?.version || "1.0.0",
      prefillTitle,
      prefillDesc
    );
  };

  const handleSubmitBugModal = async () => {
    if (!bugModal) return;
    setSubmittingBug(true);
    try {
      await api.submitModBug(
        bugModal.slug,
        bugModal.title,
        bugModal.description,
        bugModal.versionStr
      );
      setBugModal(null);
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      showToast(t(curLang, "bugSubmittedMsg"));
    } catch (e) {
      showToast(String(e), true);
    } finally {
      setSubmittingBug(false);
    }
  };

  const handleExportFullSetup = async () => {
    const dateTag = new Date().toISOString().slice(0, 10);
    const dest = await api.pickSaveZipDest(`GTA6Repo-FullSetup-${dateTag}.zip`);
    if (!dest) return;
    try {
      const manifest = await api.exportFullSetupBackup(dest);
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      showToast(
        `${t(curLang, "fullBackupExportedMsg")} ${manifest.repo_mods.length} mods, ${manifest.total_save_files} saves ✓`
      );
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleImportFullSetup = async () => {
    const zip = await api.pickZipFile();
    if (!zip) return;
    try {
      const summary = await api.importFullSetupBackup(zip);
      const boot = await api.getBootstrap();
      setConfig(boot.config);
      setInstalledMods(boot.installed_mods);
      setConflicts(boot.conflicts);
      if (boot.playtime) setPlaytime(boot.playtime);
      if (boot.mod_profiles) setModProfiles(boot.mod_profiles);
      const curLang: Lang = boot.config.language === "en" ? "en" : "tr";
      showToast(
        `${t(curLang, "fullBackupImportedMsg")} (${summary.restored_save_files} saves, ${summary.restored_profiles} profiles)`
      );
      if (summary.missing_repo_mods.length > 0) {
        setMissingSetupMods(summary.missing_repo_mods);
      }
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleReinstallMissingSetupMods = async () => {
    if (!missingSetupMods || missingSetupMods.length === 0) return;
    const list = [...missingSetupMods];
    setMissingSetupMods(null);
    setInstallingPack(true);
    try {
      for (const m of list) {
        const ok = await installSingleModDirect(m.slug, m.version_id, false);
        if (ok && !m.enabled) {
          const ov = await api.toggleMod(m.slug, false);
          setInstalledMods(ov.mods);
          setConflicts(ov.conflicts);
        }
      }
      await refreshMods();
      setTab("mymods");
    } finally {
      setInstallingPack(false);
    }
  };

  const handleDismissCrash = async () => {
    await api.dismissCrashDiagnosis().catch(() => {});
    setCrashDiagnosis(null);
  };

  const handleExchangeCode = async (rawCode: string) => {
    const clean = rawCode.trim();
    if (!clean) return;
    setLinkingAccount(true);
    try {
      const synced = await api.exchangeAccountCode(clean);
      setAccount(synced);
      setUnreadNotifs(synced.unread_notifications_count ?? 0);
      setShowAccountPopover(false);
      setPastedCode("");
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      showToast(`${t(curLang, "accountConnectedMsg")} @${synced.user.username} ✓`);
    } catch (e) {
      showToast(String(e), true);
    } finally {
      setLinkingAccount(false);
    }
  };

  const handleConnectAccount = () => {
    api.openExternal("https://gta6repo.com/launcher/connect");
  };

  const handleDisconnectAccount = async () => {
    try {
      await api.disconnectAccount();
      setAccount(null);
      setNotifications([]);
      setUnreadNotifs(0);
      setShowNotifsPopover(false);
      setShowAccountPopover(false);
      const curLang: Lang = config?.language === "en" ? "en" : "tr";
      showToast(t(curLang, "accountDisconnectedMsg"));
    } catch (e) {
      showToast(String(e), true);
    }
  };

  const handleDeepLink = (action: DeepLinkAction) => {
    if (action.kind === "auth-callback") {
      handleExchangeCode(action.code);
      return;
    }
    setTab("modhub");
    if (action.kind === "install-collection") {
      setDeepLinkCollectionSlug(action.slug);
      return;
    }
    if (action.kind === "install-mod") {
      setDeepLinkOpenSlug(action.slug);
      handleInstallMod(action.slug, action.version_id);
    } else if (action.kind === "open-mod") {
      setDeepLinkOpenSlug(action.slug);
    }
  };

  useEffect(() => {
    (async () => {
      try {
        const boot = await api.getBootstrap();
        setVersion(boot.launcher_version);
        setConfig(boot.config);
        setInstalledMods(boot.installed_mods);
        setConflicts(boot.conflicts);
        setGameStatus(boot.game_status);
        setDetectedGpu(boot.detected_gpu ?? null);
        if (boot.playtime) {
          setPlaytime(boot.playtime);
        }
        if (boot.session_started_unix) {
          setSessionStartUnix(boot.session_started_unix);
        }
        if (boot.mod_profiles) {
          setModProfiles(boot.mod_profiles);
        }
        setDiscordConnected(Boolean(boot.discord_connected));

        api
          .getLastCrashDiagnosis()
          .then((cd) => {
            if (cd) setCrashDiagnosis(cd);
          })
          .catch(() => {});

        api.getLauncherDirectories().then(setLauncherDirs).catch(() => {});
        api
          .listScreenshots()
          .then((list) => setScreenshotsCount(list.length))
          .catch(() => {});

        api
          .getAccountStatus()
          .then((acc) => {
            if (acc) {
              setAccount(acc);
              setUnreadNotifs(acc.unread_notifications_count ?? 0);
            }
          })
          .catch(() => {});

        const logsSnap = await api.getRecentLogs();
        setLiveLines(logsSnap.game_lines);

        refreshForks(boot.detected_gpu ?? null);
        api
          .getModSettingConflicts()
          .then((sc) => setSettingConflicts(sc))
          .catch(() => {});

        if (boot.config.auto_check_updates) {
          api
            .checkLauncherUpdate()
            .then((u) => {
              if (u?.update_available) setUpdateBanner(u);
            })
            .catch(() => {});
          if (boot.installed_mods.length > 0) {
            handleCheckModUpdates(boot.installed_mods, true).catch(() => {});
          }
        }

        const pending = await api.consumePendingDeepLink();
        if (pending) {
          handleDeepLink(pending);
        }
      } catch (e) {
        showToast(String(e), true);
      }
    })();

    const unsubs = [
      listen<DownloadProgress>("download-progress", (ev) => {
        setActiveDownload(ev.payload);
      }),
      listen<string>("game-log-line", (ev) => {
        setLiveLines((prev) =>
          prev.length > 1200 ? [...prev.slice(-1000), ev.payload] : [...prev, ev.payload]
        );
      }),
      listen<GameStatusEvent>("game-state-changed", (ev) => {
        setGameStatus(ev.payload);
        const active =
          ev.payload.phase === "starting" ||
          ev.payload.phase === "compiling-pipelines" ||
          ev.payload.phase === "running";
        if (active) {
          setSessionStartUnix((prev) => prev ?? Math.floor(Date.now() / 1000));
        } else {
          setSessionStartUnix(null);
          setLiveSessionSeconds(0);
        }
      }),
      listen<PlaytimeState>("playtime-updated", (ev) => {
        setPlaytime(ev.payload);
      }),
      listen<SaveBackupEntry>("saves-auto-backed-up", (ev) => {
        showToast(
          `Auto-Backup: ${ev.payload.id} (${ev.payload.file_count} files) ✓`
        );
      }),
      listen<CrashDiagnosis>("crash-diagnosed", (ev) => {
        setCrashDiagnosis(ev.payload);
      }),
      listen<ScreenshotEntry>("screenshot-captured", (ev) => {
        setScreenshotsCount((c) => c + 1);
        showToast(`📸 ${ev.payload.file_name} ✓`);
      }),
      listen<DeepLinkAction>("deep-link-action", (ev) => {
        handleDeepLink(ev.payload);
      }),
    ];

    return () => {
      unsubs.forEach((p) => p.then((fn) => fn()));
    };
  }, []);

  useEffect(() => {
    try {
      const cachedTheme = localStorage.getItem("gta6repo_theme");
      if (cachedTheme === "dark" || cachedTheme === "light") {
        document.documentElement.dataset.theme = cachedTheme;
      }
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    if (!config) return;
    const nextTheme = config.theme === "dark" ? "dark" : "light";
    document.documentElement.dataset.theme = nextTheme;
    try {
      localStorage.setItem("gta6repo_theme", nextTheme);
    } catch {
      // ignore
    }
  }, [config?.theme]);

  useEffect(() => {
    if (!sessionStartUnix) {
      setLiveSessionSeconds(0);
      return;
    }
    const tick = () => {
      const now = Math.floor(Date.now() / 1000);
      setLiveSessionSeconds(Math.max(0, now - sessionStartUnix));
    };
    tick();
    const iv = setInterval(tick, 1000);
    return () => clearInterval(iv);
  }, [sessionStartUnix]);

  useEffect(() => {
    const onGlobalKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (showNotifsPopover) setShowNotifsPopover(false);
      if (showAccountPopover) setShowAccountPopover(false);
      if (bugModal && !submittingBug) setBugModal(null);
      if (depPrompt) setDepPrompt(null);
      if (vtConfirmPrompt) setVtConfirmPrompt(null);
      if (missingSetupMods && !installingPack) setMissingSetupMods(null);
    };
    window.addEventListener("keydown", onGlobalKey);
    return () => window.removeEventListener("keydown", onGlobalKey);
  }, [
    showNotifsPopover,
    showAccountPopover,
    bugModal,
    submittingBug,
    depPrompt,
    vtConfirmPrompt,
    missingSetupMods,
    installingPack,
  ]);

  useEffect(() => {
    if (!account) return;
    refreshNotifications();
    const iv = setInterval(refreshNotifications, 2 * 60 * 1000);
    return () => clearInterval(iv);
  }, [account?.user.id]);

  useEffect(() => {
    const pollDiscord = () => {
      api
        .getDiscordRpcStatus()
        .then(setDiscordConnected)
        .catch(() => {});
    };
    const fastTimer = setTimeout(pollDiscord, 1800);
    const iv = setInterval(pollDiscord, 10000);
    return () => {
      clearTimeout(fastTimer);
      clearInterval(iv);
    };
  }, [config?.discord_rpc_enabled]);

  useEffect(() => {
    const timer = setInterval(() => {
      refreshForks();
      if (config?.auto_check_updates) {
        api
          .checkLauncherUpdate()
          .then((u) => {
            if (u?.update_available) setUpdateBanner(u);
          })
          .catch(() => {});
      }
    }, 15 * 60 * 1000);
    return () => clearInterval(timer);
  }, [config?.auto_check_updates]);

  const handleApplyLauncherUpdate = async () => {
    if (!updateBanner || updatingLauncher) return;
    setUpdatingLauncher(true);
    try {
      await api.applyLauncherUpdate(updateBanner.download_url, updateBanner.sha256);
    } catch (e) {
      showToast(String(e), true);
      setUpdatingLauncher(false);
    }
  };

  const handleUpdateConfig = async (next: LauncherConfig) => {
    const saved = await api.saveConfig(next);
    setConfig(saved);
    api
      .getModSettingConflicts()
      .then((sc) => setSettingConflicts(sc))
      .catch(() => {});
  };

  const handleDownloadFork = async (forkId: string) => {
    setBusyAction(`fork:${forkId}`);
    try {
      const rec = await api.downloadFork(forkId);
      await refreshForks();
      showToast(`${rec.name} v${rec.version} ✓`);
    } catch (e) {
      showToast(String(e), true);
    } finally {
      setBusyAction(null);
      setActiveDownload(null);
    }
  };

  const handlePlayOrDownload = async () => {
    if (!config) return;
    if (!config.game_exe_path) {
      const picked = await api.pickGameExe();
      if (!picked) return;
      const updated = await api.saveConfig({ ...config, game_exe_path: picked });
      setConfig(updated);
    }

    const fork = forks.find((f) => f.id === config.selected_fork_id);
    if (fork && !fork.is_installed) {
      if (!fork.download_url) {
        showToast(
          config.language === "tr"
            ? "Bu fork için yerel klasör veya .ZIP seçin."
            : "Please link a local folder or import a .ZIP for this fork.",
          true
        );
        return;
      }
      setBusyAction(`fork:${fork.id}`);
      try {
        await api.downloadFork(fork.id);
        await refreshForks();
      } catch (e) {
        setBusyAction(null);
        setActiveDownload(null);
        showToast(String(e), true);
        return;
      }
      setBusyAction(null);
      setActiveDownload(null);
    }

    setBusyAction("launch");
    try {
      const st = await api.launchGame();
      setGameStatus(st);
    } catch (e) {
      showToast(String(e), true);
    } finally {
      setBusyAction(null);
    }
  };

  const handleStopGame = async () => {
    try {
      await api.stopGame();
    } catch (e) {
      showToast(String(e), true);
    }
  };

  if (!config) {
    return (
      <div className="flex h-screen items-center justify-center bg-[#F9F7FC] text-xs font-medium text-[#5B546B]">
        GTA6Repo Launcher...
      </div>
    );
  }

  const lang: Lang = config.language === "en" ? "en" : "tr";
  const isDark = config.theme === "dark";
  const win = getCurrentWindow();
  const updateCount = Object.keys(modUpdates).length;

  const navItems: {
    id: TabId;
    label: string;
    icon: React.ReactNode;
    badge?: number;
    badgeAccent?: boolean;
  }[] = [
    { id: "home", label: t(lang, "navHome"), icon: <Gamepad2 className="h-4 w-4" /> },
    { id: "modhub", label: t(lang, "navModHub"), icon: <Boxes className="h-4 w-4" /> },
    {
      id: "mymods",
      label: t(lang, "navMyMods"),
      icon: <PackageCheck className="h-4 w-4" />,
      badge: updateCount > 0 ? updateCount : installedMods.length || undefined,
      badgeAccent: updateCount > 0,
    },
    { id: "coop", label: "Co-Op (Test)", icon: <Users className="h-4 w-4" /> },
    { id: "servers", label: t(lang, "navServers"), icon: <Globe className="h-4 w-4" /> },
    { id: "settings", label: t(lang, "navSettings"), icon: <Settings className="h-4 w-4" /> },
    { id: "saves", label: t(lang, "navSavesKeys"), icon: <KeyRound className="h-4 w-4" /> },
    {
      id: "gallery",
      label: t(lang, "navGallery"),
      icon: <Camera className="h-4 w-4" />,
      badge: screenshotsCount > 0 ? screenshotsCount : undefined,
    },
    { id: "logs", label: t(lang, "navLogs"), icon: <Terminal className="h-4 w-4" /> },
  ];

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden border border-[#EAE3F4] bg-[#F9F7FC] text-[#14111D]">
      {/* Custom Frameless Titlebar */}
      <header
        data-tauri-drag-region
        className="flex h-11 shrink-0 items-center justify-between border-b border-[#EAE3F4] bg-white/95 px-4"
      >
        <div data-tauri-drag-region className="flex items-center gap-2.5">
          <BrandMark size={24} />
          <span data-tauri-drag-region className="text-xs font-extrabold tracking-wider text-[#14111D]">
            GTA6<span className="text-[#E11D64]">REPO</span>{" "}
            <span className="font-medium text-[#7C7386]">LAUNCHER v{version}</span>
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          {isOffline && (
            <button
              type="button"
              onClick={() => {
                if (typeof navigator !== "undefined" && navigator.onLine) {
                  setIsOffline(false);
                  refreshForks().catch(() => {});
                } else {
                  showToast(
                    lang === "tr"
                      ? "İnternet bağlantısı yok — Yerel Offline Mod aktif."
                      : "No internet connection — Offline Mode active.",
                    true
                  );
                }
              }}
              className="inline-flex items-center gap-1.5 rounded-md border border-amber-300 bg-amber-50 px-2.5 py-1 text-[11px] font-extrabold text-amber-800 hover:bg-amber-100 cursor-pointer"
              title={
                lang === "tr"
                  ? "Çevrimdışı Mod: Yerel forklar ve kurulu modlar gecikmesiz çalışıyor."
                  : "Offline Mode: Local forks and installed mods work without network delay."
              }
            >
              <span className="h-2 w-2 rounded-full bg-amber-500" />
              <span>{lang === "tr" ? "Offline Mod" : "Offline Mode"}</span>
            </button>
          )}
          {/* GTA6Repo Account Header Chip & Popover */}
          <div className="relative">
            {account ? (
              <button
                onClick={() => {
                  setShowNotifsPopover(false);
                  setShowAccountPopover((v) => !v);
                }}
                className="inline-flex items-center gap-1.5 rounded-md border border-[#FBCFE8] bg-[#FCE7F3]/75 px-2.5 py-1 text-[11px] font-bold text-[#BE1250] hover:bg-[#FCE7F3] cursor-pointer"
              >
                <span className="flex h-4 w-4 items-center justify-center rounded-full bg-[#E11D64] text-[9px] font-extrabold text-white">
                  {account.user.username.slice(0, 1).toUpperCase()}
                </span>
                <span className="max-w-[120px] truncate">@{account.user.username}</span>
                {account.user.verified && (
                  <CheckCircle2 className="h-3 w-3 shrink-0 text-[#0D9488]" />
                )}
                <ChevronDown className="h-3 w-3 opacity-75" />
              </button>
            ) : (
              <button
                onClick={() => {
                  setShowNotifsPopover(false);
                  setShowAccountPopover((v) => !v);
                }}
                className="inline-flex items-center gap-1.5 rounded-md border border-[#FBCFE8] bg-[#FCE7F3]/75 px-2.5 py-1 text-[11px] font-bold text-[#BE1250] hover:bg-[#FCE7F3] cursor-pointer"
              >
                <User className="h-3.5 w-3.5 text-[#E11D64]" />
                <span>{t(lang, "connectAccountBtn")}</span>
              </button>
            )}

            {showAccountPopover && (
              <>
                <div
                  className="fixed inset-0 z-40"
                  onClick={() => setShowAccountPopover(false)}
                />
                <div className="g6r-modal-pop absolute right-0 top-9 z-50 w-72 overflow-hidden rounded-xl border border-[#EAE3F4] bg-white p-3.5 text-xs shadow-2xl space-y-2.5">
                  {account ? (
                    <>
                      <div className="flex items-center gap-2.5 border-b border-[#EAE3F4] pb-2.5">
                        <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[#FCE7F3] text-xs font-extrabold text-[#BE1250]">
                          {account.user.username.slice(0, 1).toUpperCase()}
                        </div>
                        <div className="min-w-0 flex-1">
                          <div className="truncate font-extrabold text-[#14111D]">
                            @{account.user.username}
                            {account.user.verified && (
                              <CheckCircle2 className="ml-1 inline h-3.5 w-3.5 text-[#0D9488]" />
                            )}
                          </div>
                          <div className="text-[10px] text-[#7C7386]">
                            GTA6Repo Synced Account
                          </div>
                        </div>
                      </div>

                      <button
                        onClick={() => {
                          setShowAccountPopover(false);
                          setOpenFavoritesRequested(true);
                          setTab("modhub");
                        }}
                        className="flex w-full items-center justify-between rounded-lg border border-[#FBCFE8] bg-[#FCE7F3]/75 px-3 py-2 font-bold text-[#BE1250] hover:bg-[#FCE7F3] cursor-pointer"
                      >
                        <span className="inline-flex items-center gap-1.5">
                          <Heart className="h-3.5 w-3.5 fill-current" />
                          {t(lang, "favoritesChip")}
                        </span>
                        <span className="rounded-full bg-white px-2 py-0.5 text-[10px] font-extrabold text-[#E11D64]">
                          {account.favorites_count}
                        </span>
                      </button>

                      <div className="flex items-center justify-between gap-2 pt-0.5">
                        <button
                          onClick={() => {
                            setShowAccountPopover(false);
                            api.openExternal(
                              `https://gta6repo.com/u/${account.user.username}`
                            );
                          }}
                          className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1.5 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                        >
                          <ExternalLink className="h-3 w-3 text-[#E11D64]" />
                          {t(lang, "accountProfileWebBtn")}
                        </button>
                        <button
                          onClick={handleDisconnectAccount}
                          className="inline-flex items-center gap-1 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1.5 text-[11px] font-bold text-rose-700 hover:bg-rose-100 cursor-pointer"
                        >
                          <LogOut className="h-3 w-3" />
                          {t(lang, "disconnectAccountBtn")}
                        </button>
                      </div>
                    </>
                  ) : (
                    <>
                      <button
                        onClick={handleConnectAccount}
                        className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-[#E11D64] px-3 py-2 font-bold text-white hover:bg-[#BE1250] cursor-pointer"
                      >
                        <Link2 className="h-3.5 w-3.5" />
                        {t(lang, "connectAccountBtn")} ↗
                      </button>
                      <div className="space-y-1.5 border-t border-[#EAE3F4] pt-2">
                        <div className="text-[11px] font-semibold text-[#5B546B]">
                          {t(lang, "pasteCodeBtn")}:
                        </div>
                        <div className="flex items-center gap-1.5">
                          <input
                            value={pastedCode}
                            onChange={(e) => setPastedCode(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter" && pastedCode.trim()) {
                                handleExchangeCode(pastedCode);
                              }
                            }}
                            placeholder={t(lang, "pasteCodePlaceholder")}
                            className="min-w-0 flex-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1.5 font-mono text-[11px] text-[#14111D] outline-none focus:border-[#E11D64]"
                          />
                          <button
                            disabled={linkingAccount || !pastedCode.trim()}
                            onClick={() => handleExchangeCode(pastedCode)}
                            className="rounded-lg bg-[#0D9488] px-3 py-1.5 text-[11px] font-bold text-white hover:bg-teal-700 disabled:opacity-50 cursor-pointer"
                          >
                            OK
                          </button>
                        </div>
                      </div>
                    </>
                  )}
                </div>
              </>
            )}
          </div>

          {account && (
            <div className="relative">
              <button
                onClick={() => {
                  setShowAccountPopover(false);
                  const next = !showNotifsPopover;
                  setShowNotifsPopover(next);
                  if (next) refreshNotifications();
                }}
                title={t(lang, "notificationsTitle")}
                className="relative inline-flex items-center gap-1 rounded-md border border-[#EAE3F4] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-bold text-[#4F4858] hover:border-[#D9CEEB] hover:text-[#14111D] cursor-pointer"
              >
                <Bell className="h-3.5 w-3.5 text-[#E11D64]" />
                {unreadNotifs > 0 && (
                  <span className="rounded-full bg-[#E11D64] px-1.5 py-0.2 text-[9px] font-extrabold text-white">
                    {unreadNotifs}
                  </span>
                )}
              </button>

              {showNotifsPopover && (
                <>
                  <div
                    className="fixed inset-0 z-40"
                    onClick={() => setShowNotifsPopover(false)}
                  />
                  <div className="g6r-modal-pop absolute right-0 top-9 z-50 w-80 overflow-hidden rounded-xl border border-[#EAE3F4] bg-white shadow-2xl">
                    <div className="flex items-center justify-between border-b border-[#EAE3F4] bg-[#F9F7FC] px-3.5 py-2.5 text-xs">
                      <span className="font-extrabold text-[#14111D]">
                        {t(lang, "notificationsTitle")}
                      </span>
                      {unreadNotifs > 0 && (
                        <button
                          onClick={handleMarkAllNotifsRead}
                          className="inline-flex items-center gap-1 text-[11px] font-bold text-[#E11D64] hover:underline cursor-pointer"
                        >
                          <CheckCheck className="h-3 w-3" />
                          {t(lang, "markAllReadBtn")}
                        </button>
                      )}
                    </div>
                    <div className="max-h-72 overflow-y-auto divide-y divide-[#EAE3F4]">
                      {notifications.length === 0 ? (
                        <div className="p-5 text-center text-xs text-[#7C7386]">
                          {t(lang, "noNotificationsMsg")}
                        </div>
                      ) : (
                        notifications.map((n) => (
                          <button
                            key={n.id}
                            onClick={() => handleClickNotification(n)}
                            className={`flex w-full flex-col gap-0.5 px-3.5 py-2.5 text-left text-xs transition hover:bg-[#F3EEF9] cursor-pointer ${
                              n.is_read ? "bg-white" : "bg-[#FCE7F3]/35"
                            }`}
                          >
                            <div className="flex items-center gap-1.5 font-bold text-[#14111D]">
                              {!n.is_read && (
                                <span className="h-2 w-2 shrink-0 rounded-full bg-[#E11D64]" />
                              )}
                              <span className="line-clamp-1">{n.title}</span>
                            </div>
                            {n.body && (
                              <div className="line-clamp-2 text-[11px] text-[#5B546B]">
                                {n.body}
                              </div>
                            )}
                          </button>
                        ))
                      )}
                    </div>
                  </div>
                </>
              )}
            </div>
          )}

          <button
            title={t(lang, "toggleThemeTip")}
            onClick={() =>
              handleUpdateConfig({
                ...config,
                theme: isDark ? "light" : "dark",
              })
            }
            className="inline-flex items-center gap-1 rounded-md border border-[#EAE3F4] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-bold text-[#4F4858] hover:border-[#D9CEEB] hover:text-[#14111D] cursor-pointer"
          >
            {isDark ? (
              <Sun className="h-3.5 w-3.5 text-amber-400" />
            ) : (
              <Moon className="h-3.5 w-3.5 text-[#E11D64]" />
            )}
            <span>{isDark ? (lang === "tr" ? "KOYU" : "DARK") : (lang === "tr" ? "AÇIK" : "LIGHT")}</span>
          </button>
          <button
            onClick={() =>
              handleUpdateConfig({
                ...config,
                language: lang === "tr" ? "en" : "tr",
              })
            }
            className="inline-flex items-center gap-1 rounded-md border border-[#EAE3F4] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-bold text-[#4F4858] hover:border-[#D9CEEB] hover:text-[#14111D] cursor-pointer"
          >
            <Globe className="h-3 w-3 text-[#E11D64]" />
            {lang.toUpperCase()}
          </button>
          <button
            onClick={() => win.minimize()}
            className="rounded-md p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => win.toggleMaximize()}
            className="rounded-md p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
          >
            <Square className="h-3 w-3" />
          </button>
          <button
            onClick={() => win.close()}
            className="rounded-md p-1.5 text-[#5B546B] hover:bg-[#E11D64] hover:text-white cursor-pointer"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Persistent Global Download Progress Bar (Visible Across All Tabs) */}
      {activeDownload && activeDownload.phase !== "done" && (
        <div className="shrink-0 border-b border-[#FBCFE8] bg-[#FCE7F3]/75 px-4 py-1.5">
          <div className="flex items-center justify-between gap-4 text-[11px]">
            <div className="flex items-center gap-2 font-bold text-[#BE1250] min-w-0">
              <Download className="h-3.5 w-3.5 shrink-0 animate-bounce text-[#E11D64]" />
              <span className="truncate">
                {activeDownload.phase.toLowerCase().includes("extract")
                  ? t(lang, "extractingGlobalLabel")
                  : t(lang, "downloadingGlobalLabel")}
                :{" "}
                <strong className="text-[#14111D]">{activeDownload.key}</strong>
              </span>
            </div>
            <div className="flex items-center gap-3 shrink-0 font-mono text-[11px] font-bold text-[#14111D]">
              <span>
                {formatBytes(activeDownload.downloaded_bytes)}
                {activeDownload.total_bytes
                  ? ` / ${formatBytes(activeDownload.total_bytes)}`
                  : ""}
              </span>
              {activeDownload.total_bytes ? (
                <span className="rounded bg-[#E11D64] px-1.5 py-0.5 text-[10px] text-white">
                  {Math.min(
                    100,
                    Math.round(
                      (activeDownload.downloaded_bytes /
                        activeDownload.total_bytes) *
                        100
                    )
                  )}
                  %
                </span>
              ) : null}
              <button
                type="button"
                onClick={() => {
                  if (activeDownload.key === "prewarm:shaders") {
                    api.cancelPrewarmShaders().catch(() => {});
                  } else {
                    api.cancelActiveDownload().catch(() => {});
                  }
                }}
                className="inline-flex items-center gap-1 rounded-md border border-rose-200 bg-white px-2 py-0.5 text-[10px] font-bold text-rose-700 hover:bg-rose-50 cursor-pointer"
              >
                <X className="h-3 w-3" />
                {t(lang, "cancelBtn")}
              </button>
            </div>
          </div>
          <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-white/80">
            <div
              className="h-full bg-[#E11D64] transition-all duration-150"
              style={{
                width: activeDownload.total_bytes
                  ? `${Math.min(
                      100,
                      Math.round(
                        (activeDownload.downloaded_bytes /
                          activeDownload.total_bytes) *
                          100
                      )
                    )}%`
                  : "60%",
              }}
            />
          </div>
        </div>
      )}

      {updateBanner && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#FBCFE8] bg-[#FCE7F3] px-5 py-2 text-xs text-[#14111D]">
          <div className="flex flex-wrap items-center gap-2">
            <span>
              GTA6Repo Launcher <strong>v{updateBanner.latest_version}</strong>{" "}
              {lang === "tr" ? "yayında!" : "is available!"}
            </span>
            {updateBanner.notes && (
              <span className="text-[#5B546B]">— {updateBanner.notes}</span>
            )}
          </div>
          <div className="flex items-center gap-2">
            <button
              disabled={updatingLauncher}
              onClick={handleApplyLauncherUpdate}
              className="rounded-md bg-[#E11D64] px-3 py-1 font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
            >
              {updatingLauncher ? t(lang, "updatingLauncherBtn") : t(lang, "updateNowBtn")}
            </button>
            <button
              onClick={() => api.openExternal(updateBanner.download_url)}
              className="rounded-md border border-[#E2D8F0] bg-white px-2.5 py-1 font-semibold text-[#4F4858] hover:text-[#14111D] cursor-pointer"
            >
              {t(lang, "updateManualBtn")}
            </button>
          </div>
        </div>
      )}

      {/* Main Layout */}
      <div className="flex flex-1 overflow-hidden">
        {/* Sidebar */}
        <aside className="flex w-56 shrink-0 flex-col justify-between border-r border-[#EAE3F4] bg-white p-3">
          <nav className="space-y-1">
            {navItems.map((item) => {
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setTab(item.id)}
                  className={`flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-xs font-bold transition cursor-pointer ${
                    active
                      ? "border border-[#FBCFE8] bg-[#FCE7F3] text-[#BE1250]"
                      : "text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <span className={active ? "text-[#E11D64]" : ""}>{item.icon}</span>
                    {item.label}
                  </span>
                  {item.badge !== undefined && (
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                        item.badgeAccent
                          ? "bg-[#E11D64] text-white"
                          : "bg-[#F3EEF9] text-[#5B546B]"
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>

          {/* Compact Sidebar Footer: Discord + GTA6Repo Portal */}
          <div className="space-y-1.5 border-t border-[#EAE3F4] pt-2.5">
            <button
              onClick={() => api.openExternal("https://discord.gg/4QGAsj7Nj9")}
              className={`flex w-full items-center justify-between rounded-xl border px-3 py-2 text-left text-[11px] transition cursor-pointer ${
                isDark
                  ? "border-[#5865F2]/40 bg-[#5865F2]/15 text-[#C4BDD6] hover:border-[#5865F2] hover:text-white"
                  : "border-[#C7D2FE] bg-[#EEF2FF] text-[#4B5563] hover:border-[#5865F2]/60 hover:text-[#14111D]"
              }`}
            >
              <span className="flex items-center gap-2 min-w-0">
                <svg
                  viewBox="0 0 24 24"
                  fill="currentColor"
                  className="h-3.5 w-3.5 shrink-0 text-[#5865F2]"
                  aria-hidden="true"
                >
                  <path d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.74 19.74 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.041-.106 13.1 13.1 0 0 1-1.872-.892.077.077 0 0 1-.008-.128c.126-.094.252-.192.372-.291a.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.3 12.3 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.84 19.84 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.03zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
                </svg>
                <span
                  className={`truncate font-bold ${
                    isDark ? "text-[#9AA5FF]" : "text-[#4752C4]"
                  }`}
                >
                  Discord
                </span>
              </span>
              {config.discord_rpc_enabled !== false && discordConnected ? (
                <span className="inline-flex items-center gap-1 rounded-full bg-teal-500/15 px-2 py-0.5 text-[9px] font-extrabold text-[#0D9488]">
                  <span className="h-1.5 w-1.5 rounded-full bg-[#0D9488]" />
                  RPC
                </span>
              ) : (
                <span className="text-[10px] opacity-70">↗</span>
              )}
            </button>

            <button
              onClick={() => api.openExternal("https://gta6repo.com")}
              className="flex w-full items-center justify-between rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3 py-2 text-left text-[11px] text-[#5B546B] transition hover:border-[#E11D64]/40 hover:text-[#14111D] cursor-pointer"
            >
              <span className="font-bold text-[#E11D64]">gta6repo.com</span>
              <span className="text-[10px] font-medium text-[#7C7386]">
                VT v3 ↗
              </span>
            </button>
          </div>
        </aside>

        {/* Active View Content */}
        <main
          className={`flex-1 overflow-y-auto p-5 ${
            isDark
              ? "bg-gradient-to-b from-[#1E1533]/80 via-[#131020] to-[#0E0C16]"
              : "bg-gradient-to-b from-[#EFE6FA]/55 via-[#FCE7F3]/20 to-[#F9F7FC]"
          }`}
        >
          {tab === "home" && (
            <HomeView
              lang={lang}
              config={config}
              forks={forks}
              forkRecommendation={forkRecommendation}
              settingConflicts={settingConflicts}
              onResolveSettingConflicts={handleResolveSettingConflicts}
              detectedGpu={detectedGpu}
              gpuFilter={gpuFilter}
              onChangeGpuFilter={handleChangeGpuFilter}
              installedMods={installedMods}
              gameStatus={gameStatus}
              crashDiagnosis={crashDiagnosis}
              onDisableSuspect={handleDisableCrashSuspect}
              onClearShaderCache={handleCrashClearCache}
              onFixGpu={handleCrashFixGpu}
              onCopyCrashReport={handleCopyCrashReport}
              onReportCrashBug={handleOpenCrashBugReport}
              onDismissCrash={handleDismissCrash}
              playtime={playtime}
              liveSessionSeconds={liveSessionSeconds}
              activeDownload={activeDownload}
              busyAction={busyAction}
              onUpdateConfig={handleUpdateConfig}
              onDownloadFork={handleDownloadFork}
              onRefreshForks={() => refreshForks()}
              onPlayOrDownload={handlePlayOrDownload}
              onStopGame={handleStopGame}
              onNavigateTab={(next) => setTab(next)}
              onToast={showToast}
            />
          )}
          {tab === "modhub" && (
            <ModHubView
              lang={lang}
              account={account}
              openFavoritesRequested={openFavoritesRequested}
              onClearFavoritesRequest={() => setOpenFavoritesRequested(false)}
              onConnectAccount={handleConnectAccount}
              onAccountSyncMutated={(updater) =>
                setAccount((prev) => (prev ? updater(prev) : prev))
              }
              installedMods={installedMods}
              installingSlug={installingSlug}
              installingPack={installingPack}
              deepLinkOpenSlug={deepLinkOpenSlug}
              onClearDeepLinkOpen={() => setDeepLinkOpenSlug(null)}
              deepLinkCollectionSlug={deepLinkCollectionSlug}
              onClearDeepLinkCollection={() => setDeepLinkCollectionSlug(null)}
              onInstallMod={handleInstallMod}
              onInstallCollectionPack={handleInstallCollectionPack}
              onOpenBugReport={(slug, title, ver) =>
                handleOpenBugReport(slug, title, ver)
              }
              onToast={showToast}
            />
          )}
          {tab === "mymods" && (
            <MyModsView
              lang={lang}
              modsVaultDir={launcherDirs?.mods_vault_dir ?? null}
              mods={installedMods}
              conflicts={conflicts}
              settingConflicts={settingConflicts}
              onResolveSettingConflicts={handleResolveSettingConflicts}
              profilesState={modProfiles}
              onProfilesChanged={setModProfiles}
              onImportPackSlugs={handleInstallCollectionPack}
              modUpdates={modUpdates}
              checkingUpdates={checkingUpdates}
              installingSlug={installingSlug}
              onCheckUpdates={() => handleCheckModUpdates(installedMods, false)}
              onUpdateMod={(slug, versionId) => handleInstallMod(slug, versionId)}
              onModsChanged={(m, c) => {
                setInstalledMods(m);
                setConflicts(c);
              }}
              onToast={showToast}
            />
          )}
          {tab === "coop" && (
            <CoopView
              lang={lang}
              account={account}
              onStartAccountLink={() => setShowAccountPopover(true)}
              onLaunchGame={handlePlayOrDownload}
              onInstallMenyoo={() => handleInstallMod("menyoo-dx12")}
              onEnvironmentSynced={async () => {
                const boot = await api.getBootstrap();
                setConfig(boot.config);
                setInstalledMods(boot.installed_mods);
                setConflicts(boot.conflicts);
                await refreshForks();
              }}
              notify={showToast}
            />
          )}
          {tab === "servers" && (
            <ServersView
              lang={lang}
              gameRunning={["starting", "compiling-pipelines", "running"].includes(gameStatus.phase)}
              notify={showToast}
            />
          )}
          {tab === "settings" && (
            <SettingsView
              lang={lang}
              config={config}
              discordConnected={discordConnected}
              forks={forks}
              detectedGpu={detectedGpu}
              gpuFilter={gpuFilter}
              onChangeGpuFilter={handleChangeGpuFilter}
              busyAction={busyAction}
              onUpdateConfig={handleUpdateConfig}
              onDownloadFork={handleDownloadFork}
              onRefreshForks={() => refreshForks()}
              onToast={showToast}
            />
          )}
          {tab === "saves" && (
            <SavesKeysView
              lang={lang}
              config={config}
              onUpdateConfig={handleUpdateConfig}
              onExportFullSetup={handleExportFullSetup}
              onImportFullSetup={handleImportFullSetup}
              onToast={showToast}
            />
          )}
          {tab === "gallery" && (
            <GalleryView
              lang={lang}
              config={config}
              screenshotsDir={launcherDirs?.screenshots_dir ?? null}
              onUpdateConfig={handleUpdateConfig}
              onToast={showToast}
            />
          )}
          {tab === "logs" && (
            <LogsView
              lang={lang}
              logsDir={launcherDirs?.logs_dir ?? null}
              liveLines={liveLines}
              onClearLogs={() => setLiveLines([])}
              gameStatus={gameStatus}
              crashDiagnosis={crashDiagnosis}
              onDisableSuspect={handleDisableCrashSuspect}
              onClearShaderCache={handleCrashClearCache}
              onFixGpu={handleCrashFixGpu}
              onCopyCrashReport={handleCopyCrashReport}
              onReportCrashBug={handleOpenCrashBugReport}
              onDismissCrash={handleDismissCrash}
              onToast={showToast}
            />
          )}
        </main>
      </div>

      {/* Dependency & Compatibility Assistant Modal */}
      {depPrompt && (
        <div
          onClick={() => setDepPrompt(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#14111D]/45 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop w-full max-w-lg rounded-2xl border border-[#EAE3F4] bg-white p-5 space-y-4 shadow-2xl"
          >
            <div>
              <div className="text-sm font-extrabold text-[#14111D]">
                {t(lang, "depAssistantTitle")}
              </div>
              <div className="text-xs text-[#5B546B]">
                <strong className="text-[#E11D64]">{depPrompt.targetMod.title}</strong>
              </div>
            </div>

            {depPrompt.missingReqs.length > 0 && (
              <div className="rounded-xl border border-[#E2D8F0] bg-[#F9F7FC] p-3.5 space-y-2">
                <label className="flex items-center gap-2 text-xs font-bold text-[#14111D] cursor-pointer">
                  <input
                    type="checkbox"
                    checked={depPrompt.installDeps}
                    onChange={(e) =>
                      setDepPrompt((prev) =>
                        prev ? { ...prev, installDeps: e.target.checked } : prev
                      )
                    }
                    className="h-4 w-4 accent-[#E11D64]"
                  />
                  <span>
                    {t(lang, "depInstallMissingLabel")} ({depPrompt.missingReqs.length})
                  </span>
                </label>
                <ul className="pl-6 space-y-1 text-xs text-[#4F4858] list-disc">
                  {depPrompt.missingReqs.map((r) => (
                    <li key={r.id}>
                      <strong className="text-[#14111D]">{r.title}</strong>
                      {r.note ? ` — ${r.note}` : ""}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {depPrompt.activeConflicts.length > 0 && (
              <div className="rounded-xl border border-amber-200 bg-amber-50 p-3.5 space-y-2">
                <label className="flex items-center gap-2 text-xs font-bold text-amber-900 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={depPrompt.disableConflicts}
                    onChange={(e) =>
                      setDepPrompt((prev) =>
                        prev
                          ? { ...prev, disableConflicts: e.target.checked }
                          : prev
                      )
                    }
                    className="h-4 w-4 accent-amber-600"
                  />
                  <span>
                    {t(lang, "depDisableConflictsLabel")} (
                    {depPrompt.activeConflicts.length})
                  </span>
                </label>
                <ul className="pl-6 space-y-1 text-xs text-amber-800 list-disc">
                  {depPrompt.activeConflicts.map((c) => (
                    <li key={c.id}>
                      <strong>{c.title}</strong>
                      {c.note ? ` — ${c.note}` : ""}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div className="flex justify-end gap-2.5">
              <button
                onClick={() => setDepPrompt(null)}
                className="rounded-lg border border-[#EAE3F4] bg-[#F3EEF9] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                onClick={handleConfirmDepInstall}
                className="rounded-lg bg-[#E11D64] px-4 py-2 text-xs font-bold text-white hover:bg-[#BE1250] cursor-pointer"
              >
                {t(lang, "depConfirmInstallBtn")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Mod Bug Reporter Modal */}
      {bugModal && (
        <div
          onClick={() => !submittingBug && setBugModal(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#14111D]/45 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop w-full max-w-lg rounded-2xl border border-[#EAE3F4] bg-white p-5 space-y-4 shadow-2xl"
          >
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-sm font-extrabold text-[#14111D]">
                <Bug className="h-4 w-4 text-[#E11D64]" />
                <span>{t(lang, "bugModalTitle")}</span>
              </div>
              <button
                onClick={() => setBugModal(null)}
                className="rounded-lg p-1 text-[#5B546B] hover:bg-[#F3EEF9] cursor-pointer"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="text-xs text-[#5B546B]">
              Mod: <strong className="text-[#14111D]">{bugModal.modTitle}</strong>{" "}
              <span className="font-mono text-[#E11D64]">
                (v{bugModal.versionStr})
              </span>
            </div>
            <input
              value={bugModal.title}
              onChange={(e) =>
                setBugModal((prev) =>
                  prev ? { ...prev, title: e.target.value } : prev
                )
              }
              placeholder={t(lang, "bugTitlePlaceholder")}
              maxLength={180}
              className="w-full rounded-xl border border-[#E2D8F0] bg-[#F6F3FB] px-3.5 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
            <textarea
              value={bugModal.description}
              onChange={(e) =>
                setBugModal((prev) =>
                  prev ? { ...prev, description: e.target.value } : prev
                )
              }
              placeholder={t(lang, "bugDescPlaceholder")}
              rows={7}
              maxLength={3000}
              className="w-full rounded-xl border border-[#E2D8F0] bg-[#F6F3FB] p-3.5 font-mono text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
            <div className="flex justify-end gap-2.5">
              <button
                onClick={() => setBugModal(null)}
                className="rounded-lg border border-[#EAE3F4] bg-[#F3EEF9] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                disabled={
                  submittingBug ||
                  bugModal.title.trim().length < 3 ||
                  bugModal.description.trim().length < 5
                }
                onClick={handleSubmitBugModal}
                className="rounded-lg bg-[#E11D64] px-4 py-2 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
              >
                {t(lang, "bugSubmitBtn")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Missing Setup Mods Auto-Reinstall Modal */}
      {missingSetupMods && missingSetupMods.length > 0 && (
        <div
          onClick={() => !installingPack && setMissingSetupMods(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#14111D]/45 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop w-full max-w-lg rounded-2xl border border-[#DDD6FE] bg-white p-5 space-y-4 shadow-2xl"
          >
            <div className="text-sm font-extrabold text-[#14111D]">
              {t(lang, "reinstallMissingModsTitle")} ({missingSetupMods.length})
            </div>
            <p className="text-xs text-[#4F4858] leading-relaxed">
              {t(lang, "reinstallMissingModsDesc")}
            </p>
            <ul className="max-h-44 overflow-y-auto rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3 space-y-1 text-xs text-[#14111D]">
              {missingSetupMods.map((m) => (
                <li key={m.slug} className="flex items-center justify-between">
                  <span className="font-bold">{m.title}</span>
                  <span className="font-mono text-[11px] text-[#7C7386]">
                    v{m.version}
                  </span>
                </li>
              ))}
            </ul>
            <div className="flex justify-end gap-2.5">
              <button
                onClick={() => setMissingSetupMods(null)}
                className="rounded-lg border border-[#EAE3F4] bg-[#F3EEF9] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                disabled={installingPack}
                onClick={handleReinstallMissingSetupMods}
                className="rounded-lg bg-[#7C3AED] px-4 py-2 text-xs font-bold text-white hover:bg-[#6D28D9] disabled:opacity-50 cursor-pointer"
              >
                {t(lang, "reinstallNowBtn")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* VirusTotal Confirmation Gate Modal */}
      {vtConfirmPrompt && (
        <div
          onClick={() => setVtConfirmPrompt(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#14111D]/45 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop w-full max-w-md rounded-2xl border border-amber-300 bg-white p-5 space-y-4 shadow-xl"
          >
            <div className="text-sm font-bold text-amber-700">
              {lang === "tr"
                ? "VirusTotal Doğrulama Onayı Gerekli"
                : "VirusTotal Security Confirmation Required"}
            </div>
            <p className="text-xs text-[#4F4858] leading-relaxed">
              <strong className="text-[#14111D]">{vtConfirmPrompt.slug}</strong>{" "}
              {lang === "tr"
                ? `modunun VirusTotal durumu henüz CLEAN değil (${vtConfirmPrompt.vtDetail}). Yine de indirip kurmak istiyor musunuz?`
                : `has a non-CLEAN VirusTotal status (${vtConfirmPrompt.vtDetail}). Do you still want to install and enable this mod?`}
            </p>
            <div className="flex justify-end gap-2.5">
              <button
                onClick={() => setVtConfirmPrompt(null)}
                className="rounded-lg border border-[#EAE3F4] bg-[#F3EEF9] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                onClick={() => {
                  const p = vtConfirmPrompt;
                  setVtConfirmPrompt(null);
                  installSingleModDirect(p.slug, p.versionId, true);
                }}
                className="rounded-lg bg-amber-600 px-4 py-2 text-xs font-bold text-white hover:bg-amber-700 cursor-pointer"
              >
                {lang === "tr" ? "Onayla ve Kur" : "Confirm & Install"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Stacked Toast Notifications */}
      {toasts.length > 0 && (
        <div className="pointer-events-none fixed bottom-5 right-5 z-50 flex flex-col items-end gap-2">
          {toasts.map((item) => (
            <div
              key={item.id}
              className={`g6r-toast-in pointer-events-auto flex max-w-md items-center gap-2.5 rounded-xl border px-3.5 py-2.5 text-xs font-semibold shadow-xl ${
                item.isError
                  ? "border-rose-300 bg-rose-50 text-rose-800"
                  : "border-[#EAE3F4] bg-white text-[#14111D]"
              }`}
            >
              {item.isError ? (
                <AlertTriangle className="h-4 w-4 shrink-0 text-rose-600" />
              ) : (
                <CheckCircle2 className="h-4 w-4 shrink-0 text-[#0D9488]" />
              )}
              <span className="flex-1 leading-snug">{item.msg}</span>
              <button
                onClick={() => dismissToast(item.id)}
                className="rounded p-0.5 text-[#7C7386] hover:text-[#14111D] cursor-pointer"
                aria-label="Close notification"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
