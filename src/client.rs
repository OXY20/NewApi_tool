use crate::config::Config;
use crate::models::{ApiResponse, LoginData, LogsPage};
use anyhow::{bail, Context};
use reqwest::Client;

fn retry_delay(retry: u32) -> std::time::Duration {
    let secs = 2u64.pow(retry.min(5));
    std::time::Duration::from_secs(secs)
}

pub struct NewApiClient {
    http: Client,
    base_url: String,
    pub user_id: i64,
    pub role: i32,
    pub username: String,
}

impl NewApiClient {
    pub async fn from_config(cfg: &Config) -> anyhow::Result<Self> {
        let http = Client::builder()
            .cookie_store(true)
            .build()
            .context("构建 HTTP 客户端失败")?;

        if !cfg.access_token.is_empty() {
            let user_id = if cfg.user_id > 0 {
                cfg.user_id
            } else {
                bail!("使用 access_token 时必须提供 user_id")
            };
            return Ok(Self {
                http,
                base_url: cfg.base_url.clone(),
                user_id,
                role: 100,
                username: cfg.username.clone(),
            });
        }

        let url = format!("{}/api/user/login", cfg.base_url);
        let mut retries = 0u32;
        let max_retries = 10u32;
        let body: ApiResponse<LoginData> = loop {
            let resp = http
                .post(&url)
                .json(&serde_json::json!({
                    "username": cfg.username,
                    "password": cfg.password,
                }))
                .send()
                .await
                .context("登录请求失败")?;

            let status = resp.status();
            if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                retries += 1;
                if retries > max_retries {
                    bail!("登录请求过于频繁或服务端错误，重试次数耗尽 (HTTP {status})");
                }
                let delay = retry_delay(retries);
                eprintln!("登录收到 HTTP {status}，等待 {}s 后重试...", delay.as_secs());
                tokio::time::sleep(delay).await;
                continue;
            }

            break resp
                .json()
                .await
                .with_context(|| format!("解析登录响应失败 (HTTP {status})"))?;
        };

        if !body.success {
            let msg = body.message.unwrap_or_else(|| "登录失败".to_string());
            bail!("{}", msg);
        }

        Ok(Self {
            http,
            base_url: cfg.base_url.clone(),
            user_id: body.data.id,
            role: body.data.role,
            username: body.data.username,
        })
    }

    pub async fn fetch_logs_page(
        &self,
        page: u32,
        page_size: u32,
        log_type: i32,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
    ) -> anyhow::Result<LogsPage> {
        let path = if self.role >= 10 {
            "/api/log/"
        } else {
            "/api/log/self"
        };
        let url = format!("{}{}", self.base_url, path);

        let mut query = vec![
            ("p", page.to_string()),
            ("page_size", page_size.to_string()),
            ("type", log_type.to_string()),
        ];
        if let Some(ts) = start_ts {
            query.push(("start_timestamp", ts.to_string()));
        }
        if let Some(ts) = end_ts {
            query.push(("end_timestamp", ts.to_string()));
        }

        let mut retries = 0u32;
        let max_retries = 5u32;
        let body: ApiResponse<LogsPage> = loop {
            let resp = self
                .http
                .get(&url)
                .query(&query)
                .header("New-Api-User", self.user_id.to_string())
                .send()
                .await
                .context("请求日志接口失败")?;

            let status = resp.status();
            if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                retries += 1;
                if retries > max_retries {
                    bail!("请求过于频繁或服务端错误，重试次数耗尽 (HTTP {status})");
                }
                let delay = retry_delay(retries);
                eprintln!("收到 HTTP {status}，等待 {}s 后重试...", delay.as_secs());
                tokio::time::sleep(delay).await;
                continue;
            }

            break resp
                .json()
                .await
                .with_context(|| format!("解析日志响应失败 (HTTP {status})"))?;
        };

        if !body.success {
            let msg = body.message.unwrap_or_else(|| "获取日志失败".to_string());
            bail!("{}", msg);
        }

        Ok(body.data)
    }
}
