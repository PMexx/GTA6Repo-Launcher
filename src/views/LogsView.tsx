import {
  AlertCircle,
  ArrowDownToLine,
  Copy,
  FolderOpen,
  RefreshCw,
  Search,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, type ModRuntimeLogFile } from "../api/tauri";
import { CrashDoctorCard } from "../components/CrashDoctorCard";
import { type Lang, t } from "../i18n";
import type { CrashDiagnosis, CrashHistoryEntry, GameStatusEvent } from "../types";
import { classifyLogLine, type LogLineLevel } from "../utils/modHelpers";

interface LogsViewProps {
  lang: Lang;
  logsDir: string | null;
  liveLines: string[];
  onClearLogs: () => void;
  gameStatus: GameStatusEvent;
  crashDiagnosis: CrashDiagnosis | null;
  onDisableSuspect: (relaunch: boolean) => void;
  onClearShaderCache: () => void;
  onFixGpu: () => void;
  onCopyCrashReport: () => void;
  onReportCrashBug: () => void;
  onDismissCrash: () => void;
  onToast: (msg: string, isError?: boolean) => void;
}

function lineClassForLevel(level: LogLineLevel): string {
  switch (level) {
    case "error":
      return "bg-rose-500/15 text-rose-300";
    case "warn":
      return "bg-amber-500/10 text-amber-300";
    case "loader":
      return "text-teal-300";
    default:
      return "text-slate-200";
  }
}

export function LogsView({
  lang,
  logsDir,
  liveLines,
  onClearLogs,
  gameStatus,
  crashDiagnosis,
  onDisableSuspect,
  onClearShaderCache,
  onFixGpu,
  onCopyCrashReport,
  onReportCrashBug,
  onDismissCrash,
  onToast,
}: LogsViewProps) {
  const [loaderLog, setLoaderLog] = useState("");
  const [queryText, setQueryText] = useState("");
  const [levelFilter, setLevelFilter] = useState<"all" | "issues" | "loader">(
    "all"
  );
  const [autoScroll, setAutoScroll] = useState(true);
  const [crashHistory, setCrashHistory] = useState<CrashHistoryEntry[]>([]);
  const [showCrashHistory, setShowCrashHistory] = useState(false);
  const [runtimeLogs, setRuntimeLogs] = useState<ModRuntimeLogFile[]>([]);
  const [activeRuntimePath, setActiveRuntimePath] = useState<string>("");
  const consoleRef = useRef<HTMLDivElement>(null);

  const refreshLoaderLog = async () => {
    try {
      const snap = await api.getRecentLogs();
      setLoaderLog(snap.loader_log);
      const hist = await api.getCrashHistory();
      setCrashHistory(hist);
      const rt = await api.getModRuntimeLogs();
      setRuntimeLogs(rt);
      if (rt.length > 0 && !rt.some((f) => f.relative_path === activeRuntimePath)) {
        setActiveRuntimePath(rt[0].relative_path);
      }
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    refreshLoaderLog();
  }, [liveLines.length, gameStatus.phase]);

  useEffect(() => {
    if (gameStatus.phase !== "running") return;
    const id = window.setInterval(() => {
      api
        .getModRuntimeLogs()
        .then((rt) => {
          setRuntimeLogs(rt);
          if (rt.length > 0 && !rt.some((f) => f.relative_path === activeRuntimePath)) {
            setActiveRuntimePath(rt[0].relative_path);
          }
        })
        .catch(() => {});
    }, 2000);
    return () => window.clearInterval(id);
  }, [gameStatus.phase, activeRuntimePath]);

  const parsedLines = useMemo(
    () =>
      liveLines.map((text, idx) => ({
        num: idx + 1,
        text,
        level: classifyLogLine(text),
      })),
    [liveLines]
  );

  const issuesCount = useMemo(
    () =>
      parsedLines.filter((l) => l.level === "error" || l.level === "warn")
        .length,
    [parsedLines]
  );

  const loaderCount = useMemo(
    () => parsedLines.filter((l) => l.level === "loader").length,
    [parsedLines]
  );

  const filteredLines = useMemo(() => {
    const q = queryText.trim().toLowerCase();
    return parsedLines.filter((l) => {
      if (
        levelFilter === "issues" &&
        l.level !== "error" &&
        l.level !== "warn"
      ) {
        return false;
      }
      if (levelFilter === "loader" && l.level !== "loader") {
        return false;
      }
      if (q && !l.text.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [parsedLines, levelFilter, queryText]);

  useEffect(() => {
    if (!autoScroll || !consoleRef.current) return;
    consoleRef.current.scrollTop = consoleRef.current.scrollHeight;
  }, [filteredLines.length, autoScroll]);

  const loaderLines = useMemo(
    () =>
      loaderLog
        ? loaderLog.split(/\r?\n/).filter((l) => l.trim().length > 0)
        : [],
    [loaderLog]
  );

  const handleCopy = async () => {
    const combined = [
      "=== GTA6Repo Universal Mod Chain-Loader ===",
      loaderLog || "(no loader log yet)",
      "",
      "=== Emulator Output ===",
      ...liveLines,
    ].join("\n");
    await navigator.clipboard.writeText(combined);
    onToast(
      lang === "tr" ? "Loglar panoya kopyalandı." : "Logs copied to clipboard."
    );
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Terminal className="h-4 w-4 text-[#E11D64]" />
          <h2 className="text-sm font-bold text-[#14111D]">
            {t(lang, "logsTitle")}
          </h2>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setAutoScroll((v) => !v)}
            className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-bold transition cursor-pointer ${
              autoScroll
                ? "border-[#FBCFE8] bg-[#FCE7F3] text-[#BE1250]"
                : "border-[#E2D8F0] bg-white text-[#5B546B] hover:bg-[#F3EEF9]"
            }`}
          >
            <ArrowDownToLine className="h-3.5 w-3.5" />
            {t(lang, "logsAutoScrollBtn")}
          </button>

          {logsDir && (
            <button
              onClick={() =>
                api
                  .openInExplorer(logsDir, false)
                  .catch((e) => onToast(String(e), true))
              }
              className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-white px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
            >
              <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
              {t(lang, "openFolderBtn")}
            </button>
          )}
          <button
            onClick={refreshLoaderLog}
            title="Refresh"
            className="rounded-lg border border-[#E2D8F0] bg-white p-2 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button
            disabled={liveLines.length === 0}
            onClick={onClearLogs}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-white px-3 py-1.5 text-xs font-semibold text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] disabled:opacity-40 cursor-pointer"
          >
            <Trash2 className="h-3.5 w-3.5 text-rose-500" />
            {t(lang, "logsClearBtn")}
          </button>
          <button
            onClick={handleCopy}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-white px-3.5 py-1.5 text-xs font-bold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
          >
            <Copy className="h-3.5 w-3.5 text-[#E11D64]" />
            {t(lang, "copyLogsBtn")}
          </button>
        </div>
      </div>

      {crashDiagnosis ? (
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
      ) : (
        gameStatus.diagnostic && (
          <div className="flex items-start gap-2.5 rounded-xl border border-amber-200 bg-amber-50 p-4 text-xs text-amber-900">
            <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600" />
            <div>{gameStatus.diagnostic}</div>
          </div>
        )
      )}

      {/* Universal Loader Status Box */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-4 space-y-2 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="text-[11px] font-bold uppercase tracking-wider text-[#E11D64]">
          gta6repo-loader.log (VISE v1.0 & ASI Chain-Loader)
        </div>
        <div className="max-h-36 overflow-y-auto rounded-lg bg-[#14111D] p-3 font-mono text-xs space-y-0.5">
          {loaderLines.length > 0 ? (
            loaderLines.map((line, i) => (
              <div
                key={i}
                className={`rounded px-1.5 py-0.5 whitespace-pre-wrap break-all ${lineClassForLevel(
                  classifyLogLine(line)
                )}`}
              >
                {line}
              </div>
            ))
          ) : (
            <div className="text-slate-400">
              {lang === "tr"
                ? "Henüz oyun başlatılmadı. Oyun başladığında yüklenen tüm VISE / ASI modları burada görünür."
                : "No launch session recorded yet. Active VISE / ASI mod load statuses appear here on launch."}
            </div>
          )}
        </div>
      </div>

      {/* Emulator Output Console with Search & Level Filter */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-4 space-y-3 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-2.5">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="mr-1 text-[11px] font-bold uppercase tracking-wider text-[#5B546B]">
              play.log ({filteredLines.length}/{liveLines.length})
            </span>

            <button
              type="button"
              onClick={() => setLevelFilter("all")}
              className={`rounded-full px-2.5 py-1 text-[11px] font-bold transition cursor-pointer ${
                levelFilter === "all"
                  ? "bg-[#E11D64] text-white"
                  : "border border-[#EAE3F4] bg-[#F6F3FB] text-[#5B546B] hover:text-[#14111D]"
              }`}
            >
              {t(lang, "logsFilterAll")} ({liveLines.length})
            </button>

            <button
              type="button"
              onClick={() => setLevelFilter("issues")}
              className={`rounded-full px-2.5 py-1 text-[11px] font-bold transition cursor-pointer ${
                levelFilter === "issues"
                  ? "bg-rose-600 text-white"
                  : issuesCount > 0
                  ? "border border-rose-200 bg-rose-50 text-rose-700 hover:bg-rose-100"
                  : "border border-[#EAE3F4] bg-[#F6F3FB] text-[#5B546B] hover:text-[#14111D]"
              }`}
            >
              {t(lang, "logsFilterErrors")} ({issuesCount})
            </button>

            <button
              type="button"
              onClick={() => setLevelFilter("loader")}
              className={`rounded-full px-2.5 py-1 text-[11px] font-bold transition cursor-pointer ${
                levelFilter === "loader"
                  ? "bg-[#0D9488] text-white"
                  : "border border-teal-200 bg-teal-50 text-[#0D9488] hover:bg-teal-100"
              }`}
            >
              {t(lang, "logsFilterLoader")} ({loaderCount})
            </button>
          </div>

          <div className="relative min-w-[220px] flex-1 max-w-xs">
            <Search className="pointer-events-none absolute left-3 top-2 h-3.5 w-3.5 text-[#847C96]" />
            <input
              value={queryText}
              onChange={(e) => setQueryText(e.target.value)}
              placeholder={t(lang, "logsSearchPlaceholder")}
              className="w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] py-1.5 pl-8 pr-7 text-xs text-[#14111D] placeholder-[#847C96] outline-none focus:border-[#E11D64]"
            />
            {queryText.length > 0 && (
              <button
                type="button"
                onClick={() => setQueryText("")}
                className="absolute right-2 top-1.5 text-[#847C96] hover:text-[#14111D] cursor-pointer"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        </div>

        <div
          ref={consoleRef}
          className="h-80 overflow-y-auto rounded-lg bg-[#14111D] p-3 font-mono text-[11px] leading-relaxed space-y-0.5"
        >
          {liveLines.length === 0 ? (
            <div className="text-slate-400">
              {lang === "tr"
                ? "Oyun çıktısı bekleniyor..."
                : "Waiting for emulator output..."}
            </div>
          ) : filteredLines.length === 0 ? (
            <div className="text-slate-400">{t(lang, "logsNoMatchMsg")}</div>
          ) : (
            filteredLines.map((item) => (
              <div
                key={item.num}
                className={`flex gap-2.5 rounded px-1.5 py-0.5 ${lineClassForLevel(
                  item.level
                )}`}
              >
                <span className="select-none text-[10px] text-slate-500">
                  {String(item.num).padStart(4, "0")}
                </span>
                <span className="whitespace-pre-wrap break-all">
                  {item.text}
                </span>
              </div>
            ))
          )}
        </div>
      </div>

      {/* Mod Runtime Logs (vise.log, vicehook.log, scripthookvi.log) */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-4 space-y-2.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-xs font-extrabold uppercase tracking-wider text-[#14111D]">
            <Terminal className="h-4 w-4 text-[#E11D64]" />
            <span>
              {lang === "tr"
                ? "Mod Runtime Logları (VISE / ViceHook / ScriptHook)"
                : "Mod Runtime Logs (VISE / ViceHook / ScriptHook)"}
            </span>
            {gameStatus.phase === "running" && (
              <span className="rounded-full bg-emerald-50 border border-emerald-200 px-2 py-0.5 text-[10px] font-bold text-emerald-700">
                LIVE
              </span>
            )}
          </div>
          {runtimeLogs.length > 0 && (
            <div className="flex flex-wrap items-center gap-1.5">
              {runtimeLogs.map((rf) => {
                const isSel = rf.relative_path === activeRuntimePath;
                return (
                  <button
                    key={rf.relative_path}
                    type="button"
                    onClick={() => setActiveRuntimePath(rf.relative_path)}
                    className={`rounded-lg border px-2.5 py-1 font-mono text-[11px] font-bold transition cursor-pointer ${
                      isSel
                        ? "border-[#FBCFE8] bg-[#FCE7F3] text-[#BE1250]"
                        : "border-[#E2D8F0] bg-[#F9F7FC] text-[#5B546B] hover:bg-[#F3EEF9]"
                    }`}
                  >
                    {rf.relative_path}
                  </button>
                );
              })}
            </div>
          )}
        </div>
        {(() => {
          const activeLog =
            runtimeLogs.find((f) => f.relative_path === activeRuntimePath) ??
            runtimeLogs[0];
          if (!activeLog) {
            return (
              <div className="text-xs text-[#7C7386]">
                {lang === "tr"
                  ? "Aktif fork klasöründe henüz vise.log / vicehook.log / scripthookvi.log oluşmadı."
                  : "No vise.log / vicehook.log / scripthookvi.log found in the active fork folder yet."}
              </div>
            );
          }
          return (
            <div className="max-h-60 overflow-y-auto rounded-lg bg-[#14111D] p-3 font-mono text-[11px] leading-relaxed">
              {activeLog.tail_lines.length === 0 ? (
                <div className="text-slate-400">({activeLog.relative_path} is empty)</div>
              ) : (
                activeLog.tail_lines.map((line, i) => (
                  <div
                    key={i}
                    className={`px-1.5 py-0.5 rounded ${lineClassForLevel(
                      classifyLogLine(line)
                    )}`}
                  >
                    {line}
                  </div>
                ))
              )}
            </div>
          );
        })()}
      </div>

      {/* Collapsible Crash History Log */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-4 space-y-2.5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => setShowCrashHistory((v) => !v)}
            className="flex items-center gap-2 text-xs font-extrabold uppercase tracking-wider text-[#14111D] cursor-pointer"
          >
            <AlertCircle className="h-4 w-4 text-[#E11D64]" />
            <span>{t(lang, "crashHistoryTitle")}</span>
            <span className="rounded-full bg-[#F3EEF9] px-2 py-0.5 font-mono text-[10px] font-bold text-[#5B546B]">
              {crashHistory.length}
            </span>
          </button>
          {crashHistory.length > 0 && (
            <button
              type="button"
              onClick={async () => {
                await api.clearCrashHistory().catch(() => {});
                setCrashHistory([]);
              }}
              className="inline-flex items-center gap-1 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1 text-[11px] font-bold text-rose-700 hover:bg-rose-100 cursor-pointer"
            >
              <Trash2 className="h-3 w-3" />
              {t(lang, "logsClearBtn")}
            </button>
          )}
        </div>
        {showCrashHistory && (
          crashHistory.length === 0 ? (
            <div className="text-xs text-[#7C7386]">{t(lang, "crashHistoryEmpty")}</div>
          ) : (
            <div className="divide-y divide-[#EAE3F4] rounded-lg border border-[#EAE3F4] bg-[#F9F7FC] text-xs">
              {crashHistory.map((item, idx) => (
                <div key={`${item.timestamp_unix}-${idx}`} className="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex flex-wrap items-center gap-2 font-bold text-[#14111D]">
                      <span className="font-mono text-rose-600">{item.exit_code_hex}</span>
                      <span className="rounded bg-white px-1.5 py-0.5 text-[10px] border border-[#EAE3F4]">{item.fork_id}</span>
                      {item.suspected_mod_title && (
                        <span className="rounded bg-amber-50 px-1.5 py-0.5 text-[10px] text-amber-800 border border-amber-200">
                          {item.suspected_mod_title}
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-[#5B546B]">{item.summary}</div>
                  </div>
                  <span className="font-mono text-[10px] text-[#7C7386]">
                    {new Date(item.timestamp_unix * 1000).toLocaleString()}
                  </span>
                </div>
              ))}
            </div>
          )
        )}
      </div>
    </div>
  );
}
