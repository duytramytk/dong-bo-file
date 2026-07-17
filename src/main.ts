import "./style.css";
import { setLang } from "./i18n/i18n";
import { renderApp } from "./ui/ProfileList";
import { mountRecoveryBanner } from "./ui/RecoveryBanner";
import { api } from "./api/ipc";

// Điểm khởi động frontend (Vanilla TS). Mặc định tiếng Việt.
setLang("vi");

const root = document.querySelector<HTMLDivElement>("#app");
if (root) {
  // Áp dụng ngôn ngữ đã lưu (nếu có) trước khi vẽ giao diện.
  void api
    .settingsGet("language")
    .then((lang) => {
      if (lang === "en" || lang === "vi") setLang(lang);
    })
    .catch(() => undefined)
    .finally(() => {
      renderApp(root);
      // Kiểm tra phiên bị gián đoạn sau crash và hiển thị banner khôi phục.
      void mountRecoveryBanner(root);
    });
}
