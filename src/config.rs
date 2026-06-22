use serde::Deserialize;
use std::path::Path;

// 混淆用固定密钥（仅防肉眼/误传，非加密安全）
const OBF_KEY: &[u8] = b"natl-obfuscation-key-2026";
const OBF_PREFIX: &str = "enc1:";

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub base_url: String,
    pub username: String,
    #[serde(default, deserialize_with = "deserialize_password")]
    pub password: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub user_id: i64,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
    #[serde(default = "default_db_path")]
    pub db_path: String,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
}

fn default_page_size() -> u32 {
    100
}

fn default_db_path() -> String {
    "data/logs.db".to_string()
}

// 反序列化时自动解混淆：无 enc1: 前缀视为旧明文（向后兼容）
fn deserialize_password<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    Ok(deobfuscate(&raw).unwrap_or(raw))
}

/// 混淆密码：XOR + hex，输出 enc1:<hex>
pub fn obfuscate(password: &str) -> String {
    let bytes: Vec<u8> = password
        .as_bytes()
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ OBF_KEY[i % OBF_KEY.len()])
        .collect();
    format!("{}{}", OBF_PREFIX, hex_encode(&bytes))
}

/// 解混淆：返回明文密码；输入无前缀或解码失败返回 None
pub fn deobfuscate(s: &str) -> Option<String> {
    let hex = s.strip_prefix(OBF_PREFIX)?;
    let bytes = hex_decode(hex)?;
    let plain: Vec<u8> = bytes
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ OBF_KEY[i % OBF_KEY.len()])
        .collect();
    String::from_utf8(plain).ok()
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    if hex.len() & 1 != 0 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

/// 规范化 base_url：trim 空格 → 无协议前缀补 https:// → 去尾斜杠
pub fn normalize_base_url(url: &str) -> String {
    let trimmed = url.trim();
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{}", trimmed)
    };
    with_scheme.trim_end_matches('/').to_string()
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let mut cfg: Config = toml::from_str(&content)?;
        cfg.base_url = normalize_base_url(&cfg.base_url);
        Ok(cfg)
    }

    /// 保存配置到 TOML 文件，密码以混淆格式存储
    pub fn save(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let content = self.to_toml_string()?;
        if let Some(parent) = path.as_ref().parent()
            && !parent.as_os_str().is_empty()
            && !parent.exists()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    // 序列化为 TOML 字符串（密码用混淆格式）
    fn to_toml_string(&self) -> anyhow::Result<String> {
        let mut s = String::new();
        s.push_str(&format!("base_url = {}\n", toml_quoted(&self.base_url)));
        s.push_str(&format!("username = {}\n", toml_quoted(&self.username)));
        s.push_str(&format!(
            "password = {}\n",
            toml_quoted(&obfuscate(&self.password))
        ));
        s.push_str(&format!(
            "access_token = {}\n",
            toml_quoted(&self.access_token)
        ));
        s.push_str(&format!("user_id = {}\n", self.user_id));
        s.push_str(&format!("page_size = {}\n", self.page_size));
        s.push_str(&format!("db_path = {}\n", toml_quoted(&self.db_path)));
        if let Some(d) = &self.start_date {
            s.push_str(&format!("start_date = {}\n", toml_quoted(d)));
        }
        if let Some(d) = &self.end_date {
            s.push_str(&format!("end_date = {}\n", toml_quoted(d)));
        }
        Ok(s)
    }

    pub fn ensure_dirs(&self) -> anyhow::Result<()> {
        if let Some(parent) = std::path::Path::new(&self.db_path).parent()
            && !parent.exists()
        {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    /// 是否已登录（username 非空）
    pub fn is_logged_in(&self) -> bool {
        !self.username.is_empty()
    }
}

fn toml_quoted(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\").replace('"', "\\\"")
    )
}
