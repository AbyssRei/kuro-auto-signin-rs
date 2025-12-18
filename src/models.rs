use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;

/// 响应状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResponseStatus {
    Success,
    Failed,
    Skipped,
}

/// 统一的 API 响应模型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse {
    pub success: bool,
    pub code: i32,
    pub message: String,
    pub data: Option<Value>,
}

impl ApiResponse {
    /// 从 JSON 对象（serde_json::Value）创建响应对象
    pub fn from_value(v: &Value) -> Self {
        let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        Self {
            success: code == 200,
            code,
            message: v
                .get("msg")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            data: v.get("data").cloned(),
        }
    }

    /// 判断是否成功
    pub fn is_success(&self) -> bool {
        self.success && self.code == 200
    }
}

/// 签到结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignInResult {
    pub status: ResponseStatus,
    pub message: String,
    pub details: Option<HashMap<String, Value>>,
}

impl fmt::Display for SignInResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

/// 用户配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    pub name: String,
    pub token: String,
    #[serde(default = "default_true")]
    pub enable: bool,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub auto_replenish_sign: bool,
    #[serde(default)]
    pub game_info: HashMap<String, String>,
    #[serde(default)]
    pub user_info: HashMap<String, String>,
}

fn default_true() -> bool {
    true
}

impl UserConfig {
    /// 从字典创建用户配置
    pub fn from_map(name: impl Into<String>, data: &HashMap<String, Value>) -> Self {
        let token = data
            .get("token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let enable = data.get("enable").and_then(|v| v.as_bool()).unwrap_or(true);

        let completed = data
            .get("completed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let auto_replenish_sign = data
            .get("auto_reple_sign")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let game_info = value_to_string_map(data.get("game_info"));
        let user_info = value_to_string_map(data.get("user_info"));

        Self {
            name: name.into(),
            token,
            enable,
            completed,
            auto_replenish_sign,
            game_info,
            user_info,
        }
    }

    /// 获取游戏角色 ID
    pub fn get_game_role_id(&self, game_type: &str) -> Option<&str> {
        match game_type {
            "3" => self.game_info.get("wwroleId").map(|s| s.as_str()), // 鸣潮
            "2" => self.game_info.get("eeeroleId").map(|s| s.as_str()), // 战双
            _ => None,
        }
    }

    /// 获取用户 ID
    pub fn get_user_id(&self) -> Option<&str> {
        self.user_info.get("userId").map(|s| s.as_str())
    }

    /// 获取设备码
    pub fn get_devcode(&self) -> Option<&str> {
        self.game_info.get("devcode").map(|s| s.as_str())
    }

    /// 获取唯一标识
    pub fn get_distinct_id(&self) -> Option<&str> {
        self.game_info.get("distinct_id").map(|s| s.as_str())
    }
}

fn value_to_string_map(v: Option<&Value>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(obj) = v.and_then(|x| x.as_object()) else {
        return map;
    };
    for (k, vv) in obj.iter() {
        // 只保留 string；其他类型按 JSON 字符串化也可，按需改成 to_string()
        if let Some(s) = vv.as_str() {
            map.insert(k.clone(), s.to_string());
        } else {
            map.insert(k.clone(), vv.to_string());
        }
    }
    map
}

/// 任务总结
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSummary {
    pub date: String,
    pub success_users: Vec<String>,
    pub failed_users: Vec<String>,
    pub disabled_users: Vec<String>,
}

impl fmt::Display for TaskSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let success = if self.success_users.is_empty() {
            "无".to_string()
        } else {
            self.success_users.join(", ")
        };
        let failed = if self.failed_users.is_empty() {
            "无".to_string()
        } else {
            self.failed_users.join(", ")
        };

        writeln!(f, "{} 签到结果总结：", self.date)?;
        writeln!(f, "签到成功的用户: {}", success)?;
        writeln!(f, "签到失败的用户: {}", failed)?;
        if !self.disabled_users.is_empty() {
            writeln!(f, "已自动禁用的用户: {}", self.disabled_users.join(", "))?;
        }
        Ok(())
    }
}

/// 库洛游戏相关异常基类
#[derive(Debug)]
pub enum KuroError {
    TokenExpired,
    UserInfo,
    Network,
    Config,
    Other(String),
}

impl fmt::Display for KuroError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KuroError::TokenExpired => write!(f, "Token 过期异常"),
            KuroError::UserInfo => write!(f, "用户信息异常"),
            KuroError::Network => write!(f, "网络请求异常"),
            KuroError::Config => write!(f, "配置异常"),
            KuroError::Other(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for KuroError {}
