import {
  Check,
  Cpu,
  Download,
  FolderOpen,
  Layers,
  Monitor,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  Unlink,
  Upload,
  Wrench,
} from "lucide-react";
import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api } from "../api/tauri";
import { PreflightDoctorCard } from "../components/PreflightDoctorCard";
import { type Lang, t } from "../i18n";
import type {
  DetectedGpuInfo,
  DownloadsCacheInfo,
  ForkCatalogEntry,
  ForkConfigFileEntry,
  GpuFilter,
  GraphicsQuality,
  LauncherConfig,
  RayTracingMode,
  RuntimesOverview,
  ShaderCacheInfo,
  UpscalerMode,
} from "../types";
import {
  filterForksByGpu,
  formatBytes,
  formatForkBuildLabel,
  groupForksByCategory,
} from "../utils/modHelpers";

interface SettingsViewProps {
  lang: Lang;
  config: LauncherConfig;
  discordConnected: boolean;
  forks: ForkCatalogEntry[];
  detectedGpu: DetectedGpuInfo | null;
  gpuFilter: GpuFilter;
  onChangeGpuFilter: (next: GpuFilter) => Promise<void>;
  busyAction: string | null;
  onUpdateConfig: (next: LauncherConfig) => Promise<void>;
  onDownloadFork: (forkId: string) => Promise<void>;
  onRefreshForks: () => Promise<void>;
  onToast: (msg: string, isError?: boolean) => void;
}

export function SettingsView({
  lang,
  config,
  discordConnected,
  forks,
  detectedGpu,
  gpuFilter,
  onChangeGpuFilter,
  busyAction,
  onUpdateConfig,
  onDownloadFork,
  onRefreshForks,
  onToast,
}: SettingsViewProps) {
  const s = config.settings;
  const [subTab, setSubTab] = useState<
    "display" | "forks" | "runtimes" | "maintenance"
  >("display");
  const [cacheInfo, setCacheInfo] = useState<ShaderCacheInfo | null>(null);
  const [clearingCache, setClearingCache] = useState(false);
  const [prewarmingShaders, setPrewarmingShaders] = useState(false);
  const [downloadsInfo, setDownloadsInfo] = useState<DownloadsCacheInfo | null>(
    null
  );
  const [clearingDownloads, setClearingDownloads] = useState(false);
  const [addingDefender, setAddingDefender] = useState(false);
  const [forkIniModal, setForkIniModal] = useState<{
    forkName: string;
    files: ForkConfigFileEntry[];
    selectedPath: string;
    content: string;
    saving: boolean;
  } | null>(null);
  const [runtimesInfo, setRuntimesInfo] = useState<RuntimesOverview | null>(
    null
  );
  const [loadingRuntimes, setLoadingRuntimes] = useState(false);
  const [busyRuntimeId, setBusyRuntimeId] = useState<string | null>(null);
  const installedForksCount = forks.filter((f) => f.is_installed).length;

  const loadRuntimesStatus = async () => {
    setLoadingRuntimes(true);
    try {
      const ov = await api.getRuntimesStatus(config.selected_fork_id);
      setRuntimesInfo(ov);
    } catch {
      // ignore
    } finally {
      setLoadingRuntimes(false);
    }
  };

  useEffect(() => {
    loadRuntimesStatus();
  }, [config.selected_fork_id, installedForksCount]);

  const handleInstallRuntimes = async (componentId?: string | null) => {
    setBusyRuntimeId(componentId ?? "__all__");
    try {
      const ov = await api.installVerifiedRuntimes(
        config.selected_fork_id,
        componentId ? [componentId] : null
      );
      setRuntimesInfo(ov);
      onToast(
        lang === "tr"
          ? `${ov.verified_count}/${ov.total_count} SHA-256 Runtime doğrulandı ✓`
          : `${ov.verified_count}/${ov.total_count} SHA-256 Runtimes verified ✓`
      );
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setBusyRuntimeId(null);
    }
  };

  const handleImportCustomRuntime = async (
    componentId: string,
    dllHintName: string
  ) => {
    const picked = await api.pickDllFile(dllHintName);
    if (!picked) return;
    setBusyRuntimeId(componentId);
    try {
      const ov = await api.importRuntimeDll(
        componentId,
        picked,
        config.selected_fork_id
      );
      setRuntimesInfo(ov);
      onToast(`${dllHintName} ✓`);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setBusyRuntimeId(null);
    }
  };

  const loadCacheInfo = async () => {
    try {
      const [info, dl] = await Promise.all([
        api.getShaderCacheInfo(),
        api.getDownloadsCacheInfo(),
      ]);
      setCacheInfo(info);
      setDownloadsInfo(dl);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    loadCacheInfo();
  }, [config.shader_cache_dir, config.selected_fork_id]);

  const handleClearCache = async (forkId?: string | null) => {
    setClearingCache(true);
    try {
      const res = await api.clearShaderCache(forkId ?? null);
      await loadCacheInfo();
      onToast(
        `${t(lang, "cacheClearedMsg")} ${formatBytes(res.freed_bytes)} (${res.removed_files} files)`
      );
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setClearingCache(false);
    }
  };

  const handlePrewarmShaders = async () => {
    setPrewarmingShaders(true);
    try {
      const msg = await api.prewarmForkShaders();
      await loadCacheInfo();
      onToast(msg);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setPrewarmingShaders(false);
    }
  };

  const handleCancelPrewarm = async () => {
    try {
      await api.cancelPrewarmShaders();
      onToast(
        lang === "tr"
          ? "Shader derleme iptal edildi."
          : "Shader prewarm cancelled."
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleClearDownloads = async () => {
    setClearingDownloads(true);
    try {
      const res = await api.clearDownloadsCache();
      await loadCacheInfo();
      onToast(
        `${t(lang, "clearDownloadsBtn")}: ${formatBytes(res.freed_bytes)} (${res.removed_files} files)`
      );
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setClearingDownloads(false);
    }
  };

  const handleAddDefenderExclusions = async () => {
    setAddingDefender(true);
    try {
      const msg = await api.addDefenderExclusions();
      onToast(msg);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setAddingDefender(false);
    }
  };

  const handleOpenForkIni = async (fk: ForkCatalogEntry) => {
    try {
      const files = await api.listForkConfigFiles(fk.id);
      if (files.length === 0) {
        onToast(
          lang === "tr"
            ? `${fk.name} için henüz options.ini / settings.ini dosyası oluşturulmamış.`
            : `No options.ini / settings.ini found yet for ${fk.name}.`,
          true
        );
        return;
      }
      const content = await api.readForkConfigFile(files[0].path);
      setForkIniModal({
        forkName: fk.name,
        files,
        selectedPath: files[0].path,
        content,
        saving: false,
      });
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handlePickCache = async () => {
    const dir = await api.pickDirectory();
    if (!dir) return;
    await onUpdateConfig({ ...config, shader_cache_dir: dir });
  };

  const handleFixGpu = async () => {
    try {
      const updated = await api.fixGpuPreference();
      onToast(
        lang === "tr"
          ? `${updated.length} emülatör için Yüksek Performanslı GPU ayarlandı.`
          : `Set High-Performance GPU for ${updated.length} fork executable(s).`
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleVictoryHelper = async (forkId: string, subcommand: string) => {
    try {
      await api.runVictoryHelper(forkId, subcommand);
      onToast(`${forkId}: ${subcommand} OK`);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleRemoveFork = async (fk: ForkCatalogEntry) => {
    const prompt = fk.is_local_linked
      ? `"${fk.name}" ${t(lang, "unlinkForkConfirm")}`
      : `"${fk.name}" ${t(lang, "removeForkConfirm")}`;
    const confirmed = await ask(prompt, {
      title: "GTA6Repo Launcher",
      kind: fk.is_local_linked ? "info" : "warning",
    });
    if (!confirmed) return;
    try {
      const deleted = await api.removeFork(fk.id);
      await onRefreshForks();
      onToast(
        `"${fk.name}" ${t(lang, deleted ? "forkRemovedMsg" : "forkUnlinkedMsg")}`
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleCleanStaging = async () => {
    try {
      await api.cleanStagingAndProtocol();
      onToast(
        lang === "tr"
          ? "Tüm staged dosyalar ve gta6repo:// kayıtları temizlendi."
          : "All staged files and gta6repo:// protocol registry cleaned."
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const toggleItems: {
    id: string;
    checked: boolean;
    accentClass?: string;
    title: string;
    desc: string;
    badge?: React.ReactNode;
    onToggle: (next: boolean) => void;
  }[] = [
    {
      id: "skip_intro",
      checked: s.skip_intro,
      title:
        lang === "tr"
          ? "Giriş Videosunu Atla (-skipToIIS)"
          : "Skip Intro Video (-skipToIIS)",
      desc:
        lang === "tr"
          ? "Açılış logolarını atlayıp doğrudan ana ekrana geçer."
          : "Bypasses startup splash videos and jumps straight to title screen.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, skip_intro: v } }),
    },
    {
      id: "keyboard_enabled",
      checked: s.keyboard_enabled,
      title:
        lang === "tr"
          ? "Yerleşik Klavye & Mouse (bindings.ini)"
          : "Built-in Mouse & Keyboard (bindings.ini)",
      desc:
        lang === "tr"
          ? "Emülatörün dahili klavye/fare çeviricisini etkinleştirir."
          : "Enables the emulator's native keyboard and mouse input mapper.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, keyboard_enabled: v } }),
    },
    {
      id: "shader_wait_full",
      checked: s.shader_wait_full,
      title:
        lang === "tr"
          ? "Başlangıçta Shader Derlemesini Bekle"
          : "Wait for Initial Shader Compile",
      desc:
        lang === "tr"
          ? "Oyun içi takılmaları azaltmak için pipeline önbelleğini başta derler."
          : "Pre-compiles shader pipelines upfront to reduce in-game stutter.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, shader_wait_full: v } }),
    },
    {
      id: "mfg_unlocker",
      checked: s.mfg_unlocker,
      title: "MFG Unlocker (RTX 20/30 FrameGen)",
      desc:
        lang === "tr"
          ? "RTX 20 ve 30 serisi kartlarda Frame Generation kilidini açar."
          : "Unlocks Multi-Frame Generation support on RTX 20/30 series GPUs.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, mfg_unlocker: v } }),
    },
    {
      id: "minimize_on_launch",
      checked: config.minimize_on_launch,
      title:
        lang === "tr"
          ? "Oyun Başlayınca Küçült"
          : "Minimize Launcher on Play",
      desc:
        lang === "tr"
          ? "GTA VI penceresi açıldığında Launcher'ı görev çubuğuna küçültür."
          : "Automatically minimizes the Launcher window once GTA VI starts.",
      onToggle: (v) => onUpdateConfig({ ...config, minimize_on_launch: v }),
    },
    {
      id: "discord_rpc",
      checked: config.discord_rpc_enabled !== false,
      accentClass: "bg-[#5865F2]",
      title: t(lang, "discordRpcToggleLabel"),
      desc:
        lang === "tr"
          ? "Discord profilinizde aktif fork, mod sayısı ve oynama süresini gösterir."
          : "Displays active fork, mod count, and elapsed playtime on Discord.",
      badge:
        config.discord_rpc_enabled !== false && discordConnected ? (
          <span className="inline-flex items-center gap-1 rounded-full border border-teal-200 bg-teal-50 px-2 py-0.5 text-[10px] font-bold text-[#0D9488]">
            <span className="h-1.5 w-1.5 rounded-full bg-[#0D9488]" />
            {t(lang, "discordRpcConnectedBadge")}
          </span>
        ) : null,
      onToggle: (v) => onUpdateConfig({ ...config, discord_rpc_enabled: v }),
    },
    {
      id: "telemetry",
      checked: config.telemetry_enabled !== false,
      title:
        lang === "tr"
          ? "Anonim Kullanım İstatistiği"
          : "Anonymous Usage Telemetry",
      desc:
        lang === "tr"
          ? "Yalnızca anonim kimlik, sürüm ve çalışma durumunu paylaşır."
          : "Shares only a random anonymous ID, launcher version, and run state.",
      onToggle: (v) => onUpdateConfig({ ...config, telemetry_enabled: v }),
    },
    {
      id: "high_cpu_priority",
      checked: s.high_cpu_priority !== false,
      title:
        lang === "tr"
          ? "Yüksek CPU Önceliği (High Priority)"
          : "High CPU Process Priority",
      desc:
        lang === "tr"
          ? "GTA VI açıldığında emülatöre otomatik Yüksek İşlemci Önceliği atar."
          : "Automatically sets emulator CPU priority to High on launch.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, high_cpu_priority: v } }),
    },
    {
      id: "depth_of_field",
      checked: s.depth_of_field !== false,
      title:
        lang === "tr"
          ? "Alan Derinliği (Depth of Field)"
          : "Depth of Field (Post-FX)",
      desc:
        lang === "tr"
          ? "Kapatıldığında arka plan bulanıklığını kaldırır; görüntüyü netleştirir (+FPS)."
          : "Turn off to remove background DoF blur for sharper visuals (+FPS).",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, depth_of_field: v } }),
    },
    {
      id: "vignette",
      checked: s.vignette !== false,
      title:
        lang === "tr"
          ? "Köşe Karartma (Vignette)"
          : "Screen Vignette",
      desc:
        lang === "tr"
          ? "Ekran köşelerindeki sinematik karartmayı açar veya kapatır."
          : "Toggle dark cinematic vignette around screen corners.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, vignette: v } }),
    },
    {
      id: "aim_vignette",
      checked: s.aim_vignette !== false,
      title:
        lang === "tr"
          ? "Nişan & Hız Vinyeti (Aim/Speed Vignette)"
          : "Aim & High-Speed Vignette",
      desc:
        lang === "tr"
          ? "Nişan alırken veya hızlı sürüşte oluşan ekstra karanlık efekti kontrol eder."
          : "Controls extra dark vignette and exposure shift when aiming or driving fast.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, aim_vignette: v } }),
    },
    {
      id: "dark_edges",
      checked: s.dark_edges !== false,
      title:
        lang === "tr"
          ? "Ekran Kenar Gölgeleri (Dark Edges)"
          : "Dark Screen Edges",
      desc:
        lang === "tr"
          ? "Üst ve alt kenarlardaki karanlık şerit gradyanını kaldırabilir."
          : "Toggle dark top/bottom/side screen gradients in composite grid.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, dark_edges: v } }),
    },
    {
      id: "heat_haze",
      checked: s.heat_haze !== false,
      title:
        lang === "tr"
          ? "Isı Dalgalanması (Heat Haze)"
          : "Atmospheric Heat Haze",
      desc:
        lang === "tr"
          ? "Vice City yollarındaki sıcak hava titreşim efektini açar/kapatır."
          : "Toggle heat shimmer distortion while keeping sky & lighting intact.",
      onToggle: (v) =>
        onUpdateConfig({ ...config, settings: { ...s, heat_haze: v } }),
    },
  ];

  return (
    <div className="space-y-5">
      {/* 3-Tab Segmented Navigation */}
      <div className="flex flex-wrap items-center gap-1.5 rounded-xl border border-[#EAE3F4] bg-white p-1.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <button
          type="button"
          onClick={() => setSubTab("display")}
          className={`inline-flex flex-1 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-extrabold transition cursor-pointer ${
            subTab === "display"
              ? "bg-[#E11D64] text-white shadow-xs"
              : "text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
          }`}
        >
          <Monitor className="h-3.5 w-3.5" />
          <span>{t(lang, "settingsTabDisplay")}</span>
        </button>

        <button
          type="button"
          onClick={() => setSubTab("forks")}
          className={`inline-flex flex-1 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-extrabold transition cursor-pointer ${
            subTab === "forks"
              ? "bg-[#E11D64] text-white shadow-xs"
              : "text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
          }`}
        >
          <Layers className="h-3.5 w-3.5" />
          <span>{t(lang, "settingsTabForks")}</span>
          {installedForksCount > 0 && (
            <span
              className={`rounded-full px-2 py-0.5 text-[10px] font-extrabold ${
                subTab === "forks"
                  ? "bg-white/20 text-white"
                  : "bg-[#F3EEF9] text-[#5B546B]"
              }`}
            >
              {installedForksCount}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={() => setSubTab("runtimes")}
          className={`inline-flex flex-1 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-extrabold transition cursor-pointer ${
            subTab === "runtimes"
              ? "bg-[#E11D64] text-white shadow-xs"
              : "text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
          }`}
        >
          <ShieldCheck className="h-3.5 w-3.5" />
          <span>{t(lang, "settingsTabRuntimes")}</span>
          {runtimesInfo && (
            <span
              className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-extrabold ${
                subTab === "runtimes"
                  ? "bg-white/20 text-white"
                  : runtimesInfo.verified_count === runtimesInfo.total_count
                  ? "bg-teal-50 text-[#0D9488]"
                  : "bg-[#F3EEF9] text-[#5B546B]"
              }`}
            >
              {runtimesInfo.verified_count}/{runtimesInfo.total_count}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={() => setSubTab("maintenance")}
          className={`inline-flex flex-1 items-center justify-center gap-2 rounded-lg px-4 py-2 text-xs font-extrabold transition cursor-pointer ${
            subTab === "maintenance"
              ? "bg-[#E11D64] text-white shadow-xs"
              : "text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
          }`}
        >
          <Wrench className="h-3.5 w-3.5" />
          <span>{t(lang, "settingsTabMaintenance")}</span>
          {cacheInfo && cacheInfo.total_bytes > 0 && (
            <span
              className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-bold ${
                subTab === "maintenance"
                  ? "bg-white/20 text-white"
                  : "bg-[#F3EEF9] text-[#5B546B]"
              }`}
            >
              {formatBytes(cacheInfo.total_bytes)}
            </span>
          )}
        </button>
      </div>

      {/* TAB 1: DISPLAY & GAMEPLAY */}
      {subTab === "display" && (
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 space-y-5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <h3 className="text-sm font-bold uppercase tracking-wider text-[#E11D64]">
          {lang === "tr"
            ? "Görüntü, Upscaler & Frame Generation"
            : "Display, Upscaler & Frame Generation"}
        </h3>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          <div>
            <label className="text-xs font-medium text-[#5B546B]">Upscaler (DLSS / FSR)</label>
            <select
              value={s.upscaler}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: { ...s, upscaler: e.target.value as UpscalerMode },
                })
              }
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            >
              <option value="dlss-quality">DLSS Quality</option>
              <option value="dlss-balanced">DLSS Balanced</option>
              <option value="dlss-performance">DLSS Performance</option>
              <option value="dlss-ultra-perf">DLSS Ultra Performance</option>
              <option value="dlaa">DLAA (Native)</option>
              <option value="fsr">AMD FSR 3</option>
              <option value="off">Off</option>
            </select>
          </div>

          <div>
            <label className="text-xs font-medium text-[#5B546B]">Frame Generation</label>
            <select
              value={s.frame_gen}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: { ...s, frame_gen: Number(e.target.value) },
                })
              }
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            >
              <option value={0}>Off</option>
              <option value={2}>2x FrameGen</option>
              <option value={3}>3x Multi-FrameGen (RTX 50)</option>
              <option value={4}>4x Multi-FrameGen (RTX 50)</option>
            </select>
          </div>

          <div>
            <label className="text-xs font-medium text-[#5B546B]">Ray Tracing</label>
            <select
              value={s.ray_tracing}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: {
                    ...s,
                    ray_tracing: e.target.value as RayTracingMode,
                  },
                })
              }
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            >
              <option value="full">Full (Console Default)</option>
              <option value="reduced">Reduced (Higher FPS)</option>
              <option value="off">Off (Max FPS)</option>
            </select>
          </div>

          <div>
            <label className="text-xs font-medium text-[#5B546B]">Graphics Quality</label>
            <select
              value={s.graphics}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: {
                    ...s,
                    graphics: e.target.value as GraphicsQuality,
                  },
                })
              }
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            >
              <option value="default">Default (Console Balanced)</option>
              <option value="ultra">Ultra (Heavy VRAM)</option>
            </select>
          </div>

          <div>
            <label className="text-xs font-medium text-[#5B546B]">
              VRAM Stream Budget (MB — 0 = Default)
            </label>
            <input
              type="number"
              min={0}
              max={24000}
              value={s.stream_budget_mb ?? 0}
              onChange={(e) => {
                const v = Number(e.target.value);
                onUpdateConfig({
                  ...config,
                  settings: { ...s, stream_budget_mb: v > 0 ? v : null },
                });
              }}
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
          </div>

          <div>
            <label className="text-xs font-medium text-[#5B546B]">
              Recording Threads (5..8, 0 = Auto)
            </label>
            <input
              type="number"
              min={0}
              max={8}
              value={s.recording_threads ?? 0}
              onChange={(e) => {
                const v = Number(e.target.value);
                onUpdateConfig({
                  ...config,
                  settings: {
                    ...s,
                    recording_threads: v >= 5 && v <= 8 ? v : null,
                  },
                });
              }}
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
          </div>
        </div>

        {/* Advanced Custom Launch Args & Env Vars */}
        <div className="grid grid-cols-1 gap-4 border-t border-[#EAE3F4] pt-4 sm:grid-cols-2">
          <div>
            <label className="text-xs font-medium text-[#5B546B]">
              {lang === "tr"
                ? "Özel Başlatma Argümanları (CLI Flags)"
                : "Custom Launch Arguments (CLI Flags)"}
            </label>
            <input
              type="text"
              value={s.custom_launch_args ?? ""}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: { ...s, custom_launch_args: e.target.value },
                })
              }
              placeholder="--no-card-times"
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 font-mono text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
          </div>
          <div>
            <label className="text-xs font-medium text-[#5B546B]">
              {lang === "tr"
                ? "Özel Ortam Değişkenleri (KEY=VALUE, satır başına)"
                : "Custom Environment Variables (KEY=VALUE per line)"}
            </label>
            <textarea
              rows={2}
              value={s.custom_env_vars ?? ""}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: { ...s, custom_env_vars: e.target.value },
                })
              }
              placeholder={"LARP_CARD_TIMES=1\nLEONIDA_PANEL=1"}
              className="mt-1 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-1.5 font-mono text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
          </div>
        </div>

        {/* Modern 2-Column Toggle Switch Cards */}
        <div className="grid grid-cols-1 gap-3 border-t border-[#EAE3F4] pt-4 md:grid-cols-2">
          {toggleItems.map((item) => (
            <div
              key={item.id}
              onClick={() => item.onToggle(!item.checked)}
              className="flex items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3.5 py-3 transition hover:border-[#D9CEEB] cursor-pointer"
            >
              <div className="min-w-0 space-y-0.5">
                <div className="flex flex-wrap items-center gap-2 text-xs font-bold text-[#14111D]">
                  <span>{item.title}</span>
                  {item.badge}
                </div>
                <div className="text-[11px] text-[#7C7386] leading-snug">
                  {item.desc}
                </div>
              </div>

              <button
                type="button"
                role="switch"
                aria-checked={item.checked}
                onClick={(e) => {
                  e.stopPropagation();
                  item.onToggle(!item.checked);
                }}
                className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition cursor-pointer ${
                  item.checked
                    ? item.accentClass || "bg-[#E11D64]"
                    : "bg-[#D9CEEB]"
                }`}
              >
                <span
                  className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white shadow-xs transition ${
                    item.checked ? "translate-x-4.5" : "translate-x-1"
                  }`}
                />
              </button>
            </div>
          ))}
        </div>
      </div>
      )}

      {/* TAB 2: EMULATOR FORKS CATALOG */}
      {subTab === "forks" && (
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 space-y-4 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        {installedForksCount > 0 && (() => {
          const installedList = forks.filter((f) => f.is_installed);
          const totalBytes = installedList.reduce((acc, f) => acc + (f.disk_usage_bytes || 0), 0);
          const fmtDisk = (bytes?: number | null) => {
            const b = Number(bytes || 0);
            if (b >= 1024 * 1024 * 1024) return `${(b / (1024 * 1024 * 1024)).toFixed(2)} GB`;
            if (b >= 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} MB`;
            return `${Math.max(1, Math.round(b / 1024))} KB`;
          };
          const fmtEpoch = (secs?: number | null) => {
            if (!secs) return "-";
            try {
              return new Date(secs * 1000).toLocaleDateString(lang === "tr" ? "tr-TR" : "en-US", {
                day: "2-digit",
                month: "short",
                year: "numeric",
              });
            } catch {
              return "-";
            }
          };
          return (
            <div className="rounded-xl border border-[#E2D8F0] bg-[#F9F7FC] p-3.5 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="text-xs font-extrabold uppercase tracking-wider text-[#14111D]">
                  {lang === "tr"
                    ? "Fork Disk Kullanımı & Karşılaştırma Özeti"
                    : "Fork Disk Usage & Comparison Summary"}
                </div>
                <span className="rounded-full border border-[#E2D8F0] bg-white px-2.5 py-0.5 font-mono text-[11px] font-bold text-[#5B546B]">
                  {installedList.length} Fork &bull; {fmtDisk(totalBytes)}
                </span>
              </div>
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead>
                    <tr className="border-b border-[#EAE3F4] text-[11px] text-[#7C7386]">
                      <th className="py-1.5 pr-3">Fork</th>
                      <th className="py-1.5 pr-3">{lang === "tr" ? "Sürüm" : "Version"}</th>
                      <th className="py-1.5 pr-3">GPU</th>
                      <th className="py-1.5 pr-3">{lang === "tr" ? "Disk Boyutu" : "Disk Size"}</th>
                      <th className="py-1.5 pr-3">{lang === "tr" ? "Son Değişiklik" : "Last Modified"}</th>
                      <th className="py-1.5 text-right">{lang === "tr" ? "İşlem" : "Action"}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {installedList.map((fk) => {
                      const isActive = config.selected_fork_id === fk.id;
                      return (
                        <tr key={`disk-${fk.id}`} className="border-b border-[#EAE3F4]/70 last:border-b-0">
                          <td className="py-2 pr-3 font-bold text-[#14111D]">
                            {fk.name}
                            {isActive && (
                              <span className="ml-1.5 rounded bg-teal-50 px-1.5 py-0.5 text-[10px] font-extrabold text-[#0D9488]">
                                {lang === "tr" ? "Aktif" : "Active"}
                              </span>
                            )}
                          </td>
                          <td className="py-2 pr-3 font-mono text-[11px] text-[#5B546B]">
                            {fk.installed_version || fk.latest_version}
                          </td>
                          <td className="py-2 pr-3 uppercase text-[11px] text-[#5B546B]">
                            {fk.gpu_vendor}
                          </td>
                          <td className="py-2 pr-3 font-mono font-bold text-[#14111D]">
                            {fmtDisk(fk.disk_usage_bytes)}
                          </td>
                          <td className="py-2 pr-3 text-[11px] text-[#7C7386]">
                            {fmtEpoch(fk.last_used_epoch_secs)}
                          </td>
                          <td className="py-2 text-right">
                            <button
                              type="button"
                              onClick={() => handleRemoveFork(fk)}
                              className="rounded border border-rose-200 bg-rose-50 px-2 py-0.5 text-[11px] font-bold text-rose-700 hover:bg-rose-100 cursor-pointer"
                            >
                              {fk.is_local_linked ? t(lang, "unlinkForkBtn") : t(lang, "removeForkBtn")}
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          );
        })()}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-bold uppercase tracking-wider text-[#14111D]">
              {lang === "tr"
                ? "Emülatör Forkları & Runtime İndirici"
                : "Emulator Forks & Runtime Manager"}
            </h3>
            {detectedGpu && (
              <div className="text-[11px] text-[#7C7386]">
                {t(lang, "detectedGpuPrefix")}: <strong className="text-[#14111D]">{detectedGpu.name}</strong>
              </div>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex rounded-lg border border-[#EAE3F4] bg-[#F6F3FB] p-0.5">
              {(
                [
                  { id: "nvidia", label: "NVIDIA" },
                  { id: "amd", label: "AMD" },
                  { id: "all", label: t(lang, "gpuAllChip") },
                ] as { id: GpuFilter; label: string }[]
              ).map((chip) => {
                const active = gpuFilter === chip.id;
                return (
                  <button
                    key={chip.id}
                    onClick={() => onChangeGpuFilter(chip.id)}
                    className={`rounded-md px-2.5 py-1 text-[11px] font-extrabold transition cursor-pointer ${
                      active
                        ? "bg-[#E11D64] text-white"
                        : "text-[#5B546B] hover:text-[#14111D]"
                    }`}
                  >
                    {chip.label}
                  </button>
                );
              })}
            </div>
            <button
              onClick={onRefreshForks}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
            >
              <RefreshCw className="h-3.5 w-3.5 text-[#E11D64]" />
              {t(lang, "refreshForksBtn")}
            </button>
          </div>
        </div>
        <div className="space-y-3.5">
          {filterForksByGpu(forks, gpuFilter).length === 0 ? (
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-200 bg-amber-50 px-3.5 py-2.5 text-xs text-amber-800">
              <span>{t(lang, "noForksForGpuMsg")}</span>
              <button
                onClick={() => onChangeGpuFilter("all")}
                className="rounded-md bg-[#E11D64] px-2.5 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] cursor-pointer"
              >
                {t(lang, "showAllForksBtn")}
              </button>
            </div>
          ) : null}
          {groupForksByCategory(filterForksByGpu(forks, gpuFilter)).map((grp) => (
            <div
              key={grp.key}
              className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5 space-y-2.5"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="text-sm font-extrabold text-[#14111D]">
                    {grp.label}
                  </span>
                  <span className="rounded bg-[#F3EEF9] px-2 py-0.5 text-[10px] font-bold uppercase text-[#BE1250]">
                    {grp.gpuVendor}
                  </span>
                  <span className="rounded bg-[#F3EEF9] px-2 py-0.5 text-[10px] font-semibold uppercase text-[#5B546B]">
                    {grp.family}
                  </span>
                  {grp.forks.length > 1 && (
                    <span className="rounded-full border border-[#FBCFE8] bg-[#FCE7F3] px-2 py-0.5 text-[10px] font-bold text-[#BE1250]">
                      {grp.forks.length} {t(lang, "buildsCountSuffix")}
                    </span>
                  )}
                </div>
              </div>

              <div className="space-y-2">
                {grp.forks.map((fk) => {
                  const isSelected = config.selected_fork_id === fk.id;
                  return (
                    <div
                      key={fk.id}
                      className={`flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3 py-2.5 ${
                        isSelected
                          ? "border-[#FBCFE8] bg-white"
                          : "border-[#EAE3F4] bg-white/90"
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-xs font-bold text-[#14111D]">
                            {formatForkBuildLabel(fk, grp.label, t(lang, "forkReady"))}
                          </span>
                          <span className="font-mono text-[10px] text-[#7C7386]">
                            ({fk.id})
                          </span>
                        </div>
                        <div className="truncate text-xs text-[#7C7386]">
                          {fk.exe_path || fk.description}
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center gap-2">
                        {isSelected ? (
                          <span className="inline-flex items-center gap-1 rounded-lg border border-teal-200 bg-teal-50 px-2.5 py-1 text-[11px] font-bold text-[#0D9488]">
                            <Check className="h-3 w-3" />
                            {t(lang, "activeSelectedBadge")}
                          </span>
                        ) : (
                          <button
                            onClick={() =>
                              onUpdateConfig({ ...config, selected_fork_id: fk.id })
                            }
                            className="rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                          >
                            {t(lang, "selectBuildBtn")}
                          </button>
                        )}
                        {fk.is_installed && fk.family === "victory" && (
                          <>
                            <button
                              onClick={() => handleVictoryHelper(fk.id, "get-d3d12")}
                              className="rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                            >
                              D3D12
                            </button>
                            <button
                              onClick={() => handleVictoryHelper(fk.id, "get-dlss")}
                              className="rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                            >
                              DLSS
                            </button>
                            <button
                              onClick={() => handleVictoryHelper(fk.id, "get-fsr")}
                              className="rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                            >
                              FSR
                            </button>
                          </>
                        )}
                        {fk.download_url && (!fk.is_installed || fk.update_available) && (
                          <button
                            disabled={!!busyAction}
                            onClick={() => onDownloadFork(fk.id)}
                            className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-3 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                          >
                            <Download className="h-3.5 w-3.5" />
                            {fk.is_installed
                              ? t(lang, "updateBtn")
                              : `${t(lang, "downloadForkBtn")} (${formatBytes(
                                  fk.download_size_bytes
                                )})`}
                          </button>
                        )}
                        {fk.is_installed && fk.exe_path && (
                          <>
                            <button
                              type="button"
                              onClick={() => handleOpenForkIni(fk)}
                              className="rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                            >
                              {t(lang, "forkIniBtn")}
                            </button>
                            <button
                              onClick={() =>
                                api.openInExplorer(fk.exe_path!, true).catch((e) =>
                                  onToast(String(e), true)
                                )
                              }
                              title={t(lang, "openFolderBtn")}
                              className="rounded-lg border border-[#EAE3F4] bg-white p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
                            >
                              <FolderOpen className="h-3.5 w-3.5" />
                            </button>
                          </>
                        )}
                        {fk.is_installed && (
                          <button
                            disabled={!!busyAction}
                            onClick={() => handleRemoveFork(fk)}
                            title={fk.is_local_linked ? t(lang, "unlinkForkBtn") : t(lang, "removeForkBtn")}
                            className="inline-flex items-center gap-1 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1.5 text-xs font-semibold text-rose-700 hover:bg-rose-100 disabled:opacity-50 cursor-pointer"
                          >
                            {fk.is_local_linked ? (
                              <Unlink className="h-3.5 w-3.5" />
                            ) : (
                              <Trash2 className="h-3.5 w-3.5" />
                            )}
                            {fk.is_local_linked ? t(lang, "unlinkForkBtn") : t(lang, "removeForkBtn")}
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </div>
      )}

      {/* TAB 3: VERIFIED RUNTIMES & MFG-UNLOCKER (9/9 SHA-256) */}
      {subTab === "runtimes" && (
        <div className="space-y-4">
          <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 space-y-3 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="space-y-1 min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <h3 className="text-sm font-extrabold text-[#14111D]">
                    {t(lang, "runtimesTitle")}
                  </h3>
                  {runtimesInfo && (
                    <span
                      className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-extrabold ${
                        runtimesInfo.verified_count === runtimesInfo.total_count
                          ? "border border-teal-200 bg-teal-50 text-[#0D9488]"
                          : "border border-amber-200 bg-amber-50 text-amber-800"
                      }`}
                    >
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${
                          runtimesInfo.verified_count ===
                          runtimesInfo.total_count
                            ? "bg-[#0D9488]"
                            : "bg-amber-500"
                        }`}
                      />
                      {runtimesInfo.verified_count}/{runtimesInfo.total_count}{" "}
                      Verified · SHA-256
                    </span>
                  )}
                  {runtimesInfo?.fork_name && (
                    <span className="rounded-md bg-[#F3EEF9] px-2 py-0.5 text-[11px] font-bold text-[#5B546B]">
                      {runtimesInfo.fork_name}
                    </span>
                  )}
                </div>
                <p className="text-xs text-[#5B546B]">
                  {t(lang, "runtimesSubtitle")}
                </p>
                {runtimesInfo && (
                  <div className="truncate font-mono text-[11px] text-[#7C7386]">
                    {runtimesInfo.target_bin_dir}
                  </div>
                )}
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={loadingRuntimes || !!busyRuntimeId}
                  onClick={loadRuntimesStatus}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
                >
                  <RefreshCw
                    className={`h-3.5 w-3.5 text-[#E11D64] ${
                      loadingRuntimes ? "animate-spin" : ""
                    }`}
                  />
                  {t(lang, "preflightRescanBtn")}
                </button>

                {runtimesInfo && (
                  <button
                    type="button"
                    onClick={() =>
                      api
                        .openInExplorer(runtimesInfo.target_bin_dir, false)
                        .catch((e) => onToast(String(e), true))
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                  >
                    <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
                    {t(lang, "openFolderBtn")}
                  </button>
                )}

                {runtimesInfo &&
                runtimesInfo.verified_count === runtimesInfo.total_count ? (
                  <span className="inline-flex items-center gap-1.5 rounded-lg border border-teal-200 bg-teal-50 px-3.5 py-1.5 text-xs font-extrabold text-[#0D9488]">
                    <Check className="h-3.5 w-3.5" />
                    {t(lang, "runtimesAllVerifiedBtn")}
                  </span>
                ) : (
                  <button
                    type="button"
                    disabled={!!busyRuntimeId}
                    onClick={() => handleInstallRuntimes(null)}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-3.5 py-1.5 text-xs font-extrabold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                  >
                    <Download
                      className={`h-3.5 w-3.5 ${
                        busyRuntimeId === "__all__" ? "animate-bounce" : ""
                      }`}
                    />
                    {t(lang, "runtimesInstallAllBtn")}
                  </button>
                )}
              </div>
            </div>
          </div>

          <div className="rounded-xl border border-[#EAE3F4] bg-white divide-y divide-[#EAE3F4] overflow-hidden shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
            {(runtimesInfo?.components ?? []).map((comp) => {
              const isVerified = comp.state === "verified";
              const isCustom = comp.state === "custom";
              const isCached = comp.state === "cached-only";
              const isBusy =
                busyRuntimeId === comp.id || busyRuntimeId === "__all__";
              return (
                <div
                  key={comp.id}
                  className="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 text-xs"
                >
                  <div className="space-y-1 min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className={`h-2 w-2 shrink-0 rounded-full ${
                          isVerified
                            ? "bg-[#0D9488]"
                            : isCustom
                            ? "bg-sky-500"
                            : "bg-amber-500"
                        }`}
                      />
                      <span className="font-extrabold text-[#14111D]">
                        {comp.title}
                      </span>
                      <span className="rounded-md bg-[#F3EEF9] px-2 py-0.5 text-[10px] font-bold text-[#5B546B]">
                        {comp.badge}
                      </span>
                      <span className="font-mono text-[11px] text-[#7C7386]">
                        {comp.folder_display}
                      </span>
                    </div>
                    <p className="text-[11px] text-[#5B546B] pl-4">
                      {comp.description}
                    </p>
                  </div>

                  <div className="flex flex-wrap items-center gap-1.5 shrink-0">
                    {isVerified ? (
                      <span className="inline-flex items-center gap-1 rounded-full border border-teal-200 bg-teal-50 px-2.5 py-1 text-[11px] font-bold text-[#0D9488]">
                        <ShieldCheck className="h-3.5 w-3.5" />
                        {t(lang, "runtimesShaVerifiedBadge")}
                      </span>
                    ) : isCustom ? (
                      <>
                        <span className="inline-flex items-center gap-1 rounded-full border border-sky-200 bg-sky-50 px-2.5 py-1 text-[11px] font-bold text-sky-700">
                          {t(lang, "runtimesCustomDllBadge")}
                        </span>
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => handleInstallRuntimes(comp.id)}
                          className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-bold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
                        >
                          <Download className="h-3 w-3 text-[#E11D64]" />
                          SHA-256
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => handleInstallRuntimes(comp.id)}
                        className="inline-flex items-center gap-1 rounded-lg bg-[#E11D64] px-2.5 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                      >
                        <Download className="h-3 w-3" />
                        {isCached
                          ? t(lang, "runtimesCachedBadge")
                          : t(lang, "runtimesInstallOneBtn")}
                      </button>
                    )}

                    <button
                      type="button"
                      disabled={isBusy}
                      onClick={() =>
                        handleImportCustomRuntime(comp.id, comp.primary_dll_name)
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
                    >
                      <Upload className="h-3 w-3 text-[#5B546B]" />
                      {t(lang, "runtimesImportBtn")}
                    </button>

                    <button
                      type="button"
                      onClick={() =>
                        api
                          .openInExplorer(comp.target_folder_path, false)
                          .catch(() => {
                            if (runtimesInfo) {
                              api
                                .openInExplorer(runtimesInfo.target_bin_dir, false)
                                .catch((e) => onToast(String(e), true));
                            }
                          })
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                    >
                      <FolderOpen className="h-3 w-3 text-[#5B546B]" />
                      Folder
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* TAB 4: CACHE & MAINTENANCE */}
      {subTab === "maintenance" && (
        <div className="space-y-4">
          {/* Pre-Flight System & Emulator Doctor */}
          <PreflightDoctorCard
            lang={lang}
            config={config}
            onUpdateConfig={onUpdateConfig}
            onDownloadFork={onDownloadFork}
            onToast={onToast}
          />

          {/* Shader Cache Folder & 1-Click Cleaner */}
          <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 space-y-3 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-xs font-bold uppercase tracking-wider text-[#14111D]">
                Shader Cache{" "}
                {lang === "tr"
                  ? "Klasörü & Temizleyici"
                  : "Directory & Cleaner"}
                {cacheInfo && (
                  <span className="ml-2 rounded bg-[#F3EEF9] px-2 py-0.5 font-mono text-[11px] font-bold text-[#14111D]">
                    {formatBytes(cacheInfo.total_bytes)} ({cacheInfo.file_count}{" "}
                    {lang === "tr" ? "dosya" : "files"})
                  </span>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-2">
                {cacheInfo && !cacheInfo.is_custom && (
                  <button
                    disabled={clearingCache}
                    onClick={() => handleClearCache(config.selected_fork_id)}
                    className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1.5 text-[11px] font-bold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
                  >
                    <Trash2 className="h-3 w-3 text-[#E11D64]" />
                    {t(lang, "clearForkCacheBtn")} ({config.selected_fork_id})
                  </button>
                )}
                <button
                  disabled={clearingCache || (cacheInfo?.file_count ?? 0) === 0}
                  onClick={() => handleClearCache(null)}
                  className="inline-flex items-center gap-1 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1.5 text-[11px] font-bold text-rose-700 hover:bg-rose-100 disabled:opacity-40 cursor-pointer"
                >
                  <Trash2 className="h-3 w-3" />
                  {t(lang, "clearAllCacheBtn")}
                </button>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <div className="flex-1 truncate rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2 font-mono text-xs text-[#4F4858]">
                {config.shader_cache_dir ||
                  "%LOCALAPPDATA%\\GTA6RepoLauncher\\shader-cache\\<fork>"}
              </div>
              <button
                onClick={handlePickCache}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-3 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
                {t(lang, "browseBtn")}
              </button>
              {cacheInfo && (
                <button
                  onClick={() =>
                    api
                      .openInExplorer(cacheInfo.root_path, false)
                      .catch((e) => onToast(String(e), true))
                  }
                  title={t(lang, "openFolderBtn")}
                  className="rounded-lg border border-[#E2D8F0] bg-white p-2 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          </div>

          {/* Troubleshooting & Cleanup Actions */}
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-white p-4 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
            <div className="flex flex-wrap items-center gap-2.5">
              <button
                disabled={prewarmingShaders}
                onClick={handlePrewarmShaders}
                className="inline-flex items-center gap-2 rounded-xl bg-[#E11D64] px-4 py-2.5 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
              >
                <RefreshCw
                  className={`h-4 w-4 ${prewarmingShaders ? "animate-spin" : ""}`}
                />
                {prewarmingShaders
                  ? t(lang, "prewarmingShadersBtn")
                  : t(lang, "prewarmShadersBtn")}
              </button>

              {prewarmingShaders && (
                <button
                  type="button"
                  onClick={handleCancelPrewarm}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-rose-200 bg-rose-50 px-3.5 py-2.5 text-xs font-bold text-rose-700 hover:bg-rose-100 cursor-pointer"
                >
                  {t(lang, "cancelBtn")}
                </button>
              )}

              <button
                onClick={handleFixGpu}
                className="inline-flex items-center gap-2 rounded-xl border border-teal-200 bg-teal-50 px-4 py-2.5 text-xs font-bold text-[#0D9488] hover:bg-teal-100 cursor-pointer"
              >
                <Cpu className="h-4 w-4" />
                {t(lang, "fixGpuBtn")}
              </button>

              <button
                disabled={addingDefender}
                onClick={handleAddDefenderExclusions}
                className="inline-flex items-center gap-2 rounded-xl border border-[#E2D8F0] bg-[#F6F3FB] px-4 py-2.5 text-xs font-bold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
              >
                <ShieldCheck className="h-4 w-4 text-[#0D9488]" />
                {t(lang, "defenderBtn")}
              </button>

              <button
                disabled={clearingDownloads || (downloadsInfo?.file_count ?? 0) === 0}
                onClick={handleClearDownloads}
                className="inline-flex items-center gap-2 rounded-xl border border-[#E2D8F0] bg-[#F6F3FB] px-4 py-2.5 text-xs font-bold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-45 cursor-pointer"
              >
                <Trash2 className="h-4 w-4 text-[#E11D64]" />
                {t(lang, "clearDownloadsBtn")}
                {downloadsInfo && downloadsInfo.file_count > 0
                  ? ` (${formatBytes(downloadsInfo.total_bytes)})`
                  : ""}
              </button>
            </div>

            <button
              onClick={handleCleanStaging}
              className="inline-flex items-center gap-2 rounded-xl border border-amber-200 bg-amber-50 px-4 py-2.5 text-xs font-semibold text-amber-800 hover:bg-amber-100 cursor-pointer"
            >
              <ShieldAlert className="h-4 w-4" />
              {t(lang, "cleanUninstallBtn")}
            </button>
          </div>

          <div className="flex items-center gap-2 text-[11px] text-[#7C7386]">
            <Wrench className="h-3.5 w-3.5" />
            <span>Fork Manifest URL: {config.forks_manifest_url}</span>
          </div>
        </div>
      )}

      {/* Fork Config (.ini / .txt) Visual Editor Modal */}
      {forkIniModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
          <div className="w-full max-w-2xl rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-2xl space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-sm font-extrabold text-[#14111D]">
                {forkIniModal.forkName} — {t(lang, "forkIniBtn")}
              </div>
              <select
                value={forkIniModal.selectedPath}
                onChange={async (e) => {
                  const nextPath = e.target.value;
                  try {
                    const txt = await api.readForkConfigFile(nextPath);
                    setForkIniModal((prev) =>
                      prev ? { ...prev, selectedPath: nextPath, content: txt } : null
                    );
                  } catch (err) {
                    onToast(String(err), true);
                  }
                }}
                className="rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1 text-xs font-mono text-[#14111D] outline-none"
              >
                {forkIniModal.files.map((f) => (
                  <option key={f.path} value={f.path}>
                    {f.label}
                  </option>
                ))}
              </select>
            </div>

            <textarea
              rows={13}
              value={forkIniModal.content}
              onChange={(e) =>
                setForkIniModal((prev) =>
                  prev ? { ...prev, content: e.target.value } : null
                )
              }
              className="w-full rounded-xl border border-[#E2D8F0] bg-[#14111D] p-3 font-mono text-xs text-slate-100 outline-none focus:border-[#E11D64]"
            />

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setForkIniModal(null)}
                className="rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3.5 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                type="button"
                disabled={forkIniModal.saving}
                onClick={async () => {
                  setForkIniModal((prev) => (prev ? { ...prev, saving: true } : null));
                  try {
                    await api.saveForkConfigFile(
                      forkIniModal.selectedPath,
                      forkIniModal.content
                    );
                    onToast(`${forkIniModal.forkName} config saved ✓`);
                    setForkIniModal(null);
                  } catch (err) {
                    onToast(String(err), true);
                    setForkIniModal((prev) => (prev ? { ...prev, saving: false } : null));
                  }
                }}
                className="rounded-lg bg-[#E11D64] px-4 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
              >
                {t(lang, "saveBtn")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
