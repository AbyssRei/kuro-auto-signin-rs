use clap::Parser;
use kuro_auto_signin_rs::logging::{log_error, log_info, setup_logger};

#[derive(Debug, Parser)]
#[command(name = "kuro-auto-signin-rs", about = "库街区签到任务（Rust 版）")]
struct Args {
    /// 启用 DEBUG 日志级别
    #[arg(long)]
    debug: bool,

    /// 启用 ERROR 日志级别
    #[arg(long)]
    error: bool,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    let level = if args.debug {
        "debug"
    } else if args.error {
        "error"
    } else {
        "info"
    };

    if let Err(e) = setup_logger(level) {
        eprintln!("初始化日志失败: {e}");
        std::process::exit(1);
    }

    log_info("==================================================");
    log_info("库街区自动签到程序启动（Rust 版）");
    log_info("==================================================");

    if let Err(e) = kuro_auto_signin_rs::run_once_with_project_push().await {
        log_error(format!("程序执行出错: {e}"));
        std::process::exit(1);
    }
}
