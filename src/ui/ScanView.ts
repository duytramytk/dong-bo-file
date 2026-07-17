import type {
  PlanFinishedEvent,
  PlanItem,
  PlanProgressEvent,
  PlanSummary,
  Profile,
  RiskAssessment,
  RiskWarning,
  ScanEntry,
  ScanFinishedEvent,
  ScanProgressEvent,
  SyncActionRow,
  SyncFinishedEvent,
  SyncProgressEvent,
} from "../types";
import { t } from "../i18n/i18n";

const LABELED_REASONS = new Set([
  "two_way_a_changed",
  "two_way_b_changed",
  "two_way_only_a",
  "two_way_only_b",
  "two_way_a_deleted",
  "two_way_b_deleted",
  "two_way_converged",
  "two_way_no_change",
  "conflict_both_changed",
  "conflict_both_new",
  "conflict_delete_edit",
]);

function reasonLabel(code: string): string {
  if (LABELED_REASONS.has(code)) {
    return t(`reason_${code}` as Parameters<typeof t>[0]);
  }
  return code;
}
import {
  api,
  errorMessage,
  onPlanFinished,
  onPlanProgress,
  onScanFinished,
  onScanProgress,
  onSyncFinished,
  onSyncProgress,
} from "../api/ipc";

// Giao diện quét và xem trước plan (Pha 2 + Pha 3).
export function renderScanView(profile: Profile, onClose: () => void): HTMLElement {
  const overlay = document.createElement("div");
  overlay.className = "overlay";

  const modal = document.createElement("div");
  modal.className = "modal scan-view";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-label", `${t("scan_preview")}: ${profile.name}`);

  const title = document.createElement("h2");
  title.textContent = `${t("scan_preview")}: ${profile.name}`;
  modal.appendChild(title);

  const path = document.createElement("div");
  path.className = "profile-path";
  path.textContent = `${profile.folder_a}  →  ${profile.folder_b}`;
  modal.appendChild(path);

  const experimentalModes = new Set(["mirror_a_to_b", "two_way"]);
  if (experimentalModes.has(profile.sync_mode)) {
    const banner = document.createElement("div");
    banner.className = "mode-warning";
    banner.textContent = t("experimental_profile_banner");
    modal.appendChild(banner);
  }

  const statusEl = document.createElement("div");
  statusEl.className = "validation";
  statusEl.textContent = t("scanning");
  modal.appendChild(statusEl);

  const UNSUPPORTED_ACTIONS = new Set([
    "conflict",
    "rename_in_a",
    "rename_in_b",
    "error",
  ]);

  const progress = document.createElement("div");
  progress.className = "scan-progress";
  progress.innerHTML = `
    <div class="scan-row"><span>${t("side_a")}</span><b data-a>0</b><span data-ba>0 B</span></div>
    <div class="scan-row"><span>${t("side_b")}</span><b data-b>0</b><span data-bb>0 B</span></div>
    <div class="scan-row"><span>${t("current")}</span><b data-cur></b></div>
    <div class="scan-row"><span>${t("elapsed")}</span><b data-el>0s</b></div>
  `;
  modal.appendChild(progress);

  const actions = document.createElement("div");
  actions.className = "actions";
  const buildBtn = document.createElement("button");
  buildBtn.className = "btn-primary";
  buildBtn.textContent = t("build_plan");
  buildBtn.style.visibility = "hidden";
  buildBtn.onclick = () => void startPlan();
  const runBtn = document.createElement("button");
  runBtn.className = "btn-primary";
  runBtn.textContent = t("run_sync");
  runBtn.style.visibility = "hidden";
  runBtn.onclick = () => void startSync();
  const cancelBtn = document.createElement("button");
  cancelBtn.className = "btn-secondary";
  cancelBtn.textContent = t("cancel_scan");
  cancelBtn.onclick = async () => {
    try {
      if (scanId && !planId) {
        cancelBtn.disabled = true;
        await api.scanCancel(scanId);
      } else if (planId && !syncId) {
        cancelBtn.disabled = true;
        await api.planCancel(planId);
      } else if (syncId) {
        cancelBtn.disabled = true;
        await api.syncCancel(syncId);
      }
    } catch (e) {
      statusEl.textContent = errorMessage(e);
    }
  };
  const closeBtn = document.createElement("button");
  closeBtn.className = "btn-primary";
  closeBtn.textContent = t("close");
  closeBtn.style.visibility = "hidden";
  closeBtn.onclick = onClose;
  actions.append(buildBtn, runBtn, cancelBtn, closeBtn);
  modal.appendChild(actions);

  const syncWrap = document.createElement("div");
  syncWrap.className = "scan-sync";
  syncWrap.style.display = "none";
  modal.appendChild(syncWrap);

  const planWrap = document.createElement("div");
  planWrap.className = "scan-plan";
  planWrap.style.display = "none";
  modal.appendChild(planWrap);

  const listWrap = document.createElement("div");
  listWrap.className = "scan-entries";
  listWrap.style.display = "none";
  modal.appendChild(listWrap);

  overlay.appendChild(modal);
  overlay.onclick = (e) => {
    if (e.target === overlay && closeBtn.style.visibility !== "hidden") onClose();
  };

  let scanId: string | null = null;
  let planId: string | null = null;
  let syncId: string | null = null;
  const elA = progress.querySelector<HTMLElement>("[data-a]")!;
  const elB = progress.querySelector<HTMLElement>("[data-b]")!;
  const elBA = progress.querySelector<HTMLElement>("[data-ba]")!;
  const elBB = progress.querySelector<HTMLElement>("[data-bb]")!;
  const elCur = progress.querySelector<HTMLElement>("[data-cur]")!;
  const elEl = progress.querySelector<HTMLElement>("[data-el]")!;

  const unlistenProgress = onScanProgress((ev: ScanProgressEvent) => {
    if (ev.scan_id !== scanId) return;
    if (ev.side === "a") {
      elA.textContent = String(ev.files_scanned);
      elBA.textContent = formatBytes(ev.bytes_scanned);
    } else {
      elB.textContent = String(ev.files_scanned);
      elBB.textContent = formatBytes(ev.bytes_scanned);
    }
    elCur.textContent = shortPath(ev.current_path);
    elEl.textContent = `${Math.floor(ev.elapsed_ms / 1000)}s`;
  });

  const unlistenScanFinished = onScanFinished((ev: ScanFinishedEvent) => {
    if (ev.scan_id !== scanId) return;
    cancelBtn.disabled = true;
    closeBtn.style.visibility = "visible";
    if (ev.status === "completed") {
      statusEl.textContent = t("scan_done");
      statusEl.className = "validation ok";
      buildBtn.style.visibility = "visible";
      void showEntries(ev.scan_id, listWrap);
    } else if (ev.status === "cancelled") {
      statusEl.textContent = t("scan_cancelled");
    } else {
      statusEl.textContent = `${t("scan_failed")}: ${ev.error_message ?? ""}`;
      statusEl.className = "validation error";
    }
  });

  const unlistenPlanProgress = onPlanProgress((ev: PlanProgressEvent) => {
    if (ev.plan_id !== planId) return;
    statusEl.textContent = `${t("building_plan")} (${ev.items_processed})`;
  });

  const unlistenPlanFinished = onPlanFinished((ev: PlanFinishedEvent) => {
    if (ev.plan_id !== planId) return;
    cancelBtn.disabled = true;
    if (ev.status === "ready") {
      statusEl.textContent = t("plan_ready");
      statusEl.className = "validation ok";
      buildBtn.style.visibility = "hidden";
      runBtn.style.visibility = "visible";
      void showPlan(ev);
    } else if (ev.status === "cancelled") {
      statusEl.textContent = t("plan_cancelled");
    } else {
      statusEl.textContent = `${t("plan_failed")}: ${ev.error_message ?? ""}`;
      statusEl.className = "validation error";
    }
  });

  const unlistenSyncProgress = onSyncProgress((ev: SyncProgressEvent) => {
    if (ev.session_id !== syncId) return;
    statusEl.textContent = `${t("running_sync")} (${ev.processed}/${ev.success}/${ev.failed})`;
    syncWrap.style.display = "block";
    syncWrap.innerHTML = `
      <div class="scan-row"><span>${t("processed")}</span><b>${ev.processed}</b></div>
      <div class="scan-row"><span>${t("success")}</span><b>${ev.success}</b></div>
      <div class="scan-row"><span>${t("failed")}</span><b>${ev.failed}</b></div>
      <div class="scan-row"><span>${t("skipped")}</span><b>${ev.skipped}</b></div>
      <div class="scan-row"><span>${t("copied")}</span><b>${formatBytes(ev.bytes_copied)}</b></div>
      <div class="scan-row"><span>${t("current")}</span><b>${shortPath(ev.current_path)}</b></div>
      <div class="scan-row"><span>${t("elapsed")}</span><b>${Math.floor(ev.elapsed_ms / 1000)}s</b></div>
    `;
  });

  const unlistenSyncFinished = onSyncFinished((ev: SyncFinishedEvent) => {
    if (ev.session_id !== syncId) return;
    cancelBtn.disabled = true;
    if (ev.status === "completed" || ev.status === "cancelled") {
      statusEl.textContent = ev.status === "completed" ? t("sync_done") : t("sync_cancelled");
      statusEl.className = "validation ok";
      void showReport(ev.session_id);
    } else {
      statusEl.textContent = `${t("sync_failed")}: ${ev.error_message ?? ""}`;
      statusEl.className = "validation error";
    }
  });

  void (async () => {
    try {
      const res = await api.scanStart(profile.id);
      scanId = res.scan_id;
    } catch (e) {
      statusEl.textContent = errorMessage(e);
      statusEl.className = "validation error";
      closeBtn.style.visibility = "visible";
    }
  })();

  overlay.addEventListener("remove", () => {
    void unlistenProgress.then((f) => f());
    void unlistenScanFinished.then((f) => f());
    void unlistenPlanProgress.then((f) => f());
    void unlistenPlanFinished.then((f) => f());
    void unlistenSyncProgress.then((f) => f());
    void unlistenSyncFinished.then((f) => f());
  });

  async function startPlan() {
    if (!scanId) return;
    buildBtn.disabled = true;
    statusEl.textContent = t("building_plan");
    listWrap.style.display = "none";
    try {
      const res = await api.planBuild(profile.id, scanId);
      planId = res.plan_id;
    } catch (e) {
      statusEl.textContent = errorMessage(e);
      statusEl.className = "validation error";
      buildBtn.disabled = false;
    }
  }

  async function startSync() {
    if (!planId) return;
    // Chặn action engine chưa hỗ trợ (conflict / keep_both / rename).
    try {
      const selected = await api.planItems(planId, {
        only_selected: true,
        limit: 500,
        offset: 0,
      });
      if (selected.some((it) => UNSUPPORTED_ACTIONS.has(it.action))) {
        statusEl.textContent = t("unsupported_actions_block");
        statusEl.className = "validation error";
        return;
      }
    } catch {
      // Backend vẫn có gate tương ứng nếu đọc plan lỗi tạm thời.
    }
    // Cảnh báo ngưỡng nguy hiểm trước khi chạy (07-Safety §10).
    try {
      const risk = await api.planRisk(planId);
      if (risk.warnings.length > 0) {
        const ok = await confirmRisk(risk);
        if (!ok) return;
      }
    } catch {
      // Không chặn nếu đánh giá rủi ro lỗi; tiếp tục theo luồng thường.
    }
    runBtn.disabled = true;
    buildBtn.disabled = true;
    statusEl.textContent = t("starting_sync");
    syncWrap.style.display = "block";
    try {
      const res = await api.syncStart(profile.id, planId);
      syncId = res.session_id;
    } catch (e) {
      statusEl.textContent = errorMessage(e);
      statusEl.className = "validation error";
      runBtn.disabled = false;
    }
  }

  function riskLine(w: RiskWarning): string {
    const label = t(`risk_${w.code}` as Parameters<typeof t>[0]);
    const pct = w.code.endsWith("_ratio");
    const unit = pct ? "%" : "";
    const actual = pct ? `${w.actual}${unit}` : formatBytes0(w.code, w.actual);
    const threshold = pct ? `${w.threshold}${unit}` : formatBytes0(w.code, w.threshold);
    return `${label} — ${t("risk_actual")}: ${actual}, ${t("risk_threshold")}: ${threshold}`;
  }

  function formatBytes0(code: string, n: number): string {
    return code === "overwrite_bytes" ? formatBytes(n) : String(n);
  }

  function confirmRisk(risk: RiskAssessment): Promise<boolean> {
    return new Promise((resolve) => {
      const ov = document.createElement("div");
      ov.className = "overlay";
      const box = document.createElement("div");
      box.className = "modal risk-confirm";
      box.setAttribute("role", "alertdialog");
      const h = document.createElement("h3");
      h.textContent = t("risk_warning_title");
      const intro = document.createElement("p");
      intro.textContent = t("risk_warning_intro");
      const ul = document.createElement("ul");
      ul.className = "risk-list";
      for (const w of risk.warnings) {
        const li = document.createElement("li");
        li.textContent = riskLine(w);
        ul.appendChild(li);
      }
      const row = document.createElement("div");
      row.className = "modal-actions";
      const cancel = document.createElement("button");
      cancel.textContent = t("risk_abort");
      const proceed = document.createElement("button");
      proceed.className = "btn-danger";
      proceed.textContent = t("risk_proceed");
      const close = (v: boolean) => {
        ov.remove();
        resolve(v);
      };
      cancel.onclick = () => close(false);
      proceed.onclick = () => close(true);
      row.append(cancel, proceed);
      box.append(h, intro, ul, row);
      ov.appendChild(box);
      overlay.appendChild(ov);
    });
  }

  async function showReport(sessionId: string) {
    try {
      const [session, actions] = await api.syncReport(sessionId);
      syncWrap.innerHTML = "";
      const head = document.createElement("h3");
      head.textContent = t("sync_report");
      syncWrap.appendChild(head);

      const grid = document.createElement("div");
      grid.className = "summary-grid";
      grid.innerHTML = `
        <div><span>${t("processed")}</span><b>${session.processed_items}</b></div>
        <div><span>${t("success")}</span><b>${session.success_items}</b></div>
        <div><span>${t("failed")}</span><b>${session.failed_items}</b></div>
        <div><span>${t("skipped")}</span><b>${session.skipped_items}</b></div>
        <div><span>${t("copied")}</span><b>${formatBytes(session.processed_bytes)}</b></div>
      `;
      syncWrap.appendChild(grid);

      syncWrap.appendChild(reportActions(session.id, session.failed_items > 0));

      const list = document.createElement("div");
      list.className = "plan-items";
      for (const a of actions) {
        list.appendChild(syncRow(a));
      }
      syncWrap.appendChild(list);
    } catch (e) {
      statusEl.textContent = errorMessage(e);
    }
  }

  function reportActions(sessionId: string, hasFailed: boolean): HTMLElement {
    const row = document.createElement("div");
    row.className = "modal-actions report-actions";

    const exportJson = document.createElement("button");
    exportJson.textContent = t("export_json");
    exportJson.onclick = () => void exportReport(sessionId, "json");

    const exportCsv = document.createElement("button");
    exportCsv.textContent = t("export_csv");
    exportCsv.onclick = () => void exportReport(sessionId, "csv");

    row.append(exportJson, exportCsv);

    if (hasFailed) {
      const retry = document.createElement("button");
      retry.className = "btn-primary";
      retry.textContent = t("retry_failed");
      retry.onclick = async () => {
        retry.disabled = true;
        try {
          const res = await api.syncRetryFailed(sessionId);
          syncId = res.session_id;
          statusEl.textContent = t("retry_started");
          statusEl.className = "validation";
        } catch (e) {
          statusEl.textContent = errorMessage(e);
          statusEl.className = "validation error";
          retry.disabled = false;
        }
      };
      row.appendChild(retry);
    }
    return row;
  }

  async function exportReport(sessionId: string, format: "json" | "csv") {
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const dest = await save({
        defaultPath: `foldersync-report-${sessionId}.${format}`,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (typeof dest !== "string") return;
      await api.syncExportReport(sessionId, dest, format);
      statusEl.textContent = t("export_success");
      statusEl.className = "validation ok";
    } catch (e) {
      statusEl.textContent = errorMessage(e);
      statusEl.className = "validation error";
    }
  }

  function syncRow(a: SyncActionRow): HTMLElement {
    const row = document.createElement("div");
    row.className = "plan-row" + (a.error_code ? " risk" : "");
    const st = document.createElement("span");
    st.className = "tag";
    st.textContent = a.status;
    const name = document.createElement("span");
    name.className = "entry-name";
    name.textContent = a.destination_path ?? a.source_path ?? a.plan_item_id;
    const meta = document.createElement("span");
    meta.className = "entry-meta";
    meta.textContent = a.error_code
      ? `${a.error_code}: ${a.error_message ?? ""}`
      : formatBytes(a.bytes_copied);
    row.append(st, name, meta);
    return row;
  }

  async function showPlan(summary: PlanSummary) {
    planWrap.style.display = "block";
    planWrap.innerHTML = "";
    const head = document.createElement("h3");
    head.textContent = t("summary_label");
    planWrap.appendChild(head);

    const grid = document.createElement("div");
    grid.className = "summary-grid";
    grid.innerHTML = `
      <div><span>${t("sel_items")}</span><b>${summary.selected_items}</b></div>
      <div><span>${t("total_items")}</span><b>${summary.total_items}</b></div>
      <div><span>${t("copy_bytes")}</span><b>${formatBytes(summary.total_copy_bytes)}</b></div>
    `;
    planWrap.appendChild(grid);

    await loadPlanItems(0, null);
  }

  const PAGE = 200;
  async function loadPlanItems(offset: number, risk: string | null) {
    if (!planId) return;
    const items = await api.planItems(planId, {
      risk: risk ?? undefined,
      limit: PAGE,
      offset,
    });
    planWrap.querySelector(".plan-items")?.remove();
    const list = document.createElement("div");
    list.className = "plan-items";
    if (items.length === 0) {
      const empty = document.createElement("div");
      empty.className = "empty";
      empty.textContent = t("loading");
      list.appendChild(empty);
    }
    for (const it of items) {
      list.appendChild(planRow(it));
    }
    const pager = document.createElement("div");
    pager.className = "actions";
    const prev = document.createElement("button");
    prev.className = "btn-secondary";
    prev.textContent = t("prev_page");
    prev.disabled = offset === 0;
    prev.onclick = () => void loadPlanItems(Math.max(0, offset - PAGE), risk);
    const next = document.createElement("button");
    next.className = "btn-secondary";
    next.textContent = t("next_page");
    next.disabled = items.length < PAGE;
    next.onclick = () => void loadPlanItems(offset + PAGE, risk);
    pager.append(prev, next);
    list.appendChild(pager);
    planWrap.appendChild(list);
  }

  function planRow(it: PlanItem): HTMLElement {
    const row = document.createElement("div");
    row.className = "plan-row" + (it.risk_level === "high" ? " risk" : "");
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = it.selected;
    chk.disabled =
      it.action === "skip" ||
      it.action === "conflict" ||
      it.action === "rename_in_a" ||
      it.action === "rename_in_b" ||
      it.action === "error";
    chk.onchange = async () => {
      try {
        await api.planItemSetSelected(it.plan_id, it.id, chk.checked);
      } catch (e) {
        statusEl.textContent = errorMessage(e);
      }
    };
    const path = document.createElement("span");
    path.className = "entry-name";
    path.textContent = it.relative_path;
    const act = document.createElement("span");
    act.className = "tag" + (it.action === "conflict" ? " tag-conflict" : "");
    act.textContent = it.action;
    const reason = document.createElement("span");
    reason.className = "entry-meta";
    reason.textContent = reasonLabel(it.reason);
    row.append(chk, act, path, reason);

    if (it.action === "conflict") {
      const resolve = document.createElement("div");
      resolve.className = "conflict-resolve";
      const label = document.createElement("span");
      label.className = "entry-meta";
      label.textContent = t("conflict_needs_resolve");
      resolve.appendChild(label);
      const mk = (
        key: "prefer_a" | "prefer_b" | "keep_both" | "skip",
        textKey: Parameters<typeof t>[0],
      ) => {
        const btn = document.createElement("button");
        btn.className = "btn-secondary btn-sm";
        btn.textContent = t(textKey);
        btn.onclick = async () => {
          btn.disabled = true;
          try {
            await api.planItemResolve(it.plan_id, it.id, key);
            // Tải lại trang plan hiện tại (offset 0) để phản ánh action mới.
            await loadPlanItems(0, null);
            const summary = await api.planSummary(it.plan_id);
            const grid = planWrap.querySelector(".summary-grid");
            if (grid) {
              grid.innerHTML = `
                <div><span>${t("sel_items")}</span><b>${summary.selected_items}</b></div>
                <div><span>${t("total_items")}</span><b>${summary.total_items}</b></div>
                <div><span>${t("copy_bytes")}</span><b>${formatBytes(summary.total_copy_bytes)}</b></div>
              `;
            }
          } catch (e) {
            statusEl.textContent = errorMessage(e);
            statusEl.className = "validation error";
            btn.disabled = false;
          }
        };
        return btn;
      };
      resolve.append(
        mk("prefer_a", "resolve_prefer_a"),
        mk("prefer_b", "resolve_prefer_b"),
        mk("keep_both", "resolve_keep_both"),
        mk("skip", "resolve_skip"),
      );
      row.appendChild(resolve);
    }
    return row;
  }

  return overlay;
}

async function showEntries(scanId: string, wrap: HTMLElement) {
  wrap.style.display = "block";
  const head = document.createElement("h3");
  head.textContent = t("entry_list");
  wrap.appendChild(head);
  const ul = document.createElement("ul");
  ul.className = "entry-list";
  wrap.appendChild(ul);
  try {
    const entries = await api.scanEntries(scanId, undefined, 1000, 0);
    if (entries.length === 0) {
      const empty = document.createElement("li");
      empty.textContent = t("loading");
      ul.appendChild(empty);
      return;
    }
    for (const e of entries) {
      ul.appendChild(entryRow(e));
    }
  } catch (e) {
    const err = document.createElement("li");
    err.textContent = errorMessage(e);
    ul.appendChild(err);
  }
}

function entryRow(e: ScanEntry): HTMLElement {
  const li = document.createElement("li");
  li.className = "entry-row";
  const side = document.createElement("span");
  side.className = `tag ${e.side}`;
  side.textContent = e.side.toUpperCase();
  const name = document.createElement("span");
  name.className = "entry-name";
  name.textContent = e.relative_path;
  const meta = document.createElement("span");
  meta.className = "entry-meta";
  meta.textContent = e.size_bytes != null ? formatBytes(e.size_bytes) : e.entry_type;
  li.append(side, name, meta);
  return li;
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i += 1;
  }
  return `${v.toFixed(1)} ${units[i]}`;
}

function shortPath(p: string): string {
  if (p.length <= 60) return p;
  return "…" + p.slice(p.length - 59);
}
