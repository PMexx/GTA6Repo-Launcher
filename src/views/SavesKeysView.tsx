import { listen } from "@tauri-apps/api/event";
import {
  Archive,
  ArrowRightLeft,
  FolderOpen,
  Keyboard,
  Package,
  RotateCcw,
  Save,
  ShieldCheck,
  Upload,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import {
  describeKeybindingRow,
  type KeybindingGroup,
  mapBrowserKeyToEmulatorKey,
  resolveRestoreTargetLocation,
} from "../utils/modHelpers";
import { type Lang, t } from "../i18n";
import type {
  KeyBindingRow,
  LauncherConfig,
  SaveBackupEntry,
  SaveLocationInfo,
} from "../types";

interface SavesKeysViewProps {
  lang: Lang;
  config: LauncherConfig;
  onUpdateConfig: (next: LauncherConfig) => Promise<void>;
  onExportFullSetup: () => Promise<void>;
  onImportFullSetup: () => Promise<void>;
  onToast: (msg: string, isError?: boolean) => void;
}

export function SavesKeysView({
  lang,
  config,
  onUpdateConfig,
  onExportFullSetup,
  onImportFullSetup,
  onToast,
}: SavesKeysViewProps) {
  const [locations, setLocations] = useState<SaveLocationInfo[]>([]);
  const [backups, setBackups] = useState<SaveBackupEntry[]>([]);
  const [restoreTargetId, setRestoreTargetId] = useState<string>("");
  const [rows, setRows] = useState<KeyBindingRow[]>([]);
  const [capturingIdx, setCapturingIdx] = useState<number | null>(null);

  const loadAll = async () => {
    try {
      const sv = await api.listSaves();
      setLocations(sv.locations);
      setBackups(sv.backups);
      const kb = await api.getKeybindings();
      setRows(kb);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  useEffect(() => {
    loadAll();
    const unsub = listen("saves-auto-backed-up", () => {
      loadAll();
    });
    return () => {
      unsub.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (capturingIdx === null) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      const code = mapBrowserKeyToEmulatorKey(e.key);
      setRows((prev) =>
        prev.map((r, i) => (i === capturingIdx ? { ...r, keys: code } : r))
      );
      setCapturingIdx(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [capturingIdx]);

  const handleBackup = async (loc: SaveLocationInfo) => {
    try {
      await api.backupSaves(loc.path, loc.source_id);
      await loadAll();
      onToast(lang === "tr" ? "Save yedeği alındı." : "Save backup created.");
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleExportZip = async (loc: SaveLocationInfo) => {
    const dest = await api.pickSaveZipDest(`GTA6-Saves-${loc.source_id}.zip`);
    if (!dest) return;
    try {
      await api.exportSavesZip(loc.path, dest);
      onToast(`${dest}`);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleImportZip = async (targetPath: string) => {
    const zip = await api.pickZipFile();
    if (!zip) return;
    try {
      await api.restoreSaves(zip, targetPath);
      await loadAll();
      onToast(lang === "tr" ? "Save ZIP içe aktarıldı." : "Save ZIP imported.");
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleSyncToOther = async (src: SaveLocationInfo) => {
    const other = locations.find((l) => l.source_id !== src.source_id);
    if (!other) return;
    try {
      const count = await api.syncSaves(src.path, other.path);
      await loadAll();
      onToast(
        lang === "tr"
          ? `${count} kayıt dosyası ${other.label} konumuna aktarıldı.`
          : `Synced ${count} save file(s) to ${other.label}.`
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleRestoreBackup = async (b: SaveBackupEntry) => {
    const target = resolveRestoreTargetLocation(b.id, locations, restoreTargetId);
    if (!target) return;
    try {
      await api.restoreSaves(b.path, target.path);
      await loadAll();
      onToast(
        lang === "tr"
          ? `Yedek ${target.label} konumuna geri yüklendi.`
          : `Backup restored to ${target.label}.`
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleSaveKeys = async () => {
    try {
      await api.saveKeybindings(rows);
      onToast(lang === "tr" ? "Tuş atamaları kaydedildi." : "Keybindings saved.");
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleResetKeys = async () => {
    try {
      const fresh = await api.resetKeybindingsGtav();
      setRows(fresh);
      onToast(
        lang === "tr"
          ? "GTA V PC varsayılan tuşları yüklendi."
          : "Reset to GTA V PC default keys."
      );
    } catch (e) {
      onToast(String(e), true);
    }
  };

  return (
    <div className="space-y-6">
      {/* Full Setup & PC Migration Backup (.ZIP) */}
      <div className="g6r-migration-card flex flex-wrap items-center justify-between gap-4 rounded-xl border p-5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="max-w-2xl space-y-1">
          <div className="flex items-center gap-2 text-sm font-extrabold text-[#14111D]">
            <Package className="h-4 w-4 text-[#7C3AED]" />
            <span>{t(lang, "fullBackupTitle")}</span>
          </div>
          <p className="text-xs text-[#4F4858] leading-relaxed">
            {t(lang, "fullBackupDesc")}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2.5">
          <button
            onClick={onExportFullSetup}
            className="inline-flex items-center gap-1.5 rounded-xl bg-[#7C3AED] px-4 py-2 text-xs font-bold text-white hover:bg-[#6D28D9] cursor-pointer"
          >
            <Archive className="h-3.5 w-3.5" />
            {t(lang, "exportFullBackupBtn")}
          </button>
          <button
            onClick={async () => {
              await onImportFullSetup();
              await loadAll();
            }}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[#E2D8F0] bg-white px-4 py-2 text-xs font-bold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
          >
            <Upload className="h-3.5 w-3.5 text-[#E11D64]" />
            {t(lang, "importFullBackupBtn")}
          </button>
        </div>
      </div>

      {/* Save Manager */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 space-y-4 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h3 className="text-sm font-bold text-[#14111D]">{t(lang, "savesTitle")}</h3>
          <label className="inline-flex items-center gap-2.5 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3.5 py-2 text-xs cursor-pointer">
            <input
              type="checkbox"
              checked={config.auto_backup_saves_on_exit !== false}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  auto_backup_saves_on_exit: e.target.checked,
                })
              }
              className="h-4 w-4 accent-[#E11D64] cursor-pointer"
            />
            <div>
              <div className="flex items-center gap-1.5 font-bold text-[#14111D]">
                <ShieldCheck className="h-3.5 w-3.5 text-[#0D9488]" />
                {t(lang, "autoBackupOnExitLabel")}
              </div>
              <div className="text-[11px] text-[#5B546B]">
                {t(lang, "autoBackupOnExitDesc")}
              </div>
            </div>
          </label>
        </div>
        <div className="space-y-3">
          {locations.map((loc) => (
            <div
              key={loc.source_id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-4"
            >
              <div className="min-w-0 space-y-0.5">
                <div className="flex items-center gap-2 text-xs font-bold text-[#14111D]">
                  <span>{loc.label}</span>
                  <span className="rounded bg-[#F3EEF9] px-2 py-0.5 text-[10px] font-semibold text-[#5B546B]">
                    {loc.file_count} {lang === "tr" ? "dosya" : "files"}
                  </span>
                </div>
                <div className="truncate font-mono text-[11px] text-[#7C7386]">
                  {loc.path}
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {loc.exists && loc.file_count > 0 && (
                  <>
                    <button
                      onClick={() => handleBackup(loc)}
                      className="inline-flex items-center gap-1 rounded-lg bg-[#E11D64] px-3 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] cursor-pointer"
                    >
                      <Save className="h-3.5 w-3.5" />
                      {t(lang, "backupNowBtn")}
                    </button>
                    <button
                      onClick={() => handleSyncToOther(loc)}
                      className="inline-flex items-center gap-1 rounded-lg border border-teal-200 bg-teal-50 px-3 py-1.5 text-xs font-semibold text-[#0D9488] hover:bg-teal-100 cursor-pointer"
                    >
                      <ArrowRightLeft className="h-3.5 w-3.5" />
                      {t(lang, "syncToOtherForkBtn")}
                    </button>
                    <button
                      onClick={() => handleExportZip(loc)}
                      className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                    >
                      <Archive className="h-3.5 w-3.5" />
                      {t(lang, "exportZipBtn")}
                    </button>
                  </>
                )}
                {loc.exists && (
                  <button
                    onClick={() =>
                      api.openInExplorer(loc.path, false).catch((e) =>
                        onToast(String(e), true)
                      )
                    }
                    title={t(lang, "openFolderBtn")}
                    className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                  >
                    <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
                  </button>
                )}
                <button
                  onClick={() => handleImportZip(loc.path)}
                  className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                >
                  <Upload className="h-3.5 w-3.5" />
                  {t(lang, "importSaveZipBtn")}
                </button>
              </div>
            </div>
          ))}
        </div>

        {backups.length > 0 && (
          <div className="pt-2 space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs font-semibold text-[#5B546B]">
              <span>{lang === "tr" ? "Alınan Yedekler" : "Saved Snapshots"}</span>
              <select
                value={restoreTargetId}
                onChange={(e) => setRestoreTargetId(e.target.value)}
                className="rounded border border-[#E2D8F0] bg-[#F6F3FB] px-2 py-1 text-[11px] text-[#14111D] outline-none focus:border-[#E11D64]"
              >
                <option value="">
                  {lang === "tr"
                    ? "Hedef: Yedeğin alındığı fork (Otomatik)"
                    : "Target: Auto-match backup fork"}
                </option>
                {locations.map((l) => (
                  <option key={l.source_id} value={l.source_id}>
                    {l.label}
                  </option>
                ))}
              </select>
            </div>
            {backups.slice(0, 10).map((b) => {
              const isAuto = Boolean(b.is_auto || b.id.includes("-auto-"));
              const dateLabel = b.created_unix
                ? new Date(b.created_unix * 1000).toLocaleString(
                    lang === "tr" ? "tr-TR" : "en-US"
                  )
                : null;
              return (
                <div
                  key={b.id}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#EAE3F4] bg-[#F6F3FB] px-3.5 py-2 text-xs"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    {isAuto && (
                      <span className="rounded bg-teal-50 border border-teal-200 px-1.5 py-0.5 text-[10px] font-extrabold text-[#0D9488]">
                        {t(lang, "autoSnapshotBadge")}
                      </span>
                    )}
                    <span className="font-mono text-[#4F4858]">
                      {b.id} ({b.file_count} {lang === "tr" ? "dosya" : "files"})
                    </span>
                    {dateLabel && (
                      <span className="text-[11px] text-[#7C7386]">• {dateLabel}</span>
                    )}
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() =>
                        api.openInExplorer(b.path, false).catch((e) =>
                          onToast(String(e), true)
                        )
                      }
                      title={t(lang, "openFolderBtn")}
                      className="rounded-md border border-[#E2D8F0] bg-white p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                    </button>
                    <button
                      onClick={() => handleRestoreBackup(b)}
                      className="rounded-md border border-[#E2D8F0] bg-white px-3 py-1 font-semibold text-[#E11D64] hover:bg-[#FCE7F3] cursor-pointer"
                    >
                      {t(lang, "restoreBtn")}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Keybindings Editor */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 space-y-4 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Keyboard className="h-4 w-4 text-[#E11D64]" />
            <h3 className="text-sm font-bold text-[#14111D]">{t(lang, "keysTitle")}</h3>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={handleResetKeys}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              {t(lang, "resetGtavKeysBtn")}
            </button>
            <button
              onClick={handleSaveKeys}
              className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-4 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] cursor-pointer"
            >
              <Save className="h-3.5 w-3.5" />
              {t(lang, "saveBtn")}
            </button>
          </div>
        </div>

        <div className="space-y-5">
          {(
            [
              { id: "movement", title: t(lang, "keyGroupMovement") },
              { id: "combat", title: t(lang, "keyGroupCombat") },
              { id: "system", title: t(lang, "keyGroupSystem") },
            ] as { id: KeybindingGroup; title: string }[]
          ).map((grp) => {
            const groupItems = rows
              .map((row, idx) => ({
                row,
                idx,
                meta: describeKeybindingRow(
                  row.output,
                  row.keys,
                  row.is_setting,
                  lang
                ),
              }))
              .filter((item) => item.meta.group === grp.id);

            if (groupItems.length === 0) return null;

            return (
              <div key={grp.id} className="space-y-2">
                <div className="text-[11px] font-extrabold uppercase tracking-wider text-[#7C7386]">
                  {grp.title}
                </div>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  {groupItems.map(({ row, idx, meta }) => {
                    const isCapturing = capturingIdx === idx;
                    return (
                      <div
                        key={`${row.output}-${idx}`}
                        className={`flex items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs transition ${
                          isCapturing
                            ? "border-[#E11D64] bg-[#FCE7F3]/40 ring-2 ring-[#E11D64]/20"
                            : "border-[#EAE3F4] bg-[#F9F7FC]"
                        }`}
                      >
                        <div className="min-w-0">
                          <div className="truncate font-bold text-[#14111D]">
                            {meta.label}
                          </div>
                          <div className="font-mono text-[10px] font-semibold text-[#7C7386]">
                            {meta.code}
                          </div>
                        </div>

                        <div className="flex items-center gap-1.5 shrink-0">
                          <input
                            value={row.keys}
                            onChange={(e) =>
                              setRows((prev) =>
                                prev.map((r, i) =>
                                  i === idx ? { ...r, keys: e.target.value } : r
                                )
                              )
                            }
                            className="w-24 rounded border border-[#E2D8F0] bg-white px-2 py-1 text-right font-mono text-xs font-semibold text-[#14111D] outline-none focus:border-[#E11D64]"
                          />
                          {!row.is_setting && (
                            <button
                              type="button"
                              title={isCapturing ? t(lang, "keyCancelHint") : undefined}
                              onClick={() =>
                                setCapturingIdx((cur) => (cur === idx ? null : idx))
                              }
                              onContextMenu={(e) => {
                                if (isCapturing) {
                                  e.preventDefault();
                                  setCapturingIdx(null);
                                }
                              }}
                              className={`rounded px-2 py-1 text-[10px] font-bold transition cursor-pointer ${
                                isCapturing
                                  ? "bg-[#E11D64] text-white"
                                  : "border border-[#E2D8F0] bg-white text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
                              }`}
                            >
                              {isCapturing
                                ? t(lang, "keyCapturingBtn")
                                : t(lang, "keySetBtn")}
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
