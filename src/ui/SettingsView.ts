import { t, setLang } from "../i18n/i18n";
import { api, errorMessage } from "../api/ipc";

// Cài đặt chung ứng dụng: ngôn ngữ, chạy khi khởi động, thu nhỏ xuống tray
// (09-Windows §12). Persist qua bảng settings + registry autostart.
export function renderSettings(onClose: () => void, onChanged: () => void): HTMLElement {
  const overlay = document.createElement("div");
  overlay.className = "overlay";

  const modal = document.createElement("div");
  modal.className = "modal settings-view";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-label", t("settings"));

  const title = document.createElement("h2");
  title.textContent = t("settings");
  modal.appendChild(title);

  const status = document.createElement("div");
  status.className = "validation";

  // Ngôn ngữ
  const langWrap = document.createElement("label");
  langWrap.className = "form-row";
  langWrap.append(document.createTextNode(t("language")));
  const langSel = document.createElement("select");
  for (const [val, key] of [
    ["vi", "lang_vi"],
    ["en", "lang_en"],
  ] as const) {
    const opt = document.createElement("option");
    opt.value = val;
    opt.textContent = t(key);
    langSel.appendChild(opt);
  }
  langSel.onchange = async () => {
    const val = langSel.value as "vi" | "en";
    try {
      await api.settingsSet("language", val);
      setLang(val);
      onChanged();
      onClose();
    } catch (e) {
      showStatus(errorMessage(e), true);
    }
  };
  langWrap.appendChild(langSel);
  modal.appendChild(langWrap);

  // Chạy khi khởi động Windows (registry HKCU Run)
  const autoWrap = document.createElement("label");
  autoWrap.className = "form-row checkbox-row";
  const autoChk = document.createElement("input");
  autoChk.type = "checkbox";
  autoChk.onchange = async () => {
    try {
      await api.autostartSet(autoChk.checked);
      showStatus(t("saved"), false);
    } catch (e) {
      autoChk.checked = !autoChk.checked;
      showStatus(errorMessage(e), true);
    }
  };
  autoWrap.append(autoChk, document.createTextNode(` ${t("run_on_startup")}`));
  modal.appendChild(autoWrap);

  // Thu nhỏ xuống tray khi đóng
  const trayWrap = document.createElement("label");
  trayWrap.className = "form-row checkbox-row";
  const trayChk = document.createElement("input");
  trayChk.type = "checkbox";
  trayChk.onchange = async () => {
    try {
      await api.settingsSet("minimize_to_tray", String(trayChk.checked));
      showStatus(t("saved"), false);
    } catch (e) {
      trayChk.checked = !trayChk.checked;
      showStatus(errorMessage(e), true);
    }
  };
  trayWrap.append(trayChk, document.createTextNode(` ${t("minimize_to_tray")}`));
  modal.appendChild(trayWrap);

  modal.appendChild(status);

  const closeBtn = document.createElement("button");
  closeBtn.className = "btn-primary";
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
      const [settings, autostart] = await Promise.all([
        api.settingsGetAll(),
        api.autostartGet(),
      ]);
      langSel.value = settings.language === "en" ? "en" : "vi";
      trayChk.checked = settings.minimize_to_tray === "true";
      autoChk.checked = autostart;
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
