import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { SafeMarkdown } from "../components/SafeMarkdown";
import { DICT, t } from "../i18n";
import type { ForkCatalogEntry, GameServer, InstalledMod, ModSummary } from "../types";
import {
  classifyLogLine,
  computeModInstallStatus,
  decodeShareableProfileCode,
  describeKeybindingRow,
  encodeShareableProfileCode,
  filterForksByGpu,
  filterGameServers,
  formatForkBuildLabel,
  formatPlaytime,
  formatSessionClock,
  groupForksByCategory,
  isServerFull,
  mapBrowserKeyToEmulatorKey,
  pickPreferredForkInGroup,
  resolveForkCategory,
  resolveInitialGpuFilter,
  resolveRestoreTargetLocation,
} from "../utils/modHelpers";

describe("SafeMarkdown XSS sanitization", () => {
  it("strips script tags and javascript: links while rendering headings and lists", () => {
    const malicious = [
      "## Overview",
      "- Clean feature item",
      "<script>window.__xss = 1;</script>",
      "[Click me](javascript:alert(1))",
    ].join("\n\n");

    const { container } = render(<SafeMarkdown markdown={malicious} />);
    expect(container.querySelector("h2")?.textContent).toBe("Overview");
    expect(container.querySelector("li")?.textContent).toBe("Clean feature item");
    expect(container.querySelector("script")).toBeNull();

    const anchor = container.querySelector("a");
    if (anchor) {
      expect(anchor.getAttribute("href") ?? "").not.toContain("javascript:");
    }
  });
});

describe("Bilingual TR / EN dictionary", () => {
  it("switches cleanly between Turkish and English with complete key parity", () => {
    const trKeys = Object.keys(DICT.tr).sort();
    const enKeys = Object.keys(DICT.en).sort();
    expect(trKeys.length).toBeGreaterThan(25);
    expect(trKeys).toEqual(enKeys);
    expect(t("tr", "playGta6")).not.toBe(t("en", "playGta6"));
    expect(t("tr", "playGta6")).not.toBe("playGta6");
  });
});

describe("Mod update badge detection", () => {
  it("detects not-installed, installed, and update-available states accurately", () => {
    const remote: ModSummary = {
      id: 173,
      slug: "true-kbm",
      title: "True KBM",
      category: { slug: "scripts-plugins", name: "Scripts" },
      author: { username: "PMex", verified: true },
      tags: [],
      featured: false,
      stats: { downloads: 10, views: 50, likes: 1, rating_avg: 5, rating_count: 1 },
      latest_version: {
        id: 200,
        version: "1.1.0",
        file_name: "true-kbm-1.1.0.zip",
        file_size_bytes: 1000,
        vt_positives: 0,
        vt_total: 67,
      },
    };

    expect(computeModInstallStatus(remote, [])).toBe("not-installed");

    const installedSame: InstalledMod = {
      mod_id: 173,
      slug: "true-kbm",
      title: "True KBM",
      version_id: 200,
      version: "1.1.0",
      author: "PMex",
      thumbnail_url: null,
      sha256: null,
      vt_status: "CLEAN",
      enabled: true,
      load_order: 0,
      kind: "vise-plugin",
      install_root: "C:\\mods\\true-kbm",
      entry_dlls: [],
      overlay_files: [],
      config_files: [],
      installed_at: "",
    };
    expect(computeModInstallStatus(remote, [installedSame])).toBe("installed");

    const installedOlder: InstalledMod = { ...installedSame, version_id: 146, version: "1.0.0" };
    expect(computeModInstallStatus(remote, [installedOlder])).toBe("update-available");
  });
});

describe("Key capture and Save restore target mapping", () => {
  it("maps browser KeyboardEvent.key names to Larp/Darner bindings.ini names", () => {
    expect(mapBrowserKeyToEmulatorKey("ArrowUp")).toBe("Up");
    expect(mapBrowserKeyToEmulatorKey("ArrowDown")).toBe("Down");
    expect(mapBrowserKeyToEmulatorKey("ArrowLeft")).toBe("Left");
    expect(mapBrowserKeyToEmulatorKey("ArrowRight")).toBe("Right");
    expect(mapBrowserKeyToEmulatorKey("Control")).toBe("Ctrl");
    expect(mapBrowserKeyToEmulatorKey("Escape")).toBe("Esc");
    expect(mapBrowserKeyToEmulatorKey(" ")).toBe("Space");
    expect(mapBrowserKeyToEmulatorKey("w")).toBe("W");
  });

  it("restores Victory/Darner backups to victory save path instead of GimzzyLarp index 0", () => {
    const locs = [
      { source_id: "gimzzy-larp", label: "Gimzzy", path: "C:\\AppData\\Gimzzy", exists: false, file_count: 0, last_modified: null },
      { source_id: "victory", label: "Victory", path: "C:\\Local\\victory", exists: true, file_count: 4, last_modified: null },
    ];
    expect(resolveRestoreTargetLocation("1796000000-victory", locs, "")?.source_id).toBe("victory");
    expect(resolveRestoreTargetLocation("1796000000-auto-exit-victory", locs, "")?.source_id).toBe("victory");
    expect(resolveRestoreTargetLocation("1796000000-auto-exit-gimzzy-larp", locs, "")?.source_id).toBe("gimzzy-larp");
    expect(resolveRestoreTargetLocation("1796000000-gimzzy-larp", locs, "")?.source_id).toBe("gimzzy-larp");
    expect(resolveRestoreTargetLocation("1796000000-custom", locs, "victory")?.source_id).toBe("victory");
  });

  it("formats playtime and live session clocks cleanly in TR and EN", () => {
    expect(formatPlaytime(0, "tr")).toBe("0 dk");
    expect(formatPlaytime(0, "en")).toBe("0m");
    expect(formatPlaytime(42, "tr")).toBe("< 1 dk");
    expect(formatPlaytime(42, "en")).toBe("< 1m");
    expect(formatPlaytime(3725, "tr")).toBe("1 sa 2 dk");
    expect(formatPlaytime(3725, "en")).toBe("1h 2m");
    expect(formatSessionClock(125)).toBe("02:05");
    expect(formatSessionClock(3665)).toBe("01:01:05");
  });

  it("round-trips UTF-8 Turkish profile share codes and rejects malformed pack codes", () => {
    const code = encodeShareableProfileCode("Türkçe + VCPDFR Paketi", [
      "true-kbm",
      "vcpdfr",
      "../bad",
      "true-kbm",
    ]);
    expect(code.startsWith("g6rpack:")).toBe(true);
    const decoded = decodeShareableProfileCode(code);
    expect(decoded).toEqual({
      name: "Türkçe + VCPDFR Paketi",
      slugs: ["true-kbm", "vcpdfr"],
    });
    expect(decodeShareableProfileCode("invalid:abc")).toBeNull();
    expect(decodeShareableProfileCode("g6rpack:!!!")).toBeNull();
  });

  it("maps cryptic controller codes and duplicate B rows to human-readable game actions", () => {
    expect(describeKeybindingRow("MoveUp", "W", false, "tr")).toEqual({
      group: "movement",
      label: "İleri Yürü / Sür",
      code: "MoveUp",
    });
    expect(describeKeybindingRow("RT", "Mouse1", false, "tr").label).toContain("Ateş Et");
    expect(describeKeybindingRow("Y", "F", false, "en").label).toContain("Vehicle");
    // Duplicate B disambiguation: Reload vs Menu Back
    expect(describeKeybindingRow("B", "R", false, "tr").group).toBe("combat");
    expect(describeKeybindingRow("B", "Backspace", false, "tr")).toEqual({
      group: "system",
      label: "Menü Geri / İptal",
      code: "B",
    });
    expect(describeKeybindingRow("Sensitivity", "0.045", true, "en")).toEqual({
      group: "system",
      label: "Mouse Sensitivity",
      code: "Sensitivity",
    });
  });

  it("classifies emulator and mod loader log lines into error, warn, loader, and info", () => {
    expect(classifyLogLine("[ERROR] D3D12 device lost 0x887A0004")).toBe("error");
    expect(classifyLogLine("Unhandled exception 0xC0000005 in plugin")).toBe("error");
    expect(classifyLogLine("[WARN] Missing optional DLSS preset, using fallback")).toBe("warn");
    expect(classifyLogLine("[gta6repo-loader] VISE plugin true_kbm.dll loaded")).toBe("loader");
    expect(classifyLogLine("Frame 12400 compiled 2 pipelines")).toBe("info");
  });
});

describe("Emulator fork category & build grouping", () => {
  it("groups Larp (CNF) and Larp (CNF) v2 into one category with distinct build labels", () => {
    const baseFork = (overrides: Partial<ForkCatalogEntry>): ForkCatalogEntry => ({
      id: "larp",
      name: "Larp (CNF)",
      description: "Clean upstream Larp",
      gpu_vendor: "nvidia",
      family: "larp",
      latest_version: "2026.12.05",
      download_url: "https://gta6repo.com/downloads/forks/larp.zip",
      asset_is_zip: true,
      download_size_bytes: 1000,
      sha256: null,
      installed_version: null,
      exe_path: null,
      is_local_linked: false,
      is_installed: false,
      update_available: false,
      ...overrides,
    });

    const f1 = baseFork({ id: "larp", name: "Larp (CNF)" });
    const f2 = baseFork({
      id: "larp2",
      name: "Larp (CNF) v2",
      is_installed: true,
      installed_version: "2026.12.05",
    });
    const f3 = baseFork({
      id: "gimzzy-larp",
      category: "GimzzyLarp",
      name: "GimzzyLarp",
      latest_version: "3.0.0",
    });

    expect(resolveForkCategory(f1)).toBe("Larp (CNF)");
    expect(resolveForkCategory(f2)).toBe("Larp (CNF)");

    const groups = groupForksByCategory([f3, f1, f2]);
    expect(groups).toHaveLength(2);
    expect(groups[0].label).toBe("GimzzyLarp");
    expect(groups[1].label).toBe("Larp (CNF)");
    expect(groups[1].forks).toHaveLength(2);
    expect(groups[1].hasInstalled).toBe(true);

    expect(pickPreferredForkInGroup(groups[1].forks)?.id).toBe("larp2");
    expect(formatForkBuildLabel(f1, "Larp (CNF)", "Ready")).toBe("v2026.12.05");
    expect(formatForkBuildLabel(f2, "Larp (CNF)", "Ready")).toBe(
      "v2 • v2026.12.05 [Ready]"
    );

    const amdFork = baseFork({ id: "revictory", name: "ReVIctory", gpu_vendor: "amd" });
    const uniFork = baseFork({ id: "universal", name: "Universal", gpu_vendor: "all" });
    expect(filterForksByGpu([f1, amdFork, uniFork], "nvidia").map((x) => x.id)).toEqual([
      "larp",
      "universal",
    ]);
    expect(filterForksByGpu([f1, amdFork, uniFork], "amd").map((x) => x.id)).toEqual([
      "revictory",
      "universal",
    ]);
    expect(resolveInitialGpuFilter("nvidia", [f1, amdFork], null)).toBe("nvidia");
    // Falls back to "all" when detected GPU has 0 published forks so dropdown is never empty by surprise
    expect(resolveInitialGpuFilter("amd", [f1], null)).toBe("all");
    expect(resolveInitialGpuFilter("nvidia", [f1, amdFork], "all")).toBe("all");
  });
});

describe("AmericasM server list", () => {
  const server = (overrides: Partial<GameServer>): GameServer => ({
    id: "cta:0",
    name: "Vice Nights",
    description: "",
    tags: [],
    players: 0,
    max_players: 64,
    whitelisted: false,
    ...overrides,
  });

  it("finds servers by name, description or tag and keeps their order", () => {
    const rows = [
      server({ tags: ["racing"], players: 40 }),
      server({ name: "İstanbul RP", description: "Serious roleplay" }),
    ];
    const names = (query: string) => filterGameServers(rows, query).map((s) => s.name);
    expect(names(" ")).toEqual(["Vice Nights", "İstanbul RP"]);
    expect(names("VICE racing")).toEqual(["Vice Nights"]);
    expect(names("istanbul")).toEqual(["İstanbul RP"]);
    expect(names("serious")).toEqual(["İstanbul RP"]);
    expect(names("zzz")).toEqual([]);
  });

  it("marks a server as full only when its capacity is known and used up", () => {
    expect(isServerFull(server({ players: 64 }))).toBe(true);
    expect(isServerFull(server({ players: 63 }))).toBe(false);
    expect(isServerFull(server({ players: 5, max_players: 0 }))).toBe(false);
  });
});
