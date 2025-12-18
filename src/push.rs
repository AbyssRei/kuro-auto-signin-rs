use crate::ini_util::{IniDoc, parse_bool};
use crate::logging::{log_error, log_info};
use crate::models::KuroError;
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use reqwest::{Client, Proxy};
use std::env;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;

const PUSH_MAX_RETRIES: usize = 10;
const PUSH_RETRY_BASE_DELAY_MS: u64 = 250;

fn default_repo_config_dir() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config");
    if here.exists() {
        return here;
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("config"))
        .unwrap_or(here)
}

fn get_push_ini_path() -> PathBuf {
    if let Ok(push_dir) = env::var("KuroBBS_push_path") {
        return PathBuf::from(push_dir).join("push.ini");
    }

    // fallback: config/push.ini
    let base = env::var("KuroBBS_config_path")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_repo_config_dir());
    base.join("push.ini")
}

fn client_with_optional_proxy(
    proxy: Option<&str>,
    verify_ssl: Option<bool>,
) -> Result<Client, KuroError> {
    let mut builder = Client::builder().timeout(Duration::from_secs(20));

    if let Some(p) = proxy {
        if !p.trim().is_empty() {
            let url = if p.starts_with("http://") || p.starts_with("https://") {
                p.to_string()
            } else {
                format!("http://{p}")
            };
            builder = builder.proxy(
                Proxy::all(&url).map_err(|e| KuroError::Other(format!("设置代理失败: {e}")))?,
            );
        }
    }

    if let Some(v) = verify_ssl {
        if !v {
            builder = builder.danger_accept_invalid_certs(true);
        }
    }

    builder
        .build()
        .map_err(|e| KuroError::Other(format!("创建推送 HTTP 客户端失败: {e}")))
}

async fn send_with_retry<F>(mut build: F) -> Result<reqwest::Response, KuroError>
where
    F: FnMut() -> reqwest::RequestBuilder,
{
    for attempt in 1..=PUSH_MAX_RETRIES {
        let res = build().send().await;
        match res {
            Ok(resp) => {
                if resp.status().is_server_error() && attempt < PUSH_MAX_RETRIES {
                    log_error(format!(
                        "推送请求返回 {}，将重试（{}/{})",
                        resp.status(),
                        attempt,
                        PUSH_MAX_RETRIES
                    ));
                    let delay = Duration::from_millis(PUSH_RETRY_BASE_DELAY_MS * attempt as u64);
                    sleep(delay).await;
                    continue;
                }
                return Ok(resp);
            }
            Err(e) => {
                if attempt >= PUSH_MAX_RETRIES {
                    return Err(KuroError::Other(format!("推送请求失败: {e}")));
                }
                log_error(format!(
                    "推送请求失败: {e}，将重试（{}/{})",
                    attempt, PUSH_MAX_RETRIES
                ));
                let delay = Duration::from_millis(PUSH_RETRY_BASE_DELAY_MS * attempt as u64);
                sleep(delay).await;
            }
        }
    }

    Err(KuroError::Other("推送请求失败: 重试次数耗尽".to_string()))
}

pub async fn push(push_message: &str) -> Result<(), KuroError> {
    let ini_path = get_push_ini_path();
    if !ini_path.exists() {
        log_error(format!(
            "当前预期目录为：{}，配置文件不存在，请检查路径",
            ini_path.display()
        ));
        return Ok(());
    }

    let ini = IniDoc::load_from_file(&ini_path)?;
    let Some(setting) = ini.section("setting") else {
        log_error("推送配置文件中缺少 [setting] 部分");
        return Ok(());
    };

    let enable = setting
        .get("enable")
        .and_then(|v| parse_bool(v))
        .unwrap_or(false);

    if !enable {
        log_info("推送服务未启用");
        return Ok(());
    }

    log_info("正在执行推送......");

    let servers = setting
        .get("push_server")
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    for name in servers
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        log_info(format!("推送所用的服务为: {name}"));
        match name {
            "telegram" => telegram(&ini, "库街区签到", push_message).await?,
            "ftqq" => ftqq(&ini, "库街区签到", push_message).await?,
            "pushplus" => pushplus(&ini, "库街区签到", push_message).await?,
            "cqhttp" => cqhttp(&ini, "库街区签到", push_message).await?,
            "smtp" => smtp(&ini, "库街区签到", push_message).await?,
            "wecom" => wecom(&ini, "库街区签到", push_message).await?,
            "wecomrobot" => wecomrobot(&ini, "库街区签到", push_message).await?,
            "dingrobot" => dingrobot(&ini, "库街区签到", push_message).await?,
            "feishubot" => feishubot(&ini, "库街区签到", push_message).await?,
            "pushdeer" => pushdeer(&ini, "库街区签到", push_message).await?,
            "bark" => bark(&ini, "库街区签到", push_message).await?,
            "gotify" => gotify(&ini, "库街区签到", push_message).await?,
            "ifttt" => ifttt(&ini, "库街区签到", push_message).await?,
            "webhook" => webhook(&ini, "库街区签到", push_message).await?,
            "qmsg" => qmsg(&ini, "库街区签到", push_message).await?,
            "discord" => discord(&ini, "库街区签到", push_message).await?,
            "wintoast" => wintoast(&ini, "库街区签到", push_message).await?,
            other => {
                log_error(format!("推送服务未实现或名称错误: {other}"));
                log_error("请检查 config/push.ini -> [setting] -> push_server");
            }
        }
        log_info(format!("{name} - 推送完毕......"));
    }

    Ok(())
}

async fn telegram(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let sec = ini.section("telegram");
    let http_proxy = sec.and_then(|m| m.get("http_proxy").map(|s| s.as_str()));

    let api_url = ini.get("telegram", "api_url").unwrap_or("");
    let bot_token = ini.get("telegram", "bot_token").unwrap_or("");
    let chat_id = ini.get("telegram", "chat_id").unwrap_or("");

    let client = client_with_optional_proxy(http_proxy, None)?;
    let url = format!("https://{}/bot{}/sendMessage", api_url, bot_token);

    let resp = send_with_retry(|| {
        client.post(url.clone()).form(&[
            ("chat_id", chat_id),
            ("text", &format!("{}\r\n{}", title, msg)),
        ])
    })
    .await
    .map_err(|e| KuroError::Other(format!("Telegram 推送失败: {e}")))?;

    if !resp.status().is_success() {
        log_error(format!("Telegram 推送失败: HTTP {}", resp.status()));
    } else {
        log_info("Telegram 推送成功");
    }
    Ok(())
}

async fn ftqq(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let token = ini.get("setting", "push_token").unwrap_or("");

    let client = client_with_optional_proxy(None, None)?;
    let url = format!("https://sctapi.ftqq.com/{}.send", token);

    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .form(&[("title", title), ("desp", msg)])
    })
    .await
    .map_err(|e| KuroError::Other(format!("Server酱 推送失败: {e}")))?;

    if !resp.status().is_success() {
        log_error(format!("Server酱 推送失败: HTTP {}", resp.status()));
    } else {
        log_info("Server酱 推送成功");
    }
    Ok(())
}

async fn pushplus(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let token = ini.get("setting", "push_token").unwrap_or("");

    let client = client_with_optional_proxy(None, None)?;
    let url = "https://www.pushplus.plus/send".to_string();
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .form(&[("token", token), ("title", title), ("content", msg)])
    })
    .await
    .map_err(|e| KuroError::Other(format!("Pushplus 推送失败: {e}")))?;

    if !resp.status().is_success() {
        log_error(format!("Pushplus 推送失败: HTTP {}", resp.status()));
    } else {
        log_info("Pushplus 推送成功");
    }
    Ok(())
}

async fn cqhttp(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    // 配置键：
    // [cqhttp]
    // cqhttp_url=
    // cqhttp_qq=
    let url = ini.get("cqhttp", "cqhttp_url").unwrap_or("");
    if url.trim().is_empty() {
        log_error("CQHTTP 推送失败: 缺少 cqhttp_url");
        return Ok(());
    }

    let qq = ini
        .get("cqhttp", "cqhttp_qq")
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0);

    if qq <= 0 {
        log_error("CQHTTP 推送失败: cqhttp_qq 非法或缺失");
        return Ok(());
    }

    let client = client_with_optional_proxy(None, None)?;
    let payload = serde_json::json!({
        "user_id": qq,
        "message": format!("{}\r\n{}", title, msg),
    });

    let url = url.to_string();
    let resp = send_with_retry(|| client.post(url.clone()).json(&payload))
        .await
        .map_err(|e| KuroError::Other(format!("CQHTTP 推送失败: {e}")))?;

    if resp.status().is_success() {
        log_info("CQHTTP 推送成功");
    } else {
        log_error(format!("CQHTTP 推送失败: HTTP {}", resp.status()));
    }
    Ok(())
}

async fn smtp(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    // 配置键：
    // [smtp]
    // subject=...
    // toaddr=...
    // fromaddr=...
    // mailhost=...
    // port=...
    // username=...
    // password=...
    // ssl_enable=true/false

    let mailhost = ini.get("smtp", "mailhost").unwrap_or("").trim().to_string();
    let port = ini
        .get("smtp", "port")
        .and_then(|v| v.trim().parse::<u16>().ok())
        .unwrap_or(25);

    let username = ini.get("smtp", "username").unwrap_or("").to_string();
    let password = ini.get("smtp", "password").unwrap_or("").to_string();
    let toaddr = ini.get("smtp", "toaddr").unwrap_or("").trim().to_string();
    let fromaddr = ini.get("smtp", "fromaddr").unwrap_or("").trim().to_string();
    let subject = ini.get("smtp", "subject").unwrap_or(title).to_string();

    let ssl_enable = ini
        .get("smtp", "ssl_enable")
        .and_then(parse_bool)
        .unwrap_or(false);

    if mailhost.is_empty() || toaddr.is_empty() || fromaddr.is_empty() {
        log_error("邮件发送失败: smtp 配置不完整（mailhost/toaddr/fromaddr）");
        return Ok(());
    }

    // 尝试拉随机图片；失败则给一个占位字符串并记录错误。
    let image_api = "https://api.iw233.cn/api.php?sort=random&type=json";
    let image_url = {
        let client = client_with_optional_proxy(None, None)?;
        let resp = send_with_retry(|| client.get(image_api)).await;
        match resp {
            Ok(r) => match r.json::<serde_json::Value>().await {
                Ok(v) => v
                    .get("pic")
                    .and_then(|p| p.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|x| x.as_str())
                    .unwrap_or("unable to get the image")
                    .to_string(),
                Err(_) => {
                    log_error("获取随机背景图失败，请检查图片api");
                    "unable to get the image".to_string()
                }
            },
            Err(_) => {
                log_error("获取随机背景图失败，请检查图片api");
                "unable to get the image".to_string()
            }
        }
    };

    // 模板路径：assets/email_example.html（相对工作目录）
    let template = std::fs::read_to_string("assets/email_example.html").map_err(|e| {
        KuroError::Other(format!(
            "邮件发送失败: 读取 assets/email_example.html 失败: {e}"
        ))
    })?;

    // 模板变量：{title}/{message}/{image_url}
    let html = template
        .replace("{title}", title)
        .replace("{message}", &msg.replace('\n', "<br/>"))
        .replace("{image_url}", &image_url);

    let from_addr = fromaddr
        .parse()
        .map_err(|e| KuroError::Other(format!("邮件发送失败: fromaddr 非法: {e}")))?;
    let to_addr = toaddr
        .parse()
        .map_err(|e| KuroError::Other(format!("邮件发送失败: toaddr 非法: {e}")))?;

    // From 显示为 "{subject}<{fromaddr}>"
    let from = Mailbox::new(Some(subject.clone()), from_addr);

    let email = Message::builder()
        .from(from)
        .to(to_addr)
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(html)
        .map_err(|e| KuroError::Other(format!("邮件发送失败: 构造邮件失败: {e}")))?;

    let creds = Credentials::new(username, password);

    // 说明：ssl_enable=True 等价于 smtplib.SMTP_SSL（隐式 TLS，常见 465）。
    // lettre 这里使用 from_url，按 scheme 选择 smtp/smtps。
    let scheme = if ssl_enable { "smtps" } else { "smtp" };
    let url = format!("{scheme}://{mailhost}:{port}");

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::from_url(&url)
        .map_err(|e| KuroError::Other(format!("邮件发送失败: SMTP URL 无效: {e}")))?
        .credentials(creds)
        .build();

    mailer
        .send(email)
        .await
        .map_err(|e| KuroError::Other(format!("邮件发送失败: {e}")))?;

    log_info("邮件发送成功");
    Ok(())
}

async fn wecom(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    // 企业微信应用推送（简化实现：先拿 access_token 再发 text）
    let secret = ini.get("wecom", "secret").unwrap_or("");
    let corpid = ini.get("wecom", "wechat_id").unwrap_or("");
    let touser = ini.get("wecom", "touser").unwrap_or("@all");
    let agentid = ini.get("wecom", "agentid").unwrap_or("0");

    let client = client_with_optional_proxy(None, None)?;

    let token_url =
        format!("https://qyapi.weixin.qq.com/cgi-bin/gettoken?corpid={corpid}&corpsecret={secret}");
    let token_resp = send_with_retry(|| client.post(token_url.clone()))
        .await
        .map_err(|e| KuroError::Other(format!("企业微信获取 token 失败: {e}")))?;
    let v: serde_json::Value = token_resp
        .json()
        .await
        .map_err(|e| KuroError::Other(format!("企业微信解析 token 响应失败: {e}")))?;
    let access_token = v.get("access_token").and_then(|x| x.as_str()).unwrap_or("");

    let push_data = serde_json::json!({
        "agentid": agentid,
        "msgtype": "text",
        "touser": touser,
        "text": {"content": format!("{}\r\n{}", title, msg)},
        "safe": 0
    });

    let url =
        format!("https://qyapi.weixin.qq.com/cgi-bin/message/send?access_token={access_token}");
    let resp = send_with_retry(|| client.post(url.clone()).json(&push_data))
        .await
        .map_err(|e| KuroError::Other(format!("企业微信推送失败: {e}")))?;

    if !resp.status().is_success() {
        log_error(format!("企业微信推送失败: HTTP {}", resp.status()));
    } else {
        log_info("企业微信推送成功");
    }
    Ok(())
}

async fn wecomrobot(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let url = ini.get("wecomrobot", "url").unwrap_or("");
    let mobile = ini.get("wecomrobot", "mobile").unwrap_or("");

    let client = client_with_optional_proxy(None, None)?;
    let payload = serde_json::json!({
        "msgtype": "text",
        "text": {
            "content": format!("{}\r\n{}", title, msg),
            "mentioned_mobile_list": [mobile]
        }
    });

    let url = url.to_string();
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("企业微信机器人推送失败: {e}")))?;

    let v: serde_json::Value = resp.json().await.unwrap_or(serde_json::json!({}));
    log_info(format!(
        "企业微信机器人推送结果：{}",
        v.get("errmsg").and_then(|x| x.as_str()).unwrap_or("")
    ));
    Ok(())
}

async fn dingrobot(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    use base64::Engine;
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use urlencoding::encode;

    let mut api_url = ini.get("dingrobot", "webhook").unwrap_or("").to_string();
    let secret = ini.get("dingrobot", "secret").unwrap_or("");

    if !secret.trim().is_empty() {
        let ts = format!("{}", chrono::Utc::now().timestamp_millis());
        let sign_string = format!("{}\n{}", ts, secret);
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
            .map_err(|e| KuroError::Other(format!("钉钉加签初始化失败: {e}")))?;
        mac.update(sign_string.as_bytes());
        let sign = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
        let sign_enc = encode(&sign);
        api_url = format!("{}&timestamp={}&sign={}", api_url, ts, sign_enc);
    }

    let client = client_with_optional_proxy(None, None)?;
    let payload = serde_json::json!({
        "msgtype": "text",
        "text": {"content": format!("{}\r\n{}", title, msg)}
    });

    let resp = send_with_retry(|| {
        client
            .post(api_url.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("钉钉群机器人推送失败: {e}")))?;

    let v: serde_json::Value = resp.json().await.unwrap_or(serde_json::json!({}));
    log_info(format!(
        "钉钉群机器人推送结果：{}",
        v.get("errmsg").and_then(|x| x.as_str()).unwrap_or("")
    ));
    Ok(())
}

async fn feishubot(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let url = ini.get("feishubot", "webhook").unwrap_or("");

    let client = client_with_optional_proxy(None, None)?;
    let payload = serde_json::json!({
        "msg_type": "text",
        "content": {"text": format!("{}\r\n{}", title, msg)}
    });

    let url = url.to_string();
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("飞书机器人推送失败: {e}")))?;

    let v: serde_json::Value = resp.json().await.unwrap_or(serde_json::json!({}));
    log_info(format!(
        "飞书机器人推送结果：{}",
        v.get("msg").and_then(|x| x.as_str()).unwrap_or("")
    ));
    Ok(())
}

async fn pushdeer(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let api_url = ini.get("pushdeer", "api_url").unwrap_or("");
    let token = ini.get("pushdeer", "token").unwrap_or("");

    let client = client_with_optional_proxy(None, None)?;
    let url = format!("{api_url}/message/push");
    let resp = send_with_retry(|| {
        client.get(url.clone()).query(&[
            ("pushkey", token),
            ("text", title),
            ("desp", &msg.replace("\r\n", "\r\n\r\n")),
            ("type", "markdown"),
        ])
    })
    .await
    .map_err(|e| KuroError::Other(format!("Pushdeer 推送失败: {e}")))?;

    if resp.status().is_success() {
        log_info("Pushdeer 推送成功");
    } else {
        log_error(format!("Pushdeer 推送失败: HTTP {}", resp.status()));
    }
    Ok(())
}

async fn bark(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    use urlencoding::encode;

    let api_url = ini.get("bark", "api_url").unwrap_or("");
    let token = ini.get("bark", "token").unwrap_or("");

    let t = encode(title);
    let m = encode(msg);

    let url = format!(
        "{api_url}/{token}/{t}/{m}?icon=https://web-static.kurobbs.com/resource/prod/assets/main-img-Bp08JrXL.png"
    );

    let client = client_with_optional_proxy(None, None)?;
    let resp = send_with_retry(|| client.get(url.clone()))
        .await
        .map_err(|e| KuroError::Other(format!("Bark 推送失败: {e}")))?;

    if resp.status().is_success() {
        log_info("Bark 推送成功");
    } else {
        log_error(format!("Bark 推送失败: HTTP {}", resp.status()));
    }

    Ok(())
}

async fn gotify(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let api_url = ini.get("gotify", "api_url").unwrap_or("");
    let token = ini.get("gotify", "token").unwrap_or("");
    let priority = ini.get("gotify", "priority").unwrap_or("0");

    let url = format!("{api_url}/message?token={token}");
    let payload = serde_json::json!({
        "title": title,
        "message": msg,
        "priority": priority.parse::<i32>().unwrap_or(0)
    });

    let client = client_with_optional_proxy(None, None)?;
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("Gotify 推送失败: {e}")))?;

    if resp.status().is_success() {
        log_info("Gotify 推送成功");
    } else {
        log_error(format!("Gotify 推送失败: HTTP {}", resp.status()));
    }

    Ok(())
}

async fn ifttt(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let event = ini.get("ifttt", "event").unwrap_or("");
    let key = ini.get("ifttt", "key").unwrap_or("");

    let url = format!("https://maker.ifttt.com/trigger/{event}/with/key/{key}");
    let payload = serde_json::json!({"value1": title, "value2": msg});

    let client = client_with_optional_proxy(None, None)?;
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("IFTTT 推送失败: {e}")))?;

    let text = resp.text().await.unwrap_or_default();
    if text.contains("errors") {
        log_error(format!("IFTTT 推送执行错误：{text}"));
    } else {
        log_info("IFTTT 推送完毕......");
    }

    Ok(())
}

async fn webhook(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let url = ini.get("webhook", "webhook_url").unwrap_or("");

    let payload = serde_json::json!({"title": title, "message": msg});

    let client = client_with_optional_proxy(None, None)?;
    let url = url.to_string();
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("Webhook 推送失败: {e}")))?;

    if resp.status().is_success() {
        log_info("Webhook 推送成功");
    } else {
        log_error(format!("Webhook 推送失败: HTTP {}", resp.status()));
    }

    Ok(())
}

async fn qmsg(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let key = ini.get("qmsg", "key").unwrap_or("");

    let url = format!("https://qmsg.zendee.cn/send/{key}");

    let client = client_with_optional_proxy(None, None)?;
    let resp = send_with_retry(|| {
        client
            .post(url.clone())
            .header("Content-Type", "application/x-www-form-urlencoded")
            .form(&[("msg", format!("{}\n{}", title, msg))])
    })
    .await
    .map_err(|e| KuroError::Other(format!("Qmsg 推送失败: {e}")))?;

    if resp.status().is_success() {
        log_info("Qmsg 推送成功");
    } else {
        log_error(format!("Qmsg 推送失败: HTTP {}", resp.status()));
    }

    Ok(())
}

async fn discord(ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    let http_proxy = ini.get("discord", "http_proxy");
    let verify_ssl = ini
        .get("discord", "verify_ssl")
        .and_then(|v| parse_bool(v))
        .or(Some(true));

    let webhook = ini.get("discord", "webhook").unwrap_or("");

    let client = client_with_optional_proxy(http_proxy, verify_ssl)?;

    // 用 embeds 格式（颜色等不强制一致）
    let ts = chrono::Utc::now()
        .with_timezone(&chrono::FixedOffset::east_opt(8 * 3600).unwrap())
        .to_rfc3339();

    let payload = serde_json::json!({
        "content": null,
        "embeds": [{
            "title": title,
            "description": msg,
            "color": 1926125,
            "author": {
                "name": "Kuro-autosigin",
                "url": "https://github.com/mxyooR/Kuro-autosignin",
                "icon_url": "https://web-static.kurobbs.com/resource/prod/assets/main-img-Bp08JrXL.png"
            },
            "timestamp": ts
        }],
        "username": "Kuro-autosigin",
        "avatar_url": "https://web-static.kurobbs.com/resource/prod/assets/main-img-Bp08JrXL.png",
        "attachments": []
    });

    let webhook = webhook.to_string();
    let resp = send_with_retry(|| {
        client
            .post(webhook.clone())
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload)
    })
    .await
    .map_err(|e| KuroError::Other(format!("Discord 推送失败: {e}")))?;

    // Discord Webhook 成功通常是 204
    if resp.status().as_u16() != 204 {
        let text = resp.text().await.unwrap_or_default();
        log_error(format!("Discord 推送执行错误：{text}"));
    } else {
        log_info(format!("Discord 推送结果：HTTP {} Success", resp.status()));
    }

    Ok(())
}

async fn wintoast(_ini: &IniDoc, title: &str, msg: &str) -> Result<(), KuroError> {
    // 约定：
    // [wintoast]
    // app_id=（可选）
    // 未配置时使用 POWERSHELL_APP_ID，在控制台环境下更稳。
    let app_id = _ini
        .get("wintoast", "app_id")
        .unwrap_or("")
        .trim()
        .to_string();
    wintoast_impl(
        title,
        msg,
        if app_id.is_empty() {
            None
        } else {
            Some(app_id)
        },
    )
    .await
}

#[cfg(target_os = "windows")]
async fn wintoast_impl(title: &str, msg: &str, app_id: Option<String>) -> Result<(), KuroError> {
    use winrt_notification::{Duration, Toast};

    // 说明：Windows Toast 对 app_id/AUMID 有要求。
    // `POWERSHELL_APP_ID` 通常在控制台环境下更稳妥。
    // 若你配置了自定义 app_id，但没有正确注册 AUMID，可能会发送失败或不显示。

    if let Some(custom) = app_id.as_deref().filter(|s| !s.trim().is_empty()) {
        let primary = Toast::new(custom)
            .title(title)
            .text1(msg)
            .duration(Duration::Short)
            .show();

        match primary {
            Ok(()) => {
                log_info("Windows Toast 推送成功");
                return Ok(());
            }
            Err(e) => {
                log_error(format!(
                    "Windows Toast 使用自定义 app_id 发送失败（{custom}）：{e}；将回退到 POWERSHELL_APP_ID"
                ));
                // fallback
                Toast::new(Toast::POWERSHELL_APP_ID)
                    .title(title)
                    .text1(msg)
                    .duration(Duration::Short)
                    .show()
                    .map_err(|e2| {
                        KuroError::Other(format!("Windows Toast 推送失败(回退也失败): {e2}"))
                    })?;
                log_info("Windows Toast 推送成功（已回退 POWERSHELL_APP_ID）");
                return Ok(());
            }
        }
    }

    Toast::new(Toast::POWERSHELL_APP_ID)
        .title(title)
        .text1(msg)
        .duration(Duration::Short)
        .show()
        .map_err(|e| KuroError::Other(format!("Windows Toast 推送失败: {e}")))?;

    log_info("Windows Toast 推送成功");
    Ok(())
}

#[cfg(not(target_os = "windows"))]
async fn wintoast_impl(_title: &str, _msg: &str, _app_id: Option<String>) -> Result<(), KuroError> {
    log_error("WinToast 仅支持 Windows 平台");
    Ok(())
}
