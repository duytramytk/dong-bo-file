// Các kiểu dữ liệu phía frontend, khớp với DTO Rust (domain + profile_repository).

export type SyncMode = "update_a_to_b" | "mirror_a_to_b" | "two_way" | "copy_missing_only" | "verify_only";
export type ConflictPolicy = "ask_every_time" | "prefer_a" | "prefer_b" | "keep_both" | "newer_wins";
export type DeletePolicy = "keep" | "mirror" | "ask";
export type VerifyPolicy = "none" | "size" | "hash";

export interface ExcludeRule {
  pattern: string;
  enabled: boolean;
}

export interface ProfileInput {
  name: string;
  folder_a: string;
  folder_b: string;
  sync_mode: SyncMode;
  conflict_policy: ConflictPolicy;
  delete_policy: DeletePolicy;
  verify_policy: VerifyPolicy;
  follow_symlinks: boolean;
  exclude_rules: ExcludeRule[];
}

export interface Profile extends ProfileInput {
  id: string;
  enabled: boolean;
  created_at: number;
  updated_at: number;
  last_success_at: number | null;
}

export interface PathValidation {
  a_exists: boolean;
  b_exists: boolean;
  nested: boolean;
  a_readable: boolean;
  b_readable: boolean;
  a_writable: boolean;
  b_writable: boolean;
  a_volume: string | null;
  b_volume: string | null;
}

export interface AppErrorPayload {
  code: string;
  message: string;
  retryable: boolean;
  severity: string;
}

export type ScanSide = "a" | "b";
export type EntryType = "regular_file" | "directory" | "symlink" | "other";
export type ScanStatus = "running" | "completed" | "cancelled" | "failed";

export interface ScanEntry {
  side: ScanSide;
  relative_path: string;
  comparison_key: string;
  absolute_path: string;
  entry_type: EntryType;
  size_bytes: number | null;
  modified_ns: number | null;
  created_ns: number | null;
  readable: boolean;
  error_code: string | null;
}

export interface ScanSession {
  id: string;
  profile_id: string;
  status: ScanStatus;
  started_at: number;
  finished_at: number | null;
  files_a: number;
  files_b: number;
  bytes_a: number;
  bytes_b: number;
  warning_count: number;
  error_count: number;
}

export interface ScanProgressEvent {
  scan_id: string;
  side: ScanSide;
  files_scanned: number;
  bytes_scanned: number;
  current_path: string;
  elapsed_ms: number;
}

export interface ScanFinishedEvent {
  scan_id: string;
  status: ScanStatus;
  files_a: number;
  files_b: number;
  bytes_a: number;
  bytes_b: number;
  warning_count: number;
  error_count: number;
  duration_ms: number;
  error_message: string | null;
}

export type ActionKind =
  | "create_directory"
  | "copy_a_to_b"
  | "copy_b_to_a"
  | "replace_a_to_b"
  | "replace_b_to_a"
  | "delete_from_a"
  | "delete_from_b"
  | "rename_in_a"
  | "rename_in_b"
  | "keep_both"
  | "skip"
  | "conflict"
  | "error";

export type PlanStatus = "building" | "ready" | "cancelled" | "failed";

export interface PlanItem {
  id: string;
  plan_id: string;
  relative_path: string;
  comparison_key: string;
  action: ActionKind;
  reason: string;
  source_side: ScanSide | null;
  destination_side: ScanSide | null;
  source_size: number | null;
  destination_size: number | null;
  source_modified_ns: number | null;
  destination_modified_ns: number | null;
  source_hash: string | null;
  destination_hash: string | null;
  selected: boolean;
  risk_level: string;
  sequence_no: number;
}

export interface PlanRecord {
  id: string;
  scan_id: string;
  profile_id: string;
  status: PlanStatus;
  created_at: number;
  source_revision: string | null;
  selected_count: number;
  total_copy_bytes: number;
}

export interface PlanSummary {
  plan_id: string;
  total_items: number;
  selected_items: number;
  total_copy_bytes: number;
  by_action: Record<string, number>;
  by_risk: Record<string, number>;
}

export interface RiskWarning {
  code: string;
  actual: number;
  threshold: number;
}

export interface RiskAssessment {
  delete_count: number;
  overwrite_bytes: number;
  change_count: number;
  total_items: number;
  warnings: RiskWarning[];
}

export interface PlanProgressEvent {
  plan_id: string;
  items_processed: number;
  elapsed_ms: number;
}

export interface PlanFinishedEvent extends PlanSummary {
  status: PlanStatus;
  duration_ms: number;
  error_message: string | null;
}

export interface PlanBuildResult {
  plan_id: string;
}

export interface ScanStartResult {
  scan_id: string;
}

export interface SyncStartResult {
  session_id: string;
}

export type SyncSessionStatus =
  | "running"
  | "completed"
  | "cancelled"
  | "failed"
  | "interrupted"
  | "reviewed"
  | "rolled_back"
  | "rollback_cancelled";

export interface SyncSessionRow {
  id: string;
  profile_id: string;
  plan_id: string;
  status: SyncSessionStatus;
  started_at: number;
  finished_at: number | null;
  processed_items: number;
  success_items: number;
  failed_items: number;
  skipped_items: number;
  processed_bytes: number;
  error_summary: string | null;
  app_version: string;
}

export interface RecoverySessionInfo {
  session: SyncSessionRow;
  profile_name: string;
}

export interface SyncActionRow {
  id: string;
  session_id: string;
  plan_item_id: string;
  sequence_no: number;
  status: string;
  started_at: number | null;
  finished_at: number | null;
  source_path: string | null;
  destination_path: string | null;
  temp_path: string | null;
  backup_path: string | null;
  bytes_copied: number;
  source_hash: string | null;
  destination_hash: string | null;
  error_code: string | null;
  error_message: string | null;
  retry_count: number;
}

export interface SyncProgressEvent {
  session_id: string;
  processed: number;
  success: number;
  failed: number;
  skipped: number;
  bytes_copied: number;
  current_path: string;
  elapsed_ms: number;
}

export interface SyncFinishedEvent {
  session_id: string;
  status: SyncSessionStatus;
  processed: number;
  success: number;
  failed: number;
  skipped: number;
  bytes_copied: number;
  duration_ms: number;
  error_message: string | null;
}

export interface RollbackProgressEvent {
  session_id: string;
  processed: number;
  restored: number;
  removed: number;
  failed: number;
  elapsed_ms: number;
}

export interface RollbackFinishedEvent {
  session_id: string;
  status: string;
  processed: number;
  restored: number;
  removed: number;
  failed: number;
  duration_ms: number;
  error_message: string | null;
}

export interface LogTail {
  lines: string[];
  log_dir: string;
}

export interface VolumeInfo {
  serial: string | null;
  label: string | null;
  filesystem: string | null;
  drive_letter: string | null;
  root: string | null;
}

export interface DriveBinding {
  id: string;
  profile_id: string;
  side: string;
  volume_serial: string | null;
  volume_label: string | null;
  filesystem: string | null;
  expected_root: string | null;
  last_drive_letter: string | null;
  auto_prompt: boolean;
}

export interface DriveBindingInput {
  id?: string | null;
  profile_id: string;
  side: string;
  volume_serial?: string | null;
  volume_label?: string | null;
  filesystem?: string | null;
  expected_root?: string | null;
  last_drive_letter?: string | null;
  auto_prompt?: boolean;
}

export interface VolumeMatch {
  binding: DriveBinding;
  current_root: string | null;
  current_drive_letter: string | null;
}

export interface Schedule {
  profile_id: string;
  enabled: boolean;
  interval_minutes: number;
  run_on_startup: boolean;
  last_run_at: number | null;
}

export interface ScheduleInput {
  profile_id: string;
  enabled: boolean;
  interval_minutes: number;
  run_on_startup?: boolean;
}
