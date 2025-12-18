use std::env;
use std::str::FromStr;

use chrono::{DateTime, Local};
use cron::Schedule;
use rand::Rng;
use tokio::time::{Duration, sleep};

use kuro_auto_signin_rs::logging::{log_error, log_info, setup_logger};

const TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

#[tokio::main]
async fn main() {
    if let Err(e) = setup_logger("info") {
        eprintln!("初始化日志失败: {e}");
        std::process::exit(1);
    }

    log_info("DOCKER定时模式已启用（Rust 版）");

    let cron_expr = match env::var("CRON_SIGNIN") {
        Ok(v) if !v.trim().is_empty() => v,
        _ => {
            log_error("未设置环境变量 CRON_SIGNIN");
            std::process::exit(1);
        }
    };

    let schedule = match Schedule::from_str(&cron_expr) {
        Ok(s) => s,
        Err(e) => {
            log_error(format!("CRON_SIGNIN 表达式解析失败: {e}"));
            std::process::exit(1);
        }
    };

    // 立即执行一次
    run_once().await;
    log_next_run(&schedule);

    loop {
        let delay = next_delay_with_jitter(&schedule);
        sleep(delay).await;

        run_once().await;
        log_next_run(&schedule);
    }
}

async fn run_once() {
    log_info("开始签到");
    if let Err(e) = kuro_auto_signin_rs::run_once_with_project_push().await {
        log_error(format!("签到执行失败: {e}"));
    }
}

fn log_next_run(schedule: &Schedule) {
    let now = Local::now();
    let next = schedule.upcoming(Local).next();
    let now_s = now.format(TIME_FORMAT).to_string();
    if let Some(n) = next {
        let next_s = n.format(TIME_FORMAT).to_string();
        log_info(format!("当前时间: {now_s}"));
        log_info(format!("下次运行时间: {next_s}"));
    } else {
        log_info(format!("当前时间: {now_s}"));
        log_error("无法计算下次运行时间（cron 可能无未来触发点）");
    }
}

fn next_delay_with_jitter(schedule: &Schedule) -> Duration {
    let now: DateTime<Local> = Local::now();
    let next = schedule
        .upcoming(Local)
        .next()
        .unwrap_or_else(|| now + chrono::Duration::hours(24));

    // 增加随机秒数扰动。
    let jitter_secs: i64 = rand::rng().random_range(0..60);
    let next = next + chrono::Duration::seconds(jitter_secs);

    let delta = next.signed_duration_since(now);
    let secs = delta.num_seconds().max(0) as u64;
    Duration::from_secs(secs)
}
