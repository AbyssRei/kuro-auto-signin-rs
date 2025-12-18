use crate::constants::{API, ErrorCode, GameType};
use crate::http_client::KuroHttpClient;
use crate::logging::{log_debug, log_error, log_info};
use crate::models::{KuroError, ResponseStatus, SignInResult};
use std::collections::HashMap;

#[derive(Clone)]
pub struct GameSignIn {
    client: KuroHttpClient,
}

impl GameSignIn {
    pub fn new(client: KuroHttpClient) -> Self {
        Self { client }
    }

    async fn get_sign_reward(
        &self,
        game_type: GameType,
        role_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), game_type.value().to_string());
        data.insert("serverId".to_string(), game_type.server_id().to_string());
        data.insert("roleId".to_string(), role_id.to_string());
        data.insert("userId".to_string(), user_id.to_string());

        let resp = self
            .client
            .game_post(API.game_sign_record, Some(data))
            .await?;

        log_debug(format!("获取签到奖励响应: {}", resp.message));

        if resp.is_success() {
            if let Some(serde_json::Value::Array(arr)) = resp.data {
                if let Some(first) = arr.first() {
                    let reward = first
                        .get("goodsName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("未知奖励")
                        .to_string();
                    log_debug(format!("成功获取签到奖励: {reward}"));
                    return Ok(Some(reward));
                }
            }
        }

        log_error(format!("获取签到奖励失败: {}", resp.message));
        Ok(None)
    }

    async fn check_replenish_count(
        &self,
        game_type: GameType,
        role_id: &str,
        user_id: &str,
    ) -> Result<i32, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), game_type.value().to_string());
        data.insert("serverId".to_string(), game_type.server_id().to_string());
        data.insert("roleId".to_string(), role_id.to_string());
        data.insert("userId".to_string(), user_id.to_string());

        let resp = self
            .client
            .game_post(API.game_sign_init, Some(data))
            .await?;
        log_debug(format!("检查补签响应: {}", resp.message));

        if resp.is_success() {
            if let Some(data) = resp.data {
                let omission = data
                    .get("omissionNum")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0) as i32;
                log_info(format!("{} 可补签天数: {}", game_type.name_zh(), omission));
                return Ok(omission);
            }
        }

        log_error(format!("检查补签失败: {}", resp.message));
        Ok(0)
    }

    async fn replenish_sign(
        &self,
        game_type: GameType,
        role_id: &str,
        user_id: &str,
        month: &str,
    ) -> Result<SignInResult, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), game_type.value().to_string());
        data.insert("serverId".to_string(), game_type.server_id().to_string());
        data.insert("roleId".to_string(), role_id.to_string());
        data.insert("userId".to_string(), user_id.to_string());
        data.insert("reqMonth".to_string(), month.to_string());

        log_info(format!("{} 开始补签", game_type.name_zh()));
        let resp = self
            .client
            .game_post(API.game_replenish_sign, Some(data))
            .await?;

        if resp.code == ErrorCode::Success as i32 {
            let reward = self.get_sign_reward(game_type, role_id, user_id).await?;
            let mut message = format!("{} 补签成功", game_type.name_zh());
            if let Some(r) = &reward {
                message.push_str(&format!("，补签奖励: {r}"));
            }
            log_info(&message);
            Ok(SignInResult {
                status: ResponseStatus::Success,
                message,
                details: None,
            })
        } else {
            let message = format!("{} 补签失败: {}", game_type.name_zh(), resp.message);
            log_error(&message);
            Ok(SignInResult {
                status: ResponseStatus::Failed,
                message,
                details: None,
            })
        }
    }

    pub async fn sign_in(
        &self,
        game_type: GameType,
        role_id: &str,
        user_id: &str,
        month: &str,
        auto_replenish: bool,
    ) -> Result<SignInResult, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), game_type.value().to_string());
        data.insert("serverId".to_string(), game_type.server_id().to_string());
        data.insert("roleId".to_string(), role_id.to_string());
        data.insert("userId".to_string(), user_id.to_string());
        data.insert("reqMonth".to_string(), month.to_string());

        log_info(format!("{} 开始签到", game_type.name_zh()));
        let resp = self.client.game_post(API.game_sign_in, Some(data)).await?;

        let mut result = if resp.code == ErrorCode::Success as i32 {
            let reward = self.get_sign_reward(game_type, role_id, user_id).await?;
            let mut message = format!("{} 签到成功", game_type.name_zh());
            if let Some(r) = reward {
                message.push_str(&format!("，签到奖励: {r}"));
            }
            log_info(&message);
            SignInResult {
                status: ResponseStatus::Success,
                message,
                details: None,
            }
        } else if resp.code == ErrorCode::AlreadySigned as i32 {
            let reward = self.get_sign_reward(game_type, role_id, user_id).await?;
            let mut message = format!("{} 今天已签到", game_type.name_zh());
            if let Some(r) = reward {
                message.push_str(&format!("，签到奖励: {r}"));
            }
            log_info(&message);
            SignInResult {
                status: ResponseStatus::Success,
                message,
                details: None,
            }
        } else if resp.code == ErrorCode::UserInfoError as i32 {
            let message = format!("{} 签到报错：用户信息异常", game_type.name_zh());
            log_error(&message);
            return Err(KuroError::UserInfo);
        } else if resp.code == ErrorCode::LoginExpired as i32 {
            let message = format!("{} 签到报错：登录已过期，请重新登录", game_type.name_zh());
            log_error(&message);
            return Err(KuroError::TokenExpired);
        } else {
            let message = format!(
                "{} 签到失败: {} (代码: {})",
                game_type.name_zh(),
                resp.message,
                resp.code
            );
            log_error(&message);
            SignInResult {
                status: ResponseStatus::Failed,
                message,
                details: None,
            }
        };

        if auto_replenish && result.status == ResponseStatus::Success {
            let omission = self
                .check_replenish_count(game_type, role_id, user_id)
                .await?;
            if omission > 0 {
                let rep = self
                    .replenish_sign(game_type, role_id, user_id, month)
                    .await?;
                result.message.push('\n');
                result.message.push_str(&rep.message);
            }
        }

        Ok(result)
    }
}
