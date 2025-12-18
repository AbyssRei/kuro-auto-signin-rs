use crate::constants::{BBS_HEADERS_TEMPLATE, GAME_HEADERS_TEMPLATE, USER_INFO_HEADERS_TEMPLATE};
use crate::logging::{log_debug, log_error};
use crate::models::{ApiResponse, KuroError};
use crate::tools::get_ip_address;
use reqwest::Client;
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Clone)]
pub struct HttpClient {
    client: Client,
}

impl HttpClient {
    pub fn new(timeout_secs: u64) -> Result<Self, KuroError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .user_agent("kuro-auto-signin-rs")
            .build()
            .map_err(|e| KuroError::Other(format!("创建 HTTP 客户端失败: {e}")))?;

        Ok(Self { client })
    }

    async fn request_form(
        &self,
        method: reqwest::Method,
        url: &str,
        headers: HeaderMap,
        data: Option<HashMap<String, String>>,
    ) -> Result<ApiResponse, KuroError> {
        log_debug(format!("请求 {method} {url}"));

        let mut req = self.client.request(method, url).headers(headers);
        if let Some(ref form) = data {
            req = req.form(form);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| KuroError::Other(format!("网络请求失败: {e}")))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| KuroError::Other(format!("读取响应失败: {e}")))?;

        log_debug(format!("响应({status}): {text}"));

        // 对齐 Python requests.raise_for_status()：HTTP 非 2xx 直接视为请求失败。
        if !status.is_success() {
            return Err(KuroError::Other(format!(
                "网络请求失败: HTTP {status}; body={text}"
            )));
        }

        let v: Value = serde_json::from_str(&text)
            .map_err(|e| KuroError::Other(format!("解析 JSON 失败: {e}; body={text}")))?;

        Ok(ApiResponse::from_value(&v))
    }

    pub async fn post_form(
        &self,
        url: &str,
        headers: HeaderMap,
        data: Option<HashMap<String, String>>,
    ) -> Result<ApiResponse, KuroError> {
        self.request_form(reqwest::Method::POST, url, headers, data)
            .await
    }
}

#[derive(Clone)]
pub struct KuroHttpClient {
    http: HttpClient,
    token: String,
    devcode: String,
    distinct_id: String,
    ip: String,
}

impl KuroHttpClient {
    pub fn new(
        token: impl Into<String>,
        devcode: impl Into<String>,
        distinct_id: impl Into<String>,
    ) -> Result<Self, KuroError> {
        let http = HttpClient::new(30)?;
        let ip = get_ip_address().unwrap_or_else(|_| "127.0.0.1".to_string());
        Ok(Self {
            http,
            token: token.into(),
            devcode: devcode.into(),
            distinct_id: distinct_id.into(),
            ip,
        })
    }

    fn clone_and_insert(mut base: HeaderMap, k: &str, v: &str) -> Result<HeaderMap, KuroError> {
        let hv = HeaderValue::from_str(v)
            .map_err(|e| KuroError::Other(format!("构造 HeaderValue 失败({k}): {e}")))?;
        base.insert(
            reqwest::header::HeaderName::from_bytes(k.as_bytes())
                .map_err(|e| KuroError::Other(format!("构造 HeaderName 失败({k}): {e}")))?,
            hv,
        );
        Ok(base)
    }

    pub fn get_bbs_headers(&self) -> Result<HeaderMap, KuroError> {
        let mut h = BBS_HEADERS_TEMPLATE.clone();
        h = Self::clone_and_insert(h, "Cookie", &format!("user_token={}", self.token))?;
        h = Self::clone_and_insert(h, "Ip", &self.ip)?;
        h = Self::clone_and_insert(h, "distinct_id", &self.distinct_id)?;
        h = Self::clone_and_insert(h, "devCode", &self.devcode)?;
        h = Self::clone_and_insert(h, "token", &self.token)?;
        Ok(h)
    }

    pub fn get_game_headers(&self) -> Result<HeaderMap, KuroError> {
        let mut h = GAME_HEADERS_TEMPLATE.clone();
        let dev = format!(
            "{}, Mozilla/5.0 (iPhone; CPU iPhone OS 17_3 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) KuroGameBox/2.2.0",
            self.ip
        );
        h = Self::clone_and_insert(h, "devCode", &dev)?;
        h = Self::clone_and_insert(h, "token", &self.token)?;
        Ok(h)
    }

    pub fn get_user_info_headers(&self) -> Result<HeaderMap, KuroError> {
        let mut h = USER_INFO_HEADERS_TEMPLATE.clone();
        h = Self::clone_and_insert(h, "devcode", &self.devcode)?;
        h = Self::clone_and_insert(h, "distinct_id", &self.distinct_id)?;
        h = Self::clone_and_insert(h, "token", &self.token)?;
        Ok(h)
    }

    pub async fn bbs_post(
        &self,
        url: &str,
        data: Option<HashMap<String, String>>,
    ) -> Result<ApiResponse, KuroError> {
        let headers = self.get_bbs_headers()?;
        self.http.post_form(url, headers, data).await
    }

    pub async fn game_post(
        &self,
        url: &str,
        data: Option<HashMap<String, String>>,
    ) -> Result<ApiResponse, KuroError> {
        let headers = self.get_game_headers()?;
        self.http.post_form(url, headers, data).await
    }

    pub async fn user_info_post(
        &self,
        url: &str,
        data: Option<HashMap<String, String>>,
    ) -> Result<ApiResponse, KuroError> {
        let headers = self.get_user_info_headers()?;
        self.http.post_form(url, headers, data).await
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn devcode(&self) -> &str {
        &self.devcode
    }

    pub fn distinct_id(&self) -> &str {
        &self.distinct_id
    }
}

pub fn log_api_failure(context: &str, resp: &ApiResponse) {
    if !resp.is_success() {
        log_error(format!(
            "{context} 失败: {} (代码: {})",
            resp.message, resp.code
        ));
    }
}
