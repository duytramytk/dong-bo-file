import { t } from "../i18n/i18n";
import { profileStore } from "../state/profileStore";
import { errorMessage, onScheduleDue } from "../api/ipc";
import { renderWizard } from "./ProfileWizard";
import { renderScanView } from "./ScanView";
import { renderHistory } from "./HistoryView";
import { renderDiagnostics } from "./DiagnosticsView";
import { renderSettings } from "./SettingsView";
import { renderAutomation } from "./AutomationView";
import type { Profile } from "../types";

// Giao diện danh sách hồ sơ (02-User-Flows §1, 08-UI-UX*).
export function renderApp(root: HTMLElement) {
  function draw() {
    root.innerHTML = "";
    const header = document.createElement("header");
    header.className = "app-header";
    const h1 = document.createElement("h1");
    h1.textContent = t("app_title");
    const headerActions = document.createElement("div");
    headerActions.className = "header-actions";
    const diagBtn = document.createElement("button");
    diagBtn.className = "btn-secondary";
    diagBtn.textContent = t("diagnostics");
    diagBtn.onclick = () => {
      const view = renderDiagnostics(() => view.remove());
      document.body.appendChild(view);
    };
    const settingsBtn = document.createElement("button");
    settingsBtn.className = "btn-secondary";
    settingsBtn.textContent = t("settings");
    settingsBtn.onclick = () => {
      const view = renderSettings(
        () => view.remove(),
        () => draw(),
      );
      document.body.appendChild(view);
    };
    const newBtn = document.createElement("button");
    newBtn.className = "btn-primary";
    newBtn.textContent = t("new_profile");
    newBtn.onclick = openWizard;
    headerActions.append(diagBtn, settingsBtn, newBtn);
    header.append(h1, headerActions);
    root.appendChild(header);

    const section = document.createElement("section");
    section.className = "profile-list";
    const heading = document.createElement("h2");
    heading.textContent = t("profiles");
    section.appendChild(heading);

    const profiles = profileStore.all;
    if (profiles.length === 0) {
      const empty = document.createElement("p");
      empty.className = "empty";
      empty.textContent = t("no_profiles");
      section.appendChild(empty);
    } else {
      const list = document.createElement("ul");
      for (const p of profiles) {
        list.appendChild(profileRow(p));
      }
      section.appendChild(list);
    }
    root.appendChild(section);
  }

  function profileRow(p: Profile): HTMLElement {
    const li = document.createElement("li");
    li.className = "profile-card";

    const info = document.createElement("div");
    info.className = "profile-info";
    const name = document.createElement("div");
    name.className = "profile-name";
    name.textContent = p.name;
    const path = document.createElement("div");
    path.className = "profile-path";
    path.textContent = `${p.folder_a}  →  ${p.folder_b}`;
    info.append(name, path);

    const actions = document.createElement("div");
    actions.className = "profile-actions";
    const scan = document.createElement("button");
    scan.className = "btn-secondary";
    scan.textContent = t("scan_preview");
    scan.onclick = () => {
      const view = renderScanView(p, () => view.remove());
      document.body.appendChild(view);
    };
    const del = document.createElement("button");
    del.className = "btn-icon danger";
    del.textContent = "🗑";
    del.title = t("delete");
    del.onclick = async () => {
      if (confirm(`${t("delete")} "${p.name}"?`)) {
        try { await profileStore.remove(p.id); } catch (e) { alert(errorMessage(e)); }
      }
    };
    const hist = document.createElement("button");
    hist.className = "btn-secondary";
    hist.textContent = t("history");
    hist.onclick = () => {
      const view = renderHistory(p, () => view.remove());
      document.body.appendChild(view);
    };
    const auto = document.createElement("button");
    auto.className = "btn-secondary";
    auto.textContent = t("automation");
    auto.onclick = () => {
      const view = renderAutomation(p, () => view.remove());
      document.body.appendChild(view);
    };
    actions.append(scan, hist, auto, del);

    li.append(info, actions);
    return li;
  }

  function openWizard() {
    const overlay = renderWizard(() => {
      overlay.remove();
      void profileStore.load();
      draw();
    });
    document.body.appendChild(overlay);
  }

  // Khi scheduler báo hồ sơ đến hạn, mở màn hình quét để người dùng xem trước
  // (không tự động xóa — 09-Windows §13). Chỉ mở một view cho mỗi hồ sơ.
  const openedForDue = new Set<string>();
  void onScheduleDue((profileIds) => {
    for (const id of profileIds) {
      if (openedForDue.has(id)) continue;
      const p = profileStore.all.find((x) => x.id === id);
      if (!p) continue;
      openedForDue.add(id);
      const view = renderScanView(p, () => {
        view.remove();
        openedForDue.delete(id);
      });
      document.body.appendChild(view);
    }
  });

  profileStore.subscribe(draw);
  void profileStore.load().then(draw);
}
