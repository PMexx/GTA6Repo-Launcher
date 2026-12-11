import { listen } from "@tauri-apps/api/event";
import {
  Camera,
  Copy,
  FolderOpen,
  Maximize2,
  RefreshCw,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import { type Lang, t } from "../i18n";
import type { LauncherConfig, ScreenshotEntry } from "../types";
import { formatBytes } from "../utils/modHelpers";

interface GalleryViewProps {
  lang: Lang;
  config: LauncherConfig;
  screenshotsDir: string | null;
  onUpdateConfig: (next: LauncherConfig) => Promise<void>;
  onToast: (msg: string, isError?: boolean) => void;
}

export function GalleryView({
  lang,
  config,
  screenshotsDir,
  onUpdateConfig,
  onToast,
}: GalleryViewProps) {
  const [items, setItems] = useState<ScreenshotEntry[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [lightboxItem, setLightboxItem] = useState<ScreenshotEntry | null>(null);
  const [capturing, setCapturing] = useState(false);

  const loadScreenshots = async () => {
    try {
      const list = await api.listScreenshots();
      setItems(list);
      for (const item of list.slice(0, 24)) {
        if (!thumbs[item.file_name]) {
          api
            .readScreenshotDataUrl(item.file_name)
            .then((url) => {
              setThumbs((prev) => ({ ...prev, [item.file_name]: url }));
            })
            .catch(() => {});
        }
      }
    } catch (e) {
      onToast(String(e), true);
    }
  };

  useEffect(() => {
    loadScreenshots();
    const unsub = listen<ScreenshotEntry>("screenshot-captured", () => {
      loadScreenshots();
    });
    return () => {
      unsub.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!lightboxItem) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLightboxItem(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lightboxItem]);

  const handleCaptureNow = async () => {
    setCapturing(true);
    try {
      const saved = await api.captureScreenshotNow();
      await loadScreenshots();
      onToast(`${t(lang, "screenshotSavedMsg")} ${saved.file_name}`);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setCapturing(false);
    }
  };

  const handleCopyImage = async (item: ScreenshotEntry, e?: React.MouseEvent) => {
    e?.stopPropagation();
    try {
      const dataUrl =
        thumbs[item.file_name] || (await api.readScreenshotDataUrl(item.file_name));
      const resp = await fetch(dataUrl);
      const blob = await resp.blob();
      await navigator.clipboard.write([
        new ClipboardItem({ [blob.type || "image/png"]: blob }),
      ]);
      onToast(t(lang, "imageCopiedMsg"));
    } catch (err) {
      onToast(String(err), true);
    }
  };

  const handleDelete = async (item: ScreenshotEntry, e?: React.MouseEvent) => {
    e?.stopPropagation();
    try {
      await api.deleteScreenshot(item.file_name);
      if (lightboxItem?.file_name === item.file_name) {
        setLightboxItem(null);
      }
      setItems((prev) => prev.filter((x) => x.file_name !== item.file_name));
    } catch (err) {
      onToast(String(err), true);
    }
  };

  const handleOpenScreenshotsFolder = async () => {
    const dir = screenshotsDir || items[0]?.path;
    if (!dir) return;
    try {
      await api.openInExplorer(dir, Boolean(!screenshotsDir && items[0]?.path));
    } catch (e) {
      onToast(String(e), true);
    }
  };

  return (
    <div className="space-y-5">
      {/* Header Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-white p-5 shadow-[0_1px_2px_rgba(20,17,29,0.04)]">
        <div>
          <h2 className="text-base font-bold text-[#14111D]">
            {t(lang, "galleryTitle")}
          </h2>
          <p className="text-xs text-[#5B546B]">{t(lang, "gallerySubtitle")}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <label className="inline-flex items-center gap-2 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3 py-2 text-xs font-semibold text-[#14111D] cursor-pointer">
            <input
              type="checkbox"
              checked={config.f12_screenshot_enabled !== false}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  f12_screenshot_enabled: e.target.checked,
                })
              }
              className="h-4 w-4 accent-[#E11D64] cursor-pointer"
            />
            <span>{t(lang, "f12ToggleLabel")}</span>
          </label>

          <button
            disabled={capturing}
            onClick={handleCaptureNow}
            className="inline-flex items-center gap-1.5 rounded-xl bg-[#E11D64] px-3.5 py-2 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
          >
            <Camera className="h-3.5 w-3.5" />
            {t(lang, "captureNowBtn")}
          </button>

          {(screenshotsDir || items.length > 0) && (
            <button
              onClick={handleOpenScreenshotsFolder}
              className="inline-flex items-center gap-1.5 rounded-xl border border-[#E2D8F0] bg-[#F3EEF9] px-3.5 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
            >
              <FolderOpen className="h-3.5 w-3.5 text-[#E11D64]" />
              {t(lang, "openFolderBtn")}
            </button>
          )}

          <button
            onClick={loadScreenshots}
            className="rounded-xl border border-[#E2D8F0] bg-white p-2 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
            title="Refresh"
          >
            <RefreshCw className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* Screenshots Grid */}
      {items.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[#D9CEEB] bg-white p-14 text-center text-xs text-[#5B546B]">
          {t(lang, "emptyGalleryMsg")}
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
          {items.map((item) => {
            const src = thumbs[item.file_name];
            const dateStr = item.created_unix
              ? new Date(item.created_unix * 1000).toLocaleString(
                  lang === "tr" ? "tr-TR" : "en-US"
                )
              : "";
            return (
              <div
                key={item.file_name}
                onClick={() => setLightboxItem(item)}
                className="group flex flex-col overflow-hidden rounded-xl border border-[#EAE3F4] bg-white shadow-[0_1px_2px_rgba(20,17,29,0.04)] transition hover:border-[#D9CEEB] cursor-pointer"
              >
                <div className="relative aspect-video w-full overflow-hidden bg-[#14111D]">
                  {src ? (
                    <img
                      src={src}
                      alt={item.file_name}
                      className="h-full w-full object-cover transition duration-300 group-hover:scale-105"
                    />
                  ) : (
                    <div className="flex h-full items-center justify-center text-xs text-slate-400">
                      PNG...
                    </div>
                  )}
                  <span className="absolute right-2 top-2 rounded bg-black/70 px-2 py-0.5 font-mono text-[10px] font-bold text-white">
                    {item.width > 0 ? `${item.width}×${item.height}` : "PNG"}
                  </span>
                </div>

                <div className="flex items-center justify-between gap-2 p-3 text-xs">
                  <div className="min-w-0">
                    <div className="truncate font-mono text-[11px] font-bold text-[#14111D]">
                      {item.file_name}
                    </div>
                    <div className="text-[10px] text-[#7C7386]">
                      {formatBytes(item.size_bytes)}
                      {dateStr ? ` • ${dateStr}` : ""}
                    </div>
                  </div>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={(e) => handleCopyImage(item, e)}
                      title={t(lang, "copyImageBtn")}
                      className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-[#F3EEF9] px-2.5 py-1 text-[11px] font-bold text-[#14111D] hover:bg-[#EAE3F4] cursor-pointer"
                    >
                      <Copy className="h-3 w-3 text-[#E11D64]" />
                    </button>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        api.openInExplorer(item.path, true).catch(() => {});
                      }}
                      title={t(lang, "openFolderBtn")}
                      className="rounded-lg border border-[#EAE3F4] bg-white p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
                    >
                      <FolderOpen className="h-3 w-3" />
                    </button>
                    <button
                      type="button"
                      onClick={(e) => handleDelete(item, e)}
                      className="rounded-lg border border-rose-200 bg-rose-50 p-1.5 text-rose-700 hover:bg-rose-100 cursor-pointer"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Fullscreen Lightbox Preview */}
      {lightboxItem && (
        <div
          onClick={() => setLightboxItem(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-xs p-6"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-modal-pop flex max-h-full w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-[#33294F] bg-[#14111D] shadow-2xl"
          >
            <div className="flex items-center justify-between border-b border-white/10 px-5 py-3 text-xs text-white">
              <div className="flex items-center gap-2 font-mono">
                <Maximize2 className="h-3.5 w-3.5 text-[#E11D64]" />
                <span>{lightboxItem.file_name}</span>
                {lightboxItem.width > 0 && (
                  <span className="text-slate-400">
                    ({lightboxItem.width}×{lightboxItem.height} •{" "}
                    {formatBytes(lightboxItem.size_bytes)})
                  </span>
                )}
              </div>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => handleCopyImage(lightboxItem)}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-3 py-1.5 font-bold text-white hover:bg-[#BE1250] cursor-pointer"
                >
                  <Copy className="h-3.5 w-3.5" />
                  {t(lang, "copyImageBtn")}
                </button>
                <button
                  onClick={() =>
                    api.openInExplorer(lightboxItem.path, true).catch(() => {})
                  }
                  className="inline-flex items-center gap-1.5 rounded-lg bg-white/10 px-3 py-1.5 font-semibold text-white hover:bg-white/20 cursor-pointer"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                  {t(lang, "openFolderBtn")}
                </button>
                <button
                  onClick={() => setLightboxItem(null)}
                  className="rounded-lg p-1.5 text-slate-300 hover:bg-white/10 hover:text-white cursor-pointer"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>
            <div className="flex-1 overflow-auto p-3 flex items-center justify-center bg-black">
              {thumbs[lightboxItem.file_name] && (
                <img
                  src={thumbs[lightboxItem.file_name]}
                  alt={lightboxItem.file_name}
                  className="max-h-[75vh] w-auto rounded-lg object-contain"
                />
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

