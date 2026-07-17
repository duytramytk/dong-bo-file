import { t } from "../i18n/i18n";
import { api, errorMessage } from "../api/ipc";
import type { Profile, DriveBinding } from "../types";

// Tự động hóa cho từng hồ sơ: lịch nội bộ + gán ổ USB (09-Windows §12-13).
export function renderAutomation(profile: Profile, onClose: () => void): HTMLElement {
  const overlay = document.createElement("div");
  overlay.className = "overlay";

  const modal = document.createElement("div");
  modal.className = "modal automation-view";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-label", t("automation"));

  const title = document.createElement("h2");
  title.textContent = `${t("automation")} — ${profile.name}`;
  modal.appendChild(title);

  const status = document.createElement("div");
  status.className = "validation";

  // ---- Lịch tự động ----
  const schedHeading = document.createElement("h3");
  schedHeading.textContent = t("schedule");
  modal.appendChild(schedHeading);

  const hint = document.createElement("p");
  hint.className = "profile-path";
  hint.textContent = t("schedule_hint");
  modal.appendChild(hint);

  const enabledWrap = document.createElement("label");
  enabledWrap.className = "form-row checkbox-row";
  const enabledChk = document.createElement("input");
  enabledChk.type = "checkbox";
  enabledWrap.append(enabledChk, document.createTextNode(` ${t("schedule_enabled")}`));
  modal.appendChild(enabledWrap);

  const intervalWrap = document.createElement("label");
  intervalWrap.className = "form-row";
  intervalWrap.append(document.createTextNode(t("interval_minutes")));
  const intervalInput = document.createElement("input");
  intervalInput.type = "number";
  intervalInput.min = "1";
  intervalInput.value = "60";
  intervalWrap.appendChild(intervalInput);
  modal.appendChild(intervalWrap);

  const startupWrap = document.createElement("label");
  startupWrap.className = "form-row checkbox-row";
  const startupChk = document.createElement("input");
  startupChk.type = "checkbox";
  startupWrap.append(startupChk, document.createTextNode(` ${t("schedule_run_on_startup")}`));
  modal.appendChild(startupWrap);

  const nextRun = document.createElement("div");
  nextRun.className = "profile-path";
  modal.appendChild(nextRun);

  const saveSched = document.createElement("button");
  saveSched.className = "btn-primary";
  saveSched.textContent = t("save");
  saveSched.onclick = () => void saveSchedule();
  modal.appendChild(saveSched);

  // ---- Gán ổ USB ----
  const dbHeading = document.createElement("h3");
  dbHeading.textContent = t("drive_binding");
  modal.appendChild(dbHeading);

  const dbHint = document.createElement("p");
  dbHint.className = "profile-path";
  dbHint.textContent = t("drive_binding_hint");
  modal.appendChild(dbHint);

  const bindActions = document.createElement("div");
  bindActions.className = "modal-actions";
  for (const side of ["A", "B"] as const) {
    const btn = document.createElement("button");
    btn.className = "btn-secondary";
    btn.textContent = `${t("bind_current")} (${side})`;
    btn.onclick = () => void bindSide(side);
    bindActions.appendChild(btn);
  }
  modal.appendChild(bindActions);

  const bindingList = document.createElement("ul");
  bindingList.className = "binding-list";
  modal.appendChild(bindingList);

  modal.appendChild(status);

  const closeBtn = document.createElement("button");
  closeBtn.className = "btn-secondary";
  closeBtn.textContent = t("close");
  closeBtn.onclick = onClose;
  modal.appendChild(closeBtn);

  overlay.appendChild(modal);
  overlay.onclick = (e) => {
    if (e.target === overlay) onClose();
  };

  void load();

  async function load() {
    try {
      const sched = await api.scheduleGet(profile.id);
      if (sched) {
        enabledChk.checked = sched.enabled;
        intervalInput.value = String(sched.interval_minutes);
        startupChk.checked = sched.run_on_startup;
      }
      const next = await api.scheduleNextRun(profile.id);
      nextRun.textContent = next
        ? `${t("next_run")}: ${new Date(next).toLocaleString()}`
        : "";
      await loadBindings();
    } catch (e) {
      showStatus(errorMessage(e), true);
    }
  }

  async function loadBindings() {
    const bindings = await api.driveBindingList(profile.id);
    bindingList.innerHTML = "";
    if (bindings.length === 0) {
      const empty = document.createElement("li");
      empty.className = "empty";
      empty.textContent = t("no_binding");
      bindingList.appendChild(empty);
      return;
    }
    for (const b of bindings) {
      bindingList.appendChild(bindingRow(b));
    }
  }

  function bindingRow(b: DriveBinding): HTMLElement {
    const li = document.createElement("li");
    li.className = "binding-item";
    const info = document.createElement("div");
    const parts = [
      `${b.side}`,
      b.volume_label ? `${t("volume_label")}: ${b.volume_label}` : null,
      b.volume_serial ? `${t("volume_serial")}: ${b.volume_serial}` : null,
      b.filesystem ? `${t("filesystem")}: ${b.filesystem}` : null,
      b.last_drive_letter ? `${t("drive_letter")}: ${b.last_drive_letter}` : null,
    ].filter(Boolean);
    info.textContent = parts.join("  •  ");
    const del = document.createElement("button");
    del.className = "btn-icon danger";
    del.textContent = "🗑";
    del.title = t("unbind");
    del.onclick = async () => {
      try {
        await api.driveBindingDelete(b.id);
        await loadBindings();
      } catch (e) {
        showStatus(errorMessage(e), true);
      }
    };
    li.append(info, del);
    return li;
  }

  async function bindSide(side: "A" | "B") {
    const path = side === "A" ? profile.folder_a : profile.folder_b;
    try {
      const vol = await api.volumeQuery(path);
      if (!vol) {
        showStatus(t("invalid"), true);
        return;
      }
      await api.driveBindingUpsert({
        profile_id: profile.id,
        side,
        volume_serial: vol.serial,
        volume_label: vol.label,
        filesystem: vol.filesystem,
        expected_root: vol.root,
        last_drive_letter: vol.drive_letter,
        auto_prompt: true,
      });
      showStatus(t("saved"), false);
      await loadBindings();
    } catch (e) {
      showStatus(errorMessage(e), true);
    }
  }

  async function saveSchedule() {
    try {
      await api.scheduleSet({
        profile_id: profile.id,
        enabled: enabledChk.checked,
        interval_minutes: Math.max(1, Number(intervalInput.value) || 1),
        run_on_startup: startupChk.checked,
      });
      const next = await api.scheduleNextRun(profile.id);
      nextRun.textContent = next
        ? `${t("next_run")}: ${new Date(next).toLocaleString()}`
        : "";
      showStatus(t("saved"), false);
    } catch (e) {
      showStatus(errorMessage(e), true);
    }
  }

  function showStatus(msg: string, isError: boolean) {
    status.textContent = msg;
    status.className = isError ? "validation error" : "validation";
  }

  return overlay;
}
