# FolderSync Desktop

Ứng dụng Windows đồng bộ hai thư mục một cách **an toàn**: xem trước kế hoạch, copy qua file tạm, ghi log và hỗ trợ khôi phục khi gián đoạn.

**Phiên bản:** 0.1.0  
**Nền tảng:** Windows 10 / 11  
**Stack:** Tauri 2 · Rust · TypeScript · SQLite

## Tính năng chính (MVP ổn định)

- Hồ sơ đồng bộ (thư mục A / B, exclude, chính sách xác minh)
- Quét metadata + tạo kế hoạch trước khi chạy
- Đồng bộ một chiều **A → B** (chỉ file mới / mới hơn) và **chỉ copy file thiếu**
- Copy qua temp → rename; backup trước khi ghi đè
- Hủy an toàn, lịch sử phiên, export báo cáo, diagnostics
- Recovery khi startup sau crash

Các chế độ **Mirror** và **Hai chiều** có trong code nhưng còn **thử nghiệm** — xem [KNOWN_LIMITATIONS.md](./KNOWN_LIMITATIONS.md).

## Yêu cầu phát triển

- Windows 10/11
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) stable (1.77+)
- [Tauri CLI](https://v2.tauri.app/start/prerequisites/) v2 (khuyến nghị)

## Chạy dev

```powershell
npm install
npm run dev
```

Trong terminal khác (hoặc dùng Tauri CLI):

```powershell
# Cài CLI nếu chưa có: cargo install tauri-cli --version "^2"
cargo tauri dev
```

Frontend Vite: `http://localhost:5173` (cấu hình trong `src-tauri/tauri.conf.json`).

## Build

```powershell
npm run build
cargo tauri build
```

Installer Windows (MSI / NSIS) được cấu hình trong `src-tauri/tauri.conf.json`.

## Kiểm thử

```powershell
# Backend
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings

# Frontend typecheck + bundle
cd ..
npm run build
```

CI: `.github/workflows/ci.yml`.

## Tài liệu thiết kế

Bộ đặc tả đầy đủ nằm ở root (tiếng Việt):

| File | Nội dung |
|---|---|
| [00-README.md](./00-README.md) | Tổng quan & nguyên tắc |
| [01-Product-Requirements.md](./01-Product-Requirements.md) | Yêu cầu sản phẩm |
| [03-Technical-Architecture.md](./03-Technical-Architecture.md) | Kiến trúc |
| [10-Development-Roadmap.md](./10-Development-Roadmap.md) | Lộ trình |
| [15-Definition-of-Done.md](./15-Definition-of-Done.md) | DoD & release |

## Giới hạn đã biết

Xem [KNOWN_LIMITATIONS.md](./KNOWN_LIMITATIONS.md).

## Giấy phép

Chưa công bố license công khai — mã nguồn nội bộ / dự án private cho đến khi có thông báo khác.
