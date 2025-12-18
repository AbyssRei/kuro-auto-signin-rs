use std::io::{self, Read};

use serde_json::Value;

use kuro_auto_signin_rs::logging::{log_error, log_info, setup_logger};

/// 云函数入口：
///
/// 运行方式（本地/容器）：向 stdin 传入 JSON：{"event": {...}, "context": {...}}
/// 输出 JSON：{"status": 200/500, "message": "..."}
#[tokio::main]
async fn main() {
    let _ = setup_logger("info");

    let mut input = String::new();
    let _ = io::stdin().read_to_string(&mut input);

    let (event, context) = if input.trim().is_empty() {
        (
            Value::Object(Default::default()),
            Value::Object(Default::default()),
        )
    } else {
        match serde_json::from_str::<Value>(&input) {
            Ok(v) => {
                let event = v
                    .get("event")
                    .cloned()
                    .unwrap_or(Value::Object(Default::default()));
                let ctx = v
                    .get("context")
                    .cloned()
                    .unwrap_or(Value::Object(Default::default()));
                (event, ctx)
            }
            Err(_) => (
                Value::Object(Default::default()),
                Value::Object(Default::default()),
            ),
        }
    };

    let resp = handler(event, context).await;
    println!("{}", resp);
}

pub async fn handler(_event: Value, _context: Value) -> Value {
    log_info("云函数签到任务启动（Rust 版）");

    match run_handler().await {
        Ok(_) => serde_json::json!({"status": 200, "message": "签到任务完成"}),
        Err(e) => {
            log_error(format!("签到任务执行失败: {e}"));
            serde_json::json!({"status": 500, "message": e.to_string()})
        }
    }
}

async fn run_handler() -> Result<(), kuro_auto_signin_rs::models::KuroError> {
    let config_dir = kuro_auto_signin_rs::config_manager::get_config_dir_default()?;
    let config_manager = kuro_auto_signin_rs::config_manager::ConfigManager::new(Some(config_dir))?;
    let sign_in_manager = kuro_auto_signin_rs::sign_in_manager::SignInManager::new(config_manager);

    let (_summary, messages) = sign_in_manager.run_all().await?;

    let push_path = kuro_auto_signin_rs::config_manager::get_push_config_path()?;
    let push_setting = kuro_auto_signin_rs::config_manager::load_push_config(&push_path)?;

    if let Some(setting) = push_setting {
        if setting.enable {
            let push_level = setting.push_level;

            if push_level == 1 {
                if let Some(last) = messages.last() {
                    let _ = kuro_auto_signin_rs::push::push(last).await;
                }
            } else if push_level == 2 {
                let all = messages.join("\n");
                let _ = kuro_auto_signin_rs::push::push(&all).await;
            } else if push_level == 3 {
                for m in &messages {
                    let _ = kuro_auto_signin_rs::push::push(m).await;
                }
            } else {
                let all = messages.join("\n");
                let _ = kuro_auto_signin_rs::push::push(&all).await;
            }
        } else {
            log_info("推送服务未启用");
        }
    } else {
        log_info("推送服务未启用");
    }

    Ok(())
}
