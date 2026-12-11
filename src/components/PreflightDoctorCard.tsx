import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  RefreshCw,
  Stethoscope,
  Wrench,
  XCircle,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import { type Lang, t } from "../i18n";
import type { LauncherConfig, PreflightCheckItem, PreflightReport } from "../types";

interface PreflightDoctorCardProps {
  lang: Lang;
  config: LauncherConfig;
  compact?: boolean;
  onUpdateConfig: (next: LauncherConfig) => Promise<void>;
  onDownloadFork: (forkId: string) => Promise<void>;
  onToast: (msg: string, isError?: boolean) => void;
}

function labelForCheckId(id: string, lang: Lang): string {
  switch (id) {
    case "gpu_card":
      return t(lang, "checkGpuCard");
    case "gpu_driver":
      return t(lang, "checkGpuDriver");
    case "pagefile":
      return t(lang, "checkPagefile");
    case "hags":
      return t(lang, "checkHags");
    case "controller_remappers":
      return t(lang, "checkControllerRemappers");
    case "overlay_conflicts":
      return t(lang, "checkOverlayConflicts");
    case "vc_redist":
      return t(lang, "checkVcRedist");
    case "game_dump":
      return t(lang, "checkGameDump");
    case "fork_runtime":
      return t(lang, "checkForkRuntime");
    case "gpu_pref":
      return t(lang, "checkGpuPref");
    case "disk_space":
      return t(lang, "checkDiskSpace");
    default:
      return id;
  }
}

export function PreflightDoctorCard({
  lang,
  config,
  onUpdateConfig,
  onDownloadFork,
  onToast,
}: PreflightDoctorCardProps) {
  const [report, setReport] = useState<PreflightReport | null>(null);
  const [scanning, setScanning] = useState(false);
  const [fixingId, setFixingId] = useState<string | null>(null);
  const [expanded, setExpanded] = useState(false);

  const runScan = async () => {
    setScanning(true);
    try {
      const res = await api.runPreflightCheck();
      setReport(res);
    } catch {
      // ignore
    } finally {
      setScanning(false);
    }
  };

  useEffect(() => {
    runScan();
  }, [config.game_exe_path, config.selected_fork_id, config.settings.upscaler]);

  const handleFix = async (item: PreflightCheckItem) => {
    if (!item.fix_action) return;
    setFixingId(item.id);
    try {
      if (item.fix_action === "pick-game-exe") {
        const picked = await api.pickGameExe();
        if (picked) {
          await onUpdateConfig({ ...config, game_exe_path: picked });
        }
      } else if (item.fix_action === "download-fork") {
        await onDownloadFork(config.selected_fork_id);
      } else if (item.fix_action === "fix-gpu") {
        await api.fixGpuPreference();
        onToast("High-Performance GPU ✓");
      } else if (item.fix_action === "install-runtimes") {
        const ov = await api.installVerifiedRuntimes(config.selected_fork_id, null);
        onToast(`${ov.verified_count}/${ov.total_count} SHA-256 Runtimes ✓`);
      } else if (
        item.fix_action === "fix-hags" ||
        item.fix_action === "fix-pagefile" ||
        item.fix_action === "fix-shader-cache"
      ) {
        const msg = await api.applyPcSetupFix(item.fix_action);
        onToast(msg);
      } else if (item.fix_action === "open-vcredist") {
        await api.openExternal("https://aka.ms/vs/17/release/vc_redist.x64.exe");
      } else if (item.fix_action.startsWith("helper:")) {
        const parts = item.fix_action.split(":");
        const fid = parts[1] || config.selected_fork_id;
        const sub = parts[2] || "get-d3d12";
        await api.runVictoryHelper(fid, sub);
        onToast(`${fid}: ${sub} ✓`);
      }
      await runScan();
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setFixingId(null);
    }
  };

  const handleFixAll = async () => {
    if (!report) return;
    setFixingId("__all__");
    try {
      const needsForkDl = report.checks.some(
        (c) => c.fix_action === "download-fork"
      );
      if (needsForkDl) {
        await onDownloadFork(config.selected_fork_id);
      }
      const msg = await api.applyPcSetupFix("fix-all");
      onToast(msg);
      const needsGamePick = report.checks.some(
        (c) => c.fix_action === "pick-game-exe"
      );
      if (needsGamePick) {
        const picked = await api.pickGameExe();
        if (picked) {
          await onUpdateConfig({ ...config, game_exe_path: picked });
        }
      }
      await runScan();
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setFixingId(null);
    }
  };

  if (!report) return null;

  const total = report.checks.length;
  const allOk = report.error_count === 0 && report.warn_count === 0;
  const hasFixable = report.checks.some((c) => !!c.fix_action);

  return (
    <div className="rounded-xl border border-[#EAE3F4] bg-white px-4 py-3 space-y-3 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className="flex flex-wrap items-center gap-2 text-left cursor-pointer"
        >
          <Stethoscope
            className={`h-4 w-4 ${allOk ? "text-[#0D9488]" : "text-[#E11D64]"}`}
          />
          <span className="text-xs font-extrabold uppercase tracking-wider text-[#14111D]">
            {t(lang, "preflightTitle")}
          </span>
          <span
            className={`rounded-full px-2.5 py-0.5 text-[10px] font-bold ${
              allOk
                ? "border border-teal-200 bg-teal-50 text-[#0D9488]"
                : report.error_count > 0
                ? "border border-rose-200 bg-rose-50 text-rose-700"
                : "border border-amber-200 bg-amber-50 text-amber-800"
            }`}
          >
            {allOk
              ? `${report.ok_count}/${total} ${t(lang, "preflightReadyBadge")}`
              : `${report.error_count + report.warn_count} ${t(
                  lang,
                  "preflightIssuesBadge"
                )}`}
          </span>
          {!expanded && (
            <span className="hidden md:inline-flex items-center gap-1.5 pl-1">
              {report.checks.map((chk) => (
                <span
                  key={chk.id}
                  title={`${labelForCheckId(chk.id, lang)}: ${chk.detail}`}
                  className={`inline-block h-2 w-2 rounded-full ${
                    chk.status === "ok"
                      ? "bg-[#0D9488]"
                      : chk.status === "warn"
                      ? "bg-amber-500"
                      : "bg-rose-600"
                  }`}
                />
              ))}
            </span>
          )}
          {expanded ? (
            <ChevronUp className="h-3.5 w-3.5 text-[#7C7386]" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5 text-[#7C7386]" />
          )}
        </button>

        <div className="flex items-center gap-1.5">
          <button
            disabled={scanning || !!fixingId}
            onClick={runScan}
            className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-2.5 py-1 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw
              className={`h-3 w-3 text-[#E11D64] ${scanning ? "animate-spin" : ""}`}
            />
            {t(lang, "preflightRescanBtn")}
          </button>

          {hasFixable ? (
            <button
              disabled={!!fixingId}
              onClick={handleFixAll}
              className="inline-flex items-center gap-1 rounded-lg bg-[#E11D64] px-2.5 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
            >
              <Wrench
                className={`h-3 w-3 ${fixingId === "__all__" ? "animate-spin" : ""}`}
              />
              {t(lang, "preflightFixAllBtn")}
            </button>
          ) : (
            <span className="inline-flex items-center gap-1 rounded-lg border border-teal-200 bg-teal-50 px-2.5 py-1 text-[11px] font-bold text-[#0D9488]">
              <Check className="h-3 w-3" />
              {t(lang, "preflightNothingToFix")}
            </span>
          )}
        </div>
      </div>

      {expanded && (
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          {report.checks.map((chk) => (
            <div
              key={chk.id}
              className="flex items-center justify-between gap-2 rounded-lg border border-[#EAE3F4] bg-[#F9F7FC] px-3 py-2 text-xs"
            >
              <div className="flex items-start gap-2 min-w-0">
                {chk.status === "ok" ? (
                  <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#0D9488]" />
                ) : chk.status === "warn" ? (
                  <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500" />
                ) : (
                  <XCircle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-rose-600" />
                )}
                <div className="min-w-0">
                  <div className="truncate font-bold text-[#14111D]">
                    {labelForCheckId(chk.id, lang)}
                  </div>
                  <div className="truncate text-[11px] text-[#5B546B]">
                    {chk.detail}
                  </div>
                </div>
              </div>

              {chk.fix_action && (
                <button
                  disabled={fixingId === chk.id}
                  onClick={() => handleFix(chk)}
                  className="inline-flex shrink-0 items-center gap-1 rounded-md bg-[#E11D64] px-2.5 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                >
                  <Wrench className="h-3 w-3" />
                  {t(lang, "preflightFixBtn")}
                </button>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

