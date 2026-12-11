import {
  AlertTriangle,
  Bookmark,
  Box,
  Bug,
  Car,
  Check,
  Code2,
  Crosshair,
  Download,
  ExternalLink,
  Heart,
  Layers,
  Link2,
  Map as MapIcon,
  Package,
  Palette,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Star,
  User,
  Volume2,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../api/tauri";
import { SafeMarkdown } from "../components/SafeMarkdown";
import { type Lang, t } from "../i18n";
import type {
  AccountSyncState,
  CollectionDetailResponse,
  CollectionSummary,
  InstalledMod,
  ModCategory,
  ModDetail,
  ModSummary,
} from "../types";
import { computeModInstallStatus, formatBytes } from "../utils/modHelpers";

function AutoModCover({
  title,
  categorySlug,
  categoryName,
  large = false,
}: {
  title: string;
  categorySlug: string;
  categoryName: string;
  large?: boolean;
}) {
  const slug = (categorySlug || "").toLowerCase();
  const cfg =
    slug === "graphics-reshade"
      ? {
          grad: "from-[#2D124D] via-[#9D174D] to-[#1E1B4B]",
          Icon: Sparkles,
        }
      : slug === "vehicles"
      ? {
          grad: "from-[#1F122B] via-[#9F1239] to-[#C2410C]",
          Icon: Car,
        }
      : slug === "scripts-plugins"
      ? {
          grad: "from-[#0F172A] via-[#0F766E] to-[#115E59]",
          Icon: Code2,
        }
      : slug === "maps-locations"
      ? {
          grad: "from-[#0C192C] via-[#0369A1] to-[#1E3A8A]",
          Icon: MapIcon,
        }
      : slug === "weapons"
      ? {
          grad: "from-[#18181B] via-[#7F1D1D] to-[#3F3F46]",
          Icon: Crosshair,
        }
      : slug === "player-skins"
      ? {
          grad: "from-[#2E1065] via-[#BE185D] to-[#701A75]",
          Icon: User,
        }
      : slug === "audio-radio"
      ? {
          grad: "from-[#1E1B4B] via-[#6D28D9] to-[#312E81]",
          Icon: Volume2,
        }
      : slug === "paint-jobs"
      ? {
          grad: "from-[#3B0764] via-[#DB2777] to-[#F97316]",
          Icon: Palette,
        }
      : {
          grad: "from-[#1C1033] via-[#831843] to-[#0F172A]",
          Icon: Box,
        };
  const Icon = cfg.Icon;
  return (
    <div
      className={`relative flex h-full w-full flex-col justify-between overflow-hidden bg-gradient-to-br ${cfg.grad} ${
        large ? "p-5" : "p-3.5"
      } text-white`}
    >
      <div
        className="pointer-events-none absolute inset-0 opacity-30"
        style={{
          backgroundImage:
            "radial-gradient(rgba(255,255,255,0.22) 1px, transparent 1px)",
          backgroundSize: "16px 16px",
        }}
      />
      <Icon
        className={`pointer-events-none absolute -bottom-3 -right-2 rotate-[-10deg] text-white/15 ${
          large ? "h-28 w-28" : "h-20 w-20"
        }`}
      />
      <div className="relative z-10 inline-flex w-fit items-center gap-1.5 rounded-full border border-white/20 bg-black/30 px-2.5 py-0.5 text-[10px] font-bold uppercase tracking-wider backdrop-blur-xs">
        <Icon className="h-3 w-3" />
        <span>{categoryName}</span>
      </div>
      <div
        className={`relative z-10 line-clamp-2 max-w-[85%] font-extrabold leading-snug drop-shadow-sm ${
          large ? "text-base" : "text-xs"
        }`}
      >
        {title}
      </div>
    </div>
  );
}

interface ModHubViewProps {
  lang: Lang;
  account: AccountSyncState | null;
  openFavoritesRequested?: boolean;
  onClearFavoritesRequest?: () => void;
  onConnectAccount: () => void;
  onAccountSyncMutated: (updater: (prev: AccountSyncState) => AccountSyncState) => void;
  installedMods: InstalledMod[];
  installingSlug: string | null;
  installingPack: boolean;
  deepLinkOpenSlug: string | null;
  onClearDeepLinkOpen: () => void;
  deepLinkCollectionSlug: string | null;
  onClearDeepLinkCollection: () => void;
  onInstallMod: (slug: string, versionId?: number | null) => Promise<void>;
  onInstallCollectionPack: (packTitle: string, slugs: string[]) => Promise<void>;
  onOpenBugReport: (slug: string, modTitle: string, versionStr: string) => void;
  onToast: (msg: string, isError?: boolean) => void;
}

export function ModHubView({
  lang,
  account,
  openFavoritesRequested,
  onClearFavoritesRequest,
  onConnectAccount,
  onAccountSyncMutated,
  installedMods,
  installingSlug,
  installingPack,
  deepLinkOpenSlug,
  onClearDeepLinkOpen,
  deepLinkCollectionSlug,
  onClearDeepLinkCollection,
  onInstallMod,
  onInstallCollectionPack,
  onOpenBugReport,
  onToast,
}: ModHubViewProps) {
  const [categories, setCategories] = useState<ModCategory[]>([]);
  const [mods, setMods] = useState<ModSummary[]>([]);
  const [collections, setCollections] = useState<CollectionSummary[]>([]);
  const [drawerCollection, setDrawerCollection] =
    useState<CollectionDetailResponse | null>(null);
  const [offlineCache, setOfflineCache] = useState(false);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [page, setPage] = useState(1);
  const [totalPages, setTotalPages] = useState(1);
  const [totalMods, setTotalMods] = useState(0);
  const [search, setSearch] = useState("");
  const [selectedCat, setSelectedCat] = useState("all");
  const [sort, setSort] = useState("latest");
  const [drawerMod, setDrawerMod] = useState<ModDetail | null>(null);
  const [drawerTab, setDrawerTab] = useState<"overview" | "versions" | "relations">(
    "overview"
  );
  const [drawerLoading, setDrawerLoading] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (e.key === "Escape") {
        if (drawerMod || drawerLoading) {
          setDrawerMod(null);
          setDrawerLoading(false);
        } else if (drawerCollection) {
          setDrawerCollection(null);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [drawerMod, drawerLoading, drawerCollection]);

  useEffect(() => {
    api.fetchCategories().then(setCategories).catch(() => {});
  }, []);

  useEffect(() => {
    if (openFavoritesRequested) {
      setSelectedCat("__favorites__");
      onClearFavoritesRequest?.();
    }
  }, [openFavoritesRequested]);

  const likedSet = new Set<number>(account?.liked_mod_ids ?? []);
  const watchedSet = new Set<number>(account?.watched_mod_ids ?? []);

  const loadCatalog = async (targetPage = 1, append = false) => {
    if (append) {
      setLoadingMore(true);
    } else {
      setLoading(true);
    }
    try {
      if (selectedCat === "__collections__") {
        const cols = await api.fetchCollections();
        const qLower = search.trim().toLowerCase();
        const filteredCols = qLower
          ? cols.filter(
              (c) =>
                c.title.toLowerCase().includes(qLower) ||
                c.description.toLowerCase().includes(qLower) ||
                c.author.username.toLowerCase().includes(qLower)
            )
          : cols;
        setCollections(filteredCols);
        setPage(1);
        setTotalPages(1);
        setTotalMods(filteredCols.length);
        setOfflineCache(false);
        return;
      }
      if (selectedCat === "__favorites__") {
        if (!account) {
          setMods([]);
          setPage(1);
          setTotalPages(1);
          setTotalMods(0);
          setOfflineCache(false);
          return;
        }
        const res = await api.fetchFavoriteMods();
        const qLower = search.trim().toLowerCase();
        const filtered = qLower
          ? res.mods.filter(
              (m) =>
                m.title.toLowerCase().includes(qLower) ||
                (m.summary ?? "").toLowerCase().includes(qLower) ||
                m.author.username.toLowerCase().includes(qLower)
            )
          : res.mods;
        setMods(filtered);
        setPage(1);
        setTotalPages(1);
        setTotalMods(filtered.length);
        setOfflineCache(false);
        return;
      }
      const res = await api.fetchMods({
        q: search || undefined,
        category: selectedCat === "all" ? undefined : selectedCat,
        sort,
        page: targetPage,
        limit: 24,
      });
      if (append) {
        setMods((prev) => {
          const seen = new Set(prev.map((m) => m.id));
          const merged = [...prev];
          for (const item of res.mods) {
            if (!seen.has(item.id)) merged.push(item);
          }
          return merged;
        });
      } else {
        setMods(res.mods);
      }
      setPage(res.page || targetPage);
      setTotalPages(Math.max(1, res.total_pages || 1));
      setTotalMods(res.total ?? res.mods.length);
      setOfflineCache(res.from_offline_cache);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setLoading(false);
      setLoadingMore(false);
    }
  };

  useEffect(() => {
    const timer = setTimeout(() => {
      loadCatalog(1, false);
    }, 200);
    return () => clearTimeout(timer);
  }, [search, selectedCat, sort, account?.user.id]);

  const handleToggleLike = async (modId: number, slug: string, e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!account) {
      onToast(t(lang, "connectForActionMsg"));
      return;
    }
    try {
      const res = await api.toggleModLike(slug);
      setMods((prev) =>
        prev.map((m) =>
          m.id === modId ? { ...m, stats: { ...m.stats, likes: res.likes_count } } : m
        )
      );
      setDrawerMod((prev) =>
        prev && prev.id === modId
          ? { ...prev, stats: { ...prev.stats, likes: res.likes_count } }
          : prev
      );
      onAccountSyncMutated((prev) => {
        const nextLiked = res.liked
          ? Array.from(new Set([...prev.liked_mod_ids, modId]))
          : prev.liked_mod_ids.filter((id) => id !== modId);
        const favCount = new Set([...nextLiked, ...prev.watched_mod_ids]).size;
        return {
          ...prev,
          liked_mod_ids: nextLiked,
          favorites_count: favCount,
        };
      });
    } catch (err) {
      onToast(String(err), true);
    }
  };

  const handleToggleWatch = async (modId: number, slug: string, e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!account) {
      onToast(t(lang, "connectForActionMsg"));
      return;
    }
    try {
      const res = await api.toggleModWatch(slug);
      onAccountSyncMutated((prev) => {
        const nextWatched = res.watched
          ? Array.from(new Set([...prev.watched_mod_ids, modId]))
          : prev.watched_mod_ids.filter((id) => id !== modId);
        const favCount = new Set([...prev.liked_mod_ids, ...nextWatched]).size;
        return {
          ...prev,
          watched_mod_ids: nextWatched,
          favorites_count: favCount,
        };
      });
    } catch (err) {
      onToast(String(err), true);
    }
  };

  const handleRate = async (modId: number, slug: string, rating: number) => {
    if (!account) {
      onToast(t(lang, "connectForActionMsg"));
      return;
    }
    try {
      const res = await api.rateMod(slug, rating);
      setMods((prev) =>
        prev.map((m) =>
          m.id === modId
            ? {
                ...m,
                stats: {
                  ...m.stats,
                  rating_avg: res.rating_avg,
                  rating_count: res.rating_count,
                },
              }
            : m
        )
      );
      setDrawerMod((prev) =>
        prev && prev.id === modId
          ? {
              ...prev,
              stats: {
                ...prev.stats,
                rating_avg: res.rating_avg,
                rating_count: res.rating_count,
              },
            }
          : prev
      );
      onAccountSyncMutated((prev) => ({
        ...prev,
        ratings: { ...prev.ratings, [String(modId)]: res.user_rating },
      }));
      onToast(`${res.user_rating} ★ ✓`);
    } catch (err) {
      onToast(String(err), true);
    }
  };

  const openDetail = async (slug: string) => {
    setDrawerTab("overview");
    setDrawerLoading(true);
    try {
      const detail = await api.fetchModDetail(slug);
      setDrawerMod(detail);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setDrawerLoading(false);
    }
  };

  const openCollectionDrawer = async (colSlug: string) => {
    setDrawerLoading(true);
    try {
      const colDetail = await api.fetchCollectionDetail(colSlug);
      setDrawerMod(null);
      setDrawerCollection(colDetail);
    } catch (e) {
      onToast(String(e), true);
    } finally {
      setDrawerLoading(false);
    }
  };

  useEffect(() => {
    if (deepLinkOpenSlug) {
      openDetail(deepLinkOpenSlug);
      onClearDeepLinkOpen();
    }
  }, [deepLinkOpenSlug]);

  useEffect(() => {
    if (deepLinkCollectionSlug) {
      setSelectedCat("__collections__");
      openCollectionDrawer(deepLinkCollectionSlug);
      onClearDeepLinkCollection();
    }
  }, [deepLinkCollectionSlug]);

  return (
    <div className="space-y-5">
      {/* Search & Sort Bar */}
      <div className="flex flex-wrap items-center gap-3">
        <div className="relative flex-1 min-w-[260px]">
          <Search className="pointer-events-none absolute left-3.5 top-3 h-4 w-4 text-[#7C7386]" />
          <input
            ref={searchRef}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t(lang, "searchModsPlaceholder")}
            className="w-full rounded-xl border border-[#E2D8F0] bg-white py-2.5 pl-10 pr-9 text-xs text-[#14111D] placeholder-[#847C96] outline-none focus:border-[#E11D64]"
          />
          {search.length > 0 && (
            <button
              type="button"
              onClick={() => {
                setSearch("");
                searchRef.current?.focus();
              }}
              title={t(lang, "clearSearchTip")}
              className="absolute right-2.5 top-2.5 rounded-md p-0.5 text-[#7C7386] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
        <select
          value={sort}
          onChange={(e) => setSort(e.target.value)}
          className="rounded-xl border border-[#E2D8F0] bg-white px-3.5 py-2.5 text-xs font-semibold text-[#14111D] outline-none focus:border-[#E11D64]"
        >
          <option value="latest">{lang === "tr" ? "En Yeni" : "Latest"}</option>
          <option value="downloads">
            {lang === "tr" ? "En Çok İndirilen" : "Most Downloaded"}
          </option>
          <option value="popular">{lang === "tr" ? "Popüler" : "Popular"}</option>
        </select>
        <button
          onClick={() => loadCatalog(1, false)}
          className="rounded-xl border border-[#E2D8F0] bg-white p-2.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
          title="Refresh"
        >
          <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
        </button>
      </div>

      {/* Category Chips */}
      <div className="flex flex-wrap gap-2">
        <button
          onClick={() => setSelectedCat("all")}
          className={`rounded-full px-3.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
            selectedCat === "all"
              ? "bg-[#E11D64] text-white shadow-sm"
              : "border border-[#EAE3F4] bg-white text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
          }`}
        >
          {t(lang, "allCategories")}
        </button>
        <button
          onClick={() => setSelectedCat("__favorites__")}
          className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
            selectedCat === "__favorites__"
              ? "bg-[#E11D64] text-white shadow-sm"
              : "border border-[#FBCFE8] bg-[#FCE7F3]/70 text-[#BE1250] hover:bg-[#FCE7F3]"
          }`}
        >
          <Heart className="h-3 w-3 fill-current" />
          {t(lang, "favoritesChip")}
          {account ? ` (${account.favorites_count})` : ""}
        </button>
        <button
          onClick={() => setSelectedCat("__collections__")}
          className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
            selectedCat === "__collections__"
              ? "bg-[#7C3AED] text-white shadow-sm"
              : "border border-[#DDD6FE] bg-[#F5F3FF] text-[#6D28D9] hover:bg-[#EDE9FE]"
          }`}
        >
          <Package className="h-3 w-3" />
          {t(lang, "collectionsChip")}
        </button>
        {categories.map((cat) => (
          <button
            key={cat.slug}
            onClick={() => setSelectedCat(cat.slug)}
            className={`rounded-full px-3.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
              selectedCat === cat.slug
                ? "bg-[#E11D64] text-white shadow-sm"
                : "border border-[#EAE3F4] bg-white text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D]"
            }`}
          >
            {cat.name}
            {cat.mod_count > 0 ? ` (${cat.mod_count})` : ""}
          </button>
        ))}
      </div>

      {offlineCache && (
        <div className="rounded-lg border border-amber-200 bg-amber-50 px-3.5 py-2 text-xs text-amber-800">
          {t(lang, "offlineCacheNotice")}
        </div>
      )}

      {selectedCat === "__favorites__" && !account && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#FBCFE8] bg-[#FCE7F3]/60 p-4 text-xs text-[#14111D]">
          <span>{t(lang, "connectForActionMsg")}</span>
          <button
            onClick={onConnectAccount}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-3.5 py-2 font-bold text-white hover:bg-[#BE1250] cursor-pointer"
          >
            <Link2 className="h-3.5 w-3.5" />
            {t(lang, "connectAccountBtn")}
          </button>
        </div>
      )}

      {selectedCat === "__favorites__" && account && !loading && mods.length === 0 && (
        <div className="rounded-xl border border-[#EAE3F4] bg-white p-5 text-center text-xs text-[#5B546B]">
          {t(lang, "noFavoritesMsg")}
        </div>
      )}

      {/* Collections Grid (when Mod Packs chip active) */}
      {loading ? (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {Array.from({ length: 6 }).map((_, idx) => (
            <div
              key={idx}
              className="flex flex-col overflow-hidden rounded-xl border border-[#EAE3F4] bg-white"
            >
              <div className="aspect-video w-full g6r-skeleton" />
              <div className="p-4 space-y-3">
                <div className="flex justify-between">
                  <div className="h-3 w-20 rounded g6r-skeleton" />
                  <div className="h-3 w-16 rounded g6r-skeleton" />
                </div>
                <div className="h-4 w-3/4 rounded g6r-skeleton" />
                <div className="h-3 w-full rounded g6r-skeleton" />
                <div className="flex items-center justify-between border-t border-[#EAE3F4] pt-3">
                  <div className="h-4 w-24 rounded g6r-skeleton" />
                  <div className="h-7 w-24 rounded-lg g6r-skeleton" />
                </div>
              </div>
            </div>
          ))}
        </div>
      ) : selectedCat === "__collections__" ? (
        collections.length === 0 && !loading ? (
          <div className="rounded-xl border border-[#EAE3F4] bg-white p-6 text-center text-xs text-[#5B546B]">
            {t(lang, "noCollectionsMsg")}
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            {collections.map((col) => (
              <div
                key={col.id}
                onClick={() => openCollectionDrawer(col.slug)}
                className="group flex flex-col justify-between overflow-hidden rounded-xl border border-[#EAE3F4] bg-white shadow-[0_1px_2px_rgba(20,17,29,0.04)] transition hover:border-[#C4B5FD] cursor-pointer"
              >
                <div className="relative aspect-video w-full overflow-hidden bg-[#F3EEF9]">
                  {col.cover_image_url ? (
                    <img
                      src={col.cover_image_url}
                      alt={col.title}
                      className="h-full w-full object-cover transition duration-300 group-hover:scale-105"
                    />
                  ) : (
                    <div className="flex h-full items-center justify-center text-xs font-bold text-[#6D28D9]">
                      MOD PACK
                    </div>
                  )}
                  <span className="absolute right-2.5 top-2.5 inline-flex items-center gap-1 rounded-full bg-[#7C3AED] px-2.5 py-0.5 text-[10px] font-bold text-white shadow-xs">
                    <Layers className="h-3 w-3" />
                    {col.items_count} Mods
                  </span>
                </div>
                <div className="flex flex-1 flex-col justify-between p-4 space-y-3">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between text-[11px] text-[#7C7386]">
                      <span className="font-semibold text-[#7C3AED]">COLLECTION</span>
                      <span>
                        by <strong className="text-[#14111D]">{col.author.username}</strong>
                      </span>
                    </div>
                    <h3 className="line-clamp-1 text-sm font-bold text-[#14111D] group-hover:text-[#7C3AED]">
                      {col.title}
                    </h3>
                    <p className="line-clamp-2 text-xs text-[#5B546B]">
                      {col.description}
                    </p>
                  </div>
                  <div className="flex items-center justify-between border-t border-[#EAE3F4] pt-3 text-xs">
                    <span className="text-[11px] text-[#5B546B]">♥ {col.likes_count}</span>
                    <span className="inline-flex items-center gap-1 rounded-lg bg-[#7C3AED] px-3 py-1.5 font-bold text-white group-hover:bg-[#6D28D9]">
                      <Download className="h-3.5 w-3.5" />
                      {t(lang, "installPackBtn")}
                    </span>
                  </div>
                </div>
              </div>
            ))}
          </div>
        )
      ) : (
      /* Mod Cards Grid */
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {mods.map((mod) => {
          const status = computeModInstallStatus(mod, installedMods);
          const isBusy = installingSlug === mod.slug;
          const ver = mod.latest_version;

          return (
            <div
              key={mod.id}
              className="group flex flex-col overflow-hidden rounded-xl border border-[#EAE3F4] bg-white shadow-[0_1px_2px_rgba(20,17,29,0.04)] transition hover:border-[#D9CEEB]"
            >
              <div
                onClick={() => openDetail(mod.slug)}
                className="relative aspect-video w-full overflow-hidden bg-[#F3EEF9] cursor-pointer"
              >
                {mod.thumbnail_url ? (
                  <img
                    src={mod.thumbnail_url}
                    alt={mod.title}
                    className="h-full w-full object-cover transition duration-300 group-hover:scale-105"
                  />
                ) : (
                  <AutoModCover
                    title={mod.title}
                    categorySlug={mod.category.slug}
                    categoryName={mod.category.name}
                  />
                )}
                {ver?.vt_status === "CLEAN" && (
                  <span className="absolute right-2.5 top-2.5 inline-flex items-center gap-1 rounded-full border border-teal-200 bg-white/95 px-2.5 py-0.5 text-[10px] font-bold text-[#0D9488] shadow-xs">
                    <ShieldCheck className="h-3 w-3" />
                    VT {ver.vt_positives}/{ver.vt_total} CLEAN
                  </span>
                )}
              </div>

              <div className="flex flex-1 flex-col justify-between p-4 space-y-3">
                <div
                  onClick={() => openDetail(mod.slug)}
                  className="space-y-1.5 cursor-pointer"
                >
                  <div className="flex items-center justify-between text-[11px] text-[#7C7386]">
                    <span className="font-semibold text-[#E11D64]">
                      {mod.category.name}
                    </span>
                    <span>
                      by <strong className="text-[#14111D]">{mod.author.username}</strong>
                    </span>
                  </div>
                  <h3 className="line-clamp-1 text-sm font-bold text-[#14111D] group-hover:text-[#E11D64]">
                    {mod.title}
                  </h3>
                  <p className="line-clamp-2 text-xs text-[#5B546B]">
                    {mod.summary}
                  </p>
                </div>

                <div className="flex items-center justify-between border-t border-[#EAE3F4] pt-3">
                  <div className="flex items-center gap-2 text-[11px] text-[#5B546B]">
                    <span>⬇ {mod.stats.downloads}</span>
                    <span className="inline-flex items-center gap-0.5 font-semibold text-amber-600">
                      <Star className="h-3 w-3 fill-current" />
                      {mod.stats.rating_avg.toFixed(1)}
                    </span>
                    <button
                      type="button"
                      onClick={(e) => handleToggleLike(mod.id, mod.slug, e)}
                      className={`inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 font-semibold transition cursor-pointer ${
                        likedSet.has(mod.id)
                          ? "bg-[#FCE7F3] text-[#E11D64]"
                          : "hover:bg-[#F3EEF9] text-[#5B546B]"
                      }`}
                      title="Like"
                    >
                      <Heart
                        className={`h-3 w-3 ${likedSet.has(mod.id) ? "fill-current" : ""}`}
                      />
                      {mod.stats.likes}
                    </button>
                    <button
                      type="button"
                      onClick={(e) => handleToggleWatch(mod.id, mod.slug, e)}
                      className={`inline-flex items-center rounded-md p-1 transition cursor-pointer ${
                        watchedSet.has(mod.id)
                          ? "bg-teal-50 text-[#0D9488]"
                          : "hover:bg-[#F3EEF9] text-[#5B546B]"
                      }`}
                      title={lang === "tr" ? "Takip Listesine Kaydet" : "Bookmark / Watch"}
                    >
                      <Bookmark
                        className={`h-3 w-3 ${watchedSet.has(mod.id) ? "fill-current" : ""}`}
                      />
                    </button>
                    {ver && <span className="hidden sm:inline">{formatBytes(ver.file_size_bytes)}</span>}
                  </div>

                  {status === "installed" ? (
                    <span className="inline-flex items-center gap-1 rounded-lg border border-teal-200 bg-teal-50 px-3 py-1.5 text-xs font-bold text-[#0D9488]">
                      <Check className="h-3.5 w-3.5" />
                      {t(lang, "installedBadge")}
                    </span>
                  ) : (
                    <button
                      disabled={isBusy}
                      onClick={() => onInstallMod(mod.slug, ver?.id)}
                      className={`inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-bold text-white transition cursor-pointer disabled:opacity-50 ${
                        status === "update-available"
                          ? "bg-amber-600 hover:bg-amber-700"
                          : "bg-[#E11D64] hover:bg-[#BE1250]"
                      }`}
                    >
                      <Download className="h-3.5 w-3.5" />
                      {isBusy
                        ? t(lang, "installingBtn")
                        : status === "update-available"
                        ? t(lang, "updateBtn")
                        : t(lang, "installBtn")}
                    </button>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>
      )}

      {/* Pagination & Showing Count Footer */}
      {!loading &&
        selectedCat !== "__collections__" &&
        selectedCat !== "__favorites__" &&
        mods.length > 0 && (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-white px-4 py-3 text-xs">
            <span className="text-[#5B546B]">
              <strong className="text-[#14111D]">{mods.length}</strong>
              {totalMods > mods.length ? ` / ${totalMods}` : ""}{" "}
              {t(lang, "showingModsSuffix")}
            </span>
            {page < totalPages && (
              <button
                disabled={loadingMore}
                onClick={() => loadCatalog(page + 1, true)}
                className="inline-flex items-center gap-2 rounded-lg bg-[#E11D64] px-4 py-2 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${loadingMore ? "animate-spin" : ""}`}
                />
                {t(lang, "loadMoreModsBtn")} ({page}/{totalPages})
              </button>
            )}
          </div>
        )}

      {/* Collection Pack Slide-Over Drawer */}
      {drawerCollection && (
        <div
          onClick={() => setDrawerCollection(null)}
          className="fixed inset-0 z-50 flex justify-end bg-[#14111D]/45 backdrop-blur-xs"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-drawer-slide flex h-full w-full max-w-2xl flex-col border-l border-[#EAE3F4] bg-white shadow-2xl"
          >
            <div className="flex items-center justify-between border-b border-[#EAE3F4] px-6 py-4">
              <div>
                <div className="text-[10px] font-extrabold uppercase tracking-wider text-[#7C3AED]">
                  GTA6REPO MOD PACK • {drawerCollection.mods.length} MODS
                </div>
                <h2 className="truncate text-base font-bold text-[#14111D]">
                  {drawerCollection.collection.title}
                </h2>
              </div>
              <button
                onClick={() => setDrawerCollection(null)}
                className="rounded-lg p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
              >
                <X className="h-5 w-5" />
              </button>
            </div>
            <div className="flex-1 overflow-y-auto p-6 space-y-4">
              <p className="text-xs text-[#4F4858] leading-relaxed">
                {drawerCollection.collection.description}
              </p>
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#DDD6FE] bg-[#F5F3FF] p-4">
                <div className="text-xs text-[#4F4858]">
                  Curated by{" "}
                  <strong className="text-[#14111D]">
                    @{drawerCollection.collection.author.username}
                  </strong>
                </div>
                <button
                  disabled={installingPack || drawerCollection.mods.length === 0}
                  onClick={async () => {
                    const col = drawerCollection;
                    await onInstallCollectionPack(
                      col.collection.title,
                      col.mods.map((m) => m.slug)
                    );
                    setDrawerCollection(null);
                  }}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[#7C3AED] px-4 py-2 text-xs font-bold text-white hover:bg-[#6D28D9] disabled:opacity-50 cursor-pointer"
                >
                  <Download className="h-3.5 w-3.5" />
                  {installingPack
                    ? t(lang, "installingPackBtn")
                    : `${t(lang, "installPackBtn")} (${drawerCollection.mods.length})`}
                </button>
              </div>

              <div className="space-y-2">
                {drawerCollection.mods.map((m) => {
                  const isInst = installedMods.some((im) => im.slug === m.slug);
                  return (
                    <div
                      key={m.id}
                      className="flex items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3.5 py-2.5 text-xs"
                    >
                      <div className="min-w-0">
                        <div className="truncate font-bold text-[#14111D]">{m.title}</div>
                        <div className="truncate text-[11px] text-[#7C7386]">
                          by {m.author.username} • {m.category.name}
                        </div>
                      </div>
                      {isInst ? (
                        <span className="inline-flex items-center gap-1 rounded-md border border-teal-200 bg-teal-50 px-2.5 py-1 text-[11px] font-bold text-[#0D9488]">
                          <Check className="h-3 w-3" />
                          {t(lang, "installedBadge")}
                        </span>
                      ) : (
                        <span className="rounded-md bg-[#F3EEF9] px-2.5 py-1 text-[11px] font-semibold text-[#5B546B]">
                          v{m.latest_version?.version ?? "1.0"}
                        </span>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Mod Detail Slide-Over Drawer */}
      {(drawerMod || drawerLoading) && (
        <div
          onClick={() => {
            setDrawerMod(null);
            setDrawerLoading(false);
          }}
          className="fixed inset-0 z-50 flex justify-end bg-[#14111D]/45 backdrop-blur-xs"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="g6r-drawer-slide flex h-full w-full max-w-2xl flex-col border-l border-[#EAE3F4] bg-white shadow-2xl"
          >
            <div className="flex items-center justify-between border-b border-[#EAE3F4] px-6 py-4">
              <h2 className="truncate text-base font-bold text-[#14111D]">
                {drawerMod?.title || "..."}
              </h2>
              <button
                onClick={() => {
                  setDrawerMod(null);
                  setDrawerLoading(false);
                }}
                className="rounded-lg p-1.5 text-[#5B546B] hover:bg-[#F3EEF9] hover:text-[#14111D] cursor-pointer"
              >
                <X className="h-5 w-5" />
              </button>
            </div>

            {drawerLoading && !drawerMod && (
              <div className="p-6 space-y-4">
                <div className="aspect-video w-full rounded-xl g6r-skeleton" />
                <div className="h-16 w-full rounded-xl g6r-skeleton" />
                <div className="h-32 w-full rounded-xl g6r-skeleton" />
              </div>
            )}

            {drawerMod && (
              <div className="flex-1 overflow-y-auto p-6 space-y-5">
                {drawerMod.thumbnail_url ? (
                  <img
                    src={drawerMod.thumbnail_url}
                    alt={drawerMod.title}
                    className="aspect-video w-full rounded-xl object-cover border border-[#EAE3F4]"
                  />
                ) : (
                  <div className="aspect-video w-full overflow-hidden rounded-xl border border-[#EAE3F4]">
                    <AutoModCover
                      title={drawerMod.title}
                      categorySlug={drawerMod.category.slug}
                      categoryName={drawerMod.category.name}
                      large
                    />
                  </div>
                )}

                <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-4">
                  <div className="space-y-1 text-xs">
                    <div className="text-[#5B546B]">
                      Author: <strong className="text-[#14111D]">{drawerMod.author.username}</strong> •{" "}
                      Version:{" "}
                      <strong className="text-[#E11D64]">
                        v{drawerMod.versions[0]?.version ?? "1.0.0"}
                      </strong>
                    </div>
                    {drawerMod.versions[0]?.sha256 && (
                      <div className="font-mono text-[10px] text-[#7C7386] break-all">
                        SHA-256: {drawerMod.versions[0].sha256}
                      </div>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      onClick={() => handleToggleLike(drawerMod.id, drawerMod.slug)}
                      className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-2 text-xs font-bold transition cursor-pointer ${
                        likedSet.has(drawerMod.id)
                          ? "border-[#FBCFE8] bg-[#FCE7F3] text-[#E11D64]"
                          : "border-[#E2D8F0] bg-white text-[#4F4858] hover:bg-[#F3EEF9]"
                      }`}
                    >
                      <Heart
                        className={`h-3.5 w-3.5 ${
                          likedSet.has(drawerMod.id) ? "fill-current" : ""
                        }`}
                      />
                      {drawerMod.stats.likes}
                    </button>
                    <button
                      onClick={() => handleToggleWatch(drawerMod.id, drawerMod.slug)}
                      className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-2 text-xs font-bold transition cursor-pointer ${
                        watchedSet.has(drawerMod.id)
                          ? "border-teal-200 bg-teal-50 text-[#0D9488]"
                          : "border-[#E2D8F0] bg-white text-[#4F4858] hover:bg-[#F3EEF9]"
                      }`}
                    >
                      <Bookmark
                        className={`h-3.5 w-3.5 ${
                          watchedSet.has(drawerMod.id) ? "fill-current" : ""
                        }`}
                      />
                    </button>
                    <button
                      onClick={() =>
                        onOpenBugReport(
                          drawerMod.slug,
                          drawerMod.title,
                          drawerMod.versions[0]?.version ?? "1.0.0"
                        )
                      }
                      title={t(lang, "reportBugBtn")}
                      className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-2.5 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                    >
                      <Bug className="h-3.5 w-3.5 text-[#E11D64]" />
                      {t(lang, "reportBugBtn")}
                    </button>
                    {drawerMod.url && (
                      <button
                        onClick={() => api.openExternal(drawerMod.url!)}
                        className="inline-flex items-center gap-1 rounded-lg border border-[#E2D8F0] bg-white px-3 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] cursor-pointer"
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                        gta6repo.com
                      </button>
                    )}
                    <button
                      disabled={installingSlug === drawerMod.slug}
                      onClick={() =>
                        onInstallMod(drawerMod.slug, drawerMod.versions[0]?.id)
                      }
                      className="inline-flex items-center gap-1.5 rounded-lg bg-[#E11D64] px-4 py-2 text-xs font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                    >
                      <Download className="h-3.5 w-3.5" />
                      {installingSlug === drawerMod.slug
                        ? t(lang, "installingBtn")
                        : t(lang, "installBtn")}
                    </button>
                  </div>
                </div>

                {/* 1-5 Star Rating Bar */}
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[#EAE3F4] bg-white px-4 py-2.5 text-xs">
                  <div className="flex items-center gap-2 text-[#5B546B]">
                    <span className="font-semibold">{t(lang, "yourRatingLabel")}:</span>
                    <div className="inline-flex items-center gap-1">
                      {[1, 2, 3, 4, 5].map((star) => {
                        const myRating = account?.ratings?.[String(drawerMod.id)] ?? 0;
                        const active = star <= myRating;
                        return (
                          <button
                            key={star}
                            type="button"
                            onClick={() => handleRate(drawerMod.id, drawerMod.slug, star)}
                            className={`rounded p-0.5 transition cursor-pointer ${
                              active
                                ? "text-amber-500"
                                : "text-[#C4BDD6] hover:text-amber-400"
                            }`}
                            title={`${star} ★`}
                          >
                            <Star className={`h-4 w-4 ${active ? "fill-current" : ""}`} />
                          </button>
                        );
                      })}
                    </div>
                  </div>
                  <div className="text-[11px] font-semibold text-[#5B546B]">
                    ★ {drawerMod.stats.rating_avg.toFixed(2)} ({drawerMod.stats.rating_count})
                  </div>
                </div>

                {/* Drawer Sub-Tabs: Overview | Version History | Compatibility */}
                <div className="flex items-center gap-1 rounded-xl border border-[#EAE3F4] bg-[#F6F3FB] p-1 text-xs">
                  <button
                    type="button"
                    onClick={() => setDrawerTab("overview")}
                    className={`flex-1 rounded-lg px-3 py-1.5 font-bold transition cursor-pointer ${
                      drawerTab === "overview"
                        ? "bg-white text-[#E11D64] shadow-2xs"
                        : "text-[#5B546B] hover:text-[#14111D]"
                    }`}
                  >
                    {t(lang, "drawerTabOverview")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setDrawerTab("versions")}
                    className={`flex-1 rounded-lg px-3 py-1.5 font-bold transition cursor-pointer ${
                      drawerTab === "versions"
                        ? "bg-white text-[#E11D64] shadow-2xs"
                        : "text-[#5B546B] hover:text-[#14111D]"
                    }`}
                  >
                    {t(lang, "drawerTabVersions")} ({drawerMod.versions.length})
                  </button>
                  <button
                    type="button"
                    onClick={() => setDrawerTab("relations")}
                    className={`flex-1 rounded-lg px-3 py-1.5 font-bold transition cursor-pointer ${
                      drawerTab === "relations"
                        ? "bg-white text-[#E11D64] shadow-2xs"
                        : "text-[#5B546B] hover:text-[#14111D]"
                    }`}
                  >
                    {t(lang, "drawerTabRelations")}
                    {(drawerMod.requirements?.length ?? 0) +
                      (drawerMod.conflicts?.length ?? 0) >
                    0
                      ? ` (${
                          (drawerMod.requirements?.length ?? 0) +
                          (drawerMod.conflicts?.length ?? 0)
                        })`
                      : ""}
                  </button>
                </div>

                {drawerTab === "overview" && (
                  <div className="space-y-4">
                    {drawerMod.tags && drawerMod.tags.length > 0 && (
                      <div className="flex flex-wrap gap-1.5">
                        {drawerMod.tags.map((tg) => (
                          <span
                            key={tg}
                            className="rounded-full border border-[#EAE3F4] bg-[#F6F3FB] px-2.5 py-0.5 text-[11px] font-semibold text-[#5B546B]"
                          >
                            #{tg}
                          </span>
                        ))}
                      </div>
                    )}
                    <SafeMarkdown
                      markdown={
                        drawerMod.description_markdown || drawerMod.summary || ""
                      }
                    />
                  </div>
                )}

                {drawerTab === "versions" && (
                  <div className="space-y-2.5">
                    {drawerMod.versions.map((ver, idx) => {
                      const isInstalledVer = installedMods.some(
                        (im) =>
                          im.slug === drawerMod.slug &&
                          (im.version_id === ver.id || im.version === ver.version)
                      );
                      return (
                        <div
                          key={ver.id}
                          className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5 space-y-2 text-xs"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="font-mono text-sm font-extrabold text-[#14111D]">
                                v{ver.version}
                              </span>
                              {idx === 0 && (
                                <span className="rounded-full bg-[#FCE7F3] px-2 py-0.5 text-[10px] font-bold text-[#BE1250]">
                                  LATEST
                                </span>
                              )}
                              {ver.vt_status === "CLEAN" && (
                                <span className="inline-flex items-center gap-1 rounded-full border border-teal-200 bg-teal-50 px-2 py-0.5 text-[10px] font-bold text-[#0D9488]">
                                  <ShieldCheck className="h-3 w-3" />
                                  VT {ver.vt_positives}/{ver.vt_total}
                                </span>
                              )}
                              <span className="text-[11px] text-[#7C7386]">
                                {formatBytes(ver.file_size_bytes)}
                              </span>
                            </div>

                            {isInstalledVer ? (
                              <span className="inline-flex items-center gap-1 rounded-lg border border-teal-200 bg-teal-50 px-2.5 py-1 text-[11px] font-bold text-[#0D9488]">
                                <Check className="h-3 w-3" />
                                {t(lang, "installedBadge")}
                              </span>
                            ) : (
                              <button
                                disabled={installingSlug === drawerMod.slug}
                                onClick={() => onInstallMod(drawerMod.slug, ver.id)}
                                className="inline-flex items-center gap-1 rounded-lg bg-[#E11D64] px-3 py-1.5 text-[11px] font-bold text-white hover:bg-[#BE1250] disabled:opacity-50 cursor-pointer"
                              >
                                <Download className="h-3 w-3" />
                                {t(lang, "installBtn")}
                              </button>
                            )}
                          </div>
                          {ver.changelog_markdown && (
                            <div className="border-t border-[#EAE3F4] pt-2 text-[11px] text-[#4F4858]">
                              <SafeMarkdown markdown={ver.changelog_markdown} />
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}

                {drawerTab === "relations" && (
                  <div className="space-y-3">
                    {(drawerMod.requirements?.length ?? 0) === 0 &&
                    (drawerMod.conflicts?.length ?? 0) === 0 ? (
                      <div className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-4 text-center text-xs text-[#5B546B]">
                        {t(lang, "noRelationsMsg")}
                      </div>
                    ) : null}

                    {(drawerMod.requirements?.length ?? 0) > 0 && (
                      <div className="rounded-xl border border-[#E2D8F0] bg-[#F9F7FC] p-3.5 space-y-2">
                        <div className="text-xs font-bold text-[#14111D]">
                          {t(lang, "requirementsTitle")}
                        </div>
                        <div className="space-y-1.5">
                          {drawerMod.requirements!.map((req) => {
                            const isReqInstalled = Boolean(
                              req.slug &&
                                installedMods.some(
                                  (im) => im.slug === req.slug && im.enabled
                                )
                            );
                            return (
                              <div
                                key={req.id}
                                className="flex items-center justify-between gap-2 rounded-lg border border-[#EAE3F4] bg-white px-3 py-2 text-xs"
                              >
                                <div className="min-w-0">
                                  <div className="truncate font-semibold text-[#14111D]">
                                    {req.title}
                                  </div>
                                  {req.note && (
                                    <div className="text-[11px] text-[#7C7386]">
                                      {req.note}
                                    </div>
                                  )}
                                </div>
                                {isReqInstalled ? (
                                  <span className="inline-flex items-center gap-1 rounded border border-teal-200 bg-teal-50 px-2 py-0.5 text-[10px] font-bold text-[#0D9488]">
                                    <Check className="h-3 w-3" />
                                    {t(lang, "installedBadge")}
                                  </span>
                                ) : req.slug ? (
                                  <button
                                    onClick={() => onInstallMod(req.slug!)}
                                    className="rounded bg-[#E11D64] px-2.5 py-1 text-[11px] font-bold text-white hover:bg-[#BE1250] cursor-pointer"
                                  >
                                    {t(lang, "installBtn")}
                                  </button>
                                ) : req.url ? (
                                  <button
                                    onClick={() => api.openExternal(req.url!)}
                                    className="inline-flex items-center gap-1 rounded border border-[#E2D8F0] px-2 py-0.5 text-[11px] font-semibold text-[#5B546B] hover:bg-[#F3EEF9] cursor-pointer"
                                  >
                                    <ExternalLink className="h-3 w-3" />
                                    Link
                                  </button>
                                ) : null}
                              </div>
                            );
                          })}
                        </div>
                      </div>
                    )}

                    {(drawerMod.conflicts?.length ?? 0) > 0 && (
                      <div className="rounded-xl border border-amber-200 bg-amber-50/80 p-3.5 space-y-2">
                        <div className="flex items-center gap-1.5 text-xs font-bold text-amber-800">
                          <AlertTriangle className="h-3.5 w-3.5" />
                          {t(lang, "conflictsTitle")}
                        </div>
                        {drawerMod.conflicts!.map((conf) => {
                          const isActiveConflict = Boolean(
                            conf.slug &&
                              installedMods.some(
                                (im) => im.slug === conf.slug && im.enabled
                              )
                          );
                          return (
                            <div
                              key={conf.id}
                              className="flex items-center justify-between gap-2 text-xs text-amber-900"
                            >
                              <span>
                                <strong>{conf.title}</strong>
                                {conf.note ? ` — ${conf.note}` : ""}
                              </span>
                              {isActiveConflict && (
                                <span className="rounded bg-rose-600 px-2 py-0.5 text-[10px] font-bold text-white">
                                  ACTIVE
                                </span>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
