// Typed wrappers around the Rust commands (src-tauri/src/commands.rs).
// Every file/folder dialog is opened on the Rust side; the UI never passes a path that is written to.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export type SaveMode = "full" | "arckoor";
export type ThemeMode = "system" | "day" | "night";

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
  save: SaveChoice;
  save_mode: SaveMode;
  robe_red: string | null; // custom robe for the red robe (null = original)
  robe_white: string | null;
  theme: ThemeMode;
  custom_background: boolean; // show the user's picture instead of the Journey art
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
  custom_titlebar: boolean;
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

export interface RobeView {
  id: string;
  name: string;
  author: string | null;
  bundled: boolean;
  red: boolean; // shown with the red robe
  white: boolean; // shown with the white robe
  icon: string; // preview name (see previewUrl), for the robe value (colour and tier) the list was asked for
  custom_icon: boolean;
  banner: string | null; // preview name of the robe's banner for that colour and tier, if it replaces that robe
  scarf: string | null; // preview name of the robe's scarf for that colour, if it changes the scarf
  textures: number;
}

/** URL of a robe preview named by the robe list (served by the app, drawn on first use, then cached). */
export const previewUrl = (name: string) => convertFileSrc(name, "zlpreview");

export interface RobeList {
  robes: RobeView[];
  broken: { folder: string; error: string }[];
  warnings: string[];
  /** Bundled robes the user removed (Settings can bring them back). */
  removed_bundled: { id: string; name: string }[];
}

export interface Finding {
  file: string;
  texture: string | null;
  status: "used" | "unchanged" | "ignored" | "error";
  note: string | null;
}

export interface ImportReport {
  source: string;
  findings: Finding[];
  usable: number;
  suggested_name: string;
  icon: string | null;
  red: boolean;
  white: boolean;
}

export interface VanillaStatus {
  build_id: string | null;
  present: boolean;
  verified: boolean;
  dir: string | null;
  known_build: boolean;
  message: string;
  /** Keeping a robe mod installed by hand: none, possible (the game has one), saved (waiting for Verify). */
  adopt: "none" | "possible" | "saved";
}

export interface AdoptResult {
  id: string;
  name: string;
  red: boolean;
  white: boolean;
  warnings: string[];
  installed: string | null; // what installing it in the game did
  install_error: string | null; // why that failed (the robe is added all the same)
}

export interface StepResult {
  status: "ok" | "blocked" | "failed";
  detail: string;
  action: "ignore_account" | "force_robe" | "allow_unknown" | "adopt_robe" | null;
}

export interface BackupView {
  name: string;
  time_ms: number;
  kind: "steam" | "local";
  summary: string | null;
}

export interface AccountBackups {
  account_id: string;
  label: string;
  backups: BackupView[];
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
  setPreferences: (prefs: {
    save_mode?: SaveMode;
    save?: SaveChoice;
    theme?: ThemeMode;
    custom_background?: boolean;
  }) => invoke<Config>("set_preferences", { prefs }),
  backgroundGet: () => invoke<string | null>("background_get"),
  backgroundPick: () => invoke<Config | null>("background_pick"),
  backgroundClear: () => invoke<Config>("background_clear"),
  levels: () => invoke<LevelInfo[]>("levels"),
  exportSave: (save: SaveChoice) => invoke<ExportResult | null>("export_save", { save }),
  robesList: (robe: number) => invoke<RobeList>("robes_list", { robe }),
  robeSelect: (color: RobeColor, id: string | null) => invoke<Config>("robe_select", { color, id }),
  robeImportPick: (kind: "folder" | "files", robe: number, allowUnknown = false) =>
    invoke<ImportReport | null>("robe_import_pick", { kind, robe, allowUnknown }),
  robeImportIcon: (clear = false) => invoke<string | null>("robe_import_icon", { clear }),
  robeImportCommit: (name: string, author: string) => invoke<string>("robe_import_commit", { name, author }),
  robeImportCancel: () => invoke<void>("robe_import_cancel"),
  robeSetIcon: (id: string) => invoke<boolean>("robe_set_icon", { id }),
  robeResetIcon: (id: string) => invoke<void>("robe_reset_icon", { id }),
  robeRename: (id: string, name: string, author: string) => invoke<void>("robe_rename", { id, name, author }),
  robeDelete: (id: string) => invoke<Config>("robe_delete", { id }),
  robesRestoreBundled: () => invoke<void>("robes_restore_bundled"),
  vanillaStatus: (verify = false) => invoke<VanillaStatus>("vanilla_status", { verify }),
  vanillaBackup: (allowUnknown = false) => invoke<VanillaStatus>("vanilla_backup", { allowUnknown }),
  adoptCapture: () => invoke<VanillaStatus>("adopt_capture"),
  adoptFinish: (name: string, allowUnknown = false) => invoke<AdoptResult>("adopt_finish", { name, allowUnknown }),
  adoptDiscard: () => invoke<VanillaStatus>("adopt_discard"),
  vanillaRestore: (force = false) => invoke<number>("vanilla_restore", { force }),
  windowMinimize: () => invoke<void>("window_minimize"),
  windowToggleMaximize: () => invoke<void>("window_toggle_maximize"),
  windowClose: () => invoke<void>("window_close"),
  windowDrag: () => invoke<void>("window_drag"),
  launchCheck: (ignoreAccount: boolean) => invoke<StepResult>("launch_check", { ignoreAccount }),
  launchRobe: (save: SaveChoice, force: boolean, allowUnknown: boolean) =>
    invoke<StepResult>("launch_robe", { save, force, allowUnknown }),
  launchSave: (save: SaveChoice) => invoke<StepResult>("launch_save", { save }),
  launchStart: () => invoke<StepResult>("launch_start"),
  saveBackupsList: () => invoke<AccountBackups[]>("save_backups_list"),
  saveBackupRestore: (accountId: string, name: string) =>
    invoke<string>("save_backup_restore", { accountId, name }),
};

/** Shown wherever users choose their own robe picture. */
export const ICON_GUIDELINES = [
  "Square PNG, JPEG or WebP, 256×256 recommended (64–1024 px accepted), at most 2 MB.",
  "A transparent background works best (PNG/WebP), with the robe centred and about 10 % margin.",
  "Shown at about 96 px, so avoid fine detail and text.",
];

/** Error text from a rejected command (Rust errors arrive as plain strings). */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}

export type RobeColor = "red" | "white";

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
