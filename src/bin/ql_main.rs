use std::env;
use std::process::Command;

use kuro_auto_signin_rs::config_manager::{
    get_config_dir_default, get_push_config_path, load_push_config,
};
use kuro_auto_signin_rs::logging::{log_error, log_info, setup_logger};
use kuro_auto_signin_rs::sign_in_manager::SignInManager;

fn setup_ql_logger() -> Result<(), Box<dyn std::error::Error>> {
    let level = env::var("KuroBBS_log_level").unwrap_or_else(|_| "INFO".to_string());
    let level = match level.as_str() {
        "DEBUG" => "debug",
        "ERROR" => "error",
        _ => "info",
    };
    setup_logger(level)
}

fn ql_notify_send(title: &str, message: &str) -> Result<(), String> {
    // 等价于 Python: `import notify; notify.send(title, message)`
    // 这里做 best-effort：优先 python3，其次 python。若均不可用则返回错误。
    let snippet = r#"
import os
import notify

title = os.environ.get('KURO_NOTIFY_TITLE', '')
msg = os.environ.get('KURO_NOTIFY_MESSAGE', '')
notify.send(title, msg)
"#;

    for py in ["python3", "python"] {
        let output = Command::new(py)
            .arg("-c")
            .arg(snippet)
            .env("KURO_NOTIFY_TITLE", title)
            .env("KURO_NOTIFY_MESSAGE", message)
            .output();

        match output {
            Ok(out) => {
                if out.status.success() {
                    return Ok(());
                }
                let stderr = String::from_utf8_lossy(&out.stderr);
                let stdout = String::from_utf8_lossy(&out.stdout);
                return Err(format!(
                    "notify 调用失败（{py} exit={}）stdout={stdout} stderr={stderr}",
                    out.status
                ));
            }
            Err(_) => continue,
        }
    }

    Err("未找到可用的 python 解释器（python3/python）".to_string())
}

#[tokio::main]
async fn main() {
    if let Err(e) = setup_ql_logger() {
        eprintln!("初始化日志失败: {e}");
        std::process::exit(1);
    }

    log_info("==================================================");
    log_info("库街区签到 - 青龙面板模式启动（Rust 版）");
    log_info("==================================================");

    if let Ok(prefix) = env::var("KuroBBS_config_prefix") {
        if !prefix.is_empty() {
            log_info(format!("配置文件将使用前缀: {prefix}"));
        }
    }

    if let Err(e) = run().await {
        log_error(format!("程序执行出错: {e}"));
        std::process::exit(1);
    }
}

async fn run() -> Result<(), kuro_auto_signin_rs::models::KuroError> {
    let config_dir = get_config_dir_default()?;
    let config_manager = kuro_auto_signin_rs::config_manager::ConfigManager::new(Some(config_dir))?;
    let sign_in_manager = SignInManager::new(config_manager);

    let (_summary, messages) = sign_in_manager.run_all().await?;

    // KuroBBS_push_project: 0/1, 是否使用项目自带推送(1=是)
    let use_project_push =
        env::var("KuroBBS_push_project").unwrap_or_else(|_| "0".to_string()) == "1";
    if use_project_push {
        log_info("使用项目自带推送方式");
    } else {
        log_info("使用青龙自带推送方式");
    }

    let push_path = get_push_config_path()?;
    let push_setting = load_push_config(&push_path)?;

    if let Some(setting) = push_setting {
        if setting.enable {
            let push_level = setting.push_level;
            match push_level {
                1 => {
                    if let Some(last) = messages.last() {
                        push_one(last, use_project_push).await;
                    }
                }
                2 => {
                    let all = messages.join("\n");
                    push_one(&all, use_project_push).await;
                }
                3 => {
                    for m in &messages {
                        push_one(m, use_project_push).await;
                    }
                }
                _ => {
                    if let Some(last) = messages.last() {
                        push_one(last, use_project_push).await;
                    }
                }
            }
        } else {
            log_info("项目推送未启用或配置不正确");
        }
    } else {
        log_info("项目推送未启用或配置不正确");
    }

    Ok(())
}

async fn push_one(message: &str, use_project_push: bool) {
    if use_project_push {
        if let Err(e) = kuro_auto_signin_rs::push::push(message).await {
            log_error(format!("项目推送发送失败: {e}"));
        } else {
            log_info("项目推送发送成功");
        }
        return;
    }

    match ql_notify_send("库街区签到", message) {
        Ok(_) => log_info("青龙推送发送成功"),
        Err(e) => {
            log_error(format!("青龙推送发送失败: {e}"));
            // 兜底：尽量不丢消息
            if let Err(e2) = kuro_auto_signin_rs::push::push(message).await {
                log_error(format!("兜底项目推送也失败: {e2}"));
            }
        }
    }
}
