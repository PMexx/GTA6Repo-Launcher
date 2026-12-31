import type {
  ForkCatalogEntry,
  ForkFamily,
  GameServer,
  GpuFilter,
  InstalledMod,
  ModSummary,
  SaveLocationInfo,
} from "../types";

export function computeModInstallStatus(
  remote: ModSummary,
  installed: InstalledMod[]
): "not-installed" | "installed" | "update-available" {
  const local = installed.find(
    (m) => m.slug === remote.slug || (m.mod_id !== null && m.mod_id === remote.id)
  );
  if (!local) {
    return "not-installed";
  }
  if (
    remote.latest_version &&
    local.version_id !== null &&
    remote.latest_version.id !== local.version_id
  ) {
    return "update-available";
  }
  return "installed";
}

export function formatBytes(bytes?: number | null): string {
  if (!bytes || bytes <= 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatPlaytime(totalSeconds: number | undefined | null, lang: "tr" | "en"): string {
  const secs = Math.max(0, Math.floor(Number(totalSeconds || 0)));
  if (secs === 0) return lang === "tr" ? "0 dk" : "0m";
  if (secs < 60) return lang === "tr" ? "< 1 dk" : "< 1m";
  const hours = Math.floor(secs / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  if (hours === 0) {
    return lang === "tr" ? `${mins} dk` : `${mins}m`;
  }
  return lang === "tr" ? `${hours} sa ${mins} dk` : `${hours}h ${mins}m`;
}

export function formatSessionClock(elapsedSeconds: number): string {
  const secs = Math.max(0, Math.floor(Number(elapsedSeconds || 0)));
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export function encodeShareableProfileCode(name: string, slugs: string[]): string {
  const cleanName = name.trim().slice(0, 64) || "Mod Pack";
  const cleanSlugs = slugs
    .map((s) => s.trim().toLowerCase())
    .filter((s) => /^[a-z0-9_-]{1,120}$/.test(s))
    .slice(0, 60);
  const json = JSON.stringify({ n: cleanName, m: cleanSlugs });
  const bytes = new TextEncoder().encode(json);
  let binary = "";
  for (const b of bytes) {
    binary += String.fromCharCode(b);
  }
  return `g6rpack:${btoa(binary)}`;
}

export function decodeShareableProfileCode(
  raw: string
): { name: string; slugs: string[] } | null {
  const trimmed = raw.trim();
  if (!trimmed.startsWith("g6rpack:")) return null;
  const b64 = trimmed.slice("g6rpack:".length).trim();
  if (!b64 || b64.length > 16000) return null;
  try {
    const binary = atob(b64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    const parsed = JSON.parse(new TextDecoder().decode(bytes));
    if (!parsed || typeof parsed !== "object" || !Array.isArray(parsed.m)) {
      return null;
    }
    const name = String(parsed.n || "Imported Pack").trim().slice(0, 64) || "Imported Pack";
    const slugs = parsed.m
      .map((s: unknown) => String(s || "").trim().toLowerCase())
      .filter((s: string) => /^[a-z0-9_-]{1,120}$/.test(s))
      .slice(0, 60);
    if (slugs.length === 0) return null;
    return { name, slugs: Array.from(new Set(slugs)) };
  } catch {
    return null;
  }
}

export function mapBrowserKeyToEmulatorKey(key: string): string {
  switch (key) {
    case " ":
      return "Space";
    case "ArrowUp":
      return "Up";
    case "ArrowDown":
      return "Down";
    case "ArrowLeft":
      return "Left";
    case "ArrowRight":
      return "Right";
    case "Control":
      return "Ctrl";
    case "Escape":
      return "Esc";
    default:
      return key.length === 1 ? key.toUpperCase() : key;
  }
}

export function resolveRestoreTargetLocation(
  backupId: string,
  locations: SaveLocationInfo[],
  explicitTargetId?: string
): SaveLocationInfo | null {
  if (explicitTargetId) {
    const explicit = locations.find((l) => l.source_id === explicitTargetId);
    if (explicit) return explicit;
  }
  const lc = backupId.toLowerCase();
  for (const loc of locations) {
    if (lc.endsWith(`-${loc.source_id.toLowerCase()}`)) {
      return loc;
    }
  }
  return locations.find((l) => l.exists) ?? locations[0] ?? null;
}

export interface ForkCategoryGroup {
  key: string;
  label: string;
  gpuVendor: string;
  family: ForkFamily;
  forks: ForkCatalogEntry[];
  hasInstalled: boolean;
  hasUpdate: boolean;
}

export function resolveForkCategory(fork: Pick<ForkCatalogEntry, "name" | "category" | "is_local_linked">): string {
  const explicit = fork.category?.trim();
  if (explicit) return explicit;
  const base = fork.name.trim();
  const stripped = base
    .replace(/\s+(?:v?\d+(?:\.\d+)*|build\s*\d+|r\d+|beta\s*\d*|rc\s*\d*|hotfix\s*\d*)$/i, "")
    .trim();
  return stripped || base || "Other";
}

export function groupForksByCategory(forks: ForkCatalogEntry[]): ForkCategoryGroup[] {
  const map = new Map<string, ForkCategoryGroup>();
  for (const fk of forks) {
    const label = resolveForkCategory(fk);
    const key = label.toLowerCase();
    const existing = map.get(key);
    if (existing) {
      existing.forks.push(fk);
      if (fk.is_installed) existing.hasInstalled = true;
      if (fk.update_available) existing.hasUpdate = true;
    } else {
      map.set(key, {
        key,
        label,
        gpuVendor: fk.gpu_vendor,
        family: fk.family,
        forks: [fk],
        hasInstalled: fk.is_installed,
        hasUpdate: fk.update_available,
      });
    }
  }
  return Array.from(map.values());
}

export function pickPreferredForkInGroup(forks: ForkCatalogEntry[]): ForkCatalogEntry | null {
  if (forks.length === 0) return null;
  return forks.find((f) => f.is_installed) ?? forks[0];
}

export function formatForkBuildLabel(
  fork: ForkCatalogEntry,
  categoryLabel: string,
  readyWord: string
): string {
  const cleanName = fork.name.trim();
  const cleanCat = categoryLabel.trim();
  let variant = "";
  if (cleanName.toLowerCase() !== cleanCat.toLowerCase()) {
    if (cleanName.toLowerCase().startsWith(cleanCat.toLowerCase())) {
      variant = cleanName.slice(cleanCat.length).replace(/^[\s\-–•:]+/, "").trim();
    } else {
      variant = cleanName;
    }
  }
  const verStr = fork.is_installed
    ? `v${fork.installed_version || fork.latest_version}`
    : `v${fork.latest_version}`;
  const core =
    variant && variant.toLowerCase() !== verStr.toLowerCase()
      ? `${variant} • ${verStr}`
      : verStr;
  return fork.is_installed ? `${core} [${readyWord}]` : core;
}

export function filterForksByGpu(
  forks: ForkCatalogEntry[],
  filter: GpuFilter
): ForkCatalogEntry[] {
  if (filter === "all") return forks;
  return forks.filter((fk) => {
    const v = fk.gpu_vendor.trim().toLowerCase();
    return v === filter || v === "all" || v === "any";
  });
}

export function resolveInitialGpuFilter(
  detectedVendor: string | null | undefined,
  forks: ForkCatalogEntry[],
  savedOverride?: string | null
): GpuFilter {
  if (savedOverride === "all" || savedOverride === "nvidia" || savedOverride === "amd") {
    return savedOverride;
  }
  const v = (detectedVendor || "").trim().toLowerCase();
  if (v === "nvidia" || v === "amd") {
    if (forks.length === 0 || filterForksByGpu(forks, v).length > 0) {
      return v;
    }
  }
  return "all";
}

export type KeybindingGroup = "movement" | "combat" | "system";

export interface KeybindingDescriptor {
  group: KeybindingGroup;
  label: string;
  code: string;
}

export function describeKeybindingRow(
  output: string,
  keys: string,
  isSetting: boolean,
  lang: "tr" | "en"
): KeybindingDescriptor {
  const clean = output.trim();
  const keyLower = clean.toLowerCase();
  const boundLower = (keys || "").trim().toLowerCase();

  if (isSetting) {
    const settingLabels: Record<string, { tr: string; en: string }> = {
      sensitivity: { tr: "Fare Hassasiyeti", en: "Mouse Sensitivity" },
      nativeaim: { tr: "Doğrudan Fare Nişanı (1/0)", en: "Native Raw Mouse Aim (1/0)" },
      inverty: { tr: "Dikey Ekseni Ters Çevir (1/0)", en: "Invert Y-Axis (1/0)" },
      menumouse: { tr: "Menüde Fare İmleci (1/0)", en: "Menu Mouse Cursor (1/0)" },
      sprintmode: { tr: "Koşu Modu (tap / hold)", en: "Sprint Mode (tap / hold)" },
    };
    const match = settingLabels[keyLower];
    return {
      group: "system",
      label: match ? match[lang] : clean,
      code: clean,
    };
  }

  switch (keyLower) {
    case "moveup":
      return {
        group: "movement",
        label: lang === "tr" ? "İleri Yürü / Sür" : "Move / Drive Forward",
        code: clean,
      };
    case "movedown":
      return {
        group: "movement",
        label: lang === "tr" ? "Geri Yürü / Sür" : "Move / Drive Backward",
        code: clean,
      };
    case "moveleft":
      return {
        group: "movement",
        label: lang === "tr" ? "Sola Git / Direksiyon" : "Strafe / Steer Left",
        code: clean,
      };
    case "moveright":
      return {
        group: "movement",
        label: lang === "tr" ? "Sağa Git / Direksiyon" : "Strafe / Steer Right",
        code: clean,
      };
    case "sprint":
      return {
        group: "movement",
        label: lang === "tr" ? "Hızlı Koş (Sprint)" : "Sprint",
        code: clean,
      };
    case "rt":
      return {
        group: "combat",
        label: lang === "tr" ? "Ateş Et / Gaz Ver" : "Fire Weapon / Accelerate",
        code: "RT",
      };
    case "lt":
      return {
        group: "combat",
        label: lang === "tr" ? "Nişan Al / Fren & Geri" : "Aim / Brake & Reverse",
        code: "LT",
      };
    case "rb":
      return {
        group: "combat",
        label: lang === "tr" ? "Siper Al / El Freni" : "Take Cover / Handbrake",
        code: "RB",
      };
    case "lb":
      return {
        group: "combat",
        label: lang === "tr" ? "Silah & Radyo Çarkı" : "Weapon & Radio Wheel",
        code: "LB",
      };
    case "y":
      return {
        group: "combat",
        label: lang === "tr" ? "Araca Bin / İn" : "Enter / Exit Vehicle",
        code: "Y",
      };
    case "x":
      return {
        group: "combat",
        label: lang === "tr" ? "Zıpla / Tırman" : "Jump / Climb",
        code: "X",
      };
    case "b":
      if (boundLower.includes("backspace") || boundLower.includes("esc")) {
        return {
          group: "system",
          label: lang === "tr" ? "Menü Geri / İptal" : "Menu Back / Cancel",
          code: "B",
        };
      }
      return {
        group: "combat",
        label: lang === "tr" ? "Şarjör Değiştir / Yakın Dövüş" : "Reload / Melee",
        code: "B",
      };
    case "a":
      return {
        group: "system",
        label: lang === "tr" ? "Onayla / Seç" : "Confirm / Accept",
        code: "A",
      };
    case "ls":
      return {
        group: "combat",
        label: lang === "tr" ? "Eğil (Gizlilik) / Korna" : "Stealth Crouch / Horn",
        code: "LS",
      };
    case "rs":
      return {
        group: "combat",
        label: lang === "tr" ? "Arkaya Bak / Özel Yetenek" : "Look Behind / Special",
        code: "RS",
      };
    case "dpadright":
      return {
        group: "combat",
        label: lang === "tr" ? "Etkileşim / Farlar" : "Interact / Headlights",
        code: "D-Right",
      };
    case "dpadleft":
      return {
        group: "combat",
        label: lang === "tr" ? "Bomba At / Telefon Sol" : "Quick Throw / D-Left",
        code: "D-Left",
      };
    case "dpadup":
      return {
        group: "combat",
        label: lang === "tr" ? "Telefonu Aç" : "Open Phone",
        code: "D-Up",
      };
    case "dpaddown":
      return {
        group: "combat",
        label: lang === "tr" ? "Karakter & Harita Büyüt" : "Expand Radar / Switch",
        code: "D-Down",
      };
    case "view":
    case "back":
    case "select":
      return {
        group: "system",
        label: lang === "tr" ? "Kamera Açısı Değiştir" : "Change Camera View",
        code: clean,
      };
    case "menu":
    case "start":
      return {
        group: "system",
        label: lang === "tr" ? "Duraklatma Menüsü / Harita" : "Pause Menu / Map",
        code: clean,
      };
    default:
      return {
        group: "combat",
        label: clean,
        code: clean,
      };
  }
}

export type LogLineLevel = "error" | "warn" | "loader" | "info";

export function classifyLogLine(line: string): LogLineLevel {
  const s = (line || "").trim();
  if (!s) return "info";
  if (
    /\b(error|err|fatal|panic|exception|failed|crash|fault|unhandled)\b/i.test(s) ||
    /0x(?:c000|887a)[0-9a-f]{4}/i.test(s) ||
    /\[err(?:or)?\]/i.test(s)
  ) {
    return "error";
  }
  if (
    /\b(warn|warning|deprecated|fallback|timeout|mismatch|missing|skipped)\b/i.test(s) ||
    /\[warn(?:ing)?\]/i.test(s)
  ) {
    return "warn";
  }
  if (
    /\b(vise|asi|gta6repo-loader|chain-loader|plugin|loaded|initialized|hooked)\b/i.test(
      s
    )
  ) {
    return "loader";
  }
  return "info";
}

/** Servers matching every word of the query by name, description or tag, in their original order. */
export function filterGameServers(servers: GameServer[], query: string): GameServer[] {
  // Drops accents, so that "istanbul" also finds "İstanbul".
  const fold = (text: string) => text.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
  const words = fold(query).split(/\s+/).filter(Boolean);
  return servers.filter((s) => {
    const text = fold([s.name, s.description, ...s.tags].join(" "));
    return words.every((w) => text.includes(w));
  });
}

/** A server that does not report its capacity is never shown as full. */
export function isServerFull(server: GameServer): boolean {
  return server.max_players > 0 && server.players >= server.max_players;
}
