import type {
  RecoverySessionInfo,
  RollbackFinishedEvent,
  RollbackProgressEvent,
} from "../types";
import { t } from "../i18n/i18n";
import { api, errorMessage, onRollbackFinished, onRollbackProgress } from "../api/ipc";

// Banner cảnh báo các phiên đồng bộ bị gián đoạn (crash) cần người dùng xử lý
// (07-Safety §6). Chỉ hiển thị khi backend báo có phiên `interrupted`.
export async function mountRecoveryBanner(root: HTMLElement): Promise<void> {
  let pending: RecoverySessionInfo[] = [];
  try {
    pending = await api.recoveryPending();
  } catch {
    return; // Không chặn app nếu truy vấn lỗi.
  }
  if (pending.length === 0) return;

  const banner = document.createElement("div");
  banner.className = "recovery-banner";
  banner.setAttribute("role", "alert");

  const title = document.createElement("h3");
  title.textContent = t("recovery_title");
  banner.appendChild(title);

  const desc = document.createElement("p");
  desc.className = "recovery-desc";
  desc.textContent = t("recovery_desc");
  banner.appendChild(desc);

  const list = document.createElement("div");
  list.className = "recovery-list";
  banner.appendChild(list);

  for (const info of pending) {
    list.appendChild(sessionRow(info));
  }

  root.prepend(banner);

  function sessionRow(info: RecoverySessionInfo): HTMLElement {
    const s = info.session;
    const row = document.createElement("div");
    row.className = "recovery-row";

    const label = document.createElement("div");
    label.className = "recovery-label";
    const when = new Date(s.started_at).toLocaleString();
    label.textContent = `${info.profile_name} — ${t("recovery_session_at")} ${when}`;
    row.appendChild(label);

    const actions = document.createElement("div");
    actions.className = "recovery-actions";
    row.appendChild(actions);

    const progress = document.createElement("div");
    progress.className = "recovery-progress";
    progress.style.display = "none";
    row.appendChild(progress);

    const rbBtn = document.createElement("button");
    rbBtn.className = "btn-secondary danger";
    rbBtn.textContent = t("rollback");
    rbBtn.onclick = () => {
      if (!confirm(t("rollback_confirm"))) return;
      void startRollback(info, row, progress, rbBtn, dismissBtn);
    };
    actions.appendChild(rbBtn);

    const dismissBtn = document.createElement("button");
    dismissBtn.className = "btn-secondary";
    dismissBtn.textContent = t("recovery_dismiss");
    dismissBtn.onclick = async () => {
      dismissBtn.disabled = true;
      try {
        await api.recoveryDismiss(s.id);
        removeRow(row);
      } catch (e) {
        dismissBtn.disabled = false;
        progress.style.display = "block";
        progress.className = "recovery-progress error";
        progress.textContent = errorMessage(e);
      }
    };
    actions.appendChild(dismissBtn);

    return row;
  }

  function removeRow(row: HTMLElement) {
    row.remove();
    if (list.children.length === 0) banner.remove();
  }

  async function startRollback(
    info: RecoverySessionInfo,
    row: HTMLElement,
    progress: HTMLElement,
    rbBtn: HTMLButtonElement,
    dismissBtn: HTMLButtonElement,
  ) {
    const s = info.session;
    rbBtn.disabled = true;
    dismissBtn.disabled = true;
    progress.style.display = "block";
    progress.className = "recovery-progress";
    progress.textContent = t("rolling_back");

    const unlistenProgress = onRollbackProgress((ev: RollbackProgressEvent) => {
      if (ev.session_id !== s.id) return;
      progress.textContent = `${t("rolling_back")} — ${t("restored")}: ${ev.restored}, ${t("removed")}: ${ev.removed}, ${t("failed")}: ${ev.failed}`;
    });
    const unlistenFinished = onRollbackFinished((ev: RollbackFinishedEvent) => {
      if (ev.session_id !== s.id) return;
      void unlistenProgress.then((f) => f());
      void unlistenFinished.then((f) => f());
      if (ev.status === "rolled_back") {
        progress.textContent = `${t("rollback_done")} — ${t("restored")}: ${ev.restored}, ${t("removed")}: ${ev.removed}`;
        progress.className = "recovery-progress ok";
        window.setTimeout(() => removeRow(row), 2000);
      } else if (ev.status === "rollback_cancelled") {
        progress.textContent = t("rollback_cancelled");
        rbBtn.disabled = false;
        dismissBtn.disabled = false;
      } else {
        progress.textContent = `${t("rollback_failed")}: ${ev.error_message ?? ""}`;
        progress.className = "recovery-progress error";
        rbBtn.disabled = false;
        dismissBtn.disabled = false;
      }
    });

    try {
      await api.syncRollback(s.id);
    } catch (e) {
      void unlistenProgress.then((f) => f());
      void unlistenFinished.then((f) => f());
      progress.textContent = errorMessage(e);
      progress.className = "recovery-progress error";
      rbBtn.disabled = false;
      dismissBtn.disabled = false;
    }
  }
}
