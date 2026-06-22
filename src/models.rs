use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub message: Option<String>,
    pub data: T,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct LoginData {
    pub id: i64,
    pub username: String,
    pub role: i32,
    #[serde(rename = "display_name")]
    pub display_name: String,
    pub group: String,
    pub status: i32,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct LogsPage {
    pub page: u32,
    #[serde(rename = "page_size")]
    pub page_size: u32,
    pub total: u64,
    pub items: Vec<LogItem>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct LogItem {
    pub id: i64,
    #[serde(rename = "user_id")]
    pub user_id: i64,
    #[serde(rename = "created_at")]
    pub created_at: i64,
    #[serde(rename = "type")]
    pub log_type: i32,
    pub content: Option<String>,
    pub username: Option<String>,
    #[serde(rename = "token_name")]
    pub token_name: Option<String>,
    #[serde(rename = "model_name")]
    pub model_name: Option<String>,
    pub quota: Option<i64>,
    #[serde(rename = "prompt_tokens")]
    pub prompt_tokens: Option<i64>,
    #[serde(rename = "completion_tokens")]
    pub completion_tokens: Option<i64>,
    #[serde(rename = "use_time")]
    pub use_time: Option<i32>,
    #[serde(rename = "is_stream")]
    pub is_stream: Option<bool>,
    pub channel: Option<i64>,
    #[serde(rename = "channel_name")]
    pub channel_name: Option<String>,
    #[serde(rename = "token_id")]
    pub token_id: i64,
    pub group: Option<String>,
    pub ip: Option<String>,
    #[serde(rename = "request_id")]
    pub request_id: Option<String>,
    #[serde(rename = "upstream_request_id")]
    pub upstream_request_id: Option<String>,
    pub other: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct OtherFields {
    #[serde(default, rename = "cache_creation_tokens")]
    pub cache_creation_tokens: i64,
    #[serde(default, rename = "cache_tokens")]
    pub cache_tokens: i64,
}

impl LogItem {
    pub fn parse_other(&self) -> OtherFields {
        match self.other.as_deref() {
            Some(s) => serde_json::from_str(s).unwrap_or_default(),
            None => OtherFields::default(),
        }
    }
}
