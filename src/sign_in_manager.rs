use crate::config_manager::ConfigManager;
use crate::constants::GameType;
use crate::game_sign_in::GameSignIn;
use crate::http_client::KuroHttpClient;
use crate::logging::{log_error, log_info};
use crate::models::{KuroError, ResponseStatus, TaskSummary};
use crate::{forum_sign_in::ForumSignIn, models::SignInResult};
use chrono::Local;
use tokio::time::{Duration, sleep};

pub struct SignInManager {
    config_manager: ConfigManager,
}

impl SignInManager {
    pub fn new(config_manager: ConfigManager) -> Self {
        Self { config_manager }
    }

    async fn sign_in_user(
        &self,
        user_name: &str,
    ) -> Result<(ResponseStatus, Vec<String>), KuroError> {
        let mut messages = Vec::new();
        messages.push(format!("{user_name} 签到开始"));
        log_info(format!("{user_name} 签到开始"));

        let Some(mut cfg) = self.config_manager.load_user_config(user_name)? else {
            let msg = format!("{user_name} 配置加载失败，跳过签到");
            messages.push(msg.clone());
            log_error(&msg);
            return Ok((ResponseStatus::Failed, messages));
        };

        if !cfg.enable {
            let msg = format!("{user_name} 已禁用，跳过签到");
            messages.push(msg.clone());
            log_info(&msg);
            return Ok((ResponseStatus::Skipped, messages));
        }

        if cfg.token.trim().is_empty() {
            let msg = format!("{user_name} 的 token 为空，跳过签到");
            messages.push(msg.clone());
            log_error(&msg);
            self.config_manager.disable_user(user_name)?;
            return Ok((ResponseStatus::Failed, messages));
        }

        if !cfg.completed {
            log_info(format!("{user_name} 配置文件不完整，开始执行填充流程"));
            let ok = self
                .config_manager
                .fill_config(user_name, &cfg.token)
                .await?;
            if !ok {
                let msg = format!("{user_name} 配置填充失败，跳过签到");
                messages.push(msg.clone());
                log_error(&msg);
                return Ok((ResponseStatus::Failed, messages));
            }
            // 重新加载
            cfg = self
                .config_manager
                .load_user_config(user_name)?
                .ok_or(KuroError::Config)?;
        }

        let devcode = cfg.get_devcode().unwrap_or("");
        let distinct_id = cfg.get_distinct_id().unwrap_or("");
        let client = KuroHttpClient::new(
            cfg.token.clone(),
            devcode.to_string(),
            distinct_id.to_string(),
        )?;

        let current_month = Local::now().format("%m").to_string();

        // 游戏签到
        let game_signer = GameSignIn::new(client.clone());
        let user_id = cfg.get_user_id().unwrap_or("").to_string();

        if let Some(role_id) = cfg.get_game_role_id("3") {
            match game_signer
                .sign_in(
                    GameType::Wuwa,
                    role_id,
                    &user_id,
                    &current_month,
                    cfg.auto_replenish_sign,
                )
                .await
            {
                Ok(r) => messages.push(r.message),
                Err(KuroError::TokenExpired) => {
                    let msg = format!("{user_name} 登录已过期，自动禁用该用户");
                    messages.push(msg.clone());
                    log_error(&msg);
                    self.config_manager.disable_user(user_name)?;
                    return Ok((ResponseStatus::Failed, messages));
                }
                Err(KuroError::UserInfo) => {
                    let msg = format!("{user_name} 用户信息异常，自动禁用该用户");
                    messages.push(msg.clone());
                    log_error(&msg);
                    self.config_manager.disable_user(user_name)?;
                    return Ok((ResponseStatus::Failed, messages));
                }
                Err(e) => {
                    let msg = format!("{user_name} 签到失败: {e}");
                    messages.push(msg.clone());
                    log_error(&msg);
                    return Ok((ResponseStatus::Failed, messages));
                }
            }
        }

        if let Some(role_id) = cfg.get_game_role_id("2") {
            match game_signer
                .sign_in(
                    GameType::Pgr,
                    role_id,
                    &user_id,
                    &current_month,
                    cfg.auto_replenish_sign,
                )
                .await
            {
                Ok(r) => messages.push(r.message),
                Err(KuroError::TokenExpired) => {
                    let msg = format!("{user_name} 登录已过期，自动禁用该用户");
                    messages.push(msg.clone());
                    log_error(&msg);
                    self.config_manager.disable_user(user_name)?;
                    return Ok((ResponseStatus::Failed, messages));
                }
                Err(KuroError::UserInfo) => {
                    let msg = format!("{user_name} 用户信息异常，自动禁用该用户");
                    messages.push(msg.clone());
                    log_error(&msg);
                    self.config_manager.disable_user(user_name)?;
                    return Ok((ResponseStatus::Failed, messages));
                }
                Err(e) => {
                    let msg = format!("{user_name} 签到失败: {e}");
                    messages.push(msg.clone());
                    log_error(&msg);
                    return Ok((ResponseStatus::Failed, messages));
                }
            }
        }

        // 论坛任务
        let forum = ForumSignIn::new(client);
        let forum_res: Result<SignInResult, KuroError> = forum.execute_tasks().await;
        match forum_res {
            Ok(r) => messages.push(r.message),
            Err(e) => {
                let msg = format!("{user_name} 论坛签到失败: {e}");
                messages.push(msg.clone());
                log_error(&msg);
                return Ok((ResponseStatus::Failed, messages));
            }
        }

        messages.push(format!("{user_name} 签到结束"));
        log_info(format!("{user_name} 签到完成"));

        Ok((ResponseStatus::Success, messages))
    }

    pub async fn run_all(&self) -> Result<(TaskSummary, Vec<String>), KuroError> {
        let mut all_messages = Vec::new();
        let mut success_users = Vec::new();
        let mut failed_users = Vec::new();
        let mut disabled_users = Vec::new();

        let current_date = Local::now().format("%Y-%m-%d").to_string();
        let start_msg = format!("{current_date} 开始签到任务");
        all_messages.push(start_msg.clone());
        log_info(start_msg);

        let user_names = self.config_manager.list_all_configs()?;

        for user in user_names {
            sleep(Duration::from_secs(1)).await;
            let (status, msgs) = self.sign_in_user(&user).await?;
            all_messages.extend(msgs);

            match status {
                ResponseStatus::Skipped => {}
                ResponseStatus::Failed => {
                    if let Some(cfg) = self.config_manager.load_user_config(&user)? {
                        if !cfg.enable {
                            disabled_users.push(user);
                        } else {
                            failed_users.push(user);
                        }
                    } else {
                        failed_users.push(user);
                    }
                }
                ResponseStatus::Success => success_users.push(user),
            }
        }

        let summary = TaskSummary {
            date: current_date,
            success_users,
            failed_users,
            disabled_users,
        };

        let summary_msg = summary.to_string();
        log_info(&summary_msg);
        all_messages.push(summary_msg);

        Ok((summary, all_messages))
    }
}
