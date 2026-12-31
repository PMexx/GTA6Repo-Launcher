import { AlertTriangle, ExternalLink, Globe, Loader2, Lock, RefreshCw, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api/tauri";
import type { Lang } from "../i18n";
import type { GameServer } from "../types";
import { filterGameServers, isServerFull } from "../utils/modHelpers";

const AMERICASM_SITE = "https://americasm.tech";

interface ServersViewProps {
  lang: Lang;
  gameRunning: boolean;
  notify: (msg: string, isError?: boolean) => void;
}

export function ServersView({ lang, gameRunning, notify }: ServersViewProps) {
  const isTr = lang === "tr";
  const [servers, setServers] = useState<GameServer[] | null>(null);
  const [installed, setInstalled] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");

  async function loadServers(refresh: boolean) {
    setLoading(true);
    try {
      const res = await api.listGameServers(refresh);
      setServers(res.servers);
      setInstalled(res.installed);
      setError(null);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    loadServers(false);
  }, []);

  async function handleJoin(server: GameServer) {
    try {
      await api.joinGameServer(server.id);
      notify(
        isTr
          ? "AmericasM açılıyor, sunucuya kendisi bağlanacak."
          : "AmericasM is opening and will connect by itself."
      );
    } catch (err) {
      if (String(err) === "not-installed") {
        setInstalled(false);
        notify(isTr ? "AmericasM bu bilgisayarda kurulu değil." : "AmericasM is not installed on this PC.", true);
      } else {
        notify(String(err), true);
      }
    }
  }

  const shown = filterGameServers(servers ?? [], query);
  const errorText =
    error === "bad-answer"
      ? isTr
        ? "Sunucu listesi okunamadı. Daha sonra tekrar deneyin."
        : "The server list could not be read. Try again later."
      : isTr
        ? "Sunucu listesine ulaşılamadı. İnternet bağlantınızı kontrol edip tekrar deneyin."
        : "The server list could not be reached. Check your internet connection and try again.";

  return (
    <div className="space-y-5">
      <div className="rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-sm">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0 flex-1">
            <h2 className="flex items-center gap-2 text-lg font-bold text-[#14111D]">
              <Globe className="h-5 w-5 text-[#E5195E]" />
              {isTr ? "AmericasM Sunucuları" : "AmericasM Servers"}
            </h2>
            <p className="mt-1 max-w-2xl text-xs text-[#7C7386]">
              {isTr
                ? "AmericasM, bu launcher'dan ayrı bir çok oyunculu programdır. Katıl düğmesi AmericasM'i açar; oyunu buradaki fork ve modlarla değil, kendi emülatörü ve ayarlarıyla başlatır."
                : "AmericasM is a multiplayer program separate from this launcher. Join opens AmericasM, which starts the game with its own emulator and settings, not with the fork and mods selected here."}
            </p>
          </div>
          <button
            type="button"
            className="inline-flex items-center gap-1.5 rounded-xl border border-[#EAE3F4] bg-[#F6F3FB] px-3.5 py-2 text-xs font-semibold text-[#14111D] hover:bg-[#F3EEF9] disabled:opacity-50"
            disabled={loading}
            onClick={() => loadServers(true)}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            {isTr ? "Yenile" : "Refresh"}
          </button>
        </div>

        {servers && !installed && (
          <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5">
            <p className="text-xs text-[#5B546B]">
              {isTr
                ? "AmericasM bu bilgisayarda kurulu değil. Kendi sitesinden edinebilirsiniz."
                : "AmericasM is not installed on this PC. You can get it from its website."}
            </p>
            <button
              type="button"
              className="inline-flex items-center gap-1.5 rounded-xl bg-[#E5195E] px-4 py-2 text-xs font-bold text-white shadow-sm hover:bg-[#cc1452]"
              onClick={() => api.openExternal(AMERICASM_SITE)}
            >
              <ExternalLink className="h-3.5 w-3.5" />
              americasm.tech
            </button>
          </div>
        )}
        {servers && installed && gameRunning && (
          <p className="mt-4 rounded-xl border border-amber-200 bg-amber-50 p-3.5 text-xs text-amber-800">
            {isTr
              ? "Oyun şu anda açık. Bir sunucuya katılmadan önce oyunu kapatın."
              : "The game is running. Close it before you join a server."}
          </p>
        )}
      </div>

      <div className="rounded-2xl border border-[#EAE3F4] bg-white p-5 shadow-sm">
        {error && (
          <p
            role="alert"
            className="flex items-center gap-2 rounded-xl border border-amber-200 bg-amber-50 p-3.5 text-xs text-amber-800"
          >
            <AlertTriangle className="h-4 w-4 shrink-0" />
            {errorText}
          </p>
        )}

        {!servers && loading && (
          <div className="flex items-center justify-center gap-2 p-8 text-xs text-[#7C7386]">
            <Loader2 className="h-4 w-4 animate-spin" />
            {isTr ? "Sunucular yükleniyor..." : "Loading servers..."}
          </div>
        )}

        {servers && servers.length > 0 && (
          <label className={`relative block ${error ? "mt-4" : ""}`}>
            <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-[#7C7386]" />
            <input
              type="text"
              className="w-full rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] py-2 pl-9 pr-3 text-xs text-[#14111D] outline-none focus:border-[#E5195E]"
              placeholder={isTr ? "Sunucu ara" : "Search servers"}
              aria-label={isTr ? "Sunucu ara" : "Search servers"}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
        )}

        {servers && shown.length === 0 && (
          <div className="mt-4 rounded-xl border border-dashed border-[#EAE3F4] p-8 text-center text-xs text-[#7C7386]">
            {servers.length === 0
              ? isTr
                ? "Şu anda herkese açık sunucu yok."
                : "There are no public servers right now."
              : isTr
                ? "Aramanızla eşleşen sunucu yok."
                : "No servers match your search."}
          </div>
        )}

        {shown.length > 0 && (
          <ul className="mt-4 space-y-2.5">
            {shown.map((server) => {
              const full = isServerFull(server);
              return (
                <li
                  key={server.id}
                  className="flex items-center justify-between gap-4 rounded-xl border border-[#EAE3F4] bg-[#F9F7FC] p-3.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-bold text-[#14111D]" title={server.name}>
                        {server.name}
                      </span>
                      {server.whitelisted && (
                        <span
                          className="inline-flex shrink-0 items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-semibold text-amber-600"
                          title={
                            isTr
                              ? "Yalnızca sunucu sahibinin izin verdiği oyuncular girebilir."
                              : "Only players its owner let in can join."
                          }
                        >
                          <Lock className="h-3 w-3" />
                          Whitelist
                        </span>
                      )}
                      {full && (
                        <span className="shrink-0 rounded-full bg-rose-500/15 px-2 py-0.5 text-[11px] font-semibold text-rose-500">
                          {isTr ? "Dolu" : "Full"}
                        </span>
                      )}
                    </div>
                    {server.description && (
                      <p className="mt-0.5 truncate text-xs text-[#7C7386]" title={server.description}>
                        {server.description}
                      </p>
                    )}
                    {server.tags.length > 0 && (
                      <div className="mt-1.5 flex flex-wrap gap-1.5">
                        {server.tags.map((tag, i) => (
                          <span
                            key={i}
                            className="rounded-full bg-[#F3EEF9] px-2 py-0.5 text-[10px] font-semibold text-[#5B546B]"
                          >
                            {tag}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                  <span
                    className="shrink-0 text-xs font-bold tabular-nums text-[#14111D]"
                    title={isTr ? "Oyuncu / kapasite" : "Players / places"}
                  >
                    {server.players}
                    {server.max_players > 0 && (
                      <span className="font-medium text-[#7C7386]"> / {server.max_players}</span>
                    )}
                  </span>
                  <button
                    type="button"
                    className="shrink-0 rounded-xl bg-[#E5195E] px-4 py-2 text-xs font-bold text-white shadow-sm hover:bg-[#cc1452] disabled:opacity-50"
                    disabled={!installed || full || gameRunning}
                    aria-label={isTr ? `${server.name} sunucusuna katıl` : `Join ${server.name}`}
                    onClick={() => handleJoin(server)}
                  >
                    {isTr ? "Katıl" : "Join"}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
