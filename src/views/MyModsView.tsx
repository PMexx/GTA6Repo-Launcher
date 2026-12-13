import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  CheckSquare,
  Copy,
  Download,
  FileSliders,
  FolderInput,
  FolderOpen,
  GripVertical,
  Layers,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Square,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../api/tauri";
import type { ModUpdateEntry } from "../App";
import { type Lang, t } from "../i18n";
import type {
  ArchivePreviewResult,
  InstalledMod,
  ModProfilesState,
  ModSettingConflictAlert,
  StageConflict,
} from "../types";
import {
  decodeShareableProfileCode,
  encodeShareableProfileCode,
} from "../utils/modHelpers";

const PROFILE_STORAGE_KEY = "gta6repo_modded_profile_slugs";

interface MyModsViewProps {
  lang: Lang;
  modsVaultDir: string | null;
  mods: InstalledMod[];
  conflicts: StageConflict[];
  settingConflicts?: ModSettingConflictAlert[];
  onResolveSettingConflicts?: () => Promise<void>;
  profilesState: ModProfilesState;
  onProfilesChanged: (next: ModProfilesState) => void;
  onImportPackSlugs: (packName: string, slugs: string[]) => Promise<void>;
  modUpdates: Record<string, ModUpdateEntry>;
  checkingUpdates: boolean;
  installingSlug: string | null;
  onCheckUpdates: () => Promise<void>;
  onUpdateMod: (slug: string, versionId?: number | null) => Promise<void>;
  onModsChanged: (mods: InstalledMod[], conflicts: StageConflict[]) => void;
  onToast: (msg: string, isError?: boolean) => void;
}

export function MyModsView({
  lang,
  modsVaultDir,
  mods,
  conflicts,
  settingConflicts = [],
  onResolveSettingConflicts,
  profilesState,
  onProfilesChanged,
  onImportPackSlugs,
  modUpdates,
  checkingUpdates,
  installingSlug,
  onCheckUpdates,
  onUpdateMod,
  onModsChanged,
  onToast,
}: MyModsViewProps) {
  const [editingPath, setEditingPath] = useState<string | null>(null);
  const [editingContent, setEditingContent] = useState("");
  const [filterText, setFilterText] = useState("");
  const [bulkBusy, setBulkBusy] = useState(false);
  const [showNewProfile, setShowNewProfile] = useState(false);
  const [newProfileName, setNewProfileName] = useState("");
  const [showImportBox, setShowImportBox] = useState(false);
  const [importCodeText, setImportCodeText] = useState("");
  const [dragSlug, setDragSlug] = useState<string | null>(null);
  const [archivePreviewPrompt, setArchivePreviewPrompt] = useState<{
    zipPaths: string[];
    preview: ArchivePreviewResult;
  } | null>(null);
  const [installingArchive, setInstallingArchive] = useState(false);
  const [dragOverSlug, setDragOverSlug] = useState<string | null>(null);
  const [isExternalZipHover, setIsExternalZipHover] = useState(false);
  const dragSlugRef = useRef<string | null>(null);

  useEffect(() => {
    dragSlugRef.current = dragSlug;
  }, [dragSlug]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && editingPath) {
        setEditingPath(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [editingPath]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    try {
      getCurrentWindow()
        .onDragDropEvent(async (ev) => {
          if (dragSlugRef.current) return;
          const payload = ev.payload;
          if (payload.type === "enter" || payload.type === "over") {
            setIsExternalZipHover(true);
          } else if (payload.type === "leave") {
            setIsExternalZipHover(false);
          } else if (payload.type === "drop") {
            setIsExternalZipHover(false);
            const zips = (payload.paths || []).filter((p) => {
              const lc = p.toLowerCase();
              return (
                lc.endsWith(".zip") ||
                lc.endsWith(".7z") ||
                lc.endsWith(".rar") ||
                lc.endsWith(".asi") ||
                lc.endsWith(".dll") ||
                lc.endsWith(".luau") ||
                lc.endsWith(".lua")
              );
            });
            if (zips.length === 0) return;
            try {
              const prev = await api.previewLocalModArchive(zips[0]);
              setArchivePreviewPrompt({ zipPaths: zips, preview: prev });
            } catch (err) {
              onToast(String(err), true);
            }
          }
        })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(() => {});
    } catch {
      // ignore outside Tauri runtime
    }
    return () => {
      if (unlisten) unlisten();
    };
  }, [lang]);

  const updateEntries = Object.entries(modUpdates);
  const enabledCount = mods.filter((m) => m.enabled).length;
  const isVanillaActive = mods.length > 0 && enabledCount === 0;

  const filteredMods = mods.filter((m) => {
    const q = filterText.trim().toLowerCase();
    if (!q) return true;
    return (
      m.title.toLowerCase().includes(q) ||
      m.slug.toLowerCase().includes(q) ||
      m.author.toLowerCase().includes(q)
    );
  });

  const handleInstallZip = async () => {
    const zipPath = await api.pickZipFile();
    if (!zipPath) return;
    try {
      const prev = await api.previewLocalModArchive(zipPath);
      setArchivePreviewPrompt({ zipPaths: [zipPath], preview: prev });
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const confirmArchivePreviewInstall = async () => {
    if (!archivePreviewPrompt) return;
    const paths = archivePreviewPrompt.zipPaths;
    setInstallingArchive(true);
    try {
      for (const zp of paths) {
        await api.installLocalModZip(zp);
      }
      const res = await api.getInstalledMods();
      onModsChanged(res.mods, res.conflicts);
      setArchivePreviewPrompt(null);
      onToast(
        lang === "tr"
          ? `${paths.length} mod arşivinden kuruldu ✓`
          : `Installed ${paths.length} mod(s) from archive ✓`
      );
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setInstallingArchive(false);
    }
  };

  const handleToggle = async (slug: string, enabled: boolean) => {
    try {
      const res = await api.toggleMod(slug, enabled);
      onModsChanged(res.mods, res.conflicts);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleBulkToggle = async (enableAll: boolean) => {
    const targets = mods.filter((m) => m.enabled !== enableAll);
    if (targets.length === 0) return;
    setBulkBusy(true);
    try {
      let latest = { mods, conflicts };
      for (const m of targets) {
        latest = await api.toggleMod(m.slug, enableAll);
      }
      onModsChanged(latest.mods, latest.conflicts);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setBulkBusy(false);
    }
  };

  const handleSwitchProfile = async (mode: "modded" | "vanilla") => {
    if (mods.length === 0) return;
    setBulkBusy(true);
    try {
      if (mode === "vanilla") {
        const currentlyEnabled = mods.filter((m) => m.enabled).map((m) => m.slug);
        if (currentlyEnabled.length > 0) {
          localStorage.setItem(PROFILE_STORAGE_KEY, JSON.stringify(currentlyEnabled));
        }
        await handleBulkToggle(false);
        onToast(
          lang === "tr"
            ? "Temiz (Vanilla) profil aktif — tüm modlar devre dışı bırakıldı."
            : "Vanilla (Clean) profile active — all mods disabled."
        );
      } else {
        let savedSlugs: string[] = [];
        try {
          const raw = localStorage.getItem(PROFILE_STORAGE_KEY);
          if (raw) savedSlugs = JSON.parse(raw);
        } catch {
          savedSlugs = [];
        }
        const targetSet =
          Array.isArray(savedSlugs) && savedSlugs.length > 0
            ? new Set(savedSlugs)
            : new Set(mods.map((m) => m.slug));
        let latest = { mods, conflicts };
        for (const m of mods) {
          const want = targetSet.has(m.slug);
          if (m.enabled !== want) {
            latest = await api.toggleMod(m.slug, want);
          }
        }
        onModsChanged(latest.mods, latest.conflicts);
        onToast(
          lang === "tr"
            ? "Modlu profil geri yüklendi."
            : "Modded profile restored."
        );
      }
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setBulkBusy(false);
    }
  };

  const handleUpdateAll = async () => {
    for (const [slug, info] of updateEntries) {
      await onUpdateMod(slug, info.latestVersionId);
    }
  };

  const handleMove = async (slug: string, newIdx: number) => {
    try {
      const res = await api.reorderMod(slug, newIdx);
      onModsChanged(res.mods, res.conflicts);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleRemove = async (slug: string) => {
    try {
      const res = await api.removeMod(slug);
      onModsChanged(res.mods, res.conflicts);
      onToast(lang === "tr" ? "Mod kaldırıldı." : "Mod removed.");
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const openConfigEditor = async (path: string) => {
    try {
      const text = await api.readModConfig(path);
      setEditingPath(path);
      setEditingContent(text);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const saveConfigEditor = async () => {
    if (!editingPath) return;
    try {
      await api.saveModConfig(editingPath, editingContent);
      setEditingPath(null);
      onToast(lang === "tr" ? "Mod ayar dosyası kaydedildi." : "Mod config saved.");
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleSaveCurrentProfile = async () => {
    const clean = newProfileName.trim();
    if (!clean) return;
    try {
      const enabledSlugs = mods.filter((m) => m.enabled).map((m) => m.slug);
      const orderedSlugs = mods.map((m) => m.slug);
      const next = await api.saveModProfile(clean, enabledSlugs, orderedSlugs);
      onProfilesChanged(next);
      setNewProfileName("");
      setShowNewProfile(false);
      onToast(`${clean} ✓`);
    } catch (e) {
      onToast(String(e), true);
    }
  };

  const handleApplySavedProfile = async (profileId: string) => {
    setBulkBusy(true);
    try {
      const res = await api.applyModProfile(profileId);
      onProfilesChanged(res.profiles);
      onModsChanged(res.overview.mods, res.overview.conflicts);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setBulkBusy(false);
    }
  };

  const handleDeleteSavedProfile = async (profileId: string, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      const next = await api.deleteModProfile(profileId);
      onProfilesChanged(next);
    } catch (err) {
      onToast(String(err), true);
    }
  };

  const handleCopyShareCode = async () => {
    const repoEnabled = mods
      .filter((m) => m.enabled && !m.slug.startsWith("local-"))
      .map((m) => m.slug);
    if (repoEnabled.length === 0) {
      onToast(
        lang === "tr"
          ? "Paylaşmak için en az 1 aktif GTA6Repo modu olmalıdır."
          : "Enable at least 1 GTA6Repo mod to copy a share code.",
        true
      );
      return;
    }
    const activeProf = profilesState.profiles.find(
      (p) => p.id === profilesState.active_profile_id
    );
    const code = encodeShareableProfileCode(
      activeProf?.name || "GTA6Repo Pack",
      repoEnabled
    );
    await navigator.clipboard.writeText(code);
    onToast(t(lang, "profileCopiedMsg"));
  };

  const handleImportCodeSubmit = async () => {
    const decoded = decodeShareableProfileCode(importCodeText);
    if (!decoded) {
      onToast(t(lang, "invalidPackCodeMsg"), true);
      return;
    }
    setShowImportBox(false);
    setImportCodeText("");
    await onImportPackSlugs(decoded.name, decoded.slugs);
  };

  return (
    <div className="space-y-5">
      {/* Header Row */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-[#14111D]">{t(lang, "navMyMods")}</h2>
          <p className="text-xs text-[#5B546B]">
            {lang === "tr"
              ? "Modları tek tıkla aç/kapat, güncellemeleri tara, yükleme sırasını veya .ini ayarlarını düzenle."
              : "Toggle mods per launch, scan for updates, adjust load order, or edit .ini configurations."}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {modsVaultDir && (
            <button
              onClick={() =>
                api.openInExplorer(modsVaultDir, false).catch((e) =>
                  onToast(String(e), true)
                )
              }
              title={t(lang, "openFolderBtn")}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[#E2D8F0] bg-white px-3 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
            >
              <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
            </button>
          )}
          <button
            disabled={checkingUpdates || bulkBusy}
            onClick={onCheckUpdates}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[#E2D8F0] bg-white px-3.5 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw className={`h-3.5 w-3.5 text-[#E11D64] ${checkingUpdates ? "animate-spin" : ""}`} />
            {checkingUpdates ? t(lang, "checkingUpdatesBtn") : t(lang, "checkUpdatesBtn")}
          </button>

          {updateEntries.length > 0 && (
            <button
              disabled={!!installingSlug || bulkBusy}
              onClick={handleUpdateAll}
              className="inline-flex items-center gap-1.5 rounded-xl bg-[#E11D64] px-3.5 py-2 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
            >
              <Download className="h-3.5 w-3.5" />
              {t(lang, "updateAllBtn")} ({updateEntries.length})
            </button>
          )}

          <button
            onClick={handleInstallZip}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[#FBCFE8] bg-[#FCE7F3] px-3.5 py-2 text-xs font-bold text-[#BE1250] hover:bg-[#FBCFE8]/70 cursor-pointer"
          >
            <Upload className="h-3.5 w-3.5" />
            {t(lang, "installLocalZipBtn")}
          </button>
        </div>
      </div>

      {isExternalZipHover && (
        <div className="flex items-center justify-center gap-2.5 rounded-2xl border-2 border-dashed border-[#E11D64] bg-[#FCE7F3]/75 p-5 text-xs font-extrabold text-[#BE1250]">
          <Upload className="h-4 w-4 animate-bounce text-[#E11D64]" />
          <span>{t(lang, "dropZipBannerText")}</span>
        </div>
      )}

      {showImportBox && (
        <div className="flex flex-wrap items-center gap-2 rounded-xl border border-teal-200 bg-teal-50/70 p-3">
          <input
            value={importCodeText}
            onChange={(e) => setImportCodeText(e.target.value)}
            placeholder={t(lang, "importCodePlaceholder")}
            className="min-w-[240px] flex-1 rounded-lg border border-[#E2D8F0] bg-white px-3 py-1.5 font-mono text-xs text-[#14111D] outline-none focus:border-[#0D9488]"
          />
          <button
            disabled={!importCodeText.trim() || bulkBusy}
            onClick={handleImportCodeSubmit}
            className="rounded-lg bg-[#0D9488] px-3.5 py-1.5 text-xs font-bold text-white hover:bg-teal-700 disabled:opacity-50 cursor-pointer"
          >
            {t(lang, "installPackBtn")}
          </button>
        </div>
      )}

      {settingConflicts.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-xs text-amber-900">
          <div className="flex items-start gap-2 min-w-0 flex-1">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600" />
            <div className="space-y-0.5 min-w-0">
              <div className="font-extrabold">{t(lang, "smartGuardTitle")}</div>
              <div className="text-[11px] text-amber-800">
                {settingConflicts[0].detail}
              </div>
            </div>
          </div>
          {onResolveSettingConflicts && (
            <button
              type="button"
              onClick={onResolveSettingConflicts}
              className="shrink-0 rounded-lg bg-[#E11D64] px-3 py-1.5 text-[11px] font-bold text-white hover:bg-[#BE1250] cursor-pointer"
            >
              {t(lang, "smartGuardOptimizeBtn")}
            </button>
          )}
        </div>
      )}

      {/* Multi-Profile Switcher + Filter + Bulk Toggle Bar */}
      <div className="rounded-xl border border-[#EAE3F4] bg-white p-3.5 space-y-3 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <span className="inline-flex items-center gap-1 text-[11px] font-bold uppercase text-[#7C7386]">
              <Layers className="h-3.5 w-3.5 text-[#E11D64]" />
              {t(lang, "profileLabel")}:
            </span>
            {mods.length > 0 && (
              <div className="inline-flex flex-wrap rounded-lg border border-[#EAE3F4] bg-[#F6F3FB] p-0.5 gap-0.5">
                <button
                  disabled={bulkBusy}
                  onClick={() => handleSwitchProfile("modded")}
                  className={`rounded-md px-2.5 py-1 text-xs font-bold transition cursor-pointer ${
                    !isVanillaActive && !profilesState.active_profile_id
                      ? "bg-[#E11D64] text-white"
                      : "text-[#5B546B] hover:text-[#14111D]"
                  }`}
                >
                  {t(lang, "profileModded")} ({enabledCount})
                </button>
                <button
                  disabled={bulkBusy}
                  onClick={() => handleSwitchProfile("vanilla")}
                  className={`inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-bold transition cursor-pointer ${
                    isVanillaActive
                      ? "bg-[#0D9488] text-white"
                      : "text-[#5B546B] hover:text-[#14111D]"
                  }`}
                >
                  <ShieldCheck className="h-3 w-3" />
                  {t(lang, "profileVanilla")}
                </button>
                {profilesState.profiles.map((prof) => {
                  const isAct =
                    !isVanillaActive && profilesState.active_profile_id === prof.id;
                  return (
                    <span
                      key={prof.id}
                      onClick={() => !bulkBusy && handleApplySavedProfile(prof.id)}
                      className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-bold transition cursor-pointer ${
                        isAct
                          ? "bg-[#7C3AED] text-white"
                          : "text-[#4F4858] hover:bg-white hover:text-[#14111D]"
                      }`}
                    >
                      <span>
                        {prof.name} ({prof.enabled_slugs.length})
                      </span>
                      <button
                        type="button"
                        onClick={(e) => handleDeleteSavedProfile(prof.id, e)}
                        className={`rounded p-0.5 ${
                          isAct
                            ? "text-white/80 hover:text-white"
                            : "text-[#847C96] hover:text-rose-600"
                        } cursor-pointer`}
                        title="Delete profile"
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </span>
                  );
                })}
              </div>
            )}

            {mods.length > 0 && (
              <>
                <button
                  onClick={() => setShowNewProfile((v) => !v)}
                  className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1 text-[11px] font-bold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                >
                  <Plus className="h-3 w-3 text-[#E11D64]" />
                  {t(lang, "saveProfileBtn").replace(/^\+\s*/, "")}
                </button>
                <button
                  onClick={handleCopyShareCode}
                  className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-1 text-[11px] font-semibold text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
                >
                  <Copy className="h-3 w-3 text-[#0D9488]" />
                  {t(lang, "shareProfileBtn")}
                </button>
              </>
            )}

            <button
              onClick={() => setShowImportBox((v) => !v)}
              className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-1 text-[11px] font-semibold text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
            >
              <FolderInput className="h-3 w-3 text-[#0D9488]" />
              {t(lang, "importProfileBtn")}
            </button>
          </div>

          {mods.length > 0 && (
            <div className="flex flex-1 flex-wrap items-center justify-end gap-2 min-w-[220px]">
              <div className="relative flex-1 max-w-xs">
                <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-[#847C96]" />
                <input
                  value={filterText}
                  onChange={(e) => setFilterText(e.target.value)}
                  placeholder={t(lang, "searchInstalledPlaceholder")}
                  className="w-full rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] py-1.5 pl-8 pr-7 text-xs text-[#14111D] placeholder-[#847C96] outline-none focus:border-[#E11D64]"
                />
                {filterText.length > 0 && (
                  <button
                    type="button"
                    onClick={() => setFilterText("")}
                    className="absolute right-2 top-2 text-[#847C96] hover:text-[#14111D] cursor-pointer"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>
              <button
                disabled={bulkBusy}
                onClick={() => handleBulkToggle(true)}
                className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1.5 text-[11px] font-semibold text-[#14111D] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
              >
                <CheckSquare className="h-3.5 w-3.5 text-[#0D9488]" />
                {t(lang, "enableAllBtn")}
              </button>
              <button
                disabled={bulkBusy}
                onClick={() => handleBulkToggle(false)}
                className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1.5 text-[11px] font-semibold text-[#5B546B] hover:bg-[#EAE3F4] disabled:opacity-50 cursor-pointer"
              >
                <Square className="h-3.5 w-3.5" />
                {t(lang, "disableAllBtn")}
              </button>
            </div>
          )}
        </div>

        {showNewProfile && (
          <div className="flex flex-wrap items-center gap-2 border-t border-[#EAE3F4] pt-2.5">
            <input
              value={newProfileName}
              onChange={(e) => setNewProfileName(e.target.value)}
              placeholder={t(lang, "profileNamePlaceholder")}
              className="min-w-[200px] flex-1 rounded-lg border border-[#E2D8F0] bg-[#F6F3FB] px-3 py-1.5 text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
            <button
              disabled={!newProfileName.trim()}
              onClick={handleSaveCurrentProfile}
              className="rounded-lg bg-[#E11D64] px-3.5 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
            >
              {t(lang, "saveBtn")}
            </button>
          </div>
        )}
      </div>

      {conflicts.length > 0 && (
        <div className="rounded-xl border border-rose-200 bg-rose-50 p-4 space-y-1.5">
          <div className="flex items-center gap-2 text-xs font-bold text-rose-700">
            <AlertTriangle className="h-4 w-4" />
            {t(lang, "conflictWarningTitle")}
          </div>
          {conflicts.map((c, i) => (
            <div key={i} className="text-xs text-rose-800">
              <code>{c.relative_path}</code> — <strong>{c.first_mod_slug}</strong> &{" "}
              <strong>{c.second_mod_slug}</strong>
            </div>
          ))}
        </div>
      )}

      {mods.length === 0 ? (
        <div
          onClick={handleInstallZip}
          className="rounded-xl border border-dashed border-[#D9CEEB] bg-white p-10 text-center text-xs text-[#5B546B] space-y-2 transition hover:border-[#E11D64]/50 cursor-pointer"
        >
          <div className="font-semibold text-[#14111D]">
            {t(lang, "noInstalledMods")}
          </div>
          <div className="text-[11px] text-[#7C7386]">
            {t(lang, "dropZipSubHint")}
          </div>
        </div>
      ) : (
        <div className="space-y-2">
          {filteredMods.map((mod) => {
            const origIdx = mods.findIndex((m) => m.slug === mod.slug);
            const upd = modUpdates[mod.slug];
            const isUpdatingThis = installingSlug === mod.slug;
            const canDrag = !filterText.trim() && mods.length > 1;
            const isDragTarget =
              dragOverSlug === mod.slug && dragSlug && dragSlug !== mod.slug;

            return (
              <div
                key={mod.slug}
                draggable={canDrag}
                onDragStart={() => {
                  if (!canDrag) return;
                  setDragSlug(mod.slug);
                }}
                onDragOver={(e) => {
                  if (!canDrag || !dragSlug || dragSlug === mod.slug) return;
                  e.preventDefault();
                  setDragOverSlug(mod.slug);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  const fromSlug = dragSlug;
                  setDragSlug(null);
                  setDragOverSlug(null);
                  if (fromSlug && fromSlug !== mod.slug && origIdx >= 0) {
                    handleMove(fromSlug, origIdx);
                  }
                }}
                onDragEnd={() => {
                  setDragSlug(null);
                  setDragOverSlug(null);
                }}
                className={`flex flex-wrap items-center justify-between gap-4 rounded-xl border p-3.5 transition ${
                  isDragTarget
                    ? "border-[#E11D64] bg-[#FCE7F3]/35 ring-2 ring-[#E11D64]/20"
                    : mod.enabled
                    ? "border-[#EAE3F4] bg-white shadow-[0_1px_2px_rgba(20,17,29,0.04)]"
                    : "border-[#EAE3F4] bg-[#F6F3FB]/80 opacity-70"
                }`}
              >
                <div className="flex items-center gap-3 min-w-0">
                  {canDrag && (
                    <span
                      title={t(lang, "dragReorderTip")}
                      className="cursor-grab text-[#847C96] hover:text-[#14111D] active:cursor-grabbing"
                    >
                      <GripVertical className="h-4 w-4" />
                    </span>
                  )}

                  {/* Modern iOS / Steam Toggle Switch */}
                  <button
                    type="button"
                    role="switch"
                    aria-checked={mod.enabled}
                    onClick={() => handleToggle(mod.slug, !mod.enabled)}
                    className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition cursor-pointer ${
                      mod.enabled ? "bg-[#E11D64]" : "bg-[#D9CEEB]"
                    }`}
                  >
                    <span
                      className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white shadow-xs transition ${
                        mod.enabled ? "translate-x-4.5" : "translate-x-1"
                      }`}
                    />
                  </button>

                  {/* Mod Thumbnail / Kind Tile */}
                  {mod.thumbnail_url ? (
                    <img
                      src={mod.thumbnail_url}
                      alt={mod.title}
                      className="h-10 w-14 shrink-0 rounded-lg border border-[#EAE3F4] object-cover"
                    />
                  ) : (
                    <div
                      className={`flex h-10 w-11 shrink-0 items-center justify-center rounded-lg border text-[10px] font-extrabold ${
                        mod.kind === "vise-plugin"
                          ? "border-[#FBCFE8] bg-[#FCE7F3] text-[#BE1250]"
                          : mod.kind === "asi-plugin"
                          ? "border-teal-200 bg-teal-50 text-[#0D9488]"
                          : "border-[#DDD6FE] bg-[#F5F3FF] text-[#6D28D9]"
                      }`}
                    >
                      {mod.kind === "vise-plugin"
                        ? "VISE"
                        : mod.kind === "asi-plugin"
                        ? "ASI"
                        : "OVL"}
                    </div>
                  )}

                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="rounded bg-[#F3EEF9] px-1.5 py-0.5 font-mono text-[10px] font-bold text-[#7C7386]">
                        #{origIdx + 1}
                      </span>
                      <span className="truncate text-sm font-bold text-[#14111D]">
                        {mod.title}
                      </span>
                      <span className="rounded bg-[#F3EEF9] px-2 py-0.5 font-mono text-[10px] font-semibold text-[#5B546B]">
                        v{mod.version}
                      </span>
                      <span className="rounded border border-[#FBCFE8] bg-[#FCE7F3] px-2 py-0.5 text-[10px] font-bold uppercase text-[#BE1250]">
                        {mod.kind === "vise-plugin"
                          ? "VISE v1.0"
                          : mod.kind === "asi-plugin"
                          ? "ASI"
                          : "OVERLAY"}
                      </span>
                    </div>
                    <div className="truncate text-[11px] text-[#7C7386]">
                      {mod.author} • {mod.slug}
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {upd && (
                    <button
                      disabled={isUpdatingThis}
                      onClick={() => onUpdateMod(mod.slug, upd.latestVersionId)}
                      className="inline-flex items-center gap-1 rounded-lg bg-[#E11D64] px-3 py-1.5 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                    >
                      <Download className="h-3.5 w-3.5" />
                      {isUpdatingThis
                        ? t(lang, "installingBtn")
                        : `${t(lang, "updateBtn")} v${upd.latestVersion}`}
                    </button>
                  )}
                  {mod.config_files.length > 0 && (
                    <button
                      onClick={() => openConfigEditor(mod.config_files[0])}
                      className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-3 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                    >
                      <FileSliders className="h-3.5 w-3.5 text-[#E11D64]" />
                      {t(lang, "editConfigBtn")}
                    </button>
                  )}
                  <button
                    onClick={() =>
                      api.openInExplorer(mod.install_root, false).catch((e) =>
                        onToast(String(e), true)
                      )
                    }
                    title={t(lang, "openFolderBtn")}
                    className="rounded-lg border border-[#EAE3F4] bg-[#F9F7FC] p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                  </button>
                  <button
                    disabled={origIdx <= 0}
                    onClick={() => handleMove(mod.slug, origIdx - 1)}
                    className="rounded-lg border border-[#EAE3F4] bg-[#F9F7FC] p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] disabled:opacity-30 cursor-pointer"
                  >
                    <ArrowUp className="h-3.5 w-3.5" />
                  </button>
                  <button
                    disabled={origIdx < 0 || origIdx >= mods.length - 1}
                    onClick={() => handleMove(mod.slug, origIdx + 1)}
                    className="rounded-lg border border-[#EAE3F4] bg-[#F9F7FC] p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] disabled:opacity-30 cursor-pointer"
                  >
                    <ArrowDown className="h-3.5 w-3.5" />
                  </button>
                  <button
                    onClick={() => handleRemove(mod.slug)}
                    className="inline-flex items-center gap-1 rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1.5 text-xs font-semibold text-rose-700 hover:bg-rose-100 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    {t(lang, "uninstallBtn")}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Archive Pre-Install Preview & Overwrite Warning Modal */}
      {archivePreviewPrompt && (
        <div
          onClick={() => !installingArchive && setArchivePreviewPrompt(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#14111D]/45 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop flex w-full max-w-2xl flex-col rounded-2xl border border-[#EAE3F4] bg-white p-5 space-y-3.5 shadow-2xl"
          >
            <div className="flex items-center justify-between gap-2">
              <div>
                <h4 className="text-sm font-extrabold text-[#14111D]">
                  {lang === "tr"
                    ? "Kurulum Öncesi Arşiv Önizleme"
                    : "Pre-Install Archive Preview"}
                </h4>
                <div className="text-xs font-mono text-[#7C7386]">
                  {archivePreviewPrompt.preview.file_name} &bull;{" "}
                  {archivePreviewPrompt.preview.total_files}{" "}
                  {lang === "tr" ? "dosya" : "files"} &bull;{" "}
                  {(archivePreviewPrompt.preview.total_bytes / (1024 * 1024)).toFixed(2)} MB
                </div>
              </div>
              {archivePreviewPrompt.zipPaths.length > 1 && (
                <span className="rounded-full bg-[#F3EEF9] px-2.5 py-0.5 text-[11px] font-bold text-[#5B546B]">
                  +{archivePreviewPrompt.zipPaths.length - 1} {lang === "tr" ? "ek arşiv" : "more"}
                </span>
              )}
            </div>

            {archivePreviewPrompt.preview.overwrite_targets.length > 0 && (
              <div className="rounded-xl border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900 space-y-1">
                <div className="font-extrabold">
                  {lang === "tr"
                    ? `⚠️ Üzerine Yazılacak Mevcut Dosyalar (${archivePreviewPrompt.preview.overwrite_targets.length})`
                    : `⚠️ Existing Files That Will Be Overwritten (${archivePreviewPrompt.preview.overwrite_targets.length})`}
                </div>
                <div className="max-h-24 overflow-y-auto font-mono text-[11px] space-y-0.5">
                  {archivePreviewPrompt.preview.overwrite_targets.map((p) => (
                    <div key={p} className="truncate">{p}</div>
                  ))}
                </div>
              </div>
            )}

            {archivePreviewPrompt.preview.has_executables.length > 0 && (
              <div className="rounded-xl border border-rose-300 bg-rose-50 p-3 text-xs text-rose-900 space-y-1">
                <div className="font-extrabold">
                  {lang === "tr"
                    ? `🛡️ Çalıştırılabilir Dosya Tespit Edildi (${archivePreviewPrompt.preview.has_executables.length})`
                    : `🛡️ Executable Files Detected (${archivePreviewPrompt.preview.has_executables.length})`}
                </div>
                <div className="max-h-20 overflow-y-auto font-mono text-[11px]">
                  {archivePreviewPrompt.preview.has_executables.join(", ")}
                </div>
              </div>
            )}

            <div className="max-h-56 overflow-y-auto rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-2.5 font-mono text-[11px] space-y-1">
              {archivePreviewPrompt.preview.entries.map((ent) => (
                <div
                  key={ent.path}
                  className="flex items-center justify-between gap-2 border-b border-[#EAE3F4]/70 pb-1 last:border-b-0 last:pb-0"
                >
                  <span
                    className={`truncate ${
                      ent.will_overwrite
                        ? "font-bold text-amber-700"
                        : ent.is_executable
                        ? "font-bold text-rose-700"
                        : "text-[#14111D]"
                    }`}
                  >
                    {ent.path}
                  </span>
                  <span className="shrink-0 text-[#7C7386]">
                    {ent.size_bytes >= 1024 * 1024
                      ? `${(ent.size_bytes / (1024 * 1024)).toFixed(1)} MB`
                      : `${Math.max(1, Math.round(ent.size_bytes / 1024))} KB`}
                  </span>
                </div>
              ))}
            </div>

            <div className="flex justify-end gap-2.5 pt-1">
              <button
                type="button"
                disabled={installingArchive}
                onClick={() => setArchivePreviewPrompt(null)}
                className="rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer disabled:opacity-50"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                type="button"
                disabled={installingArchive}
                onClick={confirmArchivePreviewInstall}
                className="rounded-lg bg-[#E11D64] px-5 py-2 text-xs font-bold text-white hover:bg-[#BE1250] cursor-pointer disabled:opacity-50"
              >
                {installingArchive
                  ? lang === "tr"
                    ? "Kuruluyor..."
                    : "Installing..."
                  : lang === "tr"
                  ? "Onayla ve Kur"
                  : "Confirm & Install"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Built-in .INI Config Modal Editor */}
      {editingPath && (
        <div
          onClick={() => setEditingPath(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#14111D]/45 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop flex w-full max-w-2xl flex-col rounded-2xl border border-[#EAE3F4] bg-white p-5 space-y-4 shadow-2xl"
          >
            <div className="truncate font-mono text-xs font-semibold text-[#E11D64]">
              {editingPath}
            </div>
            <textarea
              value={editingContent}
              onChange={(e) => setEditingContent(e.target.value)}
              rows={16}
              className="w-full rounded-xl border border-[#E2D8F0] bg-[#F6F3FB] p-3.5 font-mono text-xs text-[#14111D] outline-none focus:border-[#E11D64]"
            />
            <div className="flex justify-end gap-2.5">
              <button
                onClick={() => setEditingPath(null)}
                className="rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
              >
                {t(lang, "cancelBtn")}
              </button>
              <button
                onClick={saveConfigEditor}
                className="rounded-lg bg-[#E11D64] px-5 py-2 text-xs font-bold text-white hover:bg-[#BE1250] cursor-pointer"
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
