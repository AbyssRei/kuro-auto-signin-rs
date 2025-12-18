pub mod config_manager;
pub mod constants;
pub mod forum_sign_in;
pub mod game_sign_in;
pub mod http_client;
pub mod ini_util;
pub mod logging;
pub mod models;
pub mod push;
pub mod sign_in_manager;
pub mod tools;

use crate::config_manager::{get_config_dir_default, get_push_config_path, load_push_config};
use crate::logging::{log_error, log_info};
use crate::sign_in_manager::SignInManager;

/// 执行一次签到任务，并按项目 `push.ini` 配置进行推送。
pub async fn run_once_with_project_push() -> Result<(), models::KuroError> {
    let config_dir = get_config_dir_default()?;
    let config_manager = config_manager::ConfigManager::new(Some(config_dir))?;
    let sign_in_manager = SignInManager::new(config_manager);

    let (_summary, messages) = sign_in_manager.run_all().await?;

    let push_path = get_push_config_path()?;
    let push_setting = load_push_config(&push_path)?;

    if let Some(setting) = push_setting {
        if setting.enable {
            log_info("推送服务已启用");

            match setting.push_level {
                1 => {
                    if let Some(last) = messages.last() {
                        let _ = push::push(last).await;
                    }
                }
                2 => {
                    let all = messages.join("\n");
                    let _ = push::push(&all).await;
                }
                3 => {
                    for m in &messages {
                        let _ = push::push(m).await;
                    }
                }
                other => {
                    log_error(format!("未知的推送服务级别: {other}"));
                }
            }
        } else {
            log_info("推送服务未启用");
        }
    } else {
        log_info("推送服务未启用");
    }

    Ok(())
}
