use crate::constants::{API, TaskType};
use crate::http_client::KuroHttpClient;
use crate::logging::{log_debug, log_error, log_info};
use crate::models::{KuroError, ResponseStatus, SignInResult};
use std::collections::HashMap;
use tokio::time::{Duration, sleep};

#[derive(Clone)]
pub struct ForumSignIn {
    client: KuroHttpClient,
}

impl ForumSignIn {
    pub fn new(client: KuroHttpClient) -> Self {
        Self { client }
    }

    async fn get_forum_list(&self) -> Result<Option<Vec<serde_json::Value>>, KuroError> {
        let mut data = HashMap::new();
        data.insert("forumId".to_string(), "9".to_string());
        data.insert("gameId".to_string(), "3".to_string());
        data.insert("pageIndex".to_string(), "1".to_string());
        data.insert("pageSize".to_string(), "20".to_string());
        data.insert("searchType".to_string(), "3".to_string());
        data.insert("timeType".to_string(), "0".to_string());

        let resp = self.client.bbs_post(API.forum_list, Some(data)).await?;
        if resp.is_success() {
            if let Some(data) = resp.data {
                let posts = data
                    .get("postList")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                log_info(format!("成功获取帖子列表，共 {} 篇", posts.len()));
                return Ok(Some(posts));
            }
        }

        log_error(format!("获取帖子列表失败: {}", resp.message));
        Ok(None)
    }

    async fn get_post_detail(&self, post_id: &str) -> Result<bool, KuroError> {
        let mut data = HashMap::new();
        data.insert("isOnlyPublisher".to_string(), "0".to_string());
        data.insert("postId".to_string(), post_id.to_string());
        data.insert("showOrderTyper".to_string(), "2".to_string());

        let resp = self
            .client
            .bbs_post(API.forum_post_detail, Some(data))
            .await?;

        if resp.is_success() {
            log_debug(format!("成功浏览帖子，帖子ID: {post_id}"));
            return Ok(true);
        }

        log_error(format!(
            "浏览帖子失败，帖子ID: {post_id}, 错误: {}",
            resp.message
        ));
        Ok(false)
    }

    async fn like_post(&self, post_id: &str, user_id: &str) -> Result<bool, KuroError> {
        let mut data = HashMap::new();
        data.insert("forumId".to_string(), "11".to_string());
        data.insert("gameId".to_string(), "3".to_string());
        data.insert("likeType".to_string(), "1".to_string());
        data.insert("operateType".to_string(), "1".to_string());
        data.insert("postCommentId".to_string(), "".to_string());
        data.insert("postCommentReplyId".to_string(), "".to_string());
        data.insert("postId".to_string(), post_id.to_string());
        data.insert("postType".to_string(), "1".to_string());
        data.insert("toUserId".to_string(), user_id.to_string());

        let resp = self.client.bbs_post(API.forum_like, Some(data)).await?;
        if resp.is_success() {
            log_debug(format!("成功点赞帖子，帖子ID: {post_id}"));
            return Ok(true);
        }

        log_error(format!(
            "点赞帖子失败，帖子ID: {post_id}, 错误: {}",
            resp.message
        ));
        Ok(false)
    }

    async fn share_post(&self) -> Result<bool, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), "3".to_string());

        let resp = self.client.bbs_post(API.task_share, Some(data)).await?;
        if resp.is_success() {
            log_info("成功分享帖子");
            return Ok(true);
        }

        log_error(format!("分享帖子失败: {}", resp.message));
        Ok(false)
    }

    async fn forum_sign_in(&self) -> Result<bool, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), "2".to_string());

        let resp = self.client.bbs_post(API.user_sign_in, Some(data)).await?;
        if resp.is_success() {
            log_info("论坛签到成功");
            return Ok(true);
        }

        log_error(format!("论坛签到失败: {}", resp.message));
        Ok(false)
    }

    async fn get_task_list(&self) -> Result<Option<Vec<serde_json::Value>>, KuroError> {
        let mut data = HashMap::new();
        data.insert("gameId".to_string(), "0".to_string());

        let resp = self.client.bbs_post(API.task_process, Some(data)).await?;
        if resp.is_success() {
            if let Some(data) = resp.data {
                let tasks = data
                    .get("dailyTask")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                log_info(format!("成功获取任务列表，共 {} 个任务", tasks.len()));
                return Ok(Some(tasks));
            }
        }

        log_error(format!("获取任务列表失败: {}", resp.message));
        Ok(None)
    }

    async fn get_total_gold(&self) -> Result<Option<i64>, KuroError> {
        let resp = self.client.bbs_post(API.gold_total, None).await?;
        if resp.is_success() {
            if let Some(data) = resp.data {
                let gold = data.get("goldNum").and_then(|v| v.as_i64()).unwrap_or(0);
                log_debug(format!("当前金币数量: {gold}"));
                return Ok(Some(gold));
            }
        }

        log_error(format!("获取金币总数失败: {}", resp.message));
        Ok(None)
    }

    async fn do_task_sign_in(&self) -> Result<String, KuroError> {
        Ok(if self.forum_sign_in().await? {
            "签到成功".to_string()
        } else {
            "签到失败".to_string()
        })
    }

    async fn do_task_view_posts(&self) -> Result<String, KuroError> {
        let Some(posts) = self.get_forum_list().await? else {
            return Ok("获取帖子列表失败".to_string());
        };

        let mut count = 0;
        for post in posts.iter().take(3) {
            if let Some(pid) = post.get("postId").and_then(|v| v.as_str()) {
                if self.get_post_detail(pid).await? {
                    count += 1;
                }
                sleep(Duration::from_secs(1)).await;
            }
        }

        Ok(format!("已浏览 {count}/3 篇帖子"))
    }

    async fn do_task_like_posts(&self) -> Result<String, KuroError> {
        let Some(posts) = self.get_forum_list().await? else {
            return Ok("获取帖子列表失败".to_string());
        };

        let mut count = 0;
        for (i, post) in posts.iter().take(5).enumerate() {
            let Some(pid) = post.get("postId").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(uid) = post.get("userId").and_then(|v| v.as_str()) else {
                continue;
            };

            if self.like_post(pid, uid).await? {
                count += 1;
                log_info(format!("第 {} 次点赞成功", i + 1));
            }
            sleep(Duration::from_secs(1)).await;
        }

        Ok(format!("已点赞 {count}/5 次"))
    }

    async fn do_task_share_post(&self) -> Result<String, KuroError> {
        Ok(if self.share_post().await? {
            "分享成功".to_string()
        } else {
            "分享失败".to_string()
        })
    }

    pub async fn execute_tasks(&self) -> Result<SignInResult, KuroError> {
        log_info("开始执行论坛每日任务");

        let Some(tasks) = self.get_task_list().await? else {
            return Ok(SignInResult {
                status: ResponseStatus::Failed,
                message: "获取任务列表失败".to_string(),
                details: None,
            });
        };

        let mut messages = Vec::new();

        for task in tasks {
            if task.get("process").and_then(|v| v.as_i64()).unwrap_or(0) == 1 {
                continue;
            }

            let remark = task.get("remark").and_then(|v| v.as_str()).unwrap_or("");

            if remark.is_empty() {
                continue;
            }

            log_info(format!("开始处理任务: {remark}"));

            let task_result = match remark {
                x if x == TaskType::SignIn.value() => self.do_task_sign_in().await?,
                x if x == TaskType::ViewPosts.value() => self.do_task_view_posts().await?,
                x if x == TaskType::LikePosts.value() => self.do_task_like_posts().await?,
                x if x == TaskType::SharePost.value() => self.do_task_share_post().await?,
                _ => "".to_string(),
            };

            if !task_result.is_empty() {
                messages.push(format!("{remark}: {task_result}"));
            }

            sleep(Duration::from_secs(1)).await;
        }

        if let Some(tasks2) = self.get_task_list().await? {
            let gain_gold: i64 = tasks2
                .iter()
                .filter(|t| t.get("process").and_then(|v| v.as_i64()) == Some(1))
                .map(|t| t.get("gainGold").and_then(|v| v.as_i64()).unwrap_or(0))
                .sum();

            let total_gold = self.get_total_gold().await?;

            let mut summary = format!("今日任务已完成，总计获取金币: {gain_gold}");
            if let Some(total) = total_gold {
                summary.push_str(&format!("；现在剩余：{total} 金币"));
            }
            messages.push(summary.clone());
            log_info(summary);
        }

        let result_message = messages.join("\n");
        log_info("论坛签到流程完成");

        Ok(SignInResult {
            status: ResponseStatus::Success,
            message: result_message,
            details: None,
        })
    }
}
