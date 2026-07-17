import type {
  AppErrorPayload,
  PathValidation,
  PlanBuildResult,
  PlanFinishedEvent,
  PlanItem,
  PlanProgressEvent,
  PlanRecord,
  PlanSummary,
  Profile,
  RiskAssessment,
  ProfileInput,
  RecoverySessionInfo,
  RollbackFinishedEvent,
  RollbackProgressEvent,
  ScanEntry,
  ScanFinishedEvent,
  ScanProgressEvent,
  ScanSession,
  ScanStartResult,
  SyncActionRow,
  SyncFinishedEvent,
  SyncProgressEvent,
  SyncSessionRow,
  SyncStartResult,
  LogTail,
  VolumeInfo,
  DriveBinding,
  DriveBindingInput,
  VolumeMatch,
  Schedule,
  ScheduleInput,
} from "../types";

// Wrapper gọi Tauri command (03-Technical-Architecture §5). Frontend không truy cập
// filesystem trực tiếp — mọi logic nằm ở backend Rust.

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  // Tauri v2: @tauri-apps/api/core
  const { invoke: call } = await import("@tauri-apps/api/core");
  return call<T>(cmd, args);
}

type UnlistenFn = () => void;

export const api = {
  async profileList(): Promise<Profile[]> {
    return invoke<Profile[]>("profile_list");
  },
  async profileCreate(input: ProfileInput): Promise<Profile> {
    return invoke<Profile>("profile_create", { input });
  },
  async profileUpdate(id: string, input: ProfileInput): Promise<Profile> {
    return invoke<Profile>("profile_update", { id, input });
  },
  async profileDelete(id: string): Promise<void> {
    return invoke<void>("profile_delete", { id });
  },
  async profileValidatePaths(folder_a: string, folder_b: string): Promise<PathValidation> {
    return invoke<PathValidation>("profile_validate_paths", { folder_a, folder_b });
  },
  async scanStart(profileId: string): Promise<ScanStartResult> {
    return invoke<ScanStartResult>("scan_start", { profileId });
  },
  async scanCancel(scanId: string): Promise<void> {
    return invoke<void>("scan_cancel", { scanId });
  },
  async scanStatus(scanId: string): Promise<ScanSession> {
    return invoke<ScanSession>("scan_status", { scanId });
  },
  async scanEntries(
    scanId: string,
    side?: "a" | "b",
    limit = 500,
    offset = 0,
  ): Promise<ScanEntry[]> {
    return invoke<ScanEntry[]>("scan_entries", {
      scanId,
      side: side ?? null,
      limit,
      offset,
    });
  },
  async planBuild(profileId: string, scanId: string): Promise<PlanBuildResult> {
    return invoke<PlanBuildResult>("plan_build", { profileId, scanId });
  },
  async planCancel(planId: string): Promise<void> {
    return invoke<void>("plan_cancel", { planId });
  },
  async planStatus(planId: string): Promise<PlanRecord> {
    return invoke<PlanRecord>("plan_status", { planId });
  },
  async planSummary(planId: string): Promise<PlanSummary> {
    return invoke<PlanSummary>("plan_summary", { planId });
  },
  async planRisk(planId: string): Promise<RiskAssessment> {
    return invoke<RiskAssessment>("plan_risk", { planId });
  },
  async planItems(
    planId: string,
    opts?: {
      action?: string;
      risk?: string;
      only_selected?: boolean;
      limit?: number;
      offset?: number;
    },
  ): Promise<PlanItem[]> {
    return invoke<PlanItem[]>("plan_items", {
      planId,
      action: opts?.action ?? null,
      risk: opts?.risk ?? null,
      onlySelected: opts?.only_selected ?? null,
      limit: opts?.limit ?? 500,
      offset: opts?.offset ?? 0,
    });
  },
  async planItemSetSelected(
    planId: string,
    itemId: string,
    selected: boolean,
  ): Promise<void> {
    return invoke<void>("plan_item_set_selected", { planId, itemId, selected });
  },
  async planItemResolve(
    planId: string,
    itemId: string,
    resolution: "prefer_a" | "prefer_b" | "keep_both" | "skip",
  ): Promise<PlanItem> {
    return invoke<PlanItem>("plan_item_resolve", { planId, itemId, resolution });
  },
  async syncStart(profileId: string, planId: string): Promise<SyncStartResult> {
    return invoke<SyncStartResult>("sync_start", { profileId, planId });
  },
  async syncCancel(sessionId: string): Promise<void> {
    return invoke<void>("sync_cancel", { sessionId });
  },
  async syncStatus(sessionId: string): Promise<SyncSessionRow> {
    return invoke<SyncSessionRow>("sync_status", { sessionId });
  },
  async syncReport(sessionId: string): Promise<[SyncSessionRow, SyncActionRow[]]> {
    return invoke<[SyncSessionRow, SyncActionRow[]]>("sync_report", { sessionId });
  },
  async syncSessions(profileId: string): Promise<SyncSessionRow[]> {
    return invoke<SyncSessionRow[]>("sync_sessions", { profileId });
  },
  async syncRollback(sessionId: string): Promise<void> {
    return invoke<void>("sync_rollback", { sessionId });
  },
  async syncRetryFailed(sessionId: string): Promise<SyncStartResult> {
    return invoke<SyncStartResult>("sync_retry_failed", { sessionId });
  },
  async syncExportReport(
    sessionId: string,
    path: string,
    format: "json" | "csv",
  ): Promise<void> {
    return invoke<void>("sync_export_report", { sessionId, path, format });
  },
  async recoveryPending(): Promise<RecoverySessionInfo[]> {
    return invoke<RecoverySessionInfo[]>("recovery_pending");
  },
  async recoveryDismiss(sessionId: string): Promise<void> {
    return invoke<void>("recovery_dismiss", { sessionId });
  },
  async logsTail(maxLines = 500): Promise<LogTail> {
    return invoke<LogTail>("logs_tail", { maxLines });
  },
  async logsClear(): Promise<number> {
    return invoke<number>("logs_clear");
  },
  async logsOpenFolder(): Promise<void> {
    return invoke<void>("logs_open_folder");
  },
  async diagnosticExport(destPath: string, redact = true): Promise<string> {
    return invoke<string>("diagnostic_export", { destPath, redact });
  },
  async settingsGetAll(): Promise<Record<string, string>> {
    return invoke<Record<string, string>>("settings_get_all");
  },
  async settingsGet(key: string): Promise<string | null> {
    return invoke<string | null>("settings_get", { key });
  },
  async settingsSet(key: string, value: string): Promise<void> {
    return invoke<void>("settings_set", { key, value });
  },
  async volumeQuery(path: string): Promise<VolumeInfo | null> {
    return invoke<VolumeInfo | null>("volume_query", { path });
  },
  async volumeList(): Promise<VolumeInfo[]> {
    return invoke<VolumeInfo[]>("volume_list");
  },
  async driveBindingList(profileId: string): Promise<DriveBinding[]> {
    return invoke<DriveBinding[]>("drive_binding_list", { profileId });
  },
  async driveBindingUpsert(input: DriveBindingInput): Promise<DriveBinding> {
    return invoke<DriveBinding>("drive_binding_upsert", { input });
  },
  async driveBindingDelete(id: string): Promise<void> {
    return invoke<void>("drive_binding_delete", { id });
  },
  async driveBindingDetect(): Promise<VolumeMatch[]> {
    return invoke<VolumeMatch[]>("drive_binding_detect");
  },
  async autostartGet(): Promise<boolean> {
    return invoke<boolean>("autostart_get");
  },
  async autostartSet(enable: boolean): Promise<void> {
    return invoke<void>("autostart_set", { enable });
  },
  async windowHide(): Promise<void> {
    return invoke<void>("window_hide");
  },
  async windowShow(): Promise<void> {
    return invoke<void>("window_show");
  },
  async scheduleGet(profileId: string): Promise<Schedule | null> {
    return invoke<Schedule | null>("schedule_get", { profileId });
  },
  async scheduleSet(input: ScheduleInput): Promise<Schedule> {
    return invoke<Schedule>("schedule_set", { input });
  },
  async scheduleListDue(): Promise<string[]> {
    return invoke<string[]>("schedule_list_due");
  },
  async scheduleNextRun(profileId: string): Promise<number | null> {
    return invoke<number | null>("schedule_next_run", { profileId });
  },
  async scheduleMarkRun(profileId: string): Promise<void> {
    return invoke<void>("schedule_mark_run", { profileId });
  },
};

// Lắng nghe sự kiện quét từ backend (05-Scanning §13).
export async function onScanProgress(cb: (e: ScanProgressEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<ScanProgressEvent>("scan-progress", (ev) => cb(ev.payload));
}

export async function onScanFinished(cb: (e: ScanFinishedEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<ScanFinishedEvent>("scan-finished", (ev) => cb(ev.payload));
}

export async function onPlanProgress(cb: (e: PlanProgressEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<PlanProgressEvent>("plan-progress", (ev) => cb(ev.payload));
}

export async function onPlanFinished(cb: (e: PlanFinishedEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<PlanFinishedEvent>("plan-finished", (ev) => cb(ev.payload));
}

export async function onSyncProgress(cb: (e: SyncProgressEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<SyncProgressEvent>("sync-progress", (ev) => cb(ev.payload));
}

export async function onSyncFinished(cb: (e: SyncFinishedEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<SyncFinishedEvent>("sync-finished", (ev) => cb(ev.payload));
}

export async function onRollbackProgress(cb: (e: RollbackProgressEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<RollbackProgressEvent>("rollback-progress", (ev) => cb(ev.payload));
}

export async function onRollbackFinished(cb: (e: RollbackFinishedEvent) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<RollbackFinishedEvent>("rollback-finished", (ev) => cb(ev.payload));
}

export async function onScheduleDue(cb: (profileIds: string[]) => void): Promise<UnlistenFn> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<string[]>("schedule-due", (ev) => cb(ev.payload));
}

export function isAppError(e: unknown): e is AppErrorPayload {
  return (
    typeof e === "object" &&
    e !== null &&
    "code" in e &&
    "message" in e
  );
}

export function errorMessage(e: unknown): string {
  if (isAppError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}
