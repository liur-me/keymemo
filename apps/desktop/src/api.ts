import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type VaultInitState = "uninitialized" | "initialized" | "corruptMissingMeta";

export type CaptureStatus =
  | { state: "running"; imePid: number }
  | { state: "paused" }
  | {
      state: "permissionRequired";
      accessibilityGranted: boolean;
      inputMonitoringGranted: boolean;
    }
  | { state: "unsupportedPlatform"; message: string }
  | { state: "failed"; message: string };

export interface PermissionState {
  accessibilityGranted: boolean;
  inputMonitoringGranted: boolean;
}

export interface ExcludedAppRule {
  id: string;
  name: string;
  bundleId?: string | null;
}

export interface KeyMemoConfig {
  deviceId?: string;
  includePasteContent: boolean;
  excludedApps: ExcludedAppRule[];
  excludedTitleKeywords?: string[];
  idleFlushSecs: number;
  autostartEnabled: boolean;
  autoLockMinutes: number;
  customVaultDir?: string | null;
}

export interface AppOverview {
  vaultState: VaultInitState;
  unlocked: boolean;
  vaultDir: string;
  dayCount: number;
  captureStatus: CaptureStatus;
  permissions: PermissionState;
  isPaused: boolean;
  secureInputActive: boolean;
  sessionCapturedCount: number;
  platform: string;
  biometricAvailable: boolean;
  biometricEnabled: boolean;
  config: KeyMemoConfig;
}

export interface DaySummary {
  dayKey: string;
  entryCount: number;
  charCount: number;
  apps: string[];
}

export interface MemoEntry {
  id: string;
  timestamp: string;
  dayKey: string;
  appName: string;
  appBundleId: string;
  windowTitle?: string | null;
  contextUrl?: string | null;
  editedText: string;
  rawText: string;
  hadEdits: boolean;
  flushReason: string;
}

export type DigestPeriod = "day" | "week" | "month" | "year";

export interface DigestRecord {
  id: string;
  period: DigestPeriod;
  periodKey: string;
  title: string;
  content: string;
  tags: string[];
  generator?: string | null;
  createdAt: string;
  updatedAt: string;
}

export const api = {
  getOverview: () => invoke<AppOverview>("get_overview"),
  initVault: (passphrase: string, enableAutostart: boolean) =>
    invoke<AppOverview>("init_vault_cmd", { passphrase, enableAutostart }),
  unlockVault: (passphrase: string, enableBiometric = false) =>
    invoke<AppOverview>("unlock_vault_cmd", { passphrase, enableBiometric }),
  unlockWithBiometric: () => invoke<AppOverview>("unlock_with_biometric_cmd"),
  enableBiometric: (passphrase: string) =>
    invoke<AppOverview>("enable_biometric_cmd", { passphrase }),
  disableBiometric: () => invoke<AppOverview>("disable_biometric_cmd"),
  lockVault: () => invoke<AppOverview>("lock_vault_cmd"),
  changePassword: (oldPassphrase: string, newPassphrase: string) =>
    invoke<void>("change_password_cmd", { oldPassphrase, newPassphrase }),
  getDaySummaries: () => invoke<DaySummary[]>("get_day_summaries"),
  getDayEntries: (dayKey: string) => invoke<MemoEntry[]>("get_day_entries", { dayKey }),
  searchEntries: (query: string, appFilter?: string, limit = 200) =>
    invoke<MemoEntry[]>("search_entries", { query, appFilter: appFilter || null, limit }),
  deleteEntry: (dayKey: string, entryId: string) =>
    invoke<boolean>("delete_entry_cmd", { dayKey, entryId }),
  deleteDay: (dayKey: string) => invoke<boolean>("delete_day_cmd", { dayKey }),
  exportDay: (dayKey: string, format: "markdown" | "jsonl", includeRaw: boolean) =>
    invoke<string>("export_day_cmd", { dayKey, format, includeRaw }),
  listDigests: (period?: DigestPeriod) =>
    invoke<DigestRecord[]>("list_digests_cmd", { period: period || null }),
  getDigest: (period: DigestPeriod, periodKey: string) =>
    invoke<DigestRecord | null>("get_digest_cmd", { period, periodKey }),
  saveDigest: (
    period: DigestPeriod,
    periodKey: string,
    title: string,
    content: string,
    tags: string[]
  ) => invoke<DigestRecord>("save_digest_cmd", { period, periodKey, title, content, tags }),
  deleteDigest: (period: DigestPeriod, periodKey: string) =>
    invoke<boolean>("delete_digest_cmd", { period, periodKey }),
  searchDigests: (query: string, limit = 50) =>
    invoke<DigestRecord[]>("search_digests_cmd", { query, limit }),
  setPaused: (paused: boolean) => invoke<AppOverview>("set_paused_cmd", { paused }),
  updateConfig: (config: KeyMemoConfig) => invoke<AppOverview>("update_config_cmd", { config }),
  retryCapture: () => invoke<AppOverview>("retry_capture_cmd"),
  restartApp: () => invoke<void>("restart_app_cmd"),
  openPermissionSettings: (kind: "accessibility" | "input") =>
    invoke<void>("open_permission_settings_cmd", { kind }),
  revealVault: () => invoke<void>("reveal_vault_cmd"),
  revealApp: () => invoke<void>("reveal_app_cmd"),
  onEntryCaptured: (cb: (dayKey: string) => void): Promise<UnlistenFn> =>
    listen<string>("keymemo://entry-captured", (e) => cb(e.payload)),
  onDigestsChanged: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://digests-changed", () => cb()),
  onVaultLocked: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://vault-locked", () => cb()),
  onStatusChanged: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://capture-status", () => cb()),
  onOverviewChanged: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://overview-changed", () => cb()),
  onWindowShown: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://window-shown", () => cb()),
  onWindowFocusedLocked: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://window-focused-locked", () => cb()),
  onWindowBlurred: (cb: () => void): Promise<UnlistenFn> =>
    listen("keymemo://window-blurred", () => cb()),
};
