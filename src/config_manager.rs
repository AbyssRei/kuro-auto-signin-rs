use crate::ini_util::{IniDoc, parse_bool};
use crate::logging::{log_debug, log_error, log_info};
use crate::models::{KuroError, UserConfig};
use crate::tools::{get_game_user_id, get_user_info_by_token};
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

fn default_repo_config_dir() -> PathBuf {
    // 使用 crate 根目录下的 config/（kuro-auto-signin-rs/config）
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config")
}

pub struct ConfigManager {
    config_dir: PathBuf,
    config_prefix: String,
}

impl ConfigManager {
    pub fn new(config_dir: Option<PathBuf>) -> Result<Self, KuroError> {
        let config_dir = if let Some(p) = config_dir {
            p
        } else if let Ok(p) = env::var("KuroBBS_config_path") {
            let pb = PathBuf::from(p);
            log_info(format!("使用环境变量配置路径: {}", pb.display()));
            pb
        } else {
            let pb = default_repo_config_dir();
            log_info(format!("使用默认配置路径: {}", pb.display()));
            pb
        };

        fs::create_dir_all(&config_dir)
            .map_err(|e| KuroError::Other(format!("创建配置目录失败: {e}")))?;

        let config_prefix = env::var("KuroBBS_config_prefix").unwrap_or_default();
        if !config_prefix.is_empty() {
            log_info(format!("配置文件将使用前缀: {config_prefix}"));
        }

        Ok(Self {
            config_dir,
            config_prefix,
        })
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn get_config_path(&self, user_name: &str) -> PathBuf {
        self.config_dir.join(format!("{user_name}.yaml"))
    }

    pub fn load_user_config(&self, user_name: &str) -> Result<Option<UserConfig>, KuroError> {
        let path = self.get_config_path(user_name);
        if !path.exists() {
            log_error(format!("配置文件不存在: {}", path.display()));
            return Ok(None);
        }

        let content = fs::read_to_string(&path)
            .map_err(|e| KuroError::Other(format!("读取配置文件失败: {e}")))?;

        let yaml_value: Value = serde_yaml::from_str(&content)
            .map_err(|e| KuroError::Other(format!("解析 YAML 失败: {e}")))?;

        let obj = yaml_value.as_object().cloned().unwrap_or_default();
        let mut map = HashMap::<String, Value>::new();
        for (k, v) in obj {
            map.insert(k, v);
        }

        let cfg = UserConfig::from_map(user_name.to_string(), &map);
        log_debug(format!("成功加载配置: {user_name}"));
        Ok(Some(cfg))
    }

    pub fn save_user_config(&self, cfg: &UserConfig) -> Result<(), KuroError> {
        let path = self.get_config_path(&cfg.name);

        let mut out = serde_json::Map::new();
        out.insert("token".to_string(), Value::String(cfg.token.clone()));
        out.insert("enable".to_string(), Value::Bool(cfg.enable));
        out.insert("completed".to_string(), Value::Bool(cfg.completed));
        out.insert(
            "auto_reple_sign".to_string(),
            Value::Bool(cfg.auto_replenish_sign),
        );

        let game_info = cfg
            .game_info
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect::<serde_json::Map<_, _>>();
        out.insert("game_info".to_string(), Value::Object(game_info));

        let user_info = cfg
            .user_info
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect::<serde_json::Map<_, _>>();
        out.insert("user_info".to_string(), Value::Object(user_info));

        let yaml = serde_yaml::to_string(&Value::Object(out))
            .map_err(|e| KuroError::Other(format!("序列化 YAML 失败: {e}")))?;

        fs::write(&path, yaml).map_err(|e| KuroError::Other(format!("写入配置失败: {e}")))?;
        log_debug(format!("成功保存配置: {}", cfg.name));
        Ok(())
    }

    pub fn update_user_config_bool(
        &self,
        user_name: &str,
        key: &str,
        value: bool,
    ) -> Result<(), KuroError> {
        let Some(mut cfg) = self.load_user_config(user_name)? else {
            return Err(KuroError::Config);
        };

        match key {
            "enable" => cfg.enable = value,
            "completed" => cfg.completed = value,
            _ => return Err(KuroError::Other(format!("配置键不存在: {key}"))),
        }

        self.save_user_config(&cfg)?;
        log_info(format!("已更新 {user_name} 的配置: {key} = {value}"));
        Ok(())
    }

    pub fn disable_user(&self, user_name: &str) -> Result<(), KuroError> {
        if !self.config_prefix.is_empty() && !user_name.starts_with(&self.config_prefix) {
            log_info(format!(
                "未禁用非前缀配置文件: {user_name}.yaml (保留其他工具配置)"
            ));
            return Ok(());
        }
        self.update_user_config_bool(user_name, "enable", false)?;
        log_info(format!("已禁用用户: {user_name}"));
        Ok(())
    }

    pub async fn fill_config(&self, user_name: &str, token: &str) -> Result<bool, KuroError> {
        let Some(mut cfg) = self.load_user_config(user_name)? else {
            log_error(format!("配置文件不存在: {user_name}"));
            return Ok(false);
        };

        let devcode = Uuid::new_v4().to_string();
        let distinct_id = Uuid::new_v4().to_string();

        cfg.game_info.insert("devcode".to_string(), devcode.clone());
        cfg.game_info
            .insert("distinct_id".to_string(), distinct_id.clone());

        let user_id = get_user_info_by_token(token, &devcode, &distinct_id).await?;
        let Some(user_id) = user_id else {
            log_error(format!("获取用户ID失败: {user_name}"));
            return Ok(false);
        };
        cfg.user_info
            .insert("userId".to_string(), user_id.to_string());

        let wuwa_role_id = get_game_user_id(token, 3, &devcode, &distinct_id).await?;
        let pgr_role_id = get_game_user_id(token, 2, &devcode, &distinct_id).await?;

        if let Some(rid) = wuwa_role_id {
            cfg.game_info.insert("wwroleId".to_string(), rid);
        }
        if let Some(rid) = pgr_role_id {
            cfg.game_info.insert("eeeroleId".to_string(), rid);
        }

        cfg.completed = true;
        self.save_user_config(&cfg)?;
        log_info(format!("{user_name} 的配置文件已成功填充"));
        Ok(true)
    }

    pub fn list_all_configs(&self) -> Result<Vec<String>, KuroError> {
        let mut users = Vec::new();
        let entries = fs::read_dir(&self.config_dir)
            .map_err(|e| KuroError::Other(format!("列出配置文件失败: {e}")))?;

        for ent in entries {
            let ent = ent.map_err(|e| KuroError::Other(format!("读取目录项失败: {e}")))?;
            let path = ent.path();
            if path.extension().and_then(|s| s.to_str()) != Some("yaml") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };

            if !self.config_prefix.is_empty() && !stem.starts_with(&self.config_prefix) {
                continue;
            }

            users.push(stem.to_string());
        }

        log_debug(format!("找到 {} 个配置文件", users.len()));
        Ok(users)
    }
}

#[derive(Debug, Clone)]
pub struct PushSetting {
    pub enable: bool,
    pub push_level: i32,
    pub push_server: String,
}

pub fn get_config_dir_default() -> Result<PathBuf, KuroError> {
    Ok(env::var("KuroBBS_config_path")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_repo_config_dir()))
}

pub fn get_push_config_path() -> Result<PathBuf, KuroError> {
    if let Ok(push_dir) = env::var("KuroBBS_push_path") {
        return Ok(PathBuf::from(push_dir).join("push.ini"));
    }
    Ok(get_config_dir_default()?.join("push.ini"))
}

pub fn load_push_config(path: &Path) -> Result<Option<PushSetting>, KuroError> {
    if !path.exists() {
        log_error(format!("推送配置文件不存在: {}", path.display()));
        return Ok(None);
    }

    let ini = IniDoc::load_from_file(path)?;

    let Some(section) = ini.section("setting") else {
        log_error("推送配置文件中缺少 [setting] 部分");
        return Ok(None);
    };

    let enable = section
        .get("enable")
        .and_then(|v| parse_bool(v))
        .unwrap_or(false);

    let push_level = section
        .get("push_level")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(1);

    let push_server = section
        .get("push_server")
        .map(|s| s.to_string())
        .unwrap_or_default();

    log_info("成功加载推送配置");
    Ok(Some(PushSetting {
        enable,
        push_level,
        push_server,
    }))
}
