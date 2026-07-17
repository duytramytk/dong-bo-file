import type {
  Profile,
  RollbackFinishedEvent,
  RollbackProgressEvent,
  SyncActionRow,
  SyncSessionRow,
} from "../types";
import { t, sessionStatusLabel } from "../i18n/i18n";
import { api, errorMessage, onRollbackFinished, onRollbackProgress } from "../api/ipc";

// Giao diện lịch sử đồng bộ và khôi phục (rollback) một phiên (07-Safety §5).
export function renderHistory(profile: Profile, onClose: () => void): HTMLElement {
  const overlay = document.createElement("div");
  overlay.className = "overlay";

  const modal = document.createElement("div");
  modal.className = "modal history-view";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-label", `${t("history")}: ${profile.name}`);

  const title = document.createElement("h2");
  title.textContent = `${t("history")}: ${profile.name}`;
  modal.appendChild(title);

  const closeBtn = document.createElement("button");
  closeBtn.className = "btn-primary";
  closeBtn.textContent = t("close");
  closeBtn.onclick = onClose;
  modal.appendChild(closeBtn);

  const listWrap = document.createElement("div");
  listWrap.className = "history-list";
  modal.appendChild(listWrap);

  overlay.appendChild(modal);
  overlay.onclick = (e) => {
    if (e.target === overlay) onClose();
  };

  void load(listWrap, profile.id);

  async function load(wrap: HTMLElement, profileId: string) {
    wrap.innerHTML = "";
    const statusEl = document.createElement("div");
    statusEl.className = "validation";
    statusEl.textContent = t("loading");
    wrap.appendChild(statusEl);
    try {
      const sessions = await api.syncSessions(profileId);
      wrap.innerHTML = "";
      if (sessions.length === 0) {
        const empty = document.createElement("p");
        empty.className = "empty";
        empty.textContent = t("no_history");
        wrap.appendChild(empty);
        return;
      }
      for (const s of sessions) {
        wrap.appendChild(sessionRow(s));
      }
    } catch (e) {
      wrap.innerHTML = "";
      statusEl.textContent = errorMessage(e);
      statusEl.className = "validation error";
      wrap.appendChild(statusEl);
    }
  }

  function sessionRow(s: SyncSessionRow): HTMLElement {
    const row = document.createElement("div");
    row.className = "history-row";

    const time = new Date(s.started_at).toLocaleString();
    const when = document.createElement("div");
    when.className = "history-when";
    when.textContent = time;
    const meta = document.createElement("div");
    meta.className = "history-meta";
    meta.innerHTML = `
      <span class="tag">${sessionStatusLabel(s.status)}</span>
      <span>${t("processed")}: ${s.processed_items}</span>
      <span>${t("success")}: ${s.success_items}</span>
      <span>${t("failed")}: ${s.failed_items}</span>
      <span>${t("copied")}: ${formatBytes(s.processed_bytes)}</span>
    `;
    row.append(when, meta);

    const actions = document.createElement("div");
    actions.className = "history-actions";
    row.appendChild(actions);

    const rbWrap = document.createElement("div");
    rbWrap.className = "history-progress";
    rbWrap.style.display = "none";
    row.appendChild(rbWrap);

    const detailWrap = document.createElement("div");
    detailWrap.className = "history-detail";
    detailWrap.style.display = "none";
    row.appendChild(detailWrap);

    // Nút xem chi tiết action (expand inline).
    const detailBtn = document.createElement("button");
    detailBtn.className = "btn-secondary";
    detailBtn.textContent = t("details");
    let loaded = false;
    detailBtn.onclick = async () => {
      const open = detailWrap.style.display !== "none";
      if (open) {
        detailWrap.style.display = "none";
        detailBtn.textContent = t("details");
        return;
      }
      detailWrap.style.display = "block";
      detailBtn.textContent = t("hide_details");
      if (!loaded) {
        detailWrap.textContent = t("loading");
        try {
          const [, rows] = await api.syncReport(s.id);
          renderActions(detailWrap, rows);
          loaded = true;
        } catch (e) {
          detailWrap.textContent = errorMessage(e);
          detailWrap.className = "history-detail error";
        }
      }
    };
    actions.appendChild(detailBtn);

    const exportBtn = document.createElement("button");
    exportBtn.className = "btn-secondary";
    exportBtn.textContent = t("export_report");
    exportBtn.onclick = () => void exportSession(s.id);
    actions.appendChild(exportBtn);

    if (s.failed_items > 0) {
      const retryBtn = document.createElement("button");
      retryBtn.className = "btn-secondary";
      retryBtn.textContent = t("retry_failed");
      retryBtn.onclick = async () => {
        retryBtn.disabled = true;
        try {
          await api.syncRetryFailed(s.id);
          void load(listWrap, profile.id);
        } catch (e) {
          detailWrap.style.display = "block";
          detailWrap.textContent = errorMessage(e);
          detailWrap.className = "history-detail error";
          retryBtn.disabled = false;
        }
      };
      actions.appendChild(retryBtn);
    }

    const canRollback =
      s.status === "completed" ||
      s.status === "cancelled" ||
      s.status === "interrupted";
    const rbBtn = document.createElement("button");
    rbBtn.className = "btn-secondary danger";
    rbBtn.textContent = t("rollback");
    rbBtn.disabled = !canRollback;
    rbBtn.onclick = () => {
      if (!confirm(t("rollback_confirm"))) return;
      void startRollback(s, rbWrap, rbBtn, actions);
    };
    actions.appendChild(rbBtn);

    return row;
  }

  function renderActions(wrap: HTMLElement, rows: SyncActionRow[]) {
    wrap.innerHTML = "";
    wrap.className = "history-detail";
    if (rows.length === 0) {
      wrap.textContent = t("no_actions");
      return;
    }
    for (const a of rows) {
      const item = document.createElement("div");
      item.className = "action-row";
      const path = a.destination_path ?? a.source_path ?? a.plan_item_id;
      const parts = [
        `<span class="tag">${a.status}</span>`,
        `<span class="action-path" title="${escapeHtml(path)}">${escapeHtml(path)}</span>`,
      ];
      if (a.bytes_copied > 0) parts.push(`<span>${formatBytes(a.bytes_copied)}</span>`);
      if (a.error_message) {
        parts.push(`<span class="action-error">${escapeHtml(a.error_message)}</span>`);
      }
      item.innerHTML = parts.join("");
      wrap.appendChild(item);
    }
  }

  async function startRollback(
    s: SyncSessionRow,
    wrap: HTMLElement,
    rbBtn: HTMLButtonElement,
    actions: HTMLElement,
  ) {
    rbBtn.disabled = true;
    wrap.style.display = "block";
    wrap.className = "history-progress";
    wrap.textContent = t("rolling_back");

    // Nút hủy rollback (dùng chung sync_tokens ở backend).
    const cancelBtn = document.createElement("button");
    cancelBtn.className = "btn-secondary";
    cancelBtn.textContent = t("cancel");
    cancelBtn.onclick = () => {
      cancelBtn.disabled = true;
      void api.syncCancel(s.id).catch(() => undefined);
    };
    actions.appendChild(cancelBtn);

    const unlistenProgress = onRollbackProgress((ev: RollbackProgressEvent) => {
      if (ev.session_id !== s.id) return;
      wrap.textContent = `${t("rolling_back")} — ${t("restored")}: ${ev.restored}, ${t("removed")}: ${ev.removed}, ${t("failed")}: ${ev.failed}`;
    });
    const unlistenFinished = onRollbackFinished((ev: RollbackFinishedEvent) => {
      if (ev.session_id !== s.id) return;
      void unlistenProgress.then((f) => f());
      void unlistenFinished.then((f) => f());
      cancelBtn.remove();
      if (ev.status === "rolled_back") {
        wrap.textContent = `${t("rollback_done")} — ${t("restored")}: ${ev.restored}, ${t("removed")}: ${ev.removed}`;
        wrap.className = "history-progress ok";
      } else if (ev.status === "rollback_cancelled") {
        wrap.textContent = t("rollback_cancelled");
      } else {
        wrap.textContent = `${t("rollback_failed")}: ${ev.error_message ?? ""}`;
        wrap.className = "history-progress error";
      }
      void load(listWrap, profile.id);
    });

    try {
      await api.syncRollback(s.id);
    } catch (e) {
      void unlistenProgress.then((f) => f());
      void unlistenFinished.then((f) => f());
      cancelBtn.remove();
      wrap.textContent = errorMessage(e);
      wrap.className = "history-progress error";
      rbBtn.disabled = false;
    }
  }

  async function exportSession(sessionId: string) {
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const dest = await save({
        defaultPath: `foldersync-report-${sessionId}.json`,
        filters: [
          { name: "JSON", extensions: ["json"] },
          { name: "CSV", extensions: ["csv"] },
        ],
      });
      if (typeof dest !== "string") return;
      const format = dest.toLowerCase().endsWith(".csv") ? "csv" : "json";
      await api.syncExportReport(sessionId, dest, format);
    } catch {
      // Bỏ qua lỗi/hủy hộp thoại; không chặn UI lịch sử.
    }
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

  function escapeHtml(s: string): string {
    return s
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  return overlay;
}
