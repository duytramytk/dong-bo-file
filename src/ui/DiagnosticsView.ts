import { t } from "../i18n/i18n";
import { api, errorMessage } from "../api/ipc";

// Log viewer và diagnostic bundle (13-Observability §8-9, GĐ6).
export function renderDiagnostics(onClose: () => void): HTMLElement {
  const overlay = document.createElement("div");
  overlay.className = "overlay";

  const modal = document.createElement("div");
  modal.className = "modal diagnostics-view";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-label", t("diagnostics"));

  const title = document.createElement("h2");
  title.textContent = t("diagnostics");
  modal.appendChild(title);

  const closeBtn = document.createElement("button");
  closeBtn.className = "btn-primary";
  closeBtn.textContent = t("close");
  closeBtn.onclick = onClose;
  modal.appendChild(closeBtn);

  const bar = document.createElement("div");
  bar.className = "modal-actions";

  const refreshBtn = document.createElement("button");
  refreshBtn.className = "btn-secondary";
  refreshBtn.textContent = t("logs_refresh");
  refreshBtn.onclick = () => void loadLogs();

  const openBtn = document.createElement("button");
  openBtn.className = "btn-secondary";
  openBtn.textContent = t("logs_open_folder");
  openBtn.onclick = async () => {
    try {
      await api.logsOpenFolder();
    } catch (e) {
      status.textContent = errorMessage(e);
    }
  };

  const exportBtn = document.createElement("button");
  exportBtn.className = "btn-secondary";
  exportBtn.textContent = t("diagnostic_export");
  exportBtn.onclick = () => void exportBundle();

  const clearBtn = document.createElement("button");
  clearBtn.className = "btn-secondary btn-danger";
  clearBtn.textContent = t("logs_clear");
  clearBtn.onclick = () => void clearLogs();

  bar.append(refreshBtn, openBtn, exportBtn, clearBtn);
  modal.appendChild(bar);

  const redactWrap = document.createElement("label");
  redactWrap.className = "diag-redact";
  const redactChk = document.createElement("input");
  redactChk.type = "checkbox";
  redactChk.checked = true;
  redactWrap.append(redactChk, document.createTextNode(` ${t("diag_redact")}`));
  modal.appendChild(redactWrap);

  const status = document.createElement("div");
  status.className = "validation";
  modal.appendChild(status);

  const pathHint = document.createElement("div");
  pathHint.className = "profile-path";
  modal.appendChild(pathHint);

  const pre = document.createElement("pre");
  pre.className = "log-viewer";
  pre.setAttribute("aria-label", t("logs_title"));
  modal.appendChild(pre);

  overlay.appendChild(modal);
  overlay.onclick = (e) => {
    if (e.target === overlay) onClose();
  };

  void loadLogs();

  async function loadLogs() {
    status.textContent = t("loading");
    try {
      const tail = await api.logsTail(800);
      pathHint.textContent = tail.log_dir;
      pre.textContent = tail.lines.length ? tail.lines.join("\n") : t("logs_empty");
      pre.scrollTop = pre.scrollHeight;
      status.textContent = "";
    } catch (e) {
      status.textContent = errorMessage(e);
      status.className = "validation error";
    }
  }

  async function clearLogs() {
    if (!confirm(t("logs_clear_confirm"))) return;
    try {
      const n = await api.logsClear();
      status.className = "validation";
      status.textContent = `${t("logs_cleared")}: ${n}`;
      void loadLogs();
    } catch (e) {
      status.textContent = errorMessage(e);
      status.className = "validation error";
    }
  }

  async function exportBundle() {
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const dest = await save({
        defaultPath: `foldersync-diagnostics-${Date.now()}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (typeof dest !== "string") return;
      status.className = "validation";
      status.textContent = t("loading");
      await api.diagnosticExport(dest, redactChk.checked);
      status.textContent = `${t("diag_exported")}: ${dest}`;
    } catch (e) {
      status.textContent = errorMessage(e);
      status.className = "validation error";
    }
  }

  return overlay;
}
