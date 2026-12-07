// Typed wrappers around the Rust commands (src-tauri/src/commands.rs).
// Every file/folder dialog is opened on the Rust side; the UI never passes a path that is written to.
import { invoke } from "@tauri-apps/api/core";

export type LevelArt = "arckoor" | "original";
export type SaveMode = "full" | "arckoor";

export interface SaveChoice {
  level: number; // 1..=11
  robe: number; // 0..=6
  scarf: number; // 0..=30
  symbol: number; // 0..=20
}

export interface Account {
  id: string;
  label: string;
  steam_account_id: number | null;
  save_dirs: string[];
  paths_edited: boolean;
}

export interface Config {
  version: number;
  setup_complete: boolean;
  game_dir: string | null;
  accounts: Account[];
  active_account: string | null;
  level_art: LevelArt;
  save: SaveChoice;
  save_mode: SaveMode;
  robe: string | null;
}

export interface StateView {
  config: Config;
  warnings: string[];
  setup_needed: boolean;
}

export interface AppInfo {
  name: string;
  version: string;
  license: string;
  config_dir: string;
  data_dir: string;
}

export interface DetectedAccount {
  account_id: number;
  name: string;
  has_save: boolean;
  save_dirs: string[];
  active: boolean;
}

export interface Detection {
  steam: { root: string; kind: "native" | "flatpak" | "snap" } | null;
  game: { dir: string; build_id: string | null } | null;
  accounts: DetectedAccount[];
  active_source: string | null;
  local_save_dir: string | null;
}

export interface DirCheck {
  ok: boolean;
  path: string;
  message: string;
  build_id?: string;
  save_kind?: "steam" | "local";
  has_save?: boolean;
}

export interface LevelInfo {
  level: number;
  name: string;
  standard: boolean;
  max_scarf_red: number;
  max_scarf_white: number;
}

export interface ExportResult {
  path: string;
  scarf_reachable: boolean;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getState: () => invoke<StateView>("get_state"),
  detect: () => invoke<{ detection: Detection; config: Config }>("detect"),
  checkGameDir: (path: string) => invoke<DirCheck>("check_game_dir", { path }),
  checkSaveDir: (path: string) => invoke<DirCheck>("check_save_dir", { path }),
  pickGameDir: () => invoke<DirCheck | null>("pick_game_dir"),
  pickSaveDir: () => invoke<DirCheck | null>("pick_save_dir"),
  completeSetup: (gameDir: string) => invoke<Config>("complete_setup", { gameDir }),
  setGameDir: (gameDir: string) => invoke<Config>("set_game_dir", { gameDir }),
  accountAdd: (label: string, saveDirs: string[]) => invoke<Config>("account_add", { label, saveDirs }),
  accountUpdate: (id: string, label: string | null, saveDirs: string[] | null) =>
    invoke<Config>("account_update", { id, label, saveDirs }),
  accountRemove: (id: string) => invoke<Config>("account_remove", { id }),
  accountSelect: (id: string) => invoke<Config>("account_select", { id }),
  setPreferences: (prefs: { level_art?: LevelArt; save_mode?: SaveMode; save?: SaveChoice }) =>
    invoke<Config>("set_preferences", { prefs }),
  levels: () => invoke<LevelInfo[]>("levels"),
  exportSave: (save: SaveChoice) => invoke<ExportResult | null>("export_save", { save }),
};

/** Error text from a rejected command (Rust errors arrive as plain strings). */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}

/** Robe raw value → color/tier, as in save_engine (0–3 red 1–4, 4–6 white 2–4). */
export function robeInfo(raw: number): { color: "red" | "white"; tier: number } {
  return raw <= 3 ? { color: "red", tier: raw + 1 } : { color: "white", tier: raw - 2 };
}

/** Longest scarf possible when entering `level` with `robe`. */
export function maxScarf(levels: LevelInfo[], level: number, robe: number): number {
  const l = levels.find((x) => x.level === level);
  if (!l) return 30;
  return robeInfo(robe).color === "white" ? l.max_scarf_white : l.max_scarf_red;
}
