import {
  AlertTriangle,
  Bug,
  Copy,
  Cpu,
  Play,
  PowerOff,
  Trash2,
  X,
} from "lucide-react";
import { type Lang, t } from "../i18n";
import type { CrashDiagnosis } from "../types";

interface CrashDoctorCardProps {
  lang: Lang;
  crash: CrashDiagnosis;
  onDisableSuspect: (relaunch: boolean) => void;
  onClearShaderCache: () => void;
  onFixGpu: () => void;
  onCopyReport: () => void;
  onReportBugToAuthor?: () => void;
  onDismiss: () => void;
}

function explainSuspectReason(reason: string | null, lang: Lang): string {
  switch (reason) {
    case "dll-init-crash":
      return lang === "tr"
        ? "DLL başlatılırken (DllMain / vise_plugin_init) oyun çöktü."
        : "Game crashed synchronously during this mod's DLL initialization.";
    case "loader-error":
      return lang === "tr"
        ? "Mod yükleyici bu eklenti için açık bir hata kaydetti."
        : "Universal Mod Loader recorded an explicit error for this plugin.";
    case "dxgi-overlay-clash":
      return lang === "tr"
        ? "DXGI / sistem vekil DLL kancası emülatör ile çakıştı."
        : "DXGI / system proxy DLL overlay clashed with the emulator runtime.";
    case "last-loaded-plugin":
      return lang === "tr"
        ? "Bellek hatasından hemen önce yüklenen son yerel eklenti."
        : "Last native plugin loaded right before the abnormal fault.";
    default:
      return "";
  }
}

export function CrashDoctorCard({
  lang,
  crash,
  onDisableSuspect,
  onClearShaderCache,
  onFixGpu,
  onCopyReport,
  onReportBugToAuthor,
  onDismiss,
}: CrashDoctorCardProps) {
  const reasonText = explainSuspectReason(crash.suspect_reason, lang);

  return (
    <div className="rounded-xl border border-rose-300 bg-rose-50/90 p-4 space-y-3 shadow-xs">
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-rose-600" />
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2 text-xs font-extrabold text-rose-800">
              <span>{t(lang, "crashDoctorTitle")}</span>
              <span className="rounded bg-rose-200/80 px-2 py-0.5 font-mono text-[10px] text-rose-900">
                {crash.exit_code_hex} ({crash.fork_id})
              </span>
            </div>
            <p className="text-xs text-rose-900 leading-relaxed">{crash.summary}</p>
          </div>
        </div>
        <button
          onClick={onDismiss}
          className="rounded-md p-1 text-rose-700 hover:bg-rose-200/60 cursor-pointer"
          title="Dismiss"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      {crash.suspected_mod_slug && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-rose-200 bg-white p-3 text-xs">
          <div>
            <div className="font-bold text-[#14111D]">
              {t(lang, "crashSuspectLabel")}:{" "}
              <span className="text-[#E11D64]">
                {crash.suspected_mod_title || crash.suspected_mod_slug}
              </span>
            </div>
            {reasonText && (
              <div className="text-[11px] text-[#5B546B]">{reasonText}</div>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => onDisableSuspect(true)}
              className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-3 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] cursor-pointer"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              {t(lang, "crashDisableAndRelaunchBtn")}
            </button>
            <button
              onClick={() => onDisableSuspect(false)}
              className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
            >
              <PowerOff className="h-3.5 w-3.5 text-rose-600" />
              {t(lang, "crashDisableOnlyBtn")}
            </button>
          </div>
        </div>
      )}

      <div className="flex flex-wrap items-center gap-2 pt-0.5">
        {crash.suggest_fix_gpu && (
          <button
            onClick={onFixGpu}
            className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 px-3 py-1.5 text-xs font-bold text-white hover:bg-amber-700 cursor-pointer"
          >
            <Cpu className="h-3.5 w-3.5" />
            {t(lang, "fixGpuBtn")}
          </button>
        )}
        {crash.suggest_clear_shader_cache && (
          <button
            onClick={onClearShaderCache}
            className="inline-flex items-center gap-1.5 rounded-lg border border-rose-300 bg-white px-3 py-1.5 text-xs font-bold text-rose-700 hover:bg-rose-100 cursor-pointer"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {t(lang, "clearForkCacheBtn")}
          </button>
        )}
        <button
          onClick={onCopyReport}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-white px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
        >
          <Copy className="h-3.5 w-3.5 text-[#E11D64]" />
          {t(lang, "crashCopyReportBtn")}
        </button>
        {crash.suspected_mod_slug && onReportBugToAuthor && (
          <button
            onClick={onReportBugToAuthor}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#FBCFE8] bg-[#FCE7F3] px-3 py-1.5 text-xs font-bold text-[#BE1250] hover:bg-[#FBCFE8]/80 cursor-pointer"
          >
            <Bug className="h-3.5 w-3.5" />
            {t(lang, "reportToAuthorBtn")}
          </button>
        )}
      </div>
    </div>
  );
}

