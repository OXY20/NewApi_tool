mod client;
mod config;
mod db;
mod models;
mod stats;
mod web;

use chrono::{NaiveDate, NaiveTime};
use clap::{Parser, Subcommand};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "natl", version, about = "new-api 使用日志统计工具")]
#[command(infer_long_args = true)]
struct Cli {
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 交互式登录（保存配置到本地）
    #[command(infer_long_args = true)]
    Login {
        /// new-api 实例地址（无 http(s):// 前缀时自动补 https://）
        #[arg(short = 'b', long = "base-url")]
        base_url: Option<String>,
        /// 用户名
        #[arg(short = 'u', long = "username")]
        username: Option<String>,
        /// 密码（交互模式下不会回显）
        #[arg(short = 'p', long = "password")]
        password: Option<String>,
    },
    /// 登出并删除本地配置
    Logout,
    /// 从 new-api 同步日志并输出统计
    Sync,
    /// 从本地数据库输出统计
    Report,
    /// 同步日志并生成本地 HTML 报告（用浏览器打开）
    Web,
}

fn parse_date_range(cfg: &config::Config) -> anyhow::Result<(Option<i64>, Option<i64>)> {
    let start_ts = cfg
        .start_date
        .as_ref()
        .map(|s| {
            let date = NaiveDate::parse_from_str(s, "%Y-%m-%d")?;
            Ok::<_, anyhow::Error>(date.and_time(NaiveTime::MIN).and_utc().timestamp())
        })
        .transpose()?;
    let end_ts = cfg
        .end_date
        .as_ref()
        .map(|s| {
            let date = NaiveDate::parse_from_str(s, "%Y-%m-%d")?;
            Ok::<_, anyhow::Error>(
                date.and_time(NaiveTime::from_hms_opt(23, 59, 59).unwrap())
                    .and_utc()
                    .timestamp(),
            )
        })
        .transpose()?;
    Ok((start_ts, end_ts))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Login {
            base_url,
            username,
            password,
        } => do_login(&cli.config, base_url, username, password).await,
        Commands::Logout => do_logout(&cli.config),
        Commands::Sync => {
            let cfg = require_login(&cli.config).await?;
            sync(cfg).await
        }
        Commands::Report => {
            let cfg = require_login(&cli.config).await?;
            report(cfg)
        }
        Commands::Web => {
            let cfg = require_login(&cli.config).await?;
            sync(cfg.clone()).await?;
            web(cfg)
        }
    }
}

/// 加载配置并校验已登录；未登录时自动进入 login 流程，登录后继续
async fn require_login(config_path: &std::path::Path) -> anyhow::Result<config::Config> {
    if let Ok(cfg) = config::Config::load(config_path)
        && cfg.is_logged_in()
    {
        cfg.ensure_dirs()?;
        return Ok(cfg);
    }
    println!("未登录，正在进入登录流程...");
    do_login(config_path, None, None, None).await?;
    let cfg = config::Config::load(config_path)?;
    cfg.ensure_dirs()?;
    Ok(cfg)
}

async fn do_login(
    config_path: &std::path::Path,
    base_url: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> anyhow::Result<()> {
    // 三个参数齐全 → 非交互式；否则交互式补全缺失项
    let (base_url, username, password) = match (base_url, username, password) {
        (Some(b), Some(u), Some(p)) => (b, u, p),
        (b_opt, u_opt, p_opt) => {
            let base_url = prompt_value("new-api 实例地址", b_opt)?;
            let username = prompt_value("用户名", u_opt)?;
            let password = match p_opt {
                Some(p) => p,
                None => {
                    print!("密码: ");
                    io::stdout().flush()?;
                    rpassword::read_password()?
                }
            };
            (base_url, username, password)
        }
    };

    let base_url = config::normalize_base_url(&base_url);

    // 保留现有 config 中的非登录偏好（page_size/db_path/日期范围）
    let existing = config::Config::load(config_path).ok();
    let page_size = existing.as_ref().map(|c| c.page_size).unwrap_or(100);
    let db_path = existing
        .as_ref()
        .map(|c| c.db_path.clone())
        .unwrap_or_else(|| "data/logs.db".to_string());
    let start_date = existing.as_ref().and_then(|c| c.start_date.clone());
    let end_date = existing.as_ref().and_then(|c| c.end_date.clone());

    let cfg = config::Config {
        base_url: base_url.clone(),
        username: username.clone(),
        password,
        // login 切换到密码模式，清除 access_token 兜底
        access_token: String::new(),
        user_id: 0,
        page_size,
        db_path,
        start_date,
        end_date,
    };

    // 保存配置（密码以混淆格式存储）
    cfg.save(config_path)?;
    println!("配置已保存到 {}", config_path.display());

    // 立即尝试登录验证
    match client::NewApiClient::from_config(&cfg).await {
        Ok(c) => {
            println!(
                "登录成功: {} (id={}, role={})",
                c.username, c.user_id, c.role
            );
            println!("现在可以运行: natl web");
        }
        Err(e) => {
            eprintln!("警告: 配置已保存，但登录验证失败: {e}");
            eprintln!("可稍后运行 `natl sync` 重试，或检查 base_url/账号是否正确。");
            eprintln!("若站点开启验证码，请手动在 config.toml 配置 access_token 与 user_id。");
        }
    }
    Ok(())
}

fn do_logout(config_path: &std::path::Path) -> anyhow::Result<()> {
    if config_path.exists() {
        std::fs::remove_file(config_path)?;
        println!("已登出，配置文件 {} 已删除。", config_path.display());
    } else {
        println!("未发现配置文件，无需登出。");
    }
    Ok(())
}

/// 交互式读取一个值：有 preset 时回车保留，否则必填
fn prompt_value(label: &str, preset: Option<String>) -> anyhow::Result<String> {
    let prompt = match &preset {
        Some(v) => format!("{} [{}]: ", label, v),
        None => format!("{}: ", label),
    };
    print!("{}", prompt);
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let trimmed = input.trim();
    if trimmed.is_empty() {
        if let Some(v) = preset {
            return Ok(v);
        }
        anyhow::bail!("{}不能为空", label);
    }
    Ok(trimmed.to_string())
}

async fn sync(cfg: config::Config) -> anyhow::Result<()> {
    let mut conn = db::init_db(&cfg.db_path)?;

    let client = client::NewApiClient::from_config(&cfg).await?;
    println!(
        "登录成功: {} (id={}, role={})",
        client.username, client.user_id, client.role
    );

    let (cfg_start_ts, end_ts) = parse_date_range(&cfg)?;
    let db_max_ts = db::max_created_at(&conn)?;
    let start_ts = cfg_start_ts.or(db_max_ts);
    if let Some(s) = start_ts {
        println!("时间范围: {} ~ {}", s, end_ts.unwrap_or(i64::MAX));
    }

    let page_size = cfg.page_size;
    let mut page = 1u32;
    let mut total_fetched = 0usize;

    loop {
        let data = client
            .fetch_logs_page(page, page_size, 2, start_ts, end_ts)
            .await?;

        let count = data.items.len();
        if count == 0 {
            break;
        }

        db::insert_logs(&mut conn, &data.items)?;
        total_fetched += count;
        println!(
            "已获取第 {} 页，本页 {} 条，累计 {} / {} 条",
            data.page, count, total_fetched, data.total
        );

        if total_fetched as u64 >= data.total {
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
        page += 1;
    }

    println!("同步完成，共写入 {} 条日志", total_fetched);

    let logs = db::load_all_logs(&conn)?;
    let (total, by_model) = stats::aggregate(&logs);
    stats::print_summary(&total, &by_model);
    Ok(())
}

fn report(cfg: config::Config) -> anyhow::Result<()> {
    let conn = db::init_db(&cfg.db_path)?;
    let logs = db::load_all_logs(&conn)?;
    println!("本地数据库共 {} 条日志", logs.len());
    let (total, by_model) = stats::aggregate(&logs);
    stats::print_summary(&total, &by_model);
    Ok(())
}

fn web(cfg: config::Config) -> anyhow::Result<()> {
    let conn = db::init_db(&cfg.db_path)?;
    let logs = db::load_all_logs(&conn)?;
    println!("本地数据库共 {} 条日志", logs.len());
    web::build_and_open(&cfg, &logs)?;
    Ok(())
}
