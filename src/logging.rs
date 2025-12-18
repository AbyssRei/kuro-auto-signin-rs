use chrono::Local;
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

/// 获取日志文件路径：优先使用 QL_LOG_PATH（存在则用它作为目录/文件父目录），否则使用当前目录下 log/
pub fn get_log_path() -> PathBuf {
    let log_dir = match env::var("QL_LOG_PATH").ok() {
        Some(p) => {
            let pb = PathBuf::from(p);
            if pb.exists() {
                if pb.is_dir() {
                    pb
                } else {
                    pb.parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(default_log_dir)
                }
            } else {
                default_log_dir()
            }
        }
        None => default_log_dir(),
    };

    let _ = fs::create_dir_all(&log_dir);

    let filename = format!("{}.log", Local::now().format("%Y-%m-%d"));
    log_dir.join(filename)
}

fn default_log_dir() -> PathBuf {
    env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("log")
}

/// 初始化日志：控制台 + 文件（非阻塞写文件）
///
/// - default_level 例如："info" / "debug"
/// - 可用环境变量 RUST_LOG 覆盖（例如：RUST_LOG=debug 或 RUST_LOG=mycrate=debug）
pub fn setup_logger(default_level: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 已初始化则直接返回（避免重复输出/重复写入）
    if LOG_GUARD.get().is_some() {
        return Ok(());
    }

    let log_path = get_log_path();

    let file_dir = log_path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = log_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app.log");

    let file_appender = tracing_appender::rolling::never(file_dir, file_name);
    let (file_writer, guard) = tracing_appender::non_blocking(file_appender);

    // 只允许设置一次全局 subscriber；并把 guard 放进 OnceLock，保证进程生命周期内不被 drop
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let console_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_ansi(true)
        .with_timer(tracing_subscriber::fmt::time::ChronoLocal::new(
            "%Y-%m-%d %H:%M:%S".to_string(),
        ));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_ansi(false)
        .with_writer(file_writer)
        .with_timer(tracing_subscriber::fmt::time::ChronoLocal::new(
            "%Y-%m-%d %H:%M:%S".to_string(),
        ));

    tracing_subscriber::registry()
        .with(filter)
        .with(console_layer)
        .with(file_layer)
        .try_init()?; // 若重复初始化会返回错误

    // 保存 guard，确保日志后台线程存在、日志不会丢
    let _ = LOG_GUARD.set(guard);

    println!("日志记录器已设置，日志文件: {}", log_path.display());
    Ok(())
}

pub fn log_info(message: impl AsRef<str>) {
    tracing::info!("{}", message.as_ref());
}

pub fn log_debug(message: impl AsRef<str>) {
    tracing::debug!("{}", message.as_ref());
}

pub fn log_error(message: impl AsRef<str>) {
    tracing::error!("{}", message.as_ref());
}
