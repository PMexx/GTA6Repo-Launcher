import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Copy,
  Gamepad2,
  Lock,
  LogOut,
  Package,
  Plus,
  RefreshCw,
  ShieldCheck,
  Users,
  Wifi,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import type { Lang } from "../i18n";
import type {
  AccountSyncState,
  CoopEnvDiff,
  CoopLobby,
  CoopLocalManifest,
  CoopRelayInfo,
} from "../types";

interface CoopViewProps {
  lang: Lang;
  account: AccountSyncState | null;
  onStartAccountLink: () => void;
  onLaunchGame: () => void;
  onInstallMenyoo: () => void;
  onEnvironmentSynced: () => Promise<void>;
  notify: (msg: string, isError?: boolean) => void;
}

export function CoopView({
  lang,
  account,
  onStartAccountLink,
  onLaunchGame,
  onInstallMenyoo,
  onEnvironmentSynced,
  notify,
}: CoopViewProps) {
  const isTr = lang === "tr";
  const [localManifest, setLocalManifest] = useState<CoopLocalManifest | null>(null);
  const [relayInfo, setRelayInfo] = useState<CoopRelayInfo | null>(null);
  const [pingMs, setPingMs] = useState<number | null>(null);
  const [pingError, setPingError] = useState<string | null>(null);
  const [pinging, setPinging] = useState(false);
  const [lobbies, setLobbies] = useState<CoopLobby[]>([]);
  const [activeLobby, setActiveLobby] = useState<CoopLobby | null>(null);
  const [expandedLobbyId, setExpandedLobbyId] = useState<number | null>(null);
  const [mismatchModal, setMismatchModal] = useState<{
    lobby: CoopLobby;
    diff: CoopEnvDiff;
  } | null>(null);
  const [loading, setLoading] = useState(false);
  const [syncing, setSyncing] = useState(false);

  const [newTitle, setNewTitle] = useState("");
  const [newMaxPlayers, setNewMaxPlayers] = useState(8);
  const [newIsPublic, setNewIsPublic] = useState(true);
  const [newRequireForkMatch, setNewRequireForkMatch] = useState(true);
  const [joinCodeInput, setJoinCodeInput] = useState("");
  const [inGameCodeInput, setInGameCodeInput] = useState("");

  async function runRelayPing(target: CoopRelayInfo | null) {
    if (!target) return;
    setPinging(true);
    setPingError(null);
    try {
      const res = await api.coopPingRelay(target.host, target.port);
      if (res.ok && res.rtt_ms != null) {
        setPingMs(res.rtt_ms);
      } else {
        setPingMs(null);
        setPingError(res.error || "Timeout");
      }
    } catch (err) {
      setPingMs(null);
      setPingError(String(err));
    } finally {
      setPinging(false);
    }
  }

  async function refreshAll() {
    setLoading(true);
    try {
      const local = await api.getCoopLocalManifest();
      setLocalManifest(local);
      if (account) {
        const res = await api.coopListLobbies();
        setLobbies(res.lobbies || []);
        setRelayInfo(res.relay);
        runRelayPing(res.relay);
      }
    } catch (err) {
      notify(String(err), true);
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    refreshAll();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [account?.user.id]);

  // Active lobby heartbeat every 45s + auto-refresh code every 6s
  useEffect(() => {
    if (!activeLobby || !account) return;
    const hb = setInterval(() => {
      api.coopHeartbeatLobby(activeLobby.room_code).catch(() => {});
    }, 45_000);
    const sync = setInterval(() => {
      api
        .coopListLobbies()
        .then((res) => {
          setLobbies(res.lobbies || []);
          const mine = (res.lobbies || []).find((l) => l.id === activeLobby.id);
          if (mine) setActiveLobby(mine);
        })
        .catch(() => {});
    }, 6_000);
    return () => {
      clearInterval(hb);
      clearInterval(sync);
    };
  }, [activeLobby, account]);

  async function handleCreateLobby() {
    if (!account) {
      onStartAccountLink();
      return;
    }
    setLoading(true);
    try {
      const title = newTitle.trim() || `${account.user.username} Co-Op`;
      const res = await api.coopCreateLobby({
        title,
        max_players: newMaxPlayers,
        is_public: newIsPublic,
        require_fork_match: newRequireForkMatch,
      });
      if (!res.ok || !res.lobby) {
        notify(res.error || "Oda oluşturulamadı", true);
        return;
      }
      setActiveLobby(res.lobby);
      if (res.relay) setRelayInfo(res.relay);
      notify(
        isTr
          ? `Co-Op odası oluşturuldu (${res.lobby.room_code}). Özel GTA6Repo relay aktif!`
          : `Co-Op lobby created (${res.lobby.room_code}). Exclusive relay configured!`
      );
      await refreshAll();
    } catch (err) {
      notify(String(err), true);
    } finally {
      setLoading(false);
    }
  }

  async function handleJoinLobby(roomCode: string) {
    if (!account) {
      onStartAccountLink();
      return;
    }
    const clean = roomCode.trim().toUpperCase();
    if (!clean) return;
    setLoading(true);
    try {
      const res = await api.coopJoinLobby(clean);
      if (res.ok && res.lobby) {
        setActiveLobby(res.lobby);
        if (res.relay) setRelayInfo(res.relay);
        setMismatchModal(null);
        notify(
          isTr
            ? `${res.lobby.room_code} odasına katıldın! Menyoo Online -> Join by Code ile bağlanabilirsin.`
            : `Joined lobby ${res.lobby.room_code}!`
        );
        await refreshAll();
        return;
      }
      if (res.code === "ENV_MISMATCH" && res.lobby && res.diff) {
        setMismatchModal({ lobby: res.lobby, diff: res.diff });
        return;
      }
      notify(res.error || "Odaya katılınamadı", true);
    } catch (err) {
      notify(String(err), true);
    } finally {
      setLoading(false);
    }
  }

  async function handleSyncAndJoin(lobby: CoopLobby) {
    setSyncing(true);
    try {
      const updatedLocal = await api.coopSyncToLobby(lobby);
      setLocalManifest(updatedLocal);
      await onEnvironmentSynced();
      const res = await api.coopJoinLobby(lobby.room_code);
      if (res.ok && res.lobby) {
        setActiveLobby(res.lobby);
        setMismatchModal(null);
        notify(
          isTr
            ? `Fork ve modlar lobiyle %100 eşitlendi! (${res.lobby.room_code})`
            : `Fork and mods synced 100% with lobby (${res.lobby.room_code})!`
        );
        await refreshAll();
      } else {
        notify(res.error || "Eşitleme sonrası katılım başarısız.", true);
      }
    } catch (err) {
      notify(String(err), true);
    } finally {
      setSyncing(false);
    }
  }

  async function handleLeaveLobby() {
    if (!activeLobby) return;
    try {
      await api.coopLeaveLobby(activeLobby.room_code);
      setActiveLobby(null);
      notify(isTr ? "Lobiden ayrıldın." : "Left lobby.");
      await refreshAll();
    } catch (err) {
      notify(String(err), true);
    }
  }

  async function handleSaveInGameCode() {
    if (!activeLobby) return;
    const clean = inGameCodeInput.trim().toUpperCase();
    if (!clean) return;
    try {
      const res = await api.coopSetInGameCode(activeLobby.room_code, clean);
      if (res.ok && res.lobby) {
        setActiveLobby(res.lobby);
        setInGameCodeInput("");
        notify(
          isTr
            ? `Oyun içi Menyoo kodu (${res.lobby.in_game_code}) lobiyle eşitlendi!`
            : `In-game Menyoo code (${res.lobby.in_game_code}) synced!`
        );
        await refreshAll();
      } else {
        notify(res.error || "Kod güncellenemedi.", true);
      }
    } catch (err) {
      notify(String(err), true);
    }
  }

  function isEnvironmentMatch(lobby: CoopLobby): boolean {
    if (!localManifest) return false;
    if (lobby.require_fork_match !== false) {
      return localManifest.fingerprint === lobby.mods_fingerprint;
    }
    if (localManifest.mods.length !== lobby.mods_manifest.length) return false;
    const localMap = new Map(localManifest.mods.map((m) => [m.slug, m]));
    return lobby.mods_manifest.every((req) => {
      const owned = localMap.get(req.slug);
      return owned && (!req.version || !owned.version || req.version === owned.version);
    });
  }

  return (
    <div className="space-y-5">
      {/* Header & Local Environment Card */}
      <div className="rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2.5">
              <Gamepad2 className="h-5 w-5 text-[#E5195E]" />
              <h2 className="text-lg font-bold text-[#14111D]">
                {isTr ? "GTA6Repo Özel Co-Op Multiplayer (Test)" : "GTA6Repo Exclusive Co-Op Multiplayer (Test)"}
              </h2>
              <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-semibold text-emerald-500">
                {isTr ? "Yalnızca Launcher Kullanıcıları" : "Launcher-Only Relay"}
              </span>
            </div>
            <p className="mt-1 text-xs text-[#7A7189]">
              {isTr
                ? "Özel GTA6Repo UDP Relay kapısı üzerinden çalışır. Çakışma ve desync olmaması için tüm oyuncuların Fork ve aktif Mod sürümleri birebir eşitlenir."
                : "Runs over the private GTA6Repo UDP Relay gate. Fork and active mod versions are strictly matched across all players."}
            </p>
          </div>
          <button
            type="button"
            className="inline-flex items-center gap-1.5 rounded-xl border border-[#EAE3F4] bg-[#F6F3FB] px-3.5 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] disabled:opacity-50"
            onClick={refreshAll}
            disabled={loading}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            {isTr ? "Yenile" : "Refresh"}
          </button>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-3">
          <div className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#7A7189]">
              {isTr ? "Aktif Fork" : "Active Fork"}
            </div>
            <div className="mt-1 font-mono text-sm font-bold text-[#14111D]">
              {localManifest?.fork_id || "—"}
              {localManifest?.fork_version ? ` (${localManifest.fork_version})` : ""}
            </div>
          </div>

          <div className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#7A7189]">
              {isTr ? "Aktif Modlar & Parmak İzi" : "Active Mods & Fingerprint"}
            </div>
            <div className="mt-1 flex items-center justify-between gap-2 text-sm">
              <span className="font-bold text-[#14111D]">
                {localManifest?.mods.length ?? 0} {isTr ? "aktif mod" : "active mods"}
              </span>
              <span className="rounded bg-[#F3EEF9] px-2 py-0.5 font-mono text-xs text-[#7A7189]">
                #{localManifest?.fingerprint.slice(0, 10) || "—"}
              </span>
            </div>
          </div>

          <div className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#7A7189]">
              {isTr ? "Menyoo Co-Op Motoru & Relay" : "Menyoo Co-Op & Relay"}
            </div>
            <div className="mt-1 flex flex-wrap items-center justify-between gap-2 text-sm">
              {localManifest?.has_menyoo ? (
                <span className="inline-flex items-center gap-1 font-bold text-emerald-500">
                  <CheckCircle2 className="h-4 w-4" />
                  Menyoo DX12 {isTr ? "Hazır" : "Ready"}
                </span>
              ) : (
                <button
                  type="button"
                  className="text-xs font-bold text-[#E5195E] underline hover:opacity-80"
                  onClick={onInstallMenyoo}
                >
                  {isTr ? "Menyoo DX12 Kur" : "Install Menyoo DX12"}
                </button>
              )}
              {relayInfo && (
                <button
                  type="button"
                  onClick={() => runRelayPing(relayInfo)}
                  title={pingError || (isTr ? "Canlı UDP ping ölçmek için tıkla" : "Click to test live UDP ping")}
                  className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-semibold transition ${
                    pingError
                      ? "bg-amber-500/15 text-amber-500"
                      : "bg-emerald-500/15 text-emerald-500 hover:bg-emerald-500/25"
                  }`}
                >
                  <Wifi className={`h-3.5 w-3.5 ${pinging ? "animate-pulse" : ""}`} />
                  {pinging
                    ? isTr
                      ? "Ölçülüyor..."
                      : "Pinging..."
                    : pingMs != null
                      ? `${isTr ? "Relay Bağlı" : "Relay Connected"} · ${pingMs} ms`
                      : pingError
                        ? isTr
                          ? "UDP Yanıtsız"
                          : "UDP No Reply"
                        : isTr
                          ? "Relay Bağlı"
                          : "Relay Connected"}
                </button>
              )}
            </div>
          </div>
        </div>
      </div>

      {!account ? (
        <div className="rounded-2xl border border-[#EAE3F4] bg-white p-8 text-center shadow-sm">
          <Lock className="mx-auto h-9 w-9 text-amber-500" />
          <h3 className="mt-3 text-base font-bold text-[#14111D]">
            {isTr ? "Co-Op için GTA6Repo Hesabı Gerekli" : "GTA6Repo Account Required"}
          </h3>
          <p className="mx-auto mt-1 max-w-md text-xs text-[#7A7189]">
            {isTr
              ? "Özel Co-Op relay sunucumuza sadece GTA6Repo Launcher'da oturum açmış üyeler bağlanabilir."
              : "Only authenticated GTA6Repo Launcher users can connect to our private Co-Op relay."}
          </p>
          <button
            type="button"
            className="mt-4 rounded-xl bg-[#E5195E] px-5 py-2.5 text-xs font-bold text-white shadow-sm hover:bg-[#cc1452]"
            onClick={onStartAccountLink}
          >
            {isTr ? "GTA6Repo Hesabını Bağla" : "Link GTA6Repo Account"}
          </button>
        </div>
      ) : (
        <>
          {activeLobby && (
            <div className="rounded-2xl border border-emerald-500/40 bg-emerald-500/10 p-4 shadow-sm">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <ShieldCheck className="h-5 w-5 text-emerald-500" />
                    <span className="text-sm font-bold text-[#14111D]">
                      {isTr ? "Aktif Co-Op Lobisi:" : "Active Co-Op Lobby:"} {activeLobby.title}
                    </span>
                    <button
                      type="button"
                      className="inline-flex items-center gap-1 rounded-lg bg-emerald-600 px-2.5 py-0.5 font-mono text-xs font-bold text-white hover:bg-emerald-700"
                      onClick={() => {
                        navigator.clipboard?.writeText(activeLobby.room_code);
                        notify(isTr ? "Launcher lobi kodu kopyalandı!" : "Launcher code copied!");
                      }}
                    >
                      Launcher: {activeLobby.room_code}
                      <Copy className="h-3 w-3" />
                    </button>
                    {activeLobby.in_game_code && (
                      <button
                        type="button"
                        className="inline-flex items-center gap-1 rounded-lg bg-[#E5195E] px-2.5 py-0.5 font-mono text-xs font-bold text-white hover:bg-[#cc1452]"
                        onClick={() => {
                          navigator.clipboard?.writeText(activeLobby.in_game_code || "");
                          notify(isTr ? "Menyoo oyun kodu kopyalandı!" : "Menyoo code copied!");
                        }}
                      >
                        Menyoo: {activeLobby.in_game_code}
                        <Copy className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                  <p className="mt-1.5 text-xs text-[#7A7189]">
                    {activeLobby.host_user_id === account.user.id
                      ? isTr
                        ? "Adım 1: Oyunu başlatıp haritaya gir. Adım 2: F7 tuşuna bas → Online → Host Session tıkla. Oda kodu otomatik eşitlenir."
                        : "Step 1: Launch the game and load into the world. Step 2: Press F7 → Online → Host Session. Your room code syncs automatically."
                      : isTr
                        ? `Adım 1: Oyunu başlatıp haritaya gir. Adım 2: F7 tuşuna bas → Online → Public & LAN Lobbies veya Join by Code (${activeLobby.in_game_code || activeLobby.room_code}) ile bağlan.`
                        : `Step 1: Launch the game and load into the world. Step 2: Press F7 → Online → Public & LAN Lobbies or Join by Code (${activeLobby.in_game_code || activeLobby.room_code}).`}
                  </p>
                  {activeLobby.host_user_id === account.user.id && (
                    <div className="mt-2 flex flex-wrap items-center gap-2">
                      <input
                        type="text"
                        className="w-48 rounded-lg border border-emerald-500/40 bg-white px-2.5 py-1 font-mono text-xs uppercase text-[#14111D] outline-none focus:border-[#E5195E]"
                        placeholder={isTr ? "Menyoo Kodu (ör. EJ3-EWZ)" : "Menyoo Code (e.g. EJ3-EWZ)"}
                        value={inGameCodeInput}
                        onChange={(e) => setInGameCodeInput(e.target.value.toUpperCase())}
                      />
                      <button
                        type="button"
                        className="rounded-lg bg-emerald-600 px-3 py-1 text-xs font-bold text-white hover:bg-emerald-700 disabled:opacity-50"
                        disabled={!inGameCodeInput.trim()}
                        onClick={handleSaveInGameCode}
                      >
                        {isTr ? "Menyoo Kodunu Eşitle" : "Sync Menyoo Code"}
                      </button>
                    </div>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    className="rounded-xl bg-[#E5195E] px-4 py-2 text-xs font-bold text-white shadow-sm hover:bg-[#cc1452]"
                    onClick={onLaunchGame}
                  >
                    {isTr ? "Oyunu Başlat" : "Launch GTA VI"}
                  </button>
                  <button
                    type="button"
                    className="inline-flex items-center gap-1 rounded-xl border border-rose-500/40 bg-white px-3.5 py-2 text-xs font-semibold text-rose-500 hover:bg-rose-500/10"
                    onClick={handleLeaveLobby}
                  >
                    <LogOut className="h-3.5 w-3.5" />
                    {isTr ? "Ayrıl" : "Leave"}
                  </button>
                </div>
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 gap-5 lg:grid-cols-3">
            {/* Create Lobby */}
            <div className="rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-sm">
              <h3 className="flex items-center gap-2 text-sm font-bold text-[#14111D]">
                <Plus className="h-4 w-4 text-[#E5195E]" />
                {isTr ? "Yeni Co-Op Odası Kur" : "Host Co-Op Lobby"}
              </h3>
              <div className="mt-4 space-y-3 text-xs">
                <div>
                  <label className="mb-1.5 block font-semibold text-[#7A7189]">
                    {isTr ? "Oda Adı" : "Lobby Title"}
                  </label>
                  <input
                    type="text"
                    className="w-full rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E5195E]"
                    placeholder={`${account.user.username} Co-Op`}
                    value={newTitle}
                    onChange={(e) => setNewTitle(e.target.value)}
                  />
                </div>
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="mb-1.5 block font-semibold text-[#7A7189]">
                      {isTr ? "Maks. Oyuncu" : "Max Players"}
                    </label>
                    <input
                      type="number"
                      min={2}
                      max={16}
                      className="w-full rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3 py-2 text-xs text-[#14111D] outline-none focus:border-[#E5195E]"
                      value={newMaxPlayers}
                      onChange={(e) =>
                        setNewMaxPlayers(Math.max(2, Math.min(16, Number(e.target.value) || 8)))
                      }
                    />
                  </div>
                  <div className="flex items-end pb-2">
                    <label className="inline-flex cursor-pointer items-center gap-2 font-semibold text-[#14111D]">
                      <input
                        type="checkbox"
                        className="h-4 w-4 accent-[#E5195E]"
                        checked={newIsPublic}
                        onChange={(e) => setNewIsPublic(e.target.checked)}
                      />
                      <span>{isTr ? "Herkese Açık" : "Public"}</span>
                    </label>
                  </div>
                </div>
                <label className="inline-flex cursor-pointer items-center gap-2 font-semibold text-[#14111D]">
                  <input
                    type="checkbox"
                    className="h-4 w-4 accent-[#E5195E]"
                    checked={newRequireForkMatch}
                    onChange={(e) => setNewRequireForkMatch(e.target.checked)}
                  />
                  <span>
                    {isTr ? "Fork Eşleşmesi Zorunlu (Önerilen)" : "Require Same Fork (Recommended)"}
                  </span>
                </label>
                <button
                  type="button"
                  className="w-full rounded-xl bg-[#E5195E] px-4 py-2.5 text-xs font-bold text-white shadow-sm hover:bg-[#cc1452] disabled:cursor-not-allowed disabled:opacity-50"
                  disabled={loading || !localManifest?.has_menyoo}
                  onClick={handleCreateLobby}
                >
                  {isTr ? "Mevcut Fork & Modlarla Oda Aç" : "Create Lobby with Current Setup"}
                </button>
                {!localManifest?.has_menyoo && (
                  <p className="text-[11px] text-amber-500">
                    {isTr
                      ? "Oda açmak için yukarıdan Menyoo DX12 modunu kurup aktifleştirin."
                      : "Install and enable Menyoo DX12 above to host."}
                  </p>
                )}
              </div>
            </div>

            {/* Public Lobbies & Join by Code */}
            <div className="rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-sm lg:col-span-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="flex items-center gap-2 text-sm font-bold text-[#14111D]">
                  <Users className="h-4 w-4 text-sky-500" />
                  {isTr ? "Açık GTA6Repo Lobileri" : "Open GTA6Repo Lobbies"} ({lobbies.length})
                </h3>
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    className="w-32 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] px-3 py-1.5 font-mono text-xs uppercase text-[#14111D] outline-none focus:border-[#E5195E]"
                    placeholder={isTr ? "ODA KODU" : "ROOM CODE"}
                    value={joinCodeInput}
                    onChange={(e) => setJoinCodeInput(e.target.value.toUpperCase())}
                  />
                  <button
                    type="button"
                    className="rounded-xl border border-[#EAE3F4] bg-[#F6F3FB] px-3.5 py-1.5 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] disabled:opacity-50"
                    disabled={!joinCodeInput.trim() || loading}
                    onClick={() => handleJoinLobby(joinCodeInput)}
                  >
                    {isTr ? "Kodla Katıl" : "Join Code"}
                  </button>
                </div>
              </div>

              <div className="mt-4 space-y-2.5">
                {lobbies.length === 0 ? (
                  <div className="rounded-xl border border-dashed border-[#EAE3F4] bg-[#F9F7FC] p-8 text-center text-xs text-[#7A7189]">
                    {isTr
                      ? "Şu anda açık Co-Op odası yok. Soldan ilk odayı sen açabilirsin!"
                      : "No open Co-Op lobbies right now."}
                  </div>
                ) : (
                  lobbies.map((lobby) => {
                    const matched = isEnvironmentMatch(lobby);
                    const isExpanded = expandedLobbyId === lobby.id;
                    const localModMap = new Map((localManifest?.mods || []).map((m) => [m.slug, m]));
                    return (
                      <div
                        key={lobby.id}
                        className="rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-3">
                          <div>
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="text-sm font-bold text-[#14111D]">{lobby.title}</span>
                              <span className="rounded-md bg-[#F3EEF9] px-2 py-0.5 font-mono text-[11px] font-bold text-[#14111D]">
                                {lobby.room_code}
                              </span>
                              {lobby.in_game_code && (
                                <span className="rounded-md bg-pink-500/15 px-2 py-0.5 font-mono text-[11px] font-bold text-[#E5195E]">
                                  Menyoo: {lobby.in_game_code}
                                </span>
                              )}
                              {matched ? (
                                <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-semibold text-emerald-500">
                                  {isTr ? "%100 Uyumlu" : "100% Match"}
                                </span>
                              ) : (
                                <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-semibold text-amber-500">
                                  {isTr ? "Fork/Mod Eşitleme Gerekli" : "Sync Required"}
                                </span>
                              )}
                            </div>
                            <div className="mt-1 flex flex-wrap items-center gap-3 text-[11px] text-[#7A7189]">
                              <span>Host: {lobby.host_username}</span>
                              <span>
                                Fork: {lobby.fork_id}
                                {lobby.require_fork_match === false
                                  ? isTr
                                    ? " (Esnek)"
                                    : " (Any Fork)"
                                  : ""}
                              </span>
                              <button
                                type="button"
                                className="inline-flex items-center gap-1 font-semibold text-[#E5195E] hover:underline"
                                onClick={() => setExpandedLobbyId(isExpanded ? null : lobby.id)}
                              >
                                <Package className="h-3 w-3" />
                                {lobby.mods_manifest.length} {isTr ? "mod" : "mods"}
                                {isExpanded ? (
                                  <ChevronUp className="h-3 w-3" />
                                ) : (
                                  <ChevronDown className="h-3 w-3" />
                                )}
                              </button>
                              <span>
                                {lobby.current_players}/{lobby.max_players}{" "}
                                {isTr ? "oyuncu" : "players"}
                              </span>
                            </div>
                          </div>

                          <button
                            type="button"
                            className={
                              matched
                                ? "rounded-xl bg-[#E5195E] px-4 py-2 text-xs font-bold text-white hover:bg-[#cc1452]"
                                : "rounded-xl border border-[#EAE3F4] bg-white px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9]"
                            }
                            disabled={loading || syncing}
                            onClick={() => handleJoinLobby(lobby.room_code)}
                          >
                            {matched
                              ? isTr
                                ? "Katıl"
                                : "Join"
                              : isTr
                                ? "Kontrol Et & Eşitle"
                                : "Check & Sync"}
                          </button>
                        </div>

                        {isExpanded && (
                          <div className="mt-3 border-t border-[#EAE3F4] pt-2.5">
                            <div className="mb-1.5 text-[11px] font-semibold text-[#7A7189]">
                              {isTr ? "Bu Lobideki Aktif Modlar:" : "Active Mods in This Lobby:"}
                            </div>
                            {lobby.mods_manifest.length === 0 ? (
                              <span className="text-[11px] text-[#7A7189]">
                                {isTr ? "Mod listesi boş." : "No mods listed."}
                              </span>
                            ) : (
                              <div className="flex flex-wrap gap-1.5">
                                {lobby.mods_manifest.map((m) => {
                                  const owned = localModMap.get(m.slug);
                                  const ok = owned && (!m.version || !owned.version || m.version === owned.version);
                                  return (
                                    <span
                                      key={m.slug}
                                      className={`inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[11px] ${
                                        ok
                                          ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-500"
                                          : "border-amber-500/30 bg-amber-500/10 text-amber-500"
                                      }`}
                                    >
                                      {ok ? "✓" : "•"} {m.title}
                                      {m.version ? ` (${m.version})` : ""}
                                    </span>
                                  );
                                })}
                              </div>
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          </div>
        </>
      )}

      {/* Environment Mismatch Diff Modal */}
      {mismatchModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
          <div className="w-full max-w-lg rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-2xl">
            <div className="flex items-center gap-2 text-amber-500">
              <AlertTriangle className="h-5 w-5" />
              <h3 className="text-base font-bold text-[#14111D]">
                {isTr ? "Çakışma Önleme: Ortam Eşitleme Gerekli" : "Environment Sync Required"}
              </h3>
            </div>
            <p className="mt-1 text-xs text-[#7A7189]">
              {isTr
                ? `${mismatchModal.lobby.room_code} odasına sorunsuz bağlanmak için fork ve modların host ile birebir aynı olmalıdır:`
                : `Your fork and mods must match ${mismatchModal.lobby.room_code} to prevent crashes/desync:`}
            </p>

            <div className="mt-3 max-h-60 space-y-2 overflow-y-auto text-xs text-[#14111D]">
              {mismatchModal.diff.fork_mismatch && (
                <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-2.5">
                  <strong>{isTr ? "Farklı Fork:" : "Fork Mismatch:"}</strong>{" "}
                  {mismatchModal.diff.fork_mismatch.current_fork_id} →{" "}
                  <span className="font-bold text-emerald-500">
                    {mismatchModal.diff.fork_mismatch.required_fork_id}
                  </span>
                </div>
              )}
              {mismatchModal.diff.missing_mods.length > 0 && (
                <div className="rounded-xl border border-sky-500/30 bg-sky-500/10 p-2.5">
                  <strong>{isTr ? "Kurulacak Eksik Modlar:" : "Missing Mods:"}</strong>{" "}
                  {mismatchModal.diff.missing_mods
                    .map((m) => `${m.title} (${m.version})`)
                    .join(", ")}
                </div>
              )}
              {mismatchModal.diff.version_mismatches.length > 0 && (
                <div className="rounded-xl border border-pink-500/30 bg-pink-500/10 p-2.5">
                  <strong>{isTr ? "Sürümü Eşitlenecek Modlar:" : "Version Mismatches:"}</strong>{" "}
                  {mismatchModal.diff.version_mismatches
                    .map((m) => `${m.title}: ${m.current_version} → ${m.required_version}`)
                    .join(", ")}
                </div>
              )}
              {mismatchModal.diff.extra_mods.length > 0 && (
                <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-2.5">
                  <strong>{isTr ? "Devre Dışı Bırakılacak Fazla Modlar:" : "Extra Mods to Disable:"}</strong>{" "}
                  {mismatchModal.diff.extra_mods.map((m) => m.title).join(", ")}
                </div>
              )}
            </div>

            <div className="mt-4 flex justify-end gap-2">
              <button
                type="button"
                className="rounded-xl border border-[#EAE3F4] bg-[#F6F3FB] px-4 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9]"
                disabled={syncing}
                onClick={() => setMismatchModal(null)}
              >
                {isTr ? "İptal" : "Cancel"}
              </button>
              <button
                type="button"
                className="rounded-xl bg-[#E5195E] px-4 py-2 text-xs font-bold text-white hover:bg-[#cc1452] disabled:opacity-50"
                disabled={syncing}
                onClick={() => handleSyncAndJoin(mismatchModal.lobby)}
              >
                {syncing
                  ? isTr
                    ? "Eşitleniyor..."
                    : "Syncing..."
                  : isTr
                    ? "Otomatik Eşitle ve Katıl"
                    : "Auto-Sync & Join"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
