import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Clock,
  Download,
  FolderOpen,
  HardDrive,
  Layers,
  Play,
  RefreshCw,
  Save,
  Share2,
  ShieldCheck,
  Sparkles,
  Square,
  Upload,
} from "lucide-react";
import { useState } from "react";
import { api } from "../api/tauri";
import { CrashDoctorCard } from "../components/CrashDoctorCard";
import { PreflightDoctorCard } from "../components/PreflightDoctorCard";
import { type Lang, t } from "../i18n";
import type {
  ConsoleMode,
  CrashDiagnosis,
  DetectedGpuInfo,
  DownloadProgress,
  ForkCatalogEntry,
  ForkRecommendation,
  GameStatusEvent,
  GpuFilter,
  InstalledMod,
  LauncherConfig,
  ModSettingConflictAlert,
  PlaytimeState,
} from "../types";
import {
  filterForksByGpu,
  formatBytes,
  formatForkBuildLabel,
  formatPlaytime,
  formatSessionClock,
  groupForksByCategory,
  pickPreferredForkInGroup,
} from "../utils/modHelpers";

const QUICK_RESOLUTIONS = [
  "3840x2160",
  "3440x1440",
  "5120x1440",
  "2560x1440",
  "2560x1600",
  "1920x1080",
  "1280x720",
];

interface HomeViewProps {
  lang: Lang;
  config: LauncherConfig;
  forks: ForkCatalogEntry[];
  forkRecommendation?: ForkRecommendation | null;
  settingConflicts?: ModSettingConflictAlert[];
  onResolveSettingConflicts?: () => Promise<void>;
  detectedGpu: DetectedGpuInfo | null;
  gpuFilter: GpuFilter;
  onChangeGpuFilter: (next: GpuFilter) => Promise<void>;
  installedMods: InstalledMod[];
  gameStatus: GameStatusEvent;
  crashDiagnosis: CrashDiagnosis | null;
  onDisableSuspect: (relaunch: boolean) => void;
  onClearShaderCache: () => void;
  onFixGpu: () => void;
  onCopyCrashReport: () => void;
  onReportCrashBug: () => void;
  onDismissCrash: () => void;
  playtime: PlaytimeState;
  liveSessionSeconds: number;
  activeDownload: DownloadProgress | null;
  busyAction: string | null;
  onUpdateConfig: (next: LauncherConfig) => Promise<void>;
  onDownloadFork: (forkId: string) => Promise<void>;
  onRefreshForks: () => Promise<void>;
  onPlayOrDownload: () => Promise<void>;
  onStopGame: () => Promise<void>;
  onNavigateTab: (tab: "modhub" | "mymods" | "logs" | "settings" | "saves") => void;
  onToast: (msg: string, isError?: boolean) => void;
}

export function HomeView({
  lang,
  config,
  forks,
  forkRecommendation,
  settingConflicts = [],
  onResolveSettingConflicts,
  detectedGpu,
  gpuFilter,
  onChangeGpuFilter,
  installedMods,
  gameStatus,
  crashDiagnosis,
  onDisableSuspect,
  onClearShaderCache,
  onFixGpu,
  onCopyCrashReport,
  onReportCrashBug,
  onDismissCrash,
  playtime,
  liveSessionSeconds,
  activeDownload,
  busyAction,
  onUpdateConfig,
  onDownloadFork,
  onRefreshForks,
  onPlayOrDownload,
  onStopGame,
  onNavigateTab,
  onToast,
}: HomeViewProps) {
  const filteredForks = filterForksByGpu(forks, gpuFilter);
  const activeFork =
    forks.find((f) => f.id === config.selected_fork_id) ??
    filteredForks[0] ??
    forks[0] ??
    null;
  const forkGroups = groupForksByCategory(filteredForks);
  const activeGroup =
    forkGroups.find((g) => g.forks.some((f) => f.id === activeFork?.id)) ??
    forkGroups[0] ??
    null;
  const hasGpuMismatch =
    !!detectedGpu &&
    !!activeFork &&
    (detectedGpu.vendor === "nvidia" || detectedGpu.vendor === "amd") &&
    activeFork.gpu_vendor !== "all" &&
    activeFork.gpu_vendor !== "any" &&
    activeFork.gpu_vendor.toLowerCase() !== detectedGpu.vendor.toLowerCase();
  const enabledMods = installedMods.filter((m) => m.enabled);
  const isRunning =
    gameStatus.phase === "starting" ||
    gameStatus.phase === "compiling-pipelines" ||
    gameStatus.phase === "running";
  const [gamePathExpanded, setGamePathExpanded] = useState(true);

  const handleCopyPlayerCard = async () => {
    try {
      const canvas = document.createElement("canvas");
      canvas.width = 800;
      canvas.height = 420;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const grad = ctx.createLinearGradient(0, 0, 800, 420);
      grad.addColorStop(0, "#14111D");
      grad.addColorStop(0.55, "#2A1538");
      grad.addColorStop(1, "#0E0C16");
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, 800, 420);

      ctx.fillStyle = "rgba(225, 29, 100, 0.16)";
      ctx.beginPath();
      ctx.arc(680, 90, 170, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = "rgba(255,255,255,0.12)";
      ctx.lineWidth = 2;
      ctx.strokeRect(24, 24, 752, 372);

      ctx.fillStyle = "#E11D64";
      ctx.font = "bold 16px Inter, system-ui, sans-serif";
      ctx.fillText("GTA6REPO.COM  •  PLAYER STATS CARD", 48, 66);

      ctx.fillStyle = "#FFFFFF";
      ctx.font = "800 36px Inter, system-ui, sans-serif";
      ctx.fillText("Grand Theft Auto VI", 48, 114);

      const drawStat = (x: number, y: number, label: string, val: string) => {
        ctx.fillStyle = "rgba(255,255,255,0.06)";
        ctx.fillRect(x, y, 220, 96);
        ctx.fillStyle = "#A99EBB";
        ctx.font = "bold 12px Inter, system-ui, sans-serif";
        ctx.fillText(label.toUpperCase(), x + 16, y + 28);
        ctx.fillStyle = "#FFFFFF";
        ctx.font = "800 22px Inter, system-ui, sans-serif";
        ctx.fillText(val.slice(0, 18), x + 16, y + 66);
      };

      const totalSecs =
        playtime.total_seconds + (isRunning ? liveSessionSeconds : 0);
      drawStat(48, 165, t(lang, "playtimeLabel"), formatPlaytime(totalSecs, lang));
      drawStat(290, 165, "Active Fork", activeFork?.name || config.selected_fork_id);
      drawStat(532, 165, "Active Mods", `${enabledMods.length} / ${installedMods.length}`);

      ctx.fillStyle = "#0D9488";
      ctx.font = "bold 14px Inter, system-ui, sans-serif";
      ctx.fillText(
        `GPU: ${detectedGpu?.name || "Direct3D 12"}  •  Sessions: ${playtime.sessions_count}`,
        48,
        320
      );
      ctx.fillStyle = "#847C96";
      ctx.font = "13px Inter, system-ui, sans-serif";
      ctx.fillText("Verified VISE/ASI Modding Hub  •  gta6repo.com/launcher", 48, 360);

      const blob = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob((b) => resolve(b), "image/png")
      );
      if (!blob) return;
      await navigator.clipboard.write([
        new ClipboardItem({ "image/png": blob }),
      ]);
      onToast(
        lang === "tr"
          ? "Oyuncu İstatistik Kartı panoya kopyalandı (Discord/X'e yapıştırabilirsiniz) ✓"
          : "Player Stats Card copied to clipboard ✓"
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handlePickGameExe = async () => {
    const path = await api.pickGameExe();
    if (!path) return;
    try {
      await onUpdateConfig({ ...config, game_exe_path: path });
      onToast(lang === "tr" ? "GTA VI oyun yolu kaydedildi." : "GTA VI executable saved.");
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleLinkLocalFork = async () => {
    const dir = await api.pickDirectory();
    if (!dir) return;
    try {
      const rec = await api.linkLocalFork(dir);
      await onRefreshForks();
      await onUpdateConfig({ ...config, selected_fork_id: rec.id });
      onToast(`${rec.name} (${rec.exe_path})`);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleImportForkZip = async () => {
    const zipPath = await api.pickZipFile();
    if (!zipPath) return;
    try {
      const rec = await api.importForkZip(zipPath, "auto", "", "", "");
      await onRefreshForks();
      await onUpdateConfig({ ...config, selected_fork_id: rec.id });
      onToast(
        lang === "tr"
          ? `${rec.name} (${rec.version}) arşivden başarıyla kuruldu.`
          : `${rec.name} (${rec.version}) imported from archive.`
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const phaseText =
    gameStatus.phase === "starting"
      ? t(lang, "phaseStarting")
      : gameStatus.phase === "compiling-pipelines"
      ? t(lang, "phaseCompiling")
      : gameStatus.phase === "running"
      ? t(lang, "phaseRunning")
      : gameStatus.phase === "exited"
      ? t(lang, "phaseExited")
      : t(lang, "phaseIdle");

  return (
    <div className="space-y-4">
      {/* Vice City Sunset Hero Banner (Compact Bento Header with Integrated Playtime & Backup Chips) */}
      <div
        className={`relative overflow-hidden rounded-2xl border p-5 ${
          config.theme === "dark"
            ? "border-[#33294F] bg-gradient-to-br from-[#23163B] via-[#2D152E] to-[#161324] shadow-[0_8px_28px_rgba(0,0,0,0.35)]"
            : "border-[#EAE3F4] bg-gradient-to-br from-[#EFE6FA] via-[#FCE7F3] to-white shadow-[0_6px_24px_rgba(91,33,182,0.06)]"
        }`}
      >
        <div className="relative flex flex-col justify-between gap-5 lg:flex-row lg:items-center">
          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <span className="inline-flex items-center gap-1.5 rounded-full border border-[#EAE3F4] bg-white/90 px-3 py-1 text-[11px] font-bold tracking-wide text-[#5B546B]">
                <ShieldCheck className="h-3.5 w-3.5 text-[#0D9488]" />
                VISE v1.0 & ASI LOADER
              </span>

              <span
                title={
                  activeFork
                    ? `${activeFork.name}: ${formatPlaytime(
                        (playtime.per_fork_seconds[activeFork.id] ?? 0) +
                          (isRunning && gameStatus.fork_id === activeFork.id
                            ? liveSessionSeconds
                            : 0),
                        lang
                      )}`
                    : undefined
                }
                className="inline-flex items-center gap-1.5 rounded-full border border-[#EAE3F4] bg-white/90 px-3 py-1 text-[11px] font-semibold text-[#5B546B]"
              >
                <Clock className="h-3.5 w-3.5 text-[#E11D64]" />
                <span>{t(lang, "playtimeLabel")}:</span>
                <strong className="font-extrabold text-[#14111D]">
                  {formatPlaytime(
                    playtime.total_seconds + (isRunning ? liveSessionSeconds : 0),
                    lang
                  )}
                </strong>
                {playtime.sessions_count > 0 && (
                  <span className="text-[10px] text-[#7C7386]">
                    ({playtime.sessions_count})
                  </span>
                )}
              </span>

              {isRunning && (
                <span className="inline-flex items-center gap-1.5 rounded-full border border-teal-200 bg-teal-50 px-2.5 py-1 font-mono text-[11px] font-bold text-[#0D9488]">
                  <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-[#0D9488]" />
                  {formatSessionClock(liveSessionSeconds)}
                </span>
              )}

              <button
                onClick={() => onNavigateTab("saves")}
                className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-bold transition cursor-pointer ${
                  config.auto_backup_saves_on_exit !== false
                    ? "border-teal-200 bg-teal-50 text-[#0D9488] hover:bg-teal-100"
                    : "border-[#EAE3F4] bg-white/90 text-[#5B546B] hover:bg-[#F3EEF9]"
                }`}
              >
                <Save className="h-3 w-3" />
                {config.auto_backup_saves_on_exit !== false
                  ? t(lang, "autoBackupActiveBadge")
                  : t(lang, "autoBackupOffBadge")}
              </button>

              <button
                type="button"
                onClick={handleCopyPlayerCard}
                className="inline-flex items-center gap-1.5 rounded-full border border-[#EAE3F4] bg-white/90 px-2.5 py-1 text-[11px] font-bold text-[#5B546B] hover:border-[#E11D64]/40 hover:text-[#14111D] cursor-pointer"
              >
                <Share2 className="h-3 w-3 text-[#E11D64]" />
                {t(lang, "shareCardBtn")}
              </button>
            </div>

            <h1 className="text-2xl font-extrabold tracking-tight text-[#14111D] sm:text-3xl">
              Grand Theft Auto <span className="text-[#E11D64]">VI</span>
            </h1>
            <p className="max-w-xl text-xs sm:text-sm text-[#4F4858]">
              {lang === "tr"
                ? "İstediğin emülatör forkunu seç, GTA6Repo mağazasından tek tıkla çakışmasız mod kur ve doğrudan başlat."
                : "Pick any emulator fork, install conflict-free mods from GTA6Repo in one click, and launch straight into Vice City."}
            </p>
          </div>

          <div className="flex flex-col items-stretch gap-3 sm:flex-row sm:items-center">
            {isRunning ? (
              <button
                onClick={onStopGame}
                className="inline-flex items-center justify-center gap-2.5 rounded-xl bg-rose-600 px-8 py-3.5 text-base font-bold text-white shadow-sm transition hover:bg-rose-700 cursor-pointer"
              >
                <Square className="h-5 w-5 fill-current" />
                {t(lang, "stopGame")}
              </button>
            ) : (
              <button
                disabled={!!busyAction || !!(activeDownload && activeDownload.phase !== "done")}
                onClick={onPlayOrDownload}
                className="inline-flex items-center justify-center gap-3 rounded-xl bg-[#E11D64] px-8 py-3.5 text-base font-extrabold tracking-wide text-white shadow-sm transition hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
              >
                {activeFork && !activeFork.is_installed ? (
                  <>
                    <Download className="h-5 w-5" />
                    {t(lang, "downloadAndPlay")}
                  </>
                ) : (
                  <>
                    <Play className="h-5 w-5 fill-current" />
                    {t(lang, "playGta6")}
                  </>
                )}
              </button>
            )}
          </div>
        </div>

        {/* Live Game Runtime Status Strip */}
        {(isRunning || gameStatus.diagnostic) && (
          <div className="relative mt-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-white/95 px-4 py-2.5 text-xs">
            <div className="flex items-center gap-2.5">
              <span
                className={`h-2.5 w-2.5 rounded-full ${
                  isRunning ? "animate-pulse bg-[#0D9488]" : "bg-amber-500"
                }`}
              />
              <span className="font-semibold text-[#14111D]">{phaseText}</span>
              {gameStatus.diagnostic && (
                <span className="text-amber-700">— {gameStatus.diagnostic}</span>
              )}
            </div>
            <button
              onClick={() => onNavigateTab("logs")}
              className="font-semibold text-[#E11D64] underline hover:text-[#BE1250] cursor-pointer"
            >
              {t(lang, "navLogs")} →
            </button>
          </div>
        )}
      </div>

      {crashDiagnosis && !isRunning && (
        <CrashDoctorCard
          lang={lang}
          crash={crashDiagnosis}
          onDisableSuspect={onDisableSuspect}
          onClearShaderCache={onClearShaderCache}
          onFixGpu={onFixGpu}
          onCopyReport={onCopyCrashReport}
          onReportBugToAuthor={onReportCrashBug}
          onDismiss={onDismissCrash}
        />
      )}

      {settingConflicts.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-amber-200 bg-amber-50 px-4 py-2.5 text-xs text-amber-900">
          <div className="flex items-start gap-2 min-w-0 flex-1">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600" />
            <div className="min-w-0">
              <strong className="mr-1.5">{t(lang, "smartGuardTitle")}:</strong>
              <span className="text-[11px] text-amber-800">
                {settingConflicts[0].detail}
              </span>
            </div>
          </div>
          {onResolveSettingConflicts && (
            <button
              type="button"
              onClick={onResolveSettingConflicts}
              className="shrink-0 rounded-lg bg-[#E11D64] px-3 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] cursor-pointer"
            >
              {t(lang, "smartGuardOptimizeBtn")}
            </button>
          )}
        </div>
      )}

      {/* Shareable Play Summary Card */}
      {(() => {
        const totalSecs = playtime.total_seconds + (isRunning ? liveSessionSeconds : 0);
        const topForkEntry = Object.entries(playtime.per_fork_seconds || {}).sort((a, b) => b[1] - a[1])[0];
        const topForkName = topForkEntry
          ? forks.find((f) => f.id === topForkEntry[0])?.name || topForkEntry[0]
          : activeFork?.name || config.selected_fork_id;
        const summaryLine =
          lang === "tr"
            ? `🎮 GTA VI Özeti • Süre: ${formatPlaytime(totalSecs, lang)} • En Çok Kullanılan Fork: ${topForkName} • Aktif Mod: ${enabledMods.length} (gta6repo.com)`
            : `🎮 GTA VI Play Summary • Time: ${formatPlaytime(totalSecs, lang)} • Top Fork: ${topForkName} • Active Mods: ${enabledMods.length} (gta6repo.com)`;

        return (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-white px-4 py-2.5 text-xs shadow-sm">
            <div className="flex flex-wrap items-center gap-3">
              <span className="inline-flex items-center gap-1.5 font-bold text-[#14111D]">
                <Clock className="h-3.5 w-3.5 text-[#E11D64]" />
                {lang === "tr" ? "Oyun Özeti:" : "Play Summary:"}
              </span>
              <span className="font-semibold text-[#14111D]">
                {formatPlaytime(totalSecs, lang)}
              </span>
              <span className="text-[#7A7189]">&bull;</span>
              <span className="text-[#7A7189]">
                {lang === "tr" ? "Favori Fork:" : "Top Fork:"}{" "}
                <strong className="text-[#14111D]">{topForkName}</strong>
              </span>
              <span className="text-[#7A7189]">&bull;</span>
              <span className="text-[#7A7189]">
                {lang === "tr" ? "Aktif Mod:" : "Active Mods:"}{" "}
                <strong className="text-[#14111D]">{enabledMods.length}</strong>
              </span>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={async () => {
                  await navigator.clipboard.writeText(summaryLine);
                  onToast(
                    lang === "tr"
                      ? "Oyun özeti panoya kopyalandı!"
                      : "Play summary copied to clipboard!"
                  );
                }}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[#EAE3F4] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-bold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
              >
                <Share2 className="h-3 w-3 text-[#E11D64]" />
                {lang === "tr" ? "Özeti Kopyala" : "Copy Summary"}
              </button>
            </div>
          </div>
        );
      })()}

      {/* Admin-Managed Recommended Fork Notice Strip (Immediately Above Active Emulator Fork) */}
      {forkRecommendation && forkRecommendation.text.trim().length > 0 && (() => {
        const recFork = forkRecommendation.fork_id
          ? forks.find((f) => f.id === forkRecommendation.fork_id) ?? null
          : null;
        const isRecSelected = !!recFork && activeFork?.id === recFork.id;
        return (
          <div className="flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-[#FBCFE8] bg-[#FCE7F3]/75 px-4 py-2.5 text-xs shadow-[0_1px_2px_rgba(20,17,29,0.03)]">
            <div className="flex flex-wrap items-center gap-2 min-w-0">
              <span className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#E11D64] px-2.5 py-0.5 text-[10px] font-extrabold uppercase tracking-wider text-white">
                <Sparkles className="h-3 w-3" />
                {t(lang, "recommendedForkBadge")}
              </span>
              <span className="font-semibold text-[#14111D]">
                {forkRecommendation.text}
              </span>
            </div>

            {recFork && (
              isRecSelected ? (
                <span className="inline-flex shrink-0 items-center gap-1 rounded-full border border-teal-200 bg-teal-50 px-2.5 py-0.5 text-[10px] font-bold text-[#0D9488]">
                  <CheckCircle2 className="h-3 w-3" />
                  {recFork.name}
                </span>
              ) : (
                <button
                  type="button"
                  onClick={async () => {
                    if (
                      gpuFilter !== "all" &&
                      recFork.gpu_vendor !== "all" &&
                      recFork.gpu_vendor !== "any" &&
                      recFork.gpu_vendor.toLowerCase() !== gpuFilter
                    ) {
                      await onChangeGpuFilter("all");
                    }
                    await onUpdateConfig({
                      ...config,
                      selected_fork_id: recFork.id,
                    });
                  }}
                  className="inline-flex shrink-0 items-center gap-1 rounded-lg bg-[#E11D64] px-3 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] cursor-pointer"
                >
                  {t(lang, "selectRecommendedForkBtn")} ({recFork.name})
                </button>
              )
            )}
          </div>
        );
      })()}

      {/* Primary Full-Width Active Emulator Fork Card */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-4 space-y-2.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-extrabold uppercase tracking-wider text-[#14111D]">
              {t(lang, "selectedFork")}
            </span>
            {/* GPU Vendor Filter Chips */}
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
                    className={`rounded-md px-2.5 py-0.5 text-[10px] font-extrabold transition cursor-pointer ${
                      active
                        ? "bg-[#E11D64] text-white shadow-2xs"
                        : "text-[#5B546B] hover:text-[#14111D]"
                    }`}
                  >
                    {chip.label}
                  </button>
                );
              })}
            </div>
          </div>
          {activeFork && filteredForks.length > 0 && (
            <span
              className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-bold ${
                activeFork.is_installed
                  ? "border border-teal-200 bg-teal-50 text-[#0D9488]"
                  : "border border-amber-200 bg-amber-50 text-amber-700"
              }`}
            >
              {activeFork.is_installed
                ? `${t(lang, "forkReady")} (${activeFork.installed_version})`
                : `${t(lang, "forkNeedsDownload")} (${formatBytes(
                    activeFork.download_size_bytes
                  )})`}
            </span>
          )}
        </div>

        {filteredForks.length === 0 ? (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-200 bg-amber-50 px-3.5 py-2.5 text-xs text-amber-800">
            <span>{t(lang, "noForksForGpuMsg")}</span>
            <button
              onClick={() => onChangeGpuFilter("all")}
              className="rounded-md bg-[#E11D64] px-2.5 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] cursor-pointer"
            >
              {t(lang, "showAllForksBtn")}
            </button>
          </div>
        ) : (
          <div className="flex flex-wrap items-end gap-2.5">
            {/* Step 1: Emulator / Fork Category */}
            <div className="min-w-[180px] flex-[1.2]">
              <div className="mb-1 text-[10px] font-bold uppercase tracking-wider text-[#7C7386]">
                {t(lang, "emulatorCategoryLabel")}
              </div>
              <select
                value={activeGroup?.key ?? ""}
                onChange={(e) => {
                  const targetGroup = forkGroups.find(
                    (g) => g.key === e.target.value
                  );
                  const preferred = targetGroup
                    ? pickPreferredForkInGroup(targetGroup.forks)
                    : null;
                  if (preferred) {
                    onUpdateConfig({ ...config, selected_fork_id: preferred.id });
                  }
                }}
                className="w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2.5 text-xs font-semibold text-[#14111D] outline-none focus:border-[#E11D64]"
              >
                {forkGroups.map((grp) => (
                  <option key={grp.key} value={grp.key}>
                    {grp.label} • {grp.gpuVendor.toUpperCase()}
                    {grp.forks.length > 1
                      ? ` (${grp.forks.length} ${t(lang, "buildsCountSuffix")})`
                      : ""}
                    {grp.hasInstalled ? " ✓" : ""}
                  </option>
                ))}
              </select>
            </div>

            {/* Step 2: Version / Build within Selected Category */}
            <div className="min-w-[160px] flex-1">
              <div className="mb-1 text-[10px] font-bold uppercase tracking-wider text-[#7C7386]">
                {t(lang, "emulatorBuildLabel")}
              </div>
              <select
                value={activeFork?.id ?? config.selected_fork_id}
                onChange={(e) =>
                  onUpdateConfig({ ...config, selected_fork_id: e.target.value })
                }
                className="w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-2.5 text-xs font-semibold text-[#14111D] outline-none focus:border-[#E11D64]"
              >
                {(activeGroup?.forks ?? filteredForks).map((fk) => (
                  <option key={fk.id} value={fk.id}>
                    {formatForkBuildLabel(
                      fk,
                      activeGroup?.label ?? fk.name,
                      t(lang, "forkReady")
                    )}
                  </option>
                ))}
              </select>
            </div>

            {activeFork &&
              activeFork.is_installed &&
              activeFork.update_available &&
              activeFork.download_url && (
                <button
                  disabled={!!busyAction}
                  onClick={() => onDownloadFork(activeFork.id)}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-3.5 py-2.5 text-xs font-bold text-white transition hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                >
                  <Download className="h-3.5 w-3.5" />
                  {t(lang, "updateBtn")}
                </button>
              )}

            <button
              onClick={onRefreshForks}
              title={t(lang, "refreshForksBtn")}
              className="rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] p-2.5 text-[#5B546B] transition hover:bg-[#EAE3F4] hover:text-[#14111D] cursor-pointer"
            >
              <RefreshCw className="h-3.5 w-3.5" />
            </button>
            {activeFork?.exe_path && (
              <button
                onClick={() =>
                  api
                    .openInExplorer(activeFork.exe_path!, true)
                    .catch((e) => onToast(String(e), true))
                }
                title={t(lang, "openFolderBtn")}
                className="rounded-lg border border-[#E2D8F0] bg-white p-2.5 text-[#5B546B] transition hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
              >
                <FolderOpen className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        )}

        {hasGpuMismatch && (
          <div className="rounded-lg border border-amber-200 bg-amber-50 px-3 py-1.5 text-[11px] font-medium text-amber-800">
            ⚠ {t(lang, "gpuMismatchWarn")} ({detectedGpu?.name})
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-2 pt-1 text-[11px] text-[#7C7386]">
          <span className="truncate">
            {detectedGpu
              ? `${t(lang, "detectedGpuPrefix")}: ${detectedGpu.name}`
              : activeFork?.description}
          </span>
          <div className="flex items-center gap-2">
            <button
              onClick={handleLinkLocalFork}
              className="inline-flex items-center gap-1 font-semibold text-[#0284C7] hover:underline cursor-pointer"
            >
              <FolderOpen className="h-3 w-3" />
              {t(lang, "addLocalForkBtn")}
            </button>
            <span>•</span>
            <button
              onClick={handleImportForkZip}
              className="inline-flex items-center gap-1 font-semibold text-[#E11D64] hover:underline cursor-pointer"
            >
              <Upload className="h-3 w-3" />
              {t(lang, "importForkZipBtn")}
            </button>
          </div>
        </div>
      </div>

      {/* Quick Launch Settings Strip */}
      <div className="grid grid-cols-2 gap-3.5 sm:grid-cols-4">
        <div className="rounded-xl border border-[#EAE3F4] bg-white p-3.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
          <div className="text-[11px] font-semibold uppercase text-[#5B546B]">
            Xbox Profile
          </div>
          <select
            value={config.settings.console}
            onChange={(e) =>
              onUpdateConfig({
                ...config,
                settings: {
                  ...config.settings,
                  console: e.target.value as ConsoleMode,
                },
              })
            }
            className="mt-1.5 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1.5 text-xs font-bold text-[#14111D] outline-none focus:border-[#E11D64]"
          >
            <option value="series-x">Xbox Series X (Full Quality)</option>
            <option value="series-s">Xbox Series S (Fast / Low VRAM)</option>
          </select>
        </div>

        <div className="rounded-xl border border-[#EAE3F4] bg-white p-3.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
          <div className="text-[11px] font-semibold uppercase text-[#5B546B]">
            {lang === "tr" ? "Çözünürlük" : "Resolution"}
          </div>
          <select
            value={config.settings.resolution}
            onChange={(e) =>
              onUpdateConfig({
                ...config,
                settings: { ...config.settings, resolution: e.target.value },
              })
            }
            className="mt-1.5 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1.5 text-xs font-bold text-[#14111D] outline-none focus:border-[#E11D64]"
          >
            {QUICK_RESOLUTIONS.map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
          </select>
        </div>

        <div className="rounded-xl border border-[#EAE3F4] bg-white p-3.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
          <div className="text-[11px] font-semibold uppercase text-[#5B546B]">
            FPS Limit
          </div>
          <select
            value={config.settings.frame_rate}
            onChange={(e) =>
              onUpdateConfig({
                ...config,
                settings: {
                  ...config.settings,
                  frame_rate: Number(e.target.value),
                },
              })
            }
            className="mt-1.5 w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1.5 text-xs font-bold text-[#14111D] outline-none focus:border-[#E11D64]"
          >
            <option value={30}>30 FPS (Console)</option>
            <option value={40}>40 FPS</option>
            <option value={60}>60 FPS</option>
            <option value={120}>120 FPS (Victory/Darner)</option>
          </select>
        </div>

        <button
          onClick={() =>
            onNavigateTab(installedMods.length > 0 ? "mymods" : "modhub")
          }
          className="flex flex-col justify-between rounded-xl border border-[#FBCFE8] bg-[#FCE7F3]/75 p-3.5 text-left transition hover:bg-[#FCE7F3] cursor-pointer"
        >
          <div className="flex items-center justify-between text-[11px] font-semibold uppercase text-[#BE1250]">
            <span>{t(lang, "activeModsCount")}</span>
            <Layers className="h-3.5 w-3.5" />
          </div>
          <div className="mt-1 flex items-baseline gap-2">
            <span className="text-xl font-extrabold text-[#14111D]">
              {enabledMods.length}
            </span>
            <span className="text-xs text-[#5B546B]">
              / {installedMods.length} {lang === "tr" ? "kurulu" : "installed"}
            </span>
          </div>
        </button>
      </div>

      {/* Collapsible GTA VI Game Executable Card */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white px-4 py-3 space-y-3 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => setGamePathExpanded((v) => !v)}
            className="flex min-w-0 flex-1 items-center gap-2 text-left cursor-pointer"
          >
            <HardDrive
              className={`h-4 w-4 shrink-0 ${
                config.game_exe_path ? "text-[#0D9488]" : "text-[#E11D64]"
              }`}
            />
            <span className="shrink-0 text-xs font-extrabold uppercase tracking-wider text-[#14111D]">
              {t(lang, "gamePathLabel")}
            </span>
            {config.game_exe_path ? (
              <span className="inline-flex shrink-0 items-center gap-1 rounded-full border border-teal-200 bg-teal-50 px-2.5 py-0.5 text-[10px] font-bold text-[#0D9488]">
                <CheckCircle2 className="h-3 w-3" /> {t(lang, "forkReady")}
              </span>
            ) : (
              <span className="inline-flex shrink-0 items-center gap-1 rounded-full border border-amber-200 bg-amber-50 px-2.5 py-0.5 text-[10px] font-bold text-amber-800">
                <AlertTriangle className="h-3 w-3" />
                {lang === "tr" ? "Seçilmedi" : "Not Set"}
              </span>
            )}
            {!gamePathExpanded && config.game_exe_path && (
              <span className="hidden truncate font-mono text-[11px] text-[#7C7386] md:inline">
                — {config.game_exe_path}
              </span>
            )}
            {gamePathExpanded ? (
              <ChevronUp className="h-3.5 w-3.5 shrink-0 text-[#7C7386]" />
            ) : (
              <ChevronDown className="h-3.5 w-3.5 shrink-0 text-[#7C7386]" />
            )}
          </button>

          <button
            onClick={handlePickGameExe}
            className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
          >
            <FolderOpen className="h-3 w-3 text-[#E11D64]" />
            {t(lang, "browseBtn")}
          </button>
        </div>

        {gamePathExpanded && (
          <div className="flex items-center gap-2.5">
            <div className="flex-1 truncate rounded-lg border border-[#E2D8F0] bg-[#F9F7FC] px-3.5 py-2 font-mono text-xs text-[#4F4858]">
              {config.game_exe_path || t(lang, "gamePathMissing")}
            </div>
            {config.game_exe_path && (
              <button
                onClick={() =>
                  api
                    .openInExplorer(config.game_exe_path!, true)
                    .catch((e) => onToast(String(e), true))
                }
                title={t(lang, "openFolderBtn")}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-white px-3 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
              >
                <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
                {t(lang, "openFolderBtn")}
              </button>
            )}
          </div>
        )}
      </div>

      {/* Pre-Flight System & Emulator Doctor (Compact 1-line summary / Auto-expands on warning) */}
      <PreflightDoctorCard
        lang={lang}
        config={config}
        compact
        onUpdateConfig={onUpdateConfig}
        onDownloadFork={onDownloadFork}
        onToast={onToast}
      />
    </div>
  );
}
