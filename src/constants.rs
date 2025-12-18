//! 常量和枚举定义

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameType {
    /// 战双帕弥什
    Pgr,
    /// 鸣潮
    Wuwa,
}

impl GameType {
    pub const fn value(self) -> &'static str {
        match self {
            GameType::Pgr => "2",
            GameType::Wuwa => "3",
        }
    }

    pub const fn name_zh(self) -> &'static str {
        match self {
            GameType::Pgr => "战双",
            GameType::Wuwa => "鸣潮",
        }
    }

    pub const fn server_id(self) -> &'static str {
        match self {
            GameType::Pgr => "1000",
            GameType::Wuwa => "76402e5b20be2c39f095a152090afddc",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskType {
    SignIn,
    ViewPosts,
    LikePosts,
    SharePost,
}

impl TaskType {
    pub const fn value(self) -> &'static str {
        match self {
            TaskType::SignIn => "用户签到",
            TaskType::ViewPosts => "浏览3篇帖子",
            TaskType::LikePosts => "点赞5次",
            TaskType::SharePost => "分享1次帖子",
        }
    }
}

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    Success = 200,
    AlreadySigned = 1511,
    UserInfoError = 1513,
    LoginExpired = 220,
}

#[derive(Debug, Clone, Copy)]
pub struct ApiEndpoint {
    // 用户相关
    pub user_mine: &'static str,
    pub user_sign_in: &'static str,
    pub user_role_list: &'static str,

    // 论坛相关
    pub forum_list: &'static str,
    pub forum_post_detail: &'static str,
    pub forum_like: &'static str,

    // 任务相关
    pub task_process: &'static str,
    pub task_share: &'static str,

    // 金币相关
    pub gold_total: &'static str,

    // 游戏签到相关
    pub game_sign_in: &'static str,
    pub game_sign_record: &'static str,
    pub game_sign_init: &'static str,
    pub game_replenish_sign: &'static str,
}

/// 这里全是 &'static str，可直接用 `const`，无需 Lazy。
pub const API: ApiEndpoint = ApiEndpoint {
    // 用户相关
    user_mine: "https://api.kurobbs.com/user/mineV2",
    user_sign_in: "https://api.kurobbs.com/user/signIn",
    user_role_list: "https://api.kurobbs.com/user/role/findRoleList",

    // 论坛相关
    forum_list: "https://api.kurobbs.com/forum/list",
    forum_post_detail: "https://api.kurobbs.com/forum/getPostDetail",
    forum_like: "https://api.kurobbs.com/forum/like",

    // 任务相关
    task_process: "https://api.kurobbs.com/encourage/level/getTaskProcess",
    task_share: "https://api.kurobbs.com/encourage/level/shareTask",

    // 金币相关
    gold_total: "https://api.kurobbs.com/encourage/gold/getTotalGold",

    // 游戏签到相关
    game_sign_in: "https://api.kurobbs.com/encourage/signIn/v2",
    game_sign_record: "https://api.kurobbs.com/encourage/signIn/queryRecordV2",
    game_sign_init: "https://api.kurobbs.com/encourage/signIn/initSignInV2",
    game_replenish_sign: "https://api.kurobbs.com/encourage/signIn/repleSigInV2",
};

#[inline]
fn hs(name: &'static str) -> HeaderName {
    HeaderName::from_static(name)
}
#[inline]
fn hv(value: &'static str) -> HeaderValue {
    HeaderValue::from_static(value)
}

fn build_common_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(hs("accept"), hv("*/*"));
    h.insert(hs("accept-language"), hv("zh-CN,zh-Hans;q=0.9"));
    h.insert(hs("accept-encoding"), hv("gzip, deflate, br"));
    h.insert(hs("connection"), hv("keep-alive"));
    h
}

pub static COMMON_HEADERS: LazyLock<HeaderMap> = LazyLock::new(build_common_headers);

pub static BBS_HEADERS_TEMPLATE: LazyLock<HeaderMap> = LazyLock::new(|| {
    let mut h = build_common_headers();
    h.insert(hs("host"), hv("api.kurobbs.com"));
    h.insert(hs("source"), hv("ios"));
    h.insert(hs("lang"), hv("zh-Hans"));
    h.insert(
        hs("user-agent"),
        hv("KuroGameBox/48 CFNetwork/1492.0.1 Darwin/23.3.0"),
    );
    h.insert(hs("channelid"), hv("1"));
    h.insert(hs("channel"), hv("appstore"));
    h.insert(hs("version"), hv("2.2.0"));
    h.insert(hs("model"), hv("iPhone15,2"));
    h.insert(hs("osversion"), hv("17.3"));
    h.insert(
        hs("content-type"),
        hv("application/x-www-form-urlencoded; charset=utf-8"),
    );
    h
});

pub static GAME_HEADERS_TEMPLATE: LazyLock<HeaderMap> = LazyLock::new(|| {
    let mut h = build_common_headers();
    h.insert(hs("host"), hv("api.kurobbs.com"));
    h.insert(hs("accept"), hv("application/json, text/plain, */*"));
    h.insert(hs("sec-fetch-site"), hv("same-site"));
    h.insert(hs("source"), hv("ios"));
    h.insert(hs("sec-fetch-mode"), hv("cors"));
    h.insert(hs("origin"), hv("https://web-static.kurobbs.com"));
    h.insert(
        hs("user-agent"),
        hv("Mozilla/5.0 (iPhone; CPU iPhone OS 17_3 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) KuroGameBox/2.2.0"),
    );
    h
});

pub static USER_INFO_HEADERS_TEMPLATE: LazyLock<HeaderMap> = LazyLock::new(|| {
    let mut h = HeaderMap::new();
    h.insert(hs("osversion"), hv("Android"));
    h.insert(hs("countrycode"), hv("CN"));
    h.insert(hs("ip"), hv("10.0.2.233"));
    h.insert(hs("model"), hv("2211133C"));
    h.insert(hs("source"), hv("android"));
    h.insert(hs("lang"), hv("zh-Hans"));
    h.insert(hs("version"), hv("1.0.9"));
    h.insert(hs("versioncode"), hv("1090"));
    h.insert(hs("content-type"), hv("application/x-www-form-urlencoded"));
    h.insert(hs("accept-encoding"), hv("gzip"));
    h.insert(hs("user-agent"), hv("okhttp/3.10.0"));
    h
});
