use std::sync::OnceLock;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{fmt, EnvFilter};

/// Giữ worker guard sống suốt vòng đời tiến trình để log file không bị mất.
static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

/// Tiền tố tên file log (13-Observability §9).
pub const LOG_PREFIX: &str = "foldersync";
pub const LOG_SUFFIX: &str = "log";
/// Số ngày log giữ lại (rotate theo ngày).
const MAX_LOG_FILES: usize = 7;

/// Khởi tạo logging có cấu trúc (13-Observability).
/// Ghi song song ra console và file xoay vòng theo ngày trong `log_dir()`.
/// Không ghi nội dung file người dùng; chỉ metadata. Dùng biến FOLDERSYNC_LOG.
pub fn init_logging() {
    let filter =
        EnvFilter::try_from_env("FOLDERSYNC_LOG").unwrap_or_else(|_| EnvFilter::new("info"));

    let dir = crate::app_state::log_dir();
    let _ = std::fs::create_dir_all(&dir);

    // Layer ghi file, xoay theo ngày, giữ tối đa MAX_LOG_FILES file.
    let file_layer = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_PREFIX)
        .filename_suffix(LOG_SUFFIX)
        .max_log_files(MAX_LOG_FILES)
        .build(&dir)
        .ok()
        .map(|appender| {
            let (non_blocking, guard) = tracing_appender::non_blocking(appender);
            let _ = LOG_GUARD.set(guard);
            fmt::layer()
                .with_ansi(false)
                .with_target(false)
                .with_writer(non_blocking)
        });

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_target(false))
        .with(file_layer)
        .try_init();
}
