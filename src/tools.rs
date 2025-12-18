use crate::constants::API;
use crate::http_client::KuroHttpClient;
use crate::logging::{log_error, log_info};
use crate::models::KuroError;
use serde_json::Value;
use std::collections::HashMap;
use std::net::UdpSocket;

pub fn get_ip_address() -> Result<String, KuroError> {
    // 通过 UDP 连接外部地址获取本机出口 IP
    let sock = UdpSocket::bind("0.0.0.0:0")
        .map_err(|e| KuroError::Other(format!("创建 UDP Socket 失败: {e}")))?;
    // connect 不会真的发包
    if sock.connect("8.8.8.8:80").is_ok() {
        if let Ok(addr) = sock.local_addr() {
            return Ok(addr.ip().to_string());
        }
    }
    Ok("127.0.0.1".to_string())
}

pub async fn get_user_info_by_token(
    token: &str,
    devcode: &str,
    distinct_id: &str,
) -> Result<Option<String>, KuroError> {
    let client = KuroHttpClient::new(
        token.to_string(),
        devcode.to_string(),
        distinct_id.to_string(),
    )?;

    let resp = client.user_info_post(API.user_mine, None).await?;
    if resp.is_success() {
        if let Some(data) = resp.data {
            let user_id = data
                .get("mine")
                .and_then(|m| m.get("userId"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            if let Some(uid) = user_id {
                log_info(format!("获取用户信息成功，用户ID: {uid}"));
                return Ok(Some(uid));
            }
        }
    }

    log_error(format!("获取用户信息失败: {}", resp.message));
    Ok(None)
}

pub async fn get_game_user_id(
    token: &str,
    game_id: i32,
    devcode: &str,
    distinct_id: &str,
) -> Result<Option<String>, KuroError> {
    let client = KuroHttpClient::new(
        token.to_string(),
        devcode.to_string(),
        distinct_id.to_string(),
    )?;

    let mut data = HashMap::new();
    data.insert("gameId".to_string(), game_id.to_string());

    let resp = client
        .user_info_post(API.user_role_list, Some(data))
        .await?;

    if resp.is_success() {
        if let Some(Value::Array(arr)) = resp.data {
            if let Some(first) = arr.first() {
                let role_id = first
                    .get("roleId")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if let Some(rid) = role_id {
                    log_info(format!("获取游戏{game_id}角色ID成功: {rid}"));
                    return Ok(Some(rid));
                }
            }
        }
    }

    log_error(format!("获取绑定游戏账号列表失败: {}", resp.message));
    Ok(None)
}
